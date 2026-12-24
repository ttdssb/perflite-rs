//! Mode I: Zen Rings — pure geometric concentric 3-ring telemetry card.

use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke};

use crate::i18n::{self as I, Lang};
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::Palette;
use crate::widgets::draw_ring_arc;

#[inline]
fn max_thermal_c(snap: &TelemetrySnapshot) -> Option<f32> {
    let gpu_t = if snap.dgpu_available {
        snap.dgpu_temp_c
    } else {
        None
    };
    match (snap.cpu_temp_c, gpu_t) {
        (Some(c), Some(g)) => Some(c.max(g)),
        (Some(c), None) => Some(c),
        (None, Some(g)) => Some(g),
        (None, None) => None,
    }
}

/// Compact rate string without `/s` (e.g. `1.2M`, `140K`, `0K`).
fn format_compact_rate(bytes_per_sec: f64) -> String {
    let bps = if bytes_per_sec.is_finite() && bytes_per_sec > 0.0 {
        bytes_per_sec
    } else {
        0.0
    };
    let kb = bps / 1024.0;
    if kb >= 1000.0 {
        let mb = kb / 1024.0;
        if mb >= 100.0 {
            format!("{mb:.0}M")
        } else {
            format!("{mb:.1}M")
        }
    } else {
        format!("{kb:.0}K")
    }
}

/// Render Mode I · Zen Rings (~264px wide).
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    _state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let w = ui.available_width().max(220.0);
    let pad_x = 14.0_f32;

    let canvas_h = 176.0_f32;
    let legend_h = 44.0_f32;
    let foot_h = 26.0_f32;
    let total_h = canvas_h + 1.0 + legend_h + foot_h;

    let (rect, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return false;
    }

    let painter = ui.painter_at(rect);

    let gpu_pct = if snap.dgpu_available {
        snap.dgpu_util
    } else {
        snap.igpu_util
    };
    let cpu_pct = if snap.cpu_total.is_finite() {
        snap.cpu_total.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let gpu_pct = if gpu_pct.is_finite() {
        gpu_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let ram_pct = if snap.ram_pct.is_finite() {
        snap.ram_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };

    let cpu_col = if cpu_pct >= 90.0 { p.red } else { p.pink };
    let gpu_col = p.mauve;
    let ram_col = p.teal;

    // =========================================================================
    // 1. Centered 168×168 Concentric 3-Ring Geometric Canvas
    // =========================================================================
    let canvas_rect = Rect::from_min_size(rect.min, vec2(w, canvas_h));
    let center = canvas_rect.center();
    let thickness = 7.5_f32;
    let start_angle = -FRAC_PI_2;

    let rings: [(f32, f32, Color32); 3] = [
        (68.0, cpu_pct, cpu_col),
        (54.5, gpu_pct, gpu_col),
        (41.0, ram_pct, ram_col),
    ];

    for (radius, pct, col) in rings {
        // Full 360° flat track
        draw_ring_arc(&painter, center, radius, thickness, 0.0, TAU, p.surface0, false);

        // Smooth active clockwise arc from 12 o'clock (-FRAC_PI_2)
        if pct > 0.3 {
            let sweep = TAU * (pct / 100.0).clamp(0.0, 1.0);
            draw_ring_arc(
                &painter,
                center,
                radius,
                thickness,
                start_angle,
                sweep,
                col,
                true,
            );
        }
    }

    // Center thermal reading + restrained status word
    let max_t = max_thermal_c(snap);
    let temp_str = max_t
        .map(|t| format!("{t:.0}°"))
        .unwrap_or_else(|| "--°".to_owned());
    let (status_key, status_col) = match max_t {
        Some(t) if t >= 80.0 => ("rings.hot", p.red),
        Some(t) if t >= 65.0 => ("rings.warm", p.yellow),
        _ => ("rings.calm", p.subtext0),
    };

    painter.text(
        pos2(center.x, center.y - 6.5),
        Align2::CENTER_CENTER,
        temp_str,
        FontId::monospace(21.0),
        p.text,
    );
    painter.text(
        pos2(center.x, center.y + 12.5),
        Align2::CENTER_CENTER,
        I::tr(lang, status_key),
        FontId::monospace(9.5),
        status_col,
    );

    // =========================================================================
    // 2. 1px Hairline Divider
    // =========================================================================
    let div_y = canvas_rect.bottom().floor() + 0.5;
    painter.line_segment(
        [pos2(rect.left() + pad_x, div_y), pos2(rect.right() - pad_x, div_y)],
        Stroke::new(1.0_f32, p.surface1),
    );

    // =========================================================================
    // 3. 3-Column Minimal Legend (CPU, GPU, RAM)
    // =========================================================================
    let legend_top = canvas_rect.bottom() + 1.0;
    let inner_w = (w - pad_x * 2.0).max(120.0);
    let col_w = inner_w / 3.0;
    let lbl_font = FontId::monospace(10.0);
    let val_font = FontId::monospace(11.5);

    let legend_items: [(&str, f32, Color32); 3] = [
        ("CPU", cpu_pct, cpu_col),
        ("GPU", gpu_pct, gpu_col),
        ("RAM", ram_pct, ram_col),
    ];

    for (idx, (lbl, pct, col)) in legend_items.iter().enumerate() {
        let cx = rect.left() + pad_x + col_w * (idx as f32 + 0.5);
        let top_y = legend_top + 13.5;
        let bot_y = legend_top + 31.0;

        // Centered 5px dot + muted label
        let lg = painter.layout_no_wrap((*lbl).to_owned(), lbl_font.clone(), p.subtext0);
        let lw = lg.size().x;
        let lh = lg.size().y;
        let group_w = 5.0 + 4.5 + lw;
        let start_x = cx - group_w * 0.5;

        painter.circle_filled(pos2(start_x + 2.5, top_y), 2.5, *col);
        painter.galley(pos2(start_x + 9.5, top_y - lh * 0.5), lg, p.subtext0);

        // Bold/crisp tabular percentage below
        painter.text(
            pos2(cx, bot_y),
            Align2::CENTER_CENTER,
            format!("{pct:.0}%"),
            val_font.clone(),
            p.text,
        );
    }

    // =========================================================================
    // 4. Quiet Bottom Telemetry Strip
    // =========================================================================
    let foot_top = legend_top + legend_h;
    let foot_cy = foot_top + foot_h * 0.5 - 1.0;
    let foot_font = FontId::monospace(10.0);

    let net_left = format!(
        "↓{} ↑{}",
        format_compact_rate(snap.net_down_bps),
        format_compact_rate(snap.net_up_bps)
    );
    let right_txt = if snap.dgpu_available {
        if let Some(pwr) = snap.dgpu_power_w {
            let ping = snap
                .net_ping_ms
                .map(|ms| format!("{ms:.0}ms"))
                .unwrap_or_else(|| "--ms".to_owned());
            format!("{pwr:.0}W · {ping}")
        } else {
            format!(
                "SSD {}",
                format_compact_rate(snap.disk_read_bps + snap.disk_write_bps)
            )
        }
    } else {
        format!(
            "SSD {}",
            format_compact_rate(snap.disk_read_bps + snap.disk_write_bps)
        )
    };

    let foot_clip = painter.with_clip_rect(Rect::from_min_max(
        pos2(rect.left() + pad_x, foot_top),
        pos2(rect.right() - pad_x, rect.bottom()),
    ));
    foot_clip.text(
        pos2(rect.left() + pad_x, foot_cy),
        Align2::LEFT_CENTER,
        net_left,
        foot_font.clone(),
        p.subtext0,
    );
    foot_clip.text(
        pos2(rect.right() - pad_x, foot_cy),
        Align2::RIGHT_CENTER,
        right_txt,
        foot_font,
        p.subtext0,
    );

    false
}

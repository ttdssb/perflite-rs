//! Mode H: Swiss Grid — Dieter Rams / Braun editorial 2×2 hairline grid.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke,
};

use crate::i18n::Lang;
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::{self as T, Palette};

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

#[inline]
fn status_dot_color(snap: &TelemetrySnapshot, p: &Palette) -> Color32 {
    match max_thermal_c(snap) {
        Some(t) if t >= 80.0 => p.red,
        Some(t) if t >= 65.0 => p.yellow,
        _ => p.green,
    }
}

#[inline]
fn muted_or_hot_temp_color(temp_c: Option<f32>, p: &Palette) -> Color32 {
    match temp_c {
        Some(t) if t >= 70.0 => T::temp_color(Some(t), p),
        _ => p.subtext0,
    }
}

/// Paints subtly tracked uppercase editorial text (Swiss typographic spacing).
fn paint_tracked_uppercase(
    painter: &egui::Painter,
    left_center: egui::Pos2,
    text: &str,
    font: &FontId,
    color: Color32,
    tracking: f32,
) {
    let mut x = left_center.x;
    for ch in text.chars() {
        let g = painter.layout_no_wrap(ch.to_string(), font.clone(), color);
        let w = g.size().x;
        let h = g.size().y;
        painter.galley(pos2(x, left_center.y - h * 0.5), g, color);
        x += w + tracking;
    }
}

/// Paints a Swiss metric cell: top label + right meta, big 28px tabular percentage, bottom 2px flat bar.
#[allow(clippy::too_many_arguments)]
fn paint_kpi_cell(
    painter: &egui::Painter,
    cell: Rect,
    label: &str,
    right_meta: &str,
    right_meta_col: Color32,
    pct: f32,
    bar_col: Color32,
    p: &Palette,
) {
    let inner = cell.shrink2(vec2(12.0, 10.0));
    let clip = painter.with_clip_rect(inner);

    // Top row: muted label (left) & meta reading (right)
    let top_y = inner.top() + 5.5;
    clip.text(
        pos2(inner.left(), top_y),
        Align2::LEFT_CENTER,
        label,
        FontId::monospace(10.0),
        p.subtext0,
    );
    clip.text(
        pos2(inner.right(), top_y),
        Align2::RIGHT_CENTER,
        right_meta,
        FontId::monospace(10.0),
        right_meta_col,
    );

    // Middle: big tabular number (28px) + subtle '%' (11px) aligned to its lower baseline
    let clamped = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let num_str = format!("{clamped:.0}");
    let num_galley = clip.layout_no_wrap(num_str, FontId::monospace(28.0), p.text);
    let pct_galley = clip.layout_no_wrap("%".to_owned(), FontId::monospace(11.0), p.subtext0);

    let num_w = num_galley.size().x;
    let num_h = num_galley.size().y;
    let pct_h = pct_galley.size().y;

    let mid_cy = (inner.top() + 14.0 + (inner.bottom() - 6.0)) * 0.5;
    let num_y = mid_cy - num_h * 0.5;
    clip.galley(pos2(inner.left() - 1.0, num_y), num_galley, p.text);
    clip.galley(
        pos2(inner.left() + num_w + 1.5, num_y + num_h - pct_h - 4.0),
        pct_galley,
        p.subtext0,
    );

    // Bottom: 2px crisp flat bar (zero glow)
    let bar_rect = Rect::from_min_size(
        pos2(inner.left(), inner.bottom() - 2.0),
        vec2(inner.width(), 2.0),
    );
    clip.rect_filled(bar_rect, CornerRadius::ZERO, p.surface0);
    let fw = (bar_rect.width() * (clamped / 100.0)).min(bar_rect.width());
    if fw >= 1.0 {
        clip.rect_filled(
            Rect::from_min_size(bar_rect.min, vec2(fw, 2.0)),
            CornerRadius::ZERO,
            bar_col,
        );
    }
}

/// Render Mode H · Swiss Grid (~312px wide).
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    _state: &mut ModeState,
    p: &Palette,
    _lang: Lang,
) -> bool {
    let w = ui.available_width().max(260.0);
    let hdr_h = 24.0_f32;
    let grid_h = 168.0_f32;
    let foot_h = 24.0_f32;
    let total_h = hdr_h + grid_h + foot_h;

    let (rect, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return false;
    }

    let painter = ui.painter_at(rect);
    let rule_stroke = Stroke::new(1.0_f32, p.surface1);

    let hdr_rect = Rect::from_min_size(rect.min, vec2(w, hdr_h));
    let grid_rect = Rect::from_min_size(pos2(rect.left(), hdr_rect.bottom()), vec2(w, grid_h));
    let foot_rect = Rect::from_min_size(pos2(rect.left(), grid_rect.bottom()), vec2(w, foot_h));

    // =========================================================================
    // 1. Top Micro-Strip (`PERFLITE` left, uptime + 6px status dot right)
    // =========================================================================
    {
        let cy = hdr_rect.center().y;
        paint_tracked_uppercase(
            &painter,
            pos2(hdr_rect.left() + 10.0, cy),
            "PERFLITE",
            &FontId::monospace(9.5),
            p.subtext0,
            1.2,
        );

        let dot_cx = hdr_rect.right() - 13.0;
        painter.circle_filled(pos2(dot_cx, cy), 3.0, status_dot_color(snap, p));

        let uptime_str = T::format_uptime(snap.uptime_sec);
        painter.text(
            pos2(dot_cx - 9.0, cy),
            Align2::RIGHT_CENTER,
            uptime_str,
            FontId::monospace(9.5),
            p.subtext0,
        );

        let y = hdr_rect.bottom().floor() - 0.5;
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], rule_stroke);
    }

    // =========================================================================
    // 2. Pixel-Perfect 2×2 Hairline Grid
    // =========================================================================
    let mid_x = grid_rect.center().x.round();
    let mid_y = grid_rect.center().y.round();

    let tl = Rect::from_min_max(grid_rect.min, pos2(mid_x, mid_y));
    let tr = Rect::from_min_max(pos2(mid_x, grid_rect.top()), pos2(grid_rect.right(), mid_y));
    let bl = Rect::from_min_max(pos2(grid_rect.left(), mid_y), pos2(mid_x, grid_rect.bottom()));
    let br = Rect::from_min_max(pos2(mid_x, mid_y), grid_rect.max);

    // Top-left: CPU
    let cpu_temp_str = snap
        .cpu_temp_c
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "--°C".to_owned());
    paint_kpi_cell(
        &painter,
        tl,
        "CPU",
        &cpu_temp_str,
        muted_or_hot_temp_color(snap.cpu_temp_c, p),
        snap.cpu_total,
        p.pink,
        p,
    );

    // Top-right: GPU
    let gpu_pct = if snap.dgpu_available {
        snap.dgpu_util
    } else {
        snap.igpu_util
    };
    let (gpu_meta, gpu_meta_col) = if snap.dgpu_available {
        let t_part = snap
            .dgpu_temp_c
            .map(|t| format!("{t:.0}°"))
            .unwrap_or_else(|| "--°".to_owned());
        let meta = match snap.dgpu_power_w {
            Some(w) => format!("{t_part} · {w:.0}W"),
            None => t_part,
        };
        (meta, muted_or_hot_temp_color(snap.dgpu_temp_c, p))
    } else {
        ("iGPU".to_owned(), p.subtext0)
    };
    paint_kpi_cell(
        &painter,
        tr,
        "GPU",
        &gpu_meta,
        gpu_meta_col,
        gpu_pct,
        p.mauve,
        p,
    );

    // Bottom-left: MEM
    let mem_meta = format!("{:.1}/{:.0}G", snap.ram_used_gb, snap.ram_total_gb);
    paint_kpi_cell(
        &painter,
        bl,
        "MEM",
        &mem_meta,
        p.subtext0,
        snap.ram_pct,
        p.teal,
        p,
    );

    // Bottom-right: NET (two clean right-aligned monospace rate rows)
    {
        let inner = br.shrink2(vec2(12.0, 10.0));
        let clip = painter.with_clip_rect(inner);
        let top_y = inner.top() + 5.5;

        clip.text(
            pos2(inner.left(), top_y),
            Align2::LEFT_CENTER,
            "NET",
            FontId::monospace(10.0),
            p.subtext0,
        );
        let ping_str = snap
            .net_ping_ms
            .map(|ms| format!("{ms:.0}ms"))
            .unwrap_or_else(|| "--".to_owned());
        clip.text(
            pos2(inner.right(), top_y),
            Align2::RIGHT_CENTER,
            ping_str,
            FontId::monospace(10.0),
            p.subtext0,
        );

        let dn_y = inner.top() + 32.0;
        let up_y = inner.top() + 52.0;

        clip.text(
            pos2(inner.left(), dn_y),
            Align2::LEFT_CENTER,
            "↓",
            FontId::monospace(11.5),
            p.subtext0,
        );
        clip.text(
            pos2(inner.right(), dn_y),
            Align2::RIGHT_CENTER,
            T::format_net_rate(snap.net_down_bps),
            FontId::monospace(13.5),
            p.text,
        );

        clip.text(
            pos2(inner.left(), up_y),
            Align2::LEFT_CENTER,
            "↑",
            FontId::monospace(10.5),
            p.subtext0,
        );
        clip.text(
            pos2(inner.right(), up_y),
            Align2::RIGHT_CENTER,
            T::format_net_rate(snap.net_up_bps),
            FontId::monospace(11.0),
            p.subtext0,
        );
    }

    // Crisp 1px interior grid crosshairs
    painter.line_segment(
        [pos2(mid_x + 0.5, grid_rect.top()), pos2(mid_x + 0.5, grid_rect.bottom())],
        rule_stroke,
    );
    painter.line_segment(
        [pos2(grid_rect.left(), mid_y + 0.5), pos2(grid_rect.right(), mid_y + 0.5)],
        rule_stroke,
    );

    // =========================================================================
    // 3. Bottom Quiet Footer (`1px` top hairline)
    // =========================================================================
    {
        let y = foot_rect.top().floor() + 0.5;
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], rule_stroke);

        let cy = foot_rect.center().y;
        let foot_font = FontId::monospace(10.0);

        let ssd_txt = format!(
            "SSD {} · {:.1}ms",
            T::format_disk_rate(snap.disk_read_bps + snap.disk_write_bps),
            snap.disk_latency_ms
        );
        painter.text(
            pos2(foot_rect.left() + 10.0, cy),
            Align2::LEFT_CENTER,
            ssd_txt,
            foot_font.clone(),
            p.subtext0,
        );

        let pwr_tag = if snap.battery.present {
            if snap.battery.ac_online && snap.battery.percent >= 99.0 {
                "AC".to_owned()
            } else {
                format!("{:.0}%", snap.battery.percent)
            }
        } else {
            "AC".to_owned()
        };

        let right_txt = if snap.dgpu_available {
            format!("VRAM {:.1}G · {pwr_tag}", snap.dgpu_vram_used_gb)
        } else {
            format!("iGPU {:.1}G · {pwr_tag}", snap.igpu_shared_gb)
        };
        painter.text(
            pos2(foot_rect.right() - 10.0, cy),
            Align2::RIGHT_CENTER,
            right_txt,
            foot_font,
            p.subtext0,
        );
    }

    false
}

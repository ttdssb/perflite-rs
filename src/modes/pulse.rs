//! Mode J: Calm Pulse — airy Linear-style focusable minimal sparkline card.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Rect,
    Sense, Stroke, StrokeKind,
};

use crate::i18n::Lang;
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::{self as T, Palette};
use crate::widgets::draw_minimal_wave;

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

/// Render Mode J · Calm Pulse (~336px wide).
/// Returns `true` if `state.pulse_focus` changed on click.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut changed = false;
    let focus = state.pulse_focus.min(2);
    if state.pulse_focus != focus {
        state.pulse_focus = focus;
    }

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

    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: 10,
            bottom: 8,
        })
        .show(ui, |ui| {
            let w = ui.available_width().max(260.0);

            // =================================================================
            // 1. Top 3 Equal-Width Clickable KPI Tabs (CPU / GPU / RAM)
            // =================================================================
            let tab_h = 46.0_f32;
            let gap = 6.0_f32;
            let tab_w = ((w - gap * 2.0) / 3.0).max(70.0);
            let (row_rect, _) = ui.allocate_exact_size(vec2(w, tab_h), Sense::hover());

            let tabs: [(u8, &str, f32, Color32); 3] = [
                (0, "CPU", cpu_pct, p.pink),
                (1, "GPU", gpu_pct, p.mauve),
                (2, "RAM", ram_pct, p.teal),
            ];

            for (idx, (tab_id, label, pct, accent)) in tabs.iter().enumerate() {
                let x = row_rect.left() + idx as f32 * (tab_w + gap);
                let tab_rect = Rect::from_min_size(pos2(x, row_rect.top()), vec2(tab_w, tab_h));
                let active = focus == *tab_id;

                let resp = ui.interact(
                    tab_rect,
                    ui.make_persistent_id(("pulse_kpi_tab", *tab_id)),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() && !active {
                    state.pulse_focus = *tab_id;
                    changed = true;
                }

                if ui.is_rect_visible(tab_rect) {
                    let painter = ui.painter_at(tab_rect);
                    let radius = CornerRadius::same(7);

                    if active {
                        painter.rect(
                            tab_rect,
                            radius,
                            p.surface0,
                            Stroke::new(1.0_f32, p.surface2),
                            StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        painter.rect_filled(
                            tab_rect,
                            radius,
                            T::with_alpha(p.surface0, if p.is_dark { 145 } else { 180 }),
                        );
                    }

                    let pad_l = tab_rect.left() + 10.0;
                    let top_y = tab_rect.top() + 13.0;
                    let bot_y = tab_rect.top() + 31.5;

                    // 5px accent dot + muted label
                    painter.circle_filled(pos2(pad_l + 2.5, top_y), 2.5, *accent);
                    let lbl_col = if active { p.subtext1 } else { p.subtext0 };
                    painter.text(
                        pos2(pad_l + 9.5, top_y),
                        Align2::LEFT_CENTER,
                        *label,
                        FontId::monospace(10.0),
                        lbl_col,
                    );

                    // 17px tabular percentage
                    let val_col = if active { p.text } else { p.subtext1 };
                    let num_g = painter.layout_no_wrap(
                        format!("{pct:.0}"),
                        FontId::monospace(17.0),
                        val_col,
                    );
                    let pct_g =
                        painter.layout_no_wrap("%".to_owned(), FontId::monospace(10.5), p.subtext0);
                    let nw = num_g.size().x;
                    let nh = num_g.size().y;
                    let ph = pct_g.size().y;
                    let ny = bot_y - nh * 0.5;

                    painter.galley(pos2(pad_l, ny), num_g, val_col);
                    painter.galley(
                        pos2(pad_l + nw + 1.5, ny + nh - ph - 2.0),
                        pct_g,
                        p.subtext0,
                    );
                }
            }

            // =================================================================
            // 2. Generous Borderless Minimal Wave Area (94px tall)
            // =================================================================
            ui.add_space(8.0);
            let active_focus = state.pulse_focus.min(2);
            match active_focus {
                0 => draw_minimal_wave(
                    ui,
                    94.0,
                    (&snap.hist_cpu, p.pink),
                    &[(&snap.hist_gpu, p.mauve), (&snap.hist_ram, p.teal)],
                    p,
                ),
                1 => draw_minimal_wave(
                    ui,
                    94.0,
                    (&snap.hist_gpu, p.mauve),
                    &[(&snap.hist_cpu, p.pink), (&snap.hist_ram, p.teal)],
                    p,
                ),
                _ => draw_minimal_wave(
                    ui,
                    94.0,
                    (&snap.hist_ram, p.teal),
                    &[(&snap.hist_cpu, p.pink), (&snap.hist_gpu, p.mauve)],
                    p,
                ),
            }

            // =================================================================
            // 3. Single-Line Adaptive Footer (below wave's 1px bottom hairline)
            // =================================================================
            ui.add_space(7.0);

            let (foot_rect, _) = ui.allocate_exact_size(vec2(w, 16.0), Sense::hover());
            if ui.is_rect_visible(foot_rect) {
                let painter = ui.painter_at(foot_rect);
                let cy = foot_rect.center().y;
                let font = FontId::monospace(10.5);

                let ping_str = snap
                    .net_ping_ms
                    .map(|ms| format!("{ms:.0}ms"))
                    .unwrap_or_else(|| "--ms".to_owned());
                let right_str = format!("↓{} · {ping_str}", format_compact_rate(snap.net_down_bps));

                let right_g = painter.layout_no_wrap(right_str, font.clone(), p.subtext0);
                let rw = right_g.size().x;
                let rh = right_g.size().y;
                painter.galley(pos2(foot_rect.right() - rw, cy - rh * 0.5), right_g, p.subtext0);

                let left_clip = painter.with_clip_rect(Rect::from_min_max(
                    foot_rect.min,
                    pos2((foot_rect.right() - rw - 8.0).max(foot_rect.left()), foot_rect.bottom()),
                ));

                match active_focus {
                    0 => {
                        let temp_str = snap
                            .cpu_temp_c
                            .map(|t| format!("{t:.0}°C"))
                            .unwrap_or_else(|| "--°C".to_owned());
                        let temp_col = match snap.cpu_temp_c {
                            Some(t) if t >= 70.0 => T::temp_color(Some(t), p),
                            _ => p.subtext0,
                        };
                        let clk_part = if snap.e_core_threads > 0 {
                            format!(" · P/E {:.1}/{:.1}G", snap.p_ghz, snap.e_ghz)
                        } else {
                            format!(" · {:.1}GHz", snap.cpu_ghz)
                        };
                        let tg = left_clip.layout_no_wrap(temp_str, font.clone(), temp_col);
                        let tw = tg.size().x;
                        left_clip.galley(pos2(foot_rect.left(), cy - tg.size().y * 0.5), tg, temp_col);
                        left_clip.text(
                            pos2(foot_rect.left() + tw, cy),
                            Align2::LEFT_CENTER,
                            clk_part,
                            font,
                            p.subtext0,
                        );
                    }
                    1 => {
                        if snap.dgpu_available {
                            let temp_str = snap
                                .dgpu_temp_c
                                .map(|t| format!("{t:.0}°C"))
                                .unwrap_or_else(|| "--°C".to_owned());
                            let temp_col = match snap.dgpu_temp_c {
                                Some(t) if t >= 70.0 => T::temp_color(Some(t), p),
                                _ => p.subtext0,
                            };
                            let pwr_str = snap
                                .dgpu_power_w
                                .map(|pw| format!("{pw:.0}W"))
                                .unwrap_or_else(|| "--W".to_owned());
                            let rest = format!(
                                " · {pwr_str} · VRAM {:.1}/{:.0}G",
                                snap.dgpu_vram_used_gb, snap.dgpu_vram_total_gb
                            );
                            let tg = left_clip.layout_no_wrap(temp_str, font.clone(), temp_col);
                            let tw = tg.size().x;
                            left_clip.galley(
                                pos2(foot_rect.left(), cy - tg.size().y * 0.5),
                                tg,
                                temp_col,
                            );
                            left_clip.text(
                                pos2(foot_rect.left() + tw, cy),
                                Align2::LEFT_CENTER,
                                rest,
                                font,
                                p.subtext0,
                            );
                        } else {
                            let shd_lbl = match lang {
                                Lang::Zh => "共享",
                                Lang::En => "Shared",
                            };
                            let left_str = format!(
                                "iGPU {:.0}% · {shd_lbl} {:.1}G",
                                snap.igpu_util, snap.igpu_shared_gb
                            );
                            left_clip.text(
                                pos2(foot_rect.left(), cy),
                                Align2::LEFT_CENTER,
                                left_str,
                                font,
                                p.subtext0,
                            );
                        }
                    }
                    _ => {
                        let cache_lbl = match lang {
                            Lang::Zh => "缓存",
                            Lang::En => "Cache",
                        };
                        let left_str = format!(
                            "{:.1}/{:.1}G · {cache_lbl} {:.1}G",
                            snap.ram_used_gb, snap.ram_total_gb, snap.ram_standby_gb
                        );
                        left_clip.text(
                            pos2(foot_rect.left(), cy),
                            Align2::LEFT_CENTER,
                            left_str,
                            font,
                            p.subtext0,
                        );
                    }
                }
            }
        });

    changed
}

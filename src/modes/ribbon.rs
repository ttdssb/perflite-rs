//! Mode G: Zen Ribbon — minimalist single-row telemetry capsule & nano badge.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Rect,
    Sense, Stroke,
};

use crate::i18n::{self as I, Lang};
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

/// Compact rate string without `/s` (e.g. `1.2M`, `140K`, `0K`) to keep ribbon ultra-sleek.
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

fn draw_micro_bar(
    painter: &egui::Painter,
    rect: Rect,
    fraction: f32,
    fill_col: Color32,
    p: &Palette,
) {
    let r = CornerRadius::same(1);
    painter.rect_filled(rect, r, p.surface0);
    let frac = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fw = (rect.width() * frac).min(rect.width());
    if fw >= 1.0 {
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(fw, rect.height())),
            r,
            fill_col,
        );
    }
}

/// Subtle borderless icon button that reveals a whisper-quiet hover surface.
fn quiet_icon_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    glyph: &str,
    tooltip: &str,
    p: &Palette,
) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id_salt), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if resp.hovered() {
            painter.rect_filled(rect, CornerRadius::same(4), p.surface0);
        }
        let col = if resp.hovered() { p.text } else { p.subtext0 };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(11.5),
            col,
        );
    }
    let clicked = resp.clicked();
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip);
    }
    clicked
}

/// Render Mode G · Zen Ribbon.
/// Returns `true` if `state.ribbon_compact` or `state.ribbon_detail` toggled.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut toggled = false;
    let gpu_pct = if snap.dgpu_available {
        snap.dgpu_util
    } else {
        snap.igpu_util
    };
    let dot_col = status_dot_color(snap, p);

    // =========================================================================
    // 1. Nano Badge (`state.ribbon_compact == true`, ~214px wide)
    // =========================================================================
    if state.ribbon_compact {
        Frame::new()
            .fill(Color32::TRANSPARENT)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                let w = ui.available_width().max(160.0);
                let h = 22.0_f32;
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());

                let btn_sz = 18.0_f32;
                let btn_rect = Rect::from_min_size(
                    pos2(rect.right() - btn_sz, rect.center().y - btn_sz * 0.5),
                    vec2(btn_sz, btn_sz),
                );

                if ui.is_rect_visible(rect) {
                    let painter = ui.painter_at(rect);
                    let cy = rect.center().y;

                    // Status dot (6px)
                    painter.circle_filled(pos2(rect.left() + 3.0, cy), 3.0, dot_col);

                    // Razor-clean metric sequence: C 18% · G 26% · M 72%
                    let lbl_font = FontId::monospace(10.0);
                    let val_font = FontId::monospace(11.0);
                    let sep_font = FontId::monospace(10.0);
                    let items: [(&str, String); 3] = [
                        ("C", format!("{:.0}%", snap.cpu_total)),
                        ("G", format!("{gpu_pct:.0}%")),
                        ("M", format!("{:.0}%", snap.ram_pct)),
                    ];

                    let mut x = rect.left() + 13.0;
                    let clip_painter = painter.with_clip_rect(Rect::from_min_max(
                        rect.min,
                        pos2(btn_rect.left() - 3.0, rect.bottom()),
                    ));

                    for (idx, (lbl, val)) in items.iter().enumerate() {
                        if idx > 0 {
                            let sep = clip_painter.layout_no_wrap(
                                "·".to_owned(),
                                sep_font.clone(),
                                p.overlay0,
                            );
                            let sep_w = sep.size().x;
                            clip_painter.galley(
                                pos2(x, cy - sep.size().y * 0.5),
                                sep,
                                p.overlay0,
                            );
                            x += sep_w + 4.5;
                        }
                        let lg = clip_painter.layout_no_wrap(
                            (*lbl).to_owned(),
                            lbl_font.clone(),
                            p.subtext0,
                        );
                        let lg_w = lg.size().x;
                        clip_painter.galley(pos2(x, cy - lg.size().y * 0.5), lg, p.subtext0);
                        x += lg_w + 2.5;

                        let vg = clip_painter.layout_no_wrap(
                            val.clone(),
                            val_font.clone(),
                            p.text,
                        );
                        let vg_w = vg.size().x;
                        clip_painter.galley(pos2(x, cy - vg.size().y * 0.5), vg, p.text);
                        x += vg_w + 4.5;
                    }
                }

                if quiet_icon_button(
                    ui,
                    btn_rect,
                    "ribbon_nano_expand",
                    "›",
                    I::tr(lang, "ribbon.nano_tip"),
                    p,
                ) {
                    state.ribbon_compact = false;
                    toggled = true;
                }
            });

        return toggled;
    }

    // =========================================================================
    // 2. Normal Zen Ribbon (~458px wide)
    // =========================================================================
    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(12, 7))
        .show(ui, |ui| {
            let w = ui.available_width().max(360.0);
            let bar_h = 22.0_f32;
            let (rect, _) = ui.allocate_exact_size(vec2(w, bar_h), Sense::hover());

            let btn_sz = 20.0_f32;
            let btn_rect = Rect::from_min_size(
                pos2(rect.right() - btn_sz, rect.center().y - btn_sz * 0.5),
                vec2(btn_sz, btn_sz),
            );

            if ui.is_rect_visible(rect) {
                let painter = ui.painter_at(rect);
                let cy = rect.center().y;

                // Status dot (7px)
                painter.circle_filled(pos2(rect.left() + 3.5, cy), 3.5, dot_col);

                // Allocate horizontal columns across [dot_end .. btn_left - 6]
                let content_l = rect.left() + 16.0;
                let content_r = (btn_rect.left() - 6.0).max(content_l + 200.0);
                let span = content_r - content_l;

                let div_slot = 15.0_f32;
                let cols_w = (span - div_slot * 3.0).max(160.0);

                // Proportional widths tuned for ~430px usable width:
                // CPU ~88px, GPU ~88px, RAM ~68px, NET ~95px
                let cpu_w = (cols_w * 0.258).floor();
                let gpu_w = (cols_w * 0.258).floor();
                let ram_w = (cols_w * 0.200).floor();
                let net_w = (cols_w - cpu_w - gpu_w - ram_w).max(60.0);

                let cpu_x = content_l;
                let div1_x = cpu_x + cpu_w + div_slot * 0.5;
                let gpu_x = cpu_x + cpu_w + div_slot;
                let div2_x = gpu_x + gpu_w + div_slot * 0.5;
                let ram_x = gpu_x + gpu_w + div_slot;
                let div3_x = ram_x + ram_w + div_slot * 0.5;
                let net_x = ram_x + ram_w + div_slot;

                let top_y = rect.top() + 7.5;
                let bar_y = rect.bottom() - 2.5;
                let lbl_font = FontId::monospace(10.0);
                let val_font = FontId::monospace(11.5);
                let temp_font = FontId::monospace(10.5);

                // Helper closure to paint a metric column (label + value + optional temp + 2px micro-bar)
                let draw_col = |x: f32,
                                col_w: f32,
                                label: &str,
                                val: &str,
                                temp: Option<(&str, Color32)>,
                                frac: f32,
                                bar_col: Color32| {
                    let clip = painter.with_clip_rect(Rect::from_min_max(
                        pos2(x, rect.top()),
                        pos2(x + col_w, rect.bottom()),
                    ));
                    let lg = clip.layout_no_wrap(label.to_owned(), lbl_font.clone(), p.subtext0);
                    let lg_w = lg.size().x;
                    clip.galley(pos2(x, top_y - lg.size().y * 0.5), lg, p.subtext0);

                    if let Some((t_str, t_col)) = temp {
                        clip.text(
                            pos2(x + lg_w + 5.0, top_y),
                            Align2::LEFT_CENTER,
                            val,
                            val_font.clone(),
                            p.text,
                        );
                        clip.text(
                            pos2(x + col_w, top_y),
                            Align2::RIGHT_CENTER,
                            t_str,
                            temp_font.clone(),
                            t_col,
                        );
                    } else {
                        clip.text(
                            pos2(x + col_w, top_y),
                            Align2::RIGHT_CENTER,
                            val,
                            val_font.clone(),
                            p.text,
                        );
                    }

                    let bar_rect = Rect::from_min_size(pos2(x, bar_y), vec2(col_w, 2.0));
                    draw_micro_bar(&painter, bar_rect, frac, bar_col, p);
                };

                // 1. CPU column
                let cpu_val = format!("{:.0}%", snap.cpu_total);
                let cpu_temp = snap
                    .cpu_temp_c
                    .map(|t| format!("{t:.0}°"))
                    .unwrap_or_else(|| "--".to_owned());
                draw_col(
                    cpu_x,
                    cpu_w,
                    "CPU",
                    &cpu_val,
                    Some((&cpu_temp, muted_or_hot_temp_color(snap.cpu_temp_c, p))),
                    snap.cpu_total / 100.0,
                    p.pink,
                );

                // 2. GPU column
                let gpu_val = format!("{gpu_pct:.0}%");
                let gpu_temp_opt = if snap.dgpu_available {
                    snap.dgpu_temp_c
                } else {
                    None
                };
                let gpu_temp = gpu_temp_opt
                    .map(|t| format!("{t:.0}°"))
                    .unwrap_or_else(|| "--".to_owned());
                draw_col(
                    gpu_x,
                    gpu_w,
                    "GPU",
                    &gpu_val,
                    Some((&gpu_temp, muted_or_hot_temp_color(gpu_temp_opt, p))),
                    gpu_pct / 100.0,
                    p.mauve,
                );

                // 3. RAM column
                let ram_val = format!("{:.1}G", snap.ram_used_gb);
                draw_col(
                    ram_x,
                    ram_w,
                    "RAM",
                    &ram_val,
                    None,
                    snap.ram_pct / 100.0,
                    p.teal,
                );

                // Vertical 1px hairlines (16px tall, centered vertically)
                let div_stroke = Stroke::new(1.0_f32, p.surface1);
                for dx in [div1_x, div2_x, div3_x] {
                    let x_px = dx.round() + 0.5;
                    painter.line_segment(
                        [pos2(x_px, cy - 8.0), pos2(x_px, cy + 8.0)],
                        div_stroke,
                    );
                }

                // 4. NET compact: ↓{down} (p.text 11px) + ↑{up} (p.subtext0 10.5px)
                let net_clip = painter.with_clip_rect(Rect::from_min_max(
                    pos2(net_x, rect.top()),
                    pos2(net_x + net_w, rect.bottom()),
                ));
                let dn_str = format!("↓{}", format_compact_rate(snap.net_down_bps));
                let up_str = format!("↑{}", format_compact_rate(snap.net_up_bps));
                let dn_galley =
                    net_clip.layout_no_wrap(dn_str, FontId::monospace(11.0), p.text);
                let up_galley =
                    net_clip.layout_no_wrap(up_str, FontId::monospace(10.5), p.subtext0);

                let dn_w = dn_galley.size().x;
                let dn_h = dn_galley.size().y;
                let up_h = up_galley.size().y;
                net_clip.galley(pos2(net_x, cy - dn_h * 0.5), dn_galley, p.text);
                net_clip.galley(
                    pos2(net_x + dn_w + 6.0, cy - up_h * 0.5),
                    up_galley,
                    p.subtext0,
                );
            }

            // Right-end subtle ▾/▴ detail toggle
            let glyph = if state.ribbon_detail { "▴" } else { "▾" };
            if quiet_icon_button(
                ui,
                btn_rect,
                "ribbon_detail_toggle",
                glyph,
                I::tr(lang, "ribbon.detail_tip"),
                p,
            ) {
                state.ribbon_detail = !state.ribbon_detail;
                toggled = true;
            }

            // =================================================================
            // 3. Optional Single-Line Quiet Detail Strip
            // =================================================================
            if state.ribbon_detail {
                ui.add_space(5.0);
                let (sep_rect, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
                if ui.is_rect_visible(sep_rect) {
                    let y = sep_rect.top().floor() + 0.5;
                    ui.painter().line_segment(
                        [pos2(sep_rect.left(), y), pos2(sep_rect.right(), y)],
                        Stroke::new(1.0_f32, p.surface1),
                    );
                }
                ui.add_space(5.0);

                let (det_rect, _) = ui.allocate_exact_size(vec2(w, 15.0), Sense::hover());
                if ui.is_rect_visible(det_rect) {
                    let painter = ui.painter_at(det_rect);
                    let font = FontId::monospace(10.5);
                    let cy = det_rect.center().y;

                    let pe_val = if snap.e_core_threads > 0 {
                        format!("{:.1}/{:.1}G", snap.p_ghz, snap.e_ghz)
                    } else {
                        format!("{:.1}GHz", snap.cpu_ghz)
                    };
                    let vram_pair = if snap.dgpu_available {
                        (
                            "VRAM",
                            format!("{:.1}/{:.0}G", snap.dgpu_vram_used_gb, snap.dgpu_vram_total_gb),
                        )
                    } else {
                        ("iGPU", format!("{:.0}%", snap.igpu_util))
                    };
                    let ssd_val = format_compact_rate(snap.disk_read_bps + snap.disk_write_bps);
                    let ping_val = snap
                        .net_ping_ms
                        .map(|ms| format!("{ms:.0}ms"))
                        .unwrap_or_else(|| "--ms".to_owned());

                    let mut segments: Vec<(&str, String)> = vec![
                        ("P/E", pe_val),
                        vram_pair,
                        ("SSD", ssd_val),
                        ("", ping_val),
                    ];
                    if snap.battery.present {
                        let bat_val = if snap.battery.ac_online && snap.battery.percent >= 99.0 {
                            "AC".to_owned()
                        } else {
                            format!("{:.0}%", snap.battery.percent)
                        };
                        segments.push(("BAT", bat_val));
                    }

                    let mut x = det_rect.left();
                    for (idx, (lbl, val)) in segments.iter().enumerate() {
                        if idx > 0 {
                            let sep =
                                painter.layout_no_wrap(" · ".to_owned(), font.clone(), p.overlay0);
                            let sw = sep.size().x;
                            painter.galley(pos2(x, cy - sep.size().y * 0.5), sep, p.overlay0);
                            x += sw;
                        }
                        if !lbl.is_empty() {
                            let lg = painter.layout_no_wrap(
                                format!("{lbl} "),
                                font.clone(),
                                p.subtext0,
                            );
                            let lw = lg.size().x;
                            painter.galley(pos2(x, cy - lg.size().y * 0.5), lg, p.subtext0);
                            x += lw;
                        }
                        let vg = painter.layout_no_wrap(val.clone(), font.clone(), p.text);
                        let vw = vg.size().x;
                        painter.galley(pos2(x, cy - vg.size().y * 0.5), vg, p.text);
                        x += vw;
                    }
                }
            }
        });

    toggled
}

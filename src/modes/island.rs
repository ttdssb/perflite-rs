//! Mode F: Kitty Dynamic Island (Animated interactive Catppuccin kitty + pill / expandable card).

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin,
    RichText, Sense, Stroke, Vec2,
};

use crate::i18n::{self as I, Lang};
use crate::modes::ModeState;
use crate::telemetry::{ProcessMetric, TelemetrySnapshot};
use crate::theme::{self as T, Palette};
use crate::widgets::{
    card_frame, draw_area_chart, draw_gradient_bar, draw_kitty_companion, draw_stacked_bar,
};

/// UTF-8 safe string truncation with ellipsis.
fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        let trimmed: String = collected.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{trimmed}…")
    } else {
        collected
    }
}

/// Draw circular expand/collapse (`▴` / `▾`) pill button on the right of the island capsule.
fn draw_circle_toggle(ui: &mut egui::Ui, expanded: bool, p: &Palette, lang: Lang) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let hovered = resp.hovered();

    let fill = if hovered {
        p.pink
    } else {
        T::with_alpha(p.surface0, if p.is_dark { 217 } else { 235 })
    };
    let stroke_col = T::with_alpha(p.pink, if p.is_dark { 120 } else { 180 });
    let glyph_col = if hovered { p.crust } else { p.pink };

    let painter = ui.painter();
    let center = rect.center();
    let radius = rect.width() * 0.5 - 0.5;
    painter.circle_filled(center, radius, fill);
    painter.circle_stroke(center, radius, Stroke::new(1.0_f32, stroke_col));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        if expanded { "▴" } else { "▾" },
        FontId::proportional(12.5),
        glyph_col,
    );

    resp.on_hover_text(I::tr(lang, "isl.tip_exp"))
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}

/// Compute the kitty's reactive witty status line or petting reaction.
fn kitty_mood_line(
    snap: &TelemetrySnapshot,
    state: &ModeState,
    cpu_temp_str: &str,
    gpu_pct: f32,
    lang: Lang,
) -> String {
    if state.kitty_pet_ticks > 0 {
        return match state.kitty_pet_count % 4 {
            0 => I::tr(lang, "isl.pet.0").to_string(),
            1 => I::tr(lang, "isl.pet.1").to_string(),
            2 => I::tr(lang, "isl.pet.2").to_string(),
            _ => match lang {
                Lang::Zh => format!("已经摸了 {} 次啦 ♥", state.kitty_pet_count),
                Lang::En => format!("Petted {} times already ♥", state.kitty_pet_count),
            },
        };
    }

    if snap.cpu_temp_c.is_some_and(|t| t >= 82.0) {
        match lang {
            Lang::Zh => format!("有点烫啦 ({cpu_temp_str}) · 注意散热哦!"),
            Lang::En => format!("Getting toasty ({cpu_temp_str}) · Watch temps!"),
        }
    } else if gpu_pct >= 70.0 {
        match lang {
            Lang::Zh => format!("显卡火力全开 ({gpu_pct:.0}%) · 冲鸭!"),
            Lang::En => format!("GPU full throttle ({gpu_pct:.0}%) · Go!"),
        }
    } else if snap.cpu_total >= 65.0 {
        match lang {
            Lang::Zh => format!("核心狂奔中 ({:.0}%) · 努力干活!", snap.cpu_total),
            Lang::En => format!("Cores sprinting ({:.0}%) · Busy!", snap.cpu_total),
        }
    } else if snap.cpu_total < 18.0 && gpu_pct < 20.0 {
        match lang {
            Lang::Zh => format!("惬意摸鱼中 · 核心凉爽 {cpu_temp_str}"),
            Lang::En => format!("Cozy idle · Cool {cpu_temp_str}"),
        }
    } else {
        let ghz = if snap.p_ghz > 0.0 {
            snap.p_ghz
        } else {
            snap.cpu_ghz
        };
        match lang {
            Lang::Zh => format!("轻快运转中 · {ghz:.1} GHz"),
            Lang::En => format!("Cruising smoothly · {ghz:.1} GHz"),
        }
    }
}

/// Render Mode F · Kitty Dynamic Island.
/// Returns `true` when `state.island_expanded` toggled so the app can resize the window.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut toggled = false;

    let cpu_temp_str = snap
        .cpu_temp_c
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "--°C".to_string());
    let gpu_temp_str = snap
        .dgpu_temp_c
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "--°C".to_string());
    let gpu_pwr_str = snap
        .dgpu_power_w
        .map(|w| format!("{w:.0}W"))
        .unwrap_or_else(|| "--W".to_string());
    let ping_str = snap
        .net_ping_ms
        .map(|ms| format!("{ms:.0}ms"))
        .unwrap_or_else(|| "--ms".to_string());
    let gpu_pct = if snap.dgpu_available {
        snap.dgpu_util
    } else {
        snap.igpu_util
    };

    // =========================================================================
    // 1. Dynamic Island Rounded Capsule Header (Always Visible)
    // =========================================================================
    let pill_fill = T::with_alpha(p.mantle, if p.is_dark { 230 } else { 245 });
    let pill_border = T::with_alpha(p.pink, if p.is_dark { 122 } else { 185 });

    Frame::new()
        .fill(pill_fill)
        .stroke(Stroke::new(1.0_f32, pill_border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            let capsule_w = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(capsule_w, 58.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                // Left: Animated Interactive Chibi Kitty
                if draw_kitty_companion(
                    ui,
                    56.0,
                    snap.cpu_total,
                    gpu_pct,
                    snap.cpu_temp_c,
                    state.anim_phase,
                    state.kitty_pet_ticks,
                    p,
                    lang,
                ) {
                    state.kitty_pet_ticks = 9;
                    state.kitty_pet_count = state.kitty_pet_count.saturating_add(1);
                }

                // Middle: Mood line + Row 1 (CPU | GPU) + Row 2 (RAM | NET + spark)
                let mid_w = (ui.available_width() - 36.0).max(150.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(mid_w, 56.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(mid_w);
                        ui.spacing_mut().item_spacing.y = 3.0;

                        // Witty mood or petting message
                        let mood_txt = kitty_mood_line(snap, state, &cpu_temp_str, gpu_pct, lang);
                        ui.add(
                            egui::Label::new(
                                RichText::new(mood_txt).color(p.pink).size(11.5).strong(),
                            )
                            .truncate(),
                        );

                        // Row 1: CPU % °C | GPU % °C
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(RichText::new("CPU").color(p.pink).size(11.5));
                            ui.label(
                                RichText::new(format!("{:.0}%", snap.cpu_total))
                                    .color(p.text)
                                    .size(12.0)
                                    .strong()
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new(&cpu_temp_str)
                                    .color(T::temp_color(snap.cpu_temp_c, p))
                                    .size(11.5)
                                    .monospace(),
                            );

                            ui.add_space(6.0);

                            ui.label(RichText::new("GPU").color(p.mauve).size(11.5));
                            ui.label(
                                RichText::new(format!("{gpu_pct:.0}%"))
                                    .color(p.text)
                                    .size(12.0)
                                    .strong()
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new(&gpu_temp_str)
                                    .color(T::temp_color(snap.dgpu_temp_c, p))
                                    .size(11.5)
                                    .monospace(),
                            );
                        });

                        // Row 2: RAM % | NET ↓ + mini CPU sparkline
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(RichText::new("RAM").color(p.teal).size(11.0));
                            ui.label(
                                RichText::new(format!("{:.0}%", snap.ram_pct))
                                    .color(p.text)
                                    .size(11.5)
                                    .strong()
                                    .monospace(),
                            );

                            ui.add_space(6.0);

                            ui.label(
                                RichText::new(format!("↓{}", T::format_net_rate(snap.net_down_bps)))
                                    .color(p.blue)
                                    .size(11.0)
                                    .monospace(),
                            );

                            ui.add_space(6.0);

                            let spark_w = ui.available_width().clamp(24.0, 58.0);
                            ui.allocate_ui(Vec2::new(spark_w, 14.0), |ui| {
                                draw_area_chart(
                                    ui,
                                    14.0,
                                    &[(&snap.hist_cpu, p.pink, 0.25)],
                                    0.0,
                                    100.0,
                                    false,
                                    false,
                                    p,
                                );
                            });
                        });
                    },
                );

                // Right: Circular ▴ / ▾ expand/collapse button
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if draw_circle_toggle(ui, state.island_expanded, p, lang) {
                        state.island_expanded = !state.island_expanded;
                        toggled = true;
                    }
                });
            });
        });

    if !state.island_expanded {
        return toggled;
    }

    ui.add_space(7.0);

    // =========================================================================
    // 2. Expandable Cozy Details Card
    // =========================================================================
    let detail_border = T::with_alpha(p.mauve, if p.is_dark { 97 } else { 166 });
    card_frame(p, 14.0, detail_border).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;

        // Dual CPU/GPU Activity Curve
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(I::tr(lang, "isl.curve"))
                    .color(p.text)
                    .size(11.5)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("━ GPU").color(p.mauve).size(10.5).monospace());
                ui.label(RichText::new("━ CPU").color(p.pink).size(10.5).monospace());
            });
        });
        draw_area_chart(
            ui,
            62.0,
            &[(&snap.hist_cpu, p.pink, 0.24), (&snap.hist_gpu, p.mauve, 0.16)],
            0.0,
            100.0,
            false,
            true,
            p,
        );

        // RAM Stacked Bar (Used + Standby)
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(I::tr(lang, "isl.ram"))
                    .color(p.teal)
                    .size(11.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{:.1} / {:.1} GB ({:.0}%)",
                        snap.ram_used_gb, snap.ram_total_gb, snap.ram_pct
                    ))
                    .color(p.text)
                    .size(11.0)
                    .monospace(),
                );
            });
        });
        let ram_tot = snap.ram_total_gb.max(0.1);
        let used_f = (snap.ram_used_gb / ram_tot).clamp(0.0, 1.0);
        let stby_f = (snap.ram_standby_gb / ram_tot).clamp(0.0, (1.0 - used_f).max(0.0));
        draw_stacked_bar(ui, 7.0, 3.5, &[(used_f, p.teal), (stby_f, p.blue)], p);

        // VRAM Gradient Bar + Power
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(I::tr(lang, "isl.vram"))
                    .color(p.mauve)
                    .size(11.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let vram_txt = if snap.dgpu_available {
                    format!(
                        "{:.2} / {:.0} GB · {gpu_pwr_str}",
                        snap.dgpu_vram_used_gb, snap.dgpu_vram_total_gb
                    )
                } else {
                    match lang {
                        Lang::Zh => format!("共享 {:.2} GB", snap.igpu_shared_gb),
                        Lang::En => format!("Shared {:.2} GB", snap.igpu_shared_gb),
                    }
                };
                ui.label(RichText::new(vram_txt).color(p.text).size(11.0).monospace());
            });
        });
        let vram_f = if snap.dgpu_vram_total_gb > 0.0 {
            (snap.dgpu_vram_used_gb / snap.dgpu_vram_total_gb).clamp(0.0, 1.0)
        } else {
            0.0
        };
        draw_gradient_bar(ui, 7.0, 3.5, vram_f, p.mauve, p.pink, p);

        // Quick SSD / NET / Ping Summary Line
        let io_txt = format!(
            "SSD {} · NET ↓{} ↑{} · {ping_str}",
            T::format_disk_rate(snap.disk_read_bps + snap.disk_write_bps),
            T::format_net_rate(snap.net_down_bps),
            T::format_net_rate(snap.net_up_bps)
        );
        ui.add(
            egui::Label::new(
                RichText::new(io_txt)
                    .color(p.subtext1)
                    .size(10.5)
                    .monospace(),
            )
            .truncate(),
        );

        // Subtle Horizontal Divider
        let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(
            sep_rect,
            CornerRadius::ZERO,
            T::with_alpha(p.surface2, if p.is_dark { 102 } else { 150 }),
        );

        // Top 3 Busy Processes
        ui.label(
            RichText::new(I::tr(lang, "isl.top3"))
                .color(p.subtext0)
                .size(11.0),
        );

        let mut top3: Vec<&ProcessMetric> = snap.processes.iter().collect();
        top3.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        top3.truncate(3);

        for idx in 0..3 {
            let row_col: Color32 = if idx == 0 { p.text } else { p.subtext1 };
            if let Some(pr) = top3.get(idx) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("• {}", truncate_chars(&pr.name, 18)))
                                .color(row_col)
                                .size(11.0)
                                .monospace(),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new(format!("MEM {:.2}G", pr.mem_gb))
                                .color(if pr.mem_gb >= 2.0 { p.teal } else { p.subtext0 })
                                .size(11.0)
                                .monospace(),
                        );
                        ui.label(
                            RichText::new(format!("CPU {:4.1}%", pr.cpu_pct))
                                .color(if pr.cpu_pct >= 20.0 { p.pink } else { row_col })
                                .size(11.0)
                                .monospace(),
                        );
                    });
                });
            } else {
                ui.label(RichText::new("• --").color(row_col).size(11.0).monospace());
            }
        }
    });

    toggled
}

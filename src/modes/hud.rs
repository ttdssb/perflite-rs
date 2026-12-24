//! Mode E: Tactical Game Overlay HUD (Vertical Corner HUD <-> Razor-Thin Horizontal Top Strip).

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText, Stroke,
    Vec2,
};

use crate::i18n::{self as I, Lang};
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::{self as T, Palette};
use crate::widgets::{draw_area_chart, draw_stacked_bar};

/// Render a tactical HUD frame with a crisp vertical accent stripe on its left edge.
#[allow(clippy::too_many_arguments)]
fn tactical_block<R>(
    ui: &mut egui::Ui,
    bg: Color32,
    border: Color32,
    stripe: Color32,
    stripe_w: f32,
    radius: u8,
    margin: Margin,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let resp = Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        });

    let r = resp.response.rect;
    let stripe_rect = Rect::from_min_max(
        egui::pos2(r.left() + 0.5, r.top() + 2.0),
        egui::pos2(r.left() + 0.5 + stripe_w, r.bottom() - 2.0),
    );
    ui.painter()
        .rect_filled(stripe_rect, CornerRadius::same(1), stripe);

    resp.inner
}

/// Compact pink-accented HUD orientation toggle button (`Strip` / `Corner`).
fn orient_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> bool {
    let btn = egui::Button::new(RichText::new(text).color(p.pink).size(10.5).strong())
        .fill(T::with_alpha(p.surface0, if p.is_dark { 205 } else { 225 }))
        .stroke(Stroke::new(
            1.0_f32,
            T::with_alpha(p.pink, if p.is_dark { 115 } else { 175 }),
        ))
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(0.0, 20.0));

    ui.add(btn)
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}

/// Render Mode E · Tactical Game Overlay HUD.
/// Returns `true` when `state.hud_horizontal` toggled so the app can resize the window.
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
    // 1. Horizontal Top Strip HUD (Razor-thin single-row overlay)
    // =========================================================================
    if state.hud_horizontal {
        let strip_bg = T::with_alpha(p.crust, if p.is_dark { 224 } else { 242 });
        let strip_border = T::with_alpha(p.mauve, if p.is_dark { 115 } else { 175 });
        let margin = Margin {
            left: 11,
            right: 8,
            top: 5,
            bottom: 5,
        };

        tactical_block(
            ui,
            strip_bg,
            strip_border,
            p.pink,
            3.0,
            5,
            margin,
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    // CPU
                    ui.label(RichText::new("CPU").color(p.pink).size(11.5).strong());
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

                    ui.add_space(7.0);

                    // GPU
                    ui.label(RichText::new("GPU").color(p.mauve).size(11.5).strong());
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
                    ui.label(
                        RichText::new(&gpu_pwr_str)
                            .color(p.peach)
                            .size(11.5)
                            .monospace(),
                    );

                    ui.add_space(7.0);

                    // VRAM
                    ui.label(RichText::new("VRAM").color(p.yellow).size(11.5).strong());
                    ui.label(
                        RichText::new(format!("{:.1}G", snap.dgpu_vram_used_gb))
                            .color(p.text)
                            .size(12.0)
                            .strong()
                            .monospace(),
                    );

                    ui.add_space(7.0);

                    // RAM
                    ui.label(RichText::new("RAM").color(p.teal).size(11.5).strong());
                    ui.label(
                        RichText::new(format!("{:.1}G", snap.ram_used_gb))
                            .color(p.text)
                            .size(12.0)
                            .strong()
                            .monospace(),
                    );

                    ui.add_space(7.0);

                    // NET
                    ui.label(RichText::new("NET").color(p.blue).size(11.5).strong());
                    ui.label(
                        RichText::new(format!("↓{}", T::format_net_rate(snap.net_down_bps)))
                            .color(p.text)
                            .size(12.0)
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(&ping_str)
                            .color(p.green)
                            .size(11.5)
                            .monospace(),
                    );

                    // Right-aligned Corner toggle button
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if orient_button(ui, I::tr(lang, "hud.to_vert"), p) {
                            state.hud_horizontal = false;
                            toggled = true;
                        }
                    });
                });
            },
        );

        return toggled;
    }

    // =========================================================================
    // 2. Vertical Tactical Corner HUD (Default)
    // =========================================================================
    let crust_bg = T::with_alpha(p.crust, if p.is_dark { 217 } else { 242 });
    let block_bg = T::with_alpha(p.mantle, if p.is_dark { 214 } else { 242 });
    let hdr_border = T::with_alpha(p.surface2, if p.is_dark { 115 } else { 175 });
    let blk_border = T::with_alpha(p.surface2, if p.is_dark { 90 } else { 155 });

    // 2.1 Tactical Status Header
    let (badge_txt, badge_col, badge_alpha) = if snap.cpu_temp_c.is_some_and(|t| t >= 84.0)
        || snap.dgpu_temp_c.is_some_and(|t| t >= 80.0)
        || snap.cpu_total >= 88.0
    {
        ("HIGH LOAD", p.red, 52u8)
    } else if snap.cpu_total >= 65.0 || gpu_pct >= 70.0 {
        ("BOOST", p.yellow, 46u8)
    } else {
        ("NOMINAL", p.green, 42u8)
    };

    tactical_block(
        ui,
        crust_bg,
        hdr_border,
        p.pink,
        3.0,
        4,
        Margin {
            left: 10,
            right: 8,
            top: 4,
            bottom: 4,
        },
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                Frame::new()
                    .fill(T::with_alpha(badge_col, badge_alpha))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(badge_txt)
                                .color(badge_col)
                                .size(10.5)
                                .strong()
                                .monospace(),
                        );
                    });

                ui.label(
                    RichText::new("RT-HUD")
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if orient_button(ui, I::tr(lang, "hud.to_horiz"), p) {
                        state.hud_horizontal = true;
                        toggled = true;
                    }
                });
            });
        },
    );

    ui.add_space(6.0);

    // 2.2 CPU Tactical Block
    tactical_block(
        ui,
        block_bg,
        blk_border,
        p.pink,
        2.5,
        4,
        Margin {
            left: 10,
            right: 8,
            top: 6,
            bottom: 6,
        },
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("CPU").color(p.pink).size(12.0).strong());
                let clk = if snap.e_core_threads > 0 {
                    format!("{:.1}/{:.1}G", snap.p_ghz, snap.e_ghz)
                } else {
                    format!("{:.1}GHz", snap.cpu_ghz)
                };
                ui.label(RichText::new(clk).color(p.subtext0).size(10.5).monospace());

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(format!("{:.0}%", snap.cpu_total))
                            .color(p.text)
                            .size(13.0)
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(&cpu_temp_str)
                            .color(T::temp_color(snap.cpu_temp_c, p))
                            .size(12.0)
                            .strong()
                            .monospace(),
                    );
                });
            });

            ui.add_space(4.0);
            let cpu_col = T::load_color(snap.cpu_total, p.pink, p);
            draw_stacked_bar(
                ui,
                5.0,
                2.0,
                &[((snap.cpu_total / 100.0).clamp(0.0, 1.0), cpu_col)],
                p,
            );
        },
    );

    ui.add_space(6.0);

    // 2.3 GPU Tactical Block
    tactical_block(
        ui,
        block_bg,
        blk_border,
        p.mauve,
        2.5,
        4,
        Margin {
            left: 10,
            right: 8,
            top: 6,
            bottom: 6,
        },
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("GPU").color(p.mauve).size(12.0).strong());
                let sub = if snap.dgpu_available {
                    format!("{gpu_pwr_str} · {}M", snap.dgpu_clock_mhz)
                } else {
                    format!("iGPU {:.0}%", snap.igpu_util)
                };
                ui.label(RichText::new(sub).color(p.subtext0).size(10.5).monospace());

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(format!("{gpu_pct:.0}%"))
                            .color(p.text)
                            .size(13.0)
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(&gpu_temp_str)
                            .color(T::temp_color(snap.dgpu_temp_c, p))
                            .size(12.0)
                            .strong()
                            .monospace(),
                    );
                });
            });

            ui.add_space(4.0);
            let gpu_col = T::load_color(gpu_pct, p.mauve, p);
            draw_stacked_bar(
                ui,
                5.0,
                2.0,
                &[((gpu_pct / 100.0).clamp(0.0, 1.0), gpu_col)],
                p,
            );

            ui.add_space(3.0);
            let vram_line = if snap.dgpu_available {
                let pstate = if snap.dgpu_pstate.is_empty() {
                    "--"
                } else {
                    snap.dgpu_pstate.as_str()
                };
                format!(
                    "VRAM {:.1}/{:.0}G · Enc/Dec {}/{}% · {pstate}",
                    snap.dgpu_vram_used_gb,
                    snap.dgpu_vram_total_gb,
                    snap.dgpu_enc_pct,
                    snap.dgpu_dec_pct
                )
            } else {
                match lang {
                    Lang::Zh => format!("共享显存 {:.2} GB", snap.igpu_shared_gb),
                    Lang::En => format!("Shared VRAM {:.2} GB", snap.igpu_shared_gb),
                }
            };
            ui.add(
                egui::Label::new(
                    RichText::new(vram_line)
                        .color(p.subtext1)
                        .size(10.5)
                        .monospace(),
                )
                .truncate(),
            );
        },
    );

    ui.add_space(6.0);

    // 2.4 Compact 2-Column Split: MEM | NET & SSD
    let split_margin = Margin {
        left: 9,
        right: 7,
        top: 5,
        bottom: 5,
    };
    ui.columns(2, |cols| {
        // Left: MEM
        tactical_block(
            &mut cols[0],
            block_bg,
            blk_border,
            p.teal,
            2.5,
            4,
            split_margin,
            |ui| {
                ui.set_min_height(48.0);
                ui.spacing_mut().item_spacing.y = 2.5;
                ui.label(RichText::new("MEM").color(p.teal).size(10.5).strong());
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{:.1}/{:.0}G ({:.0}%)",
                            snap.ram_used_gb, snap.ram_total_gb, snap.ram_pct
                        ))
                        .color(p.text)
                        .size(11.0)
                        .strong()
                        .monospace(),
                    )
                    .truncate(),
                );
                let ram2 = match lang {
                    Lang::Zh => format!(
                        "缓存 {:.1}G · 提交 {:.0}G",
                        snap.ram_standby_gb, snap.ram_commit_gb
                    ),
                    Lang::En => format!(
                        "Stby {:.1}G · Com {:.0}G",
                        snap.ram_standby_gb, snap.ram_commit_gb
                    ),
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(ram2)
                            .color(p.subtext0)
                            .size(10.0)
                            .monospace(),
                    )
                    .truncate(),
                );
            },
        );

        // Right: NET & SSD
        tactical_block(
            &mut cols[1],
            block_bg,
            blk_border,
            p.blue,
            2.5,
            4,
            split_margin,
            |ui| {
                ui.set_min_height(48.0);
                ui.spacing_mut().item_spacing.y = 2.5;
                ui.label(RichText::new("NET & SSD").color(p.blue).size(10.5).strong());
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "↓{} · {ping_str}",
                            T::format_net_rate(snap.net_down_bps)
                        ))
                        .color(p.text)
                        .size(11.0)
                        .strong()
                        .monospace(),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "SSD {} · {:.1}ms",
                            T::format_disk_rate(snap.disk_read_bps + snap.disk_write_bps),
                            snap.disk_latency_ms
                        ))
                        .color(p.subtext0)
                        .size(10.0)
                        .monospace(),
                    )
                    .truncate(),
                );
            },
        );
    });

    ui.add_space(6.0);

    // 2.5 Dual Oscilloscope Card (CPU Pink vs GPU Mauve)
    tactical_block(
        ui,
        block_bg,
        blk_border,
        p.lavender,
        2.5,
        4,
        Margin {
            left: 10,
            right: 8,
            top: 5,
            bottom: 6,
        },
        |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("DUAL OSCILLOSCOPE")
                        .color(p.subtext0)
                        .size(10.0)
                        .strong()
                        .monospace(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new("━ GPU").color(p.mauve).size(10.0).monospace());
                    ui.label(RichText::new("━ CPU").color(p.pink).size(10.0).monospace());
                });
            });
            ui.add_space(3.0);
            draw_area_chart(
                ui,
                58.0,
                &[(&snap.hist_cpu, p.pink, 0.20), (&snap.hist_gpu, p.mauve, 0.14)],
                0.0,
                100.0,
                false,
                true,
                p,
            );
        },
    );

    toggled
}

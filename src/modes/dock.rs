//! Mode A: Catppuccin Macchiato Acrylic Side-Dock (with collapsible Mini Strip).

use eframe::egui::{self, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke};

use crate::i18n::{self as I, Lang};
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::{self as T, Palette};
use crate::widgets as W;

fn fmt_temp(t: Option<f32>) -> String {
    match t {
        Some(v) => format!("{:.0}°C", v),
        None => "--°C".to_string(),
    }
}

fn draw_badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).size(10.5).monospace());
        });
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut layout_changed = false;
    Frame::NONE
        .inner_margin(Margin {
            left: 8,
            right: 8,
            top: 2,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            layout_changed = render_inner(ui, snap, state, p, lang);
        });
    layout_changed
}

fn render_inner(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut layout_changed = false;
    let c_temp_txt = fmt_temp(snap.cpu_temp_c);
    let g_temp_txt = fmt_temp(snap.dgpu_temp_c);
    let c_temp_col = T::temp_color(snap.cpu_temp_c, p);
    let g_temp_col = T::temp_color(snap.dgpu_temp_c, p);
    let border_subtle = T::with_alpha(p.surface2, if p.is_dark { 102 } else { 165 });

    // --- Collapsed Mini Strip ---
    if state.dock_mini {
        Frame::new()
            .fill(T::with_alpha(p.mantle, if p.is_dark { 200 } else { 236 }))
            .stroke(Stroke::new(1.0_f32, border_subtle))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new("CPU").color(p.pink).size(11.5).strong());
                    ui.label(
                        RichText::new(format!("{:.0}%", snap.cpu_total))
                            .color(p.text)
                            .size(11.5)
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(&c_temp_txt)
                            .color(c_temp_col)
                            .size(11.0)
                            .monospace(),
                    );
                    ui.add_space(6.0);

                    ui.label(RichText::new("GPU").color(p.mauve).size(11.5).strong());
                    ui.label(
                        RichText::new(format!("{:.0}%", snap.dgpu_util))
                            .color(p.text)
                            .size(11.5)
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(&g_temp_txt)
                            .color(g_temp_col)
                            .size(11.0)
                            .monospace(),
                    );
                    ui.add_space(6.0);

                    ui.label(RichText::new("RAM").color(p.teal).size(11.5).strong());
                    ui.label(
                        RichText::new(format!("{:.1}G", snap.ram_used_gb))
                            .color(p.text)
                            .size(11.5)
                            .strong()
                            .monospace(),
                    );
                    ui.add_space(6.0);

                    ui.label(RichText::new("NET").color(p.blue).size(11.5).strong());
                    ui.label(
                        RichText::new(format!("↓{}", T::format_net_rate(snap.net_down_bps)))
                            .color(p.text)
                            .size(11.5)
                            .strong()
                            .monospace(),
                    );
                });
            });
        return false;
    }

    // --- Full Comprehensive Side Dock ---
    ui.spacing_mut().item_spacing = egui::vec2(6.0, 8.0);

    // 1. CPU Card
    W::card_frame(p, 10.0, border_subtle).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;

        // Header
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new(format!("● CPU · {}", snap.cpu_short))
                    .color(p.pink)
                    .size(12.0)
                    .strong(),
            );
            let topo = if snap.e_core_threads > 0 {
                format!(
                    "{}P+{}E/{}T",
                    snap.p_core_threads / 2,
                    snap.e_core_threads,
                    snap.logical_threads
                )
            } else {
                format!("{}C/{}T", snap.physical_cores, snap.logical_threads)
            };
            draw_badge(ui, &topo, p.subtext0, T::with_alpha(p.surface0, 192));

            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:.0}%", snap.cpu_total))
                        .color(p.text)
                        .size(14.0)
                        .strong()
                        .monospace(),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&c_temp_txt)
                        .color(c_temp_col)
                        .size(12.0)
                        .strong()
                        .monospace(),
                );
            });
        });

        // 3 Pill Tiles
        let avail = ui.available_width();
        let gap = 6.0;
        let tile_w = ((avail - gap * 2.0) / 3.0).floor().max(64.0);
        let clk_val = if snap.e_core_threads > 0 {
            format!("{:.2}/{:.2}G", snap.p_ghz, snap.e_ghz)
        } else {
            format!("{:.2} GHz", snap.cpu_ghz)
        };
        let ctx_val = format!("{:.0}k/s", snap.ctx_switches_k);
        let irq_val = format!("{:.0}k/s", snap.interrupts_k);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            W::pill_tile(ui, "P-Core / E-Core", &clk_val, p.text, p, tile_w);
            W::pill_tile(ui, I::tr(lang, "dock.tile.ctx"), &ctx_val, p.teal, p, tile_w);
            W::pill_tile(
                ui,
                I::tr(lang, "dock.tile.irq"),
                &irq_val,
                p.lavender,
                p,
                tile_w,
            );
        });

        // Sub-header & Wave/Cores Toggle
        let sub_text = if snap.e_core_threads > 0 {
            match lang {
                Lang::Zh => format!(
                    "{} 线程热力条 (P均{:.0}% / E均{:.0}%)",
                    snap.logical_threads, snap.p_avg, snap.e_avg
                ),
                Lang::En => format!(
                    "{}T Heatmap (P:{:.0}% / E:{:.0}%)",
                    snap.logical_threads, snap.p_avg, snap.e_avg
                ),
            }
        } else {
            match lang {
                Lang::Zh => format!("{} 线程实时热力条", snap.logical_threads),
                Lang::En => format!("{}T Live Heatmap", snap.logical_threads),
            }
        };

        ui.horizontal(|ui| {
            ui.label(RichText::new(sub_text).color(p.subtext0).size(10.5));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let btn_txt = I::tr(
                    lang,
                    if state.dock_cpu_wave {
                        "dock.btn.threads"
                    } else {
                        "dock.btn.wave"
                    },
                );
                let btn = egui::Button::new(RichText::new(btn_txt).color(p.blue).size(10.5))
                    .fill(T::with_alpha(p.surface0, 192))
                    .stroke(Stroke::new(1.0_f32, T::with_alpha(p.blue, 102)))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(egui::vec2(0.0, 20.0));
                if ui.add(btn).clicked() {
                    state.dock_cpu_wave = !state.dock_cpu_wave;
                    layout_changed = true;
                }
            });
        });

        // Heatmap Grid or Smooth Area Curve
        if state.dock_cpu_wave {
            W::draw_area_chart(
                ui,
                48.0,
                &[(&snap.hist_cpu, p.pink, 0.28)],
                0.0,
                100.0,
                false,
                true,
                p,
            );
        } else {
            W::draw_hybrid_thread_grid(
                ui,
                2,
                16,
                40.0,
                &snap.per_thread,
                &snap.p_thread_flags,
                None,
                p,
            );
        }
    });

    // 2. Dual GPU Card
    W::card_frame(p, 10.0, border_subtle).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if snap.dgpu_available {
                ui.label(
                    RichText::new(format!("● {}", snap.dgpu_short))
                        .color(p.mauve)
                        .size(12.0)
                        .strong(),
                );
                draw_badge(
                    ui,
                    &format!("iGPU {:.0}%", snap.igpu_util),
                    p.blue,
                    T::with_alpha(p.blue, 42),
                );
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.0}%", snap.dgpu_util))
                            .color(p.text)
                            .size(14.0)
                            .strong()
                            .monospace(),
                    );
                    ui.add_space(4.0);
                    let pwr_txt = match snap.dgpu_power_w {
                        Some(w) => format!("{:.0}W", w),
                        None => "--W".to_string(),
                    };
                    ui.label(
                        RichText::new(pwr_txt)
                            .color(p.peach)
                            .size(11.5)
                            .monospace(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(&g_temp_txt)
                            .color(g_temp_col)
                            .size(12.0)
                            .strong()
                            .monospace(),
                    );
                });
            } else {
                ui.label(
                    RichText::new(I::tr(lang, "dock.igpu_title"))
                        .color(p.mauve)
                        .size(12.0)
                        .strong(),
                );
                draw_badge(ui, "Shared", p.blue, T::with_alpha(p.blue, 42));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.0}%", snap.igpu_util))
                            .color(p.text)
                            .size(14.0)
                            .strong()
                            .monospace(),
                    );
                });
            }
        });

        let v_frac = if snap.dgpu_available && snap.dgpu_vram_total_gb > 0.0 {
            (snap.dgpu_vram_used_gb / snap.dgpu_vram_total_gb).clamp(0.0, 1.0)
        } else {
            0.0
        };

        ui.horizontal(|ui| {
            ui.label(RichText::new(I::tr(lang, "dock.vram")).color(p.subtext0).size(10.5));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let vram_txt = if snap.dgpu_available {
                    format!(
                        "{:.2} / {:.1} GB ({:.0}%)",
                        snap.dgpu_vram_used_gb,
                        snap.dgpu_vram_total_gb,
                        v_frac * 100.0
                    )
                } else {
                    match lang {
                        Lang::Zh => format!("共享 {:.2} GB", snap.igpu_shared_gb),
                        Lang::En => format!("Shared {:.2} GB", snap.igpu_shared_gb),
                    }
                };
                ui.label(
                    RichText::new(vram_txt)
                        .color(p.text)
                        .size(11.0)
                        .monospace(),
                );
            });
        });

        W::draw_gradient_bar(ui, 7.0, 3.5, v_frac, p.mauve, p.pink, p);

        // 4 GPU Pill Tiles
        let avail = ui.available_width();
        let gap = 6.0;
        let tile_w = ((avail - gap * 3.0) / 4.0).floor().max(54.0);
        let (gclk, mclk, enc, ps) = if snap.dgpu_available {
            (
                format!("{}M", snap.dgpu_clock_mhz),
                format!("{}M", snap.dgpu_mem_clock_mhz),
                format!("{}/{}%", snap.dgpu_enc_pct, snap.dgpu_dec_pct),
                if snap.dgpu_pstate.is_empty() {
                    "--".to_string()
                } else {
                    snap.dgpu_pstate.clone()
                },
            )
        } else {
            (
                "--".to_string(),
                "--".to_string(),
                "--".to_string(),
                "--".to_string(),
            )
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            W::pill_tile(ui, I::tr(lang, "dock.tile.gclk"), &gclk, p.text, p, tile_w);
            W::pill_tile(
                ui,
                I::tr(lang, "dock.tile.mclk"),
                &mclk,
                p.lavender,
                p,
                tile_w,
            );
            W::pill_tile(ui, I::tr(lang, "dock.tile.enc"), &enc, p.teal, p, tile_w);
            W::pill_tile(
                ui,
                I::tr(lang, "dock.tile.pstate"),
                &ps,
                p.yellow,
                p,
                tile_w,
            );
        });
    });

    // 3. RAM & Swap Card
    W::card_frame(p, 10.0, border_subtle).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(I::tr(lang, "dock.ram_title"))
                    .color(p.teal)
                    .size(12.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{:.1} / {:.1} GB ({:.0}%)",
                        snap.ram_used_gb, snap.ram_total_gb, snap.ram_pct
                    ))
                    .color(p.text)
                    .size(12.0)
                    .strong()
                    .monospace(),
                );
            });
        });

        let tot = snap.ram_total_gb.max(0.1);
        let used_f = (snap.ram_used_gb / tot).clamp(0.0, 1.0);
        let stby_f = (snap.ram_standby_gb / tot).clamp(0.0, (1.0 - used_f).max(0.0));
        let mod_f = (snap.ram_modified_gb / tot).clamp(0.0, (1.0 - used_f - stby_f).max(0.0));
        W::draw_stacked_bar(
            ui,
            8.0,
            4.0,
            &[(used_f, p.teal), (stby_f, p.blue), (mod_f, p.mauve)],
            p,
        );

        let ram_detail = match lang {
            Lang::Zh => format!(
                "活跃 {:.1}G · 缓存 {:.1}G · 提交 {:.1}G · 分页 {:.1}G",
                snap.ram_used_gb, snap.ram_standby_gb, snap.ram_commit_gb, snap.swap_used_gb
            ),
            Lang::En => format!(
                "Use {:.1}G · Stby {:.1}G · Com {:.1}G · Swap {:.1}G",
                snap.ram_used_gb, snap.ram_standby_gb, snap.ram_commit_gb, snap.swap_used_gb
            ),
        };
        ui.label(
            RichText::new(ram_detail)
                .color(p.subtext0)
                .size(10.5)
                .monospace(),
        );
    });

    // 4. 2-Column Disk + Network Side-by-Side
    let avail = ui.available_width();
    let col_gap = 8.0;
    let left_w = ((avail - col_gap) * 0.5).floor().max(120.0);
    let right_w = (avail - col_gap - left_w).max(120.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = col_gap;

        // Left: NVMe Disk Card
        ui.vertical(|ui| {
            ui.set_width(left_w);
            W::card_frame(p, 10.0, border_subtle).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(96.0);
                ui.spacing_mut().item_spacing.y = 4.0;

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(I::tr(lang, "dock.disk_title"))
                            .color(p.yellow)
                            .size(12.0)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{:.0}% · {:.1}ms",
                                snap.disk_active_pct, snap.disk_latency_ms
                            ))
                            .color(p.subtext0)
                            .size(10.5)
                            .monospace(),
                        );
                    });
                });

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new(format!("R {}", T::format_disk_rate(snap.disk_read_bps)))
                            .color(p.green)
                            .size(11.0)
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(format!("W {}", T::format_disk_rate(snap.disk_write_bps)))
                            .color(p.peach)
                            .size(11.0)
                            .strong()
                            .monospace(),
                    );
                });

                for (idx, pt) in snap.partitions.iter().take(2).enumerate() {
                    ui.label(
                        RichText::new(format!(
                            "{} {:.0}/{:.0}G ({:.0}%)",
                            pt.mount, pt.used_gb, pt.total_gb, pt.percent
                        ))
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                    );
                    let col = if idx % 2 == 0 { p.blue } else { p.teal };
                    W::draw_stacked_bar(ui, 5.0, 2.5, &[(pt.percent / 100.0, col)], p);
                }
            });
        });

        // Right: Network Card
        ui.vertical(|ui| {
            ui.set_width(right_w);
            W::card_frame(p, 10.0, border_subtle).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(96.0);
                ui.spacing_mut().item_spacing.y = 4.0;

                ui.horizontal(|ui| {
                    let iface_short = truncate_chars(&snap.net_iface, 10);
                    let title = if snap.net_link_mbps > 0 {
                        format!("{} {}M", iface_short, snap.net_link_mbps)
                    } else if iface_short.is_empty() {
                        "NET".to_string()
                    } else {
                        iface_short
                    };
                    ui.label(RichText::new(title).color(p.blue).size(12.0).strong());
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let ping_txt = match snap.net_ping_ms {
                            Some(ms) => format!("{:.0}ms", ms),
                            None => "--ms".to_string(),
                        };
                        ui.label(
                            RichText::new(ping_txt)
                                .color(p.green)
                                .size(10.5)
                                .monospace(),
                        );
                    });
                });

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new(format!("↓{}", T::format_net_rate(snap.net_down_bps)))
                            .color(p.teal)
                            .size(11.0)
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(format!("↑{}", T::format_net_rate(snap.net_up_bps)))
                            .color(p.pink)
                            .size(11.0)
                            .strong()
                            .monospace(),
                    );
                });

                W::draw_area_chart(
                    ui,
                    34.0,
                    &[
                        (&snap.hist_net_dn, p.teal, 0.25),
                        (&snap.hist_net_up, p.pink, 0.16),
                    ],
                    0.0,
                    100.0,
                    true,
                    false,
                    p,
                );

                let net_foot = match lang {
                    Lang::Zh => format!(
                        "累计 {:.1}G/{:.1}G · TCP {}",
                        snap.net_rx_total_gb, snap.net_tx_total_gb, snap.net_tcp_conns
                    ),
                    Lang::En => format!(
                        "Tot {:.1}G/{:.1}G · TCP {}",
                        snap.net_rx_total_gb, snap.net_tx_total_gb, snap.net_tcp_conns
                    ),
                };
                ui.label(
                    RichText::new(net_foot)
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                );
            });
        });
    });

    // 5. Top 5 Sortable Process Table
    W::card_frame(p, 10.0, border_subtle).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let proc_title = match lang {
            Lang::Zh => format!(
                "进程排行 ({} 进程 · {} 线程)",
                snap.proc_count, snap.thread_count
            ),
            Lang::En => format!("Procs ({} · {}T)", snap.proc_count, snap.thread_count),
        };
        let _ = W::draw_process_table(
            ui,
            &proc_title,
            &snap.processes,
            5,
            false,
            &mut state.sort_by,
            p,
            lang,
        );
    });

    layout_changed
}

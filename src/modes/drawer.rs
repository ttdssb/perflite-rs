//! Mode C: VS Code Catppuccin StatusBar (pink-top bar) + 4-Tab Full Telemetry Drawer.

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

#[allow(clippy::too_many_arguments)]
fn draw_kpi_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    accent: Color32,
    right_txt: &str,
    right_col: Color32,
    val_txt: &str,
    sub_txt: &str,
    p: &Palette,
) {
    let border = T::with_alpha(p.surface2, if p.is_dark { 102 } else { 165 });
    ui.vertical(|ui| {
        ui.set_width(width);
        W::card_frame(p, 9.0, border).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(56.0);
            ui.spacing_mut().item_spacing.y = 2.0;

            ui.horizontal(|ui| {
                ui.label(RichText::new(title).color(accent).size(11.5).strong());
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(right_txt)
                            .color(right_col)
                            .size(11.5)
                            .strong()
                            .monospace(),
                    );
                });
            });
            ui.label(
                RichText::new(val_txt)
                    .color(p.text)
                    .size(16.0)
                    .strong()
                    .monospace(),
            );
            ui.label(
                RichText::new(sub_txt)
                    .color(p.subtext0)
                    .size(10.5)
                    .monospace(),
            );
        });
    });
}

fn draw_kv_row(ui: &mut egui::Ui, key: &str, val: &str, p: &Palette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).color(p.subtext0).size(11.0));
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(val)
                    .color(p.text)
                    .size(11.0)
                    .strong()
                    .monospace(),
            );
        });
    });
}

pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut toggled = false;
    Frame::NONE
        .inner_margin(Margin {
            left: 8,
            right: 8,
            top: 2,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            toggled = render_inner(ui, snap, state, p, lang);
        });
    toggled
}

fn render_inner(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut toggled = false;
    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);

    let c_t = fmt_temp(snap.cpu_temp_c);
    let g_t = fmt_temp(snap.dgpu_temp_c);
    let c_t_col = T::temp_color(snap.cpu_temp_c, p);
    let g_t_col = T::temp_color(snap.dgpu_temp_c, p);

    // =========================================================================
    // 1. Always-visible VS Code Pink-Top Status Strip
    // =========================================================================
    let bar_resp = Frame::new()
        .fill(T::with_alpha(p.mantle, if p.is_dark { 220 } else { 242 }))
        .stroke(Stroke::new(
            1.0_f32,
            T::with_alpha(p.mauve, if p.is_dark { 115 } else { 165 }),
        ))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Reactive inline cat
                let cat = if snap.cpu_temp_c.is_some_and(|t| t >= 84.0) {
                    "(=x_x=)"
                } else if snap.cpu_total >= 65.0 {
                    "(=•̀ω•́=)"
                } else {
                    "(=^･ω･^=)"
                };
                ui.label(
                    RichText::new(cat)
                        .color(p.pink)
                        .size(12.0)
                        .strong()
                        .monospace(),
                );
                ui.add_space(4.0);

                // CPU % °C + Mini Sparkline
                ui.label(RichText::new("CPU").color(p.pink).size(11.5).strong());
                ui.label(
                    RichText::new(format!("{:.0}%", snap.cpu_total))
                        .color(p.text)
                        .size(11.5)
                        .strong()
                        .monospace(),
                );
                ui.label(
                    RichText::new(&c_t)
                        .color(c_t_col)
                        .size(11.0)
                        .monospace(),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(48.0, 18.0),
                    Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_width(48.0);
                        W::draw_area_chart(
                            ui,
                            18.0,
                            &[(&snap.hist_cpu, p.pink, 0.25)],
                            0.0,
                            100.0,
                            false,
                            false,
                            p,
                        );
                    },
                );
                ui.add_space(4.0);

                // GPU % °C
                ui.label(RichText::new("GPU").color(p.mauve).size(11.5).strong());
                ui.label(
                    RichText::new(format!("{:.0}%", snap.dgpu_util))
                        .color(p.text)
                        .size(11.5)
                        .strong()
                        .monospace(),
                );
                ui.label(
                    RichText::new(&g_t)
                        .color(g_t_col)
                        .size(11.0)
                        .monospace(),
                );
                ui.add_space(4.0);

                // RAM
                ui.label(RichText::new("RAM").color(p.teal).size(11.5).strong());
                ui.label(
                    RichText::new(format!("{:.1}G", snap.ram_used_gb))
                        .color(p.text)
                        .size(11.5)
                        .strong()
                        .monospace(),
                );
                ui.add_space(4.0);

                // SSD
                ui.label(RichText::new("SSD").color(p.yellow).size(11.5).strong());
                ui.label(
                    RichText::new(T::format_disk_rate(
                        snap.disk_read_bps + snap.disk_write_bps,
                    ))
                    .color(p.text)
                    .size(11.5)
                    .strong()
                    .monospace(),
                );
                ui.add_space(4.0);

                // NET
                ui.label(RichText::new("NET").color(p.blue).size(11.5).strong());
                ui.label(
                    RichText::new(format!("↓{}", T::format_net_rate(snap.net_down_bps)))
                        .color(p.text)
                        .size(11.5)
                        .strong()
                        .monospace(),
                );
                ui.add_space(4.0);

                // Battery
                let bat_txt = if snap.battery.present {
                    if snap.battery.ac_online {
                        format!("⚡{:.0}%", snap.battery.percent)
                    } else {
                        format!("BAT {:.0}%", snap.battery.percent)
                    }
                } else {
                    "AC".to_string()
                };
                ui.label(
                    RichText::new(bat_txt)
                        .color(p.green)
                        .size(11.5)
                        .strong()
                        .monospace(),
                );

                // Right-aligned Collapse / Expand Pink Button
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_lbl = I::tr(
                        lang,
                        if state.drawer_open {
                            "drw.collapse"
                        } else {
                            "drw.expand"
                        },
                    );
                    let btn = egui::Button::new(
                        RichText::new(btn_lbl).color(p.base).size(11.5).strong(),
                    )
                    .fill(p.pink)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(5))
                    .min_size(egui::vec2(0.0, 23.0));
                    if ui.add(btn).clicked() {
                        state.drawer_open = !state.drawer_open;
                        toggled = true;
                    }
                });
            });
        })
        .response;

    // Paint signature 2px Pink top accent stripe along top border of status bar
    let bar_rect = bar_resp.rect;
    ui.painter().line_segment(
        [
            egui::pos2(bar_rect.left() + 8.0, bar_rect.top() + 1.0),
            egui::pos2(bar_rect.right() - 8.0, bar_rect.top() + 1.0),
        ],
        Stroke::new(2.0_f32, p.pink),
    );

    if !state.drawer_open {
        return toggled;
    }

    // =========================================================================
    // 2. Expandable 4-Tab Full Telemetry Drawer
    // =========================================================================
    let border_subtle = T::with_alpha(p.surface2, if p.is_dark { 108 } else { 165 });
    Frame::new()
        .fill(T::with_alpha(p.mantle, if p.is_dark { 184 } else { 230 }))
        .stroke(Stroke::new(1.0_f32, border_subtle))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);

            // Sub-tab bar + uptime line
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                const TAB_KEYS: [&str; 4] = ["drw.tab.0", "drw.tab.1", "drw.tab.2", "drw.tab.3"];
                for (idx, key) in TAB_KEYS.iter().enumerate() {
                    if W::chip_button(ui, I::tr(lang, key), state.drawer_tab == idx, p).clicked() {
                        state.drawer_tab = idx;
                    }
                }

                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let up = T::format_uptime(snap.uptime_sec);
                    let up_txt = match lang {
                        Lang::Zh => format!(
                            "{} · 运行 {} · {} 进程 · {} 线程",
                            snap.hostname, up, snap.proc_count, snap.thread_count
                        ),
                        Lang::En => format!(
                            "{} · Up {} · {} procs · {} thr",
                            snap.hostname, up, snap.proc_count, snap.thread_count
                        ),
                    };
                    ui.label(
                        RichText::new(up_txt)
                            .color(p.subtext0)
                            .size(10.5)
                            .monospace(),
                    );
                });
            });

            let pwr_s = match snap.dgpu_power_w {
                Some(w) => format!("{:.0}W", w),
                None => "--W".to_string(),
            };

            match state.drawer_tab.min(3) {
                // -------------------------------------------------------------
                // Tab 0: Overview (3x2 KPI Cards + 3-Channel Load Curve)
                // -------------------------------------------------------------
                0 => {
                    let avail = ui.available_width();
                    let gap = 8.0;
                    let card_w = ((avail - gap * 2.0) / 3.0).floor().max(150.0);

                    let cpu_sub = if snap.e_core_threads > 0 {
                        format!(
                            "P:{:.1}G · E:{:.1}G · {}T",
                            snap.p_ghz, snap.e_ghz, snap.logical_threads
                        )
                    } else {
                        format!("{:.2} GHz · {}T", snap.cpu_ghz, snap.logical_threads)
                    };
                    let gpu_sub = format!(
                        "VRAM {:.1}/{:.0}G · {} · iGPU {:.0}%",
                        snap.dgpu_vram_used_gb, snap.dgpu_vram_total_gb, pwr_s, snap.igpu_util
                    );
                    let ram_sub = match lang {
                        Lang::Zh => format!(
                            "缓存 {:.1}G · 提交 {:.1}G",
                            snap.ram_standby_gb, snap.ram_commit_gb
                        ),
                        Lang::En => format!(
                            "Stby {:.1}G · Com {:.1}G",
                            snap.ram_standby_gb, snap.ram_commit_gb
                        ),
                    };

                    // Row 1: CPU, GPU, RAM
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        draw_kpi_card(
                            ui,
                            card_w,
                            "CPU",
                            p.pink,
                            &c_t,
                            c_t_col,
                            &format!("{:.0}%", snap.cpu_total),
                            &cpu_sub,
                            p,
                        );
                        draw_kpi_card(
                            ui,
                            card_w,
                            I::tr(lang, "drw.kpi.gpu"),
                            p.mauve,
                            &g_t,
                            g_t_col,
                            &format!("{:.0}%", snap.dgpu_util),
                            &gpu_sub,
                            p,
                        );
                        draw_kpi_card(
                            ui,
                            card_w,
                            I::tr(lang, "drw.kpi.ram"),
                            p.teal,
                            &format!("{:.0}%", snap.ram_pct),
                            p.subtext0,
                            &format!("{:.1}/{:.1}G", snap.ram_used_gb, snap.ram_total_gb),
                            &ram_sub,
                            p,
                        );
                    });

                    let ssd_val = T::format_disk_rate(snap.disk_read_bps + snap.disk_write_bps);
                    let ssd_sub = format!(
                        "R:{} W:{} · {:.1}ms",
                        T::format_disk_rate(snap.disk_read_bps),
                        T::format_disk_rate(snap.disk_write_bps),
                        snap.disk_latency_ms
                    );
                    let net_ping = match snap.net_ping_ms {
                        Some(ms) => format!("{:.0}ms", ms),
                        None => "--ms".to_string(),
                    };
                    let net_val = format!("↓{}", T::format_net_rate(snap.net_down_bps));
                    let net_sub = format!(
                        "↑{} · TCP {}",
                        T::format_net_rate(snap.net_up_bps),
                        snap.net_tcp_conns
                    );
                    let sys_r = if snap.battery.ac_online {
                        "AC"
                    } else {
                        I::tr(lang, "drw.bat")
                    };
                    let sys_val = if snap.battery.present {
                        format!("{:.0}%", snap.battery.percent)
                    } else {
                        match lang {
                            Lang::Zh => format!("{} 进程", snap.proc_count),
                            Lang::En => format!("{} procs", snap.proc_count),
                        }
                    };
                    let sys_sub = match lang {
                        Lang::Zh => format!(
                            "句柄 {:.1}k · 线程 {}",
                            snap.handle_count_k, snap.thread_count
                        ),
                        Lang::En => format!(
                            "Handles {:.1}k · Thr {}",
                            snap.handle_count_k, snap.thread_count
                        ),
                    };

                    // Row 2: SSD, NET, SYS
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        draw_kpi_card(
                            ui,
                            card_w,
                            I::tr(lang, "drw.kpi.ssd"),
                            p.yellow,
                            &format!("{:.0}%", snap.disk_active_pct),
                            p.subtext0,
                            &ssd_val,
                            &ssd_sub,
                            p,
                        );
                        draw_kpi_card(
                            ui,
                            card_w,
                            I::tr(lang, "drw.kpi.net"),
                            p.blue,
                            &net_ping,
                            p.subtext0,
                            &net_val,
                            &net_sub,
                            p,
                        );
                        draw_kpi_card(
                            ui,
                            card_w,
                            I::tr(lang, "drw.kpi.sys"),
                            p.green,
                            sys_r,
                            p.subtext0,
                            &sys_val,
                            &sys_sub,
                            p,
                        );
                    });

                    // Synchronized 3-channel load curve
                    W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 4.0;

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(I::tr(lang, "drw.chart_title"))
                                    .color(p.text)
                                    .size(11.5)
                                    .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.label(RichText::new("━ RAM").color(p.teal).size(10.5));
                                ui.label(RichText::new("━ GPU").color(p.mauve).size(10.5));
                                ui.label(RichText::new("━ CPU").color(p.pink).size(10.5));
                            });
                        });

                        W::draw_area_chart(
                            ui,
                            92.0,
                            &[
                                (&snap.hist_cpu, p.pink, 0.22),
                                (&snap.hist_gpu, p.mauve, 0.16),
                                (&snap.hist_ram, p.teal, 0.0),
                            ],
                            0.0,
                            100.0,
                            false,
                            true,
                            p,
                        );
                    });
                }

                // -------------------------------------------------------------
                // Tab 1: CPU Threads (4 KPI tiles + 4x8 32-Thread Bar Grid)
                // -------------------------------------------------------------
                1 => {
                    let avail = ui.available_width();
                    let gap = 8.0;
                    let kpi_w = ((avail - gap * 3.0) / 4.0).floor().max(110.0);

                    let clk_val = if snap.e_core_threads > 0 {
                        format!("{:.2} / {:.2} GHz", snap.p_ghz, snap.e_ghz)
                    } else {
                        format!("{:.2} GHz", snap.cpu_ghz)
                    };
                    let temp_val = match snap.cpu_temp_c {
                        Some(t) => format!("{:.1}°C", t),
                        None => "N/A".to_string(),
                    };
                    let ctx_val = format!("{:.1} k/s", snap.ctx_switches_k);
                    let irq_val = format!("{:.1} k/s", snap.interrupts_k);

                    let kpis = [
                        (I::tr(lang, "drw.c.clk"), clk_val, p.pink),
                        (I::tr(lang, "drw.c.temp"), temp_val, p.peach),
                        (I::tr(lang, "drw.c.ctx"), ctx_val, p.teal),
                        (I::tr(lang, "drw.c.irq"), irq_val, p.blue),
                    ];

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (title, val, col) in &kpis {
                            ui.vertical(|ui| {
                                ui.set_width(kpi_w);
                                W::card_frame(p, 8.0, border_subtle).show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(RichText::new(*title).color(p.subtext0).size(10.5));
                                    ui.label(
                                        RichText::new(val)
                                            .color(*col)
                                            .size(12.5)
                                            .strong()
                                            .monospace(),
                                    );
                                });
                            });
                        }
                    });

                    // 4-col x up to 8 rows = 32 individual P/E bars
                    W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.0;

                        let hdr_txt = if snap.e_core_threads > 0 {
                            match lang {
                                Lang::Zh => format!(
                                    "{} · {} 线程 (P核均 {:.0}% / E核均 {:.0}%)",
                                    snap.cpu_short, snap.logical_threads, snap.p_avg, snap.e_avg
                                ),
                                Lang::En => format!(
                                    "{} · {} Threads (P-Avg {:.0}% / E-Avg {:.0}%)",
                                    snap.cpu_short, snap.logical_threads, snap.p_avg, snap.e_avg
                                ),
                            }
                        } else {
                            match lang {
                                Lang::Zh => format!(
                                    "{} · {} 线程实时占用",
                                    snap.cpu_short, snap.logical_threads
                                ),
                                Lang::En => format!(
                                    "{} · {} Logical Threads",
                                    snap.cpu_short, snap.logical_threads
                                ),
                            }
                        };
                        ui.label(RichText::new(hdr_txt).color(p.text).size(11.5).strong());

                        let thread_count = snap.per_thread.len().min(32);
                        let rows = (thread_count + 3) / 4;
                        let grid_avail = ui.available_width();
                        let col_gap = 10.0;
                        let cell_w = ((grid_avail - col_gap * 3.0) / 4.0).floor().max(100.0);
                        let lbl_w = 28.0;
                        let pct_w = 30.0;
                        let inner_gap = 4.0;
                        let bar_w = (cell_w - lbl_w - pct_w - inner_gap * 2.0).max(24.0);

                        for row in 0..rows {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;
                                for col in 0..4 {
                                    let idx = row * 4 + col;
                                    if idx >= thread_count {
                                        ui.allocate_space(egui::vec2(cell_w, 15.0));
                                        continue;
                                    }
                                    let v = snap.per_thread[idx];
                                    let is_p =
                                        snap.p_thread_flags.get(idx).copied().unwrap_or(true);
                                    let tag = format!("{}{:02}", if is_p { "P" } else { "E" }, idx);
                                    let tag_col = if is_p { p.pink } else { p.blue };
                                    let bar_col = T::thread_color(v, is_p, p);

                                    ui.allocate_ui_with_layout(
                                        egui::vec2(cell_w, 15.0),
                                        Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = inner_gap;
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(lbl_w, 15.0),
                                                Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(tag)
                                                            .color(tag_col)
                                                            .size(10.5)
                                                            .monospace(),
                                                    );
                                                },
                                            );
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(bar_w, 15.0),
                                                Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.set_width(bar_w);
                                                    W::draw_stacked_bar(
                                                        ui,
                                                        7.0,
                                                        2.5,
                                                        &[(v / 100.0, bar_col)],
                                                        p,
                                                    );
                                                },
                                            );
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(pct_w, 15.0),
                                                Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!("{:.0}%", v))
                                                            .color(p.text)
                                                            .size(10.5)
                                                            .monospace(),
                                                    );
                                                },
                                            );
                                        },
                                    );
                                }
                            });
                        }
                    });
                }

                // -------------------------------------------------------------
                // Tab 2: Dual GPU & Thermal
                // -------------------------------------------------------------
                2 => {
                    let avail = ui.available_width();
                    let gap = 8.0;
                    let half_w = ((avail - gap) * 0.5).floor().max(200.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;

                        // Left: dGPU Details
                        ui.vertical(|ui| {
                            ui.set_width(half_w);
                            W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.set_min_height(114.0);
                                ui.spacing_mut().item_spacing.y = 4.0;

                                let title1 = match lang {
                                    Lang::Zh => format!("独立显卡 · {}", snap.dgpu_short),
                                    Lang::En => format!("dGPU · {}", snap.dgpu_short),
                                };
                                ui.label(RichText::new(title1).color(p.mauve).size(12.0).strong());

                                draw_kv_row(
                                    ui,
                                    I::tr(lang, "drw.g.k0"),
                                    &format!("{:.0}% / {:.0}%", snap.dgpu_util, snap.dgpu_mem_ctrl),
                                    p,
                                );
                                draw_kv_row(
                                    ui,
                                    I::tr(lang, "drw.g.k1"),
                                    &format!(
                                        "{:.2} / {:.2} GB",
                                        snap.dgpu_vram_used_gb, snap.dgpu_vram_total_gb
                                    ),
                                    p,
                                );
                                draw_kv_row(
                                    ui,
                                    I::tr(lang, "drw.g.k2"),
                                    &format!(
                                        "{} / {} MHz",
                                        snap.dgpu_clock_mhz, snap.dgpu_mem_clock_mhz
                                    ),
                                    p,
                                );
                                draw_kv_row(
                                    ui,
                                    I::tr(lang, "drw.g.k3"),
                                    &format!("{} / {}", g_t, pwr_s),
                                    p,
                                );
                                draw_kv_row(
                                    ui,
                                    I::tr(lang, "drw.g.k4"),
                                    &format!("{}% / {}%", snap.dgpu_enc_pct, snap.dgpu_dec_pct),
                                    p,
                                );
                            });
                        });

                        // Right: iGPU & Power/Battery Details
                        ui.vertical(|ui| {
                            ui.set_width(avail - gap - half_w);
                            W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.set_min_height(114.0);
                                ui.spacing_mut().item_spacing.y = 4.0;

                                ui.label(
                                    RichText::new(I::tr(lang, "drw.g.title2"))
                                        .color(p.blue)
                                        .size(12.0)
                                        .strong(),
                                );

                                draw_kv_row(
                                    ui,
                                    I::tr(lang, "drw.g.r0"),
                                    &format!("{:.1}%", snap.igpu_util),
                                    p,
                                );
                                draw_kv_row(
                                    ui,
                                    I::tr(lang, "drw.g.r1"),
                                    &format!("{:.2} GB", snap.igpu_shared_gb),
                                    p,
                                );
                                let cpu_tz = match snap.cpu_temp_c {
                                    Some(t) => format!("{:.1}°C", t),
                                    None => "N/A".to_string(),
                                };
                                draw_kv_row(ui, I::tr(lang, "drw.g.r2"), &cpu_tz, p);

                                let bat_status = if snap.battery.present {
                                    let st = if snap.battery.ac_online {
                                        I::tr(lang, "drw.g.ac").to_string()
                                    } else {
                                        match lang {
                                            Lang::Zh => format!("放电 {:.1}W", snap.battery.rate_w),
                                            Lang::En => {
                                                format!("Discharging {:.1}W", snap.battery.rate_w)
                                            }
                                        }
                                    };
                                    format!("{:.0}% ({})", snap.battery.percent, st)
                                } else {
                                    I::tr(lang, "drw.g.nobat").to_string()
                                };
                                draw_kv_row(ui, I::tr(lang, "drw.g.r3"), &bat_status, p);

                                let pstate = if snap.dgpu_pstate.is_empty() {
                                    "N/A"
                                } else {
                                    snap.dgpu_pstate.as_str()
                                };
                                draw_kv_row(ui, I::tr(lang, "drw.g.r4"), pstate, p);
                            });
                        });
                    });

                    // Dual Thermal Curve (30°C - 100°C)
                    W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 4.0;

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(I::tr(lang, "drw.g.temp_chart"))
                                    .color(p.text)
                                    .size(11.5)
                                    .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.label(RichText::new("━ GPU °C").color(p.mauve).size(10.5));
                                ui.label(RichText::new("━ CPU °C").color(p.pink).size(10.5));
                            });
                        });

                        W::draw_area_chart(
                            ui,
                            84.0,
                            &[
                                (&snap.hist_cpu_temp, p.pink, 0.22),
                                (&snap.hist_gpu_temp, p.mauve, 0.16),
                            ],
                            30.0,
                            100.0,
                            false,
                            true,
                            p,
                        );
                    });
                }

                // -------------------------------------------------------------
                // Tab 3: Procs / I/O (6-row PID table + Disk & Net cards)
                // -------------------------------------------------------------
                _ => {
                    W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let _ = W::draw_process_table(
                            ui,
                            I::tr(lang, "drw.p.top6"),
                            &snap.processes,
                            6,
                            true,
                            &mut state.sort_by,
                            p,
                            lang,
                        );
                    });

                    let avail = ui.available_width();
                    let gap = 8.0;
                    let half_w = ((avail - gap) * 0.5).floor().max(200.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;

                        // Left: Disk Partitions & IOPS
                        ui.vertical(|ui| {
                            ui.set_width(half_w);
                            W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.set_min_height(54.0);
                                ui.spacing_mut().item_spacing.y = 4.0;

                                ui.label(
                                    RichText::new(I::tr(lang, "drw.p.disk_t"))
                                        .color(p.yellow)
                                        .size(11.5)
                                        .strong(),
                                );
                                let parts_s = snap
                                    .partitions
                                    .iter()
                                    .take(3)
                                    .map(|pt| {
                                        format!(
                                            "{} {:.0}/{:.0}G ({:.0}%)",
                                            pt.mount, pt.used_gb, pt.total_gb, pt.percent
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("  |  ");
                                let l1 = if parts_s.is_empty() {
                                    I::tr(lang, "drw.p.nopart").to_string()
                                } else {
                                    parts_s
                                };
                                let r_s = T::format_disk_rate(snap.disk_read_bps);
                                let w_s = T::format_disk_rate(snap.disk_write_bps);
                                let l2 = match lang {
                                    Lang::Zh => format!(
                                        "活跃 {:.0}% · R {} ({} IOPS) · W {} ({} IOPS) · {:.1}ms",
                                        snap.disk_active_pct,
                                        r_s,
                                        snap.disk_read_iops,
                                        w_s,
                                        snap.disk_write_iops,
                                        snap.disk_latency_ms
                                    ),
                                    Lang::En => format!(
                                        "Act {:.0}% · R {} ({} IOPS) · W {} ({} IOPS) · {:.1}ms",
                                        snap.disk_active_pct,
                                        r_s,
                                        snap.disk_read_iops,
                                        w_s,
                                        snap.disk_write_iops,
                                        snap.disk_latency_ms
                                    ),
                                };
                                ui.label(
                                    RichText::new(l1).color(p.subtext1).size(10.5).monospace(),
                                );
                                ui.label(
                                    RichText::new(l2).color(p.subtext1).size(10.5).monospace(),
                                );
                            });
                        });

                        // Right: Network & Sockets
                        ui.vertical(|ui| {
                            ui.set_width(avail - gap - half_w);
                            W::card_frame(p, 9.0, border_subtle).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.set_min_height(54.0);
                                ui.spacing_mut().item_spacing.y = 4.0;

                                ui.label(
                                    RichText::new(I::tr(lang, "drw.p.net_t"))
                                        .color(p.blue)
                                        .size(11.5)
                                        .strong(),
                                );
                                let l1 = format!(
                                    "{} ({}Mbps) · ↓{} ↑{}",
                                    snap.net_iface,
                                    snap.net_link_mbps,
                                    T::format_net_rate(snap.net_down_bps),
                                    T::format_net_rate(snap.net_up_bps)
                                );
                                let l2 = match (lang, snap.net_ping_ms) {
                                    (Lang::Zh, Some(ping)) => format!(
                                        "累计 ↓{:.2}G ↑{:.2}G · TCP {} / UDP {} · Ping {:.0}ms",
                                        snap.net_rx_total_gb,
                                        snap.net_tx_total_gb,
                                        snap.net_tcp_conns,
                                        snap.net_udp_conns,
                                        ping
                                    ),
                                    (Lang::En, Some(ping)) => format!(
                                        "Tot ↓{:.2}G ↑{:.2}G · TCP {} / UDP {} · Ping {:.0}ms",
                                        snap.net_rx_total_gb,
                                        snap.net_tx_total_gb,
                                        snap.net_tcp_conns,
                                        snap.net_udp_conns,
                                        ping
                                    ),
                                    (Lang::Zh, None) => format!(
                                        "累计 ↓{:.2}G ↑{:.2}G · TCP {} / UDP {}",
                                        snap.net_rx_total_gb,
                                        snap.net_tx_total_gb,
                                        snap.net_tcp_conns,
                                        snap.net_udp_conns
                                    ),
                                    (Lang::En, None) => format!(
                                        "Tot ↓{:.2}G ↑{:.2}G · TCP {} / UDP {}",
                                        snap.net_rx_total_gb,
                                        snap.net_tx_total_gb,
                                        snap.net_tcp_conns,
                                        snap.net_udp_conns
                                    ),
                                };
                                ui.label(
                                    RichText::new(l1).color(p.subtext1).size(10.5).monospace(),
                                );
                                ui.label(
                                    RichText::new(l2).color(p.subtext1).size(10.5).monospace(),
                                );
                            });
                        });
                    });
                }
            }
        });

    toggled
}

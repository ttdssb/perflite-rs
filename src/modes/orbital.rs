//! Mode B: Orbital Pixel-CRT Console (retro terminal-style hardware monitor).

use eframe::egui::{self, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke};

use crate::i18n::{self as I, Lang};
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::{self as T, Palette};
use crate::widgets as W;

fn pixel_box(p: &Palette, accent: Color32) -> Frame {
    W::card_frame(p, 5.0, T::with_alpha(accent, if p.is_dark { 112 } else { 168 }))
}

fn bucket_avg(vals: &[f32], buckets: usize) -> Vec<f32> {
    if vals.is_empty() {
        return vec![0.0; buckets];
    }
    let n = vals.len();
    if n <= buckets {
        let mut out = vals.to_vec();
        out.resize(buckets, 0.0);
        return out;
    }
    let mut out = Vec::with_capacity(buckets);
    let step = n as f32 / buckets as f32;
    for i in 0..buckets {
        let a = (i as f32 * step) as usize;
        let b = (((i + 1) as f32 * step) as usize).max(a + 1).min(n);
        let slice = &vals[a..b];
        let sum: f32 = slice.iter().copied().sum();
        out.push(sum / slice.len().max(1) as f32);
    }
    out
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
    let body_resp = Frame::NONE
        .inner_margin(Margin {
            left: 8,
            right: 8,
            top: 2,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);

        let c_t = snap.cpu_temp_c;
        let g_t = snap.dgpu_temp_c;
        let (cat_art, thermal_txt, thermal_col) =
            if c_t.is_some_and(|t| t >= 84.0) || g_t.is_some_and(|t| t >= 80.0) {
                (" /\\_/\\\n( x_x )", "HIGH THERMAL", p.red)
            } else if snap.cpu_total >= 62.0 || c_t.is_some_and(|t| t >= 70.0) {
                (" /\\_/\\\n( •̀_•́ )", "BOOST ACTIVE", p.yellow)
            } else {
                (" /\\_/\\\n( o.o )", "THERMAL OK", p.green)
            };

        // --- 1. Retro Space Station Status Header ---
        Frame::new()
            .fill(T::with_alpha(p.crust, if p.is_dark { 204 } else { 236 }))
            .stroke(Stroke::new(
                1.0_f32,
                T::with_alpha(p.blue, if p.is_dark { 115 } else { 168 }),
            ))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    // 2-line reactive ASCII cat
                    ui.label(
                        RichText::new(cat_art)
                            .color(p.pink)
                            .size(11.5)
                            .strong()
                            .monospace(),
                    );

                    // User@Host + System Status Line
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let user_up = if snap.username.is_empty() {
                                "USER".to_string()
                            } else {
                                snap.username.to_uppercase()
                            };
                            let host_up = if snap.hostname.is_empty() {
                                "HOST".to_string()
                            } else {
                                snap.hostname.to_uppercase()
                            };
                            ui.label(
                                RichText::new(user_up)
                                    .color(p.pink)
                                    .size(12.5)
                                    .strong()
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new("@")
                                    .color(p.overlay0)
                                    .size(12.5)
                                    .strong()
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new(host_up)
                                    .color(p.blue)
                                    .size(12.5)
                                    .strong()
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new("  · ORBITAL MONITOR")
                                    .color(p.mauve)
                                    .size(12.5)
                                    .strong()
                                    .monospace(),
                            );
                        });

                        let bat_s = if snap.battery.present {
                            let mode = if snap.battery.ac_online { "AC" } else { "DC" };
                            if snap.battery.rate_w > 0.2 {
                                format!(
                                    "BAT {:.0}% {} ({:.1}W)",
                                    snap.battery.percent, mode, snap.battery.rate_w
                                )
                            } else {
                                format!("BAT {:.0}% {}", snap.battery.percent, mode)
                            }
                        } else {
                            "AC".to_string()
                        };
                        ui.label(
                            RichText::new(format!(
                                "UP {} · PROCS {} · THREADS {} · HANDLES {:.1}k · {}",
                                T::format_uptime(snap.uptime_sec),
                                snap.proc_count,
                                snap.thread_count,
                                snap.handle_count_k,
                                bat_s
                            ))
                            .color(p.subtext0)
                            .size(10.5)
                            .monospace(),
                        );
                    });

                    // Right-aligned thermal status pill + CRT Scanlines toggle
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        Frame::new()
                            .fill(T::with_alpha(thermal_col, 44))
                            .stroke(Stroke::new(1.0_f32, T::with_alpha(thermal_col, 130)))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(thermal_txt)
                                        .color(thermal_col)
                                        .size(10.5)
                                        .strong()
                                        .monospace(),
                                );
                            });

                        let crt_lbl = I::tr(
                            lang,
                            if state.orbital_crt {
                                "orb.crt_on"
                            } else {
                                "orb.crt_off"
                            },
                        );
                        if W::chip_button(ui, crt_lbl, state.orbital_crt, p).clicked() {
                            state.orbital_crt = !state.orbital_crt;
                        }
                    });
                });
            });

        // --- 2. Top Row: CPU (7) + Dual GPU (5) ---
        let avail = ui.available_width();
        let gap = 8.0;
        let top_left_w = ((avail - gap) * (7.0 / 12.0)).floor().max(260.0);
        let top_right_w = (avail - gap - top_left_w).max(200.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Left (7): CPU Box
            ui.vertical(|ui| {
                ui.set_width(top_left_w);
                pixel_box(p, p.pink).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(126.0);
                    ui.spacing_mut().item_spacing.y = 6.0;

                    let c_temp_s = match c_t {
                        Some(v) => format!("{:.1}°C", v),
                        None => "--°C".to_string(),
                    };
                    ui.label(
                        RichText::new(format!(
                            "CPU · {}  [{:.0}% · {}]",
                            snap.cpu_short, snap.cpu_total, c_temp_s
                        ))
                        .color(p.pink)
                        .size(12.0)
                        .strong()
                        .monospace(),
                    );

                    let inner_avail = ui.available_width();
                    let inner_gap = 10.0;
                    let hist_w = ((inner_avail - inner_gap) * (6.0 / 11.0))
                        .floor()
                        .max(120.0);
                    let pe_w = (inner_avail - inner_gap - hist_w).max(110.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = inner_gap;

                        // Pixel Block Histogram + Meta
                        ui.vertical(|ui| {
                            ui.set_width(hist_w);
                            ui.spacing_mut().item_spacing.y = 4.0;
                            W::draw_pixel_block_chart(ui, 78.0, &snap.hist_cpu, 24, p);
                            let meta = if snap.e_core_threads > 0 {
                                format!(
                                    "P:{:.2} E:{:.2}G · CTX {:.0}k · IRQ {:.0}k",
                                    snap.p_ghz,
                                    snap.e_ghz,
                                    snap.ctx_switches_k,
                                    snap.interrupts_k
                                )
                            } else {
                                format!(
                                    "CLK {:.2}G · CTX {:.0}k · IRQ {:.0}k",
                                    snap.cpu_ghz, snap.ctx_switches_k, snap.interrupts_k
                                )
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(meta)
                                        .color(p.subtext0)
                                        .size(9.5)
                                        .monospace(),
                                )
                                .truncate(),
                            );
                        });

                        // P-Core & E-Core 8-Bar Grids
                        ui.vertical(|ui| {
                            ui.set_width(pe_w);
                            ui.spacing_mut().item_spacing.y = 4.0;

                            let mut p_vals = Vec::new();
                            let mut e_vals = Vec::new();
                            for (i, &v) in snap.per_thread.iter().enumerate() {
                                let is_p = snap.p_thread_flags.get(i).copied().unwrap_or(true);
                                if is_p {
                                    p_vals.push(v);
                                } else {
                                    e_vals.push(v);
                                }
                            }
                            let p_bars = if !p_vals.is_empty() {
                                bucket_avg(&p_vals, 8)
                            } else {
                                bucket_avg(&snap.per_thread, 8)
                            };
                            let e_bars = if !e_vals.is_empty() {
                                bucket_avg(&e_vals, 8)
                            } else {
                                vec![0.0; 8]
                            };

                            ui.label(
                                RichText::new(format!(
                                    "P-Cores ({}T)  avg {:.0}%",
                                    p_vals.len(),
                                    snap.p_avg
                                ))
                                .color(p.pink)
                                .size(10.5)
                                .monospace(),
                            );
                            let p_labels: Vec<String> = (0..p_bars.len())
                                .map(|i| format!("P-Core #{}", i))
                                .collect();
                            let p_flags = vec![true; p_bars.len()];
                            W::draw_hybrid_thread_grid(
                                ui,
                                1,
                                8,
                                28.0,
                                &p_bars,
                                &p_flags,
                                Some(&p_labels),
                                p,
                            );

                            let e_lbl = if !e_vals.is_empty() {
                                format!("E-Cores ({}T)  avg {:.0}%", e_vals.len(), snap.e_avg)
                            } else {
                                "E-Cores (N/A)".to_string()
                            };
                            ui.label(RichText::new(e_lbl).color(p.blue).size(10.5).monospace());
                            let e_labels: Vec<String> = (0..e_bars.len())
                                .map(|i| format!("E-Grp #{}", i))
                                .collect();
                            let e_flags = vec![false; e_bars.len()];
                            W::draw_hybrid_thread_grid(
                                ui,
                                1,
                                8,
                                28.0,
                                &e_bars,
                                &e_flags,
                                Some(&e_labels),
                                p,
                            );
                        });
                    });
                });
            });

            // Right (5): Dual GPU Box
            ui.vertical(|ui| {
                ui.set_width(top_right_w);
                pixel_box(p, p.mauve).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(126.0);
                    ui.spacing_mut().item_spacing.y = 5.0;

                    let g_temp_s = match g_t {
                        Some(v) => format!("{:.0}°C", v),
                        None => "--°C".to_string(),
                    };
                    let pwr_s = match snap.dgpu_power_w {
                        Some(w) => format!("{:.1}W", w),
                        None => "--W".to_string(),
                    };
                    let pstate = if snap.dgpu_pstate.is_empty() {
                        "--"
                    } else {
                        snap.dgpu_pstate.as_str()
                    };

                    let gpu_name = if snap.dgpu_available && !snap.dgpu_short.is_empty() {
                        snap.dgpu_short.as_str()
                    } else {
                        "iGPU"
                    };
                    ui.label(
                        RichText::new(format!(
                            "GPU · {}  [{:.0}% · {}]",
                            gpu_name,
                            if snap.dgpu_available {
                                snap.dgpu_util
                            } else {
                                snap.igpu_util
                            },
                            g_temp_s
                        ))
                        .color(p.mauve)
                        .size(12.0)
                        .strong()
                        .monospace(),
                    );

                    ui.label(
                        RichText::new(format!(
                            "Core {:.0}% · Power {} · {}",
                            snap.dgpu_util, pwr_s, pstate
                        ))
                        .color(p.subtext1)
                        .size(10.5)
                        .monospace(),
                    );
                    W::draw_stacked_bar(ui, 7.0, 2.0, &[(snap.dgpu_util / 100.0, p.mauve)], p);

                    let v_frac = if snap.dgpu_vram_total_gb > 0.0 {
                        (snap.dgpu_vram_used_gb / snap.dgpu_vram_total_gb).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    ui.label(
                        RichText::new(format!(
                            "VRAM {:.2} / {:.1} GB ({:.0}%)",
                            snap.dgpu_vram_used_gb,
                            snap.dgpu_vram_total_gb,
                            v_frac * 100.0
                        ))
                        .color(p.pink)
                        .size(10.5)
                        .monospace(),
                    );
                    W::draw_gradient_bar(ui, 7.0, 2.0, v_frac, p.mauve, p.pink, p);

                    // 2x2 GPU stats grid
                    let g_avail = ui.available_width();
                    let g_col_w = ((g_avail - 8.0) * 0.5).floor().max(80.0);
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.vertical(|ui| {
                            ui.set_width(g_col_w);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new(format!(
                                    "Clk {}/{}M",
                                    snap.dgpu_clock_mhz, snap.dgpu_mem_clock_mhz
                                ))
                                .color(p.text)
                                .size(10.5)
                                .monospace(),
                            );
                            ui.label(
                                RichText::new(format!("MemCtrl {:.0}%", snap.dgpu_mem_ctrl))
                                    .color(p.lavender)
                                    .size(10.5)
                                    .monospace(),
                            );
                        });
                        ui.vertical(|ui| {
                            ui.set_width(g_col_w);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new(format!(
                                    "Enc/Dec {}%/{}%",
                                    snap.dgpu_enc_pct, snap.dgpu_dec_pct
                                ))
                                .color(p.teal)
                                .size(10.5)
                                .monospace(),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "iGPU {:.0}% ({:.1}G)",
                                    snap.igpu_util, snap.igpu_shared_gb
                                ))
                                .color(p.yellow)
                                .size(10.5)
                                .monospace(),
                            );
                        });
                    });
                });
            });
        });

        // --- 3. Bottom Row: MEM+IO (5) + Processes (7) ---
        let bot_left_w = ((avail - gap) * (5.0 / 12.0)).floor().max(220.0);
        let bot_right_w = (avail - gap - bot_left_w).max(260.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Left (5): MEM Box + Disk & Net Box
            ui.vertical(|ui| {
                ui.set_width(bot_left_w);
                ui.spacing_mut().item_spacing.y = 8.0;

                // MEM Box
                pixel_box(p, p.teal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 5.0;

                    ui.label(
                        RichText::new(format!(
                            "MEM · {:.1} / {:.1} GB ({:.0}%)",
                            snap.ram_used_gb, snap.ram_total_gb, snap.ram_pct
                        ))
                        .color(p.teal)
                        .size(12.0)
                        .strong()
                        .monospace(),
                    );

                    let tot = snap.ram_total_gb.max(0.1);
                    let uf = (snap.ram_used_gb / tot).clamp(0.0, 1.0);
                    let sf = (snap.ram_standby_gb / tot).clamp(0.0, (1.0 - uf).max(0.0));
                    let mf = (snap.ram_modified_gb / tot).clamp(0.0, (1.0 - uf - sf).max(0.0));
                    W::draw_stacked_bar(
                        ui,
                        9.0,
                        2.0,
                        &[(uf, p.teal), (sf, p.blue), (mf, p.mauve)],
                        p,
                    );

                    ui.label(
                        RichText::new(format!(
                            "Standby {:.1}G · Commit {:.1}/{:.0}G · Swap {:.1}G",
                            snap.ram_standby_gb,
                            snap.ram_commit_gb,
                            snap.ram_commit_limit_gb,
                            snap.swap_used_gb
                        ))
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                    );
                });

                // Disk & Net Box
                pixel_box(p, p.blue).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;

                    ui.label(
                        RichText::new(format!(
                            "SSD {:.0}% · R:{} W:{} · {:.1}ms",
                            snap.disk_active_pct,
                            T::format_disk_rate(snap.disk_read_bps),
                            T::format_disk_rate(snap.disk_write_bps),
                            snap.disk_latency_ms
                        ))
                        .color(p.yellow)
                        .size(11.0)
                        .strong()
                        .monospace(),
                    );

                    let p_txt = snap
                        .partitions
                        .iter()
                        .take(3)
                        .map(|pt| format!("{}{:.0}%", pt.mount, pt.percent))
                        .collect::<Vec<_>>()
                        .join(" ");
                    ui.label(
                        RichText::new(format!(
                            "IOPS {}/{} · {}",
                            snap.disk_read_iops, snap.disk_write_iops, p_txt
                        ))
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                    );

                    // Thin horizontal separator
                    let (sep_rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 5.0),
                        egui::Sense::hover(),
                    );
                    let y = sep_rect.center().y;
                    ui.painter().line_segment(
                        [egui::pos2(sep_rect.left(), y), egui::pos2(sep_rect.right(), y)],
                        Stroke::new(1.0_f32, T::with_alpha(p.surface2, 115)),
                    );

                    let iface_s = truncate_chars(&snap.net_iface, 8);
                    let ping_s = match snap.net_ping_ms {
                        Some(ms) => format!("{:.0}ms", ms),
                        None => "--ms".to_string(),
                    };
                    ui.label(
                        RichText::new(format!(
                            "{} ↓{} ↑{} · {}",
                            if iface_s.is_empty() { "NET" } else { &iface_s },
                            T::format_net_rate(snap.net_down_bps),
                            T::format_net_rate(snap.net_up_bps),
                            ping_s
                        ))
                        .color(p.blue)
                        .size(11.0)
                        .strong()
                        .monospace(),
                    );
                    ui.label(
                        RichText::new(format!(
                            "RX {:.2}G · TX {:.2}G · TCP {} · {}M",
                            snap.net_rx_total_gb,
                            snap.net_tx_total_gb,
                            snap.net_tcp_conns,
                            snap.net_link_mbps
                        ))
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                    );
                });
            });

            // Right (7): 6-Row PID Process Table Box
            ui.vertical(|ui| {
                ui.set_width(bot_right_w);
                pixel_box(p, p.green).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let _ = W::draw_process_table(
                        ui,
                        "PROCESSES",
                        &snap.processes,
                        6,
                        true,
                        &mut state.sort_by,
                        p,
                        lang,
                    );
                });
            });
        });
    })
    .response;

    if state.orbital_crt {
        W::draw_scanlines(ui.painter(), body_resp.rect, p);
    }

    false
}

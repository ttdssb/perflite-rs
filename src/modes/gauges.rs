//! Mode D: Neon Arc Gauges Cockpit (4 radial arc dials + live waveform + 3 telemetry pods).

use eframe::egui::{self, Align, Color32, Layout, RichText};

use crate::i18n::{self as I, Lang};
use crate::modes::ModeState;
use crate::telemetry::{ProcessMetric, TelemetrySnapshot};
use crate::theme::{self as T, Palette};
use crate::widgets::{card_frame, draw_arc_gauge, draw_area_chart, draw_stacked_bar};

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

/// Render Mode D · Neon Arc Gauges Cockpit.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    _state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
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

    // =========================================================================
    // 1. Hero 4-Gauge Cockpit Card
    // =========================================================================
    let hero_border = T::with_alpha(p.mauve, if p.is_dark { 97 } else { 166 });
    card_frame(p, 12.0, hero_border).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.columns(4, |cols| {
            // Dial 1: CPU (Pink -> Mauve)
            let cpu_alert = if snap.cpu_total >= 88.0
                || snap.cpu_temp_c.is_some_and(|t| t >= 84.0)
            {
                Some(p.red)
            } else {
                None
            };
            let cpu_foot = if snap.e_core_threads > 0 {
                format!("{:.1}/{:.1}G", snap.p_ghz, snap.e_ghz)
            } else {
                format!("{:.1}GHz", snap.cpu_ghz)
            };
            cols[0].vertical_centered(|ui| {
                draw_arc_gauge(
                    ui,
                    132.0,
                    "CPU",
                    snap.cpu_total,
                    &format!("{:.0}%", snap.cpu_total),
                    &cpu_temp_str,
                    &cpu_foot,
                    p.pink,
                    p.mauve,
                    cpu_alert,
                    p,
                );
            });

            // Dial 2: GPU (Mauve -> Blue)
            let gpu_pct = if snap.dgpu_available {
                snap.dgpu_util
            } else {
                snap.igpu_util
            };
            let gpu_alert = if gpu_pct >= 90.0
                || snap.dgpu_temp_c.is_some_and(|t| t >= 82.0)
            {
                Some(p.red)
            } else {
                None
            };
            let gpu_sub = if snap.dgpu_available {
                gpu_temp_str.as_str()
            } else {
                "iGPU"
            };
            let gpu_foot = if snap.dgpu_available {
                format!("{gpu_pwr_str} · {}M", snap.dgpu_clock_mhz)
            } else {
                match lang {
                    Lang::Zh => format!("共享 {:.1}G", snap.igpu_shared_gb),
                    Lang::En => format!("Shared {:.1}G", snap.igpu_shared_gb),
                }
            };
            cols[1].vertical_centered(|ui| {
                draw_arc_gauge(
                    ui,
                    132.0,
                    "GPU",
                    gpu_pct,
                    &format!("{gpu_pct:.0}%"),
                    gpu_sub,
                    &gpu_foot,
                    p.mauve,
                    p.blue,
                    gpu_alert,
                    p,
                );
            });

            // Dial 3: VRAM (Peach -> Pink)
            let vram_pct = if snap.dgpu_vram_total_gb > 0.0 {
                (snap.dgpu_vram_used_gb / snap.dgpu_vram_total_gb * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            let vram_sub = if snap.dgpu_available {
                format!(
                    "{:.1}/{:.0}G",
                    snap.dgpu_vram_used_gb, snap.dgpu_vram_total_gb
                )
            } else {
                "--".to_string()
            };
            let vram_foot = if snap.dgpu_available {
                let pstate = if snap.dgpu_pstate.is_empty() {
                    "--"
                } else {
                    snap.dgpu_pstate.as_str()
                };
                format!("{}M · {pstate}", snap.dgpu_mem_clock_mhz)
            } else {
                "N/A".to_string()
            };
            let vram_alert = if vram_pct >= 90.0 { Some(p.red) } else { None };
            cols[2].vertical_centered(|ui| {
                draw_arc_gauge(
                    ui,
                    132.0,
                    "VRAM",
                    vram_pct,
                    &format!("{vram_pct:.0}%"),
                    &vram_sub,
                    &vram_foot,
                    p.peach,
                    p.pink,
                    vram_alert,
                    p,
                );
            });

            // Dial 4: RAM (Teal -> Green)
            let ram_sub = format!("{:.1}/{:.0}G", snap.ram_used_gb, snap.ram_total_gb);
            let ram_foot = match lang {
                Lang::Zh => format!(
                    "缓存 {:.1}G · 提交 {:.0}G",
                    snap.ram_standby_gb, snap.ram_commit_gb
                ),
                Lang::En => format!(
                    "Stby {:.1}G · Com {:.0}G",
                    snap.ram_standby_gb, snap.ram_commit_gb
                ),
            };
            let ram_alert = if snap.ram_pct >= 88.0 {
                Some(p.peach)
            } else {
                None
            };
            cols[3].vertical_centered(|ui| {
                draw_arc_gauge(
                    ui,
                    132.0,
                    "RAM",
                    snap.ram_pct,
                    &format!("{:.0}%", snap.ram_pct),
                    &ram_sub,
                    &ram_foot,
                    p.teal,
                    p.green,
                    ram_alert,
                    p,
                );
            });
        });
    });

    ui.add_space(7.0);

    // =========================================================================
    // 2. Middle Synchronized Live Telemetry Trend Card
    // =========================================================================
    let std_border = T::with_alpha(p.surface2, if p.is_dark { 107 } else { 166 });
    card_frame(p, 11.0, std_border).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(
                RichText::new(I::tr(lang, "gauges.trend"))
                    .color(p.text)
                    .size(12.0)
                    .strong(),
            );
            let meta = format!(
                "{} · CTX {:.0}k/s · IRQ {:.0}k/s",
                snap.cpu_short, snap.ctx_switches_k, snap.interrupts_k
            );
            ui.add(
                egui::Label::new(
                    RichText::new(meta)
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                )
                .truncate(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("━ RAM").color(p.teal).size(10.5).monospace());
                ui.label(RichText::new("━ GPU").color(p.mauve).size(10.5).monospace());
                ui.label(RichText::new("━ CPU").color(p.pink).size(10.5).monospace());
            });
        });

        ui.add_space(4.0);
        draw_area_chart(
            ui,
            74.0,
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

    ui.add_space(7.0);

    // =========================================================================
    // 3. Bottom 3 Equal Telemetry Pods (NVMe / Network / Top 3 Procs)
    // =========================================================================
    let pod_min_h = 94.0;
    ui.columns(3, |cols| {
        // Pod 1: NVMe Storage
        card_frame(p, 10.0, std_border).show(&mut cols[0], |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(pod_min_h);
            ui.spacing_mut().item_spacing.y = 3.5;

            ui.label(
                RichText::new(I::tr(lang, "gauges.disk"))
                    .color(p.yellow)
                    .size(11.5)
                    .strong(),
            );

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

            let iops = snap.disk_read_iops.saturating_add(snap.disk_write_iops);
            let disk_sub = match lang {
                Lang::Zh => format!(
                    "活跃 {:.0}% · {:.1}ms · {} IOPS",
                    snap.disk_active_pct, snap.disk_latency_ms, iops
                ),
                Lang::En => format!(
                    "Act {:.0}% · {:.1}ms · {} IOPS",
                    snap.disk_active_pct, snap.disk_latency_ms, iops
                ),
            };
            ui.add(
                egui::Label::new(
                    RichText::new(disk_sub)
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                )
                .truncate(),
            );

            let parts_txt = if snap.partitions.is_empty() {
                "--".to_string()
            } else {
                snap.partitions
                    .iter()
                    .take(3)
                    .map(|pt| format!("{}{:.0}%", pt.mount, pt.percent))
                    .collect::<Vec<_>>()
                    .join("  ")
            };
            ui.add(
                egui::Label::new(
                    RichText::new(parts_txt)
                        .color(p.subtext1)
                        .size(10.5)
                        .monospace(),
                )
                .truncate(),
            );

            ui.add_space(4.0);
            let top_part_frac = snap
                .partitions
                .first()
                .map(|pt| (pt.percent / 100.0).clamp(0.0, 1.0))
                .unwrap_or(0.0);
            draw_stacked_bar(ui, 6.0, 3.0, &[(top_part_frac, p.blue)], p);
        });

        // Pod 2: Network
        card_frame(p, 10.0, std_border).show(&mut cols[1], |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(pod_min_h);
            ui.spacing_mut().item_spacing.y = 3.5;

            let net_title = if snap.net_link_mbps > 0 {
                format!(
                    "● {} {}M",
                    truncate_chars(&snap.net_iface, 10),
                    snap.net_link_mbps
                )
            } else {
                format!("● {}", truncate_chars(&snap.net_iface, 12))
            };
            ui.add(
                egui::Label::new(
                    RichText::new(net_title)
                        .color(p.blue)
                        .size(11.5)
                        .strong(),
                )
                .truncate(),
            );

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

            let ping_s = snap
                .net_ping_ms
                .map(|ms| format!("{ms:.0}ms"))
                .unwrap_or_else(|| "--ms".to_string());
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Ping {ping_s} · TCP {}", snap.net_tcp_conns))
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                )
                .truncate(),
            );

            let net_tot = match lang {
                Lang::Zh => format!(
                    "累计 ↓{:.1}G ↑{:.1}G",
                    snap.net_rx_total_gb, snap.net_tx_total_gb
                ),
                Lang::En => format!(
                    "Tot ↓{:.1}G ↑{:.1}G",
                    snap.net_rx_total_gb, snap.net_tx_total_gb
                ),
            };
            ui.add(
                egui::Label::new(
                    RichText::new(net_tot)
                        .color(p.subtext1)
                        .size(10.5)
                        .monospace(),
                )
                .truncate(),
            );

            draw_area_chart(
                ui,
                18.0,
                &[
                    (&snap.hist_net_dn, p.teal, 0.25),
                    (&snap.hist_net_up, p.pink, 0.14),
                ],
                0.0,
                100.0,
                true,
                false,
                p,
            );
        });

        // Pod 3: Top 3 Processes & Uptime
        card_frame(p, 10.0, std_border).show(&mut cols[2], |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(pod_min_h);
            ui.spacing_mut().item_spacing.y = 3.0;

            ui.label(
                RichText::new(I::tr(lang, "gauges.top3"))
                    .color(p.green)
                    .size(11.5)
                    .strong(),
            );

            let mut top3: Vec<&ProcessMetric> = snap.processes.iter().collect();
            top3.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
            top3.truncate(3);

            for idx in 0..3 {
                let row_col: Color32 = if idx == 0 { p.text } else { p.subtext1 };
                if let Some(pr) = top3.get(idx) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(truncate_chars(&pr.name, 11))
                                    .color(row_col)
                                    .size(10.5)
                                    .monospace(),
                            )
                            .truncate(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(
                                RichText::new(format!("{:.1}G", pr.mem_gb))
                                    .color(p.subtext0)
                                    .size(10.5)
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new(format!("{:4.1}%", pr.cpu_pct))
                                    .color(if pr.cpu_pct >= 20.0 { p.pink } else { row_col })
                                    .size(10.5)
                                    .monospace(),
                            );
                        });
                    });
                } else {
                    ui.label(RichText::new("--").color(row_col).size(10.5).monospace());
                }
            }

            let up = T::format_uptime(snap.uptime_sec);
            let foot = match lang {
                Lang::Zh => format!("运行 {up} · {} 进程", snap.proc_count),
                Lang::En => format!("Up {up} · {} procs", snap.proc_count),
            };
            ui.add(
                egui::Label::new(
                    RichText::new(foot)
                        .color(p.subtext0)
                        .size(10.5)
                        .monospace(),
                )
                .truncate(),
            );
        });
    });

    false
}

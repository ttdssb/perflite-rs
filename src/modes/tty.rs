//! Mode N: Clean TTY — distilled modern `btop`-lite monospace grid with strict column precision.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Rect,
    Sense, Stroke, Vec2,
};

use crate::i18n::Lang;
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::{self as T, Palette};
use crate::widgets::SortBy;

#[inline]
fn sanitize_pct(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

#[inline]
fn sanitize_nonneg(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

/// Compact disk throughput figure for `R{r} W{w}` column (e.g. `4.2`, `128`, `1.2G`).
fn fmt_disk_num(bytes_per_sec: f64) -> String {
    let bps = if bytes_per_sec.is_finite() && bytes_per_sec > 0.0 {
        bytes_per_sec
    } else {
        0.0
    };
    let mb = bps / (1024.0 * 1024.0);
    if mb >= 1000.0 {
        format!("{:.1}G", mb / 1024.0)
    } else if mb >= 100.0 {
        format!("{mb:.0}")
    } else {
        format!("{mb:.1}")
    }
}

/// Compact adapter alias so the right-aligned NET detail always stays crisp within its column.
fn short_nic_name(iface: &str) -> String {
    let trimmed = iface.trim();
    if trimmed.is_empty() {
        return "NET".to_owned();
    }
    let low = trimmed.to_ascii_lowercase();
    if low == "ethernet" {
        return "Eth".to_owned();
    }
    if let Some(rest) = low.strip_prefix("ethernet ") {
        return format!("Eth {}", rest.trim());
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        trimmed.to_owned()
    } else {
        let mut s: String = chars[..7].iter().collect();
        s.push('…');
        s
    }
}

/// Truncates `text` to fit within `max_w` pixels using `font`, appending `…` when trimmed.
fn truncate_to_width(
    painter: &egui::Painter,
    text: &str,
    font: &FontId,
    max_w: f32,
) -> String {
    if max_w <= 6.0 || text.is_empty() {
        return String::new();
    }
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
    if full.size().x <= max_w {
        return text.to_owned();
    }

    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        let w = painter
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x;
        if w <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }

    if lo == 0 {
        "…".to_owned()
    } else {
        let mut out: String = chars[..lo].iter().collect();
        out.push('…');
        out
    }
}

/// Paints a 7px flat meter bar (`CornerRadius::same(1)`) with 1 or 2 segments on `p.surface0`.
fn paint_meter_bar(
    painter: &egui::Painter,
    rect: Rect,
    seg1_frac: f32,
    seg1_col: Color32,
    seg2: Option<(f32, Color32)>,
    p: &Palette,
) {
    let r = CornerRadius::same(1);
    painter.rect_filled(rect, r, p.surface0);

    let f1 = if seg1_frac.is_finite() {
        seg1_frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let w1 = (rect.width() * f1).min(rect.width());

    let seg2_drawn = seg2.and_then(|(seg2_frac, seg2_col)| {
        let f2 = if seg2_frac.is_finite() {
            seg2_frac.clamp(0.0, (1.0 - f1).max(0.0))
        } else {
            0.0
        };
        let x2 = rect.left() + w1;
        let w2 = (rect.width() * f2).min((rect.right() - x2).max(0.0));
        (w2 >= 1.0).then_some((x2, w2, seg2_col))
    });

    if w1 >= 1.0 {
        let cr1 = if seg2_drawn.is_some() {
            CornerRadius {
                nw: 1,
                sw: 1,
                ne: 0,
                se: 0,
            }
        } else {
            r
        };
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(w1, rect.height())),
            cr1,
            seg1_col,
        );
    }

    if let Some((x2, w2, seg2_col)) = seg2_drawn {
        let cr2 = if w1 >= 1.0 {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: 1,
                se: 1,
            }
        } else {
            r
        };
        painter.rect_filled(
            Rect::from_min_size(pos2(x2, rect.top()), vec2(w2, rect.height())),
            cr2,
            seg2_col,
        );
    }
}

/// Paints a `1px` full-width `p.surface1` hairline divider.
fn paint_divider(ui: &mut egui::Ui, width: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let y = rect.top().floor() + 0.5;
        ui.painter().line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0_f32, p.surface1),
        );
    }
}

/// Render Mode N · Clean TTY (target width `592px`).
/// Returns `true` if `state.sort_by` changed on click.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    _lang: Lang,
) -> bool {
    let mut changed = false;

    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let avail_w = ui.available_width().max(480.0);

            // =================================================================
            // 1. Header Line (`1px` bottom hairline, pad bottom 6px)
            // =================================================================
            {
                let hdr_h = 20.0_f32;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, hdr_h), Sense::hover());
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter_at(rect);
                    let cy = rect.top() + 7.0;

                    // Right-aligned system vitals
                    let pwr_tag = if !snap.battery.present
                        || (snap.battery.ac_online && snap.battery.percent >= 99.0)
                    {
                        "AC".to_owned()
                    } else if snap.battery.ac_online {
                        format!("AC {:.0}%", sanitize_pct(snap.battery.percent))
                    } else {
                        format!("BAT {:.0}%", sanitize_pct(snap.battery.percent))
                    };
                    let right_txt = format!(
                        "UP {} · {}P/{}T · {pwr_tag}",
                        T::format_uptime(snap.uptime_sec),
                        snap.proc_count,
                        snap.thread_count
                    );
                    let right_font = FontId::monospace(10.0);
                    let rg = painter.layout_no_wrap(right_txt, right_font, p.subtext0);
                    let rw = rg.size().x;
                    let rh = rg.size().y;
                    painter.galley(pos2(rect.right() - rw, cy - rh * 0.5), rg, p.subtext0);

                    // Left-aligned PERFLITE + topology
                    let left_clip = painter.with_clip_rect(Rect::from_min_max(
                        rect.min,
                        pos2((rect.right() - rw - 10.0).max(rect.left()), rect.bottom()),
                    ));
                    let brand_g = left_clip.layout_no_wrap(
                        "PERFLITE".to_owned(),
                        FontId::monospace(11.0),
                        p.text,
                    );
                    let bw = brand_g.size().x;
                    let bh = brand_g.size().y;
                    left_clip.galley(pos2(rect.left(), cy - bh * 0.5), brand_g, p.text);

                    let topo_txt = if snap.e_core_threads > 0 {
                        format!(
                            " / {}P+{}E ({}T)",
                            (snap.p_core_threads / 2).max(1),
                            snap.e_core_threads,
                            snap.logical_threads
                        )
                    } else {
                        format!(" / {}C ({}T)", snap.physical_cores, snap.logical_threads)
                    };
                    left_clip.text(
                        pos2(rect.left() + bw, cy),
                        Align2::LEFT_CENTER,
                        topo_txt,
                        FontId::monospace(10.5),
                        p.subtext0,
                    );

                    // Bottom 1px hairline after 6px bottom pad
                    let y = rect.bottom().floor() - 0.5;
                    painter.line_segment(
                        [pos2(rect.left(), y), pos2(rect.right(), y)],
                        Stroke::new(1.0_f32, p.surface1),
                    );
                }
            }

            ui.add_space(6.0);

            // =================================================================
            // 2. Six Strictly Column-Aligned Horizontal Meter Rows
            //    Cols across `avail_w` (~564px):
            //      Label:   0..36
            //      Bar:    40..204 (height 7px, CornerRadius::same(1))
            //      Value: 212..294
            //      Detail: 300..avail_w (Align2::RIGHT_CENTER)
            // =================================================================
            let lbl_font = FontId::monospace(10.5);
            let val_font = FontId::monospace(10.5);
            let det_font = FontId::monospace(10.0);

            let row_gap = 2.0_f32;
            let bar_h = 7.0_f32;

            // Helper closure for standard meter rows (CPU, GPU, VRM, MEM, DSK)
            let draw_meter_row = |ui: &mut egui::Ui,
                                  label: &str,
                                  seg1: (f32, Color32),
                                  seg2: Option<(f32, Color32)>,
                                  val_left: &str,
                                  val_temp: Option<(&str, Color32)>,
                                  detail: &str| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, 17.0), Sense::hover());
                if !ui.is_rect_visible(rect) {
                    return;
                }
                let painter = ui.painter_at(rect);
                let x0 = rect.left();
                let cy = rect.center().y;

                // Col 1: Label (0..36)
                let lbl_clip = painter.with_clip_rect(Rect::from_min_max(
                    pos2(x0, rect.top()),
                    pos2(x0 + 36.0, rect.bottom()),
                ));
                lbl_clip.text(
                    pos2(x0, cy),
                    Align2::LEFT_CENTER,
                    label,
                    lbl_font.clone(),
                    p.subtext0,
                );

                // Col 2: Flat Meter Bar (40..204, height 7px)
                let bar_y = (cy - bar_h * 0.5).round();
                let bar_rect = Rect::from_min_size(pos2(x0 + 40.0, bar_y), vec2(164.0, bar_h));
                paint_meter_bar(&painter, bar_rect, seg1.0, seg1.1, seg2, p);

                // Col 3: Primary Value (212..294)
                let val_clip = painter.with_clip_rect(Rect::from_min_max(
                    pos2(x0 + 212.0, rect.top()),
                    pos2(x0 + 294.0, rect.bottom()),
                ));
                val_clip.text(
                    pos2(x0 + 212.0, cy),
                    Align2::LEFT_CENTER,
                    val_left,
                    val_font.clone(),
                    p.text,
                );
                if let Some((t_str, t_col)) = val_temp {
                    val_clip.text(
                        pos2(x0 + 276.0, cy),
                        Align2::RIGHT_CENTER,
                        t_str,
                        val_font.clone(),
                        t_col,
                    );
                }

                // Col 4: Right-Aligned Detail (300..w)
                let det_clip = painter.with_clip_rect(Rect::from_min_max(
                    pos2(x0 + 300.0, rect.top()),
                    pos2(rect.right(), rect.bottom()),
                ));
                det_clip.text(
                    pos2(rect.right(), cy),
                    Align2::RIGHT_CENTER,
                    detail,
                    det_font.clone(),
                    p.subtext0,
                );
            };

            // Row 1: CPU
            {
                let cpu_pct = sanitize_pct(snap.cpu_total);
                let val_l = format!("{cpu_pct:.0}%");
                let temp_s = snap
                    .cpu_temp_c
                    .map(|t| format!("{t:.0}°"))
                    .unwrap_or_else(|| "--°".to_owned());
                let temp_c = T::temp_color(snap.cpu_temp_c, p);
                let det = if snap.e_core_threads > 0 {
                    format!(
                        "P{:.1}/E{:.1}G · CTX {:.0}k · IRQ {:.0}k",
                        sanitize_nonneg(snap.p_ghz),
                        sanitize_nonneg(snap.e_ghz),
                        sanitize_nonneg(snap.ctx_switches_k),
                        sanitize_nonneg(snap.interrupts_k)
                    )
                } else {
                    format!(
                        "{:.1}GHz · CTX {:.0}k · IRQ {:.0}k",
                        sanitize_nonneg(snap.cpu_ghz),
                        sanitize_nonneg(snap.ctx_switches_k),
                        sanitize_nonneg(snap.interrupts_k)
                    )
                };
                draw_meter_row(
                    ui,
                    "CPU",
                    (cpu_pct / 100.0, p.pink),
                    None,
                    &val_l,
                    Some((&temp_s, temp_c)),
                    &det,
                );
            }
            ui.add_space(row_gap);

            // Row 2: GPU
            {
                let gpu_pct = sanitize_pct(if snap.dgpu_available {
                    snap.dgpu_util
                } else {
                    snap.igpu_util
                });
                let val_l = format!("{gpu_pct:.0}%");
                if snap.dgpu_available {
                    let temp_s = snap
                        .dgpu_temp_c
                        .map(|t| format!("{t:.0}°"))
                        .unwrap_or_else(|| "--°".to_owned());
                    let temp_c = T::temp_color(snap.dgpu_temp_c, p);
                    let pwr_s = snap
                        .dgpu_power_w
                        .filter(|w| w.is_finite())
                        .map(|w| format!("{w:.0}W"))
                        .unwrap_or_else(|| "--W".to_owned());
                    let pstate = if snap.dgpu_pstate.trim().is_empty() {
                        "P--"
                    } else {
                        snap.dgpu_pstate.trim()
                    };
                    let det = format!(
                        "{pwr_s} · {}M · {pstate} · iGPU {:.0}%",
                        snap.dgpu_clock_mhz,
                        sanitize_pct(snap.igpu_util)
                    );
                    draw_meter_row(
                        ui,
                        "GPU",
                        (gpu_pct / 100.0, p.mauve),
                        None,
                        &val_l,
                        Some((&temp_s, temp_c)),
                        &det,
                    );
                } else {
                    let det = format!(
                        "iGPU {:.0}% · SHARED {:.1}G",
                        sanitize_pct(snap.igpu_util),
                        sanitize_nonneg(snap.igpu_shared_gb)
                    );
                    draw_meter_row(
                        ui,
                        "GPU",
                        (gpu_pct / 100.0, p.mauve),
                        None,
                        &val_l,
                        Some(("iGPU", p.subtext0)),
                        &det,
                    );
                }
            }
            ui.add_space(row_gap);

            // Row 3: VRM
            {
                if snap.dgpu_available {
                    let used = sanitize_nonneg(snap.dgpu_vram_used_gb);
                    let tot = sanitize_nonneg(snap.dgpu_vram_total_gb);
                    let frac = if tot > 0.01 {
                        (used / tot).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let val_l = if tot >= 10.0 {
                        format!("{used:.1}/{tot:.0}G")
                    } else {
                        format!("{used:.1}/{tot:.1}G")
                    };
                    let det = format!(
                        "MEM {}M · ENC {}/{}% · MC {:.0}%",
                        snap.dgpu_mem_clock_mhz,
                        snap.dgpu_enc_pct,
                        snap.dgpu_dec_pct,
                        sanitize_pct(snap.dgpu_mem_ctrl)
                    );
                    draw_meter_row(ui, "VRM", (frac, p.blue), None, &val_l, None, &det);
                } else {
                    let shd = sanitize_nonneg(snap.igpu_shared_gb);
                    let tot = sanitize_nonneg(snap.ram_total_gb).max(1.0);
                    let frac = (shd / tot).clamp(0.0, 1.0);
                    let val_l = format!("{shd:.1}G SHD");
                    let det = format!("SHARED {shd:.1}G / RAM {tot:.0}G");
                    draw_meter_row(ui, "VRM", (frac, p.blue), None, &val_l, None, &det);
                }
            }
            ui.add_space(row_gap);

            // Row 4: MEM (with 2-segment Active + Standby bar!)
            {
                let ram_pct = sanitize_pct(snap.ram_pct);
                let used = sanitize_nonneg(snap.ram_used_gb);
                let tot = sanitize_nonneg(snap.ram_total_gb);
                let stby = sanitize_nonneg(snap.ram_standby_gb);
                let cmt = sanitize_nonneg(snap.ram_commit_gb);
                let swp = sanitize_nonneg(snap.swap_used_gb);

                let active_frac = ram_pct / 100.0;
                let stby_frac = if tot > 0.01 {
                    (stby / tot).clamp(0.0, (1.0 - active_frac).max(0.0))
                } else {
                    0.0
                };
                let stby_col = T::with_alpha(p.teal, if p.is_dark { 96 } else { 88 });
                let val_l = format!("{used:.1}/{tot:.0}G");
                let det = format!("STBY {stby:.1}G · CMT {cmt:.1}G · SWP {swp:.1}G");

                draw_meter_row(
                    ui,
                    "MEM",
                    (active_frac, p.teal),
                    Some((stby_frac, stby_col)),
                    &val_l,
                    None,
                    &det,
                );
            }
            ui.add_space(row_gap);

            // Row 5: DSK
            {
                let act = sanitize_pct(snap.disk_active_pct);
                let val_l = format!(
                    "R{} W{}",
                    fmt_disk_num(snap.disk_read_bps),
                    fmt_disk_num(snap.disk_write_bps)
                );
                let total_iops = snap.disk_read_iops.saturating_add(snap.disk_write_iops);
                let parts_str = if snap.partitions.is_empty() {
                    format!("ACT {act:.0}%")
                } else {
                    snap.partitions
                        .iter()
                        .take(2)
                        .map(|part| {
                            let drive = part.mount.trim_end_matches(':');
                            format!("{drive}:{:.0}%", sanitize_pct(part.percent))
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                let det = format!(
                    "{:.1}ms · {} IOPS · {parts_str}",
                    sanitize_nonneg(snap.disk_latency_ms),
                    total_iops
                );
                draw_meter_row(ui, "DSK", (act / 100.0, p.lavender), None, &val_l, None, &det);
            }
            ui.add_space(row_gap);

            // Row 6: NET (crisp ↓{down}  ↑{up}  · {ping}ms directly across 40..294px!)
            {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, 17.0), Sense::hover());
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter_at(rect);
                    let x0 = rect.left();
                    let cy = rect.center().y;

                    // Col 1: Label (0..36)
                    painter.text(
                        pos2(x0, cy),
                        Align2::LEFT_CENTER,
                        "NET",
                        lbl_font.clone(),
                        p.subtext0,
                    );

                    // Col 2+3 combined (40..294): ↓{down}  ↑{up}  · {ping}ms
                    let net_clip = painter.with_clip_rect(Rect::from_min_max(
                        pos2(x0 + 40.0, rect.top()),
                        pos2(x0 + 294.0, rect.bottom()),
                    ));
                    let dn_rate = T::format_net_rate(snap.net_down_bps);
                    let up_rate = T::format_net_rate(snap.net_up_bps);
                    let ping_str = snap
                        .net_ping_ms
                        .filter(|ms| ms.is_finite())
                        .map(|ms| format!("{ms:.0}ms"))
                        .unwrap_or_else(|| "--ms".to_owned());

                    let ping_chunk = format!("  · {ping_str}");
                    let mut cur_x = x0 + 40.0;
                    let chunks: [(&str, Color32); 5] = [
                        ("↓", p.subtext0),
                        (&dn_rate, p.text),
                        ("  ↑", p.subtext0),
                        (&up_rate, p.text),
                        (&ping_chunk, p.subtext0),
                    ];
                    for (txt, col) in chunks {
                        let g = net_clip.layout_no_wrap(txt.to_owned(), val_font.clone(), col);
                        let gw = g.size().x;
                        let gh = g.size().y;
                        net_clip.galley(pos2(cur_x, cy - gh * 0.5), g, col);
                        cur_x += gw;
                    }

                    // Col 4: Right-Aligned Detail (300..w)
                    let nic = short_nic_name(&snap.net_iface);
                    let nic_part = if snap.net_link_mbps > 0 {
                        format!("{nic} {}M", snap.net_link_mbps)
                    } else {
                        nic
                    };
                    let det = format!(
                        "{nic_part} · TOT {:.1}/{:.1}G · TCP {}",
                        sanitize_nonneg(snap.net_rx_total_gb),
                        sanitize_nonneg(snap.net_tx_total_gb),
                        snap.net_tcp_conns
                    );
                    let det_clip = painter.with_clip_rect(Rect::from_min_max(
                        pos2(x0 + 300.0, rect.top()),
                        pos2(rect.right(), rect.bottom()),
                    ));
                    det_clip.text(
                        pos2(rect.right(), cy),
                        Align2::RIGHT_CENTER,
                        det,
                        det_font.clone(),
                        p.subtext0,
                    );
                }
            }

            // =================================================================
            // 3. 1px Hairline Divider (`p.surface1`)
            // =================================================================
            ui.add_space(6.0);
            paint_divider(ui, avail_w, p);
            ui.add_space(6.0);

            // =================================================================
            // 4. Clean Column-Aligned 5-Row PID Process Table
            //    Cols: PID (0..58) | PROCESS (64..282) | CPU% (286..356)
            //          | MEM (362..434) | GPU (440..500) | DSK (506..w)
            // =================================================================
            let hdr_font = FontId::monospace(10.0);
            let proc_font = FontId::monospace(10.5);

            // Header row
            {
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 18.0), Sense::hover());
                let x0 = hdr_rect.left();
                let cy = hdr_rect.center().y - 1.0;

                if ui.is_rect_visible(hdr_rect) {
                    let painter = ui.painter_at(hdr_rect);
                    painter.text(
                        pos2(x0, cy),
                        Align2::LEFT_CENTER,
                        "PID",
                        hdr_font.clone(),
                        p.subtext0,
                    );
                    painter.text(
                        pos2(x0 + 64.0, cy),
                        Align2::LEFT_CENTER,
                        "PROCESS",
                        hdr_font.clone(),
                        p.subtext0,
                    );
                }

                let sort_cols: [(SortBy, &str, f32, f32); 4] = [
                    (SortBy::Cpu, "CPU%", 286.0, 356.0),
                    (SortBy::Mem, "MEM", 362.0, 434.0),
                    (SortBy::Gpu, "GPU", 440.0, 500.0),
                    (SortBy::Disk, "DSK", 506.0, avail_w),
                ];

                for (idx, &(variant, label, l_off, r_off)) in sort_cols.iter().enumerate() {
                    let col_rect = Rect::from_min_max(
                        pos2(x0 + l_off, hdr_rect.top()),
                        pos2(x0 + r_off, hdr_rect.bottom()),
                    );
                    let active = state.sort_by == variant;
                    let resp = ui.interact(
                        col_rect,
                        ui.make_persistent_id(("tty_sort_col", idx)),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !active {
                        state.sort_by = variant;
                        changed = true;
                    }

                    if ui.is_rect_visible(col_rect) {
                        let painter = ui.painter_at(col_rect);
                        let fg = if active || resp.hovered() {
                            p.text
                        } else {
                            p.subtext0
                        };
                        let g = painter.layout_no_wrap(label.to_owned(), hdr_font.clone(), fg);
                        let gw = g.size().x;
                        let gh = g.size().y;
                        painter.galley(pos2(col_rect.right() - gw, cy - gh * 0.5), g, fg);

                        if active {
                            let ul_y = col_rect.bottom() - 1.5;
                            painter.line_segment(
                                [
                                    pos2(col_rect.right() - gw, ul_y),
                                    pos2(col_rect.right(), ul_y),
                                ],
                                Stroke::new(1.5_f32, p.pink),
                            );
                        }
                    }
                }
            }

            ui.add_space(2.0);

            // Rank processes descending by active sort column
            let mut order: Vec<usize> = (0..snap.processes.len()).collect();
            order.sort_by(|&a, &b| {
                let pa = &snap.processes[a];
                let pb = &snap.processes[b];
                match state.sort_by {
                    SortBy::Cpu => pb.cpu_pct.total_cmp(&pa.cpu_pct),
                    SortBy::Mem => pb.mem_gb.total_cmp(&pa.mem_gb),
                    SortBy::Gpu => pb.gpu_pct.total_cmp(&pa.gpu_pct),
                    SortBy::Disk => pb.disk_mbps.total_cmp(&pa.disk_mbps),
                }
            });

            // 5 Crisp Rows (17px tall each)
            for row_idx in 0..5usize {
                let (row_rect, row_resp) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 17.0), Sense::hover());
                let x0 = row_rect.left();
                let cy = row_rect.center().y;

                let Some(&proc_idx) = order.get(row_idx) else {
                    if ui.is_rect_visible(row_rect) {
                        ui.painter_at(row_rect).text(
                            pos2(x0 + 64.0, cy),
                            Align2::LEFT_CENTER,
                            "—",
                            proc_font.clone(),
                            p.overlay0,
                        );
                    }
                    continue;
                };

                let pr = &snap.processes[proc_idx];
                if ui.is_rect_visible(row_rect) {
                    let painter = ui.painter_at(row_rect);
                    if row_resp.hovered() {
                        painter.rect_filled(
                            row_rect,
                            CornerRadius::same(2),
                            T::with_alpha(p.surface0, if p.is_dark { 105 } else { 145 }),
                        );
                    }

                    // Col 1: PID (0..58)
                    let pid_clip = painter.with_clip_rect(Rect::from_min_max(
                        pos2(x0, row_rect.top()),
                        pos2(x0 + 58.0, row_rect.bottom()),
                    ));
                    pid_clip.text(
                        pos2(x0, cy),
                        Align2::LEFT_CENTER,
                        format!("{}", pr.pid),
                        proc_font.clone(),
                        p.subtext0,
                    );

                    // Col 2: PROCESS (64..282)
                    let name_max_w = 216.0_f32;
                    let name_trunc =
                        truncate_to_width(&painter, &pr.name, &proc_font, name_max_w);
                    let name_clip = painter.with_clip_rect(Rect::from_min_max(
                        pos2(x0 + 64.0, row_rect.top()),
                        pos2(x0 + 282.0, row_rect.bottom()),
                    ));
                    name_clip.text(
                        pos2(x0 + 64.0, cy),
                        Align2::LEFT_CENTER,
                        name_trunc,
                        proc_font.clone(),
                        p.text,
                    );

                    // Numeric columns with subtle emphasis on the active sort column
                    let cpu_v = sanitize_pct(pr.cpu_pct);
                    let mem_v = sanitize_nonneg(pr.mem_gb);
                    let gpu_v = sanitize_pct(pr.gpu_pct);
                    let dsk_v = sanitize_nonneg(pr.disk_mbps);

                    let cpu_s = format!("{cpu_v:.1}%");
                    let mem_s = if mem_v >= 1.0 {
                        format!("{mem_v:.2}G")
                    } else {
                        format!("{}M", (mem_v * 1024.0) as u32)
                    };
                    let gpu_s = format!("{gpu_v:.0}%");
                    let dsk_s = if dsk_v >= 100.0 {
                        format!("{dsk_v:.0}M/s")
                    } else if dsk_v >= 0.1 {
                        format!("{dsk_v:.1}M/s")
                    } else {
                        "0M/s".to_owned()
                    };

                    let cpu_col = if state.sort_by == SortBy::Cpu {
                        if cpu_v >= 20.0 { p.pink } else { p.text }
                    } else {
                        p.subtext0
                    };
                    let mem_col = if state.sort_by == SortBy::Mem {
                        if mem_v >= 2.0 { p.teal } else { p.text }
                    } else {
                        p.subtext0
                    };
                    let gpu_col = if state.sort_by == SortBy::Gpu {
                        if gpu_v >= 15.0 { p.mauve } else { p.text }
                    } else {
                        p.subtext0
                    };
                    let dsk_col = if state.sort_by == SortBy::Disk {
                        if dsk_v >= 10.0 { p.yellow } else { p.text }
                    } else {
                        p.subtext0
                    };

                    painter.text(
                        pos2(x0 + 356.0, cy),
                        Align2::RIGHT_CENTER,
                        cpu_s,
                        proc_font.clone(),
                        cpu_col,
                    );
                    painter.text(
                        pos2(x0 + 434.0, cy),
                        Align2::RIGHT_CENTER,
                        mem_s,
                        proc_font.clone(),
                        mem_col,
                    );
                    painter.text(
                        pos2(x0 + 500.0, cy),
                        Align2::RIGHT_CENTER,
                        gpu_s,
                        proc_font.clone(),
                        gpu_col,
                    );
                    painter.text(
                        pos2(row_rect.right(), cy),
                        Align2::RIGHT_CENTER,
                        dsk_s,
                        proc_font.clone(),
                        dsk_col,
                    );
                }

                row_resp.on_hover_text(format!("{} (PID {})", pr.name, pr.pid));
            }
        });

    changed
}

//! Mode L: Observability Ledger — low-profile Linear/Vercel landscape telemetry console.

use eframe::egui::{
    self, epaint, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect,
    Sense, Shape, Stroke,
};

use crate::i18n::Lang;
use crate::modes::ModeState;
use crate::telemetry::{ProcessMetric, TelemetrySnapshot};
use crate::theme::{self as T, Palette};
use crate::widgets::SortBy;

#[inline]
fn clamp_pct(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

#[inline]
fn finite_nonneg(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

fn format_power_tag(snap: &TelemetrySnapshot) -> String {
    if !snap.battery.present {
        return "AC".to_owned();
    }
    let pct = clamp_pct(snap.battery.percent);
    if snap.battery.ac_online && pct >= 99.0 {
        "AC".to_owned()
    } else if snap.battery.ac_online {
        format!("AC {pct:.0}%")
    } else {
        format!("BAT {pct:.0}%")
    }
}

fn format_partitions_compact(snap: &TelemetrySnapshot) -> String {
    if snap.partitions.is_empty() {
        return "--".to_owned();
    }
    snap.partitions
        .iter()
        .take(2)
        .map(|pt| format!("{}{:.0}%", pt.mount, clamp_pct(pt.percent)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_proc_mem(mem_gb: f32) -> String {
    let g = finite_nonneg(mem_gb);
    if g >= 1.0 {
        format!("{g:.2}G")
    } else {
        format!("{}M", (g * 1024.0).round() as u32)
    }
}

fn format_proc_disk(disk_mbps: f32) -> String {
    let d = finite_nonneg(disk_mbps);
    if d >= 100.0 {
        format!("{d:.0}M")
    } else if d >= 0.1 {
        format!("{d:.1}M")
    } else {
        "0M".to_owned()
    }
}

fn truncate_to_width(painter: &egui::Painter, text: &str, font: &FontId, max_w: f32) -> String {
    if max_w <= 8.0 {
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
        let mut cand: String = chars[..mid].iter().collect();
        cand.push('…');
        let w = painter
            .layout_no_wrap(cand, font.clone(), Color32::WHITE)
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

fn sort_process_indices(procs: &[ProcessMetric], sort_by: SortBy) -> Vec<usize> {
    let mut order: Vec<usize> = (0..procs.len()).collect();
    order.sort_by(|&a, &b| {
        let pa = &procs[a];
        let pb = &procs[b];
        let primary = match sort_by {
            SortBy::Cpu => pb.cpu_pct.total_cmp(&pa.cpu_pct),
            SortBy::Mem => pb.mem_gb.total_cmp(&pa.mem_gb),
            SortBy::Gpu => pb.gpu_pct.total_cmp(&pa.gpu_pct),
            SortBy::Disk => pb.disk_mbps.total_cmp(&pa.disk_mbps),
        };
        primary
            .then_with(|| pb.cpu_pct.total_cmp(&pa.cpu_pct))
            .then_with(|| pb.mem_gb.total_cmp(&pa.mem_gb))
            .then_with(|| pa.pid.cmp(&pb.pid))
    });
    order
}

/// Paints a crisp borderless 3-series polyline wave (single dashed 50% guide + 1px bottom hairline).
fn paint_synced_wave(
    painter: &egui::Painter,
    rect: Rect,
    cpu: &[f32],
    gpu: &[f32],
    ram: &[f32],
    p: &Palette,
) {
    if rect.width() <= 6.0 || rect.height() <= 6.0 {
        return;
    }

    // Subtle dashed 50% horizontal guide (zero heavy grid)
    let mid_y = (rect.top() + rect.height() * 0.5).round() + 0.5;
    let guide_col = T::with_alpha(p.surface1, if p.is_dark { 155 } else { 185 });
    let dashes = Shape::dashed_line(
        &[pos2(rect.left(), mid_y), pos2(rect.right(), mid_y)],
        Stroke::new(1.0_f32, guide_col),
        3.0,
        4.0,
    );
    painter.add(Shape::Vec(dashes));

    // Crisp 1px bottom baseline
    let bot_y = rect.bottom().floor() - 0.5;
    painter.line_segment(
        [pos2(rect.left(), bot_y), pos2(rect.right(), bot_y)],
        Stroke::new(1.0_f32, p.surface1),
    );

    let pad_l = 1.0_f32;
    let pad_r = 3.0_f32;
    let pad_t = 4.0_f32;
    let pad_b = 4.0_f32;
    let plot_w = (rect.width() - pad_l - pad_r).max(1.0);
    let plot_h = (rect.height() - pad_t - pad_b).max(1.0);

    let map_pts = |vals: &[f32]| -> Vec<Pos2> {
        let n = vals.len();
        if n < 2 {
            return Vec::new();
        }
        let step_x = plot_w / (n - 1) as f32;
        let mut pts = Vec::with_capacity(n);
        for (i, &v) in vals.iter().enumerate() {
            let norm = clamp_pct(v) / 100.0;
            let x = rect.left() + pad_l + i as f32 * step_x;
            let y = (rect.bottom() - pad_b) - norm * plot_h;
            pts.push(pos2(x, y));
        }
        pts
    };

    // Draw RAM (1.2px) -> GPU (1.4px) -> CPU (1.8px) cleanly layered
    let ram_pts = map_pts(ram);
    if ram_pts.len() >= 2 {
        painter.add(Shape::Path(epaint::PathShape::line(
            ram_pts,
            Stroke::new(1.2_f32, T::with_alpha(p.teal, 220)),
        )));
    }

    let gpu_pts = map_pts(gpu);
    if gpu_pts.len() >= 2 {
        painter.add(Shape::Path(epaint::PathShape::line(
            gpu_pts,
            Stroke::new(1.4_f32, T::with_alpha(p.mauve, 235)),
        )));
    }

    let cpu_pts = map_pts(cpu);
    if cpu_pts.len() >= 2 {
        let last = *cpu_pts.last().unwrap();
        painter.add(Shape::Path(epaint::PathShape::line(
            cpu_pts,
            Stroke::new(1.8_f32, p.pink),
        )));
        painter.circle_filled(last, 2.2, p.pink);
    }
}

/// Paints a compact single-row N-thread flat micro-bar strip (15px tall, live hover tooltip).
fn paint_thread_micro_strip(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    snap: &TelemetrySnapshot,
    p: &Palette,
) {
    let resp = ui.interact(rect, ui.make_persistent_id(id_salt), Sense::hover());
    let n = snap.per_thread.len().max(8);
    let gap = 1.5_f32;
    let bar_w = ((rect.width() - gap * (n.saturating_sub(1)) as f32) / n as f32).max(1.5);
    let step = bar_w + gap;

    let hovered_idx = resp.hover_pos().and_then(|pos| {
        if !rect.contains(pos) || snap.per_thread.is_empty() {
            return None;
        }
        let idx = (((pos.x - rect.left()) / step).floor() as isize)
            .clamp(0, snap.per_thread.len() as isize - 1) as usize;
        Some(idx)
    });

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        for i in 0..n {
            let x = rect.left() + i as f32 * step;
            let track = Rect::from_min_size(pos2(x, rect.top()), vec2(bar_w, rect.height()));
            painter.rect_filled(track, CornerRadius::ZERO, p.surface0);

            if let Some(&raw) = snap.per_thread.get(i) {
                let pct = clamp_pct(raw);
                if pct > 0.3 {
                    let fh = (rect.height() * (pct / 100.0)).max(1.5).min(rect.height());
                    let is_p = snap.p_thread_flags.get(i).copied().unwrap_or(true);
                    let fill_col = if pct >= 85.0 {
                        p.red
                    } else if is_p {
                        p.pink
                    } else {
                        p.teal
                    };
                    let fill_rect = Rect::from_min_size(
                        pos2(x, rect.bottom() - fh),
                        vec2(bar_w, fh),
                    );
                    painter.rect_filled(fill_rect, CornerRadius::ZERO, fill_col);
                }
            }

            if hovered_idx == Some(i) {
                painter.rect_filled(
                    Rect::from_min_size(pos2(x, rect.top()), vec2(bar_w, 1.5)),
                    CornerRadius::ZERO,
                    p.text,
                );
            }
        }
    }

    if let Some(idx) = hovered_idx {
        let val = clamp_pct(snap.per_thread[idx]);
        let is_p = snap.p_thread_flags.get(idx).copied().unwrap_or(true);
        let prefix = if snap.e_core_threads > 0 {
            if is_p { "P-T" } else { "E-T" }
        } else {
            "T"
        };
        let tip = format!("{prefix}{idx}: {val:.1}%");
        resp.on_hover_ui_at_pointer(|ui| {
            ui.label(
                egui::RichText::new(tip)
                    .font(FontId::monospace(11.0))
                    .color(p.text),
            );
        });
    }
}

/// Render Mode L · Observability Ledger (`700px` wide × ~`298px` tall).
/// Returns `true` if `state.sort_by` changed.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut sort_changed = false;
    let w = ui.available_width().max(560.0);
    let kpi_h = 56.0_f32;
    let body_h = 242.0_f32;
    let total_h = kpi_h + body_h;

    let (root, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
    let visible = ui.is_rect_visible(root);
    let painter = ui.painter_at(root);
    let rule_stroke = Stroke::new(1.0_f32, p.surface1);

    let kpi_rect = Rect::from_min_size(root.min, vec2(w, kpi_h));
    let body_rect = Rect::from_min_size(pos2(root.left(), kpi_rect.bottom()), vec2(w, body_h));

    // =========================================================================
    // 1. Top 4-Column Flat KPI Ledger Strip (56px tall)
    // =========================================================================
    if visible {
        let cell_w = w / 4.0;
        let pad_x = 12.0_f32;
        let top_cy = kpi_rect.top() + 14.0;
        let bot_y_base = kpi_rect.bottom() - 9.0;

        // Vertical dividers between the 4 equal cells
        for i in 1..4usize {
            let x = (kpi_rect.left() + cell_w * i as f32).round() + 0.5;
            painter.line_segment(
                [pos2(x, kpi_rect.top()), pos2(x, kpi_rect.bottom())],
                rule_stroke,
            );
        }

        // Cell 1: CPU
        {
            let cell = Rect::from_min_size(kpi_rect.min, vec2(cell_w, kpi_h));
            let l = cell.left() + pad_x;
            let r = cell.right() - pad_x;
            let clip = painter.with_clip_rect(cell.shrink2(vec2(4.0, 2.0)));

            clip.text(
                pos2(l, top_cy),
                Align2::LEFT_CENTER,
                "CPU",
                FontId::monospace(10.0),
                p.subtext0,
            );
            let temp_str = snap
                .cpu_temp_c
                .map(|t| format!("{t:.0}°C"))
                .unwrap_or_else(|| "--°C".to_owned());
            clip.text(
                pos2(r, top_cy),
                Align2::RIGHT_CENTER,
                temp_str,
                FontId::monospace(10.0),
                T::temp_color(snap.cpu_temp_c, p),
            );

            let big_g = clip.layout_no_wrap(
                format!("{:.0}%", clamp_pct(snap.cpu_total)),
                FontId::monospace(18.0),
                p.text,
            );
            clip.galley(pos2(l, bot_y_base - big_g.size().y), big_g, p.text);

            let clk_str = if snap.e_core_threads > 0 {
                format!(
                    "{:.1}/{:.1}G",
                    finite_nonneg(snap.p_ghz),
                    finite_nonneg(snap.e_ghz)
                )
            } else {
                format!("{:.1}G", finite_nonneg(snap.cpu_ghz))
            };
            let sub_g = clip.layout_no_wrap(clk_str, FontId::monospace(10.5), p.subtext0);
            clip.galley(
                pos2(r - sub_g.size().x, bot_y_base - sub_g.size().y - 2.0),
                sub_g,
                p.subtext0,
            );
        }

        // Cell 2: GPU
        {
            let cell = Rect::from_min_size(pos2(kpi_rect.left() + cell_w, kpi_rect.top()), vec2(cell_w, kpi_h));
            let l = cell.left() + pad_x;
            let r = cell.right() - pad_x;
            let clip = painter.with_clip_rect(cell.shrink2(vec2(4.0, 2.0)));

            clip.text(
                pos2(l, top_cy),
                Align2::LEFT_CENTER,
                "GPU",
                FontId::monospace(10.0),
                p.subtext0,
            );
            if snap.dgpu_available {
                let pwr_part = snap
                    .dgpu_power_w
                    .map(|pw| format!(" · {pw:.0}W"))
                    .unwrap_or_default();
                let pwr_g = clip.layout_no_wrap(pwr_part, FontId::monospace(10.0), p.subtext0);
                let pw = pwr_g.size().x;
                let ph = pwr_g.size().y;
                clip.galley(pos2(r - pw, top_cy - ph * 0.5), pwr_g, p.subtext0);

                let t_str = snap
                    .dgpu_temp_c
                    .map(|t| format!("{t:.0}°"))
                    .unwrap_or_else(|| "--°".to_owned());
                clip.text(
                    pos2(r - pw, top_cy),
                    Align2::RIGHT_CENTER,
                    t_str,
                    FontId::monospace(10.0),
                    T::temp_color(snap.dgpu_temp_c, p),
                );
            } else {
                clip.text(
                    pos2(r, top_cy),
                    Align2::RIGHT_CENTER,
                    "iGPU",
                    FontId::monospace(10.0),
                    p.subtext0,
                );
            }

            let gpu_pct = clamp_pct(if snap.dgpu_available {
                snap.dgpu_util
            } else {
                snap.igpu_util
            });
            let big_g = clip.layout_no_wrap(format!("{gpu_pct:.0}%"), FontId::monospace(18.0), p.text);
            clip.galley(pos2(l, bot_y_base - big_g.size().y), big_g, p.text);

            let vram_str = if snap.dgpu_available {
                format!(
                    "{:.1}/{:.0}G",
                    finite_nonneg(snap.dgpu_vram_used_gb),
                    finite_nonneg(snap.dgpu_vram_total_gb)
                )
            } else {
                format!("{:.1}G", finite_nonneg(snap.igpu_shared_gb))
            };
            let sub_g = clip.layout_no_wrap(vram_str, FontId::monospace(10.5), p.subtext0);
            clip.galley(
                pos2(r - sub_g.size().x, bot_y_base - sub_g.size().y - 2.0),
                sub_g,
                p.subtext0,
            );
        }

        // Cell 3: MEM
        {
            let cell = Rect::from_min_size(
                pos2(kpi_rect.left() + cell_w * 2.0, kpi_rect.top()),
                vec2(cell_w, kpi_h),
            );
            let l = cell.left() + pad_x;
            let r = cell.right() - pad_x;
            let clip = painter.with_clip_rect(cell.shrink2(vec2(4.0, 2.0)));

            clip.text(
                pos2(l, top_cy),
                Align2::LEFT_CENTER,
                "MEM",
                FontId::monospace(10.0),
                p.subtext0,
            );
            let stby_str = match lang {
                Lang::Zh => format!("缓存 {:.1}G", finite_nonneg(snap.ram_standby_gb)),
                Lang::En => format!("Stby {:.1}G", finite_nonneg(snap.ram_standby_gb)),
            };
            clip.text(
                pos2(r, top_cy),
                Align2::RIGHT_CENTER,
                stby_str,
                FontId::monospace(10.0),
                p.subtext0,
            );

            let big_g = clip.layout_no_wrap(
                format!("{:.0}%", clamp_pct(snap.ram_pct)),
                FontId::monospace(18.0),
                p.text,
            );
            clip.galley(pos2(l, bot_y_base - big_g.size().y), big_g, p.text);

            let mem_sub = format!(
                "{:.1}/{:.0}G",
                finite_nonneg(snap.ram_used_gb),
                finite_nonneg(snap.ram_total_gb)
            );
            let sub_g = clip.layout_no_wrap(mem_sub, FontId::monospace(10.5), p.subtext0);
            clip.galley(
                pos2(r - sub_g.size().x, bot_y_base - sub_g.size().y - 2.0),
                sub_g,
                p.subtext0,
            );
        }

        // Cell 4: I/O · NET
        {
            let cell = Rect::from_min_size(
                pos2(kpi_rect.left() + cell_w * 3.0, kpi_rect.top()),
                vec2(cell_w, kpi_h),
            );
            let l = cell.left() + pad_x;
            let r = cell.right() - pad_x;
            let clip = painter.with_clip_rect(cell.shrink2(vec2(4.0, 2.0)));

            clip.text(
                pos2(l, top_cy),
                Align2::LEFT_CENTER,
                "I/O · NET",
                FontId::monospace(10.0),
                p.subtext0,
            );
            let ping_str = snap
                .net_ping_ms
                .map(|ms| format!("{ms:.0}ms"))
                .unwrap_or_else(|| "--ms".to_owned());
            clip.text(
                pos2(r, top_cy),
                Align2::RIGHT_CENTER,
                ping_str,
                FontId::monospace(10.0),
                p.subtext0,
            );

            let ssd_str = format!(
                "SSD {}",
                T::format_disk_rate(snap.disk_read_bps + snap.disk_write_bps)
            );
            let ssd_g = clip.layout_no_wrap(ssd_str, FontId::monospace(10.0), p.subtext0);
            let ssd_w = ssd_g.size().x;
            let ssd_h = ssd_g.size().y;
            clip.galley(pos2(r - ssd_w, bot_y_base - ssd_h - 2.0), ssd_g, p.subtext0);

            let dn_str = format!("↓{}", T::format_net_rate(snap.net_down_bps));
            let dn_clip = clip.with_clip_rect(Rect::from_min_max(
                pos2(l, kpi_rect.top()),
                pos2((r - ssd_w - 5.0).max(l), kpi_rect.bottom()),
            ));
            let dn_g = dn_clip.layout_no_wrap(dn_str, FontId::monospace(13.5), p.text);
            dn_clip.galley(pos2(l, bot_y_base - dn_g.size().y - 1.5), dn_g, p.text);
        }

        // Full-bleed 1px bottom hairline under KPI strip
        let y = kpi_rect.bottom().floor() - 0.5;
        painter.line_segment([pos2(root.left(), y), pos2(root.right(), y)], rule_stroke);
    }

    // =========================================================================
    // 2. Lower 2-Column Hairline Split (Left 57% | Right 43%)
    // =========================================================================
    let split_x = (root.left() + w * 0.57).round();
    let left_col = Rect::from_min_max(body_rect.min, pos2(split_x, body_rect.bottom()));
    let right_col = Rect::from_min_max(pos2(split_x + 1.0, body_rect.top()), body_rect.max);

    if visible {
        painter.line_segment(
            [pos2(split_x + 0.5, body_rect.top()), pos2(split_x + 0.5, body_rect.bottom())],
            rule_stroke,
        );
    }

    // -------------------------------------------------------------------------
    // Left Column (pad 12x9): Synced Wave + 32T Strip + 2-Line Subsystem Footer
    // -------------------------------------------------------------------------
    let l_pad_x = 12.0_f32;
    let l_in_l = left_col.left() + l_pad_x;
    let l_in_r = left_col.right() - l_pad_x;
    let l_in_w = (l_in_r - l_in_l).max(180.0);

    let thread_rect = Rect::from_min_size(pos2(l_in_l, left_col.top() + 143.0), vec2(l_in_w, 15.0));

    if visible {
        // Trend Header + minimal vector-swatch legend
        let hdr_cy = left_col.top() + 18.0;
        let trend_title = match lang {
            Lang::Zh => "同步趋势",
            Lang::En => "SYNCED TREND",
        };
        painter.text(
            pos2(l_in_l, hdr_cy),
            Align2::LEFT_CENTER,
            trend_title,
            FontId::monospace(10.0),
            p.subtext0,
        );

        let legend: [(&str, Color32); 3] = [("RAM", p.teal), ("GPU", p.mauve), ("CPU", p.pink)];
        let mut lx = l_in_r;
        for (lbl, col) in legend {
            let g = painter.layout_no_wrap(lbl.to_owned(), FontId::monospace(9.5), p.subtext0);
            let gw = g.size().x;
            let gh = g.size().y;
            lx -= gw;
            painter.galley(pos2(lx, hdr_cy - gh * 0.5), g, p.subtext0);
            lx -= 4.0;
            painter.line_segment(
                [pos2(lx - 9.0, hdr_cy), pos2(lx, hdr_cy)],
                Stroke::new(1.6_f32, col),
            );
            lx -= 18.0;
        }

        // Clean borderless 82px 3-series polyline wave
        let wave_rect = Rect::from_min_size(pos2(l_in_l, left_col.top() + 34.0), vec2(l_in_w, 82.0));
        paint_synced_wave(
            &painter,
            wave_rect,
            &snap.hist_cpu,
            &snap.hist_gpu,
            &snap.hist_ram,
            p,
        );

        // Whisper caption above 32-thread strip
        let cap_cy = left_col.top() + 132.0;
        let cap_l = if snap.e_core_threads > 0 {
            match lang {
                Lang::Zh => format!(
                    "{}T · P均 {:.0}% · E均 {:.0}%",
                    snap.logical_threads,
                    clamp_pct(snap.p_avg),
                    clamp_pct(snap.e_avg)
                ),
                Lang::En => format!(
                    "{}T · P {:.0}% · E {:.0}%",
                    snap.logical_threads,
                    clamp_pct(snap.p_avg),
                    clamp_pct(snap.e_avg)
                ),
            }
        } else {
            format!("{}C / {}T", snap.physical_cores, snap.logical_threads)
        };
        painter.text(
            pos2(l_in_l, cap_cy),
            Align2::LEFT_CENTER,
            cap_l,
            FontId::monospace(9.5),
            p.subtext0,
        );

        // 1px hairline divider above subsystem summary
        let div_y = (left_col.top() + 172.0).floor() + 0.5;
        painter.line_segment(
            [pos2(left_col.left(), div_y), pos2(left_col.right(), div_y)],
            rule_stroke,
        );

        // Subsystem Line 1 & Line 2
        let line1_cy = left_col.top() + 194.0;
        let line2_cy = left_col.top() + 218.0;
        let sub_font = FontId::monospace(10.0);

        let l1_right = format!(
            "CTX {:.0}k · IRQ {:.0}k",
            finite_nonneg(snap.ctx_switches_k),
            finite_nonneg(snap.interrupts_k)
        );
        let l1_rg = painter.layout_no_wrap(l1_right, sub_font.clone(), p.subtext0);
        let l1_rw = l1_rg.size().x;
        painter.galley(
            pos2(l_in_r - l1_rw, line1_cy - l1_rg.size().y * 0.5),
            l1_rg,
            p.subtext0,
        );

        let l1_left = if snap.dgpu_available {
            let ps = if snap.dgpu_pstate.is_empty() {
                "--"
            } else {
                snap.dgpu_pstate.as_str()
            };
            format!(
                "GPU {}/{}M · {ps} · iGPU {:.0}%",
                snap.dgpu_clock_mhz,
                snap.dgpu_mem_clock_mhz,
                clamp_pct(snap.igpu_util)
            )
        } else {
            format!(
                "iGPU {:.0}% · {:.1}G",
                clamp_pct(snap.igpu_util),
                finite_nonneg(snap.igpu_shared_gb)
            )
        };
        let l1_clip = painter.with_clip_rect(Rect::from_min_max(
            pos2(l_in_l, div_y),
            pos2((l_in_r - l1_rw - 8.0).max(l_in_l), left_col.bottom()),
        ));
        l1_clip.text(
            pos2(l_in_l, line1_cy),
            Align2::LEFT_CENTER,
            l1_left,
            sub_font.clone(),
            p.subtext0,
        );

        let l2_right = format!("TCP {} · {}", snap.net_tcp_conns, format_power_tag(snap));
        let l2_rg = painter.layout_no_wrap(l2_right, sub_font.clone(), p.subtext0);
        let l2_rw = l2_rg.size().x;
        painter.galley(
            pos2(l_in_r - l2_rw, line2_cy - l2_rg.size().y * 0.5),
            l2_rg,
            p.subtext0,
        );

        let l2_left = format!(
            "NVMe {:.1}ms · {}",
            finite_nonneg(snap.disk_latency_ms),
            format_partitions_compact(snap)
        );
        let l2_clip = painter.with_clip_rect(Rect::from_min_max(
            pos2(l_in_l, div_y),
            pos2((l_in_r - l2_rw - 8.0).max(l_in_l), left_col.bottom()),
        ));
        l2_clip.text(
            pos2(l_in_l, line2_cy),
            Align2::LEFT_CENTER,
            l2_left,
            sub_font,
            p.subtext0,
        );
    }
    paint_thread_micro_strip(ui, thread_rect, "ledger_cpu_threads", snap, p);

    // -------------------------------------------------------------------------
    // Right Column (pad 12x9): Sortable Top-6 Processes + Bottom Hairline Footer
    // -------------------------------------------------------------------------
    let r_pad_x = 12.0_f32;
    let r_in_l = right_col.left() + r_pad_x;
    let r_in_r = right_col.right() - r_pad_x;
    let r_in_w = (r_in_r - r_in_l).max(160.0);

    let hdr_t = right_col.top() + 9.0;
    let hdr_h = 19.0_f32;
    let hdr_cy = hdr_t + hdr_h * 0.5 - 1.0;

    if visible {
        painter.text(
            pos2(r_in_l, hdr_cy),
            Align2::LEFT_CENTER,
            "TOP 6",
            FontId::monospace(10.0),
            p.subtext0,
        );
    }

    // Minimalist underlined sort tabs: CPU  MEM  GPU  DSK (right-aligned)
    let tab_font = FontId::monospace(10.0);
    let mut tab_cursor_r = r_in_r;
    let mut tab_rects: [(SortBy, Rect, f32); 4] = [
        (SortBy::Disk, Rect::NOTHING, 0.0),
        (SortBy::Gpu, Rect::NOTHING, 0.0),
        (SortBy::Mem, Rect::NOTHING, 0.0),
        (SortBy::Cpu, Rect::NOTHING, 0.0),
    ];
    for (idx, variant) in SortBy::ALL.iter().rev().copied().enumerate() {
        let g = painter.layout_no_wrap(variant.label().to_owned(), tab_font.clone(), p.text);
        let gw = g.size().x;
        let hit_w = gw + 6.0;
        let rect = Rect::from_min_max(
            pos2(tab_cursor_r - hit_w, hdr_t),
            pos2(tab_cursor_r, hdr_t + hdr_h),
        );
        tab_rects[idx] = (variant, rect, gw);
        tab_cursor_r -= hit_w + 5.0;
    }

    for (variant, tab_rect, gw) in tab_rects {
        let resp = ui.interact(
            tab_rect,
            ui.make_persistent_id(("ledger_sort_tab", variant.label())),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let active = state.sort_by == variant;
        if resp.clicked() && !active {
            state.sort_by = variant;
            sort_changed = true;
        }
        let is_active = state.sort_by == variant;
        if visible {
            let fg = if is_active || resp.hovered() {
                p.text
            } else {
                p.subtext0
            };
            painter.text(
                pos2(tab_rect.right() - 1.0, hdr_cy),
                Align2::RIGHT_CENTER,
                variant.label(),
                tab_font.clone(),
                fg,
            );
            if is_active {
                let uy = (hdr_t + hdr_h - 1.5).floor() + 0.25;
                painter.line_segment(
                    [pos2(tab_rect.right() - gw - 2.0, uy), pos2(tab_rect.right(), uy)],
                    Stroke::new(1.5_f32, p.pink),
                );
            }
        }
    }

    // 6 crisp aligned process rows: Name | CPU% | MEM | GPU/DSK
    let col4_w = 42.0_f32;
    let col3_w = 48.0_f32;
    let col2_w = 44.0_f32;
    let x_c4_r = r_in_r;
    let x_c3_r = x_c4_r - col4_w - 7.0;
    let x_c2_r = x_c3_r - col3_w - 7.0;
    let x_name_r = (x_c2_r - col2_w - 8.0).max(r_in_l + 64.0);

    let order = sort_process_indices(&snap.processes, state.sort_by);
    let rows_t = right_col.top() + 36.0;
    let row_h = 27.0_f32;
    let row_font = FontId::monospace(10.5);

    for row_idx in 0..6usize {
        let row_rect = Rect::from_min_size(
            pos2(r_in_l - 4.0, rows_t + row_idx as f32 * row_h),
            vec2(r_in_w + 8.0, row_h),
        );
        let row_resp = ui.interact(
            row_rect,
            ui.make_persistent_id(("ledger_proc_row", row_idx)),
            Sense::hover(),
        );

        let Some(&proc_idx) = order.get(row_idx) else {
            continue;
        };
        let pr = &snap.processes[proc_idx];

        if visible {
            if row_resp.hovered() {
                painter.rect_filled(
                    row_rect,
                    CornerRadius::same(2),
                    T::with_alpha(p.surface0, if p.is_dark { 105 } else { 130 }),
                );
            }

            let cy = row_rect.center().y;
            let name_col = if row_idx == 0 { p.text } else { p.subtext1 };
            let name_str = truncate_to_width(&painter, &pr.name, &row_font, x_name_r - r_in_l);
            painter.text(
                pos2(r_in_l, cy),
                Align2::LEFT_CENTER,
                name_str,
                row_font.clone(),
                name_col,
            );

            let cpu_s = format!("{:.1}%", finite_nonneg(pr.cpu_pct));
            let mem_s = format_proc_mem(pr.mem_gb);
            let (c4_s, c4_col) = if state.sort_by == SortBy::Disk {
                let s = format_proc_disk(pr.disk_mbps);
                let col = if pr.disk_mbps >= 10.0 { p.pink } else { p.text };
                (s, col)
            } else {
                let s = if pr.gpu_pct >= 0.5 {
                    format!("{:.0}%", clamp_pct(pr.gpu_pct))
                } else {
                    "0%".to_owned()
                };
                let col = if state.sort_by == SortBy::Gpu {
                    if pr.gpu_pct >= 15.0 { p.pink } else { p.text }
                } else {
                    p.subtext0
                };
                (s, col)
            };

            let c_col = if state.sort_by == SortBy::Cpu {
                if pr.cpu_pct >= 20.0 { p.pink } else { p.text }
            } else {
                p.subtext0
            };
            let m_col = if state.sort_by == SortBy::Mem {
                if pr.mem_gb >= 2.0 { p.pink } else { p.text }
            } else {
                p.subtext0
            };

            painter.text(
                pos2(x_c2_r, cy),
                Align2::RIGHT_CENTER,
                cpu_s,
                row_font.clone(),
                c_col,
            );
            painter.text(
                pos2(x_c3_r, cy),
                Align2::RIGHT_CENTER,
                mem_s,
                row_font.clone(),
                m_col,
            );
            painter.text(
                pos2(x_c4_r, cy),
                Align2::RIGHT_CENTER,
                c4_s,
                row_font.clone(),
                c4_col,
            );
        }

        row_resp.on_hover_text(format!(
            "{} (PID {}) · CPU {:.1}% · MEM {} · GPU {:.0}% · DSK {}",
            pr.name,
            pr.pid,
            finite_nonneg(pr.cpu_pct),
            format_proc_mem(pr.mem_gb),
            clamp_pct(pr.gpu_pct),
            format_proc_disk(pr.disk_mbps)
        ));
    }

    // Bottom 1px hairline footer in Right Column
    if visible {
        let foot_y = (right_col.bottom() - 36.0).floor() + 0.5;
        painter.line_segment(
            [pos2(right_col.left(), foot_y), pos2(right_col.right(), foot_y)],
            rule_stroke,
        );

        let foot_cy = (foot_y + right_col.bottom()) * 0.5;
        let left_foot = match lang {
            Lang::Zh => format!("{} 进程 · {} 线程", snap.proc_count, snap.thread_count),
            Lang::En => format!("{} procs · {}T", snap.proc_count, snap.thread_count),
        };
        let up_str = T::format_uptime(snap.uptime_sec);
        let up_g = painter.layout_no_wrap(up_str, FontId::monospace(10.0), p.subtext0);
        let up_w = up_g.size().x;
        painter.galley(
            pos2(r_in_r - up_w, foot_cy - up_g.size().y * 0.5),
            up_g,
            p.subtext0,
        );

        let foot_clip = painter.with_clip_rect(Rect::from_min_max(
            pos2(r_in_l, foot_y),
            pos2((r_in_r - up_w - 6.0).max(r_in_l), right_col.bottom()),
        ));
        foot_clip.text(
            pos2(r_in_l, foot_cy),
            Align2::LEFT_CENTER,
            left_foot,
            FontId::monospace(10.0),
            p.subtext0,
        );
    }

    sort_changed
}

//! Mode K: Spec Sheet — flat architectural full-telemetry sheet with 1px full-bleed hairlines.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke,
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

fn format_topo(snap: &TelemetrySnapshot) -> String {
    if snap.e_core_threads > 0 {
        let p_cores = if snap.p_core_threads >= 2 {
            snap.p_core_threads / 2
        } else {
            snap.p_core_threads
        };
        format!(
            "{}P+{}E/{}T",
            p_cores, snap.e_core_threads, snap.logical_threads
        )
    } else {
        format!("{}C/{}T", snap.physical_cores, snap.logical_threads)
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

fn short_nic_name(iface: &str) -> String {
    let trimmed = iface.trim();
    if trimmed.is_empty() {
        return "NET".to_owned();
    }
    let count = trimmed.chars().count();
    if count <= 8 {
        trimmed.to_owned()
    } else {
        let mut out: String = trimmed.chars().take(7).collect();
        out.push('…');
        out
    }
}

fn format_gb_compact(gb: f32) -> String {
    let v = finite_nonneg(gb);
    if v >= 100.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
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

fn paint_tracked_text(
    painter: &egui::Painter,
    left_center: Pos2,
    text: &str,
    font: &FontId,
    color: Color32,
    tracking: f32,
) -> f32 {
    let mut x = left_center.x;
    let mut last_idx = 0usize;
    let total = text.chars().count();
    for ch in text.chars() {
        last_idx += 1;
        let g = painter.layout_no_wrap(ch.to_string(), font.clone(), color);
        let w = g.size().x;
        let h = g.size().y;
        painter.galley(pos2(x, left_center.y - h * 0.5), g, color);
        x += w + if last_idx < total { tracking } else { 0.0 };
    }
    x
}

fn paint_hairline_h(painter: &egui::Painter, left: f32, right: f32, y: f32, color: Color32) {
    let py = y.floor() - 0.5;
    painter.line_segment([pos2(left, py), pos2(right, py)], Stroke::new(1.0_f32, color));
}

fn paint_flat_bar(
    painter: &egui::Painter,
    rect: Rect,
    segments: &[(f32, Color32)],
    track_col: Color32,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, track_col);
    let mut x = rect.left();
    for &(frac, col) in segments {
        let f = if frac.is_finite() {
            frac.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut fw = rect.width() * f;
        if x + fw > rect.right() {
            fw = (rect.right() - x).max(0.0);
        }
        if fw >= 0.75 {
            painter.rect_filled(
                Rect::from_min_size(pos2(x, rect.top()), vec2(fw, rect.height())),
                CornerRadius::ZERO,
                col,
            );
            x += fw;
        }
    }
}

/// Paints a single-row N-thread flat micro-bar strip (zero outer box, live hover tooltip).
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

/// Render Mode K · Spec Sheet (`432px` wide).
/// Returns `true` if `state.sort_by` changed.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut sort_changed = false;
    let w = ui.available_width().max(360.0);
    let pad_x = 12.0_f32;

    // Band vertical heights (total = 466px; crisp architectural cadence)
    let h_hdr = 28.0_f32;
    let h_cpu = 88.0_f32;
    let h_gpu = 88.0_f32;
    let h_mem = 62.0_f32;
    let h_io = 66.0_f32;
    let h_proc = 134.0_f32;
    let total_h = h_hdr + h_cpu + h_gpu + h_mem + h_io + h_proc;

    let (root, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());

    let b1 = Rect::from_min_size(root.min, vec2(w, h_hdr));
    let b2 = Rect::from_min_size(pos2(root.left(), b1.bottom()), vec2(w, h_cpu));
    let b3 = Rect::from_min_size(pos2(root.left(), b2.bottom()), vec2(w, h_gpu));
    let b4 = Rect::from_min_size(pos2(root.left(), b3.bottom()), vec2(w, h_mem));
    let b5 = Rect::from_min_size(pos2(root.left(), b4.bottom()), vec2(w, h_io));
    let b6 = Rect::from_min_size(pos2(root.left(), b5.bottom()), vec2(w, h_proc));

    let inner_l = root.left() + pad_x;
    let inner_r = root.right() - pad_x;
    let inner_w = (inner_r - inner_l).max(200.0);

    let visible = ui.is_rect_visible(root);
    let painter = ui.painter_at(root);

    // =========================================================================
    // Band 1: Top Header Strip (pad 12x6)
    // =========================================================================
    if visible {
        let cy = b1.center().y;
        let end_brand = paint_tracked_text(
            &painter,
            pos2(inner_l, cy),
            "PERFLITE",
            &FontId::monospace(10.5),
            p.text,
            0.8,
        );
        let topo = format!(" · {}", format_topo(snap));
        painter.text(
            pos2(end_brand + 1.0, cy),
            Align2::LEFT_CENTER,
            topo,
            FontId::monospace(10.0),
            p.subtext0,
        );

        let right_str = format!(
            "UP {} · {}",
            T::format_uptime(snap.uptime_sec),
            format_power_tag(snap)
        );
        painter.text(
            pos2(inner_r, cy),
            Align2::RIGHT_CENTER,
            right_str,
            FontId::monospace(10.0),
            p.subtext0,
        );

        paint_hairline_h(&painter, root.left(), root.right(), b1.bottom(), p.surface1);
    }

    // =========================================================================
    // Band 2: CPU (pad 12x8)
    // =========================================================================
    let cpu_inner_t = b2.top() + 8.0;
    let thread_strip_rect = Rect::from_min_size(
        pos2(inner_l, cpu_inner_t + 31.0),
        vec2(inner_w, 22.0),
    );
    if visible {
        let cpu_pct = clamp_pct(snap.cpu_total);
        let lbl_g = painter.layout_no_wrap("CPU".to_owned(), FontId::monospace(10.0), p.subtext0);
        let big_g =
            painter.layout_no_wrap(format!("{cpu_pct:.0}%"), FontId::monospace(21.0), p.text);
        let temp_str = snap
            .cpu_temp_c
            .map(|t| format!("{t:.0}°C"))
            .unwrap_or_else(|| "--°C".to_owned());
        let temp_col = T::temp_color(snap.cpu_temp_c, p);
        let temp_g = painter.layout_no_wrap(temp_str, FontId::monospace(11.5), temp_col);

        let big_h = big_g.size().y;
        let big_w = big_g.size().x;
        let lbl_w = lbl_g.size().x;
        let lbl_h = lbl_g.size().y;
        let temp_h = temp_g.size().y;

        let big_y = cpu_inner_t - 1.0;
        let baseline_y = big_y + big_h;

        painter.galley(pos2(inner_l, baseline_y - lbl_h - 3.5), lbl_g, p.subtext0);
        painter.galley(pos2(inner_l + lbl_w + 8.0, big_y), big_g, p.text);
        painter.galley(
            pos2(inner_l + lbl_w + 8.0 + big_w + 8.0, baseline_y - temp_h - 3.0),
            temp_g,
            temp_col,
        );

        let clk_str = if snap.e_core_threads > 0 {
            format!(
                "P {:.2} · E {:.2}G",
                finite_nonneg(snap.p_ghz),
                finite_nonneg(snap.e_ghz)
            )
        } else {
            format!("{:.2} GHz", finite_nonneg(snap.cpu_ghz))
        };
        painter.text(
            pos2(inner_r, baseline_y - 9.0),
            Align2::RIGHT_CENTER,
            clk_str,
            FontId::monospace(10.5),
            p.subtext0,
        );

        // Bottom meta row
        let meta_cy = b2.bottom() - 14.0;
        let left_meta = if snap.e_core_threads > 0 {
            match lang {
                Lang::Zh => format!(
                    "P均 {:.0}% · E均 {:.0}%",
                    clamp_pct(snap.p_avg),
                    clamp_pct(snap.e_avg)
                ),
                Lang::En => format!(
                    "P avg {:.0}% · E avg {:.0}%",
                    clamp_pct(snap.p_avg),
                    clamp_pct(snap.e_avg)
                ),
            }
        } else {
            format!("{}C / {}T", snap.physical_cores, snap.logical_threads)
        };
        let right_meta = format!(
            "CTX {:.0}k/s · IRQ {:.0}k/s",
            finite_nonneg(snap.ctx_switches_k),
            finite_nonneg(snap.interrupts_k)
        );
        painter.text(
            pos2(inner_l, meta_cy),
            Align2::LEFT_CENTER,
            left_meta,
            FontId::monospace(10.0),
            p.subtext0,
        );
        painter.text(
            pos2(inner_r, meta_cy),
            Align2::RIGHT_CENTER,
            right_meta,
            FontId::monospace(10.0),
            p.subtext0,
        );

        paint_hairline_h(&painter, root.left(), root.right(), b2.bottom(), p.surface1);
    }
    paint_thread_micro_strip(ui, thread_strip_rect, "spec_cpu_threads", snap, p);

    // =========================================================================
    // Band 3: GPU (pad 12x8)
    // =========================================================================
    if visible {
        let gpu_t = b3.top() + 8.0;
        let gpu_pct = clamp_pct(if snap.dgpu_available {
            snap.dgpu_util
        } else {
            snap.igpu_util
        });

        let lbl_g = painter.layout_no_wrap("GPU".to_owned(), FontId::monospace(10.0), p.subtext0);
        let big_g =
            painter.layout_no_wrap(format!("{gpu_pct:.0}%"), FontId::monospace(21.0), p.text);
        let (temp_str, temp_col) = if snap.dgpu_available {
            let s = snap
                .dgpu_temp_c
                .map(|t| format!("{t:.0}°C"))
                .unwrap_or_else(|| "--°C".to_owned());
            (s, T::temp_color(snap.dgpu_temp_c, p))
        } else {
            ("iGPU".to_owned(), p.subtext0)
        };
        let temp_g = painter.layout_no_wrap(temp_str, FontId::monospace(11.5), temp_col);

        let big_h = big_g.size().y;
        let big_w = big_g.size().x;
        let lbl_w = lbl_g.size().x;
        let lbl_h = lbl_g.size().y;
        let temp_h = temp_g.size().y;

        let big_y = gpu_t - 1.0;
        let baseline_y = big_y + big_h;

        painter.galley(pos2(inner_l, baseline_y - lbl_h - 3.5), lbl_g, p.subtext0);
        painter.galley(pos2(inner_l + lbl_w + 8.0, big_y), big_g, p.text);
        painter.galley(
            pos2(inner_l + lbl_w + 8.0 + big_w + 8.0, baseline_y - temp_h - 3.0),
            temp_g,
            temp_col,
        );

        let right_top = if snap.dgpu_available {
            let pwr = snap
                .dgpu_power_w
                .map(|pw| format!("{pw:.0}W"))
                .unwrap_or_else(|| "--W".to_owned());
            let ps = if snap.dgpu_pstate.is_empty() {
                "--"
            } else {
                snap.dgpu_pstate.as_str()
            };
            format!("{pwr} · {ps} · iGPU {:.0}%", clamp_pct(snap.igpu_util))
        } else {
            match lang {
                Lang::Zh => format!("仅核显 · 共享 {:.1}G", finite_nonneg(snap.igpu_shared_gb)),
                Lang::En => format!("iGPU · Shared {:.1}G", finite_nonneg(snap.igpu_shared_gb)),
            }
        };
        painter.text(
            pos2(inner_r, baseline_y - 9.0),
            Align2::RIGHT_CENTER,
            right_top,
            FontId::monospace(10.5),
            p.subtext0,
        );

        // VRAM row + crisp 3px flat bar
        let vram_cy = gpu_t + 37.5;
        let (vram_lbl, vram_val, vram_frac) = if snap.dgpu_available {
            let used = finite_nonneg(snap.dgpu_vram_used_gb);
            let tot = finite_nonneg(snap.dgpu_vram_total_gb);
            let frac = if tot > 0.01 {
                (used / tot).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (
                "VRAM",
                format!("{used:.1} / {tot:.1} GB ({:.0}%)", frac * 100.0),
                frac,
            )
        } else {
            let shd = finite_nonneg(snap.igpu_shared_gb);
            let lbl = match lang {
                Lang::Zh => "共享显存",
                Lang::En => "SHARED",
            };
            (lbl, format!("{shd:.2} GB"), gpu_pct / 100.0)
        };

        painter.text(
            pos2(inner_l, vram_cy),
            Align2::LEFT_CENTER,
            vram_lbl,
            FontId::monospace(10.0),
            p.subtext0,
        );
        painter.text(
            pos2(inner_r, vram_cy),
            Align2::RIGHT_CENTER,
            vram_val,
            FontId::monospace(10.0),
            p.subtext1,
        );

        let vram_bar = Rect::from_min_size(pos2(inner_l, gpu_t + 47.0), vec2(inner_w, 3.0));
        paint_flat_bar(&painter, vram_bar, &[(vram_frac, p.mauve)], p.surface0);

        // Bottom meta row
        let meta_cy = b3.bottom() - 14.0;
        let (left_meta, right_meta) = if snap.dgpu_available {
            (
                format!("CLK {} / {}M", snap.dgpu_clock_mhz, snap.dgpu_mem_clock_mhz),
                format!(
                    "ENC {}% · DEC {}% · MC {:.0}%",
                    snap.dgpu_enc_pct,
                    snap.dgpu_dec_pct,
                    clamp_pct(snap.dgpu_mem_ctrl)
                ),
            )
        } else {
            (
                snap.dgpu_short.clone(),
                format!("iGPU {:.0}%", clamp_pct(snap.igpu_util)),
            )
        };
        painter.text(
            pos2(inner_l, meta_cy),
            Align2::LEFT_CENTER,
            left_meta,
            FontId::monospace(10.0),
            p.subtext0,
        );
        painter.text(
            pos2(inner_r, meta_cy),
            Align2::RIGHT_CENTER,
            right_meta,
            FontId::monospace(10.0),
            p.subtext0,
        );

        paint_hairline_h(&painter, root.left(), root.right(), b3.bottom(), p.surface1);
    }

    // =========================================================================
    // Band 4: MEM (pad 12x7)
    // =========================================================================
    if visible {
        let mem_t = b4.top() + 7.0;
        let ram_pct = clamp_pct(snap.ram_pct);
        let lbl_g = painter.layout_no_wrap("MEM".to_owned(), FontId::monospace(10.0), p.subtext0);
        let val_g =
            painter.layout_no_wrap(format!("{ram_pct:.0}%"), FontId::monospace(16.0), p.text);
        let val_h = val_g.size().y;
        let lbl_w = lbl_g.size().x;
        let lbl_h = lbl_g.size().y;
        let baseline_y = mem_t + val_h;

        painter.galley(pos2(inner_l, baseline_y - lbl_h - 2.5), lbl_g, p.subtext0);
        painter.galley(pos2(inner_l + lbl_w + 8.0, mem_t), val_g, p.text);

        painter.text(
            pos2(inner_r, baseline_y - 7.5),
            Align2::RIGHT_CENTER,
            format!(
                "{:.1} / {:.1} GB",
                finite_nonneg(snap.ram_used_gb),
                finite_nonneg(snap.ram_total_gb)
            ),
            FontId::monospace(11.0),
            p.text,
        );

        // Flat 3-segment 3px bar: Active (pink) | Standby (muted teal) | Modified (mauve)
        let tot = finite_nonneg(snap.ram_total_gb).max(0.1);
        let used_f = (finite_nonneg(snap.ram_used_gb) / tot).clamp(0.0, 1.0);
        let stby_f =
            (finite_nonneg(snap.ram_standby_gb) / tot).clamp(0.0, (1.0 - used_f).max(0.0));
        let mod_f = (finite_nonneg(snap.ram_modified_gb) / tot)
            .clamp(0.0, (1.0 - used_f - stby_f).max(0.0));
        let stby_col = T::with_alpha(p.teal, if p.is_dark { 175 } else { 165 });

        let mem_bar = Rect::from_min_size(pos2(inner_l, mem_t + 25.0), vec2(inner_w, 3.0));
        paint_flat_bar(
            &painter,
            mem_bar,
            &[(used_f, p.pink), (stby_f, stby_col), (mod_f, p.mauve)],
            p.surface0,
        );

        // Bottom meta row
        let meta_cy = b4.bottom() - 13.5;
        let (left_meta, right_meta) = match lang {
            Lang::Zh => (
                format!(
                    "活跃 {:.1}G · 缓存 {:.1}G",
                    finite_nonneg(snap.ram_used_gb),
                    finite_nonneg(snap.ram_standby_gb)
                ),
                format!(
                    "提交 {:.1}G · 分页 {:.1}G",
                    finite_nonneg(snap.ram_commit_gb),
                    finite_nonneg(snap.swap_used_gb)
                ),
            ),
            Lang::En => (
                format!(
                    "Act {:.1}G · Stby {:.1}G",
                    finite_nonneg(snap.ram_used_gb),
                    finite_nonneg(snap.ram_standby_gb)
                ),
                format!(
                    "Cmt {:.1}G · Swp {:.1}G",
                    finite_nonneg(snap.ram_commit_gb),
                    finite_nonneg(snap.swap_used_gb)
                ),
            ),
        };
        painter.text(
            pos2(inner_l, meta_cy),
            Align2::LEFT_CENTER,
            left_meta,
            FontId::monospace(10.0),
            p.subtext0,
        );
        painter.text(
            pos2(inner_r, meta_cy),
            Align2::RIGHT_CENTER,
            right_meta,
            FontId::monospace(10.0),
            p.subtext0,
        );

        paint_hairline_h(&painter, root.left(), root.right(), b4.bottom(), p.surface1);
    }

    // =========================================================================
    // Band 5: DISK | NET 2-col Hairline Split (pad 12x7)
    // =========================================================================
    if visible {
        let mid_x = b5.center().x.round();
        let top_cy = b5.top() + 14.5;
        let mid_cy = b5.top() + 33.5;
        let bot_cy = b5.bottom() - 13.0;

        // Left half: DISK
        {
            let l = b5.left() + pad_x;
            let r = mid_x - pad_x;
            let clip = painter.with_clip_rect(Rect::from_min_max(
                pos2(l, b5.top()),
                pos2(r, b5.bottom()),
            ));
            clip.text(
                pos2(l, top_cy),
                Align2::LEFT_CENTER,
                "DISK",
                FontId::monospace(10.0),
                p.subtext0,
            );
            clip.text(
                pos2(r, top_cy),
                Align2::RIGHT_CENTER,
                format!(
                    "{:.0}% · {:.1}ms",
                    clamp_pct(snap.disk_active_pct),
                    finite_nonneg(snap.disk_latency_ms)
                ),
                FontId::monospace(10.0),
                p.subtext0,
            );

            clip.text(
                pos2(l, mid_cy),
                Align2::LEFT_CENTER,
                format!(
                    "R {}  W {}",
                    T::format_disk_rate(snap.disk_read_bps),
                    T::format_disk_rate(snap.disk_write_bps)
                ),
                FontId::monospace(11.0),
                p.text,
            );

            let iops = snap.disk_read_iops.saturating_add(snap.disk_write_iops);
            let iops_str = format!("{iops} IOPS");
            let iops_g = clip.layout_no_wrap(iops_str, FontId::monospace(9.5), p.subtext0);
            let iops_w = iops_g.size().x;
            clip.galley(pos2(r - iops_w, bot_cy - iops_g.size().y * 0.5), iops_g, p.subtext0);

            let part_clip = clip.with_clip_rect(Rect::from_min_max(
                pos2(l, b5.top()),
                pos2((r - iops_w - 6.0).max(l), b5.bottom()),
            ));
            part_clip.text(
                pos2(l, bot_cy),
                Align2::LEFT_CENTER,
                format_partitions_compact(snap),
                FontId::monospace(9.5),
                p.subtext0,
            );
        }

        // Right half: NET
        {
            let l = mid_x + 1.0 + pad_x;
            let r = b5.right() - pad_x;
            let clip = painter.with_clip_rect(Rect::from_min_max(
                pos2(l, b5.top()),
                pos2(r, b5.bottom()),
            ));

            let ping_str = snap
                .net_ping_ms
                .map(|ms| format!("{ms:.0}ms"))
                .unwrap_or_else(|| "--ms".to_owned());
            let ping_g = clip.layout_no_wrap(ping_str, FontId::monospace(10.0), p.subtext0);
            let ping_w = ping_g.size().x;
            clip.galley(pos2(r - ping_w, top_cy - ping_g.size().y * 0.5), ping_g, p.subtext0);

            let nic_lbl = if snap.net_link_mbps >= 10_000 {
                format!(
                    "{} {:.0}G",
                    short_nic_name(&snap.net_iface),
                    snap.net_link_mbps as f32 / 1000.0
                )
            } else if snap.net_link_mbps > 0 {
                format!("{} {}M", short_nic_name(&snap.net_iface), snap.net_link_mbps)
            } else {
                short_nic_name(&snap.net_iface)
            };
            let nic_clip = clip.with_clip_rect(Rect::from_min_max(
                pos2(l, b5.top()),
                pos2((r - ping_w - 6.0).max(l), b5.bottom()),
            ));
            nic_clip.text(
                pos2(l, top_cy),
                Align2::LEFT_CENTER,
                nic_lbl,
                FontId::monospace(10.0),
                p.subtext0,
            );

            clip.text(
                pos2(l, mid_cy),
                Align2::LEFT_CENTER,
                format!(
                    "↓{}  ↑{}",
                    T::format_net_rate(snap.net_down_bps),
                    T::format_net_rate(snap.net_up_bps)
                ),
                FontId::monospace(11.0),
                p.text,
            );

            let tcp_str = format!("TCP {}", snap.net_tcp_conns);
            let tcp_g = clip.layout_no_wrap(tcp_str, FontId::monospace(9.5), p.subtext0);
            let tcp_w = tcp_g.size().x;
            clip.galley(pos2(r - tcp_w, bot_cy - tcp_g.size().y * 0.5), tcp_g, p.subtext0);

            let tot_str = match lang {
                Lang::Zh => format!(
                    "累计 {}/{}G",
                    format_gb_compact(snap.net_rx_total_gb),
                    format_gb_compact(snap.net_tx_total_gb)
                ),
                Lang::En => format!(
                    "Tot {}/{}G",
                    format_gb_compact(snap.net_rx_total_gb),
                    format_gb_compact(snap.net_tx_total_gb)
                ),
            };
            let tot_clip = clip.with_clip_rect(Rect::from_min_max(
                pos2(l, b5.top()),
                pos2((r - tcp_w - 6.0).max(l), b5.bottom()),
            ));
            tot_clip.text(
                pos2(l, bot_cy),
                Align2::LEFT_CENTER,
                tot_str,
                FontId::monospace(9.5),
                p.subtext0,
            );
        }

        // Crisp 1px vertical center divider + bottom hairline
        painter.line_segment(
            [pos2(mid_x + 0.5, b5.top()), pos2(mid_x + 0.5, b5.bottom())],
            Stroke::new(1.0_f32, p.surface1),
        );
        paint_hairline_h(&painter, root.left(), root.right(), b5.bottom(), p.surface1);
    }

    // =========================================================================
    // Band 6: Borderless Sortable Top-5 Processes (pad 12x7)
    // =========================================================================
    let hdr_t = b6.top() + 7.0;
    let hdr_h = 19.0_f32;
    let hdr_cy = hdr_t + hdr_h * 0.5 - 1.0;

    // Strictly column-aligned layout shared between sort tabs and all 5 rows
    let col_gap = 8.0_f32;
    let dsk_w = 48.0_f32;
    let gpu_w = 40.0_f32;
    let mem_w = 52.0_f32;
    let cpu_w = 46.0_f32;

    let x_dsk_r = inner_r;
    let x_gpu_r = x_dsk_r - dsk_w - col_gap;
    let x_mem_r = x_gpu_r - gpu_w - col_gap;
    let x_cpu_r = x_mem_r - mem_w - col_gap;
    let x_name_r = (x_cpu_r - cpu_w - 10.0).max(inner_l + 90.0);

    if visible {
        let title = format!("PROCESSES · {} / {}T", snap.proc_count, snap.thread_count);
        let title_clip = painter.with_clip_rect(Rect::from_min_max(
            pos2(inner_l, hdr_t),
            pos2((x_cpu_r - cpu_w - 6.0).max(inner_l), hdr_t + hdr_h),
        ));
        title_clip.text(
            pos2(inner_l, hdr_cy),
            Align2::LEFT_CENTER,
            title,
            FontId::monospace(10.0),
            p.subtext0,
        );
    }

    // Minimalist underlined sort tabs aligned directly over their columns
    let tab_specs: [(SortBy, f32, f32); 4] = [
        (SortBy::Cpu, x_cpu_r - cpu_w, x_cpu_r),
        (SortBy::Mem, x_mem_r - mem_w, x_mem_r),
        (SortBy::Gpu, x_gpu_r - gpu_w, x_gpu_r),
        (SortBy::Disk, x_dsk_r - dsk_w, x_dsk_r),
    ];

    for (variant, col_l, col_r) in tab_specs {
        let tab_rect = Rect::from_min_max(pos2(col_l, hdr_t), pos2(col_r, hdr_t + hdr_h));
        let resp = ui.interact(
            tab_rect,
            ui.make_persistent_id(("spec_sort_tab", variant.label())),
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
            let g = painter.layout_no_wrap(
                variant.label().to_owned(),
                FontId::monospace(10.0),
                fg,
            );
            let gw = g.size().x;
            let gh = g.size().y;
            painter.galley(pos2(col_r - gw, hdr_cy - gh * 0.5), g, fg);
            if is_active {
                let uy = (hdr_t + hdr_h - 1.5).floor() + 0.25;
                painter.line_segment(
                    [pos2(col_r - gw - 1.0, uy), pos2(col_r, uy)],
                    Stroke::new(1.5_f32, p.pink),
                );
            }
        }
    }

    // 5 crisp monospace process rows
    let order = sort_process_indices(&snap.processes, state.sort_by);
    let rows_t = hdr_t + hdr_h + 4.0;
    let row_h = 19.0_f32;
    let row_font = FontId::monospace(10.5);

    for row_idx in 0..5usize {
        let row_rect = Rect::from_min_size(
            pos2(inner_l - 4.0, rows_t + row_idx as f32 * row_h),
            vec2(inner_w + 8.0, row_h),
        );
        let row_resp = ui.interact(
            row_rect,
            ui.make_persistent_id(("spec_proc_row", row_idx)),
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
            let name_str = truncate_to_width(&painter, &pr.name, &row_font, x_name_r - inner_l);
            painter.text(
                pos2(inner_l, cy),
                Align2::LEFT_CENTER,
                name_str,
                row_font.clone(),
                name_col,
            );

            let cpu_s = format!("{:.1}%", finite_nonneg(pr.cpu_pct));
            let mem_s = format_proc_mem(pr.mem_gb);
            let gpu_s = if pr.gpu_pct >= 0.5 {
                format!("{:.0}%", clamp_pct(pr.gpu_pct))
            } else {
                "0%".to_owned()
            };
            let dsk_s = format_proc_disk(pr.disk_mbps);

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
            let g_col = if state.sort_by == SortBy::Gpu {
                if pr.gpu_pct >= 15.0 { p.pink } else { p.text }
            } else {
                p.subtext0
            };
            let d_col = if state.sort_by == SortBy::Disk {
                if pr.disk_mbps >= 10.0 { p.pink } else { p.text }
            } else {
                p.subtext0
            };

            painter.text(
                pos2(x_cpu_r, cy),
                Align2::RIGHT_CENTER,
                cpu_s,
                row_font.clone(),
                c_col,
            );
            painter.text(
                pos2(x_mem_r, cy),
                Align2::RIGHT_CENTER,
                mem_s,
                row_font.clone(),
                m_col,
            );
            painter.text(
                pos2(x_gpu_r, cy),
                Align2::RIGHT_CENTER,
                gpu_s,
                row_font.clone(),
                g_col,
            );
            painter.text(
                pos2(x_dsk_r, cy),
                Align2::RIGHT_CENTER,
                dsk_s,
                row_font.clone(),
                d_col,
            );
        }

        row_resp.on_hover_text(format!("{} (PID {})", pr.name, pr.pid));
    }

    sort_changed
}

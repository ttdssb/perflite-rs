//! Mode M: Precision Rail — ultra-slim 280px vertical telemetry rail with 6 hairline-divided bands.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Rect, Sense, Stroke,
};

use crate::i18n::Lang;
use crate::modes::ModeState;
use crate::telemetry::TelemetrySnapshot;
use crate::theme::{self as T, Palette};
use crate::widgets::SortBy;

const PAD_X: f32 = 11.0;
const PAD_Y: f32 = 7.0;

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

/// Paints a crisp full-width 1px hairline divider in `p.surface1`.
fn paint_hairline(ui: &mut egui::Ui, width: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let y = rect.top().floor() + 0.5;
        ui.painter().line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0_f32, p.surface1),
        );
    }
}

/// Paints a 2px crisp flat bar with 1 or 2 segments on `p.surface0` track.
fn paint_flat_bar(
    painter: &egui::Painter,
    rect: Rect,
    seg1_frac: f32,
    seg1_col: Color32,
    seg2: Option<(f32, Color32)>,
    p: &Palette,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, p.surface0);
    let f1 = if seg1_frac.is_finite() {
        seg1_frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let w1 = (rect.width() * f1).min(rect.width());
    if w1 >= 1.0 {
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(w1, rect.height())),
            CornerRadius::ZERO,
            seg1_col,
        );
    }

    if let Some((seg2_frac, seg2_col)) = seg2 {
        let f2 = if seg2_frac.is_finite() {
            seg2_frac.clamp(0.0, (1.0 - f1).max(0.0))
        } else {
            0.0
        };
        let x2 = rect.left() + w1;
        let w2 = (rect.width() * f2).min((rect.right() - x2).max(0.0));
        if w2 >= 1.0 {
            painter.rect_filled(
                Rect::from_min_size(pos2(x2, rect.top()), vec2(w2, rect.height())),
                CornerRadius::ZERO,
                seg2_col,
            );
        }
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

/// Compact adapter alias for slim layouts.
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
    if chars.len() <= 10 {
        trimmed.to_owned()
    } else {
        let mut s: String = chars[..9].iter().collect();
        s.push('…');
        s
    }
}

/// Paints left and right footer items in `9.5px` monospace with strict non-overlapping clip.
#[allow(clippy::too_many_arguments)]
fn paint_lr_row(
    painter: &egui::Painter,
    left_x: f32,
    right_x: f32,
    cy: f32,
    row_top: f32,
    row_bot: f32,
    left_txt: &str,
    left_col: Color32,
    right_txt: &str,
    right_col: Color32,
    font: &FontId,
) {
    let rg = painter.layout_no_wrap(right_txt.to_owned(), font.clone(), right_col);
    let rw = rg.size().x;
    let rh = rg.size().y;
    painter.galley(pos2(right_x - rw, cy - rh * 0.5), rg, right_col);

    let left_max_x = (right_x - rw - 6.0).max(left_x);
    let clip = painter.with_clip_rect(Rect::from_min_max(
        pos2(left_x, row_top),
        pos2(left_max_x, row_bot),
    ));
    clip.text(
        pos2(left_x, cy),
        Align2::LEFT_CENTER,
        left_txt,
        font.clone(),
        left_col,
    );
}

/// Render Mode M · Precision Rail (target width `280px`).
/// Returns `true` if `state.sort_by` changed on click.
pub fn render(
    ui: &mut egui::Ui,
    snap: &TelemetrySnapshot,
    state: &mut ModeState,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(240.0);

    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

    let lbl_font = FontId::monospace(10.0);
    let meta_font = FontId::monospace(10.5);
    let big_font = FontId::monospace(15.5);
    let sub_font = FontId::monospace(9.5);
    let row_font = FontId::monospace(10.5);

    // =========================================================================
    // Band 1: CPU
    // =========================================================================
    {
        let band_h = PAD_Y + 18.0 + 5.0 + 2.0 + 5.0 + 13.0 + PAD_Y;
        let (rect, _) = ui.allocate_exact_size(vec2(w, band_h), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            let inner = Rect::from_min_max(
                pos2(rect.left() + PAD_X, rect.top() + PAD_Y),
                pos2(rect.right() - PAD_X, rect.bottom() - PAD_Y),
            );
            let cpu_pct = sanitize_pct(snap.cpu_total);

            // Top row: CPU left | {temp}° + {cpu:.0}% right
            let pct_g = painter.layout_no_wrap(format!("{cpu_pct:.0}%"), big_font.clone(), p.text);
            let pct_w = pct_g.size().x;
            let pct_h = pct_g.size().y;
            let top_y = inner.top() + (18.0 - pct_h) * 0.5;
            let base_y = top_y + pct_h - 1.5;
            painter.galley(pos2(inner.right() - pct_w, top_y), pct_g, p.text);

            let temp_str = snap
                .cpu_temp_c
                .map(|t| format!("{t:.0}°"))
                .unwrap_or_else(|| "--°".to_owned());
            let temp_col = T::temp_color(snap.cpu_temp_c, p);
            let temp_g = painter.layout_no_wrap(temp_str, meta_font.clone(), temp_col);
            let temp_w = temp_g.size().x;
            let temp_h = temp_g.size().y;
            painter.galley(
                pos2(inner.right() - pct_w - 8.0 - temp_w, base_y - temp_h),
                temp_g,
                temp_col,
            );

            let lbl_g = painter.layout_no_wrap("CPU".to_owned(), lbl_font.clone(), p.subtext0);
            let lbl_h = lbl_g.size().y;
            painter.galley(pos2(inner.left(), base_y - lbl_h), lbl_g, p.subtext0);

            // Middle: 2px flat bar
            let bar_rect = Rect::from_min_size(
                pos2(inner.left(), inner.top() + 23.0),
                vec2(inner.width(), 2.0),
            );
            paint_flat_bar(&painter, bar_rect, cpu_pct / 100.0, p.pink, None, p);

            // Bottom row: P{p:.1}/E{e:.1}G left | CTX {ctx}k · {threads}T right
            let bot_top = inner.top() + 30.0;
            let bot_cy = bot_top + 6.5;
            let left_txt = if snap.e_core_threads > 0 {
                format!(
                    "P{:.1}/E{:.1}G",
                    sanitize_nonneg(snap.p_ghz),
                    sanitize_nonneg(snap.e_ghz)
                )
            } else {
                format!("{:.1}GHz · {}C", sanitize_nonneg(snap.cpu_ghz), snap.physical_cores)
            };
            let thr_count = if snap.thread_count > 0 {
                snap.thread_count as usize
            } else {
                snap.logical_threads
            };
            let right_txt = format!(
                "CTX {:.0}k · {}T",
                sanitize_nonneg(snap.ctx_switches_k),
                thr_count
            );
            paint_lr_row(
                &painter,
                inner.left(),
                inner.right(),
                bot_cy,
                bot_top,
                inner.bottom(),
                &left_txt,
                p.subtext0,
                &right_txt,
                p.subtext0,
                &sub_font,
            );
        }
    }

    paint_hairline(ui, w, p);

    // =========================================================================
    // Band 2: GPU
    // =========================================================================
    {
        let band_h = PAD_Y + 18.0 + 5.0 + 2.0 + 5.0 + 13.0 + PAD_Y;
        let (rect, _) = ui.allocate_exact_size(vec2(w, band_h), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            let inner = Rect::from_min_max(
                pos2(rect.left() + PAD_X, rect.top() + PAD_Y),
                pos2(rect.right() - PAD_X, rect.bottom() - PAD_Y),
            );
            let gpu_pct = sanitize_pct(if snap.dgpu_available {
                snap.dgpu_util
            } else {
                snap.igpu_util
            });

            // Top row: GPU left | {temp}° · {pwr:.0}W + {gpu:.0}% right
            let pct_g = painter.layout_no_wrap(format!("{gpu_pct:.0}%"), big_font.clone(), p.text);
            let pct_w = pct_g.size().x;
            let pct_h = pct_g.size().y;
            let top_y = inner.top() + (18.0 - pct_h) * 0.5;
            let base_y = top_y + pct_h - 1.5;
            painter.galley(pos2(inner.right() - pct_w, top_y), pct_g, p.text);

            let meta_right = inner.right() - pct_w - 8.0;
            if snap.dgpu_available {
                let pwr_part = match snap.dgpu_power_w {
                    Some(pw) if pw.is_finite() => format!(" · {pw:.0}W"),
                    _ => String::new(),
                };
                let pwr_w = if !pwr_part.is_empty() {
                    let pg = painter.layout_no_wrap(pwr_part, meta_font.clone(), p.subtext0);
                    let w_px = pg.size().x;
                    let h_px = pg.size().y;
                    painter.galley(pos2(meta_right - w_px, base_y - h_px), pg, p.subtext0);
                    w_px
                } else {
                    0.0
                };

                let temp_str = snap
                    .dgpu_temp_c
                    .map(|t| format!("{t:.0}°"))
                    .unwrap_or_else(|| "--°".to_owned());
                let temp_col = T::temp_color(snap.dgpu_temp_c, p);
                let tg = painter.layout_no_wrap(temp_str, meta_font.clone(), temp_col);
                let tw = tg.size().x;
                let th = tg.size().y;
                painter.galley(pos2(meta_right - pwr_w - tw, base_y - th), tg, temp_col);
            } else {
                let ig = painter.layout_no_wrap("iGPU".to_owned(), meta_font.clone(), p.subtext0);
                let iw = ig.size().x;
                let ih = ig.size().y;
                painter.galley(pos2(meta_right - iw, base_y - ih), ig, p.subtext0);
            }

            let lbl_g = painter.layout_no_wrap("GPU".to_owned(), lbl_font.clone(), p.subtext0);
            let lbl_h = lbl_g.size().y;
            painter.galley(pos2(inner.left(), base_y - lbl_h), lbl_g, p.subtext0);

            // Middle: 2px flat bar
            let bar_rect = Rect::from_min_size(
                pos2(inner.left(), inner.top() + 23.0),
                vec2(inner.width(), 2.0),
            );
            paint_flat_bar(&painter, bar_rect, gpu_pct / 100.0, p.mauve, None, p);

            // Bottom row: VRAM {used:.1}/{tot:.0}G left | {clk}M · {pstate} right
            let bot_top = inner.top() + 30.0;
            let bot_cy = bot_top + 6.5;
            let (left_txt, right_txt) = if snap.dgpu_available {
                let pstate = if snap.dgpu_pstate.trim().is_empty() {
                    "P--"
                } else {
                    snap.dgpu_pstate.trim()
                };
                (
                    format!(
                        "VRAM {:.1}/{:.0}G",
                        sanitize_nonneg(snap.dgpu_vram_used_gb),
                        sanitize_nonneg(snap.dgpu_vram_total_gb)
                    ),
                    format!("{}M · {pstate}", snap.dgpu_clock_mhz),
                )
            } else {
                let left = match lang {
                    Lang::Zh => format!("共享显存 {:.1}G", sanitize_nonneg(snap.igpu_shared_gb)),
                    Lang::En => format!("Shared {:.1}G", sanitize_nonneg(snap.igpu_shared_gb)),
                };
                let right = match lang {
                    Lang::Zh => "集成显卡".to_owned(),
                    Lang::En => "Integrated".to_owned(),
                };
                (left, right)
            };

            paint_lr_row(
                &painter,
                inner.left(),
                inner.right(),
                bot_cy,
                bot_top,
                inner.bottom(),
                &left_txt,
                p.subtext0,
                &right_txt,
                p.subtext0,
                &sub_font,
            );
        }
    }

    paint_hairline(ui, w, p);

    // =========================================================================
    // Band 3: MEM
    // =========================================================================
    {
        let band_h = PAD_Y + 18.0 + 5.0 + 2.0 + 5.0 + 13.0 + PAD_Y;
        let (rect, _) = ui.allocate_exact_size(vec2(w, band_h), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            let inner = Rect::from_min_max(
                pos2(rect.left() + PAD_X, rect.top() + PAD_Y),
                pos2(rect.right() - PAD_X, rect.bottom() - PAD_Y),
            );
            let ram_pct = sanitize_pct(snap.ram_pct);
            let ram_used = sanitize_nonneg(snap.ram_used_gb);
            let ram_tot = sanitize_nonneg(snap.ram_total_gb);
            let ram_stby = sanitize_nonneg(snap.ram_standby_gb);
            let ram_cmt = sanitize_nonneg(snap.ram_commit_gb);

            // Top row: MEM left | {used:.1}/{tot:.0}G + {ram:.0}% right
            let pct_g = painter.layout_no_wrap(format!("{ram_pct:.0}%"), big_font.clone(), p.text);
            let pct_w = pct_g.size().x;
            let pct_h = pct_g.size().y;
            let top_y = inner.top() + (18.0 - pct_h) * 0.5;
            let base_y = top_y + pct_h - 1.5;
            painter.galley(pos2(inner.right() - pct_w, top_y), pct_g, p.text);

            let cap_str = format!("{ram_used:.1}/{ram_tot:.0}G");
            let cap_g = painter.layout_no_wrap(cap_str, meta_font.clone(), p.subtext0);
            let cap_w = cap_g.size().x;
            let cap_h = cap_g.size().y;
            painter.galley(
                pos2(inner.right() - pct_w - 8.0 - cap_w, base_y - cap_h),
                cap_g,
                p.subtext0,
            );

            let lbl_g = painter.layout_no_wrap("MEM".to_owned(), lbl_font.clone(), p.subtext0);
            let lbl_h = lbl_g.size().y;
            painter.galley(pos2(inner.left(), base_y - lbl_h), lbl_g, p.subtext0);

            // Middle: 2px 2-segment flat bar (Active p.teal + Standby muted)
            let active_frac = ram_pct / 100.0;
            let stby_frac = if ram_tot > 0.01 {
                (ram_stby / ram_tot).clamp(0.0, (1.0 - active_frac).max(0.0))
            } else {
                0.0
            };
            let stby_col = T::with_alpha(p.teal, if p.is_dark { 96 } else { 88 });
            let bar_rect = Rect::from_min_size(
                pos2(inner.left(), inner.top() + 23.0),
                vec2(inner.width(), 2.0),
            );
            paint_flat_bar(
                &painter,
                bar_rect,
                active_frac,
                p.teal,
                Some((stby_frac, stby_col)),
                p,
            );

            // Bottom row: 缓存/Stby {stby:.1}G left | 提交/Cmt {cmt:.1}G right
            let bot_top = inner.top() + 30.0;
            let bot_cy = bot_top + 6.5;
            let (left_txt, right_txt) = match lang {
                Lang::Zh => (format!("缓存 {ram_stby:.1}G"), format!("提交 {ram_cmt:.1}G")),
                Lang::En => (format!("Stby {ram_stby:.1}G"), format!("Cmt {ram_cmt:.1}G")),
            };
            paint_lr_row(
                &painter,
                inner.left(),
                inner.right(),
                bot_cy,
                bot_top,
                inner.bottom(),
                &left_txt,
                p.subtext0,
                &right_txt,
                p.subtext0,
                &sub_font,
            );
        }
    }

    paint_hairline(ui, w, p);

    // =========================================================================
    // Band 4: SSD
    // =========================================================================
    {
        let band_h = PAD_Y + 15.0 + 3.0 + 13.0 + PAD_Y;
        let (rect, _) = ui.allocate_exact_size(vec2(w, band_h), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            let inner = Rect::from_min_max(
                pos2(rect.left() + PAD_X, rect.top() + PAD_Y),
                pos2(rect.right() - PAD_X, rect.bottom() - PAD_Y),
            );

            // Top row: SSD left | R {r} · W {w} right
            let top_cy = inner.top() + 7.5;
            painter.text(
                pos2(inner.left(), top_cy),
                Align2::LEFT_CENTER,
                "SSD",
                lbl_font.clone(),
                p.subtext0,
            );
            let rw_txt = format!(
                "R {} · W {}",
                T::format_disk_rate(snap.disk_read_bps),
                T::format_disk_rate(snap.disk_write_bps)
            );
            painter.text(
                pos2(inner.right(), top_cy),
                Align2::RIGHT_CENTER,
                rw_txt,
                meta_font.clone(),
                p.text,
            );

            // Bottom row: {lat:.1}ms · {iops} IOPS left | compact C:{c}% D:{d}% right
            let bot_top = inner.top() + 18.0;
            let bot_cy = bot_top + 6.5;
            let total_iops = snap.disk_read_iops.saturating_add(snap.disk_write_iops);
            let left_txt = format!(
                "{:.1}ms · {} IOPS",
                sanitize_nonneg(snap.disk_latency_ms),
                total_iops
            );
            let right_txt = if snap.partitions.is_empty() {
                format!("ACT {:.0}%", sanitize_pct(snap.disk_active_pct))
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
            paint_lr_row(
                &painter,
                inner.left(),
                inner.right(),
                bot_cy,
                bot_top,
                inner.bottom(),
                &left_txt,
                p.subtext0,
                &right_txt,
                p.subtext0,
                &sub_font,
            );
        }
    }

    paint_hairline(ui, w, p);

    // =========================================================================
    // Band 5: NET
    // =========================================================================
    {
        let band_h = PAD_Y + 15.0 + 3.0 + 13.0 + PAD_Y;
        let (rect, _) = ui.allocate_exact_size(vec2(w, band_h), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            let inner = Rect::from_min_max(
                pos2(rect.left() + PAD_X, rect.top() + PAD_Y),
                pos2(rect.right() - PAD_X, rect.bottom() - PAD_Y),
            );

            // Top row: NET left | ↓{down} · ↑{up} right
            let top_cy = inner.top() + 7.5;
            painter.text(
                pos2(inner.left(), top_cy),
                Align2::LEFT_CENTER,
                "NET",
                lbl_font.clone(),
                p.subtext0,
            );
            let rate_txt = format!(
                "↓{} · ↑{}",
                T::format_net_rate(snap.net_down_bps),
                T::format_net_rate(snap.net_up_bps)
            );
            painter.text(
                pos2(inner.right(), top_cy),
                Align2::RIGHT_CENTER,
                rate_txt,
                meta_font.clone(),
                p.text,
            );

            // Bottom row: {nic_short} {mbps}M left | {ping}ms · TCP {tcp} right
            let bot_top = inner.top() + 18.0;
            let bot_cy = bot_top + 6.5;
            let nic_short = short_nic_name(&snap.net_iface);
            let left_txt = if snap.net_link_mbps > 0 {
                format!("{nic_short} {}M", snap.net_link_mbps)
            } else {
                nic_short
            };
            let ping_txt = snap
                .net_ping_ms
                .filter(|ms| ms.is_finite())
                .map(|ms| format!("{ms:.0}ms"))
                .unwrap_or_else(|| "--ms".to_owned());
            let right_txt = format!("{ping_txt} · TCP {}", snap.net_tcp_conns);

            paint_lr_row(
                &painter,
                inner.left(),
                inner.right(),
                bot_cy,
                bot_top,
                inner.bottom(),
                &left_txt,
                p.subtext0,
                &right_txt,
                p.subtext0,
                &sub_font,
            );
        }
    }

    paint_hairline(ui, w, p);

    // =========================================================================
    // Band 6: TOP 4 Procs
    // =========================================================================
    {
        let hdr_h = 17.0_f32;
        let hdr_gap = 4.0_f32;
        let row_h = 16.0_f32;
        let band_h = PAD_Y + hdr_h + hdr_gap + row_h * 4.0 + PAD_Y;
        let (rect, _) = ui.allocate_exact_size(vec2(w, band_h), Sense::hover());

        let inner = Rect::from_min_max(
            pos2(rect.left() + PAD_X, rect.top() + PAD_Y),
            pos2(rect.right() - PAD_X, rect.bottom() - PAD_Y),
        );

        // Header: TOP 4 left | clickable underlined single-letter sort tabs C M G D right
        let hdr_top = inner.top();
        let hdr_bot = hdr_top + hdr_h;
        let hdr_cy = (hdr_top + hdr_bot) * 0.5 - 1.0;

        if ui.is_rect_visible(rect) {
            ui.painter_at(rect).text(
                pos2(inner.left(), hdr_cy),
                Align2::LEFT_CENTER,
                "TOP 4",
                lbl_font.clone(),
                p.subtext0,
            );
        }

        let tabs: [(SortBy, &str); 4] = [
            (SortBy::Cpu, "C"),
            (SortBy::Mem, "M"),
            (SortBy::Gpu, "G"),
            (SortBy::Disk, "D"),
        ];
        let tab_w = 16.0_f32;
        let tab_gap = 4.0_f32;
        let tabs_total_w = tab_w * 4.0 + tab_gap * 3.0;
        let tabs_start_x = inner.right() - tabs_total_w;

        for (idx, &(variant, letter)) in tabs.iter().enumerate() {
            let tx = tabs_start_x + idx as f32 * (tab_w + tab_gap);
            let tab_rect = Rect::from_min_size(pos2(tx, hdr_top), vec2(tab_w, hdr_h));
            let active = state.sort_by == variant;

            let resp = ui.interact(
                tab_rect,
                ui.make_persistent_id(("rail_sort_tab", idx)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() && !active {
                state.sort_by = variant;
                changed = true;
            }

            if ui.is_rect_visible(tab_rect) {
                let painter = ui.painter_at(tab_rect);
                let col = if active || resp.hovered() {
                    p.text
                } else {
                    p.subtext0
                };
                painter.text(
                    pos2(tab_rect.center().x, hdr_cy),
                    Align2::CENTER_CENTER,
                    letter,
                    lbl_font.clone(),
                    col,
                );
                if active {
                    let ul_y = tab_rect.bottom() - 1.5;
                    painter.line_segment(
                        [
                            pos2(tab_rect.center().x - 5.0, ul_y),
                            pos2(tab_rect.center().x + 5.0, ul_y),
                        ],
                        Stroke::new(1.5_f32, p.pink),
                    );
                }
            }
            resp.on_hover_text(variant.label());
        }

        // Rank processes descending by active sort column without cloning ProcessMetric strings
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

        let rows_top = hdr_bot + hdr_gap;
        for row_idx in 0..4usize {
            let ry = rows_top + row_idx as f32 * row_h;
            let row_rect = Rect::from_min_size(pos2(inner.left(), ry), vec2(inner.width(), row_h));
            let Some(&proc_idx) = order.get(row_idx) else {
                if ui.is_rect_visible(row_rect) {
                    ui.painter_at(row_rect).text(
                        pos2(row_rect.left(), row_rect.center().y),
                        Align2::LEFT_CENTER,
                        "—",
                        row_font.clone(),
                        p.overlay0,
                    );
                }
                continue;
            };

            let pr = &snap.processes[proc_idx];
            let row_resp = ui.interact(
                row_rect,
                ui.make_persistent_id(("rail_proc_row", row_idx)),
                Sense::hover(),
            );

            if ui.is_rect_visible(row_rect) {
                let painter = ui.painter_at(row_rect);
                if row_resp.hovered() {
                    painter.rect_filled(
                        row_rect,
                        CornerRadius::same(2),
                        T::with_alpha(p.surface0, if p.is_dark { 120 } else { 160 }),
                    );
                }

                let cy = row_rect.center().y;
                let base_col = if row_idx == 0 { p.text } else { p.subtext1 };

                let (val_str, val_col) = match state.sort_by {
                    SortBy::Cpu => (
                        format!("{:.1}%", sanitize_pct(pr.cpu_pct)),
                        if pr.cpu_pct >= 20.0 { p.pink } else { base_col },
                    ),
                    SortBy::Mem => {
                        let m = sanitize_nonneg(pr.mem_gb);
                        let s = if m >= 1.0 {
                            format!("{m:.2}G")
                        } else {
                            format!("{}M", (m * 1024.0) as u32)
                        };
                        (s, if m >= 2.0 { p.teal } else { base_col })
                    }
                    SortBy::Gpu => (
                        format!("{:.0}%", sanitize_pct(pr.gpu_pct)),
                        if pr.gpu_pct >= 15.0 { p.mauve } else { base_col },
                    ),
                    SortBy::Disk => {
                        let d = sanitize_nonneg(pr.disk_mbps);
                        let s = if d >= 100.0 {
                            format!("{d:.0}M/s")
                        } else if d >= 0.1 {
                            format!("{d:.1}M/s")
                        } else {
                            "0M/s".to_owned()
                        };
                        (s, if d >= 10.0 { p.yellow } else { base_col })
                    }
                };

                let vg = painter.layout_no_wrap(val_str, row_font.clone(), val_col);
                let vw = vg.size().x;
                let vh = vg.size().y;
                painter.galley(pos2(row_rect.right() - vw, cy - vh * 0.5), vg, val_col);

                let avail_name_w = (row_rect.width() - vw - 10.0).max(40.0);
                let name_trunc = truncate_to_width(&painter, &pr.name, &row_font, avail_name_w);
                let name_clip = painter.with_clip_rect(Rect::from_min_max(
                    row_rect.min,
                    pos2(row_rect.left() + avail_name_w, row_rect.bottom()),
                ));
                name_clip.text(
                    pos2(row_rect.left(), cy),
                    Align2::LEFT_CENTER,
                    name_trunc,
                    row_font.clone(),
                    base_col,
                );
            }

            row_resp.on_hover_text(format!("{} (PID {})", pr.name, pr.pid));
        }
    }

    changed
}

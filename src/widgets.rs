//! Custom high-DPI `egui::Painter` widgets styled to match PerfLite's multi-theme design system.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    self, epaint, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame,
    Layout, Margin, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
};

use crate::i18n::{self as I, Lang};
use crate::telemetry::ProcessMetric;
use crate::theme::{self as T, with_alpha, Palette};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortBy {
    #[default]
    Cpu,
    Mem,
    Gpu,
    Disk,
}

impl SortBy {
    pub const ALL: [SortBy; 4] = [SortBy::Cpu, SortBy::Mem, SortBy::Gpu, SortBy::Disk];

    pub fn label(self) -> &'static str {
        match self {
            SortBy::Cpu => "CPU",
            SortBy::Mem => "MEM",
            SortBy::Gpu => "GPU",
            SortBy::Disk => "DSK",
        }
    }
}

#[inline]
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(mix(ar, br), mix(ag, bg), mix(ab, bb), mix(aa, ba))
}

#[inline]
fn radius_u8(radius: f32) -> u8 {
    radius.round().clamp(0.0, 255.0) as u8
}

/// Mantle card frame with subtle rounded border and tidy inner margin.
pub fn card_frame(p: &Palette, radius: f32, border_col: Color32) -> Frame {
    let fill_alpha = if p.is_dark { 220 } else { 240 };
    let stroke_col = if border_col.a() == 255 {
        with_alpha(border_col, if p.is_dark { 112 } else { 166 })
    } else {
        border_col
    };
    Frame::new()
        .fill(with_alpha(p.mantle, fill_alpha))
        .stroke(Stroke::new(1.0_f32, stroke_col))
        .corner_radius(CornerRadius::same(radius_u8(radius)))
        .inner_margin(Margin::symmetric(10, 8))
}

/// Compact rounded telemetry pill tile (centered title + highlighted value).
pub fn pill_tile(
    ui: &mut Ui,
    title: &str,
    value: &str,
    val_color: Color32,
    p: &Palette,
    width: f32,
) {
    let w = if width > 0.0 {
        width
    } else {
        ui.available_width().max(52.0)
    };
    let h = 36.0;
    let (rect, _resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter_at(rect);
    let bg = with_alpha(p.surface0, if p.is_dark { 148 } else { 184 });
    let border = with_alpha(p.overlay0, if p.is_dark { 78 } else { 108 });
    painter.rect(
        rect,
        CornerRadius::same(6),
        bg,
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let text_clip = painter.with_clip_rect(rect.shrink2(vec2(3.0, 1.0)));
    text_clip.text(
        pos2(rect.center().x, rect.top() + 10.5),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(10.5),
        p.subtext0,
    );
    text_clip.text(
        pos2(rect.center().x, rect.bottom() - 10.5),
        Align2::CENTER_CENTER,
        value,
        FontId::monospace(12.0),
        val_color,
    );
}

/// Interactive pill/chip toggle button matching Catppuccin active/inactive states.
pub fn chip_button(ui: &mut Ui, text: &str, active: bool, p: &Palette) -> Response {
    let font_id = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id.clone(), Color32::WHITE);
    let desired = vec2((galley.size().x + 16.0).max(34.0), 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let (bg, border, fg) = if active {
            (
                with_alpha(p.pink, if p.is_dark { 46 } else { 40 }),
                with_alpha(p.pink, 158),
                p.pink,
            )
        } else if hovered {
            (
                with_alpha(p.surface0, 210),
                with_alpha(p.surface2, 165),
                p.text,
            )
        } else {
            (
                with_alpha(p.mantle, 170),
                with_alpha(p.surface2, 118),
                p.subtext0,
            )
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(6),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font_id, fg);
    }

    resp
}

/// Smooth high-DPI multi-series area/line chart (also works as compact sparkline).
#[allow(clippy::too_many_arguments)]
pub fn draw_area_chart(
    ui: &mut Ui,
    height: f32,
    series: &[(&[f32], Color32, f32)],
    min_v: f32,
    max_v: f32,
    auto_scale: bool,
    show_grid: bool,
    p: &Palette,
) {
    let w = ui.available_width().max(16.0);
    let h = height.max(8.0);
    let (rect, _resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) || rect.width() <= 4.0 || rect.height() <= 4.0 {
        return;
    }

    let painter = ui.painter_at(rect);

    if show_grid {
        let grid_stroke = Stroke::new(1.0_f32, with_alpha(p.surface1, 110));
        for r in [0.25_f32, 0.5, 0.75] {
            let y = rect.top() + (h * r).round() + 0.5;
            let dashes = Shape::dashed_line(
                &[pos2(rect.left(), y), pos2(rect.right(), y)],
                grid_stroke,
                4.0,
                3.0,
            );
            painter.add(Shape::Vec(dashes));
        }
    }

    if series.is_empty() {
        return;
    }

    let (lo, hi) = if auto_scale {
        let mut peak = 64.0_f32;
        for &(vals, _, _) in series {
            for &v in vals {
                if v.is_finite() && v > peak {
                    peak = v;
                }
            }
        }
        (0.0, peak * 1.18)
    } else {
        (min_v, max_v)
    };

    let span = (hi - lo).max(1e-6);
    let pad_y = 3.0_f32.min(h * 0.16);
    let usable_h = (h - pad_y * 2.0).max(1.0);
    let base_y = rect.bottom() - 1.0;
    let line_w = if h >= 36.0 { 1.8_f32 } else { 1.5_f32 };

    for &(vals, col, fill_alpha) in series {
        let n = vals.len();
        if n < 2 {
            continue;
        }
        let step_x = (w - 4.0).max(1.0) / (n - 1) as f32;
        let mut pts = Vec::with_capacity(n);
        for (i, &v) in vals.iter().enumerate() {
            let val = if v.is_finite() { v } else { lo };
            let norm = ((val - lo) / span).clamp(0.0, 1.0);
            let x = rect.left() + 2.0 + i as f32 * step_x;
            let y = (rect.bottom() - pad_y) - norm * usable_h;
            pts.push(pos2(x, y));
        }

        // Translucent vertical gradient area fill under curve
        if fill_alpha > 0.005 {
            let max_a = (fill_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            let bot_col = with_alpha(col, 8);
            let mut mesh = epaint::Mesh::default();
            mesh.vertices.reserve(n * 2);
            mesh.indices.reserve((n - 1) * 6);

            for &pt in &pts {
                let frac_from_top = ((pt.y - rect.top()) / h).clamp(0.0, 1.0);
                let top_a = (max_a as f32 * (1.0 - frac_from_top * 0.72) + 8.0 * frac_from_top)
                    .round()
                    .clamp(8.0, 255.0) as u8;
                mesh.vertices.push(epaint::Vertex {
                    pos: pt,
                    uv: epaint::WHITE_UV,
                    color: with_alpha(col, top_a),
                });
                mesh.vertices.push(epaint::Vertex {
                    pos: pos2(pt.x, base_y),
                    uv: epaint::WHITE_UV,
                    color: bot_col,
                });
            }

            for i in 0..(n - 1) {
                let i0 = (i * 2) as u32;
                let i1 = i0 + 1;
                let i2 = i0 + 2;
                let i3 = i0 + 3;
                mesh.add_triangle(i0, i2, i3);
                mesh.add_triangle(i0, i3, i1);
            }
            painter.add(Shape::mesh(mesh));
        }

        // Crisp stroked curve
        let last = *pts.last().unwrap();
        painter.add(Shape::Path(epaint::PathShape::line(
            pts,
            Stroke::new(line_w, with_alpha(col, 245)),
        )));

        // Glowing endpoint dot on tall charts
        if show_grid && h >= 44.0 {
            painter.circle_filled(last, 4.5, with_alpha(col, 90));
            painter.circle_filled(last, 2.3, col);
        }
    }
}

/// Retro btop-inspired segmented pixel-block histogram (pink -> mauve -> peach -> red).
pub fn draw_pixel_block_chart(
    ui: &mut Ui,
    height: f32,
    values: &[f32],
    bars: usize,
    p: &Palette,
) {
    let w = ui.available_width().max(16.0);
    let h = height.max(12.0);
    let (rect, _resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) || w <= 8.0 || h <= 8.0 {
        return;
    }

    let painter = ui.painter_at(rect);

    // Dashed center line
    let mid_y = rect.top() + (h * 0.5).round() + 0.5;
    let dashes = Shape::dashed_line(
        &[pos2(rect.left(), mid_y), pos2(rect.right(), mid_y)],
        Stroke::new(1.0_f32, with_alpha(p.surface1, 130)),
        4.0,
        3.0,
    );
    painter.add(Shape::Vec(dashes));

    if values.is_empty() {
        return;
    }

    let n = bars.max(1);
    let gap = 2.0_f32;
    let col_w = ((w - gap * (n - 1) as f32) / n as f32).max(2.0);
    let seg_h = 4.0_f32;
    let seg_gap = 2.0_f32;
    let max_segs = ((h / (seg_h + seg_gap)).floor() as usize).max(2);

    let slice = if values.len() > n {
        &values[values.len() - n..]
    } else {
        values
    };
    let pad = n.saturating_sub(slice.len());

    for i in 0..n {
        let v = if i < pad { 0.0 } else { slice[i - pad] };
        let clamped = if v.is_finite() {
            v.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let active = if clamped > 0.4 {
            ((clamped / 100.0) * max_segs as f32)
                .round()
                .max(1.0) as usize
        } else {
            0
        };

        let x = rect.left() + i as f32 * (col_w + gap);
        for s in 0..active.min(max_segs) {
            let ratio = (s + 1) as f32 / max_segs as f32;
            let col = if ratio > 0.82 {
                p.red
            } else if ratio > 0.64 {
                p.peach
            } else if ratio > 0.44 {
                p.mauve
            } else {
                p.pink
            };
            let y = rect.bottom() - (s + 1) as f32 * (seg_h + seg_gap) + seg_gap;
            painter.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(col_w, seg_h)),
                CornerRadius::ZERO,
                with_alpha(col, 235),
            );
        }
    }
}

/// Interactive P-Core / E-Core micro-bar matrix with live hover tooltips.
#[allow(clippy::too_many_arguments)]
pub fn draw_hybrid_thread_grid(
    ui: &mut Ui,
    rows: usize,
    cols: usize,
    height: f32,
    values: &[f32],
    is_p: &[bool],
    labels: Option<&[String]>,
    p: &Palette,
) {
    let eff_rows = rows.max(1);
    let eff_cols = if values.is_empty() {
        cols.max(1)
    } else if eff_rows == 1 {
        values.len().max(1)
    } else if eff_rows == 2 && values.len() > 16 {
        values.len().div_ceil(2)
    } else {
        cols.max(1).min(values.len().div_ceil(eff_rows).max(1))
    };

    let w = ui.available_width().max(16.0);
    let h = height.max(12.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());

    let gap_x = 3.0_f32;
    let gap_y = 4.0_f32;
    let cell_w = ((w - gap_x * (eff_cols - 1) as f32) / eff_cols as f32).max(3.0);
    let cell_h = ((h - gap_y * (eff_rows - 1) as f32) / eff_rows as f32).max(4.0);

    // Resolve hovered cell index for crisp interactive tooltip
    let hovered_idx = resp.hover_pos().and_then(|pos| {
        if !rect.contains(pos) || values.is_empty() {
            return None;
        }
        let c = (((pos.x - rect.left()) / (w / eff_cols as f32)).floor() as isize)
            .clamp(0, eff_cols as isize - 1) as usize;
        let r = (((pos.y - rect.top()) / (h / eff_rows as f32)).floor() as isize)
            .clamp(0, eff_rows as isize - 1) as usize;
        let idx = r * eff_cols + c;
        if idx < values.len() {
            Some(idx)
        } else {
            None
        }
    });

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        let track_col = with_alpha(p.surface1, 125);
        let total_slots = if values.is_empty() {
            eff_rows * eff_cols
        } else {
            values.len().min(eff_rows * eff_cols)
        };

        for idx in 0..total_slots {
            let r = idx / eff_cols;
            let c = idx % eff_cols;
            let x = rect.left() + c as f32 * (cell_w + gap_x);
            let y = rect.top() + r as f32 * (cell_h + gap_y);
            let track = Rect::from_min_size(pos2(x, y), vec2(cell_w, cell_h));

            painter.rect_filled(track, CornerRadius::same(2), track_col);

            if let Some(&val) = values.get(idx) {
                let pct = if val.is_finite() {
                    val.clamp(0.0, 100.0)
                } else {
                    0.0
                };
                if pct > 0.5 {
                    let fill_h = (cell_h * (pct / 100.0)).max(2.0).min(cell_h);
                    let p_flag = is_p.get(idx).copied().unwrap_or(true);
                    let col = T::thread_color(pct, p_flag, p);
                    let fill_rect = Rect::from_min_size(
                        pos2(x, y + (cell_h - fill_h)),
                        vec2(cell_w, fill_h),
                    );
                    painter.rect_filled(fill_rect, CornerRadius::same(2), with_alpha(col, 240));
                }
            }

            if hovered_idx == Some(idx) {
                painter.rect_stroke(
                    track,
                    CornerRadius::same(2),
                    Stroke::new(1.0_f32, p.text),
                    StrokeKind::Inside,
                );
            }
        }
    }

    if let Some(idx) = hovered_idx {
        let val = values[idx];
        let p_flag = is_p.get(idx).copied().unwrap_or(true);
        let tip = if let Some(lbl) = labels.and_then(|ls| ls.get(idx)) {
            format!("{lbl}: {val:.1}%")
        } else {
            let prefix = if p_flag { "P-T" } else { "E-T" };
            format!("{prefix}{idx}: {val:.1}%")
        };
        resp.on_hover_ui_at_pointer(|ui| {
            ui.label(
                egui::RichText::new(tip)
                    .font(FontId::monospace(11.5))
                    .color(p.text),
            );
        });
    }
}

/// Smooth rounded horizontal multi-segment progress bar.
pub fn draw_stacked_bar(
    ui: &mut Ui,
    height: f32,
    radius: f32,
    segments: &[(f32, Color32)],
    p: &Palette,
) {
    let w = ui.available_width().max(8.0);
    let h = height.max(4.0);
    let (rect, _resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) || w <= 2.0 || h <= 2.0 {
        return;
    }

    let painter = ui.painter_at(rect);
    let r = radius_u8(radius.min(h * 0.5));
    painter.rect_filled(rect, CornerRadius::same(r), with_alpha(p.surface1, 130));

    // Pre-filter visible segments so we round outer edges cleanly
    let mut visible: Vec<(f32, f32, Color32)> = Vec::with_capacity(segments.len());
    let mut x = rect.left();
    for &(frac, col) in segments {
        let f = if frac.is_finite() {
            frac.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut fw = w * f;
        if x + fw > rect.right() {
            fw = (rect.right() - x).max(0.0);
        }
        if fw > 0.5 {
            visible.push((x, fw, col));
            x += fw;
        }
    }

    let last_idx = visible.len().saturating_sub(1);
    for (idx, (sx, fw, col)) in visible.into_iter().enumerate() {
        let cr = CornerRadius {
            nw: if idx == 0 { r } else { 0 },
            sw: if idx == 0 { r } else { 0 },
            ne: if idx == last_idx { r } else { 0 },
            se: if idx == last_idx { r } else { 0 },
        };
        painter.rect_filled(
            Rect::from_min_size(pos2(sx, rect.top()), vec2(fw, h)),
            cr,
            with_alpha(col, 240),
        );
    }
}

/// Smooth rounded horizontal gradient progress bar.
pub fn draw_gradient_bar(
    ui: &mut Ui,
    height: f32,
    radius: f32,
    fraction: f32,
    start: Color32,
    end: Color32,
    p: &Palette,
) {
    let w = ui.available_width().max(8.0);
    let h = height.max(4.0);
    let (rect, _resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) || w <= 2.0 || h <= 2.0 {
        return;
    }

    let painter = ui.painter_at(rect);
    let r_f = radius.clamp(0.0, h * 0.5);
    let r_u8 = radius_u8(r_f);
    painter.rect_filled(rect, CornerRadius::same(r_u8), with_alpha(p.surface1, 130));

    let frac = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fw = w * frac;
    if fw <= 0.5 {
        return;
    }

    let fill_rect = Rect::from_min_size(rect.min, vec2(fw, h));
    let cap_r = r_f.min(fw * 0.5);

    // Build a smooth horizontally-interpolated rounded-pill mesh
    let mut xs: Vec<f32> = Vec::with_capacity(24);
    let left_arc_end = fill_rect.left() + cap_r;
    let right_arc_start = fill_rect.right() - cap_r;

    if cap_r > 0.25 {
        let cap_steps = 4usize;
        for i in 0..=cap_steps {
            let angle = PI * 0.5 * (1.0 - i as f32 / cap_steps as f32);
            xs.push(left_arc_end - cap_r * angle.sin());
        }
    } else {
        xs.push(fill_rect.left());
    }

    let mid_span = (right_arc_start - left_arc_end).max(0.0);
    if mid_span > 1.0 {
        let mid_steps = 8usize;
        for i in 1..mid_steps {
            xs.push(left_arc_end + mid_span * (i as f32 / mid_steps as f32));
        }
    }

    if cap_r > 0.25 {
        let cap_steps = 4usize;
        for i in 0..=cap_steps {
            let angle = PI * 0.5 * (i as f32 / cap_steps as f32);
            xs.push(right_arc_start + cap_r * angle.sin());
        }
    } else {
        xs.push(fill_rect.right());
    }

    let mut mesh = epaint::Mesh::default();
    mesh.vertices.reserve(xs.len() * 2);
    mesh.indices.reserve(xs.len().saturating_sub(1) * 6);

    for &x in &xs {
        let y_inset = if cap_r > 0.25 && x < left_arc_end {
            let dx = (left_arc_end - x).min(cap_r);
            cap_r - (cap_r * cap_r - dx * dx).max(0.0).sqrt()
        } else if cap_r > 0.25 && x > right_arc_start {
            let dx = (x - right_arc_start).min(cap_r);
            cap_r - (cap_r * cap_r - dx * dx).max(0.0).sqrt()
        } else {
            0.0
        };
        let t = ((x - rect.left()) / w).clamp(0.0, 1.0);
        let col = lerp_color(start, end, t);
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(x, fill_rect.top() + y_inset),
            uv: epaint::WHITE_UV,
            color: col,
        });
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(x, fill_rect.bottom() - y_inset),
            uv: epaint::WHITE_UV,
            color: col,
        });
    }

    for i in 0..xs.len().saturating_sub(1) {
        let i0 = (i * 2) as u32;
        mesh.add_triangle(i0, i0 + 2, i0 + 3);
        mesh.add_triangle(i0, i0 + 3, i0 + 1);
    }

    painter.add(Shape::mesh(mesh));
}

/// Renders a smooth, strictly non-overlapping circular arc ribbon with semicircular endcaps
/// and anti-aliased feathered edges as a single `epaint::Mesh`.
#[allow(clippy::too_many_arguments)]
fn paint_arc_ribbon(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    core_half_w: f32,
    outer_half_w: f32,
    start_deg: f32,
    sweep_deg: f32,
    steps: usize,
    mut color_at: impl FnMut(f32) -> Color32,
) {
    let steps = steps.max(4);
    let cap_steps = 10usize;
    let r_in_outer = (radius - outer_half_w).max(0.0);
    let r_in_core = (radius - core_half_w).max(0.0);
    let r_out_core = radius + core_half_w;
    let r_out_outer = radius + outer_half_w;

    let mut mesh = epaint::Mesh::default();
    mesh.vertices
        .reserve((steps + 1) * 4 + 2 * (1 + (cap_steps + 1) * 2));
    mesh.indices.reserve(steps * 18 + 2 * cap_steps * 9);

    let start_rad = start_deg.to_radians();
    let sweep_rad = sweep_deg.to_radians();

    // 1. Continuous arc body (inner feather | solid core | outer feather)
    for i in 0..=steps {
        let frac = i as f32 / steps as f32;
        let rad = start_rad + sweep_rad * frac;
        let nx = rad.cos();
        let ny = -rad.sin();
        let col = color_at(frac);

        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_in_outer * nx, center.y + r_in_outer * ny),
            uv: epaint::WHITE_UV,
            color: Color32::TRANSPARENT,
        });
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_in_core * nx, center.y + r_in_core * ny),
            uv: epaint::WHITE_UV,
            color: col,
        });
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_out_core * nx, center.y + r_out_core * ny),
            uv: epaint::WHITE_UV,
            color: col,
        });
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_out_outer * nx, center.y + r_out_outer * ny),
            uv: epaint::WHITE_UV,
            color: Color32::TRANSPARENT,
        });
    }

    for i in 0..steps {
        let a = (i * 4) as u32;
        let b = a + 4;
        for band in 0..3u32 {
            let a0 = a + band;
            let a1 = a0 + 1;
            let b0 = b + band;
            let b1 = b0 + 1;
            mesh.add_triangle(a0, b0, b1);
            mesh.add_triangle(a0, b1, a1);
        }
    }

    // 2. Strictly non-overlapping semicircular endcaps
    let dir_sign = if sweep_rad < 0.0 { 1.0_f32 } else { -1.0_f32 };
    let add_cap = |mesh: &mut epaint::Mesh, rad: f32, forward: bool, col: Color32| {
        let nx = rad.cos();
        let ny = -rad.sin();
        // For decreasing rad (clockwise sweep), forward tangent is (+sin, +cos)
        let sign = if forward { dir_sign } else { -dir_sign };
        let tx = sign * rad.sin();
        let ty = sign * rad.cos();

        let cap_c = pos2(center.x + radius * nx, center.y + radius * ny);
        let c_idx = mesh.vertices.len() as u32;
        mesh.vertices.push(epaint::Vertex {
            pos: cap_c,
            uv: epaint::WHITE_UV,
            color: col,
        });

        let ring_base = mesh.vertices.len() as u32;
        for k in 0..=cap_steps {
            let phi = PI * (k as f32 / cap_steps as f32);
            let cp = phi.cos();
            let sp = phi.sin();
            let dx = nx * cp + tx * sp;
            let dy = ny * cp + ty * sp;

            mesh.vertices.push(epaint::Vertex {
                pos: pos2(cap_c.x + dx * core_half_w, cap_c.y + dy * core_half_w),
                uv: epaint::WHITE_UV,
                color: col,
            });
            mesh.vertices.push(epaint::Vertex {
                pos: pos2(cap_c.x + dx * outer_half_w, cap_c.y + dy * outer_half_w),
                uv: epaint::WHITE_UV,
                color: Color32::TRANSPARENT,
            });
        }

        for k in 0..cap_steps {
            let k0 = ring_base + (k * 2) as u32;
            let k1 = k0 + 2;
            mesh.add_triangle(c_idx, k0, k1);
            mesh.add_triangle(k0, k0 + 1, k1 + 1);
            mesh.add_triangle(k0, k1 + 1, k1);
        }
    };

    let c_start = color_at(0.0);
    let c_end = color_at(1.0);
    add_cap(&mut mesh, start_rad, false, c_start);
    add_cap(&mut mesh, start_rad + sweep_rad, true, c_end);

    painter.add(Shape::mesh(mesh));
}

/// High-DPI 240-degree neon radial arc gauge with glow, center value/sub-metric, title, and footer.
#[allow(clippy::too_many_arguments)]
pub fn draw_arc_gauge(
    ui: &mut Ui,
    size: f32,
    title: &str,
    pct: f32,
    center_txt: &str,
    sub_txt: &str,
    foot_txt: &str,
    start_col: Color32,
    end_col: Color32,
    alert_col: Option<Color32>,
    p: &Palette,
) {
    let w = size.max(64.0);
    let h = w + 16.0;
    let (rect, _resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter_at(rect);
    let dial = (w - 10.0).min(h - 22.0);
    let cx = rect.left() + w * 0.5;
    let cy = rect.top() + dial * 0.5 + 6.0;
    let center = pos2(cx, cy);
    let radius = (dial * 0.5 - 7.0).max(12.0);

    let start_deg = 210.0_f32;
    let span_deg = -240.0_f32;

    // 1. Background 240° track as a single seamless mesh ribbon
    let track_col = with_alpha(p.surface1, 130);
    paint_arc_ribbon(
        &painter,
        center,
        radius,
        3.55,
        4.35,
        start_deg,
        span_deg,
        56,
        |_| track_col,
    );

    // 2. Active neon value arc with smooth radial bloom + gradient ribbon
    let val = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let c1 = alert_col.unwrap_or(start_col);
    let c2 = alert_col.unwrap_or(end_col);

    if val > 0.3 {
        let end_t = (val / 100.0).clamp(0.0, 1.0);
        let sweep_deg = span_deg * end_t;
        let steps = (end_t * 56.0).ceil().clamp(12.0, 56.0) as usize;

        // Soft non-overlapping radial bloom glow
        paint_arc_ribbon(
            &painter,
            center,
            radius,
            2.2,
            7.6,
            start_deg,
            sweep_deg,
            steps,
            |frac| with_alpha(lerp_color(c1, c2, frac * end_t), 58),
        );

        // Crisp continuous neon gradient arc
        paint_arc_ribbon(
            &painter,
            center,
            radius,
            3.55,
            4.35,
            start_deg,
            sweep_deg,
            steps,
            |frac| lerp_color(c1, c2, frac * end_t),
        );
    }

    // Center big reading
    painter.text(
        pos2(cx, cy - 7.0),
        Align2::CENTER_CENTER,
        center_txt,
        FontId::monospace(16.5),
        p.text,
    );

    // Center sub-metric (temp / GB)
    painter.text(
        pos2(cx, cy + 12.5),
        Align2::CENTER_CENTER,
        sub_txt,
        FontId::monospace(11.0),
        c1,
    );

    // Bottom title
    painter.text(
        pos2(cx, cy + radius + 2.0),
        Align2::CENTER_CENTER,
        title,
        FontId::monospace(11.5),
        p.subtext1,
    );

    // Footer detail line
    if !foot_txt.is_empty() {
        painter.text(
            pos2(cx, cy + radius + 16.0),
            Align2::CENTER_CENTER,
            foot_txt,
            FontId::monospace(10.0),
            p.subtext0,
        );
    }
}

/// Renders a crisp flat-color circular ring or arc as a single non-overlapping anti-aliased
/// `epaint::Mesh` with optional semicircular endcaps (zero scalloped artifacts).
///
/// Angle convention (screen coordinates, Y-down, radians):
/// - `0.0` is 3 o'clock (right), `-FRAC_PI_2` is 12 o'clock (top), `+FRAC_PI_2` is 6 o'clock (bottom).
/// - Positive `sweep` sweeps clockwise; negative `sweep` sweeps counter-clockwise.
/// - `sweep.abs() >= TAU - 1e-3` draws a seamless closed 360° ring with no endcaps.
#[allow(clippy::too_many_arguments)]
pub fn draw_ring_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    thickness: f32,
    start_angle: f32,
    sweep: f32,
    color: Color32,
    rounded_caps: bool,
) {
    if !radius.is_finite()
        || !thickness.is_finite()
        || !start_angle.is_finite()
        || !sweep.is_finite()
        || radius <= 0.0
        || thickness <= 0.0
        || sweep.abs() < 1e-5
        || color.a() == 0
    {
        return;
    }

    let half_t = thickness * 0.5;
    let aa = 0.8_f32.min(thickness * 0.5);
    let core_half_w = (half_t - aa * 0.5).max(0.0);
    let outer_half_w = half_t + aa * 0.5;

    let r_in_outer = (radius - outer_half_w).max(0.0);
    let r_in_core = (radius - core_half_w).max(0.0);
    let r_out_core = radius + core_half_w;
    let r_out_outer = radius + outer_half_w;

    let is_full_circle = sweep.abs() >= TAU - 1e-3;
    let mut mesh = epaint::Mesh::default();

    if is_full_circle {
        let steps = ((TAU * radius / 2.6).ceil() as usize).clamp(32, 144);
        mesh.vertices.reserve(steps * 4);
        mesh.indices.reserve(steps * 18);

        for i in 0..steps {
            let rad = start_angle + TAU * (i as f32 / steps as f32);
            let nx = rad.cos();
            let ny = rad.sin();

            mesh.vertices.push(epaint::Vertex {
                pos: pos2(center.x + r_in_outer * nx, center.y + r_in_outer * ny),
                uv: epaint::WHITE_UV,
                color: Color32::TRANSPARENT,
            });
            mesh.vertices.push(epaint::Vertex {
                pos: pos2(center.x + r_in_core * nx, center.y + r_in_core * ny),
                uv: epaint::WHITE_UV,
                color,
            });
            mesh.vertices.push(epaint::Vertex {
                pos: pos2(center.x + r_out_core * nx, center.y + r_out_core * ny),
                uv: epaint::WHITE_UV,
                color,
            });
            mesh.vertices.push(epaint::Vertex {
                pos: pos2(center.x + r_out_outer * nx, center.y + r_out_outer * ny),
                uv: epaint::WHITE_UV,
                color: Color32::TRANSPARENT,
            });
        }

        for i in 0..steps {
            let next_i = (i + 1) % steps;
            let a = (i * 4) as u32;
            let b = (next_i * 4) as u32;
            for band in 0..3u32 {
                let a0 = a + band;
                let a1 = a0 + 1;
                let b0 = b + band;
                let b1 = b0 + 1;
                mesh.add_triangle(a0, b0, b1);
                mesh.add_triangle(a0, b1, a1);
            }
        }

        painter.add(Shape::mesh(mesh));
        return;
    }

    let steps = ((sweep.abs() * radius / 2.6).ceil() as usize).clamp(6, 144);
    let cap_steps = 12usize;
    let extra_verts = if rounded_caps {
        2 * (1 + (cap_steps + 1) * 2)
    } else {
        8
    };
    let extra_indices = if rounded_caps {
        2 * cap_steps * 9
    } else {
        36
    };
    mesh.vertices.reserve((steps + 1) * 4 + extra_verts);
    mesh.indices.reserve(steps * 18 + extra_indices);

    // 1. Continuous open arc body (inner feather | solid core | outer feather)
    for i in 0..=steps {
        let frac = i as f32 / steps as f32;
        let rad = start_angle + sweep * frac;
        let nx = rad.cos();
        let ny = rad.sin();

        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_in_outer * nx, center.y + r_in_outer * ny),
            uv: epaint::WHITE_UV,
            color: Color32::TRANSPARENT,
        });
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_in_core * nx, center.y + r_in_core * ny),
            uv: epaint::WHITE_UV,
            color,
        });
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_out_core * nx, center.y + r_out_core * ny),
            uv: epaint::WHITE_UV,
            color,
        });
        mesh.vertices.push(epaint::Vertex {
            pos: pos2(center.x + r_out_outer * nx, center.y + r_out_outer * ny),
            uv: epaint::WHITE_UV,
            color: Color32::TRANSPARENT,
        });
    }

    for i in 0..steps {
        let a = (i * 4) as u32;
        let b = a + 4;
        for band in 0..3u32 {
            let a0 = a + band;
            let a1 = a0 + 1;
            let b0 = b + band;
            let b1 = b0 + 1;
            mesh.add_triangle(a0, b0, b1);
            mesh.add_triangle(a0, b1, a1);
        }
    }

    // 2. Endcaps (strictly non-overlapping semicircular caps or subtle AA flat-end feathers)
    let dir_sign = if sweep >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let end_angle = start_angle + sweep;

    if rounded_caps {
        let add_round_cap = |mesh: &mut epaint::Mesh, rad: f32, forward: bool| {
            let nx = rad.cos();
            let ny = rad.sin();
            // Unit tangent along increasing `rad` (clockwise in screen coords) is (-sin, cos)
            let sign = if forward { dir_sign } else { -dir_sign };
            let tx = sign * -rad.sin();
            let ty = sign * rad.cos();

            let cap_c = pos2(center.x + radius * nx, center.y + radius * ny);
            let c_idx = mesh.vertices.len() as u32;
            mesh.vertices.push(epaint::Vertex {
                pos: cap_c,
                uv: epaint::WHITE_UV,
                color,
            });

            let ring_base = mesh.vertices.len() as u32;
            for k in 0..=cap_steps {
                let phi = PI * (k as f32 / cap_steps as f32);
                let cp = phi.cos();
                let sp = phi.sin();
                let dx = nx * cp + tx * sp;
                let dy = ny * cp + ty * sp;

                mesh.vertices.push(epaint::Vertex {
                    pos: pos2(cap_c.x + dx * core_half_w, cap_c.y + dy * core_half_w),
                    uv: epaint::WHITE_UV,
                    color,
                });
                mesh.vertices.push(epaint::Vertex {
                    pos: pos2(cap_c.x + dx * outer_half_w, cap_c.y + dy * outer_half_w),
                    uv: epaint::WHITE_UV,
                    color: Color32::TRANSPARENT,
                });
            }

            for k in 0..cap_steps {
                let k0 = ring_base + (k * 2) as u32;
                let k1 = k0 + 2;
                mesh.add_triangle(c_idx, k0, k1);
                mesh.add_triangle(k0, k0 + 1, k1 + 1);
                mesh.add_triangle(k0, k1 + 1, k1);
            }
        };

        add_round_cap(&mut mesh, start_angle, false);
        add_round_cap(&mut mesh, end_angle, true);
    } else {
        let add_flat_aa = |mesh: &mut epaint::Mesh, body_base: u32, rad: f32, forward: bool| {
            let sign = if forward { dir_sign } else { -dir_sign };
            let dx = sign * -rad.sin() * aa;
            let dy = sign * rad.cos() * aa;
            let tip_base = mesh.vertices.len() as u32;
            for band in 0..4u32 {
                let src = mesh.vertices[(body_base + band) as usize].pos;
                mesh.vertices.push(epaint::Vertex {
                    pos: pos2(src.x + dx, src.y + dy),
                    uv: epaint::WHITE_UV,
                    color: Color32::TRANSPARENT,
                });
            }
            for band in 0..3u32 {
                let a0 = body_base + band;
                let a1 = a0 + 1;
                let b0 = tip_base + band;
                let b1 = b0 + 1;
                mesh.add_triangle(a0, b0, b1);
                mesh.add_triangle(a0, b1, a1);
            }
        };

        add_flat_aa(&mut mesh, 0, start_angle, false);
        add_flat_aa(&mut mesh, (steps * 4) as u32, end_angle, true);
    }

    painter.add(Shape::mesh(mesh));
}

/// Airy, zero-gridline sparkline canvas for minimalist telemetry views (Mode J · Calm Pulse).
///
/// Renders a clean 1px bottom hairline, whisper-quiet ghost series (`1.0px` low-alpha strokes),
/// a subtle vertical fade fill underneath the primary curve (fading cleanly to alpha `0` at bottom),
/// a crisp `2.0px` primary polyline, and a `3.2px` live endpoint dot.
pub fn draw_minimal_wave(
    ui: &mut Ui,
    height: f32,
    primary: (&[f32], Color32),
    ghosts: &[(&[f32], Color32)],
    p: &Palette,
) {
    let w = ui.available_width().max(16.0);
    let h = height.max(16.0);
    let (rect, _resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) || rect.width() <= 6.0 || rect.height() <= 6.0 {
        return;
    }

    let painter = ui.painter_at(rect);

    // 1. Clean 1px bottom hairline (zero gridlines)
    let hairline_y = rect.bottom() - 0.5;
    let hairline_col = with_alpha(p.surface1, if p.is_dark { 175 } else { 215 });
    painter.line_segment(
        [pos2(rect.left(), hairline_y), pos2(rect.right(), hairline_y)],
        Stroke::new(1.0_f32, hairline_col),
    );

    let pad_left = 2.0_f32;
    let pad_right = 5.0_f32;
    let pad_top = 5.5_f32.min(h * 0.14);
    let pad_bot = 4.5_f32.min(h * 0.14);
    let plot_w = (w - pad_left - pad_right).max(1.0);
    let plot_h = ((rect.bottom() - pad_bot) - (rect.top() + pad_top)).max(1.0);
    let base_y = rect.bottom() - 1.0;

    let map_series = |vals: &[f32]| -> Vec<Pos2> {
        let n = vals.len();
        if n < 2 {
            return Vec::new();
        }
        let step_x = plot_w / (n - 1) as f32;
        let mut pts = Vec::with_capacity(n);
        for (i, &v) in vals.iter().enumerate() {
            let val = if v.is_finite() {
                v.clamp(0.0, 100.0)
            } else {
                0.0
            };
            let norm = val / 100.0;
            let x = rect.left() + pad_left + i as f32 * step_x;
            let y = (rect.bottom() - pad_bot) - norm * plot_h;
            pts.push(pos2(x, y));
        }
        pts
    };

    // 2. Whisper-quiet ghost polylines
    let ghost_alpha = if p.is_dark { 52 } else { 58 };
    for &(vals, col) in ghosts {
        let pts = map_series(vals);
        if pts.len() >= 2 {
            painter.add(Shape::Path(epaint::PathShape::line(
                pts,
                Stroke::new(1.0_f32, with_alpha(col, ghost_alpha)),
            )));
        }
    }

    // 3. Primary curve: subtle vertical fade mesh (to 0 alpha at bottom) + 2.0px stroke + 3.2px live dot
    let (p_vals, p_col) = primary;
    let pts = map_series(p_vals);
    if pts.len() >= 2 {
        let n = pts.len();
        let max_a = if p.is_dark { 46.0_f32 } else { 34.0_f32 };
        let bot_col = with_alpha(p_col, 0);

        let mut mesh = epaint::Mesh::default();
        mesh.vertices.reserve(n * 2);
        mesh.indices.reserve((n - 1) * 6);

        for &pt in &pts {
            let height_frac = ((base_y - pt.y) / plot_h).clamp(0.0, 1.0);
            let top_a = (max_a * (0.45 + 0.55 * height_frac))
                .round()
                .clamp(4.0, 255.0) as u8;
            mesh.vertices.push(epaint::Vertex {
                pos: pt,
                uv: epaint::WHITE_UV,
                color: with_alpha(p_col, top_a),
            });
            mesh.vertices.push(epaint::Vertex {
                pos: pos2(pt.x, base_y),
                uv: epaint::WHITE_UV,
                color: bot_col,
            });
        }

        for i in 0..(n - 1) {
            let i0 = (i * 2) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + 2;
            let i3 = i0 + 3;
            mesh.add_triangle(i0, i2, i3);
            mesh.add_triangle(i0, i3, i1);
        }
        painter.add(Shape::mesh(mesh));

        let last = *pts.last().unwrap();
        painter.add(Shape::Path(epaint::PathShape::line(
            pts,
            Stroke::new(2.0_f32, with_alpha(p_col, 245)),
        )));
        painter.circle_filled(last, 3.2, p_col);
    }
}

/// Samples a quadratic Bézier curve from `p0` through control `p1` to `p2`.
fn sample_quad(p0: Pos2, p1: Pos2, p2: Pos2, steps: usize, out: &mut Vec<Pos2>, skip_first: bool) {
    let start = usize::from(skip_first);
    for i in start..=steps {
        let t = i as f32 / steps as f32;
        let inv = 1.0 - t;
        let x = inv * inv * p0.x + 2.0 * inv * t * p1.x + t * t * p2.x;
        let y = inv * inv * p0.y + 2.0 * inv * t * p1.y + t * t * p2.y;
        out.push(pos2(x, y));
    }
}

/// Fills a convex polygon with a smooth vertical gradient mapped across `[y_min, y_max]`.
fn fill_vertical_gradient_convex(
    painter: &egui::Painter,
    pts: &[Pos2],
    y_min: f32,
    y_max: f32,
    top_col: Color32,
    bot_col: Color32,
) {
    if pts.len() < 3 {
        return;
    }
    let span = (y_max - y_min).max(1e-4);
    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    for p in pts {
        cx += p.x;
        cy += p.y;
    }
    let inv_n = 1.0 / pts.len() as f32;
    let center = pos2(cx * inv_n, cy * inv_n);
    let center_col = lerp_color(top_col, bot_col, (center.y - y_min) / span);

    let mut mesh = epaint::Mesh::default();
    mesh.vertices.reserve(pts.len() + 1);
    mesh.indices.reserve(pts.len() * 3);

    mesh.vertices.push(epaint::Vertex {
        pos: center,
        uv: epaint::WHITE_UV,
        color: center_col,
    });
    for &p in pts {
        mesh.vertices.push(epaint::Vertex {
            pos: p,
            uv: epaint::WHITE_UV,
            color: lerp_color(top_col, bot_col, (p.y - y_min) / span),
        });
    }
    let n = pts.len() as u32;
    for i in 0..n {
        let a = 1 + i;
        let b = 1 + ((i + 1) % n);
        mesh.add_triangle(0, a, b);
    }
    painter.add(Shape::mesh(mesh));
}

fn ellipse_points(center: Pos2, rx: f32, ry: f32, steps: usize) -> Vec<Pos2> {
    (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * 2.0 * PI;
            pos2(center.x + rx * a.cos(), center.y + ry * a.sin())
        })
        .collect()
}

/// Interactive animated chibi kitty companion that reacts to CPU/GPU load, temperature, and clicks.
/// Returns `true` when clicked.
#[allow(clippy::too_many_arguments)]
pub fn draw_kitty_companion(
    ui: &mut Ui,
    size: f32,
    cpu: f32,
    gpu: f32,
    temp_c: Option<f32>,
    phase: u32,
    pet_ticks: u32,
    p: &Palette,
    lang: Lang,
) -> bool {
    #[derive(Copy, Clone, PartialEq, Eq)]
    enum Mood {
        Idle,
        Active,
        Busy,
        Hot,
        Happy,
    }

    let dim = size.max(24.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(dim, dim), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(I::tr(lang, "kitty.tip"));

    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }

    let base_mood = if temp_c.is_some_and(|t| t >= 82.0) {
        Mood::Hot
    } else if cpu >= 65.0 || gpu >= 72.0 {
        Mood::Busy
    } else if cpu >= 22.0 || gpu >= 28.0 {
        Mood::Active
    } else {
        Mood::Idle
    };
    let mood = if pet_ticks > 0 {
        Mood::Happy
    } else {
        base_mood
    };

    let ph = phase % 24;
    let blink = ph == 11;
    let bob = if (ph % 4 == 1 || ph % 4 == 2) && matches!(mood, Mood::Busy | Mood::Happy) {
        -1.6_f32
    } else if ph % 8 < 4 {
        -0.8_f32
    } else {
        0.0_f32
    };

    let s = dim / 64.0;
    let pt = |x: f32, y: f32| -> Pos2 { pos2(rect.left() + x * s, rect.top() + (y + bob) * s) };
    let painter = ui.painter_at(rect);

    // 1. Soft cosmic aura behind kitty
    let aura_col = match mood {
        Mood::Idle => p.blue,
        Mood::Active | Mood::Happy => p.pink,
        Mood::Busy => p.mauve,
        Mood::Hot => p.red,
    };
    let aura_center = pt(32.0, 34.0);
    for (r, alpha) in [
        (28.0_f32, 12_u8),
        (23.5, 16),
        (19.0, 18),
        (14.5, 20),
        (10.0, 22),
    ] {
        painter.circle_filled(aura_center, r * s, with_alpha(aura_col, alpha));
    }

    // 2. Unified ears + plump head silhouette (outline drawn under, gradient fill drawn over)
    let mut ear_l = Vec::with_capacity(18);
    sample_quad(pt(14.0, 30.0), pt(11.0, 11.0), pt(18.0, 10.0), 8, &mut ear_l, false);
    sample_quad(pt(18.0, 10.0), pt(25.0, 10.0), pt(29.0, 21.0), 8, &mut ear_l, true);

    let mut ear_r = Vec::with_capacity(18);
    sample_quad(pt(50.0, 30.0), pt(53.0, 11.0), pt(46.0, 10.0), 8, &mut ear_r, false);
    sample_quad(pt(46.0, 10.0), pt(39.0, 10.0), pt(35.0, 21.0), 8, &mut ear_r, true);
    ear_r.reverse();

    let head = ellipse_points(pt(32.0, 35.0), 20.0 * s, 17.0 * s, 32);

    let outline_col = if mood == Mood::Hot { p.red } else { p.mauve };
    let outline_stroke = Stroke::new((3.6 * s).max(1.8), outline_col);
    painter.add(Shape::convex_polygon(
        ear_l.clone(),
        outline_col,
        outline_stroke,
    ));
    painter.add(Shape::convex_polygon(
        ear_r.clone(),
        outline_col,
        outline_stroke,
    ));
    painter.add(Shape::convex_polygon(
        head.clone(),
        outline_col,
        outline_stroke,
    ));

    let fur_top = if mood == Mood::Hot {
        Color32::from_rgb(0xFF, 0xD6, 0xEA)
    } else {
        p.kitty_top
    };
    let fur_bot = if mood == Mood::Hot {
        Color32::from_rgb(0xF5, 0xA0, 0xB8)
    } else {
        p.kitty_bot
    };
    let y_min = pt(32.0, 12.0).y;
    let y_max = pt(32.0, 52.0).y;

    fill_vertical_gradient_convex(&painter, &ear_l, y_min, y_max, fur_top, fur_bot);
    fill_vertical_gradient_convex(&painter, &ear_r, y_min, y_max, fur_top, fur_bot);
    fill_vertical_gradient_convex(&painter, &head, y_min, y_max, fur_top, fur_bot);

    // 3. Inner ears
    let mut ie_l = Vec::with_capacity(14);
    sample_quad(pt(17.0, 25.0), pt(16.0, 15.0), pt(20.0, 14.0), 6, &mut ie_l, false);
    sample_quad(pt(20.0, 14.0), pt(23.0, 14.0), pt(25.0, 21.0), 6, &mut ie_l, true);
    painter.add(Shape::convex_polygon(ie_l, p.kitty_ear, Stroke::NONE));

    let mut ie_r = Vec::with_capacity(14);
    sample_quad(pt(47.0, 25.0), pt(48.0, 15.0), pt(44.0, 14.0), 6, &mut ie_r, false);
    sample_quad(pt(44.0, 14.0), pt(41.0, 14.0), pt(39.0, 21.0), 6, &mut ie_r, true);
    ie_r.reverse();
    painter.add(Shape::convex_polygon(ie_r, p.kitty_ear, Stroke::NONE));

    // 4. Rosy cheeks
    let cheek_col = with_alpha(
        p.red,
        if matches!(mood, Mood::Happy | Mood::Hot) {
            145
        } else {
            105
        },
    );
    painter.add(Shape::convex_polygon(
        ellipse_points(pt(19.5, 38.0), 3.5 * s, 2.0 * s, 14),
        cheek_col,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        ellipse_points(pt(44.5, 38.0), 3.5 * s, 2.0 * s, 14),
        cheek_col,
        Stroke::NONE,
    ));

    // 5. Eyes by mood
    let eye_col = p.kitty_eye;
    if mood == Mood::Happy {
        let stroke = Stroke::new((2.3 * s).max(1.4), eye_col);
        for ex in [23.0_f32, 41.0] {
            let mut arc = Vec::with_capacity(10);
            sample_quad(
                pt(ex - 4.0, 34.0),
                pt(ex, 28.0),
                pt(ex + 4.0, 34.0),
                8,
                &mut arc,
                false,
            );
            painter.add(Shape::Path(epaint::PathShape::line(arc, stroke)));
        }
    } else if mood == Mood::Hot {
        let stroke = Stroke::new((2.1 * s).max(1.3), eye_col);
        painter.add(Shape::Path(epaint::PathShape::line(
            vec![pt(20.0, 30.0), pt(26.0, 33.0), pt(20.0, 36.0)],
            stroke,
        )));
        painter.add(Shape::Path(epaint::PathShape::line(
            vec![pt(44.0, 30.0), pt(38.0, 33.0), pt(44.0, 36.0)],
            stroke,
        )));
        // Cute blue sweat drop
        let mut drop_pts = Vec::with_capacity(14);
        sample_quad(
            pt(51.0, 20.0),
            pt(55.0, 26.0),
            pt(51.0, 28.0),
            6,
            &mut drop_pts,
            false,
        );
        sample_quad(
            pt(51.0, 28.0),
            pt(47.0, 26.0),
            pt(51.0, 20.0),
            6,
            &mut drop_pts,
            true,
        );
        painter.add(Shape::convex_polygon(drop_pts, p.blue, Stroke::NONE));
    } else if blink || (mood == Mood::Idle && (ph % 16 == 6 || ph % 16 == 7)) {
        let stroke = Stroke::new((2.1 * s).max(1.3), eye_col);
        painter.line_segment([pt(19.0, 33.0), pt(27.0, 33.0)], stroke);
        painter.line_segment([pt(37.0, 33.0), pt(45.0, 33.0)], stroke);
    } else {
        // Shiny anime eyes
        for ex in [23.0_f32, 41.0] {
            painter.add(Shape::convex_polygon(
                ellipse_points(pt(ex, 33.0), 4.0 * s, 4.4 * s, 18),
                eye_col,
                Stroke::NONE,
            ));
            painter.add(Shape::convex_polygon(
                ellipse_points(pt(ex - 1.3, 31.3), 1.5 * s, 1.6 * s, 12),
                Color32::WHITE,
                Stroke::NONE,
            ));
            painter.circle_filled(pt(ex + 1.3, 34.6), 0.75 * s, Color32::WHITE);
        }
        if mood == Mood::Busy {
            let brow = Stroke::new((1.8 * s).max(1.2), eye_col);
            painter.line_segment([pt(19.0, 27.0), pt(26.0, 29.0)], brow);
            painter.line_segment([pt(45.0, 27.0), pt(38.0, 29.0)], brow);
        }
    }

    // 6. Cute ":3" mouth
    let mut mouth = Vec::with_capacity(16);
    sample_quad(
        pt(28.0, 39.5),
        pt(30.0, 42.5),
        pt(32.0, 39.5),
        6,
        &mut mouth,
        false,
    );
    sample_quad(
        pt(32.0, 39.5),
        pt(34.0, 42.5),
        pt(36.0, 39.5),
        6,
        &mut mouth,
        true,
    );
    painter.add(Shape::Path(epaint::PathShape::line(
        mouth,
        Stroke::new((1.8 * s).max(1.2), eye_col),
    )));

    // 7. Crisp vector floating mood icon (♥ when petted, ✦ when idle, ⚡ when busy)
    if mood == Mood::Happy {
        let hy = 15.0 - (ph % 4) as f32 * 1.4;
        let hx = 53.0_f32;
        painter.circle_filled(pt(hx - 2.1, hy - 1.2), 2.3 * s, p.red);
        painter.circle_filled(pt(hx + 2.1, hy - 1.2), 2.3 * s, p.red);
        painter.add(Shape::convex_polygon(
            vec![
                pt(hx - 4.2, hy - 0.3),
                pt(hx + 4.2, hy - 0.3),
                pt(hx, hy + 4.5),
            ],
            p.red,
            Stroke::NONE,
        ));
    } else if mood == Mood::Idle && ph % 8 < 4 {
        let sx = 54.0_f32;
        let sy = 10.5_f32;
        let col = with_alpha(p.lavender, 215);
        // 4-point sparkle star (vertical + horizontal diamonds)
        painter.add(Shape::convex_polygon(
            vec![
                pt(sx, sy - 4.4),
                pt(sx + 1.3, sy),
                pt(sx, sy + 4.4),
                pt(sx - 1.3, sy),
            ],
            col,
            Stroke::NONE,
        ));
        painter.add(Shape::convex_polygon(
            vec![
                pt(sx - 4.4, sy),
                pt(sx, sy - 1.3),
                pt(sx + 4.4, sy),
                pt(sx, sy + 1.3),
            ],
            col,
            Stroke::NONE,
        ));
    } else if mood == Mood::Busy {
        let bx = 54.0_f32;
        let by = 11.0_f32;
        // 2-triangle crisp lightning bolt
        painter.add(Shape::convex_polygon(
            vec![
                pt(bx + 1.5, by - 5.0),
                pt(bx + 0.6, by + 0.5),
                pt(bx - 3.0, by + 0.5),
            ],
            p.yellow,
            Stroke::NONE,
        ));
        painter.add(Shape::convex_polygon(
            vec![
                pt(bx - 0.6, by - 0.5),
                pt(bx + 3.0, by - 0.5),
                pt(bx - 1.5, by + 5.0),
            ],
            p.yellow,
            Stroke::NONE,
        ));
    }

    resp.clicked()
}

/// Optional subtle CRT scanlines overlay (drawn cleanly over a given rect).
pub fn draw_scanlines(painter: &egui::Painter, rect: Rect, p: &Palette) {
    let col = if p.is_dark {
        Color32::from_rgba_unmultiplied(18, 19, 30, 44)
    } else {
        Color32::from_rgba_unmultiplied(76, 79, 105, 18)
    };
    let stroke = Stroke::new(1.0_f32, col);
    let mut y = rect.top().floor() + 0.5;
    while y < rect.bottom() {
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
        y += 3.0;
    }
}

/// Compact sort chip for the process table header.
fn sort_chip(ui: &mut Ui, text: &str, active: bool, p: &Palette) -> Response {
    let font_id = FontId::monospace(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id.clone(), Color32::WHITE);
    let desired = vec2((galley.size().x + 12.0).max(30.0), 19.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let (bg, border, fg) = if active {
            (
                with_alpha(p.pink, if p.is_dark { 46 } else { 40 }),
                with_alpha(p.pink, 145),
                p.pink,
            )
        } else if resp.hovered() {
            (
                with_alpha(p.surface0, 195),
                with_alpha(p.surface2, 145),
                p.text,
            )
        } else {
            (
                with_alpha(p.mantle, 155),
                with_alpha(p.surface2, 105),
                p.subtext0,
            )
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font_id, fg);
    }

    resp
}

/// Sortable top-process table shared across Mode A / B / C.
/// Returns `true` if `sort_by` was changed by the user.
#[allow(clippy::too_many_arguments)]
pub fn draw_process_table(
    ui: &mut Ui,
    title: &str,
    procs: &[ProcessMetric],
    max_rows: usize,
    show_pid: bool,
    sort_by: &mut SortBy,
    p: &Palette,
    lang: Lang,
) -> bool {
    let mut changed = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;

        // 1. Title + Sort Chips row
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(FontId::proportional(12.0))
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for &variant in SortBy::ALL.iter().rev() {
                    let active = *sort_by == variant;
                    if sort_chip(ui, variant.label(), active, p).clicked() && !active {
                        *sort_by = variant;
                        changed = true;
                    }
                }
            });
        });

        let full_w = ui.available_width().max(220.0);
        let pid_w = if show_pid { 48.0 } else { 0.0 };
        let cpu_w = 44.0_f32;
        let mem_w = 54.0_f32;
        let gpu_w = 42.0_f32;
        let dsk_w = 52.0_f32;
        let gap = 6.0_f32;
        let pad_x = 2.0_f32;

        let x_dsk_r = full_w - pad_x;
        let x_gpu_r = x_dsk_r - dsk_w - gap;
        let x_mem_r = x_gpu_r - gpu_w - gap;
        let x_cpu_r = x_mem_r - mem_w - gap;
        let x_name_r = (x_cpu_r - cpu_w - gap).max(pad_x + pid_w + 40.0);
        let x_name_l = if show_pid {
            pad_x + pid_w + gap
        } else {
            pad_x
        };

        // 2. Column Headers
        let (hdr_rect, _) = ui.allocate_exact_size(vec2(full_w, 16.0), Sense::hover());
        if ui.is_rect_visible(hdr_rect) {
            let painter = ui.painter_at(hdr_rect);
            let cy = hdr_rect.center().y;
            let hdr_font = FontId::proportional(10.8);
            let num_hdr_font = FontId::monospace(10.5);

            if show_pid {
                painter.text(
                    pos2(hdr_rect.left() + pad_x, cy),
                    Align2::LEFT_CENTER,
                    "PID",
                    num_hdr_font.clone(),
                    p.subtext0,
                );
            }
            painter.text(
                pos2(hdr_rect.left() + x_name_l, cy),
                Align2::LEFT_CENTER,
                I::tr(lang, "proc.col.name"),
                hdr_font.clone(),
                p.subtext0,
            );
            painter.text(
                pos2(hdr_rect.left() + x_cpu_r, cy),
                Align2::RIGHT_CENTER,
                "CPU%",
                num_hdr_font.clone(),
                p.subtext0,
            );
            painter.text(
                pos2(hdr_rect.left() + x_mem_r, cy),
                Align2::RIGHT_CENTER,
                I::tr(lang, "proc.col.mem"),
                hdr_font.clone(),
                p.subtext0,
            );
            painter.text(
                pos2(hdr_rect.left() + x_gpu_r, cy),
                Align2::RIGHT_CENTER,
                "GPU%",
                num_hdr_font,
                p.subtext0,
            );
            painter.text(
                pos2(hdr_rect.left() + x_dsk_r, cy),
                Align2::RIGHT_CENTER,
                I::tr(lang, "proc.col.disk"),
                hdr_font,
                p.subtext0,
            );
        }

        // 3. Divider line
        let (sep_rect, _) = ui.allocate_exact_size(vec2(full_w, 1.0), Sense::hover());
        if ui.is_rect_visible(sep_rect) {
            ui.painter().rect_filled(
                sep_rect,
                CornerRadius::ZERO,
                with_alpha(p.surface2, 115),
            );
        }

        // 4. Rank processes without cloning ProcessMetric strings
        let mut order: Vec<usize> = (0..procs.len()).collect();
        order.sort_by(|&a, &b| {
            let pa = &procs[a];
            let pb = &procs[b];
            match *sort_by {
                SortBy::Cpu => pb.cpu_pct.total_cmp(&pa.cpu_pct),
                SortBy::Mem => pb.mem_gb.total_cmp(&pa.mem_gb),
                SortBy::Gpu => pb.gpu_pct.total_cmp(&pa.gpu_pct),
                SortBy::Disk => pb.disk_mbps.total_cmp(&pa.disk_mbps),
            }
        });

        let row_h = 18.0_f32;
        for row_idx in 0..max_rows {
            let (row_rect, row_resp) = ui.allocate_exact_size(vec2(full_w, row_h), Sense::hover());
            let Some(&proc_idx) = order.get(row_idx) else {
                continue;
            };
            let pr = &procs[proc_idx];

            if ui.is_rect_visible(row_rect) {
                let painter = ui.painter_at(row_rect);
                if row_resp.hovered() {
                    painter.rect_filled(
                        row_rect,
                        CornerRadius::same(4),
                        with_alpha(p.surface0, if p.is_dark { 95 } else { 115 }),
                    );
                }

                let is_top = row_idx == 0;
                let base_col = if is_top { p.text } else { p.subtext1 };
                let c_col = if pr.cpu_pct >= 20.0 { p.pink } else { base_col };
                let m_col = if pr.mem_gb >= 2.0 { p.teal } else { base_col };
                let g_col = if pr.gpu_pct >= 15.0 { p.mauve } else { base_col };
                let d_col = if pr.disk_mbps >= 10.0 {
                    p.yellow
                } else {
                    base_col
                };

                let cy = row_rect.center().y;
                let font_size = if is_top { 11.8 } else { 11.4 };
                let num_font = FontId::monospace(font_size);

                if show_pid {
                    painter.text(
                        pos2(row_rect.left() + pad_x, cy),
                        Align2::LEFT_CENTER,
                        format!("{}", pr.pid),
                        num_font.clone(),
                        p.overlay0,
                    );
                }

                // Clip process name strictly to its column so long names never bleed into CPU%
                let name_clip_rect = Rect::from_min_max(
                    pos2(row_rect.left() + x_name_l, row_rect.top()),
                    pos2(row_rect.left() + x_name_r, row_rect.bottom()),
                );
                painter.with_clip_rect(name_clip_rect).text(
                    pos2(name_clip_rect.left(), cy),
                    Align2::LEFT_CENTER,
                    &pr.name,
                    FontId::proportional(font_size),
                    base_col,
                );

                let cpu_s = format!("{:.1}", pr.cpu_pct);
                let mem_s = if pr.mem_gb >= 1.0 {
                    format!("{:.2}G", pr.mem_gb)
                } else {
                    format!("{}M", (pr.mem_gb * 1024.0).max(0.0) as u32)
                };
                let gpu_s = if pr.gpu_pct >= 0.5 {
                    format!("{:.0}%", pr.gpu_pct)
                } else {
                    "0%".to_string()
                };
                let dsk_s = if pr.disk_mbps >= 0.1 {
                    format!("{:.1}M", pr.disk_mbps)
                } else {
                    "0M".to_string()
                };

                painter.text(
                    pos2(row_rect.left() + x_cpu_r, cy),
                    Align2::RIGHT_CENTER,
                    cpu_s,
                    num_font.clone(),
                    c_col,
                );
                painter.text(
                    pos2(row_rect.left() + x_mem_r, cy),
                    Align2::RIGHT_CENTER,
                    mem_s,
                    num_font.clone(),
                    m_col,
                );
                painter.text(
                    pos2(row_rect.left() + x_gpu_r, cy),
                    Align2::RIGHT_CENTER,
                    gpu_s,
                    num_font.clone(),
                    g_col,
                );
                painter.text(
                    pos2(row_rect.left() + x_dsk_r, cy),
                    Align2::RIGHT_CENTER,
                    dsk_s,
                    num_font,
                    d_col,
                );
            }

            row_resp.on_hover_text(format!("{} (PID {})", pr.name, pr.pid));
        }
    });

    changed
}

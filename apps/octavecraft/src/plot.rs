//! A line chart drawn with egui's painter: axes with round-number ticks, a grid, a legend, drag to
//! pan, pinch or wheel to zoom, double tap to fit, and a readout of the nearest point.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};

use crate::theme;

pub struct Line<'a> {
    pub x: &'a [f64],
    pub y: &'a [f64],
    pub label: Option<&'a str>,
    pub color: Color32,
    pub dashed: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct ViewState {
    /// Visible ranges, None = fit to the data.
    x: Option<(f64, f64)>,
    y: Option<(f64, f64)>,
}

/// Round tick positions covering `lo..hi`, about `n` of them.
fn ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 {
        return vec![lo];
    }
    let raw = span / n.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    let first = (lo / step).ceil() * step;
    let mut out = Vec::new();
    let mut v = first;
    while v <= hi + step * 1e-9 && out.len() < 50 {
        out.push(if v.abs() < step * 1e-9 { 0.0 } else { v });
        v += step;
    }
    out
}

fn label(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if (1e-3..1e5).contains(&a) {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        format!("{v:.1e}")
    }
}

fn bounds(lines: &[Line<'_>]) -> ((f64, f64), (f64, f64)) {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for l in lines {
        for (&x, &y) in l.x.iter().zip(l.y) {
            if x.is_finite() && y.is_finite() {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if !x0.is_finite() {
        return ((0.0, 1.0), (0.0, 1.0));
    }
    if x1 - x0 < 1e-12 {
        x0 -= 0.5;
        x1 += 0.5;
    }
    if y1 - y0 < 1e-12 {
        let pad = (y0.abs() * 0.1).max(0.5);
        y0 -= pad;
        y1 += pad;
    } else {
        let pad = (y1 - y0) * 0.08;
        y0 -= pad;
        y1 += pad;
    }
    ((x0, x1), (y0, y1))
}

/// Titles and options of one chart.
pub struct Labels<'a> {
    pub title: &'a str,
    pub xlabel: &'a str,
    pub ylabel: &'a str,
    pub grid: bool,
}

/// Draws the chart in the space `height` tall. `id` keeps its pan and zoom between frames.
pub fn chart(ui: &mut egui::Ui, id: egui::Id, height: f32, labels: &Labels<'_>, lines: &[Line<'_>]) {
    let Labels { title, xlabel, ylabel, grid } = *labels;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    let pal = theme::palette(ui.visuals().dark_mode);
    painter.rect_filled(rect, 8.0, pal.plot_bg);

    let mut state: ViewState = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let (fit_x, fit_y) = bounds(lines);
    let (mut xr, mut yr) = (state.x.unwrap_or(fit_x), state.y.unwrap_or(fit_y));

    let font = FontId::proportional(13.0);
    let small = FontId::proportional(11.5);
    let top = if title.is_empty() { 10.0 } else { 30.0 };
    let left = if ylabel.is_empty() { 52.0 } else { 70.0 };
    let bottom = if xlabel.is_empty() { 26.0 } else { 44.0 };
    let area = Rect::from_min_max(rect.min + vec2(left, top), rect.max - vec2(14.0, bottom));
    if area.width() < 20.0 || area.height() < 20.0 {
        return;
    }

    // Interaction: drag pans, pinch / ctrl+wheel zooms around the finger, double tap fits.
    if resp.double_clicked() {
        state = ViewState::default();
        xr = fit_x;
        yr = fit_y;
    }
    let to_data = |p: Pos2, xr: (f64, f64), yr: (f64, f64)| -> (f64, f64) {
        let fx = ((p.x - area.left()) / area.width()) as f64;
        let fy = ((area.bottom() - p.y) / area.height()) as f64;
        (xr.0 + fx * (xr.1 - xr.0), yr.0 + fy * (yr.1 - yr.0))
    };
    if resp.dragged() {
        let d = resp.drag_delta();
        let dx = -(d.x / area.width()) as f64 * (xr.1 - xr.0);
        let dy = (d.y / area.height()) as f64 * (yr.1 - yr.0);
        xr = (xr.0 + dx, xr.1 + dx);
        yr = (yr.0 + dy, yr.1 + dy);
        state.x = Some(xr);
        state.y = Some(yr);
    }
    if resp.hovered() || resp.dragged() {
        let zoom = ui.input(|i| i.zoom_delta()) as f64;
        if (zoom - 1.0).abs() > 1e-4
            && let Some(p) = ui.input(|i| i.pointer.hover_pos()).or(resp.interact_pointer_pos())
        {
            let (cx, cy) = to_data(p, xr, yr);
            xr = (cx - (cx - xr.0) / zoom, cx + (xr.1 - cx) / zoom);
            yr = (cy - (cy - yr.0) / zoom, cy + (yr.1 - cy) / zoom);
            state.x = Some(xr);
            state.y = Some(yr);
        }
    }
    ui.data_mut(|d| d.insert_temp(id, state));

    let sx = |x: f64| area.left() + ((x - xr.0) / (xr.1 - xr.0)) as f32 * area.width();
    let sy = |y: f64| area.bottom() - ((y - yr.0) / (yr.1 - yr.0)) as f32 * area.height();

    // Grid and ticks.
    let nx = (area.width() / 90.0).max(2.0) as usize;
    let ny = (area.height() / 50.0).max(2.0) as usize;
    for v in ticks(xr.0, xr.1, nx) {
        let x = sx(v);
        if grid {
            painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.0, pal.grid));
        }
        painter.line_segment([pos2(x, area.bottom()), pos2(x, area.bottom() + 4.0)], Stroke::new(1.0, pal.axis));
        painter.text(pos2(x, area.bottom() + 6.0), Align2::CENTER_TOP, label(v), small.clone(), pal.text_dim);
    }
    for v in ticks(yr.0, yr.1, ny) {
        let y = sy(v);
        if grid {
            painter.line_segment([pos2(area.left(), y), pos2(area.right(), y)], Stroke::new(1.0, pal.grid));
        }
        painter.line_segment([pos2(area.left() - 4.0, y), pos2(area.left(), y)], Stroke::new(1.0, pal.axis));
        painter.text(pos2(area.left() - 6.0, y), Align2::RIGHT_CENTER, label(v), small.clone(), pal.text_dim);
    }
    painter.rect_stroke(area, 0.0, Stroke::new(1.0, pal.axis), egui::StrokeKind::Inside);
    if !title.is_empty() {
        painter.text(pos2(rect.center().x, rect.top() + 8.0), Align2::CENTER_TOP, title, FontId::proportional(15.0), pal.text);
    }
    if !xlabel.is_empty() {
        painter.text(pos2(area.center().x, rect.bottom() - 6.0), Align2::CENTER_BOTTOM, xlabel, font.clone(), pal.text_dim);
    }
    if !ylabel.is_empty() {
        let galley = painter.layout_no_wrap(ylabel.to_string(), font.clone(), pal.text_dim);
        let pos = pos2(rect.left() + 6.0, area.center().y + galley.size().x / 2.0);
        painter.add(egui::epaint::TextShape::new(pos, galley, pal.text_dim).with_angle(-std::f32::consts::FRAC_PI_2));
    }

    // Lines, clipped to the plot area.
    let clip = painter.with_clip_rect(area);
    for l in lines {
        let mut pts: Vec<Pos2> = Vec::with_capacity(l.x.len().min(4000));
        // Thin long series to about two points per pixel column.
        let stride = (l.x.len() / (area.width() as usize * 2).max(1)).max(1);
        for (k, (&x, &y)) in l.x.iter().zip(l.y).enumerate() {
            if k % stride != 0 && k != l.x.len() - 1 {
                continue;
            }
            if x.is_finite() && y.is_finite() {
                pts.push(pos2(sx(x), sy(y).clamp(area.top() - 2000.0, area.bottom() + 2000.0)));
            }
        }
        if l.dashed {
            clip.extend(egui::Shape::dashed_line(&pts, Stroke::new(2.0, l.color), 8.0, 5.0));
        } else if pts.len() == 1 {
            clip.circle_filled(pts[0], 3.0, l.color);
        } else {
            clip.add(egui::Shape::line(pts, Stroke::new(2.2, l.color)));
        }
    }

    // Legend.
    let labelled: Vec<&Line<'_>> = lines.iter().filter(|l| l.label.is_some()).collect();
    if !labelled.is_empty() {
        let mut y = area.top() + 8.0;
        let x = area.right() - 8.0;
        let w = labelled.iter().map(|l| l.label.map_or(0, str::len)).max().unwrap_or(0) as f32 * 7.0 + 34.0;
        let h = labelled.len() as f32 * 18.0 + 8.0;
        painter.rect_filled(Rect::from_min_size(pos2(x - w, y - 4.0), vec2(w, h)), 6.0, pal.plot_bg.gamma_multiply(0.92));
        for l in labelled {
            painter.line_segment([pos2(x - w + 6.0, y + 7.0), pos2(x - w + 24.0, y + 7.0)], Stroke::new(2.5, l.color));
            painter.text(pos2(x - w + 30.0, y), Align2::LEFT_TOP, l.label.unwrap_or(""), small.clone(), pal.text);
            y += 18.0;
        }
    }

    // Readout of the nearest point under the finger or pointer.
    let probe = resp.interact_pointer_pos().or_else(|| resp.hover_pos());
    if let Some(p) = probe
        && area.contains(p)
    {
        let mut best: Option<(f32, f64, f64, Color32)> = None;
        for l in lines {
            for (&x, &y) in l.x.iter().zip(l.y) {
                let d = (sx(x) - p.x).abs() + 0.25 * (sy(y) - p.y).abs();
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, x, y, l.color));
                }
            }
        }
        if let Some((_, x, y, c)) = best {
            let at = pos2(sx(x), sy(y));
            clip.circle_stroke(at, 5.0, Stroke::new(2.0, c));
            let txt = format!("t = {}   y = {}", label(x), label(y));
            let galley = painter.layout_no_wrap(txt, small.clone(), pal.text);
            let bx = Rect::from_min_size(pos2(area.left() + 6.0, area.top() + 6.0), galley.size() + Vec2::splat(10.0));
            painter.rect_filled(bx, 5.0, pal.plot_bg.gamma_multiply(0.95));
            painter.galley(bx.min + Vec2::splat(5.0), galley, pal.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_cover_the_range_with_round_steps() {
        let t = ticks(0.03, 9.7, 5);
        assert!(t.first().is_some_and(|v| *v >= 0.03) && t.last().is_some_and(|v| *v <= 9.7));
        assert!(t.len() >= 3);
        let step = t[1] - t[0];
        assert!(t.windows(2).all(|w| ((w[1] - w[0]) - step).abs() < 1e-9));
    }
}

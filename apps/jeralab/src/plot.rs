//! Charts drawn with egui's painter: linear or logarithmic axes with round-number ticks, a grid,
//! lines, markers, staircases and stems, a legend, text notes, equal scaling for the complex
//! plane, drag to pan, pinch or wheel to zoom, double tap to fit, and a readout of the nearest
//! point.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2, vec2};
use jeralab_engine::mlang::{Axes, Figure, LineStyle};

use crate::theme;

/// What a drag or tap does on a chart, chosen from the figure toolbar (MATLAB-style).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlotMode {
    /// Drag to pan (the default).
    #[default]
    Pan,
    /// Drag a rectangle to zoom into it.
    Zoom,
    /// Tap to pin a data tip on the nearest point.
    Cursor,
}

#[derive(Clone, Copy, Debug, Default)]
struct ViewState {
    /// Visible ranges (in axis units: log10 on a log axis); None = fit to the data.
    x: Option<(f64, f64)>,
    y: Option<(f64, f64)>,
    /// Screen-pixel start of a box-zoom drag, while it is in progress.
    box_start: Option<(f32, f32)>,
    /// A pinned data cursor's x (axis units); the tip tracks the nearest point there.
    pin: Option<f64>,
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
        format!("{v:.0e}")
    }
}

fn tx(v: f64, log: bool) -> f64 {
    if log { if v > 0.0 { v.log10() } else { f64::NAN } } else { v }
}

fn bounds(axes: &Axes) -> ((f64, f64), (f64, f64)) {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    // Guides (grids, asymptotes) don't decide the range unless there is nothing else.
    // In the complex plane (equal axes) the unit circle and grids do frame the plot.
    let any_data = axes.series.iter().any(|s| !s.guide && !s.x.is_empty());
    for s in axes.series.iter().filter(|s| !s.guide || !any_data || axes.bare || (axes.equal && s.dashed)) {
        for (&x, &y) in s.x.iter().zip(&s.y) {
            let (x, y) = (tx(x, axes.xlog), tx(y, axes.ylog));
            if x.is_finite() && y.is_finite() {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
        if s.style == LineStyle::Stem && !axes.ylog {
            y0 = y0.min(0.0);
            y1 = y1.max(0.0);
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
    if let Some((a, b)) = axes.xlim {
        x0 = tx(a, axes.xlog);
        x1 = tx(b, axes.xlog);
    }
    if let Some((a, b)) = axes.ylim {
        y0 = tx(a, axes.ylog);
        y1 = tx(b, axes.ylog);
    }
    ((x0, x1), (y0, y1))
}

fn color_for(s: &jeralab_engine::mlang::Series, k: usize, dark: bool) -> Color32 {
    let pal = theme::palette(dark);
    if s.guide {
        return pal.axis.gamma_multiply(0.45);
    }
    if let Some([r, g, b]) = s.rgb {
        return Color32::from_rgb(r, g, b);
    }
    s.color.and_then(|ch| theme::letter_color(ch, dark)).unwrap_or(pal.series[k % pal.series.len()])
}

fn marker(painter: &egui::Painter, p: Pos2, m: char, color: Color32) {
    let r = 4.5;
    let st = Stroke::new(1.8, color);
    match m {
        'o' => {
            painter.circle_stroke(p, r, st);
        }
        '.' => {
            painter.circle_filled(p, 2.5, color);
        }
        'x' => {
            painter.line_segment([p + vec2(-r, -r), p + vec2(r, r)], st);
            painter.line_segment([p + vec2(-r, r), p + vec2(r, -r)], st);
        }
        '+' => {
            painter.line_segment([p + vec2(-r, 0.0), p + vec2(r, 0.0)], st);
            painter.line_segment([p + vec2(0.0, -r), p + vec2(0.0, r)], st);
        }
        '*' => {
            painter.line_segment([p + vec2(-r, 0.0), p + vec2(r, 0.0)], st);
            painter.line_segment([p + vec2(-r * 0.7, -r * 0.7), p + vec2(r * 0.7, r * 0.7)], st);
            painter.line_segment([p + vec2(-r * 0.7, r * 0.7), p + vec2(r * 0.7, -r * 0.7)], st);
        }
        's' => {
            painter.rect_stroke(Rect::from_center_size(p, Vec2::splat(2.0 * r)), 0.0, st, egui::StrokeKind::Middle);
        }
        'd' => {
            painter.add(Shape::closed_line(vec![p + vec2(0.0, -r), p + vec2(r, 0.0), p + vec2(0.0, r), p + vec2(-r, 0.0)], st));
        }
        _ => {
            // ^ v < > p h: a triangle.
            painter.add(Shape::closed_line(vec![p + vec2(0.0, -r), p + vec2(r, r), p + vec2(-r, r)], st));
        }
    }
}

/// Draws one set of axes in a space `height` tall. `id` keeps its pan and zoom between frames.
pub fn chart(ui: &mut egui::Ui, id: egui::Id, height: f32, axes: &Axes, mode: PlotMode) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let dark = ui.visuals().dark_mode;
    let pal = theme::palette(dark);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, pal.plot_bg);

    let mut state: ViewState = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let (fit_x, fit_y) = bounds(axes);
    let (mut xr, mut yr) = (state.x.unwrap_or(fit_x), state.y.unwrap_or(fit_y));

    let small = FontId::proportional(11.5);
    let font = FontId::proportional(13.0);
    let top = if axes.title.is_empty() { 10.0 } else { 30.0 };
    let left = if axes.ylabel.is_empty() { 52.0 } else { 70.0 };
    let bottom = if axes.xlabel.is_empty() { 26.0 } else { 44.0 };
    let area = Rect::from_min_max(rect.min + vec2(left, top), rect.max - vec2(14.0, bottom));
    if area.width() < 20.0 || area.height() < 20.0 {
        return;
    }

    // Equal scaling: grow the shorter range so one unit is as long on both axes.
    if axes.equal && state.x.is_none() {
        let sx = (xr.1 - xr.0) / area.width() as f64;
        let sy = (yr.1 - yr.0) / area.height() as f64;
        if sx > sy {
            let mid = (yr.0 + yr.1) / 2.0;
            let half = sx * area.height() as f64 / 2.0;
            yr = (mid - half, mid + half);
        } else {
            let mid = (xr.0 + xr.1) / 2.0;
            let half = sy * area.width() as f64 / 2.0;
            xr = (mid - half, mid + half);
        }
    }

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
    match mode {
        PlotMode::Pan => {
            if resp.dragged() {
                let d = resp.drag_delta();
                let dx = -(d.x / area.width()) as f64 * (xr.1 - xr.0);
                let dy = (d.y / area.height()) as f64 * (yr.1 - yr.0);
                xr = (xr.0 + dx, xr.1 + dx);
                yr = (yr.0 + dy, yr.1 + dy);
                state.x = Some(xr);
                state.y = Some(yr);
            }
        }
        PlotMode::Zoom => {
            if resp.drag_started() {
                state.box_start = resp.interact_pointer_pos().map(|p| (p.x, p.y));
            }
            if resp.drag_stopped() {
                if let (Some((x0, y0)), Some(p1)) = (state.box_start, resp.interact_pointer_pos())
                    && (x0 - p1.x).abs() > 8.0
                    && (y0 - p1.y).abs() > 8.0
                {
                    let (ax0, ay0) = to_data(pos2(x0, y0), xr, yr);
                    let (ax1, ay1) = to_data(p1, xr, yr);
                    xr = (ax0.min(ax1), ax0.max(ax1));
                    yr = (ay0.min(ay1), ay0.max(ay1));
                    state.x = Some(xr);
                    state.y = Some(yr);
                }
                state.box_start = None;
            }
        }
        PlotMode::Cursor => {
            if resp.clicked()
                && let Some(p) = resp.interact_pointer_pos()
                && area.contains(p)
            {
                state.pin = Some(to_data(p, xr, yr).0);
            }
        }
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

    let sx = |x: f64| area.left() + ((tx(x, axes.xlog) - xr.0) / (xr.1 - xr.0)) as f32 * area.width();
    let sy = |y: f64| area.bottom() - ((tx(y, axes.ylog) - yr.0) / (yr.1 - yr.0)) as f32 * area.height();

    // Grid and ticks: decades on a log axis, round numbers on a linear one.
    let axis_ticks = |lo: f64, hi: f64, log: bool, n: usize| -> Vec<(f64, f64, bool)> {
        if log {
            let mut out = Vec::new();
            let (a, b) = (lo.floor() as i32, hi.ceil() as i32);
            for d in a..=b {
                for m in 1..10 {
                    let v = (m as f64).log10() + d as f64;
                    if v >= lo && v <= hi {
                        out.push((v, 10f64.powf(v), m == 1));
                    }
                }
            }
            out
        } else {
            ticks(lo, hi, n).into_iter().map(|v| (v, v, true)).collect()
        }
    };
    let nx = (area.width() / 90.0).max(2.0) as usize;
    let ny = (area.height() / 50.0).max(2.0) as usize;
    // A view of three dimensions draws its own box: no ticks, grid or frame of the flat chart.
    for (pos, val, major) in axis_ticks(xr.0, xr.1, axes.xlog, nx).into_iter().filter(|_| !axes.bare) {
        let x = area.left() + ((pos - xr.0) / (xr.1 - xr.0)) as f32 * area.width();
        if axes.grid {
            painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(if major { 1.0 } else { 0.5 }, pal.grid));
        }
        if major {
            painter.line_segment([pos2(x, area.bottom()), pos2(x, area.bottom() + 4.0)], Stroke::new(1.0, pal.axis));
            painter.text(pos2(x, area.bottom() + 6.0), Align2::CENTER_TOP, label(val), small.clone(), pal.text_dim);
        }
    }
    for (pos, val, major) in axis_ticks(yr.0, yr.1, axes.ylog, ny).into_iter().filter(|_| !axes.bare) {
        let y = area.bottom() - ((pos - yr.0) / (yr.1 - yr.0)) as f32 * area.height();
        if axes.grid {
            painter.line_segment([pos2(area.left(), y), pos2(area.right(), y)], Stroke::new(if major { 1.0 } else { 0.5 }, pal.grid));
        }
        if major {
            painter.line_segment([pos2(area.left() - 4.0, y), pos2(area.left(), y)], Stroke::new(1.0, pal.axis));
            painter.text(pos2(area.left() - 6.0, y), Align2::RIGHT_CENTER, label(val), small.clone(), pal.text_dim);
        }
    }
    if !axes.bare {
        painter.rect_stroke(area, 0.0, Stroke::new(1.0, pal.axis), egui::StrokeKind::Inside);
    }
    if !axes.title.is_empty() {
        painter.text(pos2(rect.center().x, rect.top() + 8.0), Align2::CENTER_TOP, &axes.title, FontId::proportional(15.0), pal.text);
    }
    if !axes.xlabel.is_empty() {
        painter.text(pos2(area.center().x, rect.bottom() - 6.0), Align2::CENTER_BOTTOM, &axes.xlabel, font.clone(), pal.text_dim);
    }
    if !axes.ylabel.is_empty() {
        let galley = painter.layout_no_wrap(axes.ylabel.clone(), font.clone(), pal.text_dim);
        let pos = pos2(rect.left() + 6.0, area.center().y + galley.size().x / 2.0);
        painter.add(egui::epaint::TextShape::new(pos, galley, pal.text_dim).with_angle(-std::f32::consts::FRAC_PI_2));
    }

    // Lines, clipped to the plot area.
    let clip = painter.with_clip_rect(area.expand(1.0));
    let mut data_k = 0;
    for s in &axes.series {
        let color = color_for(s, data_k, dark);
        if !s.guide {
            data_k += 1;
        }
        let width = if s.guide { 1.0 } else { s.width.map_or(1.8, |w| w.clamp(0.5, 8.0) * 1.2) };
        let stride = if s.marker.is_some() || s.style == LineStyle::Stem { 1 } else { (s.x.len() / (area.width() as usize * 2).max(1)).max(1) };
        let mut pts: Vec<Pos2> = Vec::with_capacity(s.x.len().min(4000));
        let mut segments: Vec<Vec<Pos2>> = Vec::new();
        for (k, (&x, &y)) in s.x.iter().zip(&s.y).enumerate() {
            if k % stride != 0 && k != s.x.len() - 1 {
                continue;
            }
            let p = pos2(sx(x), sy(y));
            if p.x.is_finite() && p.y.is_finite() {
                pts.push(pos2(p.x, p.y.clamp(area.top() - 4000.0, area.bottom() + 4000.0)));
            } else if !pts.is_empty() {
                segments.push(std::mem::take(&mut pts));
            }
        }
        segments.push(pts);
        for seg in segments.into_iter().filter(|s| !s.is_empty()) {
            match s.style {
                LineStyle::Stem => {
                    let base = if axes.ylog { area.bottom() } else { sy(0.0).clamp(area.top(), area.bottom()) };
                    for p in &seg {
                        clip.line_segment([pos2(p.x, base), *p], Stroke::new(1.5, color));
                    }
                    if s.marker.is_none() {
                        for p in &seg {
                            clip.circle_filled(*p, 2.0, color);
                        }
                    }
                }
                LineStyle::Stairs => {
                    let mut st = Vec::with_capacity(seg.len() * 2);
                    for (k, p) in seg.iter().enumerate() {
                        if k > 0 {
                            st.push(pos2(p.x, seg[k - 1].y));
                        }
                        st.push(*p);
                    }
                    clip.add(Shape::line(st, Stroke::new(width, color)));
                }
                LineStyle::Plain if s.line => {
                    if s.dashed {
                        clip.extend(Shape::dashed_line(&seg, Stroke::new(width.min(2.0), color), 8.0, 5.0));
                    } else if seg.len() == 1 && s.marker.is_none() {
                        clip.circle_filled(seg[0], 3.0, color);
                    } else {
                        clip.add(Shape::line(seg.clone(), Stroke::new(width, color)));
                    }
                }
                LineStyle::Plain => {}
            }
            if let Some(m) = s.marker {
                for p in &seg {
                    if area.expand(6.0).contains(*p) {
                        marker(&clip, *p, m, color);
                    }
                }
            }
        }
    }
    for (x, y, text) in &axes.notes {
        clip.text(pos2(sx(*x), sy(*y)), Align2::LEFT_BOTTOM, text, small.clone(), pal.text);
    }

    // Legend.
    let labelled: Vec<(usize, &jeralab_engine::mlang::Series)> =
        axes.series.iter().filter(|s| !s.guide).enumerate().filter(|(_, s)| s.label.is_some()).collect();
    if !labelled.is_empty() {
        let mut y = area.top() + 8.0;
        let x = area.right() - 8.0;
        let w = labelled.iter().map(|(_, s)| s.label.as_deref().map_or(0, |l| l.chars().count())).max().unwrap_or(0) as f32 * 7.0 + 34.0;
        let h = labelled.len() as f32 * 18.0 + 8.0;
        painter.rect_filled(Rect::from_min_size(pos2(x - w, y - 4.0), vec2(w, h)), 6.0, pal.plot_bg.gamma_multiply(0.92));
        for (k, s) in labelled {
            let color = color_for(s, k, dark);
            if s.line {
                painter.line_segment([pos2(x - w + 6.0, y + 7.0), pos2(x - w + 24.0, y + 7.0)], Stroke::new(2.5, color));
            }
            if let Some(m) = s.marker {
                marker(&painter, pos2(x - w + 15.0, y + 7.0), m, color);
            }
            painter.text(pos2(x - w + 30.0, y), Align2::LEFT_TOP, s.label.as_deref().unwrap_or(""), small.clone(), pal.text);
            y += 18.0;
        }
    }

    // Readout of the nearest point under the finger or pointer.
    let probe = resp.interact_pointer_pos().or_else(|| resp.hover_pos());
    if let Some(p) = probe
        && area.contains(p)
    {
        let mut best: Option<(f32, f64, f64, Color32)> = None;
        let mut k = 0;
        for s in &axes.series {
            if s.guide {
                continue;
            }
            let color = color_for(s, k, dark);
            k += 1;
            for (&x, &y) in s.x.iter().zip(&s.y) {
                let d = (sx(x) - p.x).abs() + 0.25 * (sy(y) - p.y).abs();
                if d.is_finite() && best.is_none_or(|b| d < b.0) {
                    best = Some((d, x, y, color));
                }
            }
        }
        if let Some((_, x, y, color)) = best {
            let at = pos2(sx(x), sy(y));
            clip.circle_stroke(at, 5.0, Stroke::new(2.0, color));
            let txt = format!("x = {}   y = {}", label(x), label(y));
            let galley = painter.layout_no_wrap(txt, small.clone(), pal.text);
            let bx = Rect::from_min_size(pos2(area.left() + 6.0, area.top() + 6.0), galley.size() + Vec2::splat(10.0));
            painter.rect_filled(bx, 5.0, pal.plot_bg.gamma_multiply(0.95));
            painter.galley(bx.min + Vec2::splat(5.0), galley, pal.text);
        }
    }

    // The box-zoom rubber band while dragging.
    if mode == PlotMode::Zoom
        && resp.dragged()
        && let (Some((x0, y0)), Some(p1)) = (state.box_start, resp.interact_pointer_pos())
    {
        let r = Rect::from_two_pos(pos2(x0, y0), p1).intersect(area);
        clip.rect_filled(r, 0.0, pal.accent.gamma_multiply(0.12));
        clip.rect_stroke(r, 0.0, Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
    }

    // A pinned data cursor: the nearest point to the pinned x, kept between frames.
    if let Some(px) = state.pin {
        let mut best: Option<(f64, f64, f64, Color32)> = None;
        let mut k = 0;
        for s in &axes.series {
            if s.guide {
                continue;
            }
            let color = color_for(s, k, dark);
            k += 1;
            for (&x, &y) in s.x.iter().zip(&s.y) {
                let d = (x - px).abs();
                if d.is_finite() && best.is_none_or(|b| d < b.0) {
                    best = Some((d, x, y, color));
                }
            }
        }
        if let Some((_, x, y, color)) = best {
            let at = pos2(sx(x), sy(y));
            clip.circle_filled(at, 3.5, color);
            clip.circle_stroke(at, 6.0, Stroke::new(2.0, color));
            let txt = format!("x = {}   y = {}", label(x), label(y));
            let galley = painter.layout_no_wrap(txt, small.clone(), pal.text);
            let anchor = pos2((at.x + 8.0).min(area.right() - galley.size().x - 10.0), (at.y - galley.size().y - 12.0).max(area.top() + 4.0));
            let bx = Rect::from_min_size(anchor, galley.size() + Vec2::splat(8.0));
            painter.rect_filled(bx, 5.0, pal.plot_bg.gamma_multiply(0.95));
            painter.rect_stroke(bx, 5.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
            painter.galley(bx.min + Vec2::splat(4.0), galley, pal.text);
        }
    }
}

/// A whole figure: its axes in their grid (`subplot`). On a narrow screen the grid's columns are
/// stacked so each chart keeps a readable width.
pub fn figure(ui: &mut egui::Ui, id: egui::Id, fig: &Figure, height: f32, mode: PlotMode) {
    let pal = theme::palette(ui.visuals().dark_mode);
    if !fig.title.is_empty() {
        ui.vertical_centered(|ui| ui.label(egui::RichText::new(&fig.title).strong().color(pal.text)));
    }
    let rows = fig.rows.max(1);
    let cols = fig.cols.max(1);
    let narrow = ui.available_width() < 600.0;
    let stacked = narrow || cols == 1;
    let each_h = if rows * cols > 1 { (height * 0.75).max(200.0) } else { height };
    let mut order: Vec<&(usize, Axes)> = fig.axes.iter().collect();
    order.sort_by_key(|(p, _)| *p);
    if stacked {
        for (p, ax) in order {
            chart(ui, id.with(p), each_h, ax, mode);
            ui.add_space(6.0);
        }
        return;
    }
    let w = (ui.available_width() - 8.0 * (cols as f32 - 1.0)) / cols as f32;
    for r in 0..rows {
        ui.horizontal(|ui| {
            for col in 0..cols {
                let pos = r * cols + col;
                ui.allocate_ui(vec2(w, each_h), |ui| match fig.axes.iter().find(|(p, _)| *p == pos) {
                    Some((_, ax)) => chart(ui, id.with(pos), each_h, ax, mode),
                    None => {
                        ui.allocate_space(vec2(w, each_h));
                    }
                });
            }
        });
        ui.add_space(6.0);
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

    #[test]
    fn guides_do_not_stretch_the_range() {
        let mut ax = Axes::default();
        ax.series.push(jeralab_engine::mlang::Series::line(vec![0.0, 1.0], vec![0.0, 1.0]));
        let mut g = jeralab_engine::mlang::Series::line(vec![-100.0, 100.0], vec![0.0, 0.0]);
        g.guide = true;
        ax.series.push(g);
        let ((x0, x1), _) = bounds(&ax);
        assert!(x0 > -1.0 && x1 < 2.0);
    }
}

//! The app's own icons, drawn as vectors so they stay sharp at any density and take the
//! theme's colours. Each is a few strokes in a square.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    NewScript,
    Open,
    Save,
    Erase,
    Run,
    Sweep,
    Editor,
    Blocks,
    Console,
    Help,
    Chart,
    Windows,
    Close,
    Table,
    Folder,
    Fit,
    Settings,
    Library,
    History,
    ScriptFile,
    ModelFile,
    DataFile,
    NewModel,
    Undo,
    Redo,
    /// The rune Jera, the app's mark.
    Jera,
}

/// Draws `icon` inside `rect` (a square reads best). With `ink` the icon is one colour, for a
/// selected button; without, it has its own colours from the theme.
pub(crate) fn paint(painter: &Painter, icon: Icon, rect: Rect, ink: Option<Color32>) {
    let pal = theme::palette(false);
    let s = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), vec2(s, s));
    // A point of the unit square, placed in the icon's square.
    let p = |x: f32, y: f32| -> Pos2 { pos2(r.left() + x * s, r.top() + y * s) };
    let line_color = ink.unwrap_or(pal.icon_line);
    let tint = |c: Color32| ink.map_or(c, |_| Color32::TRANSPARENT);
    let hue = |c: Color32| ink.unwrap_or(c);
    let (blue, orange, yellow, green, red) = (pal.series[0], pal.series[1], pal.icon_yellow, pal.run, pal.error);
    let paper = tint(Color32::WHITE);
    let st = Stroke::new((s / 14.0).clamp(1.2, 2.2), line_color);
    let pts = |v: &[(f32, f32)]| -> Vec<Pos2> { v.iter().map(|(x, y)| p(*x, *y)).collect() };
    let line = |v: &[(f32, f32)]| painter.add(Shape::line(pts(v), st));
    let line_in = |v: &[(f32, f32)], c: Color32| painter.add(Shape::line(pts(v), Stroke::new(st.width * 1.15, hue(c))));
    let shape = |v: &[(f32, f32)], fill: Color32| painter.add(Shape::convex_polygon(pts(v), tint(fill), st));
    let boxed = |a: (f32, f32), b: (f32, f32), fill: Color32| {
        let rc = Rect::from_min_max(p(a.0, a.1), p(b.0, b.1));
        painter.rect_filled(rc, s * 0.06, tint(fill));
        painter.rect_stroke(rc, s * 0.06, st, StrokeKind::Middle);
    };
    let page = || {
        shape(&[(0.2, 0.06), (0.62, 0.06), (0.84, 0.28), (0.84, 0.94), (0.2, 0.94)], Color32::WHITE);
        painter.add(Shape::convex_polygon(pts(&[(0.62, 0.06), (0.84, 0.28), (0.62, 0.28)]), tint(blue), st));
    };
    let folder = |open: bool| {
        shape(&[(0.06, 0.2), (0.38, 0.2), (0.48, 0.32), (0.92, 0.32), (0.92, 0.84), (0.06, 0.84)], yellow);
        if open {
            shape(&[(0.06, 0.84), (0.22, 0.48), (0.99, 0.48), (0.92, 0.84)], pal.icon_yellow_light);
        }
    };
    let plus = |cx: f32, cy: f32, c: Color32| {
        painter.circle_filled(p(cx, cy), s * 0.2, tint(c));
        if ink.is_some() {
            painter.circle_stroke(p(cx, cy), s * 0.2, st);
        }
        let w = Stroke::new(st.width, ink.unwrap_or(Color32::WHITE));
        painter.line_segment([p(cx - 0.11, cy), p(cx + 0.11, cy)], w);
        painter.line_segment([p(cx, cy - 0.11), p(cx, cy + 0.11)], w);
    };
    let blocks = || {
        boxed((0.03, 0.32), (0.36, 0.68), pal.icon_blue_light);
        boxed((0.64, 0.32), (0.97, 0.68), pal.icon_blue_light);
        line(&[(0.36, 0.5), (0.62, 0.5)]);
        line(&[(0.53, 0.41), (0.63, 0.5), (0.53, 0.59)]);
    };
    let table = |head: Color32| {
        boxed((0.08, 0.14), (0.92, 0.86), Color32::WHITE);
        painter.rect_filled(Rect::from_min_max(p(0.08, 0.14), p(0.92, 0.38)), 0.0, tint(head));
        painter.rect_stroke(Rect::from_min_max(p(0.08, 0.14), p(0.92, 0.86)), s * 0.06, st, StrokeKind::Middle);
        line(&[(0.08, 0.38), (0.92, 0.38)]);
        line(&[(0.08, 0.62), (0.92, 0.62)]);
        line(&[(0.4, 0.14), (0.4, 0.86)]);
    };
    match icon {
        Icon::NewScript => {
            page();
            plus(0.72, 0.74, green);
        }
        Icon::ScriptFile | Icon::Editor => {
            page();
            for (k, y) in [0.44, 0.58, 0.72].into_iter().enumerate() {
                line_in(&[(0.32, y), (if k == 1 { 0.58 } else { 0.72 }, y)], if k == 1 { green } else { blue });
            }
        }
        Icon::Open => folder(true),
        Icon::Folder => folder(false),
        Icon::Save => {
            shape(&[(0.1, 0.1), (0.74, 0.1), (0.9, 0.26), (0.9, 0.9), (0.1, 0.9)], blue);
            boxed((0.3, 0.1), (0.68, 0.36), Color32::WHITE);
            boxed((0.26, 0.54), (0.74, 0.9), Color32::WHITE);
        }
        Icon::Erase => {
            boxed((0.1, 0.1), (0.9, 0.9), Color32::WHITE);
            line_in(&[(0.32, 0.32), (0.68, 0.68)], red);
            line_in(&[(0.68, 0.32), (0.32, 0.68)], red);
        }
        Icon::Run => {
            painter.add(Shape::convex_polygon(pts(&[(0.24, 0.1), (0.88, 0.5), (0.24, 0.9)]), hue(green), Stroke::NONE));
        }
        Icon::Sweep => {
            line_in(&[(0.8, 0.06), (0.47, 0.5)], pal.icon_line);
            shape(&[(0.3, 0.42), (0.64, 0.62), (0.44, 0.94), (0.08, 0.78)], orange);
            line(&[(0.26, 0.66), (0.2, 0.84)]);
            line(&[(0.42, 0.72), (0.34, 0.9)]);
        }
        Icon::Blocks | Icon::ModelFile => blocks(),
        Icon::NewModel => {
            blocks();
            plus(0.76, 0.8, green);
        }
        Icon::Console => {
            boxed((0.05, 0.14), (0.95, 0.86), pal.icon_dark);
            let w = Stroke::new(st.width, ink.unwrap_or(pal.icon_green_light));
            painter.add(Shape::line(pts(&[(0.2, 0.34), (0.38, 0.5), (0.2, 0.66)]), w));
            painter.add(Shape::line(pts(&[(0.46, 0.68), (0.74, 0.68)]), w));
        }
        Icon::Help => {
            painter.circle_filled(r.center(), s * 0.43, tint(blue));
            if ink.is_some() {
                painter.circle_stroke(r.center(), s * 0.43, st);
            }
            let w = Stroke::new(st.width * 1.2, ink.unwrap_or(Color32::WHITE));
            painter.add(Shape::line(pts(&[(0.37, 0.38), (0.4, 0.29), (0.5, 0.24), (0.6, 0.29), (0.63, 0.4), (0.5, 0.5), (0.5, 0.6)]), w));
            painter.circle_filled(p(0.5, 0.74), s * 0.055, ink.unwrap_or(Color32::WHITE));
        }
        Icon::Chart => {
            boxed((0.08, 0.08), (0.94, 0.9), Color32::WHITE);
            for y in [0.35, 0.62] {
                painter.line_segment([p(0.08, y), p(0.94, y)], Stroke::new(1.0, ink.unwrap_or(pal.grid)));
            }
            let curve: Vec<Pos2> = (0..=18)
                .map(|k| {
                    let f = k as f32 / 18.0;
                    p(0.14 + f * 0.74, 0.8 - 0.5 * (1.0 - (-3.2 * f).exp() * (7.0 * f).cos()))
                })
                .collect();
            painter.add(Shape::line(curve, Stroke::new(st.width * 1.2, hue(orange))));
        }
        Icon::Windows => {
            for (a, b) in [((0.05, 0.08), (0.66, 0.62)), ((0.34, 0.38), (0.95, 0.92))] {
                boxed(a, b, Color32::WHITE);
                painter.rect_filled(Rect::from_min_max(p(a.0, a.1), p(b.0, a.1 + 0.14)), 0.0, tint(blue));
                painter.rect_stroke(Rect::from_min_max(p(a.0, a.1), p(b.0, b.1)), s * 0.06, st, StrokeKind::Middle);
            }
        }
        Icon::Close => {
            let w = Stroke::new(st.width * 1.4, hue(red));
            painter.line_segment([p(0.2, 0.2), p(0.8, 0.8)], w);
            painter.line_segment([p(0.8, 0.2), p(0.2, 0.8)], w);
        }
        Icon::Table => table(green),
        Icon::DataFile => table(orange),
        Icon::Fit => {
            for c in [
                [(0.08, 0.34), (0.08, 0.08), (0.34, 0.08)],
                [(0.66, 0.08), (0.92, 0.08), (0.92, 0.34)],
                [(0.92, 0.66), (0.92, 0.92), (0.66, 0.92)],
                [(0.34, 0.92), (0.08, 0.92), (0.08, 0.66)],
            ] {
                line(&c);
            }
            boxed((0.3, 0.34), (0.7, 0.66), pal.icon_blue_light);
        }
        Icon::Settings => {
            for (y, x, c) in [(0.22, 0.66, blue), (0.5, 0.32, orange), (0.78, 0.58, green)] {
                line(&[(0.06, y), (0.94, y)]);
                painter.circle_filled(p(x, y), s * 0.11, ink.map_or(c, |_| Color32::TRANSPARENT));
                painter.circle_stroke(p(x, y), s * 0.11, st);
            }
        }
        Icon::Library => {
            boxed((0.06, 0.06), (0.44, 0.44), pal.icon_blue_light);
            boxed((0.56, 0.06), (0.94, 0.44), pal.icon_yellow_light);
            boxed((0.06, 0.56), (0.44, 0.94), pal.icon_green_light);
            plus(0.75, 0.75, green);
        }
        Icon::Jera => {
            // Two angles that turn about each other, as on the app's icon.
            let w = Stroke::new((s / 8.5).max(1.6), ink.unwrap_or(pal.accent));
            for v in [[(0.549, 0.207), (0.314, 0.441), (0.461, 0.588)], [(0.539, 0.412), (0.686, 0.559), (0.451, 0.793)]] {
                painter.add(Shape::line(pts(&v), w));
                for end in [v[0], v[2]] {
                    painter.circle_filled(p(end.0, end.1), w.width / 2.0, w.color);
                }
            }
        }
        Icon::History => {
            painter.circle_filled(r.center(), s * 0.42, paper);
            painter.circle_stroke(r.center(), s * 0.42, st);
            line_in(&[(0.5, 0.24), (0.5, 0.5), (0.7, 0.62)], blue);
        }
        Icon::Undo | Icon::Redo => {
            // A curved arrow: undo turns to the left, redo is its mirror image.
            let flip = matches!(icon, Icon::Redo);
            let (cx, cy, rr) = (0.5f32, 0.54f32, 0.27f32);
            let at = |deg: f32| {
                let t = deg.to_radians();
                let (mut x, y) = (cx + rr * t.cos(), cy - rr * t.sin());
                if flip {
                    x = 1.0 - x;
                }
                (x, y)
            };
            let arc: Vec<(f32, f32)> = (0..=16).map(|k| at(-60.0 + 220.0 * k as f32 / 16.0)).collect();
            painter.add(Shape::line(pts(&arc), Stroke::new(st.width * 1.3, hue(blue))));
            let end = arc[arc.len() - 1];
            let prev = arc[arc.len() - 2];
            let (dx, dy) = (end.0 - prev.0, end.1 - prev.1);
            let len = (dx * dx + dy * dy).sqrt().max(1e-3);
            let (ux, uy) = (dx / len, dy / len);
            let (nx, ny) = (-uy, ux);
            let (h, wdt) = (0.15, 0.085);
            let base = (end.0 - ux * h, end.1 - uy * h);
            let a = (base.0 + nx * wdt, base.1 + ny * wdt);
            let b = (base.0 - nx * wdt, base.1 - ny * wdt);
            painter.add(Shape::convex_polygon(pts(&[end, a, b]), hue(blue), Stroke::NONE));
        }
    }
}

/// A row of a list: an icon, then a name. Returns its response, to open what it names.
pub(crate) fn row(ui: &mut egui::Ui, icon: Icon, text: &str, clickable: bool) -> egui::Response {
    let pal = theme::palette(false);
    let font = egui::FontId::monospace(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, if clickable { pal.text } else { pal.text_dim });
    let h = (galley.size().y + 8.0).max(if clickable { 30.0 } else { 24.0 });
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width().max(galley.size().x + 30.0), h),
        if clickable { egui::Sense::click() } else { egui::Sense::hover() },
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(if clickable { egui::Role::Button } else { egui::Role::Label }, true, text));
    let painter = ui.painter_at(rect);
    if clickable && (resp.hovered() || resp.has_focus()) {
        painter.rect_filled(rect, 4.0, pal.chrome);
    }
    paint(&painter, icon, Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), vec2(18.0, 18.0)), None);
    painter.galley(pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0), galley, pal.text);
    resp
}

/// A button with its icon over its label, for the ribbon and the phone's navigation.
pub(crate) fn tall(ui: &mut egui::Ui, icon: Icon, label: &str, size: egui::Vec2, on: bool) -> egui::Response {
    let pal = theme::palette(false);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label.replace('\n', " ")));
    let fill = if on {
        pal.accent
    } else if resp.is_pointer_button_down_on() {
        pal.header
    } else if resp.hovered() || resp.has_focus() {
        Color32::WHITE
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 5.0, fill);
    if resp.has_focus() {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.5, pal.accent), StrokeKind::Inside);
    }
    let ink = if on { Color32::WHITE } else { pal.text };
    let lines = label.lines().count().max(1) as f32;
    let font = egui::FontId::proportional(if size.x < 62.0 { 10.5 } else { 11.5 });
    let text_h = lines * (font.size + 2.0);
    let icon_side = (size.y - text_h - 9.0).clamp(14.0, 24.0);
    let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.top() + 4.0 + icon_side / 2.0), vec2(icon_side, icon_side));
    paint(&painter, icon, icon_rect, on.then_some(Color32::WHITE));
    for (k, l) in label.lines().enumerate() {
        let y = icon_rect.bottom() + 3.0 + (k as f32 + 0.5) * (font.size + 2.0);
        painter.text(pos2(rect.center().x, y), egui::Align2::CENTER_CENTER, l, font.clone(), ink);
    }
    resp
}

/// A button with its icon before its label, for toolbars.
pub(crate) fn wide(ui: &mut egui::Ui, icon: Icon, label: &str, on: bool) -> egui::Response {
    let pal = theme::palette(false);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, if on { Color32::WHITE } else { pal.text });
    let h = ui.spacing().interact_size.y.max(galley.size().y + 6.0);
    let side = (h - 8.0).clamp(12.0, 18.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(side + galley.size().x + 18.0, h), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let fill = if on {
        pal.accent
    } else if resp.is_pointer_button_down_on() {
        pal.header
    } else {
        Color32::WHITE
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 5.0, fill);
    let edge = if resp.hovered() || resp.has_focus() { pal.accent } else { pal.header };
    painter.rect_stroke(rect, 5.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    let icon_rect = Rect::from_center_size(pos2(rect.left() + 6.0 + side / 2.0, rect.center().y), vec2(side, side));
    paint(&painter, icon, icon_rect, on.then_some(Color32::WHITE));
    painter.galley(pos2(icon_rect.right() + 6.0, rect.center().y - galley.size().y / 2.0), galley, pal.text);
    resp
}

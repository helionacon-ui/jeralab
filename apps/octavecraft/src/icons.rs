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
}

/// Draws `icon` inside `rect` (a square reads best) in `color`.
pub(crate) fn paint(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let pal = theme::palette(false);
    let s = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), vec2(s, s));
    // A point of the unit square, placed in the icon's square.
    let p = |x: f32, y: f32| -> Pos2 { pos2(r.left() + x * s, r.top() + y * s) };
    let st = Stroke::new((s / 13.0).clamp(1.3, 2.4), color);
    let line = |pts: &[(f32, f32)]| painter.add(Shape::line(pts.iter().map(|(x, y)| p(*x, *y)).collect(), st));
    let closed = |pts: &[(f32, f32)]| painter.add(Shape::closed_line(pts.iter().map(|(x, y)| p(*x, *y)).collect(), st));
    let boxed = |a: (f32, f32), b: (f32, f32)| painter.rect_stroke(Rect::from_min_max(p(a.0, a.1), p(b.0, b.1)), s * 0.06, st, StrokeKind::Middle);
    let page = || {
        closed(&[(0.2, 0.08), (0.62, 0.08), (0.82, 0.28), (0.82, 0.92), (0.2, 0.92)]);
        line(&[(0.62, 0.08), (0.62, 0.28), (0.82, 0.28)]);
    };
    let folder = || {
        closed(&[(0.08, 0.22), (0.4, 0.22), (0.5, 0.34), (0.92, 0.34), (0.92, 0.84), (0.08, 0.84)]);
    };
    match icon {
        Icon::NewScript => {
            page();
            line(&[(0.51, 0.46), (0.51, 0.78)]);
            line(&[(0.35, 0.62), (0.67, 0.62)]);
        }
        Icon::Open => {
            folder();
            line(&[(0.08, 0.84), (0.24, 0.5), (0.98, 0.5), (0.92, 0.84)]);
        }
        Icon::Folder => folder(),
        Icon::Save => {
            closed(&[(0.12, 0.12), (0.74, 0.12), (0.88, 0.26), (0.88, 0.88), (0.12, 0.88)]);
            boxed((0.3, 0.12), (0.66, 0.36));
            boxed((0.28, 0.56), (0.72, 0.88));
        }
        Icon::Erase => {
            boxed((0.12, 0.12), (0.88, 0.88));
            line(&[(0.34, 0.34), (0.66, 0.66)]);
            line(&[(0.66, 0.34), (0.34, 0.66)]);
        }
        Icon::Run => {
            painter.add(Shape::convex_polygon(vec![p(0.24, 0.12), p(0.86, 0.5), p(0.24, 0.88)], pal.run, Stroke::NONE));
        }
        Icon::Sweep => {
            line(&[(0.78, 0.08), (0.46, 0.5)]);
            closed(&[(0.3, 0.44), (0.62, 0.62), (0.42, 0.92), (0.1, 0.78)]);
            line(&[(0.26, 0.66), (0.2, 0.84)]);
            line(&[(0.4, 0.72), (0.32, 0.88)]);
        }
        Icon::Editor => {
            page();
            for y in [0.44, 0.58, 0.72] {
                line(&[(0.32, y), (0.7, y)]);
            }
        }
        Icon::Blocks => {
            boxed((0.04, 0.34), (0.36, 0.66));
            boxed((0.64, 0.34), (0.96, 0.66));
            line(&[(0.36, 0.5), (0.62, 0.5)]);
            line(&[(0.54, 0.42), (0.63, 0.5), (0.54, 0.58)]);
        }
        Icon::Console => {
            boxed((0.06, 0.14), (0.94, 0.86));
            line(&[(0.2, 0.34), (0.38, 0.5), (0.2, 0.66)]);
            line(&[(0.46, 0.68), (0.74, 0.68)]);
        }
        Icon::Help => {
            painter.circle_stroke(r.center(), s * 0.42, st);
            line(&[(0.38, 0.38), (0.4, 0.3), (0.5, 0.25), (0.6, 0.3), (0.62, 0.4), (0.5, 0.5), (0.5, 0.6)]);
            painter.circle_filled(p(0.5, 0.73), s * 0.05, color);
        }
        Icon::Chart => {
            line(&[(0.12, 0.08), (0.12, 0.88), (0.94, 0.88)]);
            let pts: Vec<Pos2> = (0..=16)
                .map(|k| {
                    let f = k as f32 / 16.0;
                    p(0.16 + f * 0.74, 0.8 - 0.56 * (1.0 - (-3.2 * f).exp() * (7.0 * f).cos()))
                })
                .collect();
            painter.add(Shape::line(pts, Stroke::new(st.width, pal.series[1])));
        }
        Icon::Windows => {
            boxed((0.06, 0.1), (0.66, 0.62));
            boxed((0.34, 0.38), (0.94, 0.9));
            line(&[(0.34, 0.5), (0.94, 0.5)]);
        }
        Icon::Close => {
            line(&[(0.2, 0.2), (0.8, 0.8)]);
            line(&[(0.8, 0.2), (0.2, 0.8)]);
        }
        Icon::Table => {
            boxed((0.08, 0.14), (0.92, 0.86));
            line(&[(0.08, 0.38), (0.92, 0.38)]);
            line(&[(0.08, 0.62), (0.92, 0.62)]);
            line(&[(0.4, 0.14), (0.4, 0.86)]);
        }
        Icon::Fit => {
            line(&[(0.1, 0.34), (0.1, 0.1), (0.34, 0.1)]);
            line(&[(0.66, 0.1), (0.9, 0.1), (0.9, 0.34)]);
            line(&[(0.9, 0.66), (0.9, 0.9), (0.66, 0.9)]);
            line(&[(0.34, 0.9), (0.1, 0.9), (0.1, 0.66)]);
            boxed((0.32, 0.36), (0.68, 0.64));
        }
        Icon::Settings => {
            for (y, x) in [(0.24, 0.66), (0.5, 0.34), (0.76, 0.58)] {
                line(&[(0.08, y), (0.92, y)]);
                painter.circle_filled(p(x, y), s * 0.1, Color32::WHITE);
                painter.circle_stroke(p(x, y), s * 0.1, st);
            }
        }
        Icon::Library => {
            boxed((0.08, 0.08), (0.44, 0.44));
            boxed((0.56, 0.08), (0.92, 0.44));
            boxed((0.08, 0.56), (0.44, 0.92));
            line(&[(0.74, 0.58), (0.74, 0.9)]);
            line(&[(0.58, 0.74), (0.9, 0.74)]);
        }
    }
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
    paint(&painter, icon, icon_rect, ink);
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
    paint(&painter, icon, icon_rect, if on { Color32::WHITE } else { pal.text });
    painter.galley(pos2(icon_rect.right() + 6.0, rect.center().y - galley.size().y / 2.0), galley, pal.text);
    resp
}

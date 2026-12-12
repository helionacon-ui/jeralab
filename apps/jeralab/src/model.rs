//! The model editor: the block library, the canvas, and the window of a block's parameters with
//! a preview of what the block does (a source's signal, a system's step response).

use egui::{Color32, Id, RichText};
use jeralab_engine::diagram::{self, Block, Diagram, Group, Kind, Link, Port};
use jeralab_engine::mlang::Interp;
use jeralab_engine::mlang::interp::{Axes, LineStyle, Series};
use jeralab_engine::sim::Simulation;

use crate::files::Folder;
use crate::icons::{self, Icon};
use crate::{App, Dialog, plot, theme};

const GROUPS: [(Group, &str); 6] = [
    (Group::Sources, "Fuentes"),
    (Group::Math, "Matemáticas"),
    (Group::Continuous, "Continuos"),
    (Group::Discrete, "Discretos"),
    (Group::Nonlinear, "No lineales"),
    (Group::Sinks, "Visualización"),
];

/// What a block does, drawn: computed again only when the block or the times change.
pub(crate) struct Preview {
    key: String,
    result: Result<(Axes, &'static str), String>,
}

/// What the preview of a kind shows, or None if it has none.
/// Lowercases and strips Spanish accents, so a search matches regardless of accents or case.
pub(crate) fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// The display title of a group, as the library shows it.
fn group_title(g: Group) -> &'static str {
    GROUPS.iter().find(|(gg, _)| *gg == g).map_or("", |(_, t)| *t)
}

/// Whether a block matches a search query (already folded): by its name or its group.
pub(crate) fn matches_query(kind: Kind, folded_query: &str) -> bool {
    fold(kind.title()).contains(folded_query) || fold(group_title(kind.group())).contains(folded_query)
}

fn preview_kind(kind: Kind) -> Option<&'static str> {
    match kind.group() {
        Group::Sources => Some("Señal que genera"),
        Group::Sinks => None,
        _ if matches!(
            kind,
            Kind::Sum
                | Kind::Product
                | Kind::Function
                | Kind::MinMax
                | Kind::Switch
                | Kind::WeightedSum
                | Kind::Lookup2D
                | Kind::VarDelay
                | Kind::Comparator
                | Kind::LogicOp
                | Kind::TrigHold
                | Kind::ZeroCross
        ) =>
        {
            None
        }
        _ => Some("Respuesta a un escalón unitario"),
    }
}

/// Simulates the block alone (a source into a scope, or a unit step through the block) and
/// returns its output. Nothing is left in the workspace.
fn preview_of(block: &Block, stop_time: &str, step: &str, it: &mut Interp) -> Result<(Axes, &'static str), String> {
    let what = preview_kind(block.kind).ok_or("no preview")?;
    let mut d = Diagram { stop_time: stop_time.into(), step: step.into(), ..Default::default() };
    let mut b = block.clone();
    b.id = 1;
    let source = block.kind.group() == Group::Sources;
    d.blocks.push(b);
    let scope = d.add(Kind::Scope, [300.0, 0.0]);
    if !source {
        let step_id = d.add(Kind::Step, [-200.0, 0.0]);
        if let Some(s) = d.block_mut(step_id) {
            s.params = vec!["0".into(), "0".into(), "1".into()];
        }
        d.links.push(Link { from: Port { block: step_id, port: 0 }, to: Port { block: 1, port: 0 } });
    }
    d.links.push(Link { from: Port { block: 1, port: 0 }, to: Port { block: scope, port: 0 } });
    let number = |it: &mut Interp, src: &str, name: &str| -> Result<f64, String> {
        it.eval_str(src).map_err(|e| format!("{name}: {e}")).and_then(|m| m.data.first().copied().ok_or_else(|| format!("{name}: not a number")))
    };
    let t_end = number(it, stop_time, "final time")?;
    let h = number(it, step, "step")?;
    let res = Simulation::new(&d, it).and_then(|mut sim| sim.run(it, t_end, h)).map_err(|e| e.message)?;
    let sc = res.scopes.first().ok_or("no signal")?;
    let y = sc.signals.first().cloned().ok_or("no signal")?;
    let mut line = Series::line(res.t.clone(), y);
    if sc.discrete {
        line.style = LineStyle::Stairs;
    }
    let ax = Axes { xlabel: "Tiempo (s)".into(), grid: true, series: vec![line], ..Default::default() };
    Ok((ax, what))
}

fn number(v: f64) -> String {
    if v == 0.0 {
        "0".into()
    } else if v.abs() >= 1e4 || v.abs() < 1e-3 {
        format!("{v:.3e}")
    } else {
        format!("{v:.4}")
    }
}

impl App {
    pub(crate) fn model_ui(&mut self, ui: &mut egui::Ui, wide: bool) {
        let pal = theme::palette(false);
        egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_width(ui.available_width());
                if icons::wide(ui, Icon::Run, "Simular", false).clicked() {
                    self.simulate();
                }
                if !wide && icons::wide(ui, Icon::Library, "Biblioteca", self.library_open).clicked() {
                    self.library_open = !self.library_open;
                }
                ui.label("Tiempo final:");
                ui.add(egui::TextEdit::singleline(&mut self.diagram.stop_time).desired_width(48.0));
                ui.label("Paso:");
                ui.add(egui::TextEdit::singleline(&mut self.diagram.step).desired_width(52.0));
                if icons::wide(ui, Icon::Fit, "Encajar", false).clicked() {
                    self.canvas.fit_next = true;
                }
                ui.menu_button("Modelo", |ui| {
                    if ui.button("Nuevo").clicked() {
                        self.dialog = Some(Dialog::ConfirmNewModel);
                        ui.close();
                    }
                    if ui.button("Abrir…").clicked() {
                        self.dialog = Some(Dialog::Open(Folder::Diagrams));
                        ui.close();
                    }
                    if ui.button("Guardar").clicked() {
                        let n = self.diagram.name.clone();
                        self.save_diagram(&n);
                        ui.close();
                    }
                    if ui.button("Guardar como…").clicked() {
                        self.dialog = Some(Dialog::SaveAs { folder: Folder::Diagrams, name: self.diagram.name.clone() });
                        ui.close();
                    }
                    if ui.button("Exportar resultados (CSV)").clicked() {
                        self.export_csv();
                        ui.close();
                    }
                    ui.separator();
                    ui.label(RichText::new("Ejemplos").small().weak());
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for d in diagram::examples() {
                            if ui.button(d.name.replace('_', " ")).clicked() {
                                self.diagram = d;
                                self.after_new_model();
                                ui.close();
                            }
                        }
                    });
                });
                if let Some(b) = self.selected.and_then(|id| self.diagram.block(id)) {
                    let (id, name) = (b.id, b.name.clone());
                    ui.separator();
                    ui.label(RichText::new(name).strong());
                    if icons::wide(ui, Icon::Settings, "Parámetros", false).clicked() {
                        self.block_dialog = Some(id);
                    }
                    if icons::wide(ui, Icon::Close, "Eliminar", false).clicked() {
                        self.remove_block(id);
                    }
                }
            });
        });
        if wide || self.library_open {
            egui::Panel::left("library")
                .resizable(false)
                .default_size(if wide { 190.0 } else { 170.0 })
                .frame(egui::Frame::new().fill(crate::theme::palette(false).panel))
                .show(ui, |ui| {
                    crate::desktop::header(ui, "Biblioteca de bloques");
                    egui::ScrollArea::vertical().id_salt("library").auto_shrink([false, false]).show(ui, |ui| {
                        egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| self.library(ui, wide));
                    });
                });
        }
        let view = ui.available_rect_before_wrap();
        self.canvas_rect = view;
        let out = self.canvas.ui(ui, &mut self.diagram, &mut self.selected, self.error_block, self.sim.as_ref());
        if let Some(m) = out.message {
            self.say(m, false);
        }
        if let Some(id) = out.opened
            && let Some(kind) = self.diagram.block(id).map(|b| b.kind)
        {
            if kind == Kind::Scope {
                self.open_scope(id);
            } else {
                self.block_dialog = Some(id);
            }
        }
    }

    /// Draws one block row (mini icon + name) and returns its response. No state is touched.
    fn block_row(ui: &mut egui::Ui, kind: Kind, pal: &theme::Palette) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, kind.title()));
        let painter = ui.painter_at(rect);
        let lit = resp.hovered() || resp.has_focus();
        painter.rect_filled(rect, 5.0, if resp.is_pointer_button_down_on() { pal.header } else { pal.panel });
        painter.rect_stroke(rect, 5.0, egui::Stroke::new(1.0, if lit { pal.accent } else { pal.header }), egui::StrokeKind::Inside);
        let mini = egui::Rect::from_min_size(rect.min + egui::vec2(5.0, 5.0), egui::vec2(50.0, 28.0));
        crate::canvas::kind_symbol(&painter, kind, mini);
        let text = egui::Rect::from_min_max(egui::pos2(mini.right() + 7.0, rect.top()), rect.max - egui::vec2(4.0, 0.0));
        let galley = painter.layout(kind.title().to_string(), egui::FontId::proportional(12.5), pal.text, text.width());
        painter.galley(egui::pos2(text.left(), text.center().y - galley.size().y / 2.0), galley, pal.text);
        resp
    }

    /// Adds a block from the library to the canvas and selects it.
    pub(crate) fn add_from_library(&mut self, kind: Kind, wide: bool) {
        let pos = self.canvas.spot_for_new(self.canvas_rect);
        let id = self.diagram.add(kind, pos);
        self.selected = Some(id);
        self.say(format!("Añadido «{}». Arrastra de su salida a la entrada de otro bloque para unirlos.", kind.title()), false);
        if !wide {
            self.library_open = false;
        }
    }

    fn library(&mut self, ui: &mut egui::Ui, wide: bool) {
        let pal = theme::palette(false);
        // Search box: filters every group at once.
        // A stable id keeps focus (and the soft keyboard) when the panel relayouts as the keyboard opens.
        ui.add(
            egui::TextEdit::singleline(&mut self.library_query)
                .id(egui::Id::unique("library_search"))
                .hint_text("Buscar bloque…")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        let query = fold(self.library_query.trim());
        if query.is_empty() {
            ui.label(RichText::new("Toca un bloque para añadirlo al modelo.").small().color(pal.text_dim));
            for (group, title) in GROUPS {
                ui.add_space(4.0);
                ui.label(RichText::new(title).strong().color(pal.accent));
                for kind in Kind::ALL.into_iter().filter(|k| k.group() == group) {
                    if Self::block_row(ui, kind, &pal).clicked() {
                        self.add_from_library(kind, wide);
                    }
                }
            }
        } else {
            // A flat list of every block whose name or group matches.
            ui.add_space(4.0);
            let mut found = 0;
            for kind in Kind::ALL {
                if matches_query(kind, &query) {
                    found += 1;
                    if Self::block_row(ui, kind, &pal).clicked() {
                        self.add_from_library(kind, wide);
                    }
                }
            }
            if found == 0 {
                ui.label(RichText::new("Sin resultados.").small().color(pal.text_dim));
            }
        }
    }

    fn remove_block(&mut self, id: u32) {
        self.diagram.remove(id);
        self.diagram.prune();
        self.selected = None;
        self.block_dialog = None;
        self.open_plots.retain(|p| *p != crate::plots::PlotId::Scope(id));
    }

    /// The window of a block: its name, its parameters and what it does.
    pub(crate) fn block_window(&mut self, ctx: &egui::Context, inner: egui::Rect, wide: bool) {
        let Some(id) = self.block_dialog else { return };
        let Some(block) = self.diagram.block(id).cloned() else {
            self.block_dialog = None;
            return;
        };
        let pal = theme::palette(false);
        let width = if wide { 440.0 } else { (inner.width() - 20.0).min(440.0) };
        let mut open = true;
        let mut edited = block.clone();
        let mut delete = false;
        let mut close = false;
        // The preview, computed again when what it depends on changes.
        let key = format!("{:?}|{}|{}|{}", block.kind, block.params.join("|"), self.diagram.stop_time, self.diagram.step);
        if preview_kind(block.kind).is_some() && self.preview.as_ref().is_none_or(|p| p.key != key) {
            let result = preview_of(&block, &self.diagram.stop_time, &self.diagram.step, &mut self.interp);
            self.preview = Some(Preview { key: key.clone(), result });
        }
        egui::Window::new("Parámetros del bloque")
            .id(Id::unique("block_window"))
            .open(&mut open)
            .constrain_to(inner)
            .collapsible(false)
            .resizable(false)
            .default_pos(inner.center() - egui::vec2(width / 2.0, inner.height() * 0.38))
            .show(ctx, |ui| {
                ui.set_width(width);
                egui::ScrollArea::vertical().max_height(inner.height() - 90.0).show(ui, |ui| {
                    ui.label(RichText::new(block.kind.title()).strong().size(16.0).color(pal.accent));
                    egui::Grid::new("params").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("Nombre");
                        ui.add(egui::TextEdit::singleline(&mut edited.name).desired_width(f32::INFINITY));
                        ui.end_row();
                        for (k, p) in block.kind.params().iter().enumerate() {
                            ui.label(p.label);
                            if let Some(v) = edited.params.get_mut(k) {
                                ui.add(egui::TextEdit::singleline(v).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                            }
                            ui.end_row();
                        }
                    });
                    if block.kind.params().is_empty() {
                        ui.label(RichText::new("Este bloque no tiene parámetros.").small().color(pal.text_dim));
                    } else {
                        ui.label(
                            RichText::new("Puedes escribir expresiones y variables del espacio de trabajo (K, [1 2 1], 2*pi…).")
                                .small()
                                .color(pal.text_dim),
                        );
                    }
                    match self.preview.as_ref().filter(|p| p.key == key).map(|p| &p.result) {
                        Some(Ok((ax, what))) => {
                            ui.separator();
                            ui.label(RichText::new(*what).strong());
                            plot::chart(ui, Id::unique(("preview", id, &key)), 190.0, ax, plot::PlotMode::Pan);
                            if let Some(s) = ax.series.first() {
                                values_table(ui, s);
                            }
                        }
                        Some(Err(e)) => {
                            ui.separator();
                            ui.label(RichText::new(format!("error: {e}")).color(pal.error));
                        }
                        None => {}
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("Aceptar").color(Color32::WHITE)).fill(pal.accent)).clicked() {
                            close = true;
                        }
                        if ui.button("Eliminar bloque").clicked() {
                            delete = true;
                        }
                    });
                });
            });
        if delete {
            self.remove_block(id);
            return;
        }
        if edited != block
            && let Some(b) = self.diagram.block_mut(id)
        {
            b.name = edited.name;
            b.params = edited.params;
            // Sum, product and scope change their number of inputs: drop links to ports that went.
            self.diagram.prune();
        }
        if !open || close {
            self.block_dialog = None;
        }
    }
}

/// The signal's values at a few instants, and its extremes.
fn values_table(ui: &mut egui::Ui, s: &Series) {
    let n = s.x.len().min(s.y.len());
    if n == 0 {
        return;
    }
    let pal = theme::palette(false);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in s.y.iter().take(n).filter(|v| v.is_finite()) {
        lo = lo.min(*v);
        hi = hi.max(*v);
    }
    ui.label(RichText::new(format!("mínimo {}   máximo {}   final {}", number(lo), number(hi), number(s.y[n - 1]))).monospace().size(12.5));
    let shown = 6.min(n);
    egui::Grid::new("values").striped(true).num_columns(shown + 1).spacing([10.0, 3.0]).show(ui, |ui| {
        ui.label(RichText::new("t (s)").small().color(pal.text_dim));
        let at = |k: usize| if shown > 1 { k * (n - 1) / (shown - 1) } else { 0 };
        for k in 0..shown {
            ui.label(RichText::new(number(s.x[at(k)])).monospace().size(12.5));
        }
        ui.end_row();
        ui.label(RichText::new("valor").small().color(pal.text_dim));
        for k in 0..shown {
            ui.label(RichText::new(number(s.y[at(k)])).monospace().size(12.5));
        }
        ui.end_row();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: Kind) -> Block {
        let mut d = Diagram::default();
        let id = d.add(kind, [0.0, 0.0]);
        d.block(id).cloned().unwrap()
    }

    #[test]
    fn library_search_matches_by_name_and_group_without_accents() {
        // By name, ignoring accents and case.
        assert!(matches_query(Kind::Noise, &fold("RUIDO")));
        assert!(matches_query(Kind::MinMax, &fold("maximo")), "folds the accent in «Máximo»");
        // By group name.
        assert!(matches_query(Kind::DiscreteIntegrator, &fold("discreto")), "matches its group «Discretos»");
        // No false positives.
        assert!(!matches_query(Kind::Constant, &fold("ruido")));
    }

    #[test]
    fn a_sine_previews_as_a_wave_and_leaves_the_workspace_alone() {
        let mut it = Interp::new();
        let (ax, _) = preview_of(&block(Kind::Sine), "10", "0.01", &mut it).unwrap();
        let y = &ax.series[0].y;
        let (lo, hi) = y.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(hi > 0.99 && lo < -0.99 && hi <= 1.0 + 1e-9);
        assert!(it.vars.is_empty());
    }

    #[test]
    fn a_first_order_system_previews_its_step_response() {
        let mut it = Interp::new();
        let (ax, _) = preview_of(&block(Kind::TransferFn), "10", "0.01", &mut it).unwrap();
        let y = &ax.series[0].y;
        assert!(y[0].abs() < 1e-6 && (y[y.len() - 1] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_bad_parameter_is_an_error_not_a_blank() {
        let mut it = Interp::new();
        let mut b = block(Kind::Gain);
        b.params[0] = "no_existe".into();
        assert!(preview_of(&b, "10", "0.01", &mut it).is_err());
    }
}

//! OctaveCraft for Android phones and tablets (Galaxy A54, Galaxy Tab S9 FE…), with a desktop
//! preview of the same UI.
//!
//! Four pages: **Diagrama** (the block editor and the simulation), **Script** (an editor for
//! `.m` scripts), **Consola** (one line at a time, with the workspace) and **Gráficas** (scope
//! traces and script figures). Diagrams and scripts share one workspace: a block parameter can
//! be `K` or `[1 2*z 1]`, and a simulation leaves `t_sim` and each scope's data in it.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo))]

pub mod canvas;
pub mod files;
pub mod plot;
pub mod theme;

use std::path::PathBuf;

use egui::{Color32, Id, RichText, Vec2};
use octavecraft_engine::diagram::{self, Diagram, Group, Kind};
use octavecraft_engine::mlang::{Axes, Interp, LineStyle, Series, Value};
use octavecraft_engine::sim::{self, SimResult};
use serde::{Deserialize, Serialize};

use canvas::Canvas;
use files::{Folder, Store};

pub const APP_ID: &str = "OctaveCraft";
const SAVE_KEY: &str = "octavecraft";

/// What the shell can ask of the platform: on Android the activity, on the desktop nothing.
pub trait Platform {
    /// The window's content rect in pixels (left, top, right, bottom): the part the system bars leave.
    fn content_rect(&self) -> Option<[i32; 4]> {
        None
    }
    fn soft_keyboard(&self, _show: bool) {}
}

pub struct NoPlatform;
impl Platform for NoPlatform {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Tab {
    #[default]
    Diagram,
    Script,
    Console,
    Plots,
}

#[derive(Clone, Copy, PartialEq)]
enum EntryKind {
    Input,
    Output,
    Error,
    Info,
}

struct Entry {
    kind: EntryKind,
    text: String,
}

enum Dialog {
    Open(Folder),
    SaveAs { folder: Folder, name: String },
    ConfirmNew,
    Help,
}

/// What is kept between launches (besides files the user saved).
#[derive(Serialize, Deserialize, Default)]
struct Saved {
    diagram: Option<String>,
    script: String,
    script_name: String,
    history: Vec<String>,
    tab: Tab,
}

const WELCOME_SCRIPT: &str = "% Escribe tu script y pulsa «Ejecutar». Las variables quedan en el
% espacio de trabajo y los bloques del diagrama pueden usarlas (p. ej. el bloque LTI con G).
s = tf('s');
G = 10/(s^2 + 2*s + 10)          % planta continua
T = 0.1;
Gd = c2d(G, T, 'zoh')            % discretizada con retenedor
S = stepinfo(G);
fprintf('Sobreoscilación: %.1f %%, tiempo de establecimiento: %.2f s\\n', S.Overshoot, S.SettlingTime);
figure; step(G, Gd); legend('continua', 'discreta');
figure; bode(G); 
figure; margin(G*5/s);
figure; rlocus(G/s); sgrid;
figure; pzmap(Gd); zgrid;
";

pub struct App {
    tab: Tab,
    diagram: Diagram,
    canvas: Canvas,
    selected: Option<u32>,
    interp: Interp,
    console: Vec<Entry>,
    input: String,
    history: Vec<String>,
    hist_pos: Option<usize>,
    script: String,
    script_name: String,
    sim: Option<SimResult>,
    error_block: Option<u32>,
    status: Option<(String, bool)>,
    store: Store,
    dialog: Option<Dialog>,
    palette_open: bool,
    platform: Box<dyn Platform>,
    keyboard_shown: bool,
    styled_for: Option<bool>,
    focus_console: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>, data_dir: PathBuf) -> Self {
        let saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, SAVE_KEY)).unwrap_or_default();
        let diagram = saved
            .diagram
            .as_deref()
            .and_then(|j| Diagram::from_json(j).ok())
            .unwrap_or_else(|| diagram::examples().into_iter().nth(1).unwrap_or_default());
        let mut app = Self {
            tab: saved.tab,
            diagram,
            canvas: Canvas::default(),
            selected: None,
            interp: Interp::new(),
            console: vec![Entry {
                kind: EntryKind::Info, text: "OctaveCraft: escribe una orden y pulsa Intro. «help» lista las funciones.".into()
            }],
            input: String::new(),
            history: saved.history,
            hist_pos: None,
            script: if saved.script.is_empty() { WELCOME_SCRIPT.into() } else { saved.script },
            script_name: if saved.script_name.is_empty() { "ejemplo".into() } else { saved.script_name },
            sim: None,
            error_block: None,
            status: None,
            store: Store::new(data_dir),
            dialog: None,
            palette_open: false,
            platform,
            keyboard_shown: false,
            styled_for: None,
            focus_console: false,
        };
        app.status = Some((format!("Archivos en {}", app.store.root.display()), false));
        app
    }

    fn say(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some((text.into(), error));
    }

    fn log(&mut self, kind: EntryKind, text: impl Into<String>) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        self.console.push(Entry { kind, text: text.trim_end_matches('\n').to_string() });
        if self.console.len() > 2000 {
            self.console.drain(..500);
        }
    }

    /// Runs script text; its output and error go to the console.
    fn run_script(&mut self, src: &str, echo: bool) -> bool {
        if echo {
            self.log(EntryKind::Input, format!(">> {src}"));
        }
        let figs_before = self.interp.figures.len();
        let series_before: usize = self.interp.figures.iter().flat_map(|f| f.axes.iter()).map(|(_, a)| a.series.len()).sum();
        let result = self.interp.run(src);
        if self.interp.clear_screen {
            self.console.clear();
            self.interp.clear_screen = false;
        }
        let out = self.interp.take_output();
        self.log(EntryKind::Output, out);
        let ok = match result {
            Ok(()) => true,
            Err(e) => {
                self.log(EntryKind::Error, format!("error: {e}"));
                self.say(format!("Error: {e}"), true);
                false
            }
        };
        let series_after: usize = self.interp.figures.iter().flat_map(|f| f.axes.iter()).map(|(_, a)| a.series.len()).sum();
        if self.interp.figures.len() != figs_before || series_after != series_before {
            self.log(EntryKind::Info, "Hay gráficas nuevas en «Gráficas».");
        }
        ok
    }

    fn simulate(&mut self) {
        match sim::simulate(&self.diagram, &mut self.interp) {
            Ok(res) => {
                self.error_block = None;
                let n = res.t.len();
                let scopes = res.scopes.len();
                let names: Vec<String> = res.scopes.iter().map(|s| sim::var_name(&s.name)).collect();
                self.say(format!("Simulado: {n} instantes, {scopes} osciloscopio(s)."), false);
                self.log(
                    EntryKind::Info,
                    format!("Simulación de «{}»: variables t_sim{}", self.diagram.name, names.iter().map(|n| format!(", {n}")).collect::<String>()),
                );
                if scopes == 0 {
                    self.say("Simulado, pero no hay ningún osciloscopio: añade uno para ver las señales.", false);
                }
                self.sim = Some(res);
                if scopes > 0 {
                    self.tab = Tab::Plots;
                }
            }
            Err(e) => {
                self.error_block = e.block;
                self.selected = e.block.or(self.selected);
                self.log(EntryKind::Error, format!("simulación: {}", e.message));
                self.say(e.message, true);
            }
        }
    }

    fn save_diagram(&mut self, name: &str) {
        self.diagram.name = files::clean_name(name);
        let text = match self.diagram.to_json() {
            Ok(t) => t,
            Err(e) => return self.say(e, true),
        };
        match self.store.write(Folder::Diagrams, &self.diagram.name, &text) {
            Ok(p) => {
                let shown = self.store.display(&p);
                self.say(format!("Guardado en {shown}"), false);
            }
            Err(e) => self.say(e, true),
        }
    }

    fn save_script(&mut self, name: &str) {
        self.script_name = files::clean_name(name);
        let text = self.script.clone();
        match self.store.write(Folder::Scripts, &self.script_name, &text) {
            Ok(p) => {
                let shown = self.store.display(&p);
                self.say(format!("Guardado en {shown}"), false);
            }
            Err(e) => self.say(e, true),
        }
    }

    fn export_csv(&mut self) {
        let Some(res) = &self.sim else {
            return self.say("Primero simula el diagrama.", true);
        };
        let csv = sim::to_csv(res);
        let name = format!("{}_resultados", self.diagram.name);
        match self.store.write(Folder::Exports, &name, &csv) {
            Ok(p) => {
                let shown = self.store.display(&p);
                self.say(format!("Exportado a {shown}"), false);
            }
            Err(e) => self.say(e, true),
        }
    }

    fn open(&mut self, folder: Folder, name: &str) {
        match self.store.read(folder, name) {
            Ok(text) => match folder {
                Folder::Diagrams => match Diagram::from_json(&text) {
                    Ok(d) => {
                        self.diagram = d;
                        self.diagram.name = name.to_string();
                        self.after_new_diagram();
                        self.say(format!("Abierto «{name}»"), false);
                    }
                    Err(e) => self.say(e, true),
                },
                Folder::Scripts => {
                    self.script = text;
                    self.script_name = name.to_string();
                    self.tab = Tab::Script;
                    self.say(format!("Abierto «{name}.m»"), false);
                }
                Folder::Exports => {}
            },
            Err(e) => self.say(e, true),
        }
    }

    fn after_new_diagram(&mut self) {
        self.selected = None;
        self.error_block = None;
        self.sim = None;
        self.canvas = Canvas::default();
        self.tab = Tab::Diagram;
    }

    // ----- pages -----

    fn top_bar(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let pal = theme::palette(ui.visuals().dark_mode);
        ui.horizontal_wrapped(|ui| {
            if !narrow {
                ui.label(RichText::new("OctaveCraft").strong().size(19.0).color(pal.accent));
                ui.add_space(12.0);
            }
            for (tab, label) in [(Tab::Diagram, "Diagrama"), (Tab::Script, "Script"), (Tab::Console, "Consola"), (Tab::Plots, "Gráficas")] {
                if ui.selectable_label(self.tab == tab, label).clicked() {
                    self.tab = tab;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("?").on_hover_text("Ayuda").clicked() {
                    self.dialog = Some(Dialog::Help);
                }
            });
        });
    }

    fn diagram_toolbar(&mut self, ui: &mut egui::Ui, narrow: bool) {
        ui.horizontal_wrapped(|ui| {
            let pal = theme::palette(ui.visuals().dark_mode);
            if ui.add(egui::Button::new(RichText::new("▶ Simular").color(Color32::WHITE).strong()).fill(pal.accent)).clicked() {
                self.simulate();
            }
            ui.label("Fin (s)");
            ui.add(egui::TextEdit::singleline(&mut self.diagram.stop_time).desired_width(56.0));
            ui.label("Paso");
            ui.add(egui::TextEdit::singleline(&mut self.diagram.step).desired_width(56.0));
            if narrow && ui.selectable_label(self.palette_open, "Bloques").clicked() {
                self.palette_open = !self.palette_open;
            }
            ui.menu_button("Archivo", |ui| {
                if ui.button("Nuevo").clicked() {
                    self.dialog = Some(Dialog::ConfirmNew);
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
                ui.separator();
                ui.menu_button("Ejemplos", |ui| {
                    for (name, label) in [
                        ("primer_orden", "Sistema de primer orden"),
                        ("lazo_pid", "Lazo cerrado con PID"),
                        ("masa_muelle", "Masa–muelle–amortiguador"),
                    ] {
                        if ui.button(label).clicked() {
                            if let Some(d) = diagram::examples().into_iter().find(|d| d.name == name) {
                                self.diagram = d;
                                self.after_new_diagram();
                            }
                            ui.close();
                        }
                    }
                });
                if ui.button("Exportar resultados (CSV)").clicked() {
                    self.export_csv();
                    ui.close();
                }
            });
            if ui.button("Ajustar vista").clicked() {
                self.canvas.fit_next = true;
            }
            ui.label(RichText::new(format!("«{}»", self.diagram.name)).weak());
        });
    }

    fn palette(&mut self, ui: &mut egui::Ui, view: egui::Rect) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (group, title) in [
                (Group::Sources, "Fuentes"),
                (Group::Math, "Operaciones"),
                (Group::Continuous, "Continuos"),
                (Group::Nonlinear, "No lineales"),
                (Group::Discrete, "Discretos"),
                (Group::Sinks, "Visualización"),
            ] {
                ui.label(RichText::new(title).strong());
                for kind in Kind::ALL.iter().copied().filter(|k| k.group() == group) {
                    if ui.add_sized([ui.available_width(), 40.0], egui::Button::new(kind.title())).clicked() {
                        let pos = self.canvas.spot_for_new(view);
                        let id = self.diagram.add(kind, pos);
                        self.selected = Some(id);
                        self.palette_open = false;
                        self.say(format!("Añadido {}. Arrástralo y une su salida (▶) con la entrada de otro bloque.", kind.title()), false);
                    }
                }
                ui.add_space(6.0);
            }
        });
    }

    fn properties(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected else { return };
        let Some(block) = self.diagram.block(id).cloned() else {
            self.selected = None;
            return;
        };
        let mut changed_ports = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(block.kind.title()).heading());
            });
            let mut name = block.name.clone();
            ui.horizontal(|ui| {
                ui.label("Nombre");
                if ui.text_edit_singleline(&mut name).changed()
                    && let Some(b) = self.diagram.block_mut(id)
                {
                    b.name = name.clone();
                }
            });
            ui.separator();
            for (k, p) in block.kind.params().iter().enumerate() {
                let mut v = block.params.get(k).cloned().unwrap_or_else(|| p.default.to_string());
                ui.label(p.label);
                let resp = ui.add(egui::TextEdit::singleline(&mut v).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                if resp.changed()
                    && let Some(b) = self.diagram.block_mut(id)
                {
                    while b.params.len() <= k {
                        b.params.push(String::new());
                    }
                    b.params[k] = v.clone();
                    changed_ports |= matches!(p.key, "signs" | "inputs");
                }
                // A live check of the expression, so a typo shows before simulating.
                if !matches!(p.key, "signs" | "expr" | "inputs" | "sys") {
                    match self.interp.eval_str(&v) {
                        Ok(m) if m.len() == 1 => {}
                        Ok(m) => {
                            ui.label(RichText::new(format!("= {}x{}", m.rows, m.cols)).small().weak());
                        }
                        Err(e) => {
                            ui.label(RichText::new(e).small().color(theme::palette(ui.visuals().dark_mode).error));
                        }
                    }
                }
            }
            if let Some(help) = param_help(block.kind) {
                ui.label(RichText::new(help).small().weak());
            }
            ui.separator();
            for k in 0..block.inputs() {
                let src = self.diagram.source_of(diagram::Port { block: id, port: k });
                ui.horizontal(|ui| match src.and_then(|s| self.diagram.block(s.block)) {
                    Some(sb) => {
                        ui.label(format!("Entrada {}: desde {}", k + 1, sb.name));
                        if ui.small_button("Quitar").clicked() {
                            self.diagram.links.retain(|l| l.to != diagram::Port { block: id, port: k });
                        }
                    }
                    None => {
                        ui.label(RichText::new(format!("Entrada {}: sin conectar", k + 1)).color(theme::palette(ui.visuals().dark_mode).error));
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Duplicar").clicked() {
                    let new = self.diagram.add(block.kind, [block.pos[0] + 30.0, block.pos[1] + 30.0]);
                    if let Some(b) = self.diagram.block_mut(new) {
                        b.params = block.params.clone();
                    }
                    self.selected = Some(new);
                }
                if ui.button(RichText::new("Eliminar").color(theme::palette(ui.visuals().dark_mode).error)).clicked() {
                    self.diagram.remove(id);
                    self.selected = None;
                    if self.error_block == Some(id) {
                        self.error_block = None;
                    }
                }
                if ui.button("Cerrar").clicked() {
                    self.selected = None;
                }
            });
        });
        if changed_ports {
            self.diagram.prune();
        }
    }

    fn diagram_page(&mut self, ui: &mut egui::Ui, narrow: bool) {
        egui::Panel::top("diagram_tools").show(ui, |ui| self.diagram_toolbar(ui, narrow));
        let view = ui.available_rect_before_wrap();
        if !narrow {
            egui::Panel::left("palette").resizable(false).exact_size(190.0).show(ui, |ui| self.palette(ui, view));
            if self.selected.is_some() {
                egui::Panel::right("props").resizable(true).default_size(280.0).show(ui, |ui| self.properties(ui));
            }
        } else {
            if self.palette_open {
                egui::Panel::left("palette").resizable(false).exact_size(180.0).show(ui, |ui| self.palette(ui, view));
            }
            if self.selected.is_some() && !self.palette_open {
                let h = (view.height() * 0.42).max(200.0);
                egui::Panel::bottom("props").resizable(true).default_size(h).show(ui, |ui| self.properties(ui));
            }
        }
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let msg = self.canvas.ui(ui, &mut self.diagram, &mut self.selected, self.error_block);
            if let Some(m) = msg {
                let err = m.contains("no ") || m.contains("No ") || m.contains("does not");
                self.say(m, err);
            }
        });
    }

    fn script_page(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("script_tools").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let pal = theme::palette(ui.visuals().dark_mode);
                if ui.add(egui::Button::new(RichText::new("▶ Ejecutar").color(Color32::WHITE).strong()).fill(pal.accent)).clicked() {
                    let src = self.script.clone();
                    let name = self.script_name.clone();
                    self.log(EntryKind::Input, format!(">> run {name}.m"));
                    if self.run_script(&src, false) {
                        self.say(format!("«{name}.m» ejecutado."), false);
                    }
                }
                if ui.button("Nuevo").clicked() {
                    self.script = String::new();
                    self.script_name = "sin_titulo".into();
                }
                if ui.button("Abrir…").clicked() {
                    self.dialog = Some(Dialog::Open(Folder::Scripts));
                }
                if ui.button("Guardar").clicked() {
                    let n = self.script_name.clone();
                    self.save_script(&n);
                }
                if ui.button("Guardar como…").clicked() {
                    self.dialog = Some(Dialog::SaveAs { folder: Folder::Scripts, name: self.script_name.clone() });
                }
                ui.label(RichText::new(format!("{}.m", self.script_name)).weak());
            });
        });
        // The end of the console under the editor, so a run's result shows here too.
        egui::Panel::bottom("script_out").resizable(true).default_size(150.0).show(ui, |ui| {
            self.console_log(ui, true);
        });
        egui::CentralPanel::default_margins().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_sized(
                    ui.available_size(),
                    egui::TextEdit::multiline(&mut self.script).code_editor().desired_width(f32::INFINITY).lock_focus(true),
                );
            });
        });
    }

    fn console_log(&self, ui: &mut egui::Ui, tail: bool) {
        let pal = theme::palette(ui.visuals().dark_mode);
        egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            let start = if tail { self.console.len().saturating_sub(60) } else { 0 };
            for e in &self.console[start..] {
                let color = match e.kind {
                    EntryKind::Input => pal.accent,
                    EntryKind::Output => pal.text,
                    EntryKind::Error => pal.error,
                    EntryKind::Info => pal.text_dim,
                };
                ui.add(egui::Label::new(RichText::new(&e.text).monospace().color(color)).selectable(true));
            }
        });
    }

    fn console_page(&mut self, ui: &mut egui::Ui, narrow: bool) {
        egui::Panel::bottom("console_input").show(ui, |ui| {
            ui.horizontal(|ui| {
                let w = ui.available_width() - if narrow { 150.0 } else { 170.0 };
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.input).desired_width(w.max(80.0)).font(egui::TextStyle::Monospace).hint_text(">> orden"),
                );
                if self.focus_console {
                    resp.request_focus();
                    self.focus_console = false;
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if resp.has_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        self.history_step(-1);
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        self.history_step(1);
                    }
                }
                if ui.button("⬆").clicked() {
                    self.history_step(-1);
                }
                if ui.button("⬇").clicked() {
                    self.history_step(1);
                }
                if (ui.button("Intro").clicked() || enter) && !self.input.trim().is_empty() {
                    let line = std::mem::take(&mut self.input);
                    if self.history.last() != Some(&line) {
                        self.history.push(line.clone());
                        if self.history.len() > 200 {
                            self.history.remove(0);
                        }
                    }
                    self.hist_pos = None;
                    self.run_script(&line, true);
                    self.focus_console = true;
                }
            });
        });
        if !narrow {
            egui::Panel::right("workspace").resizable(true).default_size(240.0).show(ui, |ui| self.workspace(ui));
        }
        egui::CentralPanel::default_margins().show(ui, |ui| {
            if narrow {
                egui::CollapsingHeader::new("Espacio de trabajo").show(ui, |ui| self.workspace(ui));
            }
            self.console_log(ui, false);
        });
    }

    fn history_step(&mut self, dir: i32) {
        if self.history.is_empty() {
            return;
        }
        let n = self.history.len() as i32;
        let pos = match self.hist_pos {
            None if dir < 0 => n - 1,
            None => return,
            Some(p) => p as i32 + dir,
        };
        if pos >= n {
            self.hist_pos = None;
            self.input.clear();
        } else {
            let p = pos.clamp(0, n - 1) as usize;
            self.hist_pos = Some(p);
            self.input = self.history[p].clone();
        }
    }

    fn workspace(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Variables").strong());
        let mut insert: Option<String> = None;
        egui::ScrollArea::vertical().id_salt("ws").max_height(400.0).show(ui, |ui| {
            if self.interp.vars.is_empty() {
                ui.label(RichText::new("Ninguna todavía").weak());
            }
            for (k, v) in &self.interp.vars {
                let desc = match v {
                    Value::Num(m) if m.is_scalar() => octavecraft_engine::mlang::builtins::short(m.data[0]),
                    Value::Str(s) => format!("'{}'", s.chars().take(20).collect::<String>()),
                    Value::Sym(s) => s.to_string().chars().take(24).collect(),
                    other => {
                        let (r, c) = other.dims();
                        format!("{r}x{c} {}", other.type_name())
                    }
                };
                if ui
                    .add(egui::Button::new(format!("{k} = {desc}")).frame(false))
                    .on_hover_text("Tocar para escribir el nombre en la consola")
                    .clicked()
                {
                    insert = Some(k.clone());
                }
            }
        });
        if let Some(k) = insert {
            self.input.push_str(&k);
            self.tab = Tab::Console;
            self.focus_console = true;
        }
        if ui.button("Borrar variables").clicked() {
            self.interp.vars.clear();
        }
    }

    fn plots_page(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("plot_tools").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Exportar CSV").clicked() {
                    self.export_csv();
                }
                if ui.button("Borrar figuras de scripts").clicked() {
                    self.interp.figures.clear();
                }
                ui.label(RichText::new("Arrastra para mover, pellizca para ampliar, doble toque para encajar").weak().small());
            });
        });
        egui::CentralPanel::default_margins().show(ui, |ui| {
            let h = (ui.available_height() * 0.55).clamp(220.0, 460.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut any = false;
                if let Some(res) = &self.sim {
                    for sc in &res.scopes {
                        any = true;
                        let mut ax =
                            Axes { title: format!("{} — {}", sc.name, self.diagram.name), xlabel: "t (s)".into(), grid: true, ..Axes::default() };
                        for (j, sig) in sc.signals.iter().enumerate() {
                            let mut line = Series::line(res.t.clone(), sig.clone());
                            if sc.signals.len() > 1 {
                                line.label = Some(format!("entrada {}", j + 1));
                            }
                            if sc.discrete {
                                line.style = LineStyle::Stairs;
                            }
                            ax.series.push(line);
                        }
                        plot::chart(ui, Id::unique(("scope", sc.block)), h, &ax);
                        ui.add_space(8.0);
                    }
                }
                for (k, fig) in self.interp.figures.iter().enumerate() {
                    any = true;
                    plot::figure(ui, Id::unique(("figure", k)), fig, h);
                    ui.add_space(8.0);
                }
                if !any {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Aún no hay gráficas").heading());
                        ui.label("Simula un diagrama con un osciloscopio, o usa plot() o step() en un script o en la consola.");
                    });
                }
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.take() else { return };
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        let modal = egui::Modal::new(Id::unique("dialog")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            match &dialog {
                Dialog::Open(folder) => {
                    ui.heading(if *folder == Folder::Diagrams { "Abrir diagrama" } else { "Abrir script" });
                    let names = self.store.list(*folder);
                    if names.is_empty() {
                        ui.label("No hay archivos guardados todavía.");
                        ui.label(RichText::new(format!("Carpeta: {}", self.store.root.display())).small().weak());
                    }
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for n in names {
                            if ui.add_sized([ui.available_width(), 40.0], egui::Button::new(&n)).clicked() {
                                self.open(*folder, &n);
                                keep = false;
                            }
                        }
                    });
                    if ui.button("Cancelar").clicked() {
                        keep = false;
                    }
                }
                Dialog::SaveAs { folder, name } => {
                    ui.heading("Guardar como");
                    let mut n = name.clone();
                    let resp = ui.text_edit_singleline(&mut n);
                    resp.request_focus();
                    ui.label(RichText::new(format!("Se guardará como {}.{}", files::clean_name(&n), folder.extension())).small().weak());
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if ui.button("Guardar").clicked() || enter {
                            match folder {
                                Folder::Diagrams => self.save_diagram(&n),
                                _ => self.save_script(&n),
                            }
                            keep = false;
                        }
                        if ui.button("Cancelar").clicked() {
                            keep = false;
                        }
                    });
                    if keep {
                        next = Some(Dialog::SaveAs { folder: *folder, name: n });
                    }
                }
                Dialog::ConfirmNew => {
                    ui.heading("¿Diagrama nuevo?");
                    ui.label("Lo que no hayas guardado del diagrama actual se perderá.");
                    ui.horizontal(|ui| {
                        if ui.button("Nuevo").clicked() {
                            self.diagram = Diagram::default();
                            self.after_new_diagram();
                            keep = false;
                        }
                        if ui.button("Cancelar").clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Help => {
                    ui.heading("Cómo se usa");
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        ui.label(HELP);
                    });
                    if ui.button("Cerrar").clicked() {
                        keep = false;
                    }
                }
            }
        });
        if modal.should_close() {
            keep = false;
        }
        if keep {
            self.dialog = Some(next.unwrap_or(dialog));
        }
    }

    fn handle_back(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.egui_wants_keyboard_input() {
            if self.dialog.is_some() {
                self.dialog = None;
            } else if self.canvas.pending.is_some() {
                self.canvas.pending = None;
            } else if self.palette_open {
                self.palette_open = false;
            } else if self.selected.is_some() {
                self.selected = None;
            } else if self.tab != Tab::Diagram {
                self.tab = Tab::Diagram;
            }
        }
    }
}

const HELP: &str = "DIAGRAMA
• «Bloques» (o la columna izquierda en la tableta) añade un bloque.
• Arrastra un bloque para moverlo; arrastra el fondo para desplazarte; pellizca para ampliar.
• Para unir: arrastra desde la salida (▶) hasta una entrada (○) o sobre el bloque. En el móvil también puedes tocar la salida y luego el bloque destino.
• Los parámetros son expresiones: 2*K, [1 3 2], pi/4… y pueden usar variables del espacio de trabajo. El bloque «Sistema LTI» acepta cualquier tf, zpk o ss (también discretos).
• Bloques discretos: retenedor de orden cero, retardo unitario 1/z y función de transferencia en z; actúan cada Ts y mantienen la salida entre muestras.
• ▶ Simular usa Runge–Kutta de paso fijo. Cada osciloscopio deja su matriz en el espacio de trabajo y el tiempo en t_sim.

SCRIPTS Y CONSOLA
• Matrices, complejos (3+4i), rangos, índices, structs (s.a), celdas ({…}), funciones (function … end), @(x) …, if/for/while/switch/try.
• Control: tf, zpk, ss, filt, feedback, series, parallel, minreal, pole, zero, dcgain, damp, c2d (zoh, foh, tustin, matched), d2c, pade, step, impulse, initial, lsim, stepinfo, bode, margin, nyquist, nichols, rlocus, pzmap, sgrid, zgrid, ctrb, obsv, place, acker, lqr, dlqr, lqe, lyap.
• Simbólico: syms, laplace, ilaplace, ztrans, iztrans, diff, int, subs, simplify, expand, factor, partfrac, numden, sym2poly, solve, limit.
• Numérico: eig, svd, inv, expm, roots, poly, conv, residue, polyfit, ode45, fzero, fminsearch, integral…
• Gráficas: plot, subplot, semilogx, loglog, stem, stairs, hold, legend, axis, grid.
• Escribe help en la consola para ver todas las funciones.

LÍMITES CONOCIDOS
• Los coeficientes simbólicos deben ser números (no syms a para laplace).
• Sin matrices simbólicas ni números complejos en expresiones simbólicas.

ARCHIVOS
• Se guardan en la carpeta de la app (Android/data/…/files): diagramas (.ocd.json), scripts (.m) y resultados (.csv). Desde el PC por USB puedes copiar ahí tus .m.";

fn param_help(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::TransferFn => "Coeficientes de mayor a menor potencia de s. [1] / [2 1] es 1/(2s+1).",
        Kind::Sum => "Un signo por entrada, p. ej. +- o ++-.",
        Kind::Function => "Cualquier expresión con u (la entrada) y t (el tiempo): sin(u), u^2, 3*u + t…",
        Kind::Pid => "C(s) = Kp + Ki/s + Kd·N·s/(s+N).",
        Kind::Derivative => "Se calcula con el valor del paso anterior: si la señal es ruidosa, mejor un PID con filtro N.",
        Kind::Scope => "Cada entrada es una línea de la gráfica.",
        Kind::LtiSystem => "Cualquier sistema del espacio de trabajo: G, c2d(G, 0.1), ss(A, B, C, D)… Si es discreto, actúa cada Ts.",
        Kind::DiscreteTf => "Coeficientes en potencias decrecientes de z; la salida cambia cada Ts y se mantiene entre muestras.",
        Kind::ZeroOrderHold => "Muestrea la entrada cada Ts y la mantiene constante hasta la siguiente muestra.",
        _ => return None,
    })
}

/// Insets in points from the content rect the system bars leave (pixels).
fn insets(rect: [i32; 4], screen_px: [f32; 2], ppp: f32) -> [f32; 4] {
    let [l, t, r, b] = rect;
    let ppp = ppp.max(0.1);
    [(l.max(0) as f32) / ppp, (t.max(0) as f32) / ppp, ((screen_px[0] - r as f32).max(0.0)) / ppp, ((screen_px[1] - b as f32).max(0.0)) / ppp]
}

/// Android's Back closes what Escape closes on the desktop.
pub fn back_is_escape(raw: &mut egui::RawInput) {
    for event in &mut raw.events {
        if let egui::Event::Key { key, .. } = event
            && *key == egui::Key::BrowserBack
        {
            *key = egui::Key::Escape;
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let touch = cfg!(target_os = "android") || ctx.input(|i| i.any_touches());
        if self.styled_for != Some(touch) {
            theme::apply(ctx, touch);
            self.styled_for = Some(touch);
        }
        self.handle_back(ctx);
        let wants = ctx.egui_wants_keyboard_input();
        if wants != self.keyboard_shown {
            self.platform.soft_keyboard(wants);
            self.keyboard_shown = wants;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let [l, t, r, b] = self.platform.content_rect().map(|rc| insets(rc, [screen.width() * ppp, screen.height() * ppp], ppp)).unwrap_or([0.0; 4]);
        let inner = egui::Rect::from_min_max(screen.min + Vec2::new(l, t), screen.max - Vec2::new(r, b));
        ui.painter().rect_filled(screen, 0.0, ui.visuals().panel_fill);
        let narrow = inner.width() < 720.0;
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner);
            egui::Panel::top("tabs").show(ui, |ui| self.top_bar(ui, narrow));
            egui::Panel::bottom("status").show(ui, |ui| {
                let pal = theme::palette(ui.visuals().dark_mode);
                match &self.status {
                    Some((s, err)) => {
                        ui.add(egui::Label::new(RichText::new(s).small().color(if *err { pal.error } else { pal.text_dim })).truncate());
                    }
                    None => {
                        ui.label(RichText::new(" ").small());
                    }
                }
            });
            match self.tab {
                Tab::Diagram => self.diagram_page(ui, narrow),
                Tab::Script => self.script_page(ui),
                Tab::Console => self.console_page(ui, narrow),
                Tab::Plots => self.plots_page(ui),
            }
        });
        self.dialogs(&ctx);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        back_is_escape(raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = Saved {
            diagram: self.diagram.to_json().ok(),
            script: self.script.clone(),
            script_name: self.script_name.clone(),
            history: self.history.clone(),
            tab: self.tab,
        };
        eframe::set_value(storage, SAVE_KEY, &saved);
    }
}

#[cfg(target_os = "android")]
mod android {
    use winit::platform::android::activity::AndroidApp;

    struct Activity(AndroidApp);

    impl super::Platform for Activity {
        fn content_rect(&self) -> Option<[i32; 4]> {
            let r = self.0.content_rect();
            Some([r.left, r.top, r.right, r.bottom])
        }
        fn soft_keyboard(&self, show: bool) {
            if show { self.0.show_soft_input(true) } else { self.0.hide_soft_input(true) }
        }
    }

    /// The entry point NativeActivity calls (`android.app.lib_name` in the manifest).
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    fn android_main(app: AndroidApp) {
        android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("OctaveCraft"));
        // Shared storage the user can reach over USB, else the private folder.
        let data_dir = app.external_data_path().or_else(|| app.internal_data_path()).unwrap_or_else(|| std::path::PathBuf::from("."));
        let settings = app.internal_data_path().map(|d| d.join("settings.ron"));
        let options = eframe::NativeOptions { android_app: Some(app.clone()), persistence_path: settings, ..Default::default() };
        let result =
            eframe::run_native(super::APP_ID, options, Box::new(move |cc| Ok(Box::new(super::App::new(cc, Box::new(Activity(app)), data_dir)))));
        if let Err(e) = result {
            log::error!("OctaveCraft stopped: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_closes_like_escape() {
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key {
            key: egui::Key::BrowserBack,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        back_is_escape(&mut raw);
        assert!(matches!(raw.events[0], egui::Event::Key { key: egui::Key::Escape, .. }));
    }

    #[test]
    fn insets_leave_the_status_and_navigation_bars() {
        let i = insets([0, 80, 1080, 2200], [1080.0, 2340.0], 2.0);
        assert!(i[1] > 0.0 && i[3] > 0.0 && i[0] == 0.0 && i[2] == 0.0);
    }
}

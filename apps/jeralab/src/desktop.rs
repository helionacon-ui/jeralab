//! The layouts — a desktop of panels on a tablet, pages on a phone — and the panels every such
//! desktop has: the command window, the workspace, the current folder and the command history.

use egui::{Color32, RichText};
use jeralab_engine::mlang::Value;

use crate::files::Folder;
use crate::icons::{self, Icon};
use crate::{App, Dialog, EntryKind, Page, Ribbon, TopTab, Typing, theme};

/// A panel's title strip.
pub(crate) fn header(ui: &mut egui::Ui, title: &str) {
    let pal = theme::palette(false);
    let icon = [
        ("Carpeta", Icon::Folder),
        ("Ventana", Icon::Console),
        ("Espacio", Icon::Table),
        ("Historial", Icon::History),
        ("Editor", Icon::Editor),
        ("Modelo", Icon::Blocks),
        ("Gráficas", Icon::Chart),
        ("Biblioteca", Icon::Library),
    ]
    .into_iter()
    .find(|(start, _)| title.starts_with(start))
    .map(|(_, icon)| icon);
    egui::Frame::new().fill(pal.header).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if let Some(icon) = icon {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                icons::paint(ui.painter(), icon, rect, None);
            }
            ui.label(RichText::new(title).strong().size(13.0).color(pal.text));
        });
    });
}

/// A group of the ribbon: its buttons in a row, its caption under them, a rule after it.
fn group(ui: &mut egui::Ui, caption: &str, add: impl FnOnce(&mut egui::Ui)) {
    let pal = theme::palette(false);
    ui.vertical(|ui| {
        let w = ui.horizontal(add).response.rect.width();
        ui.allocate_ui_with_layout(egui::vec2(w, 14.0), egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(caption).size(10.5).color(pal.text_dim)).wrap_mode(egui::TextWrapMode::Extend));
        });
    });
    ui.separator();
}

/// A ribbon button: its icon over its label.
fn big(ui: &mut egui::Ui, icon: Icon, label: &str) -> egui::Response {
    icons::tall(ui, icon, label, egui::vec2(66.0, 58.0), false)
}

fn white() -> egui::Frame {
    egui::Frame::new().fill(crate::theme::palette(false).panel).inner_margin(egui::Margin::same(6))
}

fn plain(fill: Color32) -> egui::Frame {
    egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(6, 4))
}

impl App {
    // ----- layouts -----

    /// Tablet and desktop: a ribbon of tabs; the current folder on the left; the command window
    /// in the centre, under the editor or the model when one is open; the workspace and the
    /// command history on the right.
    pub(crate) fn desktop(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        if self.compact {
            // The keyboard leaves little room: only the part being typed in, with its title.
            let commands = self.top_tab == TopTab::None || self.typing == Typing::Prompt;
            egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::palette(false).panel)).show(ui, |ui| {
                if commands {
                    header(ui, "Ventana de comandos");
                    white().show(ui, |ui| self.command_window(ui));
                } else if self.top_tab == TopTab::Model {
                    self.model_ui(ui, false);
                } else {
                    header(ui, &format!("Editor — {}.m", self.script_name));
                    self.editor_ui(ui);
                }
            });
            return;
        }
        egui::Panel::top("toolbar").frame(egui::Frame::new().fill(pal.chrome)).show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status").frame(plain(pal.chrome)).show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("left").resizable(true).default_size(230.0).frame(egui::Frame::new().fill(crate::theme::palette(false).panel)).show(
            ui,
            |ui| {
                header(ui, "Carpeta actual");
                egui::ScrollArea::vertical().id_salt("files").auto_shrink([false, false]).show(ui, |ui| {
                    white().show(ui, |ui| self.folder_panel(ui));
                });
            },
        );
        egui::Panel::right("right").resizable(true).default_size(250.0).frame(egui::Frame::new().fill(crate::theme::palette(false).panel)).show(
            ui,
            |ui| {
                let half = ui.available_height() * 0.55;
                header(ui, "Espacio de trabajo");
                egui::ScrollArea::vertical().id_salt("ws").max_height(half - 30.0).auto_shrink([false, false]).show(ui, |ui| {
                    white().show(ui, |ui| self.workspace_panel(ui));
                });
                header(ui, "Historial de comandos");
                white().show(ui, |ui| self.history_panel(ui));
            },
        );
        if self.top_tab == TopTab::None {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::palette(false).panel)).show(ui, |ui| {
                header(ui, "Ventana de comandos");
                white().show(ui, |ui| self.command_window(ui));
            });
            return;
        }
        let h = ui.available_height();
        egui::Panel::bottom("commands")
            .resizable(true)
            .default_size(h * 0.38)
            .min_size(110.0)
            .max_size((h - 120.0).max(110.0))
            .frame(egui::Frame::new().fill(crate::theme::palette(false).panel))
            .show(ui, |ui| {
                header(ui, "Ventana de comandos");
                white().show(ui, |ui| self.command_window(ui));
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::palette(false).panel)).show(ui, |ui| {
            egui::Frame::new().fill(pal.header).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_width(ui.available_width());
                    let editor = "Editor".to_string();
                    let model = format!("Modelo — {}", self.diagram.name);
                    for (tab, label) in [(TopTab::Editor, editor), (TopTab::Model, model)] {
                        let on = self.top_tab == tab;
                        let text = RichText::new(label).color(if on { Color32::WHITE } else { pal.text });
                        if ui.add(egui::Button::new(text).fill(if on { pal.accent } else { pal.chrome })).clicked() {
                            self.top_tab = tab;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Cerrar").on_hover_text("Dejar solo la ventana de comandos").clicked() {
                            self.top_tab = TopTab::None;
                        }
                    });
                });
            });
            match self.top_tab {
                TopTab::Model => self.model_ui(ui, true),
                _ => self.editor_ui(ui),
            }
        });
    }

    /// Phone: one page at a time, chosen from a bar at the bottom.
    pub(crate) fn phone(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        // With the keyboard up the bars go, to leave the room to what is being typed.
        if !self.compact {
            egui::Panel::bottom("nav").frame(plain(pal.chrome)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let pages = [
                        (Page::Commands, Icon::Console, "Comandos"),
                        (Page::Editor, Icon::Editor, "Editor"),
                        (Page::Model, Icon::Blocks, "Modelo"),
                        (Page::Plots, Icon::Chart, "Gráficas"),
                        (Page::Workspace, Icon::Table, "Variables"),
                        (Page::Files, Icon::Folder, "Archivos"),
                    ];
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let w = (ui.available_width() - 5.0 * 2.0) / pages.len() as f32;
                    for (page, icon, label) in pages {
                        if icons::tall(ui, icon, label, egui::vec2(w, 48.0), self.page == page).clicked() {
                            self.page = page;
                        }
                    }
                });
            });
            egui::Panel::bottom("status").frame(plain(pal.chrome)).show(ui, |ui| self.status_bar(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::palette(false).panel)).show(ui, |ui| match self.page {
            Page::Commands => {
                header(ui, "Ventana de comandos");
                white().show(ui, |ui| self.command_window(ui));
            }
            Page::Editor => {
                header(ui, &format!("Editor — {}.m", self.script_name));
                self.editor_ui(ui);
            }
            Page::Model => {
                header(ui, &format!("Modelo — {}", self.diagram.name));
                self.model_ui(ui, false);
            }
            Page::Plots => {
                header(ui, "Gráficas");
                self.plots_page(ui);
            }
            Page::Workspace => {
                header(ui, "Espacio de trabajo");
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    white().show(ui, |ui| self.workspace_panel(ui));
                    header(ui, "Historial de comandos");
                    white().show(ui, |ui| self.history_panel(ui));
                });
            }
            Page::Files => {
                header(ui, "Carpeta actual");
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    white().show(ui, |ui| self.folder_panel(ui));
                });
            }
        });
    }

    /// The ribbon: tabs, and under them the buttons of the chosen tab in captioned groups.
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        egui::Frame::new().fill(pal.accent).inner_margin(egui::Margin::symmetric(6, 0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.x = 2.0;
                for (tab, label) in [(Ribbon::Home, "INICIO"), (Ribbon::Plots, "GRÁFICAS"), (Ribbon::Model, "MODELO")] {
                    let on = self.ribbon == tab;
                    let text = RichText::new(label).size(12.5).color(if on { pal.text } else { Color32::WHITE });
                    let b =
                        egui::Button::new(text).fill(if on { pal.chrome } else { pal.accent }).corner_radius(0.0).min_size(egui::vec2(84.0, 26.0));
                    if ui.add(b).clicked() {
                        self.ribbon = tab;
                        if tab == Ribbon::Model {
                            self.top_tab = TopTab::Model;
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("JeraMath").strong().color(Color32::WHITE));
                    let (mark, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                    icons::paint(ui.painter(), Icon::Jera, mark, Some(Color32::WHITE));
                });
            });
        });
        egui::Frame::new().inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_width(ui.available_width());
                match self.ribbon {
                    Ribbon::Home => self.ribbon_home(ui),
                    Ribbon::Plots => self.ribbon_plots(ui),
                    Ribbon::Model => self.ribbon_model(ui),
                }
            });
        });
        egui::Frame::new().fill(crate::theme::palette(false).panel).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("Carpeta:  {}", self.store.root.display())).size(12.5).color(pal.text));
        });
    }

    fn ribbon_home(&mut self, ui: &mut egui::Ui) {
        group(ui, "ARCHIVO", |ui| {
            if big(ui, Icon::NewScript, "Nuevo\nscript").clicked() {
                self.new_tab();
            }
            if big(ui, Icon::Open, "Abrir\nscript").clicked() {
                if self.platform.can_pick_file() {
                    self.platform.pick_file();
                } else {
                    self.dialog = Some(Dialog::Open(Folder::Scripts));
                }
            }
            if big(ui, Icon::Save, "Guardar\nscript").clicked() {
                if self.platform.can_pick_file() {
                    self.download_script();
                } else {
                    let n = self.script_name.clone();
                    self.save_script(&n);
                }
            }
        });
        group(ui, "VARIABLE", |ui| {
            if big(ui, Icon::Erase, "Borrar\nvariables").on_hover_text("clear").clicked() {
                self.interp.vars.clear();
            }
        });
        group(ui, "CÓDIGO", |ui| {
            if big(ui, Icon::Run, "Ejecutar\nscript").on_hover_text("F5").clicked() {
                self.run_editor();
            }
            if big(ui, Icon::Sweep, "Limpiar\ncomandos").on_hover_text("clc").clicked() {
                self.console.clear();
            }
        });
        group(ui, "VENTANAS", |ui| {
            if big(ui, Icon::Editor, "Editor").clicked() {
                self.top_tab = TopTab::Editor;
            }
            if big(ui, Icon::Blocks, "Modelo de\nbloques").clicked() {
                self.top_tab = TopTab::Model;
                self.ribbon = Ribbon::Model;
            }
            if big(ui, Icon::Console, "Solo\ncomandos").clicked() {
                self.top_tab = TopTab::None;
            }
        });
        group(ui, "RECURSOS", |ui| {
            if big(ui, Icon::Library, "Ejemplos").clicked() {
                self.dialog = Some(Dialog::Examples { subject: 0, example: 0 });
            }
            if big(ui, Icon::Help, "Ayuda").clicked() {
                self.dialog = Some(Dialog::Help);
            }
            if big(ui, Icon::Settings, "Ajustes").clicked() {
                self.dialog = Some(Dialog::Settings);
            }
        });
    }

    fn ribbon_plots(&mut self, ui: &mut egui::Ui) {
        let all = self.all_plots();
        group(ui, "VENTANAS", |ui| {
            if all.is_empty() {
                ui.label(RichText::new("Aún no hay figuras ni osciloscopios.\nEjecuta step(...), plot(...) o simula un modelo.").small());
            }
            for id in all.iter().copied() {
                let open = self.open_plots.contains(&id);
                let title = self.plot_title(id).replace(": ", "\n").replace("Figura ", "Figura\n");
                let icon = if matches!(id, crate::plots::PlotId::Scope(_)) { Icon::Chart } else { Icon::Windows };
                if icons::tall(ui, icon, &title, egui::vec2(76.0, 58.0), open).on_hover_text("Mostrar u ocultar esta ventana").clicked() {
                    if open {
                        self.open_plots.retain(|p| *p != id);
                    } else {
                        self.open_plots.push(id);
                    }
                }
            }
        });
        group(ui, "TODAS", |ui| {
            if big(ui, Icon::Windows, "Mostrar\ntodas").clicked() {
                self.open_plots = all.clone();
            }
            if big(ui, Icon::Close, "Cerrar\ntodas").clicked() {
                self.open_plots.clear();
            }
        });
        group(ui, "FIGURAS", |ui| {
            if big(ui, Icon::Erase, "Borrar\nfiguras").on_hover_text("close all").clicked() {
                self.run_command("close all");
            }
        });
    }

    fn ribbon_model(&mut self, ui: &mut egui::Ui) {
        group(ui, "SIMULACIÓN", |ui| {
            if big(ui, Icon::Run, "Simular").clicked() {
                self.top_tab = TopTab::Model;
                self.simulate();
            }
            if big(ui, Icon::Table, "Exportar\nCSV").clicked() {
                self.export_csv();
            }
        });
        let (can_undo, can_redo) = (!self.undo_stack.is_empty(), !self.redo_stack.is_empty());
        group(ui, "EDICIÓN", |ui| {
            let undo = ui.add_enabled_ui(can_undo, |ui| big(ui, Icon::Undo, "Deshacer").on_hover_text("Ctrl+Z")).inner;
            if undo.clicked() {
                self.undo_model();
            }
            let redo = ui.add_enabled_ui(can_redo, |ui| big(ui, Icon::Redo, "Rehacer")).inner.on_hover_text("Ctrl+Y");
            if redo.clicked() {
                self.redo_model();
            }
            if big(ui, Icon::Blocks, "Añadir\nbloque").on_hover_text("Buscar y añadir un bloque (Ctrl+K)").clicked() {
                self.top_tab = TopTab::Model;
                self.dialog = Some(Dialog::QuickInsert { query: String::new() });
            }
        });
        group(ui, "ARCHIVO", |ui| {
            if big(ui, Icon::NewModel, "Nuevo\nmodelo").clicked() {
                self.dialog = Some(Dialog::ConfirmNewModel);
            }
            if big(ui, Icon::Open, "Abrir\nmodelo").clicked() {
                if self.platform.can_pick_file() {
                    self.platform.pick_file();
                } else {
                    self.dialog = Some(Dialog::Open(Folder::Diagrams));
                }
            }
            if big(ui, Icon::Save, "Guardar\nmodelo").clicked() {
                if self.platform.can_pick_file() {
                    self.download_diagram();
                } else {
                    let n = self.diagram.name.clone();
                    self.save_diagram(&n);
                }
            }
        });
        group(ui, "EJEMPLOS", |ui| {
            // The first few as buttons; the whole list in a menu.
            let all = jeralab_engine::diagram::examples();
            for d in all.iter().take(4) {
                if big(ui, Icon::Blocks, &d.name.replace('_', "\n")).clicked() {
                    self.diagram = d.clone();
                    self.after_new_model();
                }
            }
            ui.menu_button(format!("Todos ({})", all.len()), |ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for d in &all {
                        if ui.button(d.name.replace('_', " ")).clicked() {
                            self.diagram = d.clone();
                            self.after_new_model();
                            ui.close();
                        }
                    }
                });
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
            icons::paint(ui.painter(), Icon::Jera, mark, None);
            if self.pending_run.is_some() {
                ui.add(egui::Spinner::new().size(13.0));
            }
            match &self.status {
                Some((s, err)) => {
                    ui.add(egui::Label::new(RichText::new(s).small().color(if *err { pal.error } else { pal.text_dim })).truncate());
                }
                None => {
                    ui.label(RichText::new("Listo").small().color(pal.text_dim));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("?").clicked() {
                    self.dialog = Some(Dialog::Help);
                }
                if ui.small_button("⚙").on_hover_text("Ajustes").clicked() {
                    self.dialog = Some(Dialog::Settings);
                }
                if ui.small_button("Ejemplos").clicked() {
                    self.dialog = Some(Dialog::Examples { subject: 0, example: 0 });
                }
            });
        });
    }

    // ----- panels -----

    /// The scrollback and, after it, the `>>` prompt where commands are typed.
    /// The identifier being typed at the end of the prompt (for autocomplete).
    fn prompt_word(&self) -> &str {
        let bytes = self.input.as_bytes();
        let mut i = bytes.len();
        while i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
            i -= 1;
        }
        &self.input[i..]
    }

    /// Function and variable names that start with `word`, for autocomplete.
    pub(crate) fn completions(&self, word: &str) -> Vec<String> {
        if word.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<String> = jeralab_engine::mlang::builtins::all_names()
            .into_iter()
            .map(ToString::to_string)
            .chain(self.interp.vars.keys().cloned())
            .filter(|n| n.len() > word.len() && n.starts_with(word))
            .collect();
        out.sort();
        out.dedup();
        out.truncate(8);
        out
    }

    pub(crate) fn command_window(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        let mono = egui::TextStyle::Monospace;
        let touch_row = self.touch;
        // Autocomplete: names that match what is being typed; tap one to finish the word.
        let word = self.prompt_word().to_string();
        let sugg = if self.typing == Typing::Prompt { self.completions(&word) } else { Vec::new() };
        if !sugg.is_empty() {
            egui::Panel::bottom("prompt_sugg").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(6, 3))).show(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for name in &sugg {
                            if ui
                                .add(egui::Button::new(RichText::new(name).monospace().color(pal.accent)).fill(crate::theme::palette(false).panel))
                                .clicked()
                            {
                                let keep = self.input.len() - word.len();
                                self.input.truncate(keep);
                                self.input.push_str(name);
                                self.focus_prompt = true;
                            }
                        }
                    });
                },
            );
        }
        if touch_row {
            // On a touch screen: history and run buttons, as there are no arrow keys.
            egui::Panel::bottom("prompt_keys").frame(egui::Frame::new()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("⬆").clicked() {
                        self.history_step(-1);
                        self.focus_prompt = true;
                    }
                    if ui.button("⬇").clicked() {
                        self.history_step(1);
                        self.focus_prompt = true;
                    }
                    for snippet in ["(", ")", "[", "]", ";", ",", ":", ".", "'", "=", "+", "-", "*", "/", "^", "@", "%"] {
                        if ui.add(egui::Button::new(RichText::new(snippet).monospace()).min_size(egui::vec2(30.0, 0.0))).clicked() {
                            self.input.push_str(snippet);
                            self.focus_prompt = true;
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new("Intro").color(Color32::WHITE)).fill(pal.accent)).clicked()
                        && !self.input.trim().is_empty()
                    {
                        let line = std::mem::take(&mut self.input);
                        self.run_command(&line);
                        self.focus_prompt = true;
                    }
                });
            });
        }
        let mut submit = None;
        let out = egui::ScrollArea::vertical().id_salt("console").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for e in &self.console {
                let color = match e.kind {
                    EntryKind::Input => pal.prompt,
                    EntryKind::Output => pal.text,
                    EntryKind::Error => pal.error,
                };
                ui.add(
                    egui::Label::new(RichText::new(&e.text).text_style(mono.clone()).color(color))
                        .selectable(true)
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new(">>").text_style(mono.clone()).color(pal.prompt));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.input)
                        .id(egui::Id::unique("prompt"))
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .font(mono.clone())
                        .text_color(pal.text)
                        .lock_focus(true),
                );
                if self.focus_prompt {
                    resp.request_focus();
                    self.focus_prompt = false;
                }
                if resp.has_focus() {
                    self.typing = Typing::Prompt;
                    // The keyboard only stays up while the prompt is on screen.
                    if !ui.is_rect_visible(resp.rect) {
                        resp.scroll_to_me(Some(egui::Align::BOTTOM));
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        self.history_step(-1);
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        self.history_step(1);
                    }
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = Some(std::mem::take(&mut self.input));
                }
            });
        });
        // A tap on the empty part of the window puts the cursor at the prompt.
        let bg = ui.interact(out.inner_rect, ui.scope_id().with("console_bg"), egui::Sense::click());
        if bg.clicked() {
            self.focus_prompt = true;
        }
        if let Some(line) = submit {
            if !line.trim().is_empty() {
                self.run_command(&line);
            } else {
                self.log(EntryKind::Input, ">>");
            }
            self.focus_prompt = true;
        }
    }

    pub(crate) fn history_step(&mut self, dir: i32) {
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

    /// Name, value and class of every variable, as a table.
    fn workspace_panel(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        if self.interp.vars.is_empty() {
            ui.label(
                RichText::new("Sin variables. Las que crees en la ventana de comandos o con un script aparecen aquí.").small().color(pal.text_dim),
            );
            return;
        }
        let mut show: Option<String> = None;
        egui::Grid::new("workspace").striped(true).num_columns(3).spacing([12.0, 4.0]).show(ui, |ui| {
            for h in ["Nombre", "Valor", "Clase"] {
                ui.label(RichText::new(h).strong().small());
            }
            ui.end_row();
            for (k, v) in &self.interp.vars {
                let (r, c) = v.dims();
                let value = match v {
                    Value::Num(m) if m.is_scalar() => jeralab_engine::mlang::display::scalar(m.data[0], false),
                    Value::Cplx(m) if m.is_scalar() => jeralab_engine::mlang::display::complex_scalar(m.data[0], false),
                    Value::Str(s) => format!("'{}'", s.chars().take(18).collect::<String>()),
                    Value::Sym(s) => s.to_string().chars().take(20).collect(),
                    _ => format!("{r}x{c}"),
                };
                let class = match v {
                    Value::Num(m) if m.logical => "logical",
                    Value::Cplx(_) => "double (complex)",
                    other => other.type_name(),
                };
                if ui.add(egui::Label::new(RichText::new(k).monospace().color(pal.accent)).sense(egui::Sense::click())).clicked() {
                    show = Some(k.clone());
                }
                ui.label(RichText::new(value).monospace());
                ui.label(RichText::new(class).small().color(pal.text_dim));
                ui.end_row();
            }
        });
        if let Some(name) = show {
            // As typing the name at the prompt.
            self.run_command(&name);
            self.page = Page::Commands;
        }
    }

    /// Scripts and models in the app's folder; a tap opens one.
    fn folder_panel(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        let mut open: Option<(Folder, String)> = None;
        let scripts = self.store.list(Folder::Scripts);
        let models = self.store.list(Folder::Diagrams);
        let exports = self.store.list(Folder::Exports);
        // On the web there is no device folder to copy to or from; «Abrir»/«Guardar» handle
        // single files through the browser instead, so these folder-wide buttons are hidden.
        if self.platform.has_downloads() && !self.platform.can_pick_file() {
            ui.horizontal_wrapped(|ui| {
                if icons::wide(ui, Icon::Save, "Exportar a Descargas", false)
                    .on_hover_text("Copia tus archivos a Descargas/JeraMath, visible en el gestor de archivos")
                    .clicked()
                {
                    self.export_downloads();
                }
                if icons::wide(ui, Icon::Open, "Traer de Descargas", false)
                    .on_hover_text("Trae a la app los archivos que haya en Descargas/JeraMath")
                    .clicked()
                {
                    self.import_downloads();
                }
            });
            ui.add_space(4.0);
        }
        if scripts.is_empty() && models.is_empty() && exports.is_empty() {
            ui.label(RichText::new("La carpeta está vacía. Guarda un script o un modelo y aparecerá aquí.").small().color(pal.text_dim));
        }
        for n in &scripts {
            if icons::row(ui, Icon::ScriptFile, &format!("{n}.m"), true).on_hover_text("Abrir en el editor").clicked() {
                open = Some((Folder::Scripts, n.clone()));
            }
        }
        for n in &models {
            if icons::row(ui, Icon::ModelFile, &format!("{n}.{}", Folder::Diagrams.extension()), true).on_hover_text("Abrir el modelo").clicked() {
                open = Some((Folder::Diagrams, n.clone()));
            }
        }
        for n in &exports {
            icons::row(ui, Icon::DataFile, &format!("{n}.csv"), false);
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if icons::wide(ui, Icon::NewScript, "Nuevo script", false).clicked() {
                self.script.clear();
                self.script_name = "sin_titulo".into();
                self.page = Page::Editor;
                self.top_tab = TopTab::Editor;
            }
            if icons::wide(ui, Icon::NewModel, "Nuevo modelo", false).clicked() {
                self.dialog = Some(Dialog::ConfirmNewModel);
            }
        });
        if let Some((f, n)) = open {
            self.open_file(f, &n);
        }
    }

    /// Past commands; a tap puts one back at the prompt.
    fn history_panel(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        if self.history.is_empty() {
            ui.label(RichText::new("Los comandos que escribas quedan aquí.").small().color(pal.text_dim));
            return;
        }
        let mut pick = None;
        egui::ScrollArea::vertical()
            .id_salt("hist")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .max_height(if self.page == Page::Workspace { 260.0 } else { f32::INFINITY })
            .show(ui, |ui| {
                for (k, h) in self.history.iter().enumerate() {
                    let label = egui::Label::new(RichText::new(h).monospace().size(13.0)).sense(egui::Sense::click()).truncate();
                    if ui.add(label).clicked() {
                        pick = Some(k);
                    }
                }
            });
        if let Some(k) = pick {
            self.input = self.history[k].clone();
            self.focus_prompt = true;
            self.page = Page::Commands;
        }
    }
}

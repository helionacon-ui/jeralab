//! JeraLab for Android phones and tablets (Galaxy A54, Galaxy Tab S9 FE…), with a desktop
//! preview of the same UI.
//!
//! The desktop is laid out as numerical-computing environments are: a **command window** with a
//! `>>` prompt, the **workspace** and the **current folder** beside it, the **command history**,
//! an **editor** for scripts, a **model** editor for block diagrams, and **figures** and
//! **scopes** in windows of their own. On a phone the same parts are pages, one at a time.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo))]

pub mod canvas;
mod desktop;
mod editor;
mod examples;
pub mod files;
mod icons;
mod model;
pub mod plot;
mod plots;
mod reference;
pub mod theme;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Id, RichText, Vec2};
use jeralab_engine::diagram::{self, Diagram};
use jeralab_engine::mlang::Interp;
use jeralab_engine::sim::{self, SimResult};
use serde::{Deserialize, Serialize};

use canvas::Canvas;
use files::{Folder, Store};
use plots::{PlotId, PlotSettings};

pub const APP_ID: &str = "JeraMath";
/// The manual, bundled so «Guardar manual (PDF)» can drop it in the files folder.
pub const MANUAL_PDF: &[u8] = include_bytes!("../../../docs/manual/JeraMath - Manual de uso.pdf");
/// Shown in Ayuda so it's clear which build is installed. Set at build time by packaging; without
/// it (a local run) it reads "local".
pub const BUILD: &str = match option_env!("JERALAB_BUILD") {
    Some(b) => b,
    None => "local",
};
const SAVE_KEY: &str = "jeralab";

/// What the shell can ask of the platform: on Android the activity, on the desktop nothing.
pub trait Platform {
    /// The window's content rect in pixels (left, top, right, bottom): the part the system bars
    /// and the on-screen keyboard leave.
    fn content_rect(&self) -> Option<[i32; 4]> {
        None
    }
    fn soft_keyboard(&self, _show: bool) {}

    /// Whether this platform can copy files to and from the public Downloads folder. Off by
    /// default; Android turns it on.
    fn has_downloads(&self) -> bool {
        false
    }
    /// Copies `bytes` into the device's Download/JeraMath as `name` (with its extension), so the
    /// file shows up in any file manager. Returns a short description of where it went.
    fn export_to_downloads(&self, _name: &str, _bytes: &[u8]) -> Result<String, String> {
        Err("no disponible".into())
    }
    /// The names (with extension) of the files in Download/JeraMath, to bring into the app.
    fn list_downloads(&self) -> Vec<String> {
        Vec::new()
    }
    /// Reads a file's bytes from Download/JeraMath.
    fn read_download(&self, _name: &str) -> Result<Vec<u8>, String> {
        Err("no disponible".into())
    }
    /// A file just handed to the app via «Abrir con»/«Compartir», or picked with `pick_file`.
    fn take_opened_file(&self) -> Option<(String, Vec<u8>)> {
        None
    }

    /// Whether this platform can open a file chooser to bring a file in from the device. The web
    /// build can (the browser's file picker); Android uses «Abrir con» and leaves this off.
    fn can_pick_file(&self) -> bool {
        false
    }
    /// Opens the device's file chooser. The chosen file arrives later via `take_opened_file`.
    fn pick_file(&self) {}

    /// Whether the open scripts, the model and the command history come back the next time the
    /// app opens. On the web they do not: only what the user saves (downloads) is kept.
    fn keeps_session(&self) -> bool {
        true
    }
    /// Told whenever there start or stop being changes not saved, so the web page can ask before
    /// it is closed.
    fn set_unsaved(&self, _unsaved: bool) {}
}

pub struct NoPlatform;
impl Platform for NoPlatform {}

/// The pages of the phone layout (on a tablet most are panels shown together).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub(crate) enum Page {
    #[default]
    Commands,
    Editor,
    Model,
    Workspace,
    Files,
    Plots,
}

/// What the upper centre of the tablet layout shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub(crate) enum TopTab {
    /// Only the command window.
    #[default]
    None,
    Editor,
    Model,
}

/// The text the user last typed in: with the keyboard up, that part gets the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typing {
    Prompt,
    Editor,
}

/// The tab of the ribbon that is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Ribbon {
    #[default]
    Home,
    Plots,
    Model,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum EntryKind {
    Input,
    Output,
    Error,
}

pub(crate) struct Entry {
    pub kind: EntryKind,
    pub text: String,
}

pub(crate) enum Dialog {
    Open(Folder),
    SaveAs {
        folder: Folder,
        name: String,
    },
    ConfirmNewModel,
    Help,
    Settings,
    /// The signal inspector: a table of every block's output after a simulation.
    Inspector,
    /// Quick insert: type to filter, Enter adds the top block to the canvas.
    QuickInsert {
        query: String,
    },
    /// The full command reference, inside the app: the current search text.
    Reference {
        query: String,
    },
    /// Help by example: the chosen subject and example.
    Examples {
        subject: usize,
        example: usize,
    },
    /// A script asked for a value with `input`: the code waits for it to run again.
    Input {
        prompt: String,
        answer: String,
        pending: Pending,
        fresh: bool,
    },
}

/// A run that stopped at an `input`: what to run again, from what workspace, with which answers.
pub(crate) struct Pending {
    src: String,
    script: bool,
    answers: Vec<String>,
    vars: std::collections::BTreeMap<String, jeralab_engine::mlang::Value>,
}

/// A captured figure PNG waiting to be handled on the next frame: `Ok((base name, bytes))` or an
/// error. Filled by the screenshot callback, which runs off the main thread.
pub(crate) type PngOut = Arc<Mutex<Option<Result<(String, Vec<u8>), String>>>>;

/// A run queued to start on the next frame, so the status bar can paint «Cargando… <nombre>»
/// before the (blocking) execution freezes the frame. `label` is the script or command shown
/// while it runs; `done_msg` is the status to set when it finishes without error.
pub(crate) struct ArmedRun {
    src: String,
    script: bool,
    done_msg: Option<String>,
}

/// One open script in the editor: its name (without the .m) and its text.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct ScriptDoc {
    pub(crate) name: String,
    pub(crate) text: String,
}

/// What is kept between launches (besides files the user saved).
#[derive(Serialize, Deserialize, Default)]
struct Saved {
    diagram: Option<String>,
    script: String,
    script_name: String,
    #[serde(default)]
    tabs: Vec<ScriptDoc>,
    #[serde(default)]
    current: usize,
    history: Vec<String>,
    #[serde(default)]
    page: Page,
    #[serde(default)]
    top_tab: TopTab,
    #[serde(default)]
    dark: bool,
    #[serde(default)]
    theme: String,
}

const WELCOME_SCRIPT: &str = "% Script de ejemplo: pulsa «Ejecutar» (o F5).
s = tf('s');
G = 10/(s^2 + 2*s + 10)          % planta continua
T = 0.1;
Gd = c2d(G, T, 'zoh')            % discretizada con retenedor de orden cero
S = stepinfo(G);
fprintf('Sobreoscilacion: %.1f %%, establecimiento: %.2f s\\n', S.Overshoot, S.SettlingTime);
figure; step(G, Gd); legend('continua', 'discreta');
figure; bode(G);
figure; rlocus(G/s); sgrid;
";

pub struct App {
    pub(crate) interp: Interp,
    // Command window.
    pub(crate) console: Vec<Entry>,
    pub(crate) input: String,
    pub(crate) history: Vec<String>,
    pub(crate) hist_pos: Option<usize>,
    pub(crate) focus_prompt: bool,
    // Editor.
    pub(crate) script: String,
    pub(crate) script_name: String,
    /// Every open script. tabs[current] mirrors `script`/`script_name` (kept in step on switch).
    pub(crate) tabs: Vec<ScriptDoc>,
    pub(crate) current: usize,
    /// The character range selected in the editor, for comment/uncomment.
    pub(crate) editor_sel: Option<(usize, usize)>,
    // Model.
    pub(crate) diagram: Diagram,
    pub(crate) canvas: Canvas,
    pub(crate) selected: Option<u32>,
    pub(crate) sim: Option<SimResult>,
    /// The model as it was when `sim` was computed, to know when a scope is out of date.
    pub(crate) sim_of: Option<String>,
    pub(crate) error_block: Option<u32>,
    pub(crate) block_dialog: Option<u32>,
    /// Undo/redo for the model editor: the committed state and the two stacks.
    pub(crate) undo_base: Diagram,
    pub(crate) undo_stack: Vec<Diagram>,
    pub(crate) redo_stack: Vec<Diagram>,
    pub(crate) library_open: bool,
    pub(crate) library_query: String,
    pub(crate) canvas_rect: egui::Rect,
    pub(crate) preview: Option<model::Preview>,
    // Figures and scopes.
    pub(crate) open_plots: Vec<PlotId>,
    pub(crate) plot_settings: HashMap<PlotId, PlotSettings>,
    pub(crate) plot_mode: HashMap<PlotId, crate::plot::PlotMode>,
    pub(crate) active_plot: Option<PlotId>,
    pub(crate) settings_shown: Option<PlotId>,
    fig_marks: Vec<u64>,
    /// Text being typed into a figure's edit boxes, by control id.
    pub(crate) fig_edit_bufs: HashMap<usize, String>,
    /// Animation state of a figure that has frames: (current frame, playing, frame count).
    pub(crate) anim: HashMap<PlotId, (usize, bool, usize)>,
    /// A captured figure PNG (base name, bytes), set by the screenshot callback and handled on the
    /// next frame: downloaded on the web, saved to «exportados» on desktop/Android.
    pub(crate) png_out: PngOut,
    /// A figure the user asked to save as PNG, handled after it is drawn.
    pub(crate) save_plot_png: Option<PlotId>,
    /// What the user typed in the Ayuda command search.
    pub(crate) help_query: String,
    // Layout.
    pub(crate) page: Page,
    pub(crate) top_tab: TopTab,
    pub(crate) ribbon: Ribbon,
    /// The on-screen keyboard is up: only what is being typed in is shown, so it stays in view.
    pub(crate) compact: bool,
    /// Where the user last typed.
    pub(crate) typing: Typing,
    pub(crate) status: Option<(String, bool)>,
    /// A run waiting to start, and whether its «Cargando…» frame has been painted yet.
    pub(crate) pending_run: Option<ArmedRun>,
    pub(crate) run_ready: bool,
    pub(crate) store: Store,
    pub(crate) dialog: Option<Dialog>,
    platform: Box<dyn Platform>,
    keyboard_shown: bool,
    styled_for: Option<(bool, bool)>,
    pub(crate) touch: bool,
    /// What each script (by name) and the model were when last opened or saved.
    clean_scripts: HashMap<String, String>,
    clean_model: Diagram,
    unsaved: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>, data_dir: PathBuf) -> Self {
        Self::with_store(cc, platform, Store::new(data_dir))
    }

    pub fn with_store(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>, store: Store) -> Self {
        let data_dir = store.root.clone();
        let mut saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, SAVE_KEY)).unwrap_or_default();
        if !platform.keeps_session() {
            // A fresh start every time: only the look is remembered.
            saved = Saved { dark: saved.dark, theme: saved.theme, ..Default::default() };
        }
        let diagram = saved
            .diagram
            .as_deref()
            .and_then(|j| Diagram::from_json(j).ok())
            .unwrap_or_else(|| diagram::examples().into_iter().nth(1).unwrap_or_default());
        let mut interp = Interp::new();
        // `save`, `load` and `csvread` work in the app's folder.
        interp.data_dir = Some(data_dir.clone());
        // Restore every open script, or start from the single saved one / the welcome script.
        let (script, script_name, tabs, current) = if !saved.tabs.is_empty() {
            let cur = saved.current.min(saved.tabs.len() - 1);
            let d = saved.tabs[cur].clone();
            (d.text, d.name, saved.tabs.clone(), cur)
        } else {
            let s = if saved.script.is_empty() { WELCOME_SCRIPT.to_string() } else { saved.script.clone() };
            let n = if saved.script_name.is_empty() { "ejemplo".to_string() } else { saved.script_name.clone() };
            (s.clone(), n.clone(), vec![ScriptDoc { name: n, text: s }], 0)
        };
        let mut app = Self {
            interp,
            console: Vec::new(),
            input: String::new(),
            history: saved.history,
            hist_pos: None,
            focus_prompt: false,
            script,
            script_name,
            tabs,
            current,
            editor_sel: None,
            diagram,
            canvas: Canvas::default(),
            selected: None,
            sim: None,
            sim_of: None,
            error_block: None,
            block_dialog: None,
            undo_base: Diagram::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            library_open: false,
            library_query: String::new(),
            canvas_rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 500.0)),
            preview: None,
            open_plots: Vec::new(),
            plot_settings: HashMap::new(),
            plot_mode: HashMap::new(),
            active_plot: None,
            settings_shown: None,
            fig_marks: Vec::new(),
            fig_edit_bufs: HashMap::new(),
            anim: HashMap::new(),
            png_out: Arc::new(Mutex::new(None)),
            save_plot_png: None,
            help_query: String::new(),
            page: saved.page,
            top_tab: saved.top_tab,
            ribbon: Ribbon::Home,
            compact: false,
            typing: Typing::Prompt,
            status: None,
            pending_run: None,
            run_ready: false,
            store,
            dialog: None,
            platform,
            keyboard_shown: false,
            styled_for: None,
            touch: cfg!(target_os = "android"),
            clean_scripts: HashMap::new(),
            clean_model: Diagram::default(),
            unsaved: false,
        };
        if saved.theme.is_empty() {
            theme::set_dark(saved.dark);
        } else {
            theme::set_theme_key(&saved.theme);
        }
        app.run_startup_env();
        app.undo_base = app.diagram.clone();
        app.clean_model = app.diagram.clone();
        if !app.platform.keeps_session() {
            app.say("En la web no se guarda nada solo: «Guardar» descarga el script o el modelo, y «Abrir» lo vuelve a cargar.", false);
        }
        app
    }

    /// Whether some open script or the model has changes not saved, and tells the platform when
    /// that changes. A script or model seen for the first time (just opened) counts as saved.
    fn track_unsaved(&mut self) {
        let mut unsaved = false;
        for (i, tab) in self.tabs.iter().enumerate() {
            let text = if i == self.current { &self.script } else { &tab.text };
            let name = if i == self.current { &self.script_name } else { &tab.name };
            let clean = self.clean_scripts.entry(name.clone()).or_insert_with(|| text.clone());
            unsaved |= clean != text;
        }
        if self.clean_model.name != self.diagram.name {
            self.clean_model = self.diagram.clone();
        }
        unsaved |= !Self::same_model(&self.diagram, &self.clean_model);
        if unsaved != self.unsaved {
            self.unsaved = unsaved;
            self.platform.set_unsaved(unsaved);
        }
    }

    /// The current script as it is now counts as saved.
    fn mark_script_saved(&mut self) {
        self.clean_scripts.insert(self.script_name.clone(), self.script.clone());
    }

    /// Desktop preview only: if JERALAB_RUN names a script file, run it at start (answering its
    /// questions from JERALAB_INPUTS, comma-separated) so a figure can be inspected.
    #[cfg(not(target_os = "android"))]
    fn run_startup_env(&mut self) {
        if let Ok(path) = std::env::var("JERALAB_RUN")
            && let Ok(src) = std::fs::read_to_string(&path)
        {
            if let Ok(inputs) = std::env::var("JERALAB_INPUTS") {
                self.interp.input_answers = inputs.split(',').map(|s| s.trim().to_string()).collect();
            }
            self.script = src;
            self.run_editor();
            self.page = Page::Commands;
        }
    }
    #[cfg(target_os = "android")]
    fn run_startup_env(&mut self) {}

    /// Hands the bundled manual PDF to the user: a browser download on the web, or a file in the
    /// app's folder on Android and the desktop.
    pub(crate) fn save_manual(&mut self) {
        if self.platform.can_pick_file() {
            match self.platform.export_to_downloads("JeraMath - Manual de uso.pdf", MANUAL_PDF) {
                Ok(_) => self.say("Manual descargado: JeraMath - Manual de uso.pdf", false),
                Err(e) => self.say(format!("No se pudo descargar el manual: {e}"), true),
            }
            return;
        }
        match self.store.write_bytes("JeraMath - Manual de uso", "pdf", MANUAL_PDF) {
            Ok(p) => {
                let shown = self.store.display(&p);
                self.say(format!("Manual guardado: {shown} (ábrelo con tu lector de PDF)"), false);
            }
            Err(e) => self.say(format!("No se pudo guardar el manual: {e}"), true),
        }
    }

    /// Copies every saved file to the device's Download/JeraMath, where any file manager can see it.
    pub(crate) fn export_downloads(&mut self) {
        let files = self.store.all_files();
        if files.is_empty() {
            self.say("No hay archivos que exportar todavía.", false);
            return;
        }
        let (mut ok, mut err) = (0usize, None);
        for (name, bytes) in files {
            match self.platform.export_to_downloads(&name, &bytes) {
                Ok(_) => ok += 1,
                Err(e) => err = Some(e),
            }
        }
        match err {
            None => self.say(format!("{ok} archivo(s) copiados a Descargas/JeraMath (visible en el gestor de archivos)."), false),
            Some(e) => self.say(format!("Copiados {ok}. No se pudo copiar el resto: {e}"), true),
        }
    }

    /// Brings the files in Download/JeraMath into the app's folder, so they appear in «Carpeta actual».
    pub(crate) fn import_downloads(&mut self) {
        let names = self.platform.list_downloads();
        if names.is_empty() {
            self.say("No hay archivos en Descargas/JeraMath.", false);
            return;
        }
        let (mut ok, mut err) = (0usize, None);
        for name in names {
            match self.platform.read_download(&name).and_then(|b| self.store.import_file(&name, &b).map(|_| ())) {
                Ok(()) => ok += 1,
                Err(e) => err = Some(e),
            }
        }
        match err {
            None => self.say(format!("{ok} archivo(s) traídos de Descargas/JeraMath."), false),
            Some(e) => self.say(format!("Traídos {ok}. Con algún problema: {e}"), true),
        }
    }

    pub(crate) fn say(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some((text.into(), error));
    }

    pub(crate) fn log(&mut self, kind: EntryKind, text: impl Into<String>) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        self.console.push(Entry { kind, text: text.trim_end_matches('\n').to_string() });
        if self.console.len() > 3000 {
            self.console.drain(..1000);
        }
    }

    /// An engine error as the command window prints it: `error: …`, and where in a script.
    fn error_text(e: &str, script: bool) -> String {
        match e.strip_prefix("line ").and_then(|r| r.split_once(": ")) {
            Some((n, msg)) if n.chars().all(|c| c.is_ascii_digit()) => {
                if script {
                    format!("error: {msg}\nerror: near line {n}")
                } else {
                    format!("error: {msg}")
                }
            }
            _ => format!("error: {e}"),
        }
    }

    /// Runs script text in the workspace; its output and error go to the command window.
    pub(crate) fn run_code(&mut self, src: &str, script: bool) -> bool {
        let vars = self.interp.vars.clone().into_iter().collect();
        self.run_with(Pending { src: src.to_string(), script, answers: Vec::new(), vars })
    }

    /// Runs code with the answers given so far to its `input` calls. At an `input` with no
    /// answer yet the run is undone and the user is asked; the code then runs again from the
    /// start with that answer too.
    fn run_with(&mut self, pending: Pending) -> bool {
        let (src, script) = (pending.src.as_str(), pending.script);
        let console_len = self.console.len();
        self.interp.input_answers = pending.answers.iter().cloned().collect();
        let result = self.interp.run(src);
        if let Err(e) = &result
            && let Some(at) = e.find(jeralab_engine::mlang::interp::INPUT_MARK)
        {
            let prompt = e[at + jeralab_engine::mlang::interp::INPUT_MARK.len()..].to_string();
            self.interp.take_output();
            self.console.truncate(console_len);
            self.interp.vars = pending.vars.clone().into_iter().collect();
            self.dialog = Some(Dialog::Input { prompt, answer: String::new(), pending, fresh: true });
            return false;
        }
        if std::mem::take(&mut self.interp.show_examples) {
            self.dialog = Some(Dialog::Examples { subject: 0, example: 0 });
        }
        if let Some(name) = self.interp.open_request.take() {
            self.open_model_by_name(&name);
        }
        if self.interp.clear_screen {
            self.console.clear();
            self.interp.clear_screen = false;
        }
        let out = self.interp.take_output();
        self.log(EntryKind::Output, out);
        let ok = match result {
            Ok(()) => true,
            Err(e) => {
                let text = Self::error_text(&e, script);
                self.say(text.lines().next().unwrap_or("error").to_string(), true);
                self.log(EntryKind::Error, text);
                false
            }
        };
        self.notice_figures();
        ok
    }

    /// Runs an example as if each of its commands were typed at the prompt.
    fn run_example(&mut self, subject: usize, example: usize) {
        let Some(e) = examples::SUBJECTS.get(subject).and_then(|s| s.examples.get(example)) else { return };
        self.page = Page::Commands;
        self.log(EntryKind::Output, format!("% {}", e.title));
        for (cmd, _) in e.lines {
            self.log(EntryKind::Input, format!(">> {cmd}"));
            if !self.run_code(cmd, false) {
                break;
            }
        }
        self.focus_prompt = true;
    }

    /// Shows a model `open_system` asked for: a saved one, or an example.
    fn open_model_by_name(&mut self, name: &str) {
        if self.store.list(Folder::Diagrams).iter().any(|n| n == name) {
            self.open_file(Folder::Diagrams, name);
        } else if let Some(d) = diagram::examples().into_iter().find(|d| d.name == name) {
            self.diagram = d;
            self.after_new_model();
        }
    }

    /// A line typed at the prompt.
    pub(crate) fn run_command(&mut self, line: &str) {
        self.log(EntryKind::Input, format!(">> {line}"));
        if self.history.last().map(String::as_str) != Some(line) {
            self.history.push(line.to_string());
            if self.history.len() > 500 {
                self.history.remove(0);
            }
        }
        self.hist_pos = None;
        // A script's name runs it, as on the desktop.
        let word = line.trim().trim_end_matches(';');
        if !self.interp.vars.contains_key(word) && self.store.list(Folder::Scripts).iter().any(|n| n == word) {
            match self.store.read(Folder::Scripts, word) {
                Ok(text) => {
                    self.arm_run(text, true, format!("{word}.m"), Some(format!("{word}.m ejecutado")));
                }
                Err(e) => self.log(EntryKind::Error, format!("error: {e}")),
            }
            return;
        }
        self.arm_run(line.to_string(), false, line.to_string(), None);
    }

    /// Runs the script in the editor, as pressing Run does: its name appears at the prompt.
    /// Write the live editor buffer back into its tab, so the tab list is up to date.
    pub(crate) fn sync_current(&mut self) {
        if let Some(d) = self.tabs.get_mut(self.current) {
            d.name = self.script_name.clone();
            d.text = self.script.clone();
        }
    }

    /// Show tab `i`, saving the current one first.
    pub(crate) fn switch_tab(&mut self, i: usize) {
        if i == self.current || i >= self.tabs.len() {
            return;
        }
        self.sync_current();
        self.current = i;
        self.script = self.tabs[i].text.clone();
        self.script_name = self.tabs[i].name.clone();
        self.editor_sel = None;
        self.page = Page::Editor;
        self.top_tab = TopTab::Editor;
    }

    /// Open a new empty script in its own tab.
    pub(crate) fn new_tab(&mut self) {
        self.sync_current();
        self.tabs.push(ScriptDoc { name: "sin_titulo".into(), text: String::new() });
        self.current = self.tabs.len() - 1;
        self.script.clear();
        self.script_name = "sin_titulo".into();
        self.editor_sel = None;
        self.page = Page::Editor;
        self.top_tab = TopTab::Editor;
    }

    /// Put a loaded script in a tab: reuse the current one if it is an empty scratch, else a new tab.
    pub(crate) fn load_script(&mut self, name: &str, text: String) {
        let scratch = self.script.trim().is_empty();
        if !scratch {
            self.new_tab();
        }
        self.script = text;
        self.script_name = files::clean_name(name);
        self.editor_sel = None;
        self.sync_current();
        self.page = Page::Editor;
        self.top_tab = TopTab::Editor;
    }

    /// Close tab `i`. The last tab left becomes a fresh empty script.
    pub(crate) fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            self.tabs[0] = ScriptDoc { name: "sin_titulo".into(), text: String::new() };
            self.current = 0;
            self.script.clear();
            self.script_name = "sin_titulo".into();
            self.editor_sel = None;
            return;
        }
        self.sync_current();
        self.tabs.remove(i);
        if self.current > i || self.current >= self.tabs.len() {
            self.current = self.current.saturating_sub(1);
        }
        self.script = self.tabs[self.current].text.clone();
        self.script_name = self.tabs[self.current].name.clone();
        self.editor_sel = None;
    }

    /// Queues a run to start next frame, showing «Cargando… <label>» in the status bar meanwhile.
    /// The actual (blocking) execution happens in `logic` once that frame has painted.
    pub(crate) fn arm_run(&mut self, src: String, script: bool, label: String, done_msg: Option<String>) {
        self.say(format!("Cargando… {label}"), false);
        self.pending_run = Some(ArmedRun { src, script, done_msg });
        self.run_ready = false;
    }

    pub(crate) fn run_editor(&mut self) {
        let src = self.script.clone();
        let name = self.script_name.clone();
        self.log(EntryKind::Input, format!(">> {name}"));
        self.arm_run(src, true, format!("{name}.m"), Some(format!("{name}.m ejecutado")));
    }

    /// Opens the script a deep-link slug names (see `examples::resolve`): loads it into the editor
    /// and runs it, as if the user had opened it from Ayuda ▸ Ejemplos and pressed Run. Used by the
    /// web build from the page URL, so a guide can link straight to its matching script. Returns
    /// whether the slug matched a script.
    pub fn open_example_slug(&mut self, slug: &str) -> bool {
        let Some((name, src)) = examples::resolve(slug) else { return false };
        self.load_script(&name, src);
        self.page = Page::Commands;
        self.run_editor();
        self.focus_prompt = true;
        true
    }

    /// Runs only the section around the cursor, like MATLAB's «Run Section»: a section runs from a
    /// line that starts with `%%` up to (but not including) the next such line.
    pub(crate) fn run_section(&mut self) {
        let lines: Vec<&str> = self.script.split('\n').collect();
        if lines.is_empty() {
            return;
        }
        // The caret's line, from the character offset of the selection (or the end of the script).
        let caret = self.editor_sel.map(|(a, b)| a.max(b)).unwrap_or_else(|| self.script.chars().count());
        let mut acc = 0usize;
        let mut cl = 0usize;
        for (idx, l) in lines.iter().enumerate() {
            let next = acc + l.chars().count() + 1;
            if caret < next {
                cl = idx;
                break;
            }
            acc = next;
            cl = idx;
        }
        let is_sec = |l: &str| l.trim_start().starts_with("%%");
        let mut a = cl;
        while a > 0 && !is_sec(lines[a]) {
            a -= 1;
        }
        let mut b = a + 1;
        while b < lines.len() && !is_sec(lines[b]) {
            b += 1;
        }
        let section = lines[a..b].join("\n");
        if section.trim().is_empty() {
            self.say("La sección está vacía.", false);
            return;
        }
        let title = lines[a].trim_start().strip_prefix("%%").map(|t| t.trim()).filter(|t| !t.is_empty());
        let label = match title {
            Some(t) => format!("sección: {t}"),
            None => "sección".to_string(),
        };
        self.log(EntryKind::Input, format!(">> {label}"));
        let done = format!("{label} ejecutada");
        self.arm_run(section, true, label, Some(done));
    }

    /// Opens the windows of figures that are new or have changed since the last look.
    fn notice_figures(&mut self) {
        let marks: Vec<u64> = self
            .interp
            .figures
            .iter()
            .map(|f| {
                let mut h = (f.rows * 31 + f.cols) as u64;
                for (p, a) in &f.axes {
                    h = h.wrapping_mul(1_000_003).wrapping_add(*p as u64 + a.title.len() as u64 * 7 + a.xlabel.len() as u64 * 13 + a.grid as u64);
                    for s in &a.series {
                        h = h.wrapping_mul(1_000_003).wrapping_add(s.x.len() as u64);
                        if let (Some(a0), Some(b0)) = (s.y.first(), s.y.last()) {
                            h = h.wrapping_add(a0.to_bits() ^ b0.to_bits().rotate_left(17));
                        }
                    }
                }
                h
            })
            .collect();
        let mut newest = None;
        for (k, m) in marks.iter().enumerate() {
            if self.fig_marks.get(k) != Some(m) {
                let id = PlotId::Figure(k);
                if !self.open_plots.contains(&id) {
                    self.open_plots.push(id);
                }
                newest = Some(id);
            }
        }
        self.open_plots.retain(|p| !matches!(p, PlotId::Figure(k) if *k >= marks.len()));
        self.fig_marks = marks;
        if let Some(id) = newest {
            self.active_plot = Some(id);
            self.say("Figura actualizada: está en «Gráficas»", false);
        }
    }

    /// Simulates the model. Returns whether it worked.
    pub(crate) fn simulate(&mut self) -> bool {
        match sim::simulate(&self.diagram, &mut self.interp) {
            Ok(res) => {
                self.error_block = None;
                let n = res.t.len();
                let scopes: Vec<u32> = res.scopes.iter().map(|s| s.block).collect();
                self.say(format!("Simulación terminada: {n} instantes, {} osciloscopio(s)", scopes.len()), false);
                self.sim = Some(res);
                self.sim_of = self.diagram.to_json().ok();
                // Scope windows that were open stay open and show the new run.
                self.open_plots.retain(|p| !matches!(p, PlotId::Scope(b) if !scopes.contains(b)));
                true
            }
            Err(e) => {
                self.error_block = e.block;
                self.selected = e.block.or(self.selected);
                self.log(EntryKind::Error, format!("error: {}", e.message));
                self.say(e.message, true);
                false
            }
        }
    }

    /// Shows a scope's window, simulating first if there is no run of the model as it is now.
    pub(crate) fn open_scope(&mut self, block: u32) {
        let stale = self.sim.is_none() || self.sim_of != self.diagram.to_json().ok();
        if stale && !self.simulate() {
            return;
        }
        let id = PlotId::Scope(block);
        if !self.open_plots.contains(&id) {
            self.open_plots.push(id);
        }
        self.active_plot = Some(id);
        self.page = Page::Plots;
        self.ribbon = Ribbon::Plots;
    }

    pub(crate) fn save_diagram(&mut self, name: &str) {
        self.diagram.name = files::clean_name(name);
        let text = match self.diagram.to_json() {
            Ok(t) => t,
            Err(e) => return self.say(e, true),
        };
        match self.store.write(Folder::Diagrams, &self.diagram.name, &text) {
            Ok(p) => {
                self.clean_model = self.diagram.clone();
                let shown = self.store.display(&p);
                self.say(format!("Guardado en {shown}"), false);
            }
            Err(e) => self.say(e, true),
        }
    }

    pub(crate) fn save_script(&mut self, name: &str) {
        self.script_name = files::clean_name(name);
        let text = self.script.clone();
        match self.store.write(Folder::Scripts, &self.script_name, &text) {
            Ok(p) => {
                self.mark_script_saved();
                let shown = self.store.display(&p);
                self.say(format!("Guardado en {shown}"), false);
            }
            Err(e) => self.say(e, true),
        }
    }

    /// Hands the current script to the device as a download (the web build has no folder to
    /// save into, so «Guardar» downloads the .m through the browser instead).
    pub(crate) fn download_script(&mut self) {
        let name = format!("{}.m", files::clean_name(&self.script_name));
        let bytes = self.script.clone().into_bytes();
        match self.platform.export_to_downloads(&name, &bytes) {
            Ok(_) => {
                self.mark_script_saved();
                self.say(format!("Descargado {name}"), false)
            }
            Err(e) => self.say(format!("No se pudo descargar: {e}"), true),
        }
    }

    /// Hands the current model to the device as a download (`.ocd.json`).
    pub(crate) fn download_diagram(&mut self) {
        let stem = files::clean_name(&self.diagram.name);
        let text = match self.diagram.to_json() {
            Ok(t) => t,
            Err(e) => return self.say(e, true),
        };
        let name = format!("{stem}.ocd.json");
        match self.platform.export_to_downloads(&name, text.as_bytes()) {
            Ok(_) => {
                self.clean_model = self.diagram.clone();
                self.say(format!("Descargado {name}"), false)
            }
            Err(e) => self.say(format!("No se pudo descargar: {e}"), true),
        }
    }

    pub(crate) fn export_csv(&mut self) {
        let Some(res) = &self.sim else {
            return self.say("Primero simula el modelo.", true);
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

    pub(crate) fn open_file(&mut self, folder: Folder, name: &str) {
        match self.store.read(folder, name) {
            Ok(text) => match folder {
                Folder::Diagrams => match Diagram::from_json(&text) {
                    Ok(d) => {
                        self.diagram = d;
                        self.diagram.name = name.to_string();
                        self.after_new_model();
                        self.say(format!("Abierto el modelo «{name}»"), false);
                    }
                    Err(e) => self.say(e, true),
                },
                Folder::Scripts => {
                    self.load_script(name, text);
                    self.say(format!("Abierto {name}.m"), false);
                }
                Folder::Exports => {}
            },
            Err(e) => self.say(e, true),
        }
    }

    pub(crate) fn after_new_model(&mut self) {
        self.selected = None;
        self.error_block = None;
        self.block_dialog = None;
        self.sim = None;
        self.sim_of = None;
        self.open_plots.retain(|p| !matches!(p, PlotId::Scope(_)));
        self.canvas = Canvas::default();
        self.page = Page::Model;
        self.top_tab = TopTab::Model;
        self.ribbon = Ribbon::Model;
        self.reset_undo();
    }

    /// The model is now a fresh starting point: forget the edit history.
    pub(crate) fn reset_undo(&mut self) {
        self.undo_base = self.diagram.clone();
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Two models are the same edit apart from block order (selecting reorders for z-order).
    fn same_model(a: &Diagram, b: &Diagram) -> bool {
        if a.name != b.name || a.blocks.len() != b.blocks.len() || a.links.len() != b.links.len() {
            return false;
        }
        let mut ab = a.blocks.clone();
        let mut bb = b.blocks.clone();
        ab.sort_by_key(|x| x.id);
        bb.sort_by_key(|x| x.id);
        let mut al = a.links.clone();
        let mut bl = b.links.clone();
        let key = |l: &jeralab_engine::diagram::Link| (l.from.block, l.from.port, l.to.block, l.to.port);
        al.sort_by_key(key);
        bl.sort_by_key(key);
        ab == bb && al == bl
    }

    /// Once per frame, after the editor has drawn: if the model changed and no gesture or
    /// parameter window is open, record the previous state so it can be undone.
    pub(crate) fn commit_model_edit(&mut self) {
        let busy = self.canvas.is_interacting() || self.block_dialog.is_some();
        if busy || Self::same_model(&self.diagram, &self.undo_base) {
            return;
        }
        self.undo_stack.push(self.undo_base.clone());
        if self.undo_stack.len() > 60 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.undo_base = self.diagram.clone();
    }

    pub(crate) fn undo_model(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.diagram.clone());
            self.diagram = prev;
            self.undo_base = self.diagram.clone();
            self.selected = None;
            self.block_dialog = None;
            self.sim = None;
            self.sim_of = None;
            self.say("Deshecho.", false);
        }
    }

    pub(crate) fn redo_model(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.diagram.clone());
            self.diagram = next;
            self.undo_base = self.diagram.clone();
            self.selected = None;
            self.block_dialog = None;
            self.sim = None;
            self.sim_of = None;
            self.say("Rehecho.", false);
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.take() else { return };
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        // The answer to an `input`: Some(Some(text)) accepted, Some(None) cancelled.
        let mut input_done: Option<Option<String>> = None;
        let mut input_text: Option<String> = None;
        // An example to run (true) or to put in the editor (false).
        let mut example_action: Option<(usize, usize, bool)> = None;
        let mut swap = false;
        let modal = egui::Modal::new(Id::unique("dialog")).show(ctx, |ui| {
            ui.set_max_width(440.0);
            match &dialog {
                Dialog::Open(folder) => {
                    ui.heading(if *folder == Folder::Diagrams { "Abrir modelo" } else { "Abrir script" });
                    let names = self.store.list(*folder);
                    if names.is_empty() {
                        ui.label("No hay archivos guardados todavía.");
                        ui.label(RichText::new(format!("Carpeta: {}", self.store.root.display())).small().weak());
                    }
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for n in names {
                            if ui.add_sized([ui.available_width(), 36.0], egui::Button::new(format!("{n}.{}", folder.extension()))).clicked() {
                                self.open_file(*folder, &n);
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
                Dialog::ConfirmNewModel => {
                    ui.heading("¿Modelo nuevo?");
                    ui.label("Lo que no hayas guardado del modelo actual se perderá.");
                    ui.horizontal(|ui| {
                        if ui.button("Nuevo").clicked() {
                            self.diagram = Diagram::default();
                            self.after_new_model();
                            keep = false;
                        }
                        if ui.button("Cancelar").clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Input { prompt, answer, fresh, .. } => {
                    ui.heading("El script pide un dato");
                    ui.label(RichText::new(if prompt.is_empty() { "input:" } else { prompt.as_str() }).monospace());
                    let mut a = answer.clone();
                    let resp = ui.add(egui::TextEdit::singleline(&mut a).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
                    resp.request_focus();
                    ui.label(RichText::new("Escribe un número o una expresión, como 5 o [1 2 3].").small().weak());
                    // The Enter that ran the command is not an answer.
                    let enter = !*fresh && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if ui.button("Aceptar").clicked() || enter {
                            input_done = Some(Some(a.clone()));
                            keep = false;
                        }
                        if ui.button("Cancelar").clicked() {
                            input_done = Some(None);
                            keep = false;
                        }
                    });
                    input_text = Some(a);
                }
                Dialog::Examples { subject, example } => {
                    let w = 760.0_f32.min(ui.ctx().content_rect().width() - 36.0);
                    ui.set_min_width(w);
                    ui.set_max_width(w);
                    let (mut sj, mut ex) = (*subject, *example);
                    match examples::ui(ui, &mut sj, &mut ex) {
                        Some(examples::Action::Close) => keep = false,
                        Some(examples::Action::Run) => {
                            example_action = Some((sj, ex, true));
                            keep = false;
                        }
                        Some(examples::Action::Edit) => {
                            example_action = Some((sj, ex, false));
                            keep = false;
                        }
                        None => next = Some(Dialog::Examples { subject: sj, example: ex }),
                    }
                }
                Dialog::Settings => {
                    let pal = theme::palette(false);
                    ui.heading("Ajustes");
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Tema").strong());
                    ui.label(
                        egui::RichText::new("Toca uno para cambiar el aspecto de toda la app. Se recuerda entre sesiones.")
                            .small()
                            .color(pal.text_dim),
                    );
                    ui.add_space(6.0);
                    let cur = theme::current();
                    egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, false]).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for i in 0..theme::theme_count() {
                                let (bg, acc, tx) = theme::theme_preview(i);
                                let on = i == cur;
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(200.0, 40.0), egui::Sense::click());
                                let p = ui.painter_at(rect);
                                p.rect_filled(rect, 7.0, bg);
                                let edge = if on { acc } else { pal.header };
                                p.rect_stroke(rect, 7.0, egui::Stroke::new(if on { 2.0 } else { 1.0 }, edge), egui::StrokeKind::Inside);
                                // accent swatch on the left
                                let sw = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 8.0), egui::vec2(24.0, 24.0));
                                p.rect_filled(sw, 5.0, acc);
                                p.text(
                                    egui::pos2(sw.right() + 10.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    theme::theme_name(i),
                                    egui::FontId::proportional(13.0),
                                    tx,
                                );
                                if on {
                                    p.text(
                                        egui::pos2(rect.right() - 10.0, rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        "✓",
                                        egui::FontId::proportional(14.0),
                                        acc,
                                    );
                                }
                                if resp.clicked() {
                                    theme::set_theme(i);
                                }
                            }
                        });
                    });
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(6.0);
                    if ui.button("Cerrar").clicked() {
                        keep = false;
                    }
                }
                Dialog::Help => {
                    let pal = theme::palette(false);
                    ui.heading("Ayuda");
                    ui.label(egui::RichText::new(format!("JeraMath {} · build {}", env!("CARGO_PKG_VERSION"), BUILD)).small().color(pal.text_dim));
                    // Ask about a command, like MATLAB's help: type a name, see how it is used.
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Pregunta por un comando (como «help» en MATLAB):").strong());
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.help_query)
                            .hint_text("p. ej. step, bode, mstraj, jacobian")
                            .desired_width(f32::INFINITY),
                    );
                    if r.changed() {
                        self.help_query = self.help_query.trim().to_string();
                    }
                    let word = self.help_query.clone();
                    if !word.is_empty() {
                        // Matching names to pick from.
                        let sugg = self.completions(&word);
                        if !sugg.is_empty() && !jeralab_engine::mlang::builtins::all_names().contains(&word.as_str()) {
                            ui.horizontal_wrapped(|ui| {
                                for n in &sugg {
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new(n).monospace().color(pal.accent))
                                                .fill(crate::theme::palette(false).panel),
                                        )
                                        .clicked()
                                    {
                                        self.help_query = n.clone();
                                    }
                                }
                            });
                        }
                        let text = jeralab_engine::mlang::builtins_x::help_text(&self.interp, &self.help_query);
                        egui::Frame::new()
                            .fill(crate::theme::palette(false).panel)
                            .stroke(egui::Stroke::new(1.0, pal.header))
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(egui::RichText::new(text).monospace().color(pal.text))
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .selectable(true),
                                );
                            });
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Todos los comandos y cómo se usan:").strong());
                    ui.horizontal(|ui| {
                        if ui.button("📖  Ver en la app").on_hover_text("Lista de todos los comandos, bloques y límites, con buscador").clicked() {
                            next = Some(Dialog::Reference { query: String::new() });
                            swap = true;
                        }
                        let on_web = self.platform.can_pick_file();
                        let (label, hint) = if on_web {
                            ("📄  Descargar manual (PDF)", "Lo descarga a tu carpeta de descargas")
                        } else {
                            ("📄  Guardar manual (PDF)", "Lo guarda en «exportados» para abrirlo con tu lector de PDF")
                        };
                        if ui.button(label).on_hover_text(hint).clicked() {
                            self.save_manual();
                            keep = false;
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        ui.label(HELP);
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Ver ejemplos por asignatura").clicked() {
                            next = Some(Dialog::Examples { subject: 0, example: 0 });
                            swap = true;
                        }
                        if ui.button("Inspector de señales").on_hover_text("Tabla con la señal de cada bloque tras simular").clicked() {
                            next = Some(Dialog::Inspector);
                            swap = true;
                        }
                        if ui.button("Cerrar").clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Reference { query } => {
                    let pal = theme::palette(false);
                    ui.heading("Todos los comandos");
                    let mut q = query.clone();
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut q)
                            .hint_text("Buscar: nombre o palabra (p. ej. bode, discreto, trayectoria)")
                            .desired_width(f32::INFINITY),
                    );
                    if r.changed() {
                        q = q.trim_start().to_string();
                    }
                    let ql = q.to_lowercase();
                    let filtering = !ql.is_empty();
                    let hit = |a: &str, b: &str| !filtering || a.to_lowercase().contains(&ql) || b.to_lowercase().contains(&ql);
                    let mut shown = 0usize;
                    egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, false]).show(ui, |ui| {
                        // Comandos, por sección.
                        for (title, intro, rows) in reference::REFERENCE {
                            if !rows.iter().any(|r| hit(r.0, r.1)) {
                                continue;
                            }
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(*title).strong().color(pal.accent));
                            if !filtering && !intro.is_empty() {
                                ui.label(egui::RichText::new(*intro).small().color(pal.text_dim));
                            }
                            for r in rows.iter() {
                                if hit(r.0, r.1) {
                                    ui.label(egui::RichText::new(r.0).monospace().color(pal.text));
                                    ui.label(egui::RichText::new(r.1).small().color(pal.text_dim));
                                    shown += 1;
                                }
                            }
                        }
                        // Bloques del editor de modelos.
                        if reference::BLOCKS.iter().any(|b| hit(b.0, b.1) || hit(b.2, "")) {
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("BLOQUES DEL EDITOR DE MODELOS").strong().color(pal.accent));
                            let mut last_cat = "";
                            for b in reference::BLOCKS.iter() {
                                if !(hit(b.0, b.1) || hit(b.2, "")) {
                                    continue;
                                }
                                if b.0 != last_cat {
                                    ui.label(egui::RichText::new(b.0).small().color(pal.text_dim));
                                    last_cat = b.0;
                                }
                                ui.label(egui::RichText::new(format!("{}  —  {}", b.1, b.2)).color(pal.text));
                                shown += 1;
                            }
                        }
                        // Lo que no hay.
                        if reference::MISSING.iter().any(|m| hit(m.0, m.1)) {
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("LO QUE NO HAY (y la alternativa)").strong().color(pal.accent));
                            for m in reference::MISSING.iter() {
                                if hit(m.0, m.1) {
                                    ui.label(egui::RichText::new(m.0).monospace().color(pal.text));
                                    ui.label(egui::RichText::new(m.1).small().color(pal.text_dim));
                                    shown += 1;
                                }
                            }
                        }
                        if shown == 0 {
                            ui.label("Sin resultados. Prueba otra palabra.");
                        }
                    });
                    next = Some(Dialog::Reference { query: q });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Volver a Ayuda").clicked() {
                            next = Some(Dialog::Help);
                            swap = true;
                        }
                        if ui.button("Cerrar").clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Inspector => {
                    let pal = theme::palette(false);
                    ui.heading("Inspector de señales");
                    match &self.sim {
                        Some(res) if !res.traces.is_empty() => {
                            ui.label(egui::RichText::new("Salida de cada bloque tras la última simulación.").small().color(pal.text_dim));
                            egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, false]).show(ui, |ui| {
                                egui::Grid::new("inspector").striped(true).num_columns(5).spacing([12.0, 4.0]).show(ui, |ui| {
                                    for h in ["Bloque", "mín", "máx", "final", "señal"] {
                                        ui.label(egui::RichText::new(h).strong().small().color(pal.text_dim));
                                    }
                                    ui.end_row();
                                    for tr in &res.traces {
                                        let (mn, mx) = tr.values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
                                        let last = tr.values.last().copied().unwrap_or(0.0);
                                        let fmt = |v: f64| if v.is_finite() { format!("{v:.3}") } else { "—".to_string() };
                                        ui.label(egui::RichText::new(&tr.name).color(pal.text));
                                        ui.label(egui::RichText::new(fmt(mn)).monospace().size(12.0).color(pal.text));
                                        ui.label(egui::RichText::new(fmt(mx)).monospace().size(12.0).color(pal.text));
                                        ui.label(egui::RichText::new(fmt(last)).monospace().size(12.0).color(pal.text));
                                        let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 20.0), egui::Sense::hover());
                                        sparkline(&ui.painter_at(rect), rect, &tr.values, mn, mx, &pal);
                                        ui.end_row();
                                    }
                                });
                            });
                        }
                        _ => {
                            ui.label("Simula el modelo (pestaña MODELO → «Simular») para ver aquí la señal de cada bloque.");
                        }
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Volver a Ayuda").clicked() {
                            next = Some(Dialog::Help);
                            swap = true;
                        }
                        if ui.button("Cerrar").clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::QuickInsert { query } => {
                    let pal = theme::palette(false);
                    ui.heading("Añadir bloque");
                    let mut q = query.clone();
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut q)
                            .id(egui::Id::unique("quick_insert"))
                            .hint_text("Escribe un nombre y pulsa Intro…")
                            .desired_width(f32::INFINITY),
                    );
                    r.request_focus();
                    let folded = model::fold(q.trim());
                    let matches: Vec<diagram::Kind> =
                        diagram::Kind::ALL.into_iter().filter(|k| folded.is_empty() || model::matches_query(*k, &folded)).take(8).collect();
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let mut chosen = None;
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().max_height(260.0).auto_shrink([false, false]).show(ui, |ui| {
                        for (i, k) in matches.iter().enumerate() {
                            let label = egui::RichText::new(k.title()).color(if i == 0 { pal.accent } else { pal.text });
                            if ui.selectable_label(i == 0, label).clicked() {
                                chosen = Some(*k);
                            }
                        }
                        if matches.is_empty() {
                            ui.label(egui::RichText::new("Sin resultados.").small().color(pal.text_dim));
                        }
                    });
                    if enter {
                        chosen = chosen.or_else(|| matches.first().copied());
                    }
                    if let Some(k) = chosen {
                        self.add_from_library(k, true);
                        keep = false;
                    } else {
                        next = Some(Dialog::QuickInsert { query: q });
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Cerrar").clicked() {
                            keep = false;
                        }
                    });
                }
            }
        });
        if swap {
            self.dialog = next;
            return;
        }
        if modal.should_close() {
            keep = false;
        }
        if let Dialog::Input { prompt, pending, .. } = dialog {
            match input_done {
                Some(Some(text)) => {
                    let mut pending = pending;
                    pending.answers.push(text);
                    self.run_with(pending);
                }
                Some(None) => self.log(EntryKind::Error, "error: input cancelled"),
                None if keep => self.dialog = Some(Dialog::Input { prompt, answer: input_text.unwrap_or_default(), pending, fresh: false }),
                None => self.log(EntryKind::Error, "error: input cancelled"),
            }
            return;
        }
        if let Some((sj, ex, run)) = example_action
            && let Some(p) = examples::SUBJECTS.get(sj).and_then(|s| ex.checked_sub(s.examples.len()).and_then(|k| examples::programs_of(s).get(k)))
        {
            // A whole program: into the editor, and run from there if asked.
            self.load_script(p.name, p.source.to_string());
            if run {
                self.page = Page::Commands;
                self.run_editor();
                self.focus_prompt = true;
            }
        } else if let Some((sj, ex, run)) = example_action {
            if run {
                self.run_example(sj, ex);
            } else if let Some(e) = examples::SUBJECTS.get(sj).and_then(|s| s.examples.get(ex)) {
                self.load_script(&e.title.to_lowercase().replace(' ', "_"), e.script());
            }
            return;
        }
        if keep {
            self.dialog = Some(next.unwrap_or(dialog));
        }
    }

    fn handle_back(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.dialog.is_some() {
                self.dialog = None;
            } else if self.block_dialog.is_some() {
                self.block_dialog = None;
            } else if self.settings_shown.is_some() {
                self.settings_shown = None;
            } else if self.canvas.pending.is_some() {
                self.canvas.pending = None;
            } else if self.library_open {
                self.library_open = false;
            } else if self.page != Page::Commands && !ctx.egui_wants_keyboard_input() {
                self.page = Page::Commands;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.run_editor();
        }
    }
}

const HELP: &str = "EJEMPLOS
Escribe  ejemplos  (o  demo) en la ventana de comandos, o pulsa «Ejemplos»: hay sesiones de comandos de cada asignatura para ejecutar o abrir como script.

VENTANA DE COMANDOS
Escribe tras >> y pulsa Intro. Sin punto y coma al final se muestra el resultado. Las flechas arriba y abajo recorren el historial. El nombre de un script guardado lo ejecuta.

EDITOR
Scripts .m con colores. «Ejecutar» (F5) lo corre en el espacio de trabajo. Puedes tener varios scripts abiertos a la vez: cada pestaña es uno; «+» abre otra y «×» la cierra. Una línea que empieza por %% abre una sección (como en MATLAB): «Ejecutar sección» (Ctrl+Intro) corre solo la sección donde está el cursor.

MODELO
• Toca un bloque de la biblioteca para añadirlo; arrastra un bloque para moverlo, el fondo para desplazarte, pellizca para ampliar.
• Para unir: arrastra desde la salida de un bloque hasta la entrada de otro, o toca la salida y luego el bloque destino.
• Toca un bloque para ver sus parámetros y la señal que genera. Toca un osciloscopio para ver su gráfica.
• Los parámetros son expresiones y pueden usar variables del espacio de trabajo.
• «Deshacer» y «Rehacer» (Ctrl+Z / Ctrl+Y) deshacen el último cambio del modelo.

GRÁFICAS
Cada figura y cada osciloscopio tiene su ventana. En «Ajustes» puedes cambiar color y grosor de cada línea, límites de los ejes, escala logarítmica, rejilla y título. Arrastra para mover, pellizca para ampliar, doble toque para encajar.

FUNCIONES
help en la ventana de comandos lista todas: tf, zpk, ss, c2d, feedback, step, lsim, bode, margin, nyquist, rlocus, pzmap, place, lqr, laplace, ztrans, ode45, eig, roots, plot, subplot…
En «Ayuda» hay un buscador: escribe un comando (como help en MATLAB) y te dice cómo se usa. El botón del manual deja el manual completo en PDF: en Android lo guarda en la carpeta JeraMath (exportados) y en el navegador lo descarga, para abrirlo con tu lector de PDF.

ARCHIVOS
Tus scripts (.m), modelos (.ocd.json) y resultados (.csv) se guardan en la carpeta de la app (Android/data/.../files/JeraMath), que save, load y csvread también usan.
• Para VERLOS fuera de la app: «Exportar a Descargas» los copia a Descargas/JeraMath, visible en cualquier gestor.
• Para ABRIR un .m que tienes en el teléfono o el PC: en el gestor de archivos, mantén pulsado el .m y elige «Abrir con» → JeraMath. Así se abre sin pedir ningún permiso (es lo que Play acepta). Android no deja que la app lea sola los archivos que creaste tú, por eso se abren así.";

/// Insets in points from the content rect the system bars leave (pixels).
/// A tiny line plot of a signal inside `rect`, scaled to the `[lo, hi]` range.
fn sparkline(painter: &egui::Painter, rect: egui::Rect, values: &[f64], lo: f64, hi: f64, pal: &theme::Palette) {
    if values.len() < 2 || !lo.is_finite() || !hi.is_finite() {
        return;
    }
    let span = (hi - lo).abs().max(1e-9);
    let n = values.len();
    let step = (n / rect.width().max(2.0) as usize).max(1);
    let pts: Vec<egui::Pos2> = (0..n)
        .step_by(step)
        .map(|i| {
            let fx = i as f32 / (n - 1) as f32;
            let fy = ((values[i] - lo) / span) as f32;
            egui::pos2(rect.left() + fx * rect.width(), rect.bottom() - fy * rect.height())
        })
        .collect();
    painter.add(egui::Shape::line(pts, egui::Stroke::new(1.2, pal.accent)));
}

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
        // A run armed last frame: its «Cargando… <nombre>» has now been painted, so execute it
        // (this blocks the frame) and then report the result.
        if self.run_ready
            && let Some(run) = self.pending_run.take()
        {
            self.run_ready = false;
            if self.run_code(&run.src, run.script)
                && let Some(msg) = run.done_msg
            {
                self.say(msg, false);
            }
        }
        let touch = cfg!(target_os = "android") || ctx.input(|i| i.any_touches());
        let look = (touch, theme::dark_mode());
        if self.styled_for != Some(look) {
            theme::apply(ctx, touch);
            self.styled_for = Some(look);
            self.touch = touch;
        }
        self.handle_back(ctx);
        // A file opened from a file manager with «Abrir con»/«Compartir», or picked on the web.
        if let Some((name, bytes)) = self.platform.take_opened_file() {
            let text = jeralab_engine::mlang::interp::decode_text(&bytes);
            let _ = self.store.import_file(&name, &bytes);
            if name.ends_with(".ocd.json") || name.ends_with(".json") {
                match jeralab_engine::diagram::Diagram::from_json(&text) {
                    Ok(d) => {
                        self.diagram = d;
                        self.after_new_model();
                        self.top_tab = TopTab::Model;
                        self.say(format!("Abierto {name}"), false);
                    }
                    Err(e) => self.say(format!("No se pudo abrir el modelo: {e}"), true),
                }
            } else {
                let stem = std::path::Path::new(&name).file_stem().and_then(|s| s.to_str()).unwrap_or("importado").to_string();
                self.load_script(&stem, text);
                self.say(format!("Abierto {name}"), false);
            }
        }
        // Undo/redo for the model editor, when not typing in a field.
        if (self.page == Page::Model || self.top_tab == TopTab::Model) && !ctx.egui_wants_keyboard_input() {
            let (undo, redo) = ctx.input(|i| {
                let z = i.modifiers.command && i.key_pressed(egui::Key::Z);
                let undo = z && !i.modifiers.shift;
                let redo = (z && i.modifiers.shift) || (i.modifiers.command && i.key_pressed(egui::Key::Y));
                (undo, redo)
            });
            if undo {
                self.undo_model();
            } else if redo {
                self.redo_model();
            }
        }
        // Ctrl+K opens quick insert from the model editor.
        if (self.page == Page::Model || self.top_tab == TopTab::Model)
            && self.dialog.is_none()
            && !ctx.egui_wants_keyboard_input()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K))
        {
            self.dialog = Some(Dialog::QuickInsert { query: String::new() });
        }
        if let Some(done) = self.png_out.lock().ok().and_then(|mut g| g.take()) {
            match done {
                Ok((name, bytes)) => {
                    if self.platform.has_downloads() {
                        let file = format!("{name}.png");
                        match self.platform.export_to_downloads(&file, &bytes) {
                            Ok(_) => self.say(format!("Descargada {file}"), false),
                            Err(e) => self.say(format!("No se pudo descargar la imagen: {e}"), true),
                        }
                    } else {
                        match self.store.write_bytes(&name, "png", &bytes) {
                            Ok(p) => {
                                let shown = self.store.display(&p);
                                self.say(format!("Figura guardada: {shown}"), false);
                            }
                            Err(e) => self.say(format!("No se pudo guardar la imagen: {e}"), true),
                        }
                    }
                }
                Err(e) => self.say(format!("No se pudo guardar la imagen: {e}"), true),
            }
        }
        let wants = ctx.egui_wants_keyboard_input();
        if wants != self.keyboard_shown {
            self.platform.soft_keyboard(wants);
            self.keyboard_shown = wants;
        }
        // A run was armed this frame: paint its «Cargando…» now, then run it next frame.
        if self.pending_run.is_some() && !self.run_ready {
            self.run_ready = true;
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let [l, t, r, b] = self.platform.content_rect().map(|rc| insets(rc, [screen.width() * ppp, screen.height() * ppp], ppp)).unwrap_or([0.0; 4]);
        let inner = egui::Rect::from_min_max(screen.min + Vec2::new(l, t), screen.max - Vec2::new(r, b));
        ui.painter().rect_filled(screen, 0.0, ui.visuals().panel_fill);
        let wide = inner.width() >= 900.0;
        // A large inset at the bottom is the on-screen keyboard.
        self.compact = b > 120.0;
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner);
            if wide {
                self.desktop(ui);
            } else {
                self.phone(ui);
            }
        });
        if wide {
            self.plot_windows(&ctx, inner);
        }
        self.block_window(&ctx, inner, wide);
        self.dialogs(&ctx);
        self.commit_model_edit();
        self.track_unsaved();
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        back_is_escape(raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.sync_current();
        if !self.platform.keeps_session() {
            let look = Saved { dark: theme::dark_mode(), theme: theme::current_key().to_string(), ..Default::default() };
            eframe::set_value(storage, SAVE_KEY, &look);
            return;
        }
        let saved = Saved {
            diagram: self.diagram.to_json().ok(),
            script: self.script.clone(),
            script_name: self.script_name.clone(),
            tabs: self.tabs.clone(),
            current: self.current,
            history: self.history.clone(),
            page: self.page,
            top_tab: self.top_tab,
            dark: theme::dark_mode(),
            theme: theme::current_key().to_string(),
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
        fn has_downloads(&self) -> bool {
            true
        }
        fn export_to_downloads(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
            dl::export(&self.0, name, bytes)
        }
        fn list_downloads(&self) -> Vec<String> {
            dl::list(&self.0).unwrap_or_default()
        }
        fn read_download(&self, name: &str) -> Result<Vec<u8>, String> {
            dl::read(&self.0, name)
        }
        fn take_opened_file(&self) -> Option<(String, Vec<u8>)> {
            dl::take_new_opened(&self.0)
        }
    }

    /// Copies files to and from the device's public Download/JeraMath folder with MediaStore, so
    /// any file manager can see them and no storage permission is needed. All through JNI, since
    /// MediaStore is a Java API; each call attaches to the JVM for the current thread.
    #[allow(unsafe_code)]
    mod dl {
        use jni::JavaVM;
        use jni::objects::{JObject, JValue};
        use winit::platform::android::activity::AndroidApp;

        const REL: &str = "Download/JeraMath";
        const REL_SLASH: &str = "Download/JeraMath/";

        fn e2s<E: std::fmt::Display>(e: E) -> String {
            e.to_string()
        }

        /// A Java String as a local object, ready to pass as an argument.
        fn jstr(env: &mut jni::JNIEnv, s: &str) -> Result<JObject<'static>, String> {
            let j = env.new_string(s).map_err(e2s)?;
            Ok(unsafe { JObject::from_raw(j.into_raw()) })
        }

        /// A Java String[] with the given elements.
        fn jstr_array(env: &mut jni::JNIEnv, items: &[&str]) -> Result<JObject<'static>, String> {
            let first = jstr(env, items.first().copied().unwrap_or(""))?;
            let arr = env.new_object_array(items.len() as i32, "java/lang/String", &first).map_err(e2s)?;
            for (i, s) in items.iter().enumerate().skip(1) {
                let v = jstr(env, s)?;
                env.set_object_array_element(&arr, i as i32, &v).map_err(e2s)?;
            }
            Ok(unsafe { JObject::from_raw(arr.into_raw()) })
        }

        fn put_string(env: &mut jni::JNIEnv, values: &JObject, key: &str, val: &str) -> Result<(), String> {
            let k = jstr(env, key)?;
            let v = jstr(env, val)?;
            env.call_method(values, "put", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&k), JValue::Object(&v)]).map_err(e2s)?;
            Ok(())
        }

        /// Attaches to the JVM and gives the content resolver and the Downloads collection URI.
        fn resolver_and_collection<'a>(env: &mut jni::JNIEnv<'a>, app: &AndroidApp) -> Result<(JObject<'a>, JObject<'a>), String> {
            let ctx = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let resolver = env.call_method(&ctx, "getContentResolver", "()Landroid/content/ContentResolver;", &[]).map_err(e2s)?.l().map_err(e2s)?;
            let collection = env
                .get_static_field("android/provider/MediaStore$Downloads", "EXTERNAL_CONTENT_URI", "Landroid/net/Uri;")
                .map_err(e2s)?
                .l()
                .map_err(e2s)?;
            Ok((resolver, collection))
        }

        pub fn export(app: &AndroidApp, name: &str, bytes: &[u8]) -> Result<String, String> {
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(e2s)?;
            let mut env = vm.attach_current_thread().map_err(e2s)?;
            let (resolver, collection) = resolver_and_collection(&mut env, app)?;
            // Replace a file of the same name instead of letting MediaStore make "name (1)".
            let _ = delete_named(&mut env, &resolver, &collection, name);
            let values = env.new_object("android/content/ContentValues", "()V", &[]).map_err(e2s)?;
            put_string(&mut env, &values, "_display_name", name)?;
            put_string(&mut env, &values, "relative_path", REL)?;
            put_string(&mut env, &values, "mime_type", "application/octet-stream")?;
            let uri = env
                .call_method(
                    &resolver,
                    "insert",
                    "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
                    &[JValue::Object(&collection), JValue::Object(&values)],
                )
                .map_err(e2s)?
                .l()
                .map_err(e2s)?;
            if uri.is_null() {
                return Err("MediaStore no aceptó el archivo".into());
            }
            let os = env
                .call_method(&resolver, "openOutputStream", "(Landroid/net/Uri;)Ljava/io/OutputStream;", &[JValue::Object(&uri)])
                .map_err(e2s)?
                .l()
                .map_err(e2s)?;
            let arr = env.byte_array_from_slice(bytes).map_err(e2s)?;
            let arr_obj = unsafe { JObject::from_raw(arr.into_raw()) };
            env.call_method(&os, "write", "([B)V", &[JValue::Object(&arr_obj)]).map_err(e2s)?;
            env.call_method(&os, "flush", "()V", &[]).map_err(e2s)?;
            env.call_method(&os, "close", "()V", &[]).map_err(e2s)?;
            Ok(REL.into())
        }

        fn delete_named(env: &mut jni::JNIEnv, resolver: &JObject, collection: &JObject, name: &str) -> Result<(), String> {
            let sel = jstr(env, "relative_path=? AND _display_name=?")?;
            let args = jstr_array(env, &[REL_SLASH, name])?;
            env.call_method(
                resolver,
                "delete",
                "(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I",
                &[JValue::Object(collection), JValue::Object(&sel), JValue::Object(&args)],
            )
            .map_err(e2s)?;
            Ok(())
        }

        pub fn list(app: &AndroidApp) -> Result<Vec<String>, String> {
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(e2s)?;
            let mut env = vm.attach_current_thread().map_err(e2s)?;
            let (resolver, collection) = resolver_and_collection(&mut env, app)?;
            let proj = jstr_array(&mut env, &["_display_name"])?;
            let sel = jstr(&mut env, "relative_path=?")?;
            let args = jstr_array(&mut env, &[REL_SLASH])?;
            let null = JObject::null();
            let cursor = env
                .call_method(
                    &resolver,
                    "query",
                    "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                    &[JValue::Object(&collection), JValue::Object(&proj), JValue::Object(&sel), JValue::Object(&args), JValue::Object(&null)],
                )
                .map_err(e2s)?
                .l()
                .map_err(e2s)?;
            if cursor.is_null() {
                return Ok(Vec::new());
            }
            let mut out = Vec::new();
            loop {
                let has = env.call_method(&cursor, "moveToNext", "()Z", &[]).map_err(e2s)?.z().map_err(e2s)?;
                if !has {
                    break;
                }
                let s = env.call_method(&cursor, "getString", "(I)Ljava/lang/String;", &[JValue::Int(0)]).map_err(e2s)?.l().map_err(e2s)?;
                if !s.is_null() {
                    let js = unsafe { jni::objects::JString::from_raw(s.into_raw()) };
                    let text: String = env.get_string(&js).map_err(e2s)?.into();
                    out.push(text);
                }
            }
            env.call_method(&cursor, "close", "()V", &[]).map_err(e2s)?;
            Ok(out)
        }

        pub fn read(app: &AndroidApp, name: &str) -> Result<Vec<u8>, String> {
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(e2s)?;
            let mut env = vm.attach_current_thread().map_err(e2s)?;
            let (resolver, collection) = resolver_and_collection(&mut env, app)?;
            let proj = jstr_array(&mut env, &["_id"])?;
            let sel = jstr(&mut env, "relative_path=? AND _display_name=?")?;
            let args = jstr_array(&mut env, &[REL_SLASH, name])?;
            let null = JObject::null();
            let cursor = env
                .call_method(
                    &resolver,
                    "query",
                    "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                    &[JValue::Object(&collection), JValue::Object(&proj), JValue::Object(&sel), JValue::Object(&args), JValue::Object(&null)],
                )
                .map_err(e2s)?
                .l()
                .map_err(e2s)?;
            if cursor.is_null() {
                return Err(format!("no se encontró {name}"));
            }
            let has = env.call_method(&cursor, "moveToNext", "()Z", &[]).map_err(e2s)?.z().map_err(e2s)?;
            if !has {
                env.call_method(&cursor, "close", "()V", &[]).map_err(e2s)?;
                return Err(format!("no se encontró {name}"));
            }
            let id = env.call_method(&cursor, "getLong", "(I)J", &[JValue::Int(0)]).map_err(e2s)?.j().map_err(e2s)?;
            env.call_method(&cursor, "close", "()V", &[]).map_err(e2s)?;
            // uri = ContentUris.withAppendedId(collection, id)
            let uri = env
                .call_static_method(
                    "android/content/ContentUris",
                    "withAppendedId",
                    "(Landroid/net/Uri;J)Landroid/net/Uri;",
                    &[JValue::Object(&collection), JValue::Long(id)],
                )
                .map_err(e2s)?
                .l()
                .map_err(e2s)?;
            let is = env
                .call_method(&resolver, "openInputStream", "(Landroid/net/Uri;)Ljava/io/InputStream;", &[JValue::Object(&uri)])
                .map_err(e2s)?
                .l()
                .map_err(e2s)?;
            if is.is_null() {
                return Err(format!("no se pudo abrir {name}"));
            }
            read_stream(&mut env, &is)
        }

        /// Reads a Java InputStream to the end and closes it.
        fn read_stream(env: &mut jni::JNIEnv, is: &JObject) -> Result<Vec<u8>, String> {
            let buf = env.new_byte_array(8192).map_err(e2s)?;
            let buf_obj = unsafe { JObject::from_raw(buf.as_raw()) };
            let mut out = Vec::new();
            loop {
                let n = env.call_method(is, "read", "([B)I", &[JValue::Object(&buf_obj)]).map_err(e2s)?.i().map_err(e2s)?;
                if n < 0 {
                    break;
                }
                if n > 0 {
                    let mut chunk = vec![0i8; n as usize];
                    env.get_byte_array_region(&buf, 0, &mut chunk).map_err(e2s)?;
                    out.extend(chunk.into_iter().map(|b| b as u8));
                }
            }
            env.call_method(is, "close", "()V", &[]).map_err(e2s)?;
            Ok(out)
        }

        fn string_of(env: &mut jni::JNIEnv, obj: JObject) -> Option<String> {
            if obj.is_null() {
                return None;
            }
            let js = unsafe { jni::objects::JString::from_raw(obj.into_raw()) };
            env.get_string(&js).ok().map(|s| s.into())
        }

        /// A content URI's display name (the file name), via the OpenableColumns query.
        fn display_name(env: &mut jni::JNIEnv, resolver: &JObject, uri: &JObject) -> Option<String> {
            let proj = jstr_array(env, &["_display_name"]).ok()?;
            let null = JObject::null();
            let cursor = env
                .call_method(
                    resolver,
                    "query",
                    "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                    &[JValue::Object(uri), JValue::Object(&proj), JValue::Object(&null), JValue::Object(&null), JValue::Object(&null)],
                )
                .ok()?
                .l()
                .ok()?;
            if cursor.is_null() {
                return None;
            }
            let has = env.call_method(&cursor, "moveToNext", "()Z", &[]).ok()?.z().ok()?;
            let name = if has {
                let s = env.call_method(&cursor, "getString", "(I)Ljava/lang/String;", &[JValue::Int(0)]).ok()?.l().ok()?;
                string_of(env, s)
            } else {
                None
            };
            let _ = env.call_method(&cursor, "close", "()V", &[]);
            name
        }

        /// The URI of the last file opened, so a file isn't re-imported every frame.
        static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

        /// If a NEW file has been handed to the app («Abrir con» or «Compartir»), returns its name
        /// and bytes. Checked every frame, so it catches files opened while the app is running too
        /// (MainActivity.onNewIntent keeps getIntent() up to date).
        pub fn take_new_opened(app: &AndroidApp) -> Option<(String, Vec<u8>)> {
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
            let mut env = vm.attach_current_thread().ok()?;
            let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let intent = env.call_method(&activity, "getIntent", "()Landroid/content/Intent;", &[]).ok()?.l().ok()?;
            if intent.is_null() {
                return None;
            }
            let action = env.call_method(&intent, "getAction", "()Ljava/lang/String;", &[]).ok()?.l().ok()?;
            let action = string_of(&mut env, action);
            // «Abrir con» passes the file as the intent's data; «Compartir» passes it as EXTRA_STREAM.
            let uri = match action.as_deref() {
                Some("android.intent.action.VIEW") => env.call_method(&intent, "getData", "()Landroid/net/Uri;", &[]).ok()?.l().ok()?,
                Some("android.intent.action.SEND") => {
                    let key = jstr(&mut env, "android.intent.extra.STREAM").ok()?;
                    env.call_method(&intent, "getParcelableExtra", "(Ljava/lang/String;)Landroid/os/Parcelable;", &[JValue::Object(&key)])
                        .ok()?
                        .l()
                        .ok()?
                }
                _ => return None,
            };
            if uri.is_null() {
                return None;
            }
            // Only act on a URI we haven't handled yet.
            let uri_str = env
                .call_method(&uri, "toString", "()Ljava/lang/String;", &[])
                .ok()
                .and_then(|v| v.l().ok())
                .and_then(|o| string_of(&mut env, o))
                .unwrap_or_default();
            {
                let mut last = LAST.lock().ok()?;
                if *last == uri_str || uri_str.is_empty() {
                    return None;
                }
                *last = uri_str;
            }
            let resolver = env.call_method(&activity, "getContentResolver", "()Landroid/content/ContentResolver;", &[]).ok()?.l().ok()?;
            let name = display_name(&mut env, &resolver, &uri).unwrap_or_else(|| "importado.m".to_string());
            let is =
                env.call_method(&resolver, "openInputStream", "(Landroid/net/Uri;)Ljava/io/InputStream;", &[JValue::Object(&uri)]).ok()?.l().ok()?;
            if is.is_null() {
                return None;
            }
            let bytes = read_stream(&mut env, &is).ok()?;
            Some((name, bytes))
        }
    }

    /// The entry point NativeActivity calls (`android.app.lib_name` in the manifest).
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    fn android_main(app: AndroidApp) {
        android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("JeraMath"));
        // The app's own external storage (no permission needed, which is what Google Play allows):
        // <storage>/Android/data/<package>/files, reachable over USB and, on Samsung, from «Mis
        // archivos». The files go in a JeraMath folder inside it.
        let data_dir = app.external_data_path().or_else(|| app.internal_data_path()).unwrap_or_else(|| std::path::PathBuf::from("."));
        let store = super::files::Store::app_folder(&data_dir);
        let settings = app.internal_data_path().map(|d| d.join("settings.ron"));
        let options = eframe::NativeOptions { android_app: Some(app.clone()), persistence_path: settings, ..Default::default() };
        // A file opened with «Abrir con»/«Compartir» is picked up every frame (see logic()).
        let result =
            eframe::run_native(super::APP_ID, options, Box::new(move |cc| Ok(Box::new(super::App::with_store(cc, Box::new(Activity(app)), store)))));
        if let Err(e) = result {
            log::error!("JeraMath stopped: {e}");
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

    #[test]
    fn errors_read_as_the_console_prints_them() {
        assert_eq!(App::error_text("line 1: 'x' undefined", false), "error: 'x' undefined");
        assert!(App::error_text("line 7: 'x' undefined", true).contains("near line 7"));
    }

    #[test]
    fn undo_ignores_reorder_but_not_real_edits() {
        use jeralab_engine::diagram::{Diagram, Kind};
        let mut a = Diagram::default();
        let id1 = a.add(Kind::Constant, [0.0, 0.0]);
        let id2 = a.add(Kind::Gain, [60.0, 0.0]);
        // Selecting a block brings it to the front: the order changes, the model does not.
        let mut b = a.clone();
        if let Some(k) = b.blocks.iter().position(|x| x.id == id1) {
            let blk = b.blocks.remove(k);
            b.blocks.push(blk);
        }
        assert!(App::same_model(&a, &b), "reordering is not an edit");
        // Removing a block is a real edit.
        b.remove(id2);
        b.prune();
        assert!(!App::same_model(&a, &b), "removing a block is an edit");
        // Moving a block is a real edit.
        let mut c = a.clone();
        if let Some(blk) = c.block_mut(id1) {
            blk.pos = [100.0, 100.0];
        }
        assert!(!App::same_model(&a, &c), "moving a block is an edit");
    }
}

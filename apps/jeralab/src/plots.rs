//! Figures and scopes, each in a window of its own (tabs on a phone), and the settings of each:
//! the colour, width and name of every line, the axes' limits and scales, the grid and the title.

use egui::{Color32, Id, RichText};
use jeralab_engine::mlang::interp::{Axes, Figure, LineStyle, Series};

use crate::icons::{self, Icon};
use crate::{App, EntryKind, plot, theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PlotId {
    /// A scope, by its block.
    Scope(u32),
    /// A figure of the workspace, by its position (figure 1 is 0).
    Figure(usize),
}

/// What the user changed of one line; `None` leaves what the plot had.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LineSettings {
    pub rgb: Option<[u8; 3]>,
    pub width: Option<f32>,
    pub name: Option<String>,
    pub hidden: bool,
    /// Draw a marker at each data point (MATLAB's point display).
    pub marker: bool,
    /// Draw the line dashed instead of solid.
    pub dashed: bool,
}

/// A manual range of one axis, as typed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Limits {
    pub manual: bool,
    pub min: String,
    pub max: String,
}

impl Default for Limits {
    fn default() -> Self {
        Self { manual: false, min: "0".into(), max: "10".into() }
    }
}

impl Limits {
    fn range(&self) -> Option<(f64, f64)> {
        let (a, b) = (self.min.trim().replace(',', ".").parse::<f64>().ok()?, self.max.trim().replace(',', ".").parse::<f64>().ok()?);
        (self.manual && a.is_finite() && b.is_finite() && a < b).then_some((a, b))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlotSettings {
    pub lines: Vec<LineSettings>,
    pub x: Limits,
    pub y: Limits,
    pub grid: Option<bool>,
    pub xlog: Option<bool>,
    pub ylog: Option<bool>,
    pub title: Option<String>,
    pub xlabel: Option<String>,
    pub ylabel: Option<String>,
    /// Counts the times the view was reset, so the charts forget their pan and zoom.
    pub view: u32,
}

/// The figure as the settings leave it. Lines are counted across the axes, guides aside.
pub(crate) fn styled(fig: &Figure, s: &PlotSettings) -> Figure {
    let mut fig = fig.clone();
    let single = fig.axes.len() == 1;
    let mut k = 0;
    for (_, ax) in &mut fig.axes {
        let mut kept = Vec::with_capacity(ax.series.len());
        for mut line in std::mem::take(&mut ax.series) {
            if line.guide {
                kept.push(line);
                continue;
            }
            let set = s.lines.get(k);
            k += 1;
            if let Some(set) = set {
                if set.hidden {
                    continue;
                }
                if set.rgb.is_some() {
                    line.rgb = set.rgb;
                }
                if set.width.is_some() {
                    line.width = set.width;
                }
                if let Some(n) = set.name.as_ref().filter(|n| !n.trim().is_empty()) {
                    line.label = Some(n.clone());
                }
                if set.marker {
                    line.marker = line.marker.or(Some('o'));
                }
                if set.dashed {
                    line.dashed = true;
                }
            }
            kept.push(line);
        }
        ax.series = kept;
        if let Some(r) = s.x.range().filter(|r| !(s.xlog.unwrap_or(ax.xlog) && r.0 <= 0.0)) {
            ax.xlim = Some(r);
        }
        if let Some(r) = s.y.range().filter(|r| !(s.ylog.unwrap_or(ax.ylog) && r.0 <= 0.0)) {
            ax.ylim = Some(r);
        }
        ax.grid = s.grid.unwrap_or(ax.grid);
        ax.xlog = s.xlog.unwrap_or(ax.xlog);
        ax.ylog = s.ylog.unwrap_or(ax.ylog);
        if single {
            if let Some(t) = &s.title {
                ax.title = t.clone();
            }
            if let Some(t) = &s.xlabel {
                ax.xlabel = t.clone();
            }
            if let Some(t) = &s.ylabel {
                ax.ylabel = t.clone();
            }
        }
    }
    if !single && let Some(t) = &s.title {
        fig.title = t.clone();
    }
    fig
}

/// The lines the settings list: (name, colour, width) as drawn without settings.
fn lines_of(fig: &Figure) -> Vec<(String, [u8; 3], f32)> {
    let pal = theme::palette(false);
    let mut out = Vec::new();
    for (_, ax) in &fig.axes {
        let mut cycle = 0;
        for s in ax.series.iter().filter(|s| !s.guide) {
            let color = s.rgb.or_else(|| s.color.and_then(|c| theme::letter_color(c, false)).map(|c| [c.r(), c.g(), c.b()])).unwrap_or_else(|| {
                let c = pal.series[cycle % pal.series.len()];
                [c.r(), c.g(), c.b()]
            });
            if s.rgb.is_none() && s.color.is_none() {
                cycle += 1;
            }
            let name = s.label.clone().unwrap_or_else(|| format!("Línea {}", out.len() + 1));
            out.push((name, color, s.width.unwrap_or(1.8)));
        }
    }
    out
}

impl App {
    /// Every scope of the last simulation and every figure of the workspace.
    pub(crate) fn all_plots(&self) -> Vec<PlotId> {
        let mut v: Vec<PlotId> = self.sim.iter().flat_map(|s| s.scopes.iter().map(|sc| PlotId::Scope(sc.block))).collect();
        v.extend(
            (0..self.interp.figures.len()).filter(|k| self.interp.figures[*k].axes.iter().any(|(_, a)| !a.series.is_empty())).map(PlotId::Figure),
        );
        v
    }

    pub(crate) fn plot_title(&self, id: PlotId) -> String {
        match id {
            PlotId::Scope(b) => {
                let name = self.diagram.block(b).map(|b| b.name.clone()).unwrap_or_else(|| "?".into());
                format!("Osciloscopio: {name}")
            }
            PlotId::Figure(k) => format!("Figura {}", k + 1),
        }
    }

    /// What a window shows, before its settings.
    fn plot_source(&self, id: PlotId) -> Option<Figure> {
        match id {
            PlotId::Figure(k) => self.interp.figures.get(k).cloned(),
            PlotId::Scope(b) => {
                let res = self.sim.as_ref()?;
                let sc = res.scopes.iter().find(|s| s.block == b)?;
                let mut ax = Axes { title: sc.name.clone(), xlabel: "Tiempo (s)".into(), grid: true, ..Default::default() };
                for (k, y) in sc.signals.iter().enumerate() {
                    // The name of the block that feeds each input.
                    let from = self
                        .diagram
                        .source_of(jeralab_engine::diagram::Port { block: b, port: k })
                        .and_then(|p| self.diagram.block(p.block))
                        .map(|b| b.name.clone())
                        .unwrap_or_else(|| format!("Entrada {}", k + 1));
                    let mut s = Series::line(res.t.clone(), y.clone());
                    s.label = Some(from);
                    if sc.discrete {
                        s.style = LineStyle::Stairs;
                    }
                    ax.series.push(s);
                }
                Some(Figure {
                    rows: 1,
                    cols: 1,
                    axes: vec![(0, ax)],
                    current: 0,
                    title: String::new(),
                    control_ids: Vec::new(),
                    axes_pos: None,
                    frames: Vec::new(),
                })
            }
        }
    }

    /// One plot with its strip of buttons and, if asked for, its settings.
    fn plot_body(&mut self, ui: &mut egui::Ui, id: PlotId, height: f32) {
        let pal = theme::palette(false);
        let Some(source) = self.plot_source(id) else {
            ui.label(RichText::new("Esta gráfica ya no existe: vuelve a simular o a ejecutar el script.").color(pal.text_dim));
            return;
        };
        let shown = self.settings_shown == Some(id);
        ui.horizontal_wrapped(|ui| {
            if icons::wide(ui, Icon::Settings, "Ajustes", shown).on_hover_text("Colores, grosor, límites, escala, rejilla y título").clicked() {
                self.settings_shown = if shown { None } else { Some(id) };
            }
            if icons::wide(ui, Icon::Fit, "Encajar", false).on_hover_text("Volver a ver toda la señal").clicked() {
                self.plot_settings.entry(id).or_default().view += 1;
            }
            if matches!(id, PlotId::Scope(_)) && icons::wide(ui, Icon::Run, "Simular", false).clicked() {
                self.simulate();
            }
            if icons::wide(ui, Icon::Save, "Guardar PNG", false).on_hover_text("Guarda la figura como imagen en «exportados»").clicked() {
                self.save_plot_png = Some(id);
            }
            ui.separator();
            // Mode: pan, box-zoom or data cursor (like the MATLAB figure toolbar).
            let cur = self.plot_mode.get(&id).copied().unwrap_or_default();
            if ui.selectable_label(cur == plot::PlotMode::Pan, "✋ Mover").on_hover_text("Arrastra para desplazar").clicked() {
                self.plot_mode.insert(id, plot::PlotMode::Pan);
            }
            if ui.selectable_label(cur == plot::PlotMode::Zoom, "🔍 Zoom").on_hover_text("Arrastra una caja para acercar").clicked() {
                self.plot_mode.insert(id, plot::PlotMode::Zoom);
            }
            if ui.selectable_label(cur == plot::PlotMode::Cursor, "⌖ Cursor").on_hover_text("Toca un punto para fijar su valor").clicked() {
                self.plot_mode.insert(id, plot::PlotMode::Cursor);
            }
        });
        let mode = self.plot_mode.get(&id).copied().unwrap_or_default();
        let mut height = height - 34.0;
        if self.settings_shown == Some(id) {
            let before = ui.cursor().top();
            egui::Frame::new().fill(pal.chrome).corner_radius(4.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt(("settings", id)).max_height((height * 0.5).max(220.0)).show(ui, |ui| {
                    let set = self.plot_settings.entry(id).or_default();
                    settings_ui(ui, set, &source);
                });
            });
            height -= ui.cursor().top() - before;
        }
        // The interactive controls (sliders, menus, buttons) of a figure sit above its plot.
        if let PlotId::Figure(k) = id
            && !source.control_ids.is_empty()
        {
            let before = ui.cursor().top();
            egui::Frame::new().fill(pal.chrome).corner_radius(4.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt(("controls", id)).max_height((height * 0.5).max(160.0)).show(ui, |ui| {
                    self.figure_controls(ui, k);
                });
            });
            height -= ui.cursor().top() - before;
        }
        // An animation (a figure with frames): show play/pause and a frame control, and play
        // the frames on a timer. The drawing shown is the chosen frame.
        let mut shown_fig = source.clone();
        if source.frames.len() > 1 {
            let n = source.frames.len();
            let st = self.anim.entry(id).or_insert((0, true, n));
            if st.2 != n {
                *st = (0, true, n); // the script re-ran: start over
            }
            if st.1 {
                st.0 = (st.0 + 1) % n;
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
            }
            let (mut frame, mut playing) = (st.0, st.1);
            egui::Frame::new().fill(pal.chrome).corner_radius(4.0).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if icons::wide(ui, Icon::Run, if playing { "Pausar" } else { "Reproducir" }, playing).clicked() {
                        playing = !playing;
                    }
                    ui.add(egui::Slider::new(&mut frame, 0..=n - 1).text(format!("/ {n}")).clamping(egui::SliderClamping::Always));
                });
            });
            let moved = frame != self.anim[&id].0;
            self.anim.insert(id, (frame, playing && !moved, n));
            height -= 40.0;
            shown_fig.axes = source.frames[frame.min(n - 1)].clone();
        }
        let set = self.plot_settings.get(&id).cloned().unwrap_or_default();
        let fig = styled(&shown_fig, &set);
        let chart_id = Id::unique((
            "plot",
            id,
            set.view,
            set.x.range().map(|r| (r.0.to_bits(), r.1.to_bits())),
            set.y.range().map(|r| (r.0.to_bits(), r.1.to_bits())),
        ));
        let h = height.max(180.0);
        let plot_rect = if fig.axes.len() > 1 {
            egui::ScrollArea::vertical()
                .id_salt(("fig", id))
                .auto_shrink([false, false])
                .show(ui, |ui| ui.scope(|ui| plot::figure(ui, chart_id, &fig, h, mode)).response.rect)
                .inner
        } else {
            ui.scope(|ui| plot::figure(ui, chart_id, &fig, h, mode)).response.rect
        };
        if self.save_plot_png == Some(id) {
            self.save_plot_png = None;
            self.request_plot_png(ui.ctx(), id, plot_rect);
        }
    }

    /// Asks the backend for the window pixels, crops them to the plot and writes a PNG.
    fn request_plot_png(&mut self, ctx: &egui::Context, id: PlotId, rect: egui::Rect) {
        let ppp = ctx.pixels_per_point();
        let px = |v: f32| (v * ppp).round().max(0.0) as usize;
        let (x, y, w, h) = (px(rect.min.x), px(rect.min.y), px(rect.width()), px(rect.height()));
        let name = match id {
            PlotId::Figure(k) => format!("figura_{}", k + 1),
            PlotId::Scope(_) => format!("{}_osciloscopio", self.diagram.name),
        };
        let out = self.png_out.clone();
        ctx.request_screenshot(move |img| {
            let r = encode_region_png(&img, [x, y, w, h]).map(|bytes| (name.clone(), bytes));
            if let Ok(mut g) = out.lock() {
                *g = Some(r);
            }
        });
    }

    /// The interactive controls of figure `k`: sliders, pop-up menus, buttons and the boxes that
    /// show the angles. Changing one runs its callback over the figure's live workspace, which
    /// redraws the figure.
    fn figure_controls(&mut self, ui: &mut egui::Ui, k: usize) {
        let pal = theme::palette(false);
        // Top-to-bottom, left-to-right, as placed in the figure (y grows upward in MATLAB).
        let mut ids: Vec<usize> = self.interp.figures.get(k).map(|f| f.control_ids.clone()).unwrap_or_default();
        ids.retain(|id| self.interp.controls.get(*id).is_some_and(|c| c.visible));
        ids.sort_by(|a, b| {
            let (ca, cb) = (&self.interp.controls[*a], &self.interp.controls[*b]);
            cb.pos[1].total_cmp(&ca.pos[1]).then(ca.pos[0].total_cmp(&cb.pos[0]))
        });
        let mut fired: Option<usize> = None;
        for id in ids {
            let c = self.interp.controls[id].clone();
            match c.style.as_str() {
                "text" => {
                    ui.label(RichText::new(c.strings.first().cloned().unwrap_or_default()).color(pal.text));
                }
                "slider" => {
                    let mut v = c.value;
                    let changed = ui.add(egui::Slider::new(&mut v, c.min..=c.max).clamping(egui::SliderClamping::Always)).changed();
                    if changed {
                        self.interp.controls[id].value = v;
                        fired = Some(id);
                    }
                }
                "popupmenu" => {
                    let sel = (c.value as usize).saturating_sub(1).min(c.strings.len().saturating_sub(1));
                    let current = c.strings.get(sel).cloned().unwrap_or_default();
                    egui::ComboBox::from_id_salt(("popup", id)).selected_text(current).show_ui(ui, |ui| {
                        for (i, item) in c.strings.iter().enumerate() {
                            if ui.selectable_label(i == sel, item).clicked() && i != sel {
                                self.interp.controls[id].value = (i + 1) as f64;
                                fired = Some(id);
                            }
                        }
                    });
                }
                "pushbutton" | "togglebutton" => {
                    if ui.button(c.strings.first().cloned().unwrap_or_else(|| "Botón".into())).clicked() {
                        fired = Some(id);
                    }
                }
                "checkbox" | "radiobutton" => {
                    let mut on = c.value != 0.0;
                    if ui.checkbox(&mut on, c.strings.first().cloned().unwrap_or_default()).changed() {
                        self.interp.controls[id].value = f64::from(u8::from(on));
                        fired = Some(id);
                    }
                }
                // Edit boxes: type a value and press Intro to run the control's callback. While
                // not being typed in, they follow the value a callback writes into them.
                _ => {
                    let focus_id = ui.make_persistent_id(("fig-edit", id));
                    let typing = ui.memory(|m| m.has_focus(focus_id));
                    if !typing {
                        self.fig_edit_bufs.insert(id, c.strings.first().cloned().unwrap_or_default());
                    }
                    let buf = self.fig_edit_bufs.entry(id).or_default();
                    let r = ui.add(egui::TextEdit::singleline(buf).id(focus_id).desired_width(120.0).font(egui::TextStyle::Monospace));
                    let current = c.strings.first().map(String::as_str).unwrap_or("");
                    if r.lost_focus() && buf.as_str() != current {
                        let text = buf.clone();
                        self.interp.controls[id].strings = vec![text.clone()];
                        if let Ok(v) = text.trim().parse::<f64>() {
                            self.interp.controls[id].value = v;
                        }
                        fired = Some(id);
                    }
                }
            }
        }
        if let Some(id) = fired {
            match self.interp.fire_control(id) {
                Ok(()) => {
                    let out = self.interp.take_output();
                    if !out.trim().is_empty() {
                        self.log(EntryKind::Output, out);
                    }
                }
                Err(e) => self.say(App::error_text(&e, false), true),
            }
            ui.ctx().request_repaint();
        }
    }

    /// Tablet: each open plot floats in its own window.
    pub(crate) fn plot_windows(&mut self, ctx: &egui::Context, inner: egui::Rect) {
        let mut closed = Vec::new();
        for (n, id) in self.open_plots.clone().into_iter().enumerate() {
            let mut open = true;
            let offset = 26.0 * (n % 6) as f32;
            let size = egui::vec2(600.0_f32.min(inner.width() * 0.55), 460.0_f32.min(inner.height() * 0.7));
            let resp = egui::Window::new(self.plot_title(id))
                .id(Id::unique(("plot_window", id)))
                .open(&mut open)
                .constrain_to(inner)
                .default_pos(inner.right_top() + egui::vec2(-size.x - 30.0 - offset, 70.0 + offset))
                .default_size(size)
                .min_size([300.0, 240.0])
                .resizable(true)
                .collapsible(true)
                .show(ctx, |ui| {
                    let h = ui.available_height();
                    self.plot_body(ui, id, h);
                });
            if let Some(r) = resp
                && r.response.clicked()
            {
                self.active_plot = Some(id);
            }
            if !open {
                closed.push(id);
            }
        }
        self.open_plots.retain(|p| !closed.contains(p));
        if self.settings_shown.is_some_and(|s| closed.contains(&s)) {
            self.settings_shown = None;
        }
    }

    /// Phone: the open plots as tabs, one shown at a time.
    pub(crate) fn plots_page(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        // Every scope and figure has a tab here; closing one only hides it until it changes.
        let all = self.all_plots();
        if all.is_empty() {
            egui::Frame::new().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.label(RichText::new("Todavía no hay gráficas.").strong());
                ui.label("• Simula un modelo y toca un osciloscopio para ver su ventana.");
                ui.label("• O ejecuta en la ventana de comandos algo como:  step(tf(1,[1 1]))");
            });
            return;
        }
        if !self.active_plot.is_some_and(|a| all.contains(&a)) {
            self.active_plot = all.first().copied();
        }
        egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt("plot_tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for id in &all {
                        let on = self.active_plot == Some(*id);
                        let text = RichText::new(self.plot_title(*id)).color(if on { Color32::WHITE } else { pal.text });
                        if ui.add(egui::Button::new(text).fill(if on { pal.accent } else { pal.panel })).clicked() {
                            self.active_plot = Some(*id);
                        }
                    }
                });
            });
        });
        if let Some(id) = self.active_plot {
            egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                let h = ui.available_height();
                self.plot_body(ui, id, h);
            });
        }
    }
}

fn optional_text(ui: &mut egui::Ui, label: &str, value: &mut Option<String>, original: &str) {
    ui.label(label);
    let mut text = value.clone().unwrap_or_else(|| original.to_string());
    if ui.add(egui::TextEdit::singleline(&mut text).desired_width(200.0)).changed() {
        *value = Some(text);
    }
    ui.end_row();
}

fn limits_ui(ui: &mut egui::Ui, label: &str, l: &mut Limits, log: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(label).strong());
        ui.radio_value(&mut l.manual, false, "Automático");
        ui.radio_value(&mut l.manual, true, "Manual");
        if l.manual {
            ui.label("de");
            ui.add(egui::TextEdit::singleline(&mut l.min).desired_width(64.0));
            ui.label("a");
            ui.add(egui::TextEdit::singleline(&mut l.max).desired_width(64.0));
            let numbers = (l.min.trim().replace(',', ".").parse::<f64>(), l.max.trim().replace(',', ".").parse::<f64>());
            let problem = match numbers {
                (Ok(a), Ok(b)) if a >= b => Some("el mínimo debe ser menor que el máximo"),
                (Ok(a), Ok(_)) if log && a <= 0.0 => Some("en escala logarítmica el mínimo debe ser mayor que 0"),
                (Ok(_), Ok(_)) => None,
                _ => Some("escribe dos números"),
            };
            if let Some(p) = problem {
                ui.label(RichText::new(p).small().color(theme::palette(false).error));
            }
        }
    });
}

/// The settings of one plot. `source` is the plot without them, for names and defaults.
fn settings_ui(ui: &mut egui::Ui, set: &mut PlotSettings, source: &Figure) {
    let lines = lines_of(source);
    if set.lines.len() < lines.len() {
        set.lines.resize(lines.len(), LineSettings::default());
    }
    ui.label(RichText::new("Líneas").strong());
    egui::Grid::new("lines").num_columns(6).spacing([10.0, 6.0]).show(ui, |ui| {
        for h in ["Ver", "Color", "Grosor", "Nombre", "Puntos", "Guiones"] {
            ui.label(RichText::new(h).small());
        }
        ui.end_row();
        for (k, (name, color, width)) in lines.iter().enumerate() {
            let line = &mut set.lines[k];
            let mut visible = !line.hidden;
            if ui.checkbox(&mut visible, "").changed() {
                line.hidden = !visible;
            }
            let mut rgb = line.rgb.unwrap_or(*color);
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                line.rgb = Some(rgb);
            }
            let mut w = line.width.unwrap_or(*width);
            if ui.add(egui::Slider::new(&mut w, 0.5..=6.0).fixed_decimals(1)).changed() {
                line.width = Some(w);
            }
            let mut n = line.name.clone().unwrap_or_else(|| name.clone());
            if ui.add_sized([120.0, 22.0], egui::TextEdit::singleline(&mut n)).changed() {
                line.name = Some(n);
            }
            ui.checkbox(&mut line.marker, "").on_hover_text("Marcador en cada punto");
            ui.checkbox(&mut line.dashed, "").on_hover_text("Línea discontinua");
            ui.end_row();
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new("Colores rápidos para la primera línea").small());
    ui.horizontal_wrapped(|ui| {
        for c in theme::palette(false).series {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 22.0), egui::Sense::click());
            ui.painter().rect_filled(rect, 4.0, c);
            if resp.clicked()
                && let Some(first) = set.lines.first_mut()
            {
                first.rgb = Some([c.r(), c.g(), c.b()]);
            }
        }
    });
    ui.separator();
    let first = source.axes.first().map(|(_, a)| a.clone()).unwrap_or_default();
    ui.label(RichText::new("Ejes y escala").strong());
    limits_ui(ui, "Eje X:", &mut set.x, set.xlog.unwrap_or(first.xlog));
    limits_ui(ui, "Eje Y:", &mut set.y, set.ylog.unwrap_or(first.ylog));
    ui.horizontal_wrapped(|ui| {
        let mut grid = set.grid.unwrap_or(first.grid);
        if ui.checkbox(&mut grid, "Rejilla").changed() {
            set.grid = Some(grid);
        }
        let mut xlog = set.xlog.unwrap_or(first.xlog);
        if ui.checkbox(&mut xlog, "X logarítmico").changed() {
            set.xlog = Some(xlog);
        }
        let mut ylog = set.ylog.unwrap_or(first.ylog);
        if ui.checkbox(&mut ylog, "Y logarítmico").changed() {
            set.ylog = Some(ylog);
        }
    });
    ui.separator();
    ui.label(RichText::new("Textos").strong());
    let single = source.axes.len() == 1;
    egui::Grid::new("texts").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        optional_text(ui, "Título", &mut set.title, if single { &first.title } else { &source.title });
        if single {
            optional_text(ui, "Eje X", &mut set.xlabel, &first.xlabel);
            optional_text(ui, "Eje Y", &mut set.ylabel, &first.ylabel);
        }
    });
    ui.add_space(4.0);
    if ui.button("Restablecer ajustes").clicked() {
        *set = PlotSettings { view: set.view + 1, ..Default::default() };
    }
}

/// Crops the window pixels to `[x, y, w, h]` and writes them as a PNG.
/// Crops the captured window image to the plot rectangle and encodes it as PNG bytes. Works the
/// same on every platform; the caller decides whether to download them (web) or save them to a
/// file (desktop/Android).
fn encode_region_png(img: &egui::ColorImage, [x, y, w, h]: [usize; 4]) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let [iw, ih] = img.size;
    let (w, h) = (w.min(iw.saturating_sub(x)), h.min(ih.saturating_sub(y)));
    if w == 0 || h == 0 {
        return Err("la figura no tiene tamaño".into());
    }
    let mut buf = Vec::with_capacity(w * h * 4);
    for row in y..y + h {
        for col in x..x + w {
            let c = img.pixels[row * iw + col];
            buf.extend_from_slice(&[c.r(), c.g(), c.b(), 255]);
        }
    }
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&buf, w as u32, h as u32, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_lines() -> Figure {
        let mut fig = Figure::single();
        let ax = fig.axes_mut();
        ax.series.push(Series::line(vec![0.0, 1.0], vec![0.0, 1.0]));
        ax.series.push(Series::line(vec![0.0, 1.0], vec![1.0, 0.0]));
        fig
    }

    #[test]
    fn settings_change_only_what_was_set() {
        let fig = two_lines();
        assert_eq!(styled(&fig, &PlotSettings::default()), fig);
        let s = PlotSettings {
            lines: vec![LineSettings { rgb: Some([1, 2, 3]), ..Default::default() }, LineSettings { hidden: true, ..Default::default() }],
            y: Limits { manual: true, min: "-1".into(), max: "2,5".into() },
            ..Default::default()
        };
        let out = styled(&fig, &s);
        let ax = &out.axes[0].1;
        assert_eq!(ax.series.len(), 1);
        assert_eq!(ax.series[0].rgb, Some([1, 2, 3]));
        assert_eq!(ax.ylim, Some((-1.0, 2.5)));
        assert_eq!(ax.xlim, None);
    }

    #[test]
    fn limits_that_make_no_sense_are_left_out() {
        let s = PlotSettings { x: Limits { manual: true, min: "5".into(), max: "1".into() }, ..Default::default() };
        assert_eq!(styled(&two_lines(), &s).axes[0].1.xlim, None);
    }
}

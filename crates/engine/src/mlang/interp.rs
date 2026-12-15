//! Runs parsed statements against a workspace of variables, collecting printed text and figures.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use super::builtins;
use super::complex::{self, C, CMatrix, c};
use super::lexer::lex;
use super::parser::{Access, Expr, FuncDef, LValue, Parser, Stmt};
use super::value::{Cell, Fields, Func, Matrix, Value};

/// One line drawn by `plot` and its relatives.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub label: Option<String>,
    /// A colour letter from the format string (`'r'`, `'b--'`), if one was given.
    pub color: Option<char>,
    pub dashed: bool,
    /// A marker at each point: `o`, `x`, `*`, `.`, `+`, `s`, `d`, `^`.
    pub marker: Option<char>,
    /// Draw the line between points (false for markers only, `plot(x, y, 'o')`).
    pub line: bool,
    /// Draw as a staircase (`stairs`) or as stems (`stem`).
    pub style: LineStyle,
    /// A thinner, greyer line: grids and asymptotes drawn by `sgrid`, `zgrid`, `rlocus`.
    pub guide: bool,
    /// An exact colour (`'Color', [r g b]`, each 0…1), over the letter and the default cycle.
    pub rgb: Option<[u8; 3]>,
    /// `'LineWidth'` in points.
    pub width: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum LineStyle {
    #[default]
    Plain,
    Stairs,
    Stem,
}

impl Series {
    pub fn line(x: Vec<f64>, y: Vec<f64>) -> Self {
        Self {
            x,
            y,
            label: None,
            color: None,
            dashed: false,
            marker: None,
            line: true,
            style: LineStyle::Plain,
            guide: false,
            rgb: None,
            width: None,
        }
    }
}

/// One set of axes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Axes {
    pub title: String,
    pub xlabel: String,
    pub ylabel: String,
    pub grid: bool,
    pub series: Vec<Series>,
    pub xlog: bool,
    pub ylog: bool,
    pub xlim: Option<(f64, f64)>,
    pub ylim: Option<(f64, f64)>,
    /// Same scale on both axes (`axis equal`, pole-zero maps).
    pub equal: bool,
    /// A drawing with no scales of its own (a view of three dimensions): no ticks or grid.
    pub bare: bool,
    /// Text placed on the plot.
    pub notes: Vec<(f64, f64, String)>,
}

/// A figure: a grid of axes (`subplot`), most often just one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figure {
    pub rows: usize,
    pub cols: usize,
    /// (position 0-based in the grid, axes), in the order they were made.
    pub axes: Vec<(usize, Axes)>,
    pub current: usize,
    /// The super-title (`sgtitle`).
    pub title: String,
    /// Indices into `Interp::controls` of the interactive controls on this figure (sliders,
    /// edit boxes, menus, buttons). Empty for an ordinary plot.
    pub control_ids: Vec<usize>,
    /// Where the plot sits in the figure, normalized [x, y, w, h] (`axes('Position', …)`); the
    /// controls take the rest. `None` means the plot fills the figure.
    pub axes_pos: Option<[f64; 4]>,
    /// Snapshots taken at each `pause`/`drawnow` in a loop: the frames of an animation. Empty
    /// for an ordinary plot; the app plays them when there is more than one.
    pub frames: Vec<Vec<(usize, Axes)>>,
}

impl Figure {
    pub fn single() -> Self {
        Self {
            rows: 1,
            cols: 1,
            axes: vec![(0, Axes::default())],
            current: 0,
            title: String::new(),
            control_ids: Vec::new(),
            axes_pos: None,
            frames: Vec::new(),
        }
    }
    /// Keeps the current drawing as an animation frame (at a `pause` inside a loop), unless it
    /// is empty or the same as the last one kept.
    pub fn snapshot(&mut self) {
        if self.axes.iter().all(|(_, a)| a.series.is_empty()) {
            return;
        }
        if self.frames.last().is_some_and(|f| *f == self.axes) {
            return;
        }
        if self.frames.len() < 600 {
            self.frames.push(self.axes.clone());
        }
    }

    /// The axes drawing goes to, made if missing.
    pub fn axes_mut(&mut self) -> &mut Axes {
        if self.rows == 0 {
            self.rows = 1;
            self.cols = 1;
        }
        let pos = self.current;
        let k = match self.axes.iter().position(|(p, _)| *p == pos) {
            Some(k) => k,
            None => {
                self.axes.push((pos, Axes::default()));
                self.axes.len() - 1
            }
        };
        &mut self.axes[k].1
    }
}

/// What a statement asks of the code around it.
enum Flow {
    Next,
    Break,
    Continue,
    Return,
}

/// An interactive control on a figure: a slider, edit box, pop-up menu, push button or label,
/// made with `uicontrol`. Its state lives here (not in the handle) so `get` and `set` act on
/// one shared thing, the way MATLAB handles do.
#[derive(Clone, Debug)]
pub struct Control {
    /// slider, edit, popupmenu, pushbutton, checkbox, text.
    pub style: String,
    /// Normalized place in the figure [x, y, w, h]; y grows upward.
    pub pos: [f64; 4],
    pub value: f64,
    pub min: f64,
    pub max: f64,
    /// An edit box keeps its text here (one string); a pop-up its items; a label its text.
    pub strings: Vec<String>,
    /// What to run when it changes or is clicked.
    pub callback: Option<Value>,
    pub figure: usize,
    pub visible: bool,
}

/// A running script's workspace, kept alive while its interactive figure is open so the
/// controls' callbacks can read and change it.
#[derive(Clone, Debug, Default)]
pub struct LiveScope {
    pub vars: BTreeMap<String, Value>,
    pub nested: HashMap<String, Rc<FuncDef>>,
}

pub struct Interp {
    pub vars: BTreeMap<String, Value>,
    /// Functions defined in scripts, by name.
    pub functions: HashMap<String, Rc<FuncDef>>,
    /// While a function with nested functions runs, the nested ones visible to it, so they can
    /// call each other and share their parent's variables. One frame per active such function.
    pub(crate) nested_fns: Vec<HashMap<String, Rc<FuncDef>>>,
    /// Interactive controls made by the current script (by index, which is the handle's id).
    pub controls: Vec<Control>,
    /// The workspace kept alive for the open interactive figure's callbacks.
    pub live_scope: Option<LiveScope>,
    pub out: String,
    pub figures: Vec<Figure>,
    /// `hold on`: the next `plot` adds to the current axes.
    pub hold: bool,
    pub(crate) current_fig: Option<usize>,
    pub(crate) rng: u64,
    /// Set by `clc`, for the console to clear its scrollback.
    pub clear_screen: bool,
    /// `format long`: 15 significant digits.
    pub long_format: bool,
    /// When `tic` was last called.
    pub(crate) tic: Option<std::time::Instant>,
    /// The folder `save`, `load` and `csvread` use; None where there are no files.
    pub data_dir: Option<std::path::PathBuf>,
    /// Block models loaded by `sim`, `open_system` and `set_param`, by name.
    pub models: std::collections::HashMap<String, crate::diagram::Diagram>,
    /// The model `open_system` asked to show; the app takes it.
    pub open_request: Option<String>,
    /// `demo` or `ejemplos` was typed: the app shows its examples.
    pub show_examples: bool,
    /// What the user answered to each `input` of the script being run, in order.
    pub input_answers: std::collections::VecDeque<String>,
    steps: u64,
    depth: usize,
}

/// A script stops after this many statements, so an endless loop can't freeze the app.
pub const STEP_LIMIT: u64 = 20_000_000;

pub type R<T> = Result<T, String>;

impl Default for Interp {
    fn default() -> Self {
        Self::new()
    }
}

/// Identifiers an expression reads (for what an anonymous function captures).
fn idents(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Ident(n) => out.push(n.clone()),
        Expr::Call(n, args) => {
            out.push(n.clone());
            args.iter().for_each(|a| idents(a, out));
        }
        Expr::Unary(_, a) | Expr::Transpose(a, _) | Expr::Field(a, _) => idents(a, out),
        Expr::Binary(_, a, b) => {
            idents(a, out);
            idents(b, out);
        }
        Expr::Range(a, s, b) => {
            idents(a, out);
            if let Some(s) = s {
                idents(s, out);
            }
            idents(b, out);
        }
        Expr::Index(a, args) | Expr::CellIndex(a, args) => {
            idents(a, out);
            args.iter().for_each(|x| idents(x, out));
        }
        Expr::Matrix(rows) | Expr::CellLit(rows) => rows.iter().flatten().for_each(|x| idents(x, out)),
        Expr::Anon(_, body, _) => idents(body, out),
        Expr::Num(_) | Expr::Imag(_) | Expr::Str(_) | Expr::All | Expr::End | Expr::FuncRef(_) => {}
    }
}

impl Interp {
    pub fn new() -> Self {
        Self {
            vars: BTreeMap::new(),
            functions: HashMap::new(),
            nested_fns: Vec::new(),
            controls: Vec::new(),
            live_scope: None,
            out: String::new(),
            figures: Vec::new(),
            hold: false,
            current_fig: None,
            rng: 0x2545_F491_4F6C_DD1D,
            clear_screen: false,
            long_format: false,
            tic: None,
            data_dir: None,
            models: std::collections::HashMap::new(),
            open_request: None,
            show_examples: false,
            input_answers: std::collections::VecDeque::new(),
            steps: 0,
            depth: 0,
        }
    }

    /// Runs a script or a console line. Text it prints goes to `self.out`.
    pub fn run(&mut self, src: &str) -> R<()> {
        let toks = lex(src)?;
        let prog = Parser::new(toks).program()?;
        let first = prog.functions.first().map(|f| f.name.clone());
        for f in prog.functions {
            self.functions.insert(f.name.clone(), Rc::new(f));
        }
        self.steps = 0;
        self.depth = 0;
        // A file of functions and nothing else runs its first one, as running the file does.
        if prog.body.is_empty()
            && let Some(first) = first
        {
            let f = self.functions.get(&first).cloned().ok_or("the function was not kept")?;
            if f.params.is_empty() {
                // A fresh interactive figure replaces any controls and live workspace left by
                // an earlier one.
                self.controls.clear();
                self.live_scope = None;
                self.call_user(&f, Vec::new(), 0)?;
            }
            return Ok(());
        }
        match self.block(&prog.body)? {
            Flow::Next | Flow::Return => Ok(()),
            _ => Err("'break' or 'continue' outside a loop".into()),
        }
    }

    /// Parses an expression once, to evaluate it many times with [`Interp::eval_expr`].
    pub fn parse_expr(src: &str) -> R<Expr> {
        Parser::new(lex(src)?).whole_expr()
    }

    pub fn eval_expr(&mut self, e: &Expr) -> R<Value> {
        self.eval(e, &[])
    }

    /// Evaluates one expression to a real matrix, for a block parameter such as `2*K`.
    pub fn eval_str(&mut self, src: &str) -> R<Matrix> {
        let e = Self::parse_expr(src)?;
        match self.eval(&e, &[])? {
            Value::Num(m) => Ok(m),
            Value::Str(_) => Err(format!("'{src}' is text, not a number")),
            Value::Cplx(_) => Err(format!("'{src}' is complex; a block needs a real number")),
            other => num(other),
        }
    }

    /// Evaluates one expression to any value.
    pub fn eval_value(&mut self, src: &str) -> R<Value> {
        let e = Self::parse_expr(src)?;
        self.eval(&e, &[])
    }

    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.out)
    }

    pub fn set(&mut self, name: &str, v: Value) {
        self.vars.insert(name.to_string(), v);
    }

    fn tick(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps > STEP_LIMIT {
            return Err("stopped: the script ran too long (an endless loop?)".into());
        }
        Ok(())
    }

    fn block(&mut self, stmts: &[Stmt]) -> R<Flow> {
        for s in stmts {
            self.tick()?;
            let flow = self.stmt(s);
            for w in crate::control::take_warnings() {
                self.out.push_str(&format!("warning: {w}\n"));
            }
            match flow? {
                Flow::Next => {}
                f => return Ok(f),
            }
        }
        Ok(Flow::Next)
    }

    fn loop_body(&mut self, body: &[Stmt]) -> R<Option<Flow>> {
        Ok(match self.block(body)? {
            Flow::Break => Some(Flow::Next),
            Flow::Return => Some(Flow::Return),
            Flow::Next | Flow::Continue => None,
        })
    }

    fn stmt(&mut self, s: &Stmt) -> R<Flow> {
        match s {
            Stmt::Expr { e, print, line } => {
                // A bare call to a command (`plot(...)`, `disp(...)`) leaves no `ans`.
                let v = self.eval_stmt_expr(e).map_err(|m| at(*line, m))?;
                if let Some(v) = v {
                    let name = if let Expr::Ident(n) = e { if self.vars.contains_key(n) { n.clone() } else { "ans".into() } } else { "ans".into() };
                    if name == "ans" {
                        self.vars.insert("ans".into(), v.clone());
                    }
                    if *print {
                        self.show(&name, &v);
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::Assign { targets, e, print, line } => {
                self.assign(targets, e, *print).map_err(|m| at(*line, m))?;
                Ok(Flow::Next)
            }
            Stmt::If { arms, otherwise } => {
                for (cond, body) in arms {
                    let c = self.eval(cond, &[])?;
                    if truthy(&c) {
                        return self.block(body);
                    }
                }
                self.block(otherwise)
            }
            Stmt::For { var, e, body } => {
                let v = self.eval(e, &[])?;
                let items: Vec<Value> = match v {
                    Value::Num(m) => {
                        (0..m.cols).map(|col| Value::Num(Matrix::new(m.rows, 1, (0..m.rows).map(|r| m.get(r, col)).collect()))).collect()
                    }
                    Value::Cplx(m) => {
                        (0..m.cols).map(|col| CMatrix::new(m.rows, 1, (0..m.rows).map(|r| m.get(r, col)).collect()).into_value()).collect()
                    }
                    Value::Str(s) => s.chars().map(|ch| Value::Str(ch.to_string())).collect(),
                    Value::Cell(cl) => (0..cl.cols)
                        .map(|col| {
                            Value::Cell(Box::new(Cell { rows: cl.rows, cols: 1, items: cl.items[col * cl.rows..(col + 1) * cl.rows].to_vec() }))
                        })
                        .collect(),
                    other => vec![other],
                };
                for item in items {
                    self.vars.insert(var.clone(), item);
                    if let Some(f) = self.loop_body(body)? {
                        return Ok(f);
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::While { cond, body } => {
                loop {
                    let c = self.eval(cond, &[])?;
                    if !truthy(&c) {
                        break;
                    }
                    self.tick()?;
                    if let Some(f) = self.loop_body(body)? {
                        return Ok(f);
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::Switch { subject, cases, otherwise } => {
                let v = self.eval(subject, &[])?;
                for (case, body) in cases {
                    let cv = self.eval(case, &[])?;
                    let hit = match &cv {
                        Value::Cell(cl) => cl.items.iter().any(|x| switch_match(&v, x)),
                        x => switch_match(&v, x),
                    };
                    if hit {
                        return self.block(body);
                    }
                }
                self.block(otherwise)
            }
            Stmt::Try { body, var, handler } => {
                let saved_out = self.out.len();
                match self.block(body) {
                    Ok(f) => Ok(f),
                    Err(e) => {
                        let _ = saved_out;
                        // The message as raised, without our "line N: " prefix.
                        let e = match e.strip_prefix("line ").and_then(|r| r.split_once(": ")) {
                            Some((n, rest)) if n.chars().all(|ch| ch.is_ascii_digit()) => rest.to_string(),
                            _ => e,
                        };
                        if let Some(v) = var {
                            let mut fields = Fields::new();
                            fields.insert("message".to_string(), Value::Str(e.clone()));
                            fields.insert("identifier".to_string(), Value::Str(String::new()));
                            self.vars.insert(v.clone(), Value::Struct(Box::new(fields)));
                        }
                        self.vars.insert("lasterr".into(), Value::Str(e));
                        self.block(handler)
                    }
                }
            }
            Stmt::Break => Ok(Flow::Break),
            Stmt::Continue => Ok(Flow::Continue),
            Stmt::Return => Ok(Flow::Return),
        }
    }

    fn eval_stmt_expr(&mut self, e: &Expr) -> R<Option<Value>> {
        match e {
            Expr::Call(name, args) if !self.vars.contains_key(name) => {
                let vals = self.eval_args(args)?;
                let mut outs = self.call_function(name, vals, 0)?;
                Ok(if outs.is_empty() { None } else { Some(outs.remove(0)) })
            }
            Expr::Ident(name)
                if !self.vars.contains_key(name)
                    && (self.functions.contains_key(name) || builtins::exists(name) || self.file_source(name).is_some()) =>
            {
                let mut outs = self.call_function(name, Vec::new(), 0)?;
                Ok(if outs.is_empty() { None } else { Some(outs.remove(0)) })
            }
            Expr::Index(base, args) if matches!(&**base, Expr::Field(..)) => {
                // r.plot(q) as a statement: a method that may give nothing.
                if let Expr::Field(object, method) = &**base {
                    let o = self.eval(object, &[])?;
                    if let Some(class) = class_of(&o, method) {
                        let mut vals = vec![o];
                        vals.extend(self.eval_args(args)?);
                        let mut outs = builtins::call(self, &format!("{class}.{method}"), &vals, 0)?;
                        return Ok(if outs.is_empty() { None } else { Some(outs.remove(0)) });
                    }
                }
                self.eval(e, &[]).map(Some)
            }
            _ => self.eval(e, &[]).map(Some),
        }
    }

    pub(crate) fn show(&mut self, name: &str, v: &Value) {
        // An object shows itself.
        if class_of(v, "display").is_some_and(|c| c == "SerialLink") {
            self.out.push_str(&format!("{name} =\n\n"));
            if builtins::call(self, "SerialLink.display", std::slice::from_ref(v), 0).is_ok() {
                self.out.push('\n');
                return;
            }
        }
        let text = super::display::show(name, v, self.long_format);
        self.out.push_str(&text);
    }

    fn assign(&mut self, targets: &[LValue], e: &Expr, print: bool) -> R<()> {
        if targets.len() > 1 {
            let outs = match e {
                Expr::Call(n, a) if !self.vars.contains_key(n) => {
                    let vals = self.eval_args(a)?;
                    self.call_function(n, vals, targets.len())?
                }
                Expr::Call(n, a) if matches!(self.vars.get(n), Some(Value::Func(_))) => {
                    let f = self.vars.get(n).cloned().unwrap_or(Value::Num(Matrix::empty()));
                    let vals = self.eval_args(a)?;
                    self.call_value(&f, vals, targets.len())?
                }
                Expr::CellIndex(..) => {
                    // [a, b] = c{:}
                    match self.eval(e, &[])? {
                        Value::Cell(cl) => cl.items,
                        v => vec![v],
                    }
                }
                _ => return Err("several outputs need a function call on the right".into()),
            };
            if outs.len() < targets.iter().filter(|t| t.name != "~").count().min(targets.len()) {
                return Err(format!("the function gives {} output(s), not {}", outs.len(), targets.len()));
            }
            for (t, v) in targets.iter().zip(outs) {
                if t.name != "~" {
                    if print {
                        self.show(&t.name, &v);
                    }
                    self.vars.insert(t.name.clone(), v);
                }
            }
            return Ok(());
        }
        let t = &targets[0];
        // `x = f(...)` where f gives nothing: an error, as in the language.
        let v = match e {
            Expr::Call(n, a) if !self.vars.contains_key(n) => {
                let vals = self.eval_args(a)?;
                let mut outs = self.call_function(n, vals, 1)?;
                if outs.is_empty() {
                    return Err(format!("{n} gives no value to assign"));
                }
                outs.remove(0)
            }
            _ => self.eval(e, &[])?,
        };
        let new = if t.path.is_empty() {
            v
        } else {
            let base = self.vars.get(&t.name).cloned();
            self.assign_path(base, &t.path, v)?
        };
        if print {
            self.show(&t.name, &new);
        }
        self.vars.insert(t.name.clone(), new);
        Ok(())
    }

    fn assign_path(&mut self, base: Option<Value>, path: &[Access], rhs: Value) -> R<Value> {
        let Some((first, rest)) = path.split_first() else { return Ok(rhs) };
        match first {
            Access::Field(f) => {
                let mut fields = match base {
                    Some(Value::Struct(m)) => *m,
                    None => Fields::new(),
                    Some(Value::Num(m)) if m.is_empty() => Fields::new(),
                    Some(Value::Sys(mut s)) if rest.is_empty() => {
                        super::builtins_x::sys_set_field(&mut s, f, &rhs)?;
                        return Ok(Value::Sys(s));
                    }
                    Some(other) => return Err(format!("can't set a field on a {}", other.type_name())),
                };
                let inner = fields.remove(f);
                let v = self.assign_path(inner, rest, rhs)?;
                fields.insert(f.clone(), v);
                Ok(Value::Struct(Box::new(fields)))
            }
            Access::Brace(idx) => {
                let mut cell = match base {
                    Some(Value::Cell(cl)) => *cl,
                    None => Cell { rows: 0, cols: 0, items: Vec::new() },
                    Some(Value::Num(m)) if m.is_empty() => Cell { rows: 0, cols: 0, items: Vec::new() },
                    Some(other) => return Err(format!("brace indexing needs a cell array, not a {}", other.type_name())),
                };
                let k = self.cell_position(&cell, idx)?;
                if rest.is_empty() {
                    cell_set(&mut cell, k, rhs);
                } else {
                    let inner = if k.0 * cell.cols + k.1 < cell.items.len() || (k.0 < cell.rows && k.1 < cell.cols) {
                        Some(cell.items[k.1 * cell.rows + k.0].clone())
                    } else {
                        None
                    };
                    let v = self.assign_path(inner, rest, rhs)?;
                    cell_set(&mut cell, k, v);
                }
                Ok(Value::Cell(Box::new(cell)))
            }
            Access::Paren(idx) => {
                if !rest.is_empty() {
                    // s(1).a = … on a single struct.
                    return self.assign_path(base, rest, rhs);
                }
                match (base, rhs) {
                    // L(2) = Link(…): objects are kept in a cell, one per position.
                    (base @ (None | Some(Value::Cell(_))), rhs @ Value::Struct(_)) => {
                        let mut cl = match base {
                            Some(Value::Cell(cl)) => *cl,
                            _ => Cell { rows: 0, cols: 0, items: Vec::new() },
                        };
                        let k = self.cell_position(&cl, idx)?;
                        cell_set(&mut cl, k, rhs);
                        Ok(Value::Cell(Box::new(cl)))
                    }
                    // C(end+1, :) = {a, b}: a whole row or column of a cell array.
                    (base @ (None | Some(Value::Cell(_) | Value::Num(_))), Value::Cell(r))
                        if idx.len() == 2 && !matches!(&base, Some(Value::Num(m)) if !m.is_empty()) && r.items.len() != 1 =>
                    {
                        let mut cl = match base {
                            Some(Value::Cell(cl)) => *cl,
                            _ => Cell { rows: 0, cols: 0, items: Vec::new() },
                        };
                        let vals = self.eval_index(idx, [cl.rows, cl.cols, cl.items.len()])?;
                        let n = r.items.len();
                        let places: Vec<(usize, usize)> = match (&vals[0], &vals[1]) {
                            (Index::List(i, _), Index::All) if i.len() == 1 => (0..n).map(|j| (i[0], j)).collect(),
                            (Index::All, Index::List(j, _)) if j.len() == 1 => (0..n).map(|i| (i, j[0])).collect(),
                            (Index::List(i, _), Index::List(j, _)) if i.len() * j.len() == n => {
                                j.iter().flat_map(|c| i.iter().map(move |r| (*r, *c))).collect()
                            }
                            _ => return Err("C(i, :) = {…}: give one row or one column, with as many items as it has places".into()),
                        };
                        for (k, v) in places.into_iter().zip(r.items) {
                            cell_set(&mut cl, k, v);
                        }
                        Ok(Value::Cell(Box::new(cl)))
                    }
                    (Some(Value::Cell(cl)), Value::Cell(r)) => {
                        let mut cl = *cl;
                        let k = self.cell_position(&cl, idx)?;
                        cell_set(&mut cl, k, r.items.into_iter().next().unwrap_or(Value::Num(Matrix::empty())));
                        Ok(Value::Cell(Box::new(cl)))
                    }
                    (base, rhs) if matches!(base, Some(Value::Sym(_))) || matches!(rhs, Value::Sym(_)) => {
                        // An element of a symbolic matrix.
                        let (rows, cols) = match &base {
                            Some(v) => v.dims(),
                            None => (0, 0),
                        };
                        let shape = Cell { rows, cols, items: vec![Value::Num(Matrix::empty()); rows * cols] };
                        let k = self.cell_position(&shape, idx)?;
                        crate::sym::assign_element(base.as_ref(), k, &rhs)
                    }
                    (base, rhs) => {
                        let is_str = matches!(base, Some(Value::Str(_))) && matches!(rhs, Value::Str(_));
                        let base_c = match base {
                            Some(Value::Num(m)) => CMatrix::from_real(&m),
                            Some(Value::Cplx(m)) => m,
                            Some(Value::Str(s)) => CMatrix::from_real(&Matrix::row(s.chars().map(|ch| ch as u32 as f64).collect())),
                            None => CMatrix::new(0, 0, Vec::new()),
                            Some(other) => return Err(format!("can't index into a {} with ()", other.type_name())),
                        };
                        let rhs_c = match rhs {
                            Value::Num(m) => CMatrix::from_real(&m),
                            Value::Cplx(m) => m,
                            Value::Str(s) => CMatrix::from_real(&Matrix::row(s.chars().map(|ch| ch as u32 as f64).collect())),
                            other => return Err(format!("can't put a {} inside a matrix", other.type_name())),
                        };
                        let dims = [base_c.rows, base_c.cols, base_c.len()];
                        let idx_vals = self.eval_index(idx, dims)?;
                        let mut re = base_c.re();
                        let mut im = base_c.im();
                        assign_index(&mut re, &idx_vals, &rhs_c.re())?;
                        if rhs_c.is_empty() {
                            assign_index(&mut im, &idx_vals, &rhs_c.im())?;
                        } else {
                            let idx_vals = self.eval_index(idx, dims)?;
                            assign_index(&mut im, &idx_vals, &rhs_c.im())?;
                        }
                        let out = CMatrix::from_parts(&re, &im).into_value();
                        if is_str && let Value::Num(m) = &out {
                            return Ok(Value::str_from_chars(m));
                        }
                        Ok(out)
                    }
                }
            }
        }
    }

    /// (row, col) of a cell index, growing beyond the end as assignment allows.
    fn cell_position(&mut self, cell: &Cell, idx: &[Expr]) -> R<(usize, usize)> {
        let dims = [cell.rows, cell.cols, cell.items.len()];
        let vals = self.eval_index(idx, dims)?;
        let one = |i: &Index| -> R<usize> {
            match i {
                Index::List(l, _) if l.len() == 1 => Ok(l[0]),
                _ => Err("a cell position must be one index".into()),
            }
        };
        match vals.len() {
            1 => {
                let k = one(&vals[0])?;
                if cell.rows <= 1 {
                    Ok((0, k))
                } else if cell.cols == 1 {
                    Ok((k, 0))
                } else {
                    Ok((k % cell.rows, k / cell.rows))
                }
            }
            2 => Ok((one(&vals[0])?, one(&vals[1])?)),
            _ => Err("cells take one or two indices".into()),
        }
    }

    fn eval_args(&mut self, args: &[Expr]) -> R<Vec<Value>> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            // `c{:}` inside a call spreads into several arguments.
            if let Expr::CellIndex(..) = a {
                match self.eval_cells(a)? {
                    Some(items) => out.extend(items),
                    None => out.push(self.eval(a, &[])?),
                }
            } else {
                out.push(self.eval(a, &[])?);
            }
        }
        Ok(out)
    }

    /// The items `c{…}` selects, when there may be several.
    fn eval_cells(&mut self, e: &Expr) -> R<Option<Vec<Value>>> {
        if let Expr::CellIndex(base, args) = e {
            let b = self.eval(base, &[])?;
            if let Value::Cell(cl) = b {
                let idx = self.eval_index(args, [cl.rows, cl.cols, cl.items.len()])?;
                let picks = cell_picks(&cl, &idx)?;
                return Ok(Some(picks.into_iter().map(|k| cl.items[k].clone()).collect()));
            }
        }
        Ok(None)
    }

    /// Index arguments; `end` is the size along that dimension (`dims`: rows, cols, numel).
    pub(crate) fn eval_index(&mut self, args: &[Expr], dims: [usize; 3]) -> R<Vec<Index>> {
        let n = args.len();
        let mut out = Vec::with_capacity(n);
        for (k, a) in args.iter().enumerate() {
            let end = if n == 1 {
                dims[2]
            } else if k == 0 {
                dims[0]
            } else if k == 1 {
                dims[1]
            } else {
                1
            };
            match a {
                Expr::All => out.push(Index::All),
                _ => match self.eval(a, &[end as f64])? {
                    Value::Num(m) => out.push(Index::from_matrix(&m)?),
                    Value::Str(s) if s == ":" => out.push(Index::All),
                    other => return Err(format!("an index must be a number, not a {}", other.type_name())),
                },
            }
        }
        Ok(out)
    }

    /// Calls a function by name: one written in a script, else a built-in.
    pub fn call_function(&mut self, name: &str, args: Vec<Value>, nout: usize) -> R<Vec<Value>> {
        // A nested function in view shares the running function's variables.
        if let Some(f) = self.nested_fns.iter().rev().find_map(|frame| frame.get(name)).cloned() {
            return self.call_nested(&f, args, nout);
        }
        if let Some(f) = self.functions.get(name).cloned() {
            return self.call_user(&f, args, nout);
        }
        if !builtins::exists(name)
            && let Some(src) = self.file_source(name)
        {
            // A file of the folder with that name: its function, or the script it holds.
            let prog = Parser::new(lex(&src)?).program().map_err(|e| format!("{name}.m: {e}"))?;
            let main = prog.functions.iter().find(|f| f.name == name).or(prog.functions.first()).map(|f| f.name.clone());
            let script = !prog.body.is_empty();
            for f in prog.functions {
                // The file's own name calls its first function.
                let key = if Some(&f.name) == main.as_ref() && !script { name.to_string() } else { f.name.clone() };
                self.functions.insert(key, Rc::new(f));
            }
            if script {
                if !args.is_empty() || nout > 0 {
                    return Err(format!("{name}.m is a script: it takes no arguments and gives no value"));
                }
                self.depth += 1;
                if self.depth > 64 {
                    self.depth -= 1;
                    return Err(format!("{name}.m calls itself without end"));
                }
                let flow = self.block(&prog.body);
                self.depth -= 1;
                flow?;
                return Ok(Vec::new());
            }
            if let Some(f) = self.functions.get(name).cloned() {
                return self.call_user(&f, args, nout);
            }
        }
        builtins::call(self, name, &args, nout)
    }

    /// The text of `name.m` in the folder of the user's files, if there is one.
    fn file_source(&self, name: &str) -> Option<String> {
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        let dir = self.data_dir.as_ref()?;
        [dir.join("scripts"), dir.clone()].iter().find_map(|d| std::fs::read(d.join(format!("{name}.m"))).ok()).map(|b| decode_text(&b))
    }

    /// Calls a function value (a handle) or, for a name given as text, that function.
    pub fn call_value(&mut self, f: &Value, args: Vec<Value>, nout: usize) -> R<Vec<Value>> {
        match f {
            Value::Func(fun) => match fun.as_ref() {
                Func::Named(n) => self.call_function(n, args, nout),
                Func::Anon { params, body, captured, .. } => {
                    if args.len() > params.len() {
                        return Err(format!("too many arguments: this function takes {}", params.len()));
                    }
                    self.depth += 1;
                    if self.depth > 256 {
                        self.depth -= 1;
                        return Err("max recursion depth reached".into());
                    }
                    // Overlay the captured environment and parameters on the current workspace,
                    // rather than replacing it. The captured values shadow anything of the same
                    // name, so the body still reads its snapshot; but a nested function called
                    // from the body (e.g. a `uicontrol` callback written as `@(~,~) f()`) reaches
                    // the enclosing function's live workspace, as MATLAB does, and its changes to
                    // that workspace persist. Only the names we overlaid are put back afterwards.
                    let mut shadowed: Vec<(String, Option<Value>)> = Vec::new();
                    for (k, v) in captured.iter() {
                        shadowed.push((k.clone(), self.vars.insert(k.clone(), v.clone())));
                    }
                    for (p, a) in params.iter().zip(args) {
                        if p != "~" {
                            shadowed.push((p.clone(), self.vars.insert(p.clone(), a)));
                        }
                    }
                    // A callback is called for no output (nout == 0); its body may be a call to a
                    // function that returns nothing, so allow a void result there.
                    let r = if nout == 0 {
                        self.eval_stmt_expr(body).map(|o| o.into_iter().collect::<Vec<_>>())
                    } else {
                        self.eval(body, &[]).map(|v| vec![v])
                    };
                    for (k, prev) in shadowed.into_iter().rev() {
                        match prev {
                            Some(v) => {
                                self.vars.insert(k, v);
                            }
                            None => {
                                self.vars.remove(&k);
                            }
                        }
                    }
                    self.depth -= 1;
                    r
                }
            },
            Value::Str(n) => self.call_function(n, args, nout),
            other => Err(format!("a {} can't be called like a function", other.type_name())),
        }
    }

    fn call_user(&mut self, f: &FuncDef, args: Vec<Value>, nout: usize) -> R<Vec<Value>> {
        if args.len() > f.params.len() && !f.params.last().is_some_and(|p| p == "varargin") {
            return Err(format!("{}: called with {} arguments, takes {}", f.name, args.len(), f.params.len()));
        }
        self.depth += 1;
        if self.depth > 256 {
            self.depth -= 1;
            return Err(format!("{}: max recursion depth reached", f.name));
        }
        let mut scope = BTreeMap::new();
        let nargin = args.len();
        let mut args = args.into_iter();
        for p in &f.params {
            if p == "varargin" {
                let rest: Vec<Value> = args.by_ref().collect();
                let n = rest.len();
                scope.insert(p.clone(), Value::Cell(Box::new(Cell { rows: 1, cols: n, items: rest })));
            } else if let Some(a) = args.next() {
                scope.insert(p.clone(), a);
            }
        }
        scope.insert("nargin".into(), Value::scalar(nargin as f64));
        scope.insert("nargout".into(), Value::scalar(nout as f64));
        let saved = std::mem::replace(&mut self.vars, scope);
        let has_nested = !f.nested.is_empty();
        if has_nested {
            self.nested_fns.push(f.nested.iter().map(|g| (g.name.clone(), Rc::new(g.clone()))).collect());
        }
        let controls_before = self.controls.iter().filter(|c| c.callback.is_some()).count();
        let r = self.block(&f.body);
        if has_nested {
            self.nested_fns.pop();
        }
        let local = std::mem::replace(&mut self.vars, saved);
        // If the function set up controls with callbacks, keep its workspace alive for them.
        if self.controls.iter().filter(|c| c.callback.is_some()).count() > controls_before {
            let nested = f.nested.iter().map(|g| (g.name.clone(), Rc::new(g.clone()))).collect();
            self.live_scope = Some(LiveScope { vars: local.clone(), nested });
        }
        self.depth -= 1;
        r.map_err(|e| format!("in {}: {e}", f.name))?;
        let mut outs = Vec::new();
        for (k, o) in f.outs.iter().enumerate() {
            if k >= nout.max(1) {
                break;
            }
            match local.get(o) {
                Some(v) => outs.push(v.clone()),
                None if k == 0 && nout == 0 => break,
                None => return Err(format!("{}: the output '{o}' was never set", f.name)),
            }
        }
        Ok(outs)
    }

    /// Runs the callback of control `id` (a slider moved, a button clicked…) over the figure's
    /// live workspace, then keeps that workspace for the next change. Returns what it printed.
    pub fn fire_control(&mut self, id: usize) -> R<()> {
        let Some(cb) = self.controls.get(id).and_then(|c| c.callback.clone()) else { return Ok(()) };
        let fig = self.controls[id].figure;
        let Some(live) = self.live_scope.take() else { return Ok(()) };
        let saved_vars = std::mem::replace(&mut self.vars, live.vars);
        let saved_nested = std::mem::take(&mut self.nested_fns);
        self.nested_fns.push(live.nested);
        let saved_fig = self.current_fig;
        self.current_fig = Some(fig);
        self.steps = 0;
        let empty = Value::Struct(Box::new(Fields::new()));
        let r = self.call_value(&cb, vec![empty.clone(), empty], 0);
        self.current_fig = saved_fig;
        let vars = std::mem::replace(&mut self.vars, saved_vars);
        let nested = self.nested_fns.pop().unwrap_or_default();
        self.nested_fns = saved_nested;
        self.live_scope = Some(LiveScope { vars, nested });
        r.map(|_| ())
    }

    /// Calls a nested function: its parameters and outputs are its own, every other variable is
    /// shared with the function it is defined in (the current `self.vars`).
    fn call_nested(&mut self, f: &FuncDef, args: Vec<Value>, nout: usize) -> R<Vec<Value>> {
        if args.len() > f.params.len() && !f.params.last().is_some_and(|p| p == "varargin") {
            return Err(format!("{}: called with {} arguments, takes {}", f.name, args.len(), f.params.len()));
        }
        self.depth += 1;
        if self.depth > 256 {
            self.depth -= 1;
            return Err(format!("{}: max recursion depth reached", f.name));
        }
        // What is local to this nested call: its parameters, outputs and the two counts. Their
        // earlier values are put back afterwards, so the shared workspace is left as it was.
        let locals: Vec<String> = f
            .params
            .iter()
            .chain(&f.outs)
            .filter(|n| *n != "~" && *n != "varargin")
            .chain([&"nargin".to_string(), &"nargout".to_string()])
            .cloned()
            .collect();
        let saved: Vec<(String, Option<Value>)> = locals.iter().map(|n| (n.clone(), self.vars.get(n).cloned())).collect();
        let nargin = args.len();
        let mut it = args.into_iter();
        for p in &f.params {
            if p == "varargin" {
                let rest: Vec<Value> = it.by_ref().collect();
                let n = rest.len();
                self.vars.insert(p.clone(), Value::Cell(Box::new(Cell { rows: 1, cols: n, items: rest })));
            } else if let Some(a) = it.next() {
                if p != "~" {
                    self.vars.insert(p.clone(), a);
                }
            } else {
                self.vars.remove(p);
            }
        }
        self.vars.insert("nargin".into(), Value::scalar(nargin as f64));
        self.vars.insert("nargout".into(), Value::scalar(nout as f64));
        // Its own nested functions, if any, are visible while it runs.
        let has_nested = !f.nested.is_empty();
        if has_nested {
            self.nested_fns.push(f.nested.iter().map(|g| (g.name.clone(), Rc::new(g.clone()))).collect());
        }
        let r = self.block(&f.body);
        if has_nested {
            self.nested_fns.pop();
        }
        let mut outs = Vec::new();
        let mut err = None;
        for (k, o) in f.outs.iter().enumerate() {
            if k >= nout.max(1) {
                break;
            }
            match self.vars.get(o) {
                Some(v) => outs.push(v.clone()),
                None if k == 0 && nout == 0 => break,
                None => {
                    err = Some(format!("{}: the output '{o}' was never set", f.name));
                    break;
                }
            }
        }
        for (n, v) in saved {
            match v {
                Some(v) => self.vars.insert(n, v),
                None => self.vars.remove(&n),
            };
        }
        self.depth -= 1;
        r.map_err(|e| format!("in {}: {e}", f.name))?;
        if let Some(e) = err {
            return Err(e);
        }
        Ok(outs)
    }

    /// `end_stack`: the value of `end` inside the innermost index being evaluated.
    pub(crate) fn eval(&mut self, e: &Expr, end_stack: &[f64]) -> R<Value> {
        Ok(match e {
            Expr::Num(v) => Value::scalar(*v),
            Expr::Imag(v) => Value::Cplx(CMatrix::scalar(c(0.0, *v))),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::End => match end_stack.last() {
                Some(v) => Value::scalar(*v),
                None => return Err("'end' outside an index".into()),
            },
            Expr::All => return Err("':' outside an index".into()),
            Expr::Ident(name) => match self.vars.get(name) {
                Some(v) => v.clone(),
                None if self.functions.contains_key(name) || builtins::exists(name) || self.file_source(name).is_some() => {
                    let mut outs = self.call_function(name, Vec::new(), 1)?;
                    if outs.is_empty() {
                        return Err(format!("{name} gives no value"));
                    }
                    outs.remove(0)
                }
                None => return Err(format!("'{name}' undefined")),
            },
            Expr::FuncRef(name) => Value::Func(Rc::new(Func::Named(name.clone()))),
            Expr::Anon(params, body, text) => {
                let mut names = Vec::new();
                idents(body, &mut names);
                let mut captured = BTreeMap::new();
                for n in names {
                    if !params.contains(&n)
                        && let Some(v) = self.vars.get(&n)
                    {
                        captured.insert(n, v.clone());
                    }
                }
                Value::Func(Rc::new(Func::Anon { params: params.clone(), body: body.clone(), captured, text: text.clone() }))
            }
            Expr::Unary(op, a) => {
                let v = self.eval(a, end_stack)?;
                unary(op, v)?
            }
            Expr::Transpose(a, conj) => match self.eval(a, end_stack)? {
                Value::Num(m) => Value::Num(m.transpose()),
                Value::Cplx(m) => Value::Cplx(m.transpose(*conj)),
                Value::Sys(s) if s.is_siso() => Value::Sys(s),
                Value::Cell(cl) => {
                    let mut items = Vec::with_capacity(cl.items.len());
                    for r in 0..cl.rows {
                        for col in 0..cl.cols {
                            items.push(cl.items[col * cl.rows + r].clone());
                        }
                    }
                    Value::Cell(Box::new(Cell { rows: cl.cols, cols: cl.rows, items }))
                }
                Value::Str(s) => {
                    let m = Matrix::row(s.chars().map(|ch| ch as u32 as f64).collect());
                    Value::Num(m.transpose())
                }
                Value::Sym(s) => Value::Sym(s),
                other => return Err(format!("can't transpose a {}", other.type_name())),
            },
            Expr::Binary(op, l, r) => {
                // Short-circuit operators.
                if *op == "&&" || *op == "||" {
                    let lv = truthy(&self.eval(l, end_stack)?);
                    if (*op == "&&" && !lv) || (*op == "||" && lv) {
                        return Ok(Value::Num(Matrix::logical(1, 1, vec![b(lv)])));
                    }
                    let rv = truthy(&self.eval(r, end_stack)?);
                    return Ok(Value::Num(Matrix::logical(1, 1, vec![b(rv)])));
                }
                let lv = self.eval(l, end_stack)?;
                let rv = self.eval(r, end_stack)?;
                binary_values(op, lv, rv)?
            }
            Expr::Range(a, step, z) => {
                let a = scalar(&self.eval(a, end_stack)?, "range start")?;
                let s = match step {
                    Some(s) => scalar(&self.eval(s, end_stack)?, "range step")?,
                    None => 1.0,
                };
                let z = scalar(&self.eval(z, end_stack)?, "range end")?;
                Value::Num(range(a, s, z)?)
            }
            Expr::Matrix(rows) => {
                let mut vals: Vec<Vec<Value>> = Vec::new();
                for row in rows {
                    let mut items = Vec::new();
                    for item in row {
                        match self.eval_cells(item)? {
                            Some(spread) if matches!(item, Expr::CellIndex(..)) => items.extend(spread),
                            _ => items.push(self.eval(item, end_stack)?),
                        }
                    }
                    vals.push(items);
                }
                concat(vals)?
            }
            Expr::CellLit(rows) => {
                let mut grid: Vec<Vec<Value>> = Vec::new();
                for row in rows {
                    let mut items = Vec::new();
                    for item in row {
                        items.push(self.eval(item, end_stack)?);
                    }
                    grid.push(items);
                }
                let nr = grid.len();
                let nc = grid.first().map_or(0, Vec::len);
                if grid.iter().any(|r| r.len() != nc) {
                    return Err("every row of a cell array needs the same number of items".into());
                }
                let mut items = Vec::with_capacity(nr * nc);
                for col in 0..nc {
                    for r in &grid {
                        items.push(r[col].clone());
                    }
                }
                Value::Cell(Box::new(Cell { rows: nr, cols: nc, items }))
            }
            Expr::Field(base, f) => {
                let b = self.eval(base, end_stack)?;
                if let Some(class) = class_of(&b, f) {
                    let mut outs = builtins::call(self, &format!("{class}.{f}"), &[b], 1)?;
                    return Ok(if outs.is_empty() { Value::Num(Matrix::empty()) } else { outs.remove(0) });
                }
                field(&b, f)?
            }
            Expr::CellIndex(base, args) => {
                let b = self.eval(base, end_stack)?;
                match b {
                    Value::Cell(cl) => {
                        let idx = self.eval_index(args, [cl.rows, cl.cols, cl.items.len()])?;
                        let picks = cell_picks(&cl, &idx)?;
                        match picks.as_slice() {
                            [k] => cl.items[*k].clone(),
                            [] => return Err("the index selects no cell".into()),
                            _ => return Err("this selects several cells: use c(…) for a sub-array, or [c{…}]".into()),
                        }
                    }
                    other => return Err(format!("brace indexing needs a cell array, not a {}", other.type_name())),
                }
            }
            Expr::Index(base, args) => {
                // r.fkine(q): a method of an object made by a function like SerialLink.
                if let Expr::Field(object, method) = &**base {
                    let o = self.eval(object, end_stack)?;
                    if let Some(class) = class_of(&o, method) {
                        let mut vals = vec![o];
                        vals.extend(self.eval_args(args)?);
                        let mut outs = builtins::call(self, &format!("{class}.{method}"), &vals, 1)?;
                        return Ok(if outs.is_empty() { Value::Num(Matrix::empty()) } else { outs.remove(0) });
                    }
                }
                let b = self.eval(base, end_stack)?;
                if let Value::Func(_) = b {
                    let vals = self.eval_args(args)?;
                    let mut outs = self.call_value(&b, vals, 1)?;
                    if outs.is_empty() {
                        return Err("the function gives no value".into());
                    }
                    return Ok(outs.remove(0));
                }
                self.index_value(&b, args)?
            }
            Expr::Call(name, args) => {
                if let Some(var) = self.vars.get(name).cloned() {
                    if let Value::Func(_) = var {
                        let vals = self.eval_args(args)?;
                        let mut outs = self.call_value(&var, vals, 1)?;
                        if outs.is_empty() {
                            return Err(format!("{name} gives no value"));
                        }
                        return Ok(outs.remove(0));
                    }
                    self.index_value(&var, args)?
                } else {
                    let vals = self.eval_args(args)?;
                    let mut outs = self.call_function(name, vals, 1)?;
                    if outs.is_empty() {
                        return Err(format!("{name} gives no value to use here"));
                    }
                    outs.remove(0)
                }
            }
        })
    }

    /// `v(args)` for a value that is not a function.
    fn index_value(&mut self, v: &Value, args: &[Expr]) -> R<Value> {
        let (rows, cols) = v.dims();
        match v {
            Value::Num(m) => {
                let idx = self.eval_index(args, [rows, cols, m.len()])?;
                Ok(Value::Num(index(m, &idx)?))
            }
            Value::Cplx(m) => {
                let idx = self.eval_index(args, [rows, cols, m.len()])?;
                let re = index(&m.re(), &idx)?;
                let idx = self.eval_index(args, [rows, cols, m.len()])?;
                let im = index(&m.im(), &idx)?;
                Ok(CMatrix::from_parts(&re, &im).into_value())
            }
            Value::Str(s) => {
                let m = Matrix::row(s.chars().map(|ch| ch as u32 as f64).collect());
                let idx = self.eval_index(args, [rows, cols, m.len()])?;
                Ok(Value::str_from_chars(&index(&m, &idx)?))
            }
            Value::Cell(cl) => {
                let idx = self.eval_index(args, [cl.rows, cl.cols, cl.items.len()])?;
                let picks = cell_picks(cl, &idx)?;
                let n = picks.len();
                let items = picks.into_iter().map(|k| cl.items[k].clone()).collect();
                // C(rows, cols) keeps its shape; C(list) is a row or a column like C.
                let (r, c) = match idx.as_slice() {
                    [i, j] => (i.resolve(cl.rows).len(), j.resolve(cl.cols).len()),
                    _ if cl.rows == 1 => (1, n),
                    _ => (n, 1),
                };
                Ok(Value::Cell(Box::new(Cell { rows: r, cols: c, items })))
            }
            Value::Sys(s) => {
                let idx = self.eval_index(args, [rows, cols, rows * cols])?;
                let one = |i: &Index| match i {
                    Index::List(l, _) if l.len() == 1 => Ok(l[0]),
                    Index::All => Ok(0),
                    _ => Err("G(i, j) takes one output and one input".to_string()),
                };
                let (o, i) = match idx.len() {
                    2 => (one(&idx[0])?, one(&idx[1])?),
                    1 => (one(&idx[0])?, 0),
                    _ => return Err("G(i, j) takes one output and one input".into()),
                };
                Ok(Value::Sys(Box::new(s.channel(o, i)?)))
            }
            Value::Struct(_) => Ok(v.clone()),
            Value::Sym(s) => {
                // f(2) on a symbolic function of one variable: substitute.
                let vals = self.eval_args(args)?;
                crate::sym::call_sym(s, &vals)
            }
            Value::Func(_) => Err("internal: function in index_value".into()),
        }
    }
}

fn switch_match(v: &Value, case: &Value) -> bool {
    match (v, case) {
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Num(a), Value::Num(b)) => a.len() == 1 && b.len() == 1 && a.data[0] == b.data[0],
        _ => false,
    }
}

fn cell_set(cell: &mut Cell, (r, col): (usize, usize), v: Value) {
    if r >= cell.rows || col >= cell.cols {
        let nr = cell.rows.max(r + 1);
        let nc = cell.cols.max(col + 1);
        let mut items = vec![Value::Num(Matrix::empty()); nr * nc];
        for cc in 0..cell.cols {
            for rr in 0..cell.rows {
                items[cc * nr + rr] = cell.items[cc * cell.rows + rr].clone();
            }
        }
        *cell = Cell { rows: nr, cols: nc, items };
    }
    let rows = cell.rows;
    cell.items[col * rows + r] = v;
}

fn cell_picks(cl: &Cell, idx: &[Index]) -> R<Vec<usize>> {
    match idx.len() {
        1 => {
            let l = idx[0].resolve(cl.items.len());
            if l.iter().any(|k| *k >= cl.items.len()) {
                return Err(format!("index exceeds the {} cells", cl.items.len()));
            }
            Ok(l)
        }
        2 => {
            let rs = idx[0].resolve(cl.rows);
            let cs = idx[1].resolve(cl.cols);
            let mut out = Vec::new();
            for &col in &cs {
                for &r in &rs {
                    if r >= cl.rows || col >= cl.cols {
                        return Err("cell index out of bounds".into());
                    }
                    out.push(col * cl.rows + r);
                }
            }
            Ok(out)
        }
        _ => Err("cells take one or two indices".into()),
    }
}

/// The class of an object (a struct made by a constructor) when `name` is not one of its fields,
/// so it must be a method.
fn class_of(v: &Value, name: &str) -> Option<String> {
    match v {
        Value::Struct(f) if f.get(name).is_none() => match f.get("class__") {
            Some(Value::Str(c)) => Some(c.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn field(v: &Value, f: &str) -> R<Value> {
    match v {
        Value::Struct(m) => m.get(f).cloned().ok_or_else(|| format!("the struct has no field '{f}'")),
        Value::Sys(s) => crate::mlang::builtins_ctrl::sys_field(s, f),
        other => Err(format!("a {} has no fields", other.type_name())),
    }
}

fn unary(op: &str, v: Value) -> R<Value> {
    Ok(match v {
        Value::Sys(s) if op == "-" => Value::Sys(Box::new(s.neg()?)),
        Value::Sys(s) if op == "+" => Value::Sys(s),
        Value::Sym(s) => crate::sym::unary(op, &s)?,
        Value::Cplx(m) => match op {
            "-" => Value::Cplx(m.map(|x| -x)),
            "+" => Value::Cplx(m),
            _ => Value::Num(Matrix::logical(m.rows, m.cols, m.data.iter().map(|x| b(x.is_zero())).collect())),
        },
        other => {
            let a = num(other)?;
            match op {
                "-" => Value::Num(a.map(|v| -v)),
                "+" => Value::Num(a),
                _ => Value::Num(Matrix::logical(a.rows, a.cols, a.data.iter().map(|&v| b(v == 0.0)).collect())),
            }
        }
    })
}

/// A binary operator on any two values: systems, symbolic expressions, complex or real numbers.
pub fn binary_values(op: &str, lv: Value, rv: Value) -> R<Value> {
    if matches!(lv, Value::Sym(_)) || matches!(rv, Value::Sym(_)) {
        return crate::sym::binary(op, &lv, &rv);
    }
    if matches!(lv, Value::Sys(_)) || matches!(rv, Value::Sys(_)) {
        return crate::mlang::builtins_ctrl::sys_binary(op, lv, rv);
    }
    if let (Value::Str(a), Value::Str(bb)) = (&lv, &rv)
        && (op == "==" || op == "~=")
        && a.chars().count() != bb.chars().count()
    {
        return Ok(Value::Num(Matrix::logical(1, 1, vec![b(op == "~=")])));
    }
    if matches!(lv, Value::Cplx(_)) || matches!(rv, Value::Cplx(_)) {
        return cbinary(op, &cnum(lv)?, &cnum(rv)?);
    }
    let a = num(lv)?;
    let bm = num(rv)?;
    // Powers that leave the reals: (-8)^(1/3), [-1 4].^0.5.
    if (op == ".^" || (op == "^" && a.is_scalar() && bm.is_scalar())) && a.data.iter().any(|v| *v < 0.0) && bm.data.iter().any(|v| v.fract() != 0.0) {
        return cbinary(op, &CMatrix::from_real(&a), &CMatrix::from_real(&bm));
    }
    Ok(Value::Num(binary(op, &a, &bm)?))
}

fn cbinary(op: &str, a: &CMatrix, bm: &CMatrix) -> R<Value> {
    let cmp = |f: fn(C, C) -> bool| -> R<Value> {
        let m = complex::broadcast(a, bm, |x, y| C::real(b(f(x, y))), op)?;
        let mut r = m.re();
        r.logical = true;
        Ok(Value::Num(r))
    };
    let out = match op {
        "+" => complex::broadcast(a, bm, |x, y| x + y, op)?,
        "-" => complex::broadcast(a, bm, |x, y| x - y, op)?,
        ".*" => complex::broadcast(a, bm, |x, y| x * y, op)?,
        "./" => complex::broadcast(a, bm, |x, y| x / y, op)?,
        ".\\" => complex::broadcast(a, bm, |x, y| y / x, op)?,
        ".^" => complex::broadcast(a, bm, |x, y| x.powc(y), op)?,
        "*" => complex::matmul(a, bm)?,
        "/" => {
            if bm.is_scalar() {
                complex::broadcast(a, bm, |x, y| x / y, op)?
            } else {
                complex::matmul(a, &complex::inverse(bm)?)?
            }
        }
        "\\" => {
            if a.is_scalar() {
                complex::broadcast(a, bm, |x, y| y / x, op)?
            } else {
                complex::solve(a, bm)?
            }
        }
        "^" => {
            if a.is_scalar() && bm.is_scalar() {
                CMatrix::scalar(a.data[0].powc(bm.data[0]))
            } else if bm.is_scalar() && a.rows == a.cols && bm.data[0].im == 0.0 && bm.data[0].re.fract() == 0.0 {
                let p = bm.data[0].re as i64;
                let mut base = if p < 0 { complex::inverse(a)? } else { a.clone() };
                let mut acc = CMatrix::new(a.rows, a.cols, vec![C::default(); a.len()]);
                for k in 0..a.rows {
                    acc.set(k, k, c(1.0, 0.0));
                }
                let mut n = p.unsigned_abs();
                while n > 0 {
                    if n & 1 == 1 {
                        acc = complex::matmul(&acc, &base)?;
                    }
                    base = complex::matmul(&base, &base)?;
                    n >>= 1;
                }
                acc
            } else {
                return Err("operator ^ needs a square matrix and a whole-number power (use .^ for each element)".into());
            }
        }
        "==" => return cmp(|x, y| x == y),
        "~=" => return cmp(|x, y| x != y),
        "<" => return cmp(|x, y| x.re < y.re),
        "<=" => return cmp(|x, y| x.re <= y.re),
        ">" => return cmp(|x, y| x.re > y.re),
        ">=" => return cmp(|x, y| x.re >= y.re),
        "&" => return cmp(|x, y| !x.is_zero() && !y.is_zero()),
        "|" => return cmp(|x, y| !x.is_zero() || !y.is_zero()),
        _ => return Err(format!("operator {op} is not supported for complex numbers")),
    };
    Ok(out.into_value())
}

/// `[a b; c d]` of any values: numbers (real or complex), text, systems (as a MIMO system),
/// symbolic expressions (as a symbolic matrix is not supported: only one).
pub(crate) fn concat(rows: Vec<Vec<Value>>) -> R<Value> {
    let all: Vec<&Value> = rows.iter().flatten().collect();
    if all.is_empty() {
        return Ok(Value::Num(Matrix::empty()));
    }
    if all.len() == 1 && !matches!(all[0], Value::Str(_)) {
        return Ok(all[0].clone());
    }
    if all.iter().all(|v| matches!(v, Value::Str(_))) && rows.len() == 1 {
        return Ok(Value::Str(all.iter().map(|v| v.to_string()).collect()));
    }
    if all.iter().any(|v| matches!(v, Value::Cell(_))) {
        let mut items = Vec::new();
        let mut cols = 0;
        for v in &rows[0] {
            match v {
                Value::Cell(cl) => {
                    items.extend(cl.items.iter().cloned());
                    cols += cl.cols;
                }
                other => {
                    items.push((*other).clone());
                    cols += 1;
                }
            }
        }
        return Ok(Value::Cell(Box::new(Cell { rows: 1, cols, items })));
    }
    if all.iter().any(|v| matches!(v, Value::Sys(_) | Value::Sym(_) | Value::Struct(_) | Value::Func(_))) {
        if all.iter().any(|v| matches!(v, Value::Sym(_))) {
            return crate::sym::concat(&rows);
        }
        return crate::mlang::builtins_ctrl::sys_concat(&rows);
    }
    let complex = all.iter().any(|v| matches!(v, Value::Cplx(_)));
    let mut built_re: Vec<Matrix> = Vec::new();
    let mut built_im: Vec<Matrix> = Vec::new();
    for row in rows {
        let mut re = Vec::new();
        let mut im = Vec::new();
        for v in row {
            let cm = cnum(v)?;
            re.push(cm.re());
            im.push(cm.im());
        }
        built_re.push(hcat(&re)?);
        built_im.push(hcat(&im)?);
    }
    let re = vcat(&built_re)?;
    if !complex {
        return Ok(Value::Num(re));
    }
    let im = vcat(&built_im)?;
    Ok(CMatrix::from_parts(&re, &im).into_value())
}

fn at(line: usize, m: String) -> String {
    if m.starts_with("line ") { m } else { format!("line {line}: {m}") }
}

pub(crate) fn b(v: bool) -> f64 {
    if v { 1.0 } else { 0.0 }
}

pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Num(m) => !m.is_empty() && m.data.iter().all(|&x| x != 0.0 && !x.is_nan()),
        Value::Cplx(m) => !m.is_empty() && m.data.iter().all(|x| !x.is_zero()),
        Value::Str(s) => !s.is_empty(),
        Value::Cell(c) => !c.items.is_empty(),
        Value::Sym(_) | Value::Sys(_) | Value::Struct(_) | Value::Func(_) => true,
    }
}

pub(crate) fn num(v: Value) -> R<Matrix> {
    match v {
        Value::Num(m) => Ok(m),
        Value::Str(s) => Ok(Matrix::row(s.chars().map(|c| c as u32 as f64).collect())),
        Value::Cplx(_) => Err("this function doesn't take complex numbers (use real(), imag() or abs() first)".into()),
        Value::Sym(s) => s
            .to_number()
            .map(Matrix::scalar)
            .ok_or_else(|| "a symbolic expression with variables can't be used as a number here (use subs or double)".to_string()),
        other => Err(format!("expected numbers, got a {}", other.type_name())),
    }
}

/// Any numeric value as a complex matrix.
pub(crate) fn cnum(v: Value) -> R<CMatrix> {
    match v {
        Value::Cplx(m) => Ok(m),
        other => Ok(CMatrix::from_real(&num(other)?)),
    }
}

pub(crate) fn scalar(v: &Value, what: &str) -> R<f64> {
    match v {
        Value::Num(m) if !m.is_empty() => Ok(m.data[0]),
        Value::Sym(s) => s.to_number().ok_or_else(|| format!("the {what} must be a number")),
        _ => Err(format!("the {what} must be a number")),
    }
}

pub(crate) fn range(a: f64, s: f64, z: f64) -> R<Matrix> {
    if s == 0.0 || (z - a) / s < 0.0 || !a.is_finite() || !z.is_finite() {
        return Ok(Matrix::new(1, 0, Vec::new()));
    }
    let n = ((z - a) / s + 1e-10).floor() as usize + 1;
    if n > 50_000_000 {
        return Err("range too long".into());
    }
    Ok(Matrix::row((0..n).map(|k| a + k as f64 * s).collect()))
}

pub(crate) fn hcat(parts: &[Matrix]) -> R<Matrix> {
    let parts: Vec<&Matrix> = parts.iter().filter(|m| !m.is_empty()).collect();
    let Some(first) = parts.first() else { return Ok(Matrix::empty()) };
    let rows = first.rows;
    if parts.iter().any(|m| m.rows != rows) {
        return Err("horizontal dimensions mismatch: the parts of a row need the same number of rows".into());
    }
    let mut data = Vec::new();
    let mut cols = 0;
    for m in parts {
        data.extend_from_slice(&m.data);
        cols += m.cols;
    }
    Ok(Matrix::new(rows, cols, data))
}

pub(crate) fn vcat(parts: &[Matrix]) -> R<Matrix> {
    let parts: Vec<&Matrix> = parts.iter().filter(|m| !m.is_empty()).collect();
    let Some(first) = parts.first() else { return Ok(Matrix::empty()) };
    let cols = first.cols;
    if parts.iter().any(|m| m.cols != cols) {
        return Err("vertical dimensions mismatch: every row needs the same number of columns".into());
    }
    let rows: usize = parts.iter().map(|m| m.rows).sum();
    let mut out = Matrix::filled(rows, cols, 0.0);
    let mut r0 = 0;
    for m in parts {
        for r in 0..m.rows {
            for c in 0..cols {
                out.set(r0 + r, c, m.get(r, c));
            }
        }
        r0 += m.rows;
    }
    Ok(out)
}

/// Element by element, with a scalar or a size-1 dimension stretched to fit the other side.
pub(crate) fn broadcast(a: &Matrix, bm: &Matrix, f: impl Fn(f64, f64) -> f64, op: &str) -> R<Matrix> {
    let rows = if a.rows == bm.rows || bm.rows == 1 {
        a.rows
    } else if a.rows == 1 {
        bm.rows
    } else {
        0
    };
    let cols = if a.cols == bm.cols || bm.cols == 1 {
        a.cols
    } else if a.cols == 1 {
        bm.cols
    } else {
        0
    };
    let ok_r = a.rows == bm.rows || a.rows == 1 || bm.rows == 1;
    let ok_c = a.cols == bm.cols || a.cols == 1 || bm.cols == 1;
    if !ok_r || !ok_c {
        return Err(format!("operator {op}: sizes {}x{} and {}x{} don't match", a.rows, a.cols, bm.rows, bm.cols));
    }
    let mut out = Matrix::filled(rows, cols, 0.0);
    for c in 0..cols {
        for r in 0..rows {
            let x = a.get(if a.rows == 1 { 0 } else { r }, if a.cols == 1 { 0 } else { c });
            let y = bm.get(if bm.rows == 1 { 0 } else { r }, if bm.cols == 1 { 0 } else { c });
            out.set(r, c, f(x, y));
        }
    }
    Ok(out)
}

pub(crate) fn matmul(a: &Matrix, bm: &Matrix) -> R<Matrix> {
    if a.is_scalar() || bm.is_scalar() {
        return broadcast(a, bm, |x, y| x * y, "*");
    }
    if a.cols != bm.rows {
        return Err(format!("operator *: inner sizes don't match ({}x{} times {}x{})", a.rows, a.cols, bm.rows, bm.cols));
    }
    let mut out = Matrix::filled(a.rows, bm.cols, 0.0);
    for c in 0..bm.cols {
        for k in 0..a.cols {
            let y = bm.get(k, c);
            if y == 0.0 {
                continue;
            }
            for r in 0..a.rows {
                let v = out.get(r, c) + a.get(r, k) * y;
                out.set(r, c, v);
            }
        }
    }
    Ok(out)
}

pub(crate) fn binary(op: &str, a: &Matrix, bm: &Matrix) -> R<Matrix> {
    let cmp = |f: fn(f64, f64) -> bool| -> R<Matrix> {
        let mut m = broadcast(a, bm, |x, y| b(f(x, y)), op)?;
        m.logical = true;
        Ok(m)
    };
    match op {
        "+" => broadcast(a, bm, |x, y| x + y, op),
        "-" => broadcast(a, bm, |x, y| x - y, op),
        ".*" => broadcast(a, bm, |x, y| x * y, op),
        "./" => broadcast(a, bm, |x, y| x / y, op),
        ".^" => broadcast(a, bm, f64::powf, op),
        "*" => matmul(a, bm),
        "\\" => {
            if a.is_scalar() {
                broadcast(a, bm, |x, y| y / x, op)
            } else {
                super::linalg::solve_ls(a, bm)
            }
        }
        ".\\" => broadcast(a, bm, |x, y| y / x, op),
        "/" => {
            if bm.is_scalar() {
                broadcast(a, bm, |x, y| x / y, op)
            } else {
                // A / B = (B' \ A')'
                Ok(super::linalg::solve_ls(&bm.transpose(), &a.transpose())?.transpose())
            }
        }
        "^" => {
            if a.is_scalar() && bm.is_scalar() {
                Ok(Matrix::scalar(a.data[0].powf(bm.data[0])))
            } else if bm.is_scalar() && a.rows == a.cols {
                let p = bm.data[0];
                if p != p.trunc() {
                    return Err("matrix ^ needs a whole-number power (use .^ for each element)".into());
                }
                let mut base = if p < 0.0 { super::linalg::inverse(a)? } else { a.clone() };
                let mut n = p.abs() as u64;
                let mut acc = Matrix::identity(a.rows);
                while n > 0 {
                    if n & 1 == 1 {
                        acc = matmul(&acc, &base)?;
                    }
                    base = matmul(&base, &base)?;
                    n >>= 1;
                }
                Ok(acc)
            } else {
                Err("operator ^ needs a square matrix and a scalar power (use .^ for each element)".into())
            }
        }
        "==" => cmp(|x, y| x == y),
        "~=" => cmp(|x, y| x != y),
        "<" => cmp(|x, y| x < y),
        "<=" => cmp(|x, y| x <= y),
        ">" => cmp(|x, y| x > y),
        ">=" => cmp(|x, y| x >= y),
        "&" => cmp(|x, y| x != 0.0 && y != 0.0),
        "|" => cmp(|x, y| x != 0.0 || y != 0.0),
        _ => Err(format!("operator {op} is not supported")),
    }
}

/// One index argument: every element, a list of 1-based positions, or a mask.
#[derive(Debug)]
pub enum Index {
    All,
    List(Vec<usize>, (usize, usize)),
}

impl Index {
    pub(crate) fn from_matrix(m: &Matrix) -> R<Index> {
        if m.logical {
            let list: Vec<usize> = m.data.iter().enumerate().filter(|(_, v)| **v != 0.0).map(|(k, _)| k).collect();
            let n = list.len();
            let shape = if m.rows == 1 { (1, n) } else { (n, 1) };
            return Ok(Index::List(list, shape));
        }
        let mut list = Vec::with_capacity(m.len());
        for &v in &m.data {
            if v < 1.0 || v != v.trunc() {
                return Err(format!("index {} is out of bounds; indices start at 1 and are whole numbers", super::value::Value::scalar(v)));
            }
            list.push(v as usize - 1);
        }
        Ok(Index::List(list, (m.rows, m.cols)))
    }
    pub(crate) fn resolve(&self, size: usize) -> Vec<usize> {
        match self {
            Index::All => (0..size).collect(),
            Index::List(l, _) => l.clone(),
        }
    }
}

pub(crate) fn index(m: &Matrix, idx: &[Index]) -> R<Matrix> {
    match idx.len() {
        0 => Ok(m.clone()),
        1 => {
            let list = idx[0].resolve(m.len());
            let mut data = Vec::with_capacity(list.len());
            for &k in &list {
                match m.data.get(k) {
                    Some(v) => data.push(*v),
                    None => return Err(format!("index ({}) out of bound; value {} out of bound {}", k + 1, k + 1, m.len())),
                }
            }
            let n = data.len();
            let out = match &idx[0] {
                Index::All => Matrix::new(n, 1, data),
                Index::List(_, (r, c)) => {
                    if m.is_vector() && !(*r > 1 && *c > 1) {
                        if m.rows == 1 { Matrix::new(1, n, data) } else { Matrix::new(n, 1, data) }
                    } else {
                        Matrix::new(*r, *c, data)
                    }
                }
            };
            Ok(out)
        }
        2 => {
            let rs = idx[0].resolve(m.rows);
            let cs = idx[1].resolve(m.cols);
            let mut out = Matrix::filled(rs.len(), cs.len(), 0.0);
            for (j, &c) in cs.iter().enumerate() {
                for (i, &r) in rs.iter().enumerate() {
                    if r >= m.rows || c >= m.cols {
                        return Err(format!("index ({},{}) out of bound {}x{}", r + 1, c + 1, m.rows, m.cols));
                    }
                    out.set(i, j, m.get(r, c));
                }
            }
            Ok(out)
        }
        _ => {
            // Arrays have two dimensions here; a response array 1x1xN is kept as a vector, so
            // `mag(1,1,k)` reads its k-th value, and trailing 1s or `:` are accepted.
            let one = |i: &Index, size: usize| match i {
                Index::All => size == 1,
                Index::List(l, _) => l.len() == 1 && l[0] == 0,
            };
            let last = idx.len() - 1;
            if idx[2..].iter().all(|i| one(i, 1)) {
                return index(m, &idx[..2]);
            }
            if (m.rows == 1 || m.cols == 1) && idx[..last].iter().all(|i| one(i, 1)) {
                return index(m, &idx[last..]);
            }
            Err("arrays with more than two dimensions aren't supported".into())
        }
    }
}

/// Starts the error an `input` gives when it has no answer yet; the prompt follows it.
pub const INPUT_MARK: &str = "\u{1}input:";

pub(crate) fn assign_index(m: &mut Matrix, idx: &[Index], rhs: &Matrix) -> R<()> {
    // Deleting: A(i) = [] or A(:, j) = []
    if rhs.is_empty() {
        return delete(m, idx);
    }
    match idx.len() {
        1 => {
            let list = idx[0].resolve(m.len());
            if !rhs.is_scalar() && rhs.len() != list.len() {
                return Err(format!("=: {} elements on the left, {} on the right", list.len(), rhs.len()));
            }
            if let Some(&max) = list.iter().max()
                && max >= m.len()
            {
                if m.is_empty() || m.rows == 1 {
                    m.grow(1, max + 1);
                } else if m.cols == 1 {
                    m.grow(max + 1, 1);
                } else {
                    return Err("A(I) = X: X can't grow a matrix by a single index".into());
                }
            }
            for (k, &p) in list.iter().enumerate() {
                m.data[p] = if rhs.is_scalar() { rhs.data[0] } else { rhs.data[k] };
            }
            Ok(())
        }
        2 => {
            let rs = idx[0].resolve(if m.is_empty() && matches!(idx[0], Index::All) { rhs.rows } else { m.rows });
            let cs = idx[1].resolve(if m.is_empty() && matches!(idx[1], Index::All) { rhs.cols } else { m.cols });
            if !rhs.is_scalar() && (rhs.len() != rs.len() * cs.len()) {
                return Err(format!("=: a {}x{} block can't take a {}x{} value", rs.len(), cs.len(), rhs.rows, rhs.cols));
            }
            let max_r = rs.iter().max().map_or(0, |v| v + 1);
            let max_c = cs.iter().max().map_or(0, |v| v + 1);
            m.grow(max_r, max_c);
            let mut k = 0;
            for &c in &cs {
                for &r in &rs {
                    m.set(r, c, if rhs.is_scalar() { rhs.data[0] } else { rhs.data[k] });
                    k += 1;
                }
            }
            Ok(())
        }
        _ => Err("only one or two indices are supported".into()),
    }
}

fn delete(m: &mut Matrix, idx: &[Index]) -> R<()> {
    match idx.len() {
        1 => {
            let drop = idx[0].resolve(m.len());
            let keep: Vec<f64> = m.data.iter().enumerate().filter(|(k, _)| !drop.contains(k)).map(|(_, v)| *v).collect();
            let n = keep.len();
            *m = if m.cols == 1 && m.rows > 1 { Matrix::new(n, 1, keep) } else { Matrix::new(1, n, keep) };
            Ok(())
        }
        2 => {
            if matches!(idx[0], Index::All) {
                let drop = idx[1].resolve(m.cols);
                let cols: Vec<usize> = (0..m.cols).filter(|c| !drop.contains(c)).collect();
                let mut out = Matrix::filled(m.rows, cols.len(), 0.0);
                for (j, &c) in cols.iter().enumerate() {
                    for r in 0..m.rows {
                        out.set(r, j, m.get(r, c));
                    }
                }
                *m = out;
                Ok(())
            } else if matches!(idx[1], Index::All) {
                let drop = idx[0].resolve(m.rows);
                let rows: Vec<usize> = (0..m.rows).filter(|r| !drop.contains(r)).collect();
                let mut out = Matrix::filled(rows.len(), m.cols, 0.0);
                for c in 0..m.cols {
                    for (i, &r) in rows.iter().enumerate() {
                        out.set(i, c, m.get(r, c));
                    }
                }
                *m = out;
                Ok(())
            } else {
                Err("a null assignment can only delete whole rows or columns".into())
            }
        }
        _ => Err("only one or two indices are supported".into()),
    }
}

/// The text of a file as scripts are saved by different programs: UTF-8, with or without its
/// mark at the start, or the one-byte Western European encoding older Windows programs use;
/// line ends become plain new lines.
pub fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&b| match b {
                // The part of Windows-1252 that differs from Latin-1 and turns up in text.
                0x80 => '€',
                0x85 => '…',
                0x91 | 0x92 => '\'',
                0x93 | 0x94 => '"',
                0x96 | 0x97 => '-',
                other => other as char,
            })
            .collect(),
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

//! What scripts written for the desktop programs lean on beyond the mathematics: angles in
//! degrees, text matching, handles of figures and axes that are passed around, and the dialog
//! and control functions, which here ask in the command window or say that they don't exist.

use std::rc::Rc;

use super::builtins::{arg_m, arg_s, arg_str};
use super::builtins_more::{add_series, cell_of, plot_axes};
use super::interp::{INPUT_MARK, Interp, R, Series};
use super::value::{Fields, Matrix, Value};
use crate::sym::{Ex, Sym};

pub const NAMES: &[&str] = &[
    "sind",
    "cosd",
    "tand",
    "asind",
    "acosd",
    "atand",
    "atan2d",
    "strcmpi",
    "strncmp",
    "strncmpi",
    "startsWith",
    "endsWith",
    "split",
    "str2sym",
    "regexp",
    "regexprep",
    "axes",
    "gca",
    "gcf",
    "cla",
    "clf",
    "uicontrol",
    "inputdlg",
    "errordlg",
    "warndlg",
    "msgbox",
    "helpdlg",
    "patch",
    "quiver",
    "ishandle",
    "isgraphics",
];

/// Functions that draw on or set up axes, and may take the axes as their first argument.
const ON_AXES: &[&str] = &[
    "plot", "axis", "grid", "xlabel", "ylabel", "title", "hold", "cla", "legend", "text", "quiver", "xlim", "ylim", "line", "patch", "stem",
    "stairs", "bar", "scatter", "fill", "area", "semilogx", "semilogy", "loglog", "plot3", "box", "zlabel", "view", "colormap",
];

fn handle(class: &str) -> Value {
    handle_with(class, Vec::new())
}

/// A graphics handle, with the properties it keeps (a control remembers its initial value).
fn handle_with(class: &str, props: Vec<(String, Value)>) -> Value {
    let mut f = Fields::new();
    f.insert("class__".into(), Value::Str(class.into()));
    for (k, v) in props {
        f.insert(k, v);
    }
    Value::Struct(Box::new(f))
}

/// The control id a uicontrol handle carries, if any.
fn control_id(v: &Value) -> Option<usize> {
    match v {
        Value::Struct(f) => match f.get("__id") {
            Some(Value::Num(m)) if !m.is_empty() => Some(m.data[0] as usize),
            _ => None,
        },
        _ => None,
    }
}

fn handle_class(v: &Value) -> Option<&str> {
    match v {
        Value::Struct(f) => match f.get("class__") {
            Some(Value::Str(c)) if matches!(c.as_str(), "axes" | "figure" | "uicontrol" | "graphics") => Some(c.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn truth(v: bool) -> Vec<Value> {
    vec![Value::Num(Matrix::logical(1, 1, vec![f64::from(u8::from(v))]))]
}

fn text_items(v: &Value) -> Vec<String> {
    match v {
        Value::Cell(c) => c.items.iter().map(ToString::to_string).collect(),
        other => vec![other.to_string()],
    }
}

/// The pattern as the regular-expression library writes it: named groups `(?<n>…)` and the
/// rest of the common syntax are the same.
fn pattern(p: &str) -> R<regex_lite::Regex> {
    regex_lite::Regex::new(p).map_err(|e| format!("regexp: the pattern '{p}' is not valid ({e})"))
}

fn regexp(args: &[Value], nout: usize) -> R<Vec<Value>> {
    let text = arg_str(args, 0).ok_or("regexp: the first argument is the text")?;
    let re = pattern(&arg_str(args, 1).ok_or("regexp: the second argument is the pattern")?)?;
    let options: Vec<String> = args.iter().skip(2).map(ToString::to_string).collect();
    let once = options.iter().any(|o| o == "once");
    let chars_before = |byte: usize| text[..byte].chars().count() as f64;
    let tokens_of = |c: &regex_lite::Captures| {
        let items: Vec<Value> = if c.len() > 1 {
            (1..c.len()).map(|k| Value::Str(c.get(k).map_or(String::new(), |m| m.as_str().to_string()))).collect()
        } else {
            vec![Value::Str(c.get(0).map_or(String::new(), |m| m.as_str().to_string()))]
        };
        cell_of(items, false)
    };
    let caps: Vec<regex_lite::Captures> = re.captures_iter(&text).collect();
    let one = |what: &str| -> R<Value> {
        Ok(match what {
            "tokens" => match (once, caps.first()) {
                (true, Some(c)) => tokens_of(c),
                (true, None) => cell_of(Vec::new(), false),
                _ => cell_of(caps.iter().map(tokens_of).collect(), false),
            },
            "match" => match (once, caps.first()) {
                (true, Some(c)) => Value::Str(c[0].to_string()),
                (true, None) => Value::Str(String::new()),
                _ => cell_of(caps.iter().map(|c| Value::Str(c[0].to_string())).collect(), false),
            },
            "start" | "end" => {
                let at: Vec<f64> = caps
                    .iter()
                    .filter_map(|c| c.get(0))
                    .map(|m| if what == "start" { chars_before(m.start()) + 1.0 } else { chars_before(m.end()) })
                    .collect();
                Value::Num(Matrix::row(if once { at.into_iter().take(1).collect() } else { at }))
            }
            "names" => {
                let mut f = Fields::new();
                if let Some(c) = caps.first() {
                    for name in re.capture_names().flatten() {
                        f.insert(name.to_string(), Value::Str(c.name(name).map_or(String::new(), |m| m.as_str().to_string())));
                    }
                }
                Value::Struct(Box::new(f))
            }
            other => {
                return Err(format!(
                    "regexp: the option '{other}' isn't supported (there are 'tokens', 'match', 'names', 'start', 'end' and 'once')"
                ));
            }
        })
    };
    let wanted: Vec<&str> = options.iter().map(String::as_str).filter(|o| *o != "once").collect();
    if wanted.is_empty() {
        // Without options: where each match starts, where it ends, and so on.
        let order = ["start", "end", "tokenExtents", "match", "tokens", "names"];
        return order.iter().take(nout.max(1)).map(|w| if *w == "tokenExtents" { Ok(cell_of(Vec::new(), false)) } else { one(w) }).collect();
    }
    wanted.into_iter().map(one).collect()
}

/// Text as a symbolic expression: every name in it is a symbol, whatever the workspace holds.
fn str2sym(it: &mut Interp, text: &str) -> R<Value> {
    let chars: Vec<char> = text.chars().collect();
    let mut names: Vec<String> = Vec::new();
    let mut k = 0;
    while k < chars.len() {
        if chars[k].is_alphabetic() || chars[k] == '_' {
            let start = k;
            while k < chars.len() && (chars[k].is_alphanumeric() || chars[k] == '_') {
                k += 1;
            }
            let word: String = chars[start..k].iter().collect();
            let mut after = k;
            while after < chars.len() && chars[after] == ' ' {
                after += 1;
            }
            let called = after < chars.len() && chars[after] == '(';
            let constant = matches!(word.as_str(), "pi" | "i" | "j" | "Inf" | "inf" | "NaN" | "nan");
            if !called && !constant && !names.contains(&word) {
                names.push(word);
            }
        } else if chars[k].is_ascii_digit() {
            // A number, with its exponent: 1e3 is not the name e3.
            while k < chars.len() && (chars[k].is_alphanumeric() || chars[k] == '.') {
                k += 1;
            }
        } else {
            k += 1;
        }
    }
    let saved: Vec<(String, Option<Value>)> = names.iter().map(|n| (n.clone(), it.vars.get(n).cloned())).collect();
    for n in &names {
        it.vars.insert(n.clone(), Value::Sym(Rc::new(Sym(Ex::Var(n.clone())))));
    }
    let out = it.eval_value(text);
    for (n, v) in saved {
        match v {
            Some(v) => it.vars.insert(n, v),
            None => it.vars.remove(&n),
        };
    }
    match out.map_err(|e| format!("str2sym: {e}"))? {
        Value::Num(m) if m.is_scalar() => Ok(Value::Sym(Rc::new(Sym(Ex::Num(m.data[0]))))),
        other => Ok(other),
    }
}

/// A colour argument (`'r'`, `'blue'`, `[1 0.5 0]`) as the letter the plots use.
fn colour(v: &Value) -> Option<char> {
    match v {
        Value::Str(s) => match s.as_str() {
            "red" => Some('r'),
            "green" => Some('g'),
            "blue" => Some('b'),
            "black" => Some('k'),
            "cyan" => Some('c'),
            "magenta" => Some('m'),
            "yellow" => Some('y'),
            one if one.chars().count() == 1 => one.chars().next(),
            _ => None,
        },
        Value::Num(m) if m.len() == 3 => {
            // The nearest of the letters.
            let table = [
                ('r', [1.0, 0.0, 0.0]),
                ('g', [0.0, 0.6, 0.0]),
                ('b', [0.0, 0.0, 1.0]),
                ('k', [0.0, 0.0, 0.0]),
                ('y', [1.0, 0.6, 0.0]),
                ('m', [1.0, 0.0, 1.0]),
                ('c', [0.0, 1.0, 1.0]),
            ];
            table
                .iter()
                .min_by(|a, b| {
                    let d = |t: &[f64; 3]| (0..3).map(|k| (t[k] - m.data[k]).powi(2)).sum::<f64>();
                    d(&a.1).total_cmp(&d(&b.1))
                })
                .map(|t| t.0)
        }
        _ => None,
    }
}

fn line(x: Vec<f64>, y: Vec<f64>, color: Option<char>) -> Series {
    Series { x, y, label: None, color, dashed: false, marker: None, line: true, style: Default::default(), guide: false, rgb: None, width: None }
}

/// A `'Position', [x y w h]` pair among the arguments.
fn named_pos(args: &[Value]) -> Option<[f64; 4]> {
    let v = args.windows(2).find(|w| matches!(&w[0], Value::Str(k) if k == "Position")).map(|w| &w[1])?;
    match v {
        Value::Num(m) if m.len() == 4 => Some([m.data[0], m.data[1], m.data[2], m.data[3]]),
        _ => None,
    }
}

/// `get`/`set` on a control, acting on its entry in `it.controls`.
fn control_get_set(it: &mut Interp, name: &str, id: usize, args: &[Value]) -> R<Vec<Value>> {
    if name == "get" {
        let prop = arg_str(args, 1).unwrap_or_default();
        let c = it.controls.get(id).ok_or("get: the control no longer exists")?;
        return Ok(vec![match prop.as_str() {
            "Value" => Value::scalar(c.value),
            "Min" => Value::scalar(c.min),
            "Max" => Value::scalar(c.max),
            "Style" => Value::Str(c.style.clone()),
            "String" if c.style == "popupmenu" => cell_of(c.strings.iter().cloned().map(Value::Str).collect(), true),
            "String" => Value::Str(c.strings.first().cloned().unwrap_or_default()),
            _ => Value::Str(String::new()),
        }]);
    }
    // set(h, prop, val, prop, val, …)
    for pair in args[1..].chunks(2) {
        let [Value::Str(prop), v] = pair else { continue };
        let Some(c) = it.controls.get_mut(id) else { continue };
        match prop.as_str() {
            "Value" => {
                if let Value::Num(m) = v
                    && let Some(x) = m.data.first()
                {
                    c.value = *x;
                }
            }
            "Min" => {
                if let Value::Num(m) = v {
                    c.min = m.data.first().copied().unwrap_or(c.min);
                }
            }
            "Max" => {
                if let Value::Num(m) = v {
                    c.max = m.data.first().copied().unwrap_or(c.max);
                }
            }
            "String" => c.strings = text_items(v),
            "Visible" => c.visible = !matches!(v, Value::Str(s) if s == "off"),
            _ => {}
        }
    }
    Ok(Vec::new())
}

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    // plot(ax, …), grid(ax, 'on'): there is one set of axes at a time, so the handle is dropped.
    if ON_AXES.contains(&name)
        && let Some(first) = args.first()
        && handle_class(first).is_some()
    {
        return Some(super::builtins::call(it, name, &args[1..], nout));
    }
    // figure('Name', …) and h = figure.
    if name == "figure" && (nout > 0 || args.iter().any(|a| matches!(a, Value::Str(_)) || handle_class(a).is_some())) {
        let numbers: Vec<Value> = args.iter().take(1).filter(|a| matches!(a, Value::Num(_))).cloned().collect();
        return Some(
            super::builtins_more::call(it, "figure", &numbers, 0)
                .unwrap_or(Ok(Vec::new()))
                .map(|_| if nout > 0 { vec![handle("figure")] } else { Vec::new() }),
        );
    }
    if matches!(name, "set" | "get") && args.first().is_some_and(|a| control_id(a).is_some() || handle_class(a).is_some()) {
        // A control's value lives in it.controls, so get and set act on the same thing.
        if let Some(id) = args.first().and_then(control_id) {
            return Some(control_get_set(it, name, id, args));
        }
        // Figures and axes keep nothing here.
        return Some(if name == "get" { Ok(vec![Value::Str(String::new())]) } else { Ok(Vec::new()) });
    }
    if matches!(name, "delete" | "close" | "uistack" | "uiwait" | "waitfor") && args.first().is_some_and(|a| handle_class(a).is_some()) {
        return Some(Ok(Vec::new()));
    }
    NAMES.contains(&name).then(|| inner(it, name, args, nout))
}

fn inner(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    match name {
        "sind" | "cosd" | "tand" => {
            let m = arg_m(args, 0, f)?;
            Ok(vec![Value::Num(m.map(|d| {
                // Exact at the multiples of 90 degrees, where the radians are not.
                let r = d.rem_euclid(360.0);
                let (s, c) = if r == 0.0 {
                    (0.0, 1.0)
                } else if r == 90.0 {
                    (1.0, 0.0)
                } else if r == 180.0 {
                    (0.0, -1.0)
                } else if r == 270.0 {
                    (-1.0, 0.0)
                } else {
                    (r.to_radians().sin(), r.to_radians().cos())
                };
                match name {
                    "sind" => s,
                    "cosd" => c,
                    _ => s / c,
                }
            }))])
        }
        "asind" | "acosd" | "atand" => {
            let m = arg_m(args, 0, f)?;
            if name != "atand" && m.data.iter().any(|v| v.abs() > 1.0) {
                return Err(format!("{f}: the value must be between -1 and 1 (complex angles aren't given)"));
            }
            Ok(vec![Value::Num(m.map(|v| {
                match name {
                    "asind" => v.asin(),
                    "acosd" => v.acos(),
                    _ => v.atan(),
                }
                .to_degrees()
            }))])
        }
        "atan2d" => {
            let (y, x) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?);
            if y.len() == x.len() {
                let mut out = y.clone();
                for (o, xv) in out.data.iter_mut().zip(&x.data) {
                    *o = o.atan2(*xv).to_degrees();
                }
                Ok(vec![Value::Num(out)])
            } else if x.is_scalar() {
                Ok(vec![Value::Num(y.map(|v| v.atan2(x.data[0]).to_degrees()))])
            } else if y.is_scalar() {
                Ok(vec![Value::Num(x.map(|v| y.data[0].atan2(v).to_degrees()))])
            } else {
                Err("atan2d: the two arguments must have the same size".into())
            }
        }
        "strcmpi" | "strncmp" | "strncmpi" => {
            let fold = name.ends_with('i');
            let n = if name.starts_with("strn") { Some(arg_s(args, 2, f)? as usize) } else { None };
            let same = |a: &str, b: &str| {
                let cut = |s: &str| -> Option<String> {
                    let s: String = match n {
                        Some(n) if s.chars().count() < n => return None,
                        Some(n) => s.chars().take(n).collect(),
                        None => s.to_string(),
                    };
                    Some(if fold { s.to_lowercase() } else { s })
                };
                matches!((cut(a), cut(b)), (Some(x), Some(y)) if x == y)
            };
            match (args.first(), args.get(1)) {
                (Some(Value::Str(a)), Some(Value::Str(b))) => Ok(truth(same(a, b))),
                (Some(Value::Cell(c)), Some(Value::Str(s))) | (Some(Value::Str(s)), Some(Value::Cell(c))) => {
                    let data = c.items.iter().map(|v| f64::from(u8::from(matches!(v, Value::Str(t) if same(t, s))))).collect();
                    Ok(vec![Value::Num(Matrix::logical(c.rows, c.cols, data))])
                }
                _ => Ok(truth(false)),
            }
        }
        "startsWith" | "endsWith" => {
            let (s, pats) = (arg_str(args, 0).unwrap_or_default(), args.get(1).map(text_items).unwrap_or_default());
            Ok(truth(pats.iter().any(|p| if name == "startsWith" { s.starts_with(p.as_str()) } else { s.ends_with(p.as_str()) })))
        }
        "split" => {
            let s = arg_str(args, 0).ok_or("split: the first argument is the text")?;
            let d = arg_str(args, 1).unwrap_or_else(|| " ".into());
            let parts: Vec<Value> = s.split(d.as_str()).map(|p| Value::Str(p.to_string())).collect();
            Ok(vec![cell_of(parts, true)])
        }
        "str2sym" => Ok(vec![str2sym(it, &arg_str(args, 0).ok_or("str2sym: needs text, as in str2sym('x^2 + a')")?)?]),
        "regexp" => regexp(args, nout),
        "regexprep" => {
            let text = arg_str(args, 0).ok_or("regexprep: the first argument is the text")?;
            let re = pattern(&arg_str(args, 1).ok_or("regexprep: the second argument is the pattern")?)?;
            let with = arg_str(args, 2).unwrap_or_default();
            // $1 in the replacement is written ${1} for the library, so that $1a is group 1.
            let mut rep = String::new();
            let mut chars = with.chars().peekable();
            while let Some(ch) = chars.next() {
                if ch == '$' && chars.peek().is_some_and(char::is_ascii_digit) {
                    rep.push_str("${");
                    while let Some(d) = chars.peek().copied().filter(char::is_ascii_digit) {
                        rep.push(d);
                        chars.next();
                    }
                    rep.push('}');
                } else {
                    rep.push(ch);
                }
            }
            Ok(vec![Value::Str(re.replace_all(&text, rep.as_str()).into_owned())])
        }
        "axes" | "gca" => {
            if it.current_fig.is_none() {
                super::builtins_more::call(it, "figure", &[], 0).unwrap_or(Ok(Vec::new()))?;
            }
            if let Some(pos) = named_pos(args)
                && let Some(k) = it.current_fig
                && let Some(fig) = it.figures.get_mut(k)
            {
                fig.axes_pos = Some(pos);
            }
            Ok(vec![handle("axes")])
        }
        "gcf" => Ok(vec![handle("figure")]),
        "ishandle" | "isgraphics" => Ok(truth(args.first().is_some_and(|a| handle_class(a).is_some()))),
        "cla" | "clf" => {
            if it.current_fig.is_some() {
                let ax = plot_axes(it);
                ax.series.clear();
                ax.notes.clear();
            }
            Ok(Vec::new())
        }
        "uicontrol" => {
            use crate::mlang::interp::Control;
            if it.current_fig.is_none() {
                super::builtins_more::call(it, "figure", &[], 0).unwrap_or(Ok(Vec::new()))?;
            }
            let figure = it.current_fig.unwrap_or(0);
            let named = |key: &str| args.windows(2).find(|w| matches!(&w[0], Value::Str(k) if k == key)).map(|w| w[1].clone());
            let num = |key: &str, d: f64| named(key).and_then(|v| if let Value::Num(m) = v { m.data.first().copied() } else { None }).unwrap_or(d);
            let style = named("Style").map(|v| v.to_string()).unwrap_or_else(|| "pushbutton".into());
            let strings = named("String").map(|v| text_items(&v)).unwrap_or_default();
            // A pop-up menu selects its first item by default (MATLAB), others default to Min.
            let default_value = if style == "popupmenu" { 1.0 } else { num("Min", 0.0) };
            let ctrl = Control {
                style,
                pos: named_pos(args).unwrap_or([0.0, 0.0, 0.1, 0.05]),
                value: num("Value", default_value),
                min: num("Min", 0.0),
                max: num("Max", 1.0),
                strings,
                callback: named("Callback").filter(|v| matches!(v, Value::Func(_))),
                figure,
                visible: !matches!(named("Visible"), Some(Value::Str(s)) if s == "off"),
            };
            let id = it.controls.len();
            it.controls.push(ctrl);
            if let Some(fig) = it.figures.get_mut(figure) {
                fig.control_ids.push(id);
            }
            let mut f = Fields::new();
            f.insert("class__".into(), Value::Str("uicontrol".into()));
            f.insert("__id".into(), Value::scalar(id as f64));
            Ok(vec![Value::Struct(Box::new(f))])
        }
        "inputdlg" => {
            // The questions of the dialog are asked one by one, as input(…, 's') does.
            let prompts = args.first().map(text_items).unwrap_or_default();
            let defaults = args.get(3).map(text_items).unwrap_or_default();
            let mut answers = Vec::new();
            for (k, p) in prompts.iter().enumerate() {
                let Some(a) = it.input_answers.pop_front() else {
                    return Err(format!("{INPUT_MARK}{p} "));
                };
                answers.push(Value::Str(if a.trim().is_empty() { defaults.get(k).cloned().unwrap_or_default() } else { a }));
            }
            Ok(vec![cell_of(answers, true)])
        }
        "errordlg" | "warndlg" | "msgbox" | "helpdlg" => {
            it.out.push_str(&format!("{}\n", arg_str(args, 0).unwrap_or_default()));
            Ok(Vec::new())
        }
        "patch" => {
            // patch('XData', x, 'YData', y, …) or patch(x, y, colour): the outline, closed.
            let named = |key: &str| args.windows(2).find(|w| matches!(&w[0], Value::Str(k) if k == key)).map(|w| w[1].clone());
            let (x, y) = match (named("XData"), named("YData")) {
                (Some(x), Some(y)) => (x, y),
                _ => (
                    args.first().cloned().ok_or("patch: needs the x and the y of the corners")?,
                    args.get(1).cloned().ok_or("patch: needs the y of the corners")?,
                ),
            };
            let (mut x, mut y) = (arg_m(&[x], 0, f)?.data, arg_m(&[y], 0, f)?.data);
            if x.len() != y.len() || x.is_empty() {
                return Err("patch: x and y must have the same number of corners".into());
            }
            x.push(x[0]);
            y.push(y[0]);
            let color = named("EdgeColor").or_else(|| named("FaceColor")).or_else(|| args.get(2).cloned()).and_then(|c| colour(&c));
            add_series(it, vec![line(x, y, color)]);
            Ok(Vec::new())
        }
        "quiver" => {
            // quiver(x, y, u, v, scale, colour): an arrow from each (x, y), drawn as a segment.
            let (x, y, u, v) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?, arg_m(args, 2, f)?, arg_m(args, 3, f)?);
            if x.len() != y.len() || x.len() != u.len() || x.len() != v.len() {
                return Err("quiver: x, y, u and v must have the same size".into());
            }
            let scale = match args.get(4) {
                Some(Value::Num(m)) if m.is_scalar() && m.data[0] > 0.0 => m.data[0],
                _ => 1.0,
            };
            let color = args.iter().skip(4).find_map(|a| if matches!(a, Value::Str(_)) { colour(a) } else { None });
            let mut out = Vec::new();
            for (((x0, y0), du), dv) in x.data.iter().copied().zip(y.data.iter().copied()).zip(&u.data).zip(&v.data) {
                let (x1, y1) = (x0 + scale * du, y0 + scale * dv);
                // The head: two short strokes back from the tip.
                let (dx, dy) = (x1 - x0, y1 - y0);
                let (bx, by) = (x1 - 0.25 * dx, y1 - 0.25 * dy);
                out.push(line(vec![x0, x1, bx - 0.12 * dy, x1, bx + 0.12 * dy], vec![y0, y1, by + 0.12 * dx, y1, by - 0.12 * dx], color));
            }
            let held = it.hold;
            it.hold = true;
            add_series(it, out);
            it.hold = held;
            Ok(Vec::new())
        }
        _ => Err(format!("'{name}' is not defined")),
    }
}

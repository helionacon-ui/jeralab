//! Built-in functions and commands. Each takes evaluated arguments and the number of outputs asked
//! for, and returns its outputs (none for a command such as `disp` or `plot`).

use super::interp::{Figure, Interp, R, Series, b, num, range, scalar};
use super::linalg;
use super::value::{Matrix, Value};

const NAMES: &[&str] = &[
    "pi",
    "e",
    "Inf",
    "inf",
    "NaN",
    "nan",
    "eps",
    "true",
    "false",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    "exp",
    "log",
    "log10",
    "log2",
    "sqrt",
    "abs",
    "floor",
    "ceil",
    "round",
    "fix",
    "sign",
    "atan2",
    "mod",
    "rem",
    "hypot",
    "power",
    "size",
    "numel",
    "length",
    "rows",
    "columns",
    "isempty",
    "isscalar",
    "isvector",
    "zeros",
    "ones",
    "eye",
    "rand",
    "randn",
    "linspace",
    "logspace",
    "colon",
    "sum",
    "prod",
    "cumsum",
    "cumprod",
    "max",
    "min",
    "mean",
    "median",
    "std",
    "var",
    "sort",
    "find",
    "any",
    "all",
    "transpose",
    "inv",
    "det",
    "trace",
    "rank",
    "norm",
    "diag",
    "reshape",
    "repmat",
    "fliplr",
    "flipud",
    "dot",
    "cross",
    "kron",
    "polyval",
    "polyfit",
    "roots",
    "conv",
    "deconv",
    "poly",
    "disp",
    "display",
    "fprintf",
    "printf",
    "sprintf",
    "num2str",
    "mat2str",
    "str2num",
    "str2double",
    "strcat",
    "upper",
    "lower",
    "strcmp",
    "isnumeric",
    "ischar",
    "numel",
    "plot",
    "stairs",
    "stem",
    "title",
    "xlabel",
    "ylabel",
    "legend",
    "grid",
    "hold",
    "figure",
    "clf",
    "close",
    "axis",
    "clc",
    "clear",
    "format",
    "who",
    "whos",
    "exist",
    "isfield",
    "error",
    "warning",
    "step",
    "impulse",
    "lsim",
    "tic",
    "toc",
    "floor",
    "nnz",
    "fix",
    "deg2rad",
    "rad2deg",
    "idivide",
    "factorial",
    "nchoosek",
    "primes",
    "isprime",
    "gcd",
    "lcm",
    "trapz",
    "diff",
    "interp1",
    "abs",
    "numel",
    "isrow",
    "iscolumn",
    "ismember",
    "unique",
    "mean",
    "cumtrapz",
    "double",
    "logical",
    "int32",
    "uint8",
    "floor",
    "help",
    "version",
    "ver",
];

pub fn exists(name: &str) -> bool {
    NAMES.contains(&name)
}

fn m1(v: f64) -> Vec<Value> {
    vec![Value::scalar(v)]
}

fn nm(m: Matrix) -> Vec<Value> {
    vec![Value::Num(m)]
}

fn arg_m(args: &[Value], k: usize, f: &str) -> R<Matrix> {
    match args.get(k) {
        Some(v) => num(v.clone()),
        None => Err(format!("{f}: needs at least {} argument(s)", k + 1)),
    }
}

fn arg_s(args: &[Value], k: usize, f: &str) -> R<f64> {
    match args.get(k) {
        Some(v) => scalar(v, &format!("argument {} of {f}", k + 1)),
        None => Err(format!("{f}: needs at least {} argument(s)", k + 1)),
    }
}

fn arg_str(args: &[Value], k: usize) -> Option<String> {
    match args.get(k) {
        Some(Value::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Size arguments of zeros/ones/rand: (), (n), (r, c) or ([r c]).
fn dims(args: &[Value], f: &str) -> R<(usize, usize)> {
    let to =
        |v: f64| -> R<usize> { if v < 0.0 || v != v.trunc() || v > 1e8 { Err(format!("{f}: sizes must be whole numbers")) } else { Ok(v as usize) } };
    let (r, c) = match args.len() {
        0 => (1, 1),
        1 => {
            let m = arg_m(args, 0, f)?;
            if m.len() >= 2 { (to(m.data[0])?, to(m.data[1])?) } else { (to(arg_s(args, 0, f)?)?, to(arg_s(args, 0, f)?)?) }
        }
        _ => (to(arg_s(args, 0, f)?)?, to(arg_s(args, 1, f)?)?),
    };
    if r.saturating_mul(c) > 50_000_000 {
        return Err(format!("{f}: matrix too large"));
    }
    Ok((r, c))
}

/// Applies `f` down each column (or along a vector), as sum/max/mean do.
fn reduce(m: &Matrix, f: impl Fn(&[f64]) -> f64) -> Matrix {
    if m.is_vector() {
        return Matrix::scalar(f(&m.data));
    }
    let mut out = Vec::with_capacity(m.cols);
    for c in 0..m.cols {
        out.push(f(&m.data[c * m.rows..(c + 1) * m.rows]));
    }
    Matrix::row(out)
}

fn cumulative(m: &Matrix, f: impl Fn(f64, f64) -> f64) -> Matrix {
    let mut out = m.clone();
    out.logical = false;
    let (len, groups) = if m.is_vector() { (m.len(), 1) } else { (m.rows, m.cols) };
    for g in 0..groups {
        for k in 1..len {
            let p = g * len + k;
            out.data[p] = f(out.data[p - 1], out.data[p]);
        }
    }
    out
}

fn extreme(args: &[Value], nout: usize, f: &str, better: fn(f64, f64) -> bool) -> R<Vec<Value>> {
    let a = arg_m(args, 0, f)?;
    if args.len() >= 2 {
        let bm = arg_m(args, 1, f)?;
        if !bm.is_empty() {
            return Ok(nm(super::interp::broadcast(&a, &bm, |x, y| if better(y, x) { y } else { x }, f)?));
        }
    }
    if a.is_empty() {
        return Ok(vec![Value::Num(Matrix::empty()), Value::Num(Matrix::empty())]);
    }
    let pick = |s: &[f64]| -> (f64, usize) {
        let mut best = (f64::NAN, 0);
        for (k, &v) in s.iter().enumerate() {
            if !v.is_nan() && (best.0.is_nan() || better(v, best.0)) {
                best = (v, k);
            }
        }
        best
    };
    if a.is_vector() {
        let (v, k) = pick(&a.data);
        return Ok(vec![Value::scalar(v), Value::scalar(k as f64 + 1.0)]);
    }
    let mut vals = Vec::new();
    let mut idx = Vec::new();
    for c in 0..a.cols {
        let (v, k) = pick(&a.data[c * a.rows..(c + 1) * a.rows]);
        vals.push(v);
        idx.push(k as f64 + 1.0);
    }
    let _ = nout;
    Ok(vec![Value::Num(Matrix::row(vals)), Value::Num(Matrix::row(idx))])
}

/// printf-style formatting: %d %i %u %f %e %g %s %c %x %%, with flags, width and precision.
pub fn format(fmt: &str, args: &[Value]) -> R<String> {
    let fmt = unescape(fmt);
    // Every argument's elements, in order; the format repeats until they are used up.
    enum Item {
        N(f64),
        S(String),
    }
    let mut items: Vec<Item> = Vec::new();
    for a in args {
        match a {
            Value::Num(m) => items.extend(m.data.iter().map(|v| Item::N(*v))),
            Value::Str(s) => items.push(Item::S(s.clone())),
        }
    }
    let chars: Vec<char> = fmt.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    let has_spec = fmt.replace("%%", "").contains('%');
    loop {
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c != '%' {
                out.push(c);
                i += 1;
                continue;
            }
            if chars.get(i + 1) == Some(&'%') {
                out.push('%');
                i += 2;
                continue;
            }
            let start = i;
            i += 1;
            while i < chars.len() && "-+ 0#.0123456789".contains(chars[i]) {
                i += 1;
            }
            let Some(&conv) = chars.get(i) else { break };
            i += 1;
            let spec: String = chars[start + 1..i - 1].iter().collect();
            let (flags, rest): (String, String) = {
                let f: String = spec.chars().take_while(|c| "-+ 0#".contains(*c)).collect();
                (f.clone(), spec[f.len()..].to_string())
            };
            let (width, prec) = match rest.split_once('.') {
                Some((w, p)) => (w.parse::<usize>().ok(), p.parse::<usize>().ok().or(Some(0))),
                None => (rest.parse::<usize>().ok(), None),
            };
            if k >= items.len() && !items.is_empty() {
                // Out of arguments part-way through a repeat: stop here.
                return Ok(out);
            }
            let text = match (conv, items.get(k)) {
                (_, None) => String::new(),
                ('s', Some(Item::S(s))) => s.clone(),
                ('s', Some(Item::N(v))) => short(*v),
                ('c', Some(Item::N(v))) => char::from_u32(*v as u32).map(String::from).unwrap_or_default(),
                ('c', Some(Item::S(s))) => s.clone(),
                (_, Some(Item::S(s))) => s.clone(),
                ('d' | 'i' | 'u', Some(Item::N(v))) => {
                    if v.fract() == 0.0 && v.is_finite() {
                        let s = format!("{}", *v as i64);
                        if flags.contains('+') && *v >= 0.0 { format!("+{s}") } else { s }
                    } else {
                        short(*v)
                    }
                }
                ('x', Some(Item::N(v))) => format!("{:x}", *v as i64),
                ('f', Some(Item::N(v))) => {
                    let s = format!("{:.*}", prec.unwrap_or(6), v);
                    if flags.contains('+') && *v >= 0.0 { format!("+{s}") } else { s }
                }
                ('e', Some(Item::N(v))) => sci(*v, prec.unwrap_or(6)),
                ('g', Some(Item::N(v))) => general(*v, prec.unwrap_or(6)),
                (other, _) => return Err(format!("format %{other} is not supported")),
            };
            if items.get(k).is_some() {
                k += 1;
            }
            let w = width.unwrap_or(0);
            let len = text.chars().count();
            if len < w {
                let pad = w - len;
                if flags.contains('-') {
                    out.push_str(&text);
                    out.push_str(&" ".repeat(pad));
                } else if flags.contains('0') && conv != 's' {
                    let (sign, digits) = if text.starts_with('-') || text.starts_with('+') { text.split_at(1) } else { ("", text.as_str()) };
                    out.push_str(sign);
                    out.push_str(&"0".repeat(pad));
                    out.push_str(digits);
                } else {
                    out.push_str(&" ".repeat(pad));
                    out.push_str(&text);
                }
            } else {
                out.push_str(&text);
            }
        }
        if !has_spec || k >= items.len() {
            break;
        }
    }
    Ok(out)
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('r') => {}
                Some('"') => out.push('"'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn sci(v: f64, p: usize) -> String {
    let s = format!("{v:.p$e}");
    // Rust writes 1.5e2; the language writes 1.5e+02.
    match s.split_once('e') {
        Some((m, e)) => {
            let (sign, d) = if let Some(d) = e.strip_prefix('-') { ('-', d) } else { ('+', e) };
            format!("{m}e{sign}{d:0>2}")
        }
        None => s,
    }
}

fn general(v: f64, p: usize) -> String {
    if v == 0.0 || !v.is_finite() {
        return short(v);
    }
    let p = p.max(1);
    let exp = v.abs().log10().floor() as i32;
    if exp < -4 || exp >= p as i32 {
        let s = sci(v, p - 1);
        match s.split_once('e') {
            Some((m, e)) => format!("{}e{e}", trim_zeros(m)),
            None => s,
        }
    } else {
        let decimals = (p as i32 - 1 - exp).max(0) as usize;
        trim_zeros(&format!("{v:.decimals$}"))
    }
}

fn trim_zeros(s: &str) -> String {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
}

/// A number as num2str writes it: up to 4 decimals, no trailing zeros.
pub fn short(v: f64) -> String {
    if v.is_nan() {
        "NaN".into()
    } else if v.is_infinite() {
        if v > 0.0 { "Inf".into() } else { "-Inf".into() }
    } else if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        general(v, 5)
    }
}

/// Plot arguments: y | x, y | x, y, fmt | x1, y1, x2, y2, …
fn plot_series(args: &[Value]) -> R<Vec<Series>> {
    let mut out = Vec::new();
    let mut k = 0;
    let mut pending: Vec<Matrix> = Vec::new();
    let flush = |pending: &mut Vec<Matrix>, fmt: Option<&str>, out: &mut Vec<Series>| -> R<()> {
        if pending.is_empty() {
            return Ok(());
        }
        let (x, y) = if pending.len() == 1 {
            let y = pending.remove(0);
            (Matrix::row((1..=y.len().max(if y.is_vector() { 0 } else { y.rows })).map(|v| v as f64).collect()), y)
        } else {
            let y = pending.remove(1);
            let x = pending.remove(0);
            (x, y)
        };
        let (color, dashed) = match fmt {
            Some(f) => (f.chars().find(|c| "rgbcmykw".contains(*c)), f.contains("--") || f.contains(':')),
            None => (None, false),
        };
        // A matrix y draws one line per column.
        let ys: Vec<Vec<f64>> = if y.is_vector() {
            vec![y.data.clone()]
        } else if x.is_vector() && x.len() == y.cols && x.len() != y.rows {
            let t = y.transpose();
            (0..t.cols).map(|c| t.data[c * t.rows..(c + 1) * t.rows].to_vec()).collect()
        } else {
            (0..y.cols).map(|c| y.data[c * y.rows..(c + 1) * y.rows].to_vec()).collect()
        };
        for yv in ys {
            if x.len() != yv.len() {
                return Err(format!("plot: x has {} points but y has {}", x.len(), yv.len()));
            }
            out.push(Series { x: x.data.clone(), y: yv, label: None, color, dashed });
        }
        Ok(())
    };
    while k < args.len() {
        match &args[k] {
            Value::Str(f) => {
                let f = f.clone();
                flush(&mut pending, Some(&f), &mut out)?;
            }
            Value::Num(m) => {
                if pending.len() == 2 {
                    flush(&mut pending, None, &mut out)?;
                }
                pending.push(m.clone());
            }
        }
        k += 1;
    }
    flush(&mut pending, None, &mut out)?;
    Ok(out)
}

fn figure_mut(it: &mut Interp) -> &mut Figure {
    let idx = match it.current_fig {
        Some(i) if i < it.figures.len() => i,
        _ => {
            it.figures.push(Figure::default());
            it.figures.len() - 1
        }
    };
    it.current_fig = Some(idx);
    &mut it.figures[idx]
}

fn on_off(args: &[Value], current: bool) -> bool {
    match arg_str(args, 0).as_deref() {
        Some("on") => true,
        Some("off") => false,
        _ => !current,
    }
}

fn polyval(p: &Matrix, x: &Matrix) -> Matrix {
    x.map(|xv| p.data.iter().fold(0.0, |acc, c| acc * xv + c))
}

fn conv(a: &[f64], bb: &[f64]) -> Vec<f64> {
    if a.is_empty() || bb.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0.0; a.len() + bb.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in bb.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

fn rng_next(it: &mut Interp) -> f64 {
    // xorshift64*: a uniform number in [0, 1).
    let mut x = it.rng;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    it.rng = x;
    (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
}

fn lti_args(args: &[Value], f: &str) -> R<(Vec<f64>, Vec<f64>, Option<f64>)> {
    let n = arg_m(args, 0, f)?;
    let d = arg_m(args, 1, &format!("{f} (numerator and denominator, as in {f}(num, den))"))?;
    let t = if args.len() > 2 { Some(arg_m(args, 2, f)?) } else { None };
    let t_end = t.map(|t| t.data.last().copied().unwrap_or(10.0));
    Ok((n.data, d.data, t_end))
}

fn response_cmd(it: &mut Interp, args: &[Value], nout: usize, f: &str) -> R<Vec<Value>> {
    let (n, d, t_end) = lti_args(args, f)?;
    let t_end = t_end.unwrap_or_else(|| crate::lti::settle_time(&d));
    let dt = t_end / 1000.0;
    let (ts, ys) = match f {
        "impulse" => {
            // The impulse response is the step response of s·G(s).
            let mut ns = n.clone();
            ns.push(0.0);
            crate::lti::response(&ns, &d, |_| 1.0, t_end, dt)?
        }
        _ => crate::lti::response(&n, &d, |_| 1.0, t_end, dt)?,
    };
    let y = Matrix::new(ys.len(), 1, ys);
    let t = Matrix::new(ts.len(), 1, ts);
    if nout >= 2 {
        return Ok(vec![Value::Num(y), Value::Num(t)]);
    }
    let fig = {
        if !it.hold {
            it.current_fig = None;
        }
        figure_mut(it)
    };
    fig.series.push(Series { x: t.data, y: y.data, label: None, color: None, dashed: false });
    fig.title = if f == "impulse" { "Respuesta al impulso".into() } else { "Respuesta al escalón".into() };
    fig.xlabel = "Tiempo (s)".into();
    fig.ylabel = "Amplitud".into();
    fig.grid = true;
    Ok(Vec::new())
}

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    let unary = |g: fn(f64) -> f64| -> R<Vec<Value>> { Ok(nm(arg_m(args, 0, f)?.map(g))) };
    match name {
        "pi" => Ok(m1(std::f64::consts::PI)),
        "e" => Ok(m1(std::f64::consts::E)),
        "Inf" | "inf" => Ok(m1(f64::INFINITY)),
        "NaN" | "nan" => Ok(m1(f64::NAN)),
        "eps" => Ok(m1(f64::EPSILON)),
        "true" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![1.0]))]),
        "false" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![0.0]))]),
        "sin" => unary(f64::sin),
        "cos" => unary(f64::cos),
        "tan" => unary(f64::tan),
        "asin" => unary(f64::asin),
        "acos" => unary(f64::acos),
        "atan" => unary(f64::atan),
        "sinh" => unary(f64::sinh),
        "cosh" => unary(f64::cosh),
        "tanh" => unary(f64::tanh),
        "exp" => unary(f64::exp),
        "log" => unary(f64::ln),
        "log10" => unary(f64::log10),
        "log2" => unary(f64::log2),
        "sqrt" => {
            let m = arg_m(args, 0, f)?;
            if m.data.iter().any(|v| *v < 0.0) {
                return Err("sqrt of a negative number gives a complex result, which is not supported yet".into());
            }
            Ok(nm(m.map(f64::sqrt)))
        }
        "abs" => unary(f64::abs),
        "floor" => unary(f64::floor),
        "ceil" => unary(f64::ceil),
        "round" => unary(f64::round),
        "fix" => unary(f64::trunc),
        "double" | "int32" => unary(|v| v),
        "uint8" => unary(|v| v.round().clamp(0.0, 255.0)),
        "logical" => {
            let m = arg_m(args, 0, f)?;
            Ok(nm(Matrix::logical(m.rows, m.cols, m.data.iter().map(|v| b(*v != 0.0)).collect())))
        }
        "sign" => unary(|v| {
            if v > 0.0 {
                1.0
            } else if v < 0.0 {
                -1.0
            } else {
                0.0
            }
        }),
        "deg2rad" => unary(f64::to_radians),
        "rad2deg" => unary(f64::to_degrees),
        "factorial" => unary(|v| if v < 0.0 || v.fract() != 0.0 { f64::NAN } else { (1..=v as u64).fold(1.0, |a, k| a * k as f64) }),
        "isprime" => {
            let m = arg_m(args, 0, f)?;
            let is = |v: f64| v >= 2.0 && v.fract() == 0.0 && (2..=(v.sqrt() as u64)).all(|d| !(v as u64).is_multiple_of(d));
            Ok(nm(Matrix::logical(m.rows, m.cols, m.data.iter().map(|v| b(is(*v))).collect())))
        }
        "primes" => {
            let n = arg_s(args, 0, f)? as u64;
            Ok(nm(Matrix::row((2..=n).filter(|v| (2..=((*v as f64).sqrt() as u64)).all(|d| v % d != 0)).map(|v| v as f64).collect())))
        }
        "atan2" => Ok(nm(super::interp::broadcast(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?, f64::atan2, f)?)),
        "hypot" => Ok(nm(super::interp::broadcast(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?, f64::hypot, f)?)),
        "power" => Ok(nm(super::interp::broadcast(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?, f64::powf, f)?)),
        "mod" => {
            Ok(nm(super::interp::broadcast(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?, |x, y| if y == 0.0 { x } else { x - (x / y).floor() * y }, f)?))
        }
        "rem" | "idivide" => Ok(nm(super::interp::broadcast(
            &arg_m(args, 0, f)?,
            &arg_m(args, 1, f)?,
            if name == "rem" { |x: f64, y: f64| if y == 0.0 { x } else { x - (x / y).trunc() * y } } else { |x: f64, y: f64| (x / y).trunc() },
            f,
        )?)),
        "gcd" | "lcm" => {
            let g = |mut a: u64, mut bb: u64| {
                while bb != 0 {
                    (a, bb) = (bb, a % bb);
                }
                a
            };
            let lcm = name == "lcm";
            Ok(nm(super::interp::broadcast(
                &arg_m(args, 0, f)?,
                &arg_m(args, 1, f)?,
                move |x, y| {
                    let (a, bb) = (x.abs() as u64, y.abs() as u64);
                    let d = g(a, bb);
                    if lcm { a.checked_div(d).map_or(0.0, |q| (q * bb) as f64) } else { d as f64 }
                },
                f,
            )?))
        }
        "nchoosek" => {
            let n = arg_s(args, 0, f)?;
            let k = arg_s(args, 1, f)?;
            Ok(m1((0..k as u64).fold(1.0, |acc, i| acc * (n - i as f64) / (i as f64 + 1.0)).round()))
        }
        "size" => {
            let (r, c) = match args.first() {
                Some(Value::Str(s)) => (1, s.chars().count()),
                Some(v) => {
                    let m = num(v.clone())?;
                    (m.rows, m.cols)
                }
                None => return Err("size: needs an argument".into()),
            };
            if args.len() >= 2 {
                let d = arg_s(args, 1, f)?;
                return Ok(m1(if d == 1.0 {
                    r as f64
                } else if d == 2.0 {
                    c as f64
                } else {
                    1.0
                }));
            }
            if nout >= 2 {
                return Ok(vec![Value::scalar(r as f64), Value::scalar(c as f64)]);
            }
            Ok(nm(Matrix::row(vec![r as f64, c as f64])))
        }
        "numel" => {
            let m = arg_m(args, 0, f)?;
            Ok(m1(m.len() as f64))
        }
        "length" => {
            let m = arg_m(args, 0, f)?;
            Ok(m1(if m.is_empty() { 0.0 } else { m.rows.max(m.cols) as f64 }))
        }
        "rows" => Ok(m1(arg_m(args, 0, f)?.rows as f64)),
        "columns" => Ok(m1(arg_m(args, 0, f)?.cols as f64)),
        "isempty" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![b(arg_m(args, 0, f)?.is_empty())]))]),
        "isscalar" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![b(arg_m(args, 0, f)?.is_scalar())]))]),
        "isvector" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![b(arg_m(args, 0, f)?.is_vector())]))]),
        "isrow" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![b(arg_m(args, 0, f)?.rows == 1)]))]),
        "iscolumn" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![b(arg_m(args, 0, f)?.cols == 1)]))]),
        "isnumeric" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![b(matches!(args.first(), Some(Value::Num(_))))]))]),
        "ischar" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![b(matches!(args.first(), Some(Value::Str(_))))]))]),
        "zeros" => {
            let (r, c) = dims(args, f)?;
            Ok(nm(Matrix::filled(r, c, 0.0)))
        }
        "ones" => {
            let (r, c) = dims(args, f)?;
            Ok(nm(Matrix::filled(r, c, 1.0)))
        }
        "eye" => {
            let (r, c) = dims(args, f)?;
            let mut m = Matrix::filled(r, c, 0.0);
            for k in 0..r.min(c) {
                m.set(k, k, 1.0);
            }
            Ok(nm(m))
        }
        "rand" | "randn" => {
            let (r, c) = dims(args, f)?;
            let mut data = Vec::with_capacity(r * c);
            for _ in 0..r * c {
                data.push(if name == "rand" {
                    rng_next(it)
                } else {
                    // Box–Muller.
                    let u1 = rng_next(it).max(1e-300);
                    let u2 = rng_next(it);
                    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
                });
            }
            Ok(nm(Matrix::new(r, c, data)))
        }
        "linspace" | "logspace" => {
            let a = arg_s(args, 0, f)?;
            let z = arg_s(args, 1, f)?;
            let n = if args.len() > 2 {
                arg_s(args, 2, f)? as usize
            } else if name == "linspace" {
                100
            } else {
                50
            };
            let pts: Vec<f64> = (0..n).map(|k| if n == 1 { z } else { a + (z - a) * k as f64 / (n - 1) as f64 }).collect();
            Ok(nm(Matrix::row(if name == "logspace" { pts.into_iter().map(|v| 10f64.powf(v)).collect() } else { pts })))
        }
        "colon" => Ok(nm(range(arg_s(args, 0, f)?, if args.len() > 2 { arg_s(args, 1, f)? } else { 1.0 }, arg_s(args, args.len() - 1, f)?)?)),
        "sum" => Ok(nm(reduce(&arg_m(args, 0, f)?, |s| s.iter().sum()))),
        "prod" => Ok(nm(reduce(&arg_m(args, 0, f)?, |s| s.iter().product()))),
        "mean" => Ok(nm(reduce(&arg_m(args, 0, f)?, |s| s.iter().sum::<f64>() / s.len() as f64))),
        "median" => Ok(nm(reduce(&arg_m(args, 0, f)?, |s| {
            let mut v = s.to_vec();
            v.sort_by(f64::total_cmp);
            let n = v.len();
            if n == 0 {
                f64::NAN
            } else if n % 2 == 1 {
                v[n / 2]
            } else {
                (v[n / 2 - 1] + v[n / 2]) / 2.0
            }
        }))),
        "std" | "var" => {
            let is_std = name == "std";
            Ok(nm(reduce(&arg_m(args, 0, f)?, move |s| {
                let n = s.len() as f64;
                let mu = s.iter().sum::<f64>() / n;
                let v = s.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
                if is_std { v.sqrt() } else { v }
            })))
        }
        "nnz" => Ok(m1(arg_m(args, 0, f)?.data.iter().filter(|v| **v != 0.0).count() as f64)),
        "cumsum" => Ok(nm(cumulative(&arg_m(args, 0, f)?, |a, bb| a + bb))),
        "cumprod" => Ok(nm(cumulative(&arg_m(args, 0, f)?, |a, bb| a * bb))),
        "max" => extreme(args, nout, f, |a, bb| a > bb),
        "min" => extreme(args, nout, f, |a, bb| a < bb),
        "sort" => {
            let m = arg_m(args, 0, f)?;
            let desc = arg_str(args, 1).is_some_and(|s| s.eq_ignore_ascii_case("descend"));
            let mut idx: Vec<usize> = (0..m.len()).collect();
            if m.is_vector() {
                idx.sort_by(|&a, &bb| if desc { m.data[bb].total_cmp(&m.data[a]) } else { m.data[a].total_cmp(&m.data[bb]) });
                let sorted: Vec<f64> = idx.iter().map(|&k| m.data[k]).collect();
                let order: Vec<f64> = idx.iter().map(|&k| k as f64 + 1.0).collect();
                return Ok(vec![Value::Num(Matrix::new(m.rows, m.cols, sorted)), Value::Num(Matrix::new(m.rows, m.cols, order))]);
            }
            let mut out = m.clone();
            for c in 0..m.cols {
                let s = &mut out.data[c * m.rows..(c + 1) * m.rows];
                s.sort_by(|a, bb| if desc { bb.total_cmp(a) } else { a.total_cmp(bb) });
            }
            Ok(nm(out))
        }
        "unique" => {
            let m = arg_m(args, 0, f)?;
            let mut v = m.data.clone();
            v.sort_by(f64::total_cmp);
            v.dedup();
            Ok(nm(if m.cols == 1 && m.rows > 1 { Matrix::new(v.len(), 1, v) } else { Matrix::row(v) }))
        }
        "ismember" => {
            let a = arg_m(args, 0, f)?;
            let s = arg_m(args, 1, f)?;
            Ok(nm(Matrix::logical(a.rows, a.cols, a.data.iter().map(|v| b(s.data.contains(v))).collect())))
        }
        "find" => {
            let m = arg_m(args, 0, f)?;
            let k: Vec<f64> = m.data.iter().enumerate().filter(|(_, v)| **v != 0.0).map(|(k, _)| k as f64 + 1.0).collect();
            let n = k.len();
            Ok(nm(if m.rows == 1 { Matrix::row(k) } else { Matrix::new(n, 1, k) }))
        }
        "any" => {
            let m = arg_m(args, 0, f)?;
            let mut r = reduce(&m, |s| b(s.iter().any(|v| *v != 0.0)));
            r.logical = true;
            Ok(nm(r))
        }
        "all" => {
            let m = arg_m(args, 0, f)?;
            let mut r = reduce(&m, |s| b(s.iter().all(|v| *v != 0.0)));
            r.logical = true;
            Ok(nm(r))
        }
        "transpose" => Ok(nm(arg_m(args, 0, f)?.transpose())),
        "inv" => Ok(nm(linalg::inverse(&arg_m(args, 0, f)?)?)),
        "det" => Ok(m1(linalg::det(&arg_m(args, 0, f)?)?)),
        "trace" => {
            let m = arg_m(args, 0, f)?;
            Ok(m1((0..m.rows.min(m.cols)).map(|k| m.get(k, k)).sum()))
        }
        "rank" => {
            // Row echelon form with a tolerance.
            let mut m = arg_m(args, 0, f)?;
            let mut rank = 0;
            for c in 0..m.cols {
                if rank == m.rows {
                    break;
                }
                let p = (rank..m.rows).max_by(|&i, &j| m.get(i, c).abs().total_cmp(&m.get(j, c).abs())).unwrap_or(rank);
                if m.get(p, c).abs() < 1e-10 {
                    continue;
                }
                for cc in 0..m.cols {
                    let t = m.get(rank, cc);
                    m.set(rank, cc, m.get(p, cc));
                    m.set(p, cc, t);
                }
                for r in rank + 1..m.rows {
                    let k = m.get(r, c) / m.get(rank, c);
                    for cc in 0..m.cols {
                        m.set(r, cc, m.get(r, cc) - k * m.get(rank, cc));
                    }
                }
                rank += 1;
            }
            Ok(m1(rank as f64))
        }
        "norm" => {
            let m = arg_m(args, 0, f)?;
            if !m.is_vector() {
                return Err("norm: only vectors are supported yet".into());
            }
            let p = if args.len() > 1 { arg_s(args, 1, f)? } else { 2.0 };
            Ok(m1(if p.is_infinite() {
                m.data.iter().fold(0.0, |a, v| a.max(v.abs()))
            } else {
                m.data.iter().map(|v| v.abs().powf(p)).sum::<f64>().powf(1.0 / p)
            }))
        }
        "dot" => {
            let a = arg_m(args, 0, f)?;
            let bm = arg_m(args, 1, f)?;
            if a.len() != bm.len() {
                return Err("dot: the vectors must have the same length".into());
            }
            Ok(m1(a.data.iter().zip(&bm.data).map(|(x, y)| x * y).sum()))
        }
        "cross" => {
            let a = arg_m(args, 0, f)?;
            let c = arg_m(args, 1, f)?;
            if a.len() != 3 || c.len() != 3 {
                return Err("cross: both vectors need 3 elements".into());
            }
            let (x, y) = (&a.data, &c.data);
            let v = vec![x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
            Ok(nm(Matrix::new(a.rows, a.cols, v)))
        }
        "kron" => {
            let a = arg_m(args, 0, f)?;
            let c = arg_m(args, 1, f)?;
            let mut out = Matrix::filled(a.rows * c.rows, a.cols * c.cols, 0.0);
            for i in 0..a.rows {
                for j in 0..a.cols {
                    for k in 0..c.rows {
                        for l in 0..c.cols {
                            out.set(i * c.rows + k, j * c.cols + l, a.get(i, j) * c.get(k, l));
                        }
                    }
                }
            }
            Ok(nm(out))
        }
        "diag" => {
            let m = arg_m(args, 0, f)?;
            if m.is_vector() {
                let n = m.len();
                let mut out = Matrix::filled(n, n, 0.0);
                for (k, v) in m.data.iter().enumerate() {
                    out.set(k, k, *v);
                }
                Ok(nm(out))
            } else {
                let n = m.rows.min(m.cols);
                Ok(nm(Matrix::new(n, 1, (0..n).map(|k| m.get(k, k)).collect())))
            }
        }
        "reshape" => {
            let m = arg_m(args, 0, f)?;
            let (r, c) = dims(&args[1..], f)?;
            if r * c != m.len() {
                return Err(format!("reshape: can't reshape {}x{} into {r}x{c}", m.rows, m.cols));
            }
            Ok(nm(Matrix::new(r, c, m.data)))
        }
        "repmat" => {
            let m = arg_m(args, 0, f)?;
            let (rr, cc) = dims(&args[1..], f)?;
            let mut out = Matrix::filled(m.rows * rr, m.cols * cc, 0.0);
            for i in 0..out.rows {
                for j in 0..out.cols {
                    out.set(i, j, m.get(i % m.rows, j % m.cols));
                }
            }
            Ok(nm(out))
        }
        "fliplr" => {
            let m = arg_m(args, 0, f)?;
            let mut out = m.clone();
            for c in 0..m.cols {
                for r in 0..m.rows {
                    out.set(r, c, m.get(r, m.cols - 1 - c));
                }
            }
            Ok(nm(out))
        }
        "flipud" => {
            let m = arg_m(args, 0, f)?;
            let mut out = m.clone();
            for c in 0..m.cols {
                for r in 0..m.rows {
                    out.set(r, c, m.get(m.rows - 1 - r, c));
                }
            }
            Ok(nm(out))
        }
        "diff" => {
            let m = arg_m(args, 0, f)?;
            let d: Vec<f64> = m.data.windows(2).map(|w| w[1] - w[0]).collect();
            let n = d.len();
            Ok(nm(if m.cols == 1 { Matrix::new(n, 1, d) } else { Matrix::row(d) }))
        }
        "trapz" | "cumtrapz" => {
            let (x, y) = if args.len() >= 2 {
                (arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data)
            } else {
                let y = arg_m(args, 0, f)?.data;
                ((1..=y.len()).map(|v| v as f64).collect(), y)
            };
            if x.len() != y.len() {
                return Err(format!("{f}: x and y need the same length"));
            }
            let mut acc = 0.0;
            let mut cum = vec![0.0];
            for k in 1..x.len() {
                acc += (x[k] - x[k - 1]) * (y[k] + y[k - 1]) / 2.0;
                cum.push(acc);
            }
            Ok(if name == "trapz" { m1(acc) } else { nm(Matrix::row(cum)) })
        }
        "interp1" => {
            let x = arg_m(args, 0, f)?.data;
            let y = arg_m(args, 1, f)?.data;
            let q = arg_m(args, 2, f)?;
            Ok(nm(q.map(|v| {
                for k in 1..x.len() {
                    if (x[k - 1] <= v && v <= x[k]) || (x[k - 1] >= v && v >= x[k]) {
                        let t = if x[k] == x[k - 1] { 0.0 } else { (v - x[k - 1]) / (x[k] - x[k - 1]) };
                        return y[k - 1] + t * (y[k] - y[k - 1]);
                    }
                }
                f64::NAN
            })))
        }
        "polyval" => Ok(nm(polyval(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?))),
        "polyfit" => {
            let x = arg_m(args, 0, f)?.data;
            let y = arg_m(args, 1, f)?.data;
            let n = arg_s(args, 2, f)? as usize;
            // Least squares through the normal equations: (VᵀV) p = Vᵀy.
            let mut v = Matrix::filled(x.len(), n + 1, 0.0);
            for (i, xv) in x.iter().enumerate() {
                for j in 0..=n {
                    v.set(i, j, xv.powi((n - j) as i32));
                }
            }
            let vt = v.transpose();
            let a = super::interp::matmul(&vt, &v)?;
            let rhs = super::interp::matmul(&vt, &Matrix::new(y.len(), 1, y))?;
            let p = super::interp::matmul(&linalg::inverse(&a)?, &rhs)?;
            Ok(nm(p.transpose()))
        }
        "roots" => {
            let r = linalg::roots(&arg_m(args, 0, f)?.data);
            if r.iter().any(|(_, im)| *im != 0.0) {
                // No complex numbers yet: print them and return the real parts.
                let txt: Vec<String> =
                    r.iter()
                        .map(|(re, im)| {
                            if *im == 0.0 { short(*re) } else { format!("{} {} {}i", short(*re), if *im < 0.0 { '-' } else { '+' }, short(im.abs())) }
                        })
                        .collect();
                it.out.push_str(&format!("roots (complex, shown as text): {}\n", txt.join(",  ")));
                if nout == 0 {
                    return Ok(Vec::new());
                }
            }
            let n = r.len();
            Ok(nm(Matrix::new(n, 1, r.into_iter().map(|(re, _)| re).collect())))
        }
        "poly" => {
            let r = arg_m(args, 0, f)?;
            let mut p = vec![1.0];
            for v in &r.data {
                p = conv(&p, &[1.0, -v]);
            }
            Ok(nm(Matrix::row(p)))
        }
        "conv" => Ok(nm(Matrix::row(conv(&arg_m(args, 0, f)?.data, &arg_m(args, 1, f)?.data)))),
        "deconv" => {
            let y = arg_m(args, 0, f)?.data;
            let a = arg_m(args, 1, f)?.data;
            if a.is_empty() || a[0] == 0.0 {
                return Err("deconv: the divisor's first coefficient can't be zero".into());
            }
            if y.len() < a.len() {
                return Ok(vec![Value::scalar(0.0), Value::Num(Matrix::row(y))]);
            }
            let mut r = y.clone();
            let mut q = vec![0.0; y.len() - a.len() + 1];
            for i in 0..q.len() {
                q[i] = r[i] / a[0];
                for (j, av) in a.iter().enumerate() {
                    r[i + j] -= q[i] * av;
                }
            }
            Ok(vec![Value::Num(Matrix::row(q)), Value::Num(Matrix::row(r))])
        }
        "disp" | "display" => {
            match args.first() {
                Some(Value::Str(s)) => it.out.push_str(&format!("{s}\n")),
                Some(Value::Num(m)) => {
                    let s = format!("{m}");
                    it.out.push_str(s.trim_start_matches('\n'));
                    it.out.push('\n');
                }
                None => return Err("disp: needs an argument".into()),
            }
            Ok(Vec::new())
        }
        "fprintf" | "printf" => {
            let fmt = arg_str(args, 0).ok_or("fprintf: the first argument must be a format string")?;
            let s = format(&fmt, &args[1..])?;
            it.out.push_str(&s);
            Ok(Vec::new())
        }
        "sprintf" => {
            let fmt = arg_str(args, 0).ok_or("sprintf: the first argument must be a format string")?;
            Ok(vec![Value::Str(format(&fmt, &args[1..])?)])
        }
        "error" => {
            let fmt = arg_str(args, 0).unwrap_or_else(|| "error".into());
            Err(format(&fmt, &args[1..])?)
        }
        "warning" => {
            let fmt = arg_str(args, 0).unwrap_or_default();
            let s = format(&fmt, &args[1..])?;
            it.out.push_str(&format!("warning: {s}\n"));
            Ok(Vec::new())
        }
        "num2str" => match args.first() {
            Some(Value::Str(s)) => Ok(vec![Value::Str(s.clone())]),
            Some(Value::Num(m)) => {
                if args.len() > 1 {
                    if let Some(fmt) = arg_str(args, 1) {
                        return Ok(vec![Value::Str(format(&fmt, &args[..1])?)]);
                    }
                    let p = arg_s(args, 1, f)? as usize;
                    return Ok(vec![Value::Str(m.data.iter().map(|v| general(*v, p)).collect::<Vec<_>>().join("  "))]);
                }
                Ok(vec![Value::Str(m.data.iter().map(|v| short(*v)).collect::<Vec<_>>().join("  "))])
            }
            None => Err("num2str: needs an argument".into()),
        },
        "mat2str" => {
            let m = arg_m(args, 0, f)?;
            if m.is_scalar() {
                return Ok(vec![Value::Str(short(m.data[0]))]);
            }
            let rows: Vec<String> = (0..m.rows).map(|r| (0..m.cols).map(|c| short(m.get(r, c))).collect::<Vec<_>>().join(" ")).collect();
            Ok(vec![Value::Str(format!("[{}]", rows.join(";")))])
        }
        "str2num" | "str2double" => {
            let s = arg_str(args, 0).ok_or(format!("{f}: needs text"))?;
            if name == "str2double" {
                return Ok(m1(s.trim().parse().unwrap_or(f64::NAN)));
            }
            let mut sub = Interp::new();
            Ok(nm(sub.eval_str(&s)?))
        }
        "strcat" => Ok(vec![Value::Str(args.iter().map(|a| a.to_string()).collect())]),
        "upper" => Ok(vec![Value::Str(arg_str(args, 0).unwrap_or_default().to_uppercase())]),
        "lower" => Ok(vec![Value::Str(arg_str(args, 0).unwrap_or_default().to_lowercase())]),
        "strcmp" => Ok(vec![Value::Num(Matrix::logical(
            1,
            1,
            vec![b(matches!((args.first(), args.get(1)), (Some(Value::Str(a)), Some(Value::Str(c))) if a == c))],
        ))]),
        "plot" | "stairs" | "stem" => {
            let series = plot_series(args)?;
            if !it.hold {
                if let Some(i) = it.current_fig
                    && i < it.figures.len()
                {
                    it.figures[i].series.clear();
                } else {
                    it.current_fig = None;
                }
            }
            figure_mut(it).series.extend(series);
            Ok(Vec::new())
        }
        "title" | "xlabel" | "ylabel" => {
            let s = arg_str(args, 0).unwrap_or_default();
            let fig = figure_mut(it);
            match name {
                "title" => fig.title = s,
                "xlabel" => fig.xlabel = s,
                _ => fig.ylabel = s,
            }
            Ok(Vec::new())
        }
        "legend" => {
            let labels: Vec<String> = args.iter().filter_map(|a| if let Value::Str(s) = a { Some(s.clone()) } else { None }).collect();
            let fig = figure_mut(it);
            for (s, l) in fig.series.iter_mut().zip(labels) {
                s.label = Some(l);
            }
            Ok(Vec::new())
        }
        "grid" => {
            let fig = figure_mut(it);
            fig.grid = on_off(args, fig.grid);
            Ok(Vec::new())
        }
        "hold" => {
            it.hold = on_off(args, it.hold);
            Ok(Vec::new())
        }
        "figure" => {
            it.figures.push(Figure::default());
            it.current_fig = Some(it.figures.len() - 1);
            Ok(Vec::new())
        }
        "clf" => {
            if let Some(i) = it.current_fig
                && let Some(fig) = it.figures.get_mut(i)
            {
                *fig = Figure::default();
            }
            Ok(Vec::new())
        }
        "close" => {
            if arg_str(args, 0).as_deref() == Some("all") {
                it.figures.clear();
                it.current_fig = None;
            } else if let Some(i) = it.current_fig
                && i < it.figures.len()
            {
                it.figures.remove(i);
                it.current_fig = if it.figures.is_empty() { None } else { Some(it.figures.len() - 1) };
            }
            Ok(Vec::new())
        }
        "axis" => Ok(Vec::new()),
        "clc" => {
            it.out.clear();
            it.clear_screen = true;
            Ok(Vec::new())
        }
        "clear" => {
            if args.is_empty() || arg_str(args, 0).as_deref() == Some("all") {
                it.vars.clear();
            } else {
                for a in args {
                    if let Value::Str(n) = a {
                        it.vars.remove(n);
                    }
                }
            }
            Ok(Vec::new())
        }
        "format" | "tic" => Ok(Vec::new()),
        "toc" => {
            it.out.push_str("toc: there is no wall clock in scripts yet\n");
            Ok(Vec::new())
        }
        "who" | "whos" => {
            let mut s = String::from("Variables:\n");
            for (k, v) in &it.vars {
                let size = match v {
                    Value::Num(m) => format!("{}x{}", m.rows, m.cols),
                    Value::Str(t) => format!("1x{}", t.chars().count()),
                };
                s.push_str(&format!("  {k:<12} {size:<10} {}\n", v.type_name()));
            }
            it.out.push_str(&s);
            Ok(Vec::new())
        }
        "exist" => {
            let n = arg_str(args, 0).unwrap_or_default();
            Ok(m1(if it.vars.contains_key(&n) {
                1.0
            } else if exists(&n) {
                5.0
            } else {
                0.0
            }))
        }
        "isfield" => Ok(m1(0.0)),
        "step" | "impulse" => response_cmd(it, args, nout, name),
        "lsim" => {
            let n = arg_m(args, 0, f)?.data;
            let d = arg_m(args, 1, f)?.data;
            let u = arg_m(args, 2, f)?.data;
            let t = arg_m(args, 3, f)?.data;
            if u.len() != t.len() || t.len() < 2 {
                return Err("lsim(num, den, u, t): u and t need the same length (2 or more)".into());
            }
            let dt = t[1] - t[0];
            let t0 = t[0];
            let uu = u.clone();
            let (_, ys) = crate::lti::response(
                &n,
                &d,
                move |tt| {
                    let k = (((tt - t0) / dt).floor().max(0.0) as usize).min(uu.len() - 1);
                    uu[k]
                },
                t[t.len() - 1] - t0,
                dt,
            )?;
            Ok(nm(Matrix::new(ys.len(), 1, ys)))
        }
        "help" => {
            it.out.push_str("Functions available: ");
            let mut names: Vec<&str> = NAMES.to_vec();
            names.sort_unstable();
            names.dedup();
            it.out.push_str(&names.join(", "));
            it.out.push('\n');
            Ok(Vec::new())
        }
        "version" | "ver" => Ok(vec![Value::Str(format!("OctaveCraft {}", env!("CARGO_PKG_VERSION")))]),
        _ => Err(format!("'{name}' is not defined")),
    }
}

//! Built-in functions and commands. Each takes evaluated arguments and the number of outputs asked
//! for, and returns its outputs (none for a command such as `disp` or `plot`).

use super::interp::{Interp, R, b, num, range, scalar};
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
        || super::builtins_more::NAMES.contains(&name)
        || super::builtins_eng::NAMES.contains(&name)
        || super::builtins_x::NAMES.contains(&name)
        || super::builtins_stats::NAMES.contains(&name)
        || super::builtins_design::NAMES.contains(&name)
        || super::builtins_compat::NAMES.contains(&name)
        || super::builtins_robot::NAMES.contains(&name)
        || super::builtins_ctrl::NAMES.contains(&name)
        || crate::sym::NAMES.contains(&name)
}

/// Every built-in name, sorted, for `help`.
pub fn all_names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = NAMES
        .iter()
        .chain(super::builtins_more::NAMES)
        .chain(super::builtins_eng::NAMES)
        .chain(super::builtins_x::NAMES)
        .chain(super::builtins_stats::NAMES)
        .chain(super::builtins_design::NAMES)
        .chain(super::builtins_compat::NAMES)
        .chain(super::builtins_robot::NAMES)
        .chain(super::builtins_ctrl::NAMES)
        .chain(crate::sym::NAMES)
        .copied()
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub(crate) fn m1(v: f64) -> Vec<Value> {
    vec![Value::scalar(v)]
}

pub(crate) fn nm(m: Matrix) -> Vec<Value> {
    vec![Value::Num(m)]
}

pub(crate) fn arg_m(args: &[Value], k: usize, f: &str) -> R<Matrix> {
    match args.get(k) {
        Some(v) => num(v.clone()),
        None => Err(format!("{f}: needs at least {} argument(s)", k + 1)),
    }
}

pub(crate) fn arg_s(args: &[Value], k: usize, f: &str) -> R<f64> {
    match args.get(k) {
        Some(v) => scalar(v, &format!("argument {} of {f}", k + 1)),
        None => Err(format!("{f}: needs at least {} argument(s)", k + 1)),
    }
}

pub(crate) fn arg_str(args: &[Value], k: usize) -> Option<String> {
    match args.get(k) {
        Some(Value::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Size arguments of zeros/ones/rand: (), (n), (r, c) or ([r c]).
pub(crate) fn dims(args: &[Value], f: &str) -> R<(usize, usize)> {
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
pub(crate) fn reduce(m: &Matrix, f: impl Fn(&[f64]) -> f64) -> Matrix {
    if m.is_vector() {
        return Matrix::scalar(f(&m.data));
    }
    let mut out = Vec::with_capacity(m.cols);
    for c in 0..m.cols {
        out.push(f(&m.data[c * m.rows..(c + 1) * m.rows]));
    }
    Matrix::row(out)
}

pub(crate) fn cumulative(m: &Matrix, f: impl Fn(f64, f64) -> f64) -> Matrix {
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
            Value::Cplx(m) => items.extend(m.data.iter().map(|v| Item::N(v.re))),
            Value::Str(s) => items.push(Item::S(s.clone())),
            Value::Sym(s) => match s.to_number() {
                Some(v) => items.push(Item::N(v)),
                None => items.push(Item::S(s.to_string())),
            },
            other => items.push(Item::S(other.to_string().trim().to_string())),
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

pub(crate) fn sci(v: f64, p: usize) -> String {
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

pub(crate) fn general(v: f64, p: usize) -> String {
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

pub(crate) fn polyval(p: &Matrix, x: &Matrix) -> Matrix {
    x.map(|xv| p.data.iter().fold(0.0, |acc, c| acc * xv + c))
}

pub(crate) fn conv(a: &[f64], bb: &[f64]) -> Vec<f64> {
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

pub(crate) fn rng_next(it: &mut Interp) -> f64 {
    // xorshift64*: a uniform number in [0, 1).
    let mut x = it.rng;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    it.rng = x;
    (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
}

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    if let Some(r) = super::builtins_compat::call(it, name, args, nout) {
        return r;
    }
    if let Some(r) = super::builtins_design::call(it, name, args, nout) {
        return r;
    }
    if let Some(r) = super::builtins_stats::call(it, name, args, nout) {
        return r;
    }
    if let Some(r) = super::builtins_robot::call(it, name, args, nout) {
        return r;
    }
    if let Some(r) = super::builtins_x::call(it, name, args, nout) {
        return r;
    }
    if let Some(r) = super::builtins_eng::call(it, name, args, nout) {
        return r;
    }
    if let Some(r) = crate::sym::builtin(it, name, args, nout) {
        return r;
    }
    if let Some(r) = super::builtins_more::call(it, name, args, nout) {
        return r;
    }
    if let Some(r) = super::builtins_ctrl::call(it, name, args, nout) {
        return r;
    }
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
        "tan" => unary(f64::tan),
        "asin" => unary(f64::asin),
        "acos" => unary(f64::acos),
        "atan" => unary(f64::atan),
        "sinh" => unary(f64::sinh),
        "cosh" => unary(f64::cosh),
        "tanh" => unary(f64::tanh),
        "log10" => unary(f64::log10),
        "log2" => unary(f64::log2),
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
            Ok(nm(Matrix::row((2..=n).filter(|v| (2..=((*v as f64).sqrt() as u64)).all(|d| !v.is_multiple_of(d))).map(|v| v as f64).collect())))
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
            let k = arg_s(args, 1, f)?;
            let set = arg_m(args, 0, f)?;
            if set.len() > 1 {
                // nchoosek(v, k): every way of taking k of the elements, one per row.
                let (n, k) = (set.len(), k as usize);
                if k == 0 || k > n || n > 20 {
                    return Err("nchoosek(v, k): k goes from 1 to the number of elements, and v has 20 at most".into());
                }
                let mut rows: Vec<Vec<f64>> = Vec::new();
                let mut pick: Vec<usize> = (0..k).collect();
                loop {
                    rows.push(pick.iter().map(|i| set.data[*i]).collect());
                    // The next combination in order: move the last index that can still move.
                    let Some(at) = (0..k).rev().find(|&i| pick[i] < n - k + i) else { break };
                    pick[at] += 1;
                    for i in at + 1..k {
                        pick[i] = pick[i - 1] + 1;
                    }
                }
                let mut out = Matrix::filled(rows.len(), k, 0.0);
                for (i, row) in rows.iter().enumerate() {
                    for (j, v) in row.iter().enumerate() {
                        out.set(i, j, *v);
                    }
                }
                return Ok(nm(out));
            }
            let n = arg_s(args, 0, f)?;
            Ok(m1((0..k as u64).fold(1.0, |acc, i| acc * (n - i as f64) / (i as f64 + 1.0)).round()))
        }
        "rows" => Ok(m1(arg_m(args, 0, f)?.rows as f64)),
        "columns" => Ok(m1(arg_m(args, 0, f)?.cols as f64)),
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
        "cumprod" => Ok(nm(cumulative(&arg_m(args, 0, f)?, |a, bb| a * bb))),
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
        "format" => Ok(Vec::new()),
        "tic" => {
            it.tic = Some(std::time::Instant::now());
            Ok(Vec::new())
        }
        "toc" => {
            let dt = it.tic.map(|t| t.elapsed().as_secs_f64()).ok_or("toc: call tic first")?;
            if nout == 0 {
                it.out.push_str(&format!("Elapsed time is {dt:.6} seconds.\n"));
                return Ok(Vec::new());
            }
            Ok(m1(dt))
        }
        "version" | "ver" => Ok(vec![Value::Str(format!("JeraMath {}", env!("CARGO_PKG_VERSION")))]),
        _ => Err(format!("'{name}' is not defined")),
    }
}

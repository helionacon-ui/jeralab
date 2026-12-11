//! Symbolic expressions: `syms s t`, arithmetic on them, and the transforms and calculus control
//! courses use — Laplace and z transforms and their inverses (by partial fractions), derivatives,
//! integrals of exponential-polynomial-trigonometric terms, substitution, simplification of
//! rational functions, partial fractions, factoring and polynomial equations. Coefficients are
//! numbers: a parameter must have a value before a transform (e.g. `a = 2` rather than `syms a`).

use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use crate::control::{padd, pmul, pscale, trim};
use crate::mlang::complex::{C, CMatrix, c, polyval_c};
use crate::mlang::interp::{Interp, R};
use crate::mlang::linalg::roots_c;
use crate::mlang::value::{Matrix, Value};

pub const NAMES: &[&str] = &[
    "syms",
    "sym",
    "laplace",
    "ilaplace",
    "ztrans",
    "iztrans",
    "diff",
    "int",
    "subs",
    "simplify",
    "simple",
    "expand",
    "factor",
    "collect",
    "partfrac",
    "numden",
    "sym2poly",
    "poly2sym",
    "solve",
    "pretty",
    "double",
    "vpa",
    "limit",
    "heaviside",
    "dirac",
    "kroneckerDelta",
    "symvar",
    "latex",
    "char",
    "isSymType",
    "matlabFunction",
    "taylor",
    "fplot",
    "ezplot",
    "coeffs",
    "subexpr",
];

#[derive(Clone, Debug, PartialEq)]
pub enum Ex {
    Num(f64),
    Var(String),
    Add(Vec<Ex>),
    Mul(Vec<Ex>),
    Pow(Box<Ex>, Box<Ex>),
    Fn(String, Vec<Ex>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sym(pub Ex);

impl Sym {
    pub fn to_number(&self) -> Option<f64> {
        match &self.0 {
            Ex::Num(v) => Some(*v),
            e => eval_num(e, &BTreeMap::new()),
        }
    }
}

// ----- construction with light simplification -----

fn key(e: &Ex) -> String {
    format!("{}", Disp(e))
}

/// Splits a product into its numeric coefficient and the rest.
fn split_coef(e: &Ex) -> (f64, Ex) {
    match e {
        Ex::Num(v) => (*v, Ex::Num(1.0)),
        Ex::Mul(items) => {
            let mut k = 1.0;
            let mut rest = Vec::new();
            for it in items {
                if let Ex::Num(v) = it {
                    k *= v;
                } else {
                    rest.push(it.clone());
                }
            }
            (
                k,
                if rest.is_empty() {
                    Ex::Num(1.0)
                } else if rest.len() == 1 {
                    rest.remove(0)
                } else {
                    Ex::Mul(rest)
                },
            )
        }
        other => (1.0, other.clone()),
    }
}

pub fn add(a: Ex, b: Ex) -> Ex {
    let mut terms = Vec::new();
    for e in [a, b] {
        match e {
            Ex::Add(v) => terms.extend(v),
            other => terms.push(other),
        }
    }
    // Combine like terms: c1·X + c2·X.
    let mut constant = 0.0;
    let mut groups: Vec<(String, f64, Ex)> = Vec::new();
    for t in terms {
        if let Ex::Num(v) = t {
            constant += v;
            continue;
        }
        let (k, rest) = split_coef(&t);
        let kk = key(&rest);
        if let Some(g) = groups.iter_mut().find(|g| g.0 == kk) {
            g.1 += k;
        } else {
            groups.push((kk, k, rest));
        }
    }
    let mut out: Vec<Ex> = groups.into_iter().filter(|g| g.1.abs() > 1e-13).map(|(_, k, rest)| scale_ex(k, rest)).collect();
    if constant.abs() > 1e-13 || out.is_empty() {
        out.push(Ex::Num(clean_num(constant)));
    }
    if out.len() == 1 { out.remove(0) } else { Ex::Add(out) }
}

fn clean_num(v: f64) -> f64 {
    if (v - v.round()).abs() < 1e-11 * v.abs().max(1.0) { v.round() } else { v }
}

fn scale_ex(k: f64, e: Ex) -> Ex {
    if k == 1.0 {
        return e;
    }
    if let Ex::Num(v) = e {
        return Ex::Num(clean_num(k * v));
    }
    mul(Ex::Num(clean_num(k)), e)
}

pub fn mul(a: Ex, b: Ex) -> Ex {
    let mut factors = Vec::new();
    for e in [a, b] {
        match e {
            Ex::Mul(v) => factors.extend(v),
            other => factors.push(other),
        }
    }
    let mut k = 1.0;
    // Combine powers of the same base: x·x² → x³.
    let mut groups: Vec<(String, Ex, Ex)> = Vec::new();
    for f in factors {
        match f {
            Ex::Num(v) => k *= v,
            other => {
                let (base, exp) = match other {
                    Ex::Pow(b, e) => (*b, *e),
                    o => (o, Ex::Num(1.0)),
                };
                let kk = key(&base);
                if let Some(g) = groups.iter_mut().find(|g| g.0 == kk) {
                    g.2 = add(g.2.clone(), exp);
                } else {
                    groups.push((kk, base, exp));
                }
            }
        }
    }
    if k == 0.0 {
        return Ex::Num(0.0);
    }
    let mut out = Vec::new();
    for (_, base, exp) in groups {
        let p = pow(base, exp);
        match p {
            Ex::Num(v) => k *= v,
            Ex::Mul(v) => out.extend(v),
            other => out.push(other),
        }
    }
    let k = clean_num(k);
    if out.is_empty() {
        return Ex::Num(k);
    }
    if k != 1.0 {
        out.insert(0, Ex::Num(k));
    }
    if out.len() == 1 { out.remove(0) } else { Ex::Mul(out) }
}

pub fn pow(base: Ex, exp: Ex) -> Ex {
    match (&base, &exp) {
        (_, Ex::Num(e)) if *e == 0.0 => Ex::Num(1.0),
        (_, Ex::Num(e)) if *e == 1.0 => base,
        (Ex::Num(b), _) if *b == 1.0 => Ex::Num(1.0),
        (Ex::Num(b), Ex::Num(e)) => {
            let v = b.powf(*e);
            if v.is_finite() && (e.fract() == 0.0 || *b >= 0.0) { Ex::Num(clean_num(v)) } else { Ex::Pow(Box::new(base), Box::new(exp)) }
        }
        (Ex::Pow(b, e1), Ex::Num(e2)) if e2.fract() == 0.0 => pow((**b).clone(), mul((**e1).clone(), exp.clone())),
        (Ex::Mul(items), Ex::Num(e)) if e.fract() == 0.0 => items.iter().fold(Ex::Num(1.0), |acc, it| mul(acc, pow(it.clone(), exp.clone()))),
        _ => Ex::Pow(Box::new(base), Box::new(exp)),
    }
}

fn neg(e: Ex) -> Ex {
    mul(Ex::Num(-1.0), e)
}

fn div(a: Ex, b: Ex) -> Ex {
    mul(a, pow(b, Ex::Num(-1.0)))
}

fn func(name: &str, arg: Ex) -> Ex {
    if let Ex::Num(v) = arg {
        let r = match name {
            "sin" => Some(v.sin()),
            "cos" => Some(v.cos()),
            "exp" => Some(v.exp()),
            "log" if v > 0.0 => Some(v.ln()),
            "sqrt" if v >= 0.0 => Some(v.sqrt()),
            "abs" => Some(v.abs()),
            "heaviside" => Some(if v > 0.0 {
                1.0
            } else if v < 0.0 {
                0.0
            } else {
                0.5
            }),
            "dirac" => (v != 0.0).then_some(0.0),
            "kroneckerDelta" => Some(if v == 0.0 { 1.0 } else { 0.0 }),
            _ => None,
        };
        if let Some(r) = r
            && (r == r.round() || name == "abs" || name == "heaviside")
        {
            return Ex::Num(r);
        }
        if name == "exp" && v == 0.0 {
            return Ex::Num(1.0);
        }
        if (name == "sin") && v == 0.0 {
            return Ex::Num(0.0);
        }
    }
    if name == "exp"
        && let Ex::Fn(n, a) = &arg
        && n == "log"
    {
        return a[0].clone();
    }
    Ex::Fn(name.to_string(), vec![arg])
}

// ----- evaluation and substitution -----

fn eval_num(e: &Ex, vars: &BTreeMap<String, f64>) -> Option<f64> {
    Some(match e {
        Ex::Num(v) => *v,
        Ex::Var(n) => *vars.get(n)?,
        Ex::Add(v) => v.iter().map(|x| eval_num(x, vars)).sum::<Option<f64>>()?,
        Ex::Mul(v) => v.iter().map(|x| eval_num(x, vars)).product::<Option<f64>>()?,
        Ex::Pow(b, x) => eval_num(b, vars)?.powf(eval_num(x, vars)?),
        Ex::Fn(n, a) => {
            let x = eval_num(&a[0], vars)?;
            match n.as_str() {
                "sin" => x.sin(),
                "cos" => x.cos(),
                "tan" => x.tan(),
                "exp" => x.exp(),
                "log" => x.ln(),
                "sqrt" => x.sqrt(),
                "abs" => x.abs(),
                "sinh" => x.sinh(),
                "cosh" => x.cosh(),
                "atan" => x.atan(),
                "heaviside" => {
                    if x > 0.0 {
                        1.0
                    } else if x < 0.0 {
                        0.0
                    } else {
                        0.5
                    }
                }
                "dirac" => {
                    if x == 0.0 {
                        f64::INFINITY
                    } else {
                        0.0
                    }
                }
                "kroneckerDelta" => {
                    if x == 0.0 {
                        1.0
                    } else {
                        0.0
                    }
                }
                _ => return None,
            }
        }
    })
}

fn subst(e: &Ex, name: &str, with: &Ex) -> Ex {
    match e {
        Ex::Var(n) if n == name => with.clone(),
        Ex::Num(_) | Ex::Var(_) => e.clone(),
        Ex::Add(v) => v.iter().fold(Ex::Num(0.0), |acc, x| add(acc, subst(x, name, with))),
        Ex::Mul(v) => v.iter().fold(Ex::Num(1.0), |acc, x| mul(acc, subst(x, name, with))),
        Ex::Pow(b, x) => pow(subst(b, name, with), subst(x, name, with)),
        Ex::Fn(n, a) if a.len() == 1 => func(n, subst(&a[0], name, with)),
        Ex::Fn(n, a) => Ex::Fn(n.clone(), a.iter().map(|x| subst(x, name, with)).collect()),
    }
}

/// The expressions in a value given as a list: a cell, a vector or matrix, or a single one.
fn ex_list(v: &Value) -> R<Vec<Ex>> {
    match v {
        Value::Cell(c) => c.items.iter().map(to_ex).collect(),
        other => {
            let e = to_ex(other)?;
            Ok(mat_parts(&e).map_or(vec![e], |(_, _, items)| items))
        }
    }
}

/// `e` with every part equal to `old` replaced.
fn replace_ex(e: &Ex, old: &Ex, with: &Ex) -> Ex {
    if e == old || (matches!(e, Ex::Add(_) | Ex::Mul(_) | Ex::Fn(..)) && canon(e) == canon(old)) {
        return with.clone();
    }
    match e {
        Ex::Num(_) | Ex::Var(_) => e.clone(),
        Ex::Add(v) => v.iter().fold(Ex::Num(0.0), |acc, x| add(acc, replace_ex(x, old, with))),
        Ex::Mul(v) => v.iter().fold(Ex::Num(1.0), |acc, x| mul(acc, replace_ex(x, old, with))),
        Ex::Pow(b, x) => pow(replace_ex(b, old, with), replace_ex(x, old, with)),
        Ex::Fn(n, a) if a.len() == 1 => func(n, replace_ex(&a[0], old, with)),
        Ex::Fn(n, a) => Ex::Fn(n.clone(), a.iter().map(|x| replace_ex(x, old, with)).collect()),
    }
}

/// The expression with the terms of every sum and product in one fixed order, to compare two
/// that differ only in the order they were written.
fn canon(e: &Ex) -> Ex {
    let sorted = |v: &[Ex]| {
        let mut out: Vec<Ex> = v.iter().map(canon).collect();
        out.sort_by_key(|x| format!("{x:?}"));
        out
    };
    match e {
        Ex::Add(v) => Ex::Add(sorted(v)),
        Ex::Mul(v) => Ex::Mul(sorted(v)),
        Ex::Pow(b, x) => Ex::Pow(Box::new(canon(b)), Box::new(canon(x))),
        Ex::Fn(n, a) => Ex::Fn(n.clone(), a.iter().map(canon).collect()),
        other => other.clone(),
    }
}

/// a + b, written in the same order whichever comes first.
fn ordered_sum(a: &Ex, b: &Ex) -> Ex {
    if format!("{a:?}") > format!("{b:?}") { add(b.clone(), a.clone()) } else { add(a.clone(), b.clone()) }
}

/// A term as its number and its other factors.
fn term_parts(t: &Ex) -> (f64, Vec<Ex>) {
    match t {
        Ex::Num(v) => (*v, Vec::new()),
        Ex::Mul(fs) => {
            let mut c = 1.0;
            let mut rest = Vec::new();
            for f in fs {
                match f {
                    Ex::Num(v) => c *= v,
                    other => rest.push(other.clone()),
                }
            }
            (c, rest)
        }
        other => (1.0, vec![other.clone()]),
    }
}

fn trig_arg<'a>(e: &'a Ex, name: &str) -> Option<&'a Ex> {
    match e {
        Ex::Fn(n, a) if n == name && a.len() == 1 => Some(&a[0]),
        _ => None,
    }
}

/// Sums of products of sines and cosines written as the sine or cosine of a sum:
/// cos a cos b − sin a sin b = cos(a + b), sin a cos b + cos a sin b = sin(a + b), and the
/// ones with the other sign. Applied until nothing more joins.
fn contract_trig(e: &Ex) -> Ex {
    let e = match e {
        Ex::Add(v) => v.iter().fold(Ex::Num(0.0), |acc, x| add(acc, contract_trig(x))),
        Ex::Mul(v) => v.iter().fold(Ex::Num(1.0), |acc, x| mul(acc, contract_trig(x))),
        Ex::Pow(b, x) => pow(contract_trig(b), contract_trig(x)),
        Ex::Fn(n, a) if a.len() == 1 => func(n, contract_trig(&a[0])),
        Ex::Fn(n, a) => Ex::Fn(n.clone(), a.iter().map(contract_trig).collect()),
        other => other.clone(),
    };
    let Ex::Add(terms) = &e else { return e };
    let parts: Vec<(f64, Vec<Ex>)> = terms.iter().map(term_parts).collect();
    // The two trigonometric factors of a term taken out, in every way: (kinds, a, b, rest).
    let splits = |fs: &[Ex]| -> Vec<(bool, bool, Ex, Ex, Vec<Ex>)> {
        let mut out = Vec::new();
        for i in 0..fs.len() {
            for j in 0..fs.len() {
                if i == j {
                    continue;
                }
                for (si, sj) in [(false, false), (true, true), (true, false)] {
                    let (ni, nj) = (if si { "sin" } else { "cos" }, if sj { "sin" } else { "cos" });
                    if let (Some(a), Some(b)) = (trig_arg(&fs[i], ni), trig_arg(&fs[j], nj)) {
                        if si == sj && i > j {
                            continue;
                        }
                        let rest: Vec<Ex> = fs.iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, f)| f.clone()).collect();
                        out.push((si, sj, a.clone(), b.clone(), rest));
                    }
                }
            }
        }
        out
    };
    for i in 0..parts.len() {
        for j in 0..parts.len() {
            if i == j || parts[i].0.abs() != parts[j].0.abs() || parts[i].0 == 0.0 {
                continue;
            }
            let same = parts[i].0 == parts[j].0;
            for (si, sj, a, b, rest) in splits(&parts[i].1) {
                for (ti, tj, a2, b2, rest2) in splits(&parts[j].1) {
                    if rest != rest2 {
                        continue;
                    }
                    let joined = if !si && !sj && ti && tj && ((a == a2 && b == b2) || (a == b2 && b == a2)) {
                        // cos a cos b ∓ sin a sin b
                        Some(func("cos", if same { add(a.clone(), mul(Ex::Num(-1.0), b.clone())) } else { ordered_sum(&a, &b) }))
                    } else if si && !sj && ti && !tj && a == b2 && b == a2 {
                        // sin a cos b ± sin b cos a
                        Some(func("sin", if !same { add(a.clone(), mul(Ex::Num(-1.0), b.clone())) } else { ordered_sum(&a, &b) }))
                    } else {
                        None
                    };
                    if let Some(joined) = joined {
                        let mut out = rest.iter().fold(mul(Ex::Num(parts[i].0), joined), |acc, f| mul(acc, f.clone()));
                        for (k, t) in terms.iter().enumerate() {
                            if k != i && k != j {
                                out = add(out, t.clone());
                            }
                        }
                        return contract_trig(&out);
                    }
                }
            }
        }
    }
    e
}

fn vars_of(e: &Ex, out: &mut Vec<String>) {
    match e {
        Ex::Var(n) => {
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        Ex::Num(_) => {}
        Ex::Add(v) | Ex::Mul(v) | Ex::Fn(_, v) => v.iter().for_each(|x| vars_of(x, out)),
        Ex::Pow(b, x) => {
            vars_of(b, out);
            vars_of(x, out);
        }
    }
}

// ----- rational functions in one variable -----

type Poly = Vec<f64>;

fn to_rational(e: &Ex, v: &str) -> Option<(Poly, Poly)> {
    match e {
        Ex::Num(x) => Some((vec![*x], vec![1.0])),
        Ex::Var(n) if n == v => Some((vec![1.0, 0.0], vec![1.0])),
        Ex::Var(_) => None,
        Ex::Add(items) => {
            let mut acc: (Poly, Poly) = (vec![0.0], vec![1.0]);
            for it in items {
                let (n, d) = to_rational(it, v)?;
                acc = (padd(&pmul(&acc.0, &d), &pmul(&n, &acc.1)), pmul(&acc.1, &d));
            }
            Some(acc)
        }
        Ex::Mul(items) => {
            let mut acc: (Poly, Poly) = (vec![1.0], vec![1.0]);
            for it in items {
                let (n, d) = to_rational(it, v)?;
                acc = (pmul(&acc.0, &n), pmul(&acc.1, &d));
            }
            Some(acc)
        }
        Ex::Pow(b, x) => {
            let Ex::Num(p) = **x else { return None };
            if p.fract() != 0.0 || p.abs() > 64.0 {
                return None;
            }
            let (n, d) = to_rational(b, v)?;
            let k = p.abs() as usize;
            let (pn, pd) = (crate::control::ppow(&n, k), crate::control::ppow(&d, k));
            Some(if p < 0.0 { (pd, pn) } else { (pn, pd) })
        }
        Ex::Fn(..) => None,
    }
}

/// Cancels common roots of num and den, makes den monic.
fn reduce_rational(num: &[f64], den: &[f64]) -> (Poly, Poly) {
    let num = trim(num);
    let den = trim(den);
    if num.iter().all(|v| *v == 0.0) {
        return (vec![0.0], vec![1.0]);
    }
    let kn = num[0];
    let kd = den[0];
    if den.len() == 1 {
        return (pscale(&num, 1.0 / kd).into_iter().map(clean_num).collect(), vec![1.0]);
    }
    let mut zn = roots_c(&num);
    let mut zd = roots_c(&den);
    let mut i = 0;
    while i < zn.len() {
        let z = zn[i];
        if let Some(j) = zd.iter().position(|p| (*p - z).abs() < 1e-6 * (1.0 + z.abs())) {
            zd.remove(j);
            zn.remove(i);
        } else {
            i += 1;
        }
    }
    if zd.len() + 1 == den.len() && zn.len() + 1 == num.len() {
        // Nothing cancelled: keep the exact coefficients, made monic.
        let n = crate::control::clean(&pscale(&num, 1.0 / kd));
        let d = crate::control::clean(&pscale(&den, 1.0 / kd));
        return (n.into_iter().map(clean_num).collect(), d.into_iter().map(clean_num).collect());
    }
    let loose = |p: &[f64]| -> Vec<f64> {
        let scale = p.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        p.iter().map(|&v| if v.abs() < 1e-9 * scale { 0.0 } else { v }).collect()
    };
    let n = loose(&pscale(&crate::mlang::complex::poly_from_roots(&zn), kn / kd));
    let d = loose(&crate::mlang::complex::poly_from_roots(&zd));
    (n.into_iter().map(clean_num).collect(), d.into_iter().map(clean_num).collect())
}

fn poly_ex(p: &[f64], v: &str) -> Ex {
    let p = trim(p);
    let n = p.len() - 1;
    let mut acc = Ex::Num(0.0);
    for (k, &cf) in p.iter().enumerate() {
        if cf == 0.0 {
            continue;
        }
        let pw = n - k;
        let term = if pw == 0 { Ex::Num(cf) } else { mul(Ex::Num(cf), pow(Ex::Var(v.into()), Ex::Num(pw as f64))) };
        acc = add(acc, term);
    }
    acc
}

fn rational_ex(num: &[f64], den: &[f64], v: &str) -> Ex {
    let (n, d) = reduce_rational(num, den);
    if d.len() == 1 {
        return poly_ex(&pscale(&n, 1.0 / d[0]), v);
    }
    // Ordered terms: a sum on top is kept as one factor (no distribution).
    let top = poly_ex(&n, v);
    let bottom = poly_ex(&d, v);
    Ex::Mul(vec![top, Ex::Pow(Box::new(bottom), Box::new(Ex::Num(-1.0)))])
}

// ----- exponential-polynomial-trig terms -----

/// c · t^n · e^{a t} · trig(b t), with trig none, sin or cos.
#[derive(Clone, Copy, Debug)]
struct Term {
    c: f64,
    n: u32,
    a: f64,
    trig: Trig,
    /// A unit step delayed by `delay` (only with n = 0, a = 0, no trig).
    delay: Option<f64>,
    impulse: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Trig {
    None,
    Sin(f64),
    Cos(f64),
}

impl Term {
    fn constant(c: f64) -> Self {
        Self { c, n: 0, a: 0.0, trig: Trig::None, delay: None, impulse: false }
    }
}

fn linear_in(e: &Ex, v: &str) -> Option<(f64, f64)> {
    let (n, d) = to_rational(e, v)?;
    let d = trim(&d);
    if d.len() != 1 {
        return None;
    }
    let n = trim(&n);
    match n.len() {
        1 => Some((0.0, n[0] / d[0])),
        2 => Some((n[0] / d[0], n[1] / d[0])),
        _ => None,
    }
}

fn term_mul(x: &Term, y: &Term) -> Option<Vec<Term>> {
    if x.delay.is_some() || y.delay.is_some() || x.impulse || y.impulse {
        // Only a constant may scale a delayed step or an impulse.
        let (base, k) = if x.delay.is_some() || x.impulse { (x, y) } else { (y, x) };
        if k.n == 0 && k.a == 0.0 && k.trig == Trig::None && k.delay.is_none() && !k.impulse {
            return Some(vec![Term { c: base.c * k.c, ..*base }]);
        }
        return None;
    }
    let c = x.c * y.c;
    let n = x.n + y.n;
    let a = x.a + y.a;
    let mk = |c: f64, trig: Trig| Term { c, n, a, trig, delay: None, impulse: false };
    Some(match (x.trig, y.trig) {
        (Trig::None, t) | (t, Trig::None) => vec![mk(c, t)],
        (Trig::Sin(p), Trig::Sin(q)) => vec![mk(c / 2.0, Trig::Cos(p - q)), mk(-c / 2.0, Trig::Cos(p + q))],
        (Trig::Cos(p), Trig::Cos(q)) => vec![mk(c / 2.0, Trig::Cos(p - q)), mk(c / 2.0, Trig::Cos(p + q))],
        (Trig::Sin(p), Trig::Cos(q)) | (Trig::Cos(q), Trig::Sin(p)) => vec![mk(c / 2.0, Trig::Sin(p + q)), mk(c / 2.0, Trig::Sin(p - q))],
    })
}

/// Writes f(t) as a sum of exponential-polynomial-trig terms, if it is one.
fn decompose(e: &Ex, t: &str) -> Option<Vec<Term>> {
    match e {
        Ex::Num(v) => Some(vec![Term::constant(*v)]),
        Ex::Var(n) if n == t => Some(vec![Term { n: 1, ..Term::constant(1.0) }]),
        Ex::Var(_) => None,
        Ex::Add(items) => {
            let mut out = Vec::new();
            for it in items {
                out.extend(decompose(it, t)?);
            }
            Some(out)
        }
        Ex::Mul(items) => {
            let mut acc = vec![Term::constant(1.0)];
            for it in items {
                let d = decompose(it, t)?;
                let mut next = Vec::new();
                for x in &acc {
                    for y in &d {
                        next.extend(term_mul(x, y)?);
                    }
                }
                acc = next;
            }
            Some(acc)
        }
        Ex::Pow(b, x) => {
            // a^t (a number) is e^{t ln a}.
            if let (Ex::Num(base), Some((k, c0))) = (&**b, linear_in(x, t))
                && *base > 0.0
            {
                return Some(vec![Term { c: base.powf(c0), a: k * base.ln(), ..Term::constant(1.0) }]);
            }
            let Ex::Num(p) = **x else { return None };
            if p.fract() != 0.0 || !(0.0..=20.0).contains(&p) {
                return None;
            }
            let d = decompose(b, t)?;
            let mut acc = vec![Term::constant(1.0)];
            for _ in 0..p as usize {
                let mut next = Vec::new();
                for x in &acc {
                    for y in &d {
                        next.extend(term_mul(x, y)?);
                    }
                }
                acc = next;
            }
            Some(acc)
        }
        Ex::Fn(name, args) => {
            let (k, c0) = linear_in(&args[0], t)?;
            match name.as_str() {
                "exp" => Some(vec![Term { c: c0.exp(), a: k, ..Term::constant(1.0) }]),
                "sinh" | "cosh" => {
                    let s = if name == "sinh" { -1.0 } else { 1.0 };
                    Some(vec![
                        Term { c: c0.exp() / 2.0, a: k, ..Term::constant(1.0) },
                        Term { c: s * (-c0).exp() / 2.0, a: -k, ..Term::constant(1.0) },
                    ])
                }
                // sin(k t + c0) = sin(kt) cos c0 + cos(kt) sin c0
                "sin" => Some(vec![
                    Term { c: c0.cos(), trig: Trig::Sin(k), ..Term::constant(1.0) },
                    Term { c: c0.sin(), trig: Trig::Cos(k), ..Term::constant(1.0) },
                ]),
                "cos" => Some(vec![
                    Term { c: c0.cos(), trig: Trig::Cos(k), ..Term::constant(1.0) },
                    Term { c: -c0.sin(), trig: Trig::Sin(k), ..Term::constant(1.0) },
                ]),
                "heaviside" => {
                    if k <= 0.0 {
                        return None;
                    }
                    let delay = -c0 / k;
                    if delay <= 0.0 { Some(vec![Term::constant(1.0)]) } else { Some(vec![Term { delay: Some(delay), ..Term::constant(1.0) }]) }
                }
                "dirac" | "kroneckerDelta" if c0 == 0.0 => Some(vec![Term { impulse: true, ..Term::constant(1.0) }]),
                _ => None,
            }
        }
    }
}

fn cpoly_pow(base: &[C], n: u32) -> Vec<C> {
    let mut acc = vec![c(1.0, 0.0)];
    for _ in 0..n {
        let mut next = vec![C::default(); acc.len() + base.len() - 1];
        for (i, x) in acc.iter().enumerate() {
            for (j, y) in base.iter().enumerate() {
                next[i + j] = next[i + j] + *x * *y;
            }
        }
        acc = next;
    }
    acc
}

fn cpmul(a: &[C], b: &[C]) -> Vec<C> {
    let mut out = vec![C::default(); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] = out[i + j] + *x * *y;
        }
    }
    out
}

fn fact(n: u32) -> f64 {
    (1..=n).fold(1.0, |a, k| a * k as f64)
}

/// Laplace transform of one term as a rational function in s.
fn laplace_term(t: &Term) -> (Poly, Poly) {
    let n = t.n;
    match t.trig {
        Trig::None => {
            // n! / (s - a)^{n+1}
            let den = crate::control::ppow(&[1.0, -t.a], n as usize + 1);
            (vec![t.c * fact(n)], den)
        }
        Trig::Sin(b) | Trig::Cos(b) => {
            // n!·Re or Im[(s - a + jb)^{n+1}] / ((s - a)² + b²)^{n+1}
            let p = cpoly_pow(&[c(1.0, 0.0), c(-t.a, b)], n + 1);
            let part: Poly = p.iter().map(|v| if matches!(t.trig, Trig::Cos(_)) { v.re } else { v.im }).collect();
            let den = crate::control::ppow(&[1.0, -2.0 * t.a, t.a * t.a + b * b], n as usize + 1);
            (pscale(&part, t.c * fact(n)), den)
        }
    }
}

/// z-transform of c·k^n·r^k·trig(bk) as a rational function in z (n ≤ 3).
fn ztrans_term(t: &Term) -> Option<(Poly, Poly)> {
    let r = t.a.exp(); // a^k was stored as e^{k ln a}
    let n = t.n;
    if n > 3 {
        return None;
    }
    // Z{k^n w^k} = N_n(z, w) / (z - w)^{n+1}
    let num_for = |w: C| -> Vec<C> {
        match n {
            0 => vec![c(1.0, 0.0), C::default()],
            1 => vec![w, C::default()],
            2 => vec![w, w * w, C::default()],
            _ => vec![w, w * w * c(4.0, 0.0), w * w * w, C::default()],
        }
    };
    match t.trig {
        Trig::None => {
            let w = C::real(r);
            let num: Poly = num_for(w).iter().map(|v| v.re * t.c).collect();
            let den = crate::control::ppow(&[1.0, -r], n as usize + 1);
            Some((num, den))
        }
        Trig::Sin(b) | Trig::Cos(b) => {
            let w = C { re: r * b.cos(), im: r * b.sin() };
            // [N(w)(z - w̄)^{n+1}] → Re (cos) or Im (sin), over |z - w|^{2(n+1)}
            let nw = num_for(w);
            let zc = cpoly_pow(&[c(1.0, 0.0), -w.conj()], n + 1);
            let prod = cpmul(&nw, &zc);
            let part: Poly = prod.iter().map(|v| t.c * if matches!(t.trig, Trig::Cos(_)) { v.re } else { v.im }).collect();
            let den = crate::control::ppow(&[1.0, -2.0 * w.re, w.abs() * w.abs()], n as usize + 1);
            Some((part, den))
        }
    }
}

fn sum_rational(terms: impl Iterator<Item = (Poly, Poly)>) -> (Poly, Poly) {
    terms.fold((vec![0.0], vec![1.0]), |acc, (n, d)| (padd(&pmul(&acc.0, &d), &pmul(&n, &acc.1)), pmul(&acc.1, &d)))
}

fn laplace(e: &Ex, t: &str, s: &str) -> R<Ex> {
    let terms = decompose(&expand(e), t).ok_or(
        "laplace: only sums of products of t^n, exp(a*t), sin(b*t), cos(b*t), heaviside(t-T) and dirac(t) with numeric constants are supported",
    )?;
    let mut extra = Ex::Num(0.0);
    let mut rational = Vec::new();
    for term in terms.iter().filter(|t| t.c.abs() > 1e-14) {
        if term.impulse {
            rational.push((vec![term.c], vec![1.0]));
        } else if let Some(d) = term.delay {
            // c·e^{-d s}/s
            extra = add(extra, mul(Ex::Num(term.c), mul(func("exp", mul(Ex::Num(-d), Ex::Var(s.into()))), pow(Ex::Var(s.into()), Ex::Num(-1.0)))));
        } else {
            rational.push(laplace_term(term));
        }
    }
    let (n, d) = sum_rational(rational.into_iter());
    Ok(add(rational_ex(&n, &d, s), extra))
}

fn ztrans(e: &Ex, k: &str, z: &str) -> R<Ex> {
    let terms = decompose(&expand(e), k)
        .ok_or("ztrans: only sums of k^n, a^k, exp(a*k), sin(b*k), cos(b*k) and kroneckerDelta(k) with numeric constants are supported")?;
    let mut parts = Vec::new();
    for term in terms.iter().filter(|t| t.c.abs() > 1e-14) {
        if term.impulse {
            parts.push((vec![term.c], vec![1.0]));
        } else if term.delay.is_some() {
            return Err("ztrans: a delayed step isn't supported; write it with kroneckerDelta or a shift".into());
        } else {
            parts.push(ztrans_term(term).ok_or("ztrans: powers of k above 3 aren't supported")?);
        }
    }
    let (n, d) = sum_rational(parts.into_iter());
    Ok(rational_ex(&n, &d, z))
}

/// One partial-fraction term: residue, pole and power.
type Fraction = (C, C, usize);

/// Groups partial-fraction terms.
fn partial_fractions(num: &[f64], den: &[f64]) -> R<(Vec<Fraction>, Poly)> {
    let (r, p, k) = crate::control::design::residue(num, den)?;
    // residue lists each pole once per power, in increasing power.
    let mut out = Vec::new();
    let mut last: Option<(C, usize)> = None;
    for (ri, pi) in r.into_iter().zip(p) {
        let power = match last {
            Some((q, m)) if (q - pi).abs() < 1e-9 * (1.0 + pi.abs()) => m + 1,
            _ => 1,
        };
        last = Some((pi, power));
        out.push((ri, pi, power));
    }
    Ok((out, k))
}

/// A coefficient from a numerical computation (roots, residues): snapped to a nearby integer or
/// simple fraction when it is within rounding of one.
fn num_ex(v: f64) -> Ex {
    if (v - v.round()).abs() < 1e-8 * v.abs().max(1.0) {
        return Ex::Num(v.round());
    }
    for q in 2..=100i64 {
        let p = v * q as f64;
        if (p - p.round()).abs() < 1e-8 * p.abs().max(1.0) {
            return Ex::Num(p.round() / q as f64);
        }
    }
    Ex::Num(v)
}

fn ilaplace(e: &Ex, s: &str, t: &str) -> R<Ex> {
    let (n, d) = to_rational(&simplify_ex(e), s).ok_or("ilaplace: the expression must be a ratio of polynomials in s with numeric coefficients")?;
    let (n, d) = reduce_rational(&n, &d);
    let (terms, k) = partial_fractions(&n, &d)?;
    let tv = || Ex::Var(t.into());
    let mut acc = Ex::Num(0.0);
    // A polynomial part gives impulses: k0 δ(t) (+ derivatives, shown as dirac(n, t)).
    let kt = trim(&k);
    if !(kt.len() == 1 && kt[0] == 0.0) {
        for (i, &cf) in kt.iter().enumerate() {
            let order = kt.len() - 1 - i;
            if cf != 0.0 {
                let d = if order == 0 { func("dirac", tv()) } else { Ex::Fn("dirac".into(), vec![Ex::Num(order as f64), tv()]) };
                acc = add(acc, mul(num_ex(cf), d));
            }
        }
    }
    let mut done = vec![false; terms.len()];
    for i in 0..terms.len() {
        if done[i] {
            continue;
        }
        let (r, p, m) = terms[i];
        done[i] = true;
        let tpow = if m > 1 { mul(Ex::Num(1.0 / fact(m as u32 - 1)), pow(tv(), Ex::Num((m - 1) as f64))) } else { Ex::Num(1.0) };
        let expo = if p.re.abs() < 1e-12 { Ex::Num(1.0) } else { func("exp", mul(num_ex(p.re), tv())) };
        if p.im.abs() < 1e-10 {
            acc = add(acc, mul(mul(num_ex(r.re), tpow), expo));
        } else {
            // Its conjugate partner gives the same contribution: take both as 2·Re.
            if let Some(j) = (i + 1..terms.len()).find(|&j| !done[j] && terms[j].2 == m && (terms[j].1 - p.conj()).abs() < 1e-8 * (1.0 + p.abs())) {
                done[j] = true;
            }
            let b = p.im.abs();
            let rr = if p.im > 0.0 { r } else { r.conj() };
            // 2 e^{at} (Re r cos bt - Im r sin bt)
            let cos_part = mul(num_ex(2.0 * rr.re), func("cos", mul(num_ex(b), tv())));
            let sin_part = mul(num_ex(-2.0 * rr.im), func("sin", mul(num_ex(b), tv())));
            acc = add(acc, mul(mul(tpow, expo), add(cos_part, sin_part)));
        }
    }
    Ok(acc)
}

fn binom_k(k: Ex, m: usize) -> Ex {
    // C(k, m) = k (k-1) … (k-m+1) / m!
    let mut acc = Ex::Num(1.0 / fact(m as u32));
    for q in 0..m {
        acc = mul(acc, add(k.clone(), Ex::Num(-(q as f64))));
    }
    acc
}

fn iztrans(e: &Ex, z: &str, k: &str) -> R<Ex> {
    let (n, d) = to_rational(&simplify_ex(e), z).ok_or("iztrans: the expression must be a ratio of polynomials in z with numeric coefficients")?;
    let (n, d) = reduce_rational(&n, &d);
    // Partial fractions of F(z)/z, then multiply back by z.
    let dz = pmul(&d, &[1.0, 0.0]);
    let (terms, kpoly) = partial_fractions(&n, &dz)?;
    let kv = || Ex::Var(k.into());
    let mut acc = Ex::Num(0.0);
    let kt = trim(&kpoly);
    if kt.len() > 1 || kt[0] != 0.0 {
        return Err("iztrans: F(z) has more zeros than poles (a non-causal sequence)".into());
    }
    let mut done = vec![false; terms.len()];
    for i in 0..terms.len() {
        if done[i] {
            continue;
        }
        let (r, p, m) = terms[i];
        done[i] = true;
        if p.abs() < 1e-12 {
            // r z / z^m = r z^{-(m-1)} → r δ(k - (m-1))
            let delta = func("kroneckerDelta", add(kv(), Ex::Num(-((m - 1) as f64))));
            acc = add(acc, mul(num_ex(r.re), delta));
            continue;
        }
        // r z/(z-p)^m → r C(k, m-1) p^{k-m+1}
        let comb = binom_k(kv(), m - 1);
        let q = r / p.powi(m as i32 - 1);
        if p.im.abs() < 1e-10 {
            acc = add(acc, mul(mul(num_ex(q.re), comb), pow(num_ex(p.re), kv())));
        } else {
            if let Some(j) = (i + 1..terms.len()).find(|&j| !done[j] && terms[j].2 == m && (terms[j].1 - p.conj()).abs() < 1e-8 * (1.0 + p.abs())) {
                done[j] = true;
            }
            let (rad, th) = (p.abs(), p.arg().abs());
            let qq = if p.im > 0.0 { q } else { q.conj() };
            let mag = if (rad - 1.0).abs() < 1e-12 { Ex::Num(1.0) } else { pow(num_ex(rad), kv()) };
            let cos_part = mul(num_ex(2.0 * qq.re), func("cos", mul(num_ex(th), kv())));
            let sin_part = mul(num_ex(-2.0 * qq.im), func("sin", mul(num_ex(th), kv())));
            acc = add(acc, mul(mul(comb, mag), add(cos_part, sin_part)));
        }
    }
    Ok(acc)
}

// ----- calculus -----

fn diff(e: &Ex, v: &str) -> Ex {
    match e {
        Ex::Num(_) => Ex::Num(0.0),
        Ex::Var(n) => Ex::Num(if n == v { 1.0 } else { 0.0 }),
        Ex::Add(items) => items.iter().fold(Ex::Num(0.0), |acc, x| add(acc, diff(x, v))),
        Ex::Mul(items) => {
            let mut acc = Ex::Num(0.0);
            for i in 0..items.len() {
                let mut term = diff(&items[i], v);
                for (j, it) in items.iter().enumerate() {
                    if j != i {
                        term = mul(term, it.clone());
                    }
                }
                acc = add(acc, term);
            }
            acc
        }
        Ex::Pow(b, x) => {
            if let Ex::Num(p) = **x {
                // d(b^p) = p b^{p-1} b'
                return mul(mul(Ex::Num(p), pow((**b).clone(), Ex::Num(p - 1.0))), diff(b, v));
            }
            // d(b^x) = b^x (x' ln b + x b'/b)
            let lnb = func("log", (**b).clone());
            mul(e.clone(), add(mul(diff(x, v), lnb), mul((**x).clone(), div(diff(b, v), (**b).clone()))))
        }
        Ex::Fn(name, args) => {
            if name == "matrix" {
                return Ex::Fn(name.clone(), args.iter().enumerate().map(|(k, x)| if k < 2 { x.clone() } else { diff(x, v) }).collect());
            }
            // Derivatives of an unknown function y(t) stay as diff(y(t), t, n).
            if name == "diff"
                && let [inner, Ex::Var(x), Ex::Num(n)] = args.as_slice()
            {
                return if x == v { Ex::Fn("diff".into(), vec![inner.clone(), Ex::Var(x.clone()), Ex::Num(n + 1.0)]) } else { Ex::Num(0.0) };
            }
            if is_symfun(name) {
                return match args.as_slice() {
                    [Ex::Var(x)] if x == v => Ex::Fn("diff".into(), vec![e.clone(), Ex::Var(x.clone()), Ex::Num(1.0)]),
                    _ => Ex::Num(0.0),
                };
            }
            let a = &args[0];
            let da = diff(a, v);
            let outer = match name.as_str() {
                "sin" => func("cos", a.clone()),
                "cos" => neg(func("sin", a.clone())),
                "tan" => pow(func("cos", a.clone()), Ex::Num(-2.0)),
                "exp" => func("exp", a.clone()),
                "log" => pow(a.clone(), Ex::Num(-1.0)),
                "sqrt" => mul(Ex::Num(0.5), pow(a.clone(), Ex::Num(-0.5))),
                "sinh" => func("cosh", a.clone()),
                "cosh" => func("sinh", a.clone()),
                "atan" => pow(add(Ex::Num(1.0), pow(a.clone(), Ex::Num(2.0))), Ex::Num(-1.0)),
                "heaviside" => func("dirac", a.clone()),
                "abs" => func("sign", a.clone()),
                _ => Ex::Fn(format!("{name}'"), vec![a.clone()]),
            };
            mul(outer, da)
        }
    }
}

/// ∫ t^n e^{w t} dt = e^{wt} Σ_k (-1)^k n!/(n-k)! t^{n-k} / w^{k+1} (complex w ≠ 0).
fn integrate_term(term: &Term, v: &str) -> R<Ex> {
    if term.delay.is_some() || term.impulse {
        return Err("int: steps and impulses aren't supported".into());
    }
    let x = || Ex::Var(v.into());
    let w = match term.trig {
        Trig::None => C::real(term.a),
        Trig::Sin(b) | Trig::Cos(b) => c(term.a, b),
    };
    let n = term.n;
    if w.abs() < 1e-14 {
        // c t^n → c t^{n+1}/(n+1)
        return Ok(mul(Ex::Num(term.c / (n + 1) as f64), pow(x(), Ex::Num((n + 1) as f64))));
    }
    // Coefficients of t^{n-k}: (-1)^k n!/(n-k)! / w^{k+1}
    let coef = |k: u32| -> C { C::real(if k.is_multiple_of(2) { 1.0 } else { -1.0 } * fact(n) / fact(n - k)) / w.powi(k as i32 + 1) };
    let expo = if term.a == 0.0 { Ex::Num(1.0) } else { func("exp", mul(num_ex(term.a), x())) };
    let mut acc = Ex::Num(0.0);
    for k in 0..=n {
        let cf = coef(k) * C::real(term.c);
        let tp = pow(x(), Ex::Num((n - k) as f64));
        let piece = match term.trig {
            Trig::None => mul(num_ex(cf.re), tp),
            // e^{(a+jb)t} = e^{at}(cos + j sin); the real part for cos, the imaginary for sin.
            Trig::Cos(b) => mul(tp, add(mul(num_ex(cf.re), func("cos", mul(num_ex(b), x()))), mul(num_ex(-cf.im), func("sin", mul(num_ex(b), x()))))),
            Trig::Sin(b) => mul(tp, add(mul(num_ex(cf.im), func("cos", mul(num_ex(b), x()))), mul(num_ex(cf.re), func("sin", mul(num_ex(b), x()))))),
        };
        acc = add(acc, piece);
    }
    Ok(mul(expo, acc))
}

fn integrate(e: &Ex, v: &str) -> R<Ex> {
    let e = expand(e);
    if let Some(terms) = decompose(&e, v) {
        let mut acc = Ex::Num(0.0);
        for t in &terms {
            acc = add(acc, integrate_term(t, v)?);
        }
        return Ok(acc);
    }
    // Rational functions: partial fractions, then logs and powers.
    if let Some((n, d)) = to_rational(&e, v) {
        let (n, d) = reduce_rational(&n, &d);
        let (terms, k) = partial_fractions(&n, &d)?;
        let x = || Ex::Var(v.into());
        let mut acc = Ex::Num(0.0);
        let kt = trim(&k);
        for (i, &cf) in kt.iter().enumerate() {
            let pw = (kt.len() - 1 - i) as f64;
            if cf != 0.0 {
                acc = add(acc, mul(Ex::Num(cf / (pw + 1.0)), pow(x(), Ex::Num(pw + 1.0))));
            }
        }
        for (r, p, m) in terms {
            if p.im.abs() > 1e-10 || r.im.abs() > 1e-10 {
                return Err("int: rational functions with complex poles aren't supported yet".into());
            }
            let lin = add(x(), num_ex(-p.re));
            if m == 1 {
                acc = add(acc, mul(num_ex(r.re), func("log", lin)));
            } else {
                acc = add(acc, mul(num_ex(r.re / (1.0 - m as f64)), pow(lin, Ex::Num(1.0 - m as f64))));
            }
        }
        return Ok(acc);
    }
    Err("int: no closed form found for this expression".into())
}

/// Every product of a term of `acc` with a term of `x` (x may be a sum).
fn distribute(acc: &[Ex], x: &Ex) -> Vec<Ex> {
    let parts: Vec<Ex> = match x {
        Ex::Add(v) => v.clone(),
        o => vec![o.clone()],
    };
    let mut next = Vec::new();
    for a in acc {
        for p in &parts {
            next.push(mul(a.clone(), p.clone()));
        }
    }
    next
}

/// Multiplies out products of sums and whole powers of sums.
fn expand(e: &Ex) -> Ex {
    match e {
        Ex::Add(items) => items.iter().fold(Ex::Num(0.0), |acc, x| add(acc, expand(x))),
        Ex::Mul(items) => {
            let mut acc = vec![Ex::Num(1.0)];
            for it in items {
                acc = distribute(&acc, &expand(it));
            }
            acc.into_iter().fold(Ex::Num(0.0), add)
        }
        Ex::Pow(b, x) => {
            let base = expand(b);
            if let (Ex::Add(_), Ex::Num(p)) = (&base, &**x)
                && p.fract() == 0.0
                && *p > 0.0
                && *p <= 12.0
            {
                let mut acc = vec![Ex::Num(1.0)];
                for _ in 0..*p as usize {
                    acc = distribute(&acc, &base);
                }
                return acc.into_iter().fold(Ex::Num(0.0), add);
            }
            pow(base, (**x).clone())
        }
        Ex::Fn(n, a) if a.len() == 1 => func(n, expand(&a[0])),
        Ex::Fn(n, a) => Ex::Fn(n.clone(), a.iter().map(expand).collect()),
        other => other.clone(),
    }
}

fn simplify_ex(e: &Ex) -> Ex {
    let mut vs = Vec::new();
    vars_of(e, &mut vs);
    if vs.len() == 1
        && let Some((n, d)) = to_rational(e, &vs[0])
    {
        return rational_ex(&n, &d, &vs[0]);
    }
    if vs.is_empty()
        && let Some(v) = eval_num(e, &BTreeMap::new())
    {
        return Ex::Num(v);
    }
    contract_trig(&expand(e))
}

fn partfrac(e: &Ex, v: &str) -> R<Ex> {
    let (n, d) = to_rational(e, v).ok_or("partfrac: needs a ratio of polynomials with numeric coefficients")?;
    let (n, d) = reduce_rational(&n, &d);
    let (terms, k) = partial_fractions(&n, &d)?;
    let x = || Ex::Var(v.into());
    let mut acc = poly_ex(&k, v);
    let mut done = vec![false; terms.len()];
    for i in 0..terms.len() {
        if done[i] {
            continue;
        }
        let (r, p, m) = terms[i];
        done[i] = true;
        if p.im.abs() < 1e-10 {
            acc = add(acc, mul(num_ex(r.re), pow(add(x(), num_ex(-p.re)), Ex::Num(-(m as f64)))));
        } else {
            if let Some(j) = (i + 1..terms.len()).find(|&j| !done[j] && terms[j].2 == m && (terms[j].1 - p.conj()).abs() < 1e-8 * (1.0 + p.abs())) {
                done[j] = true;
            }
            if m > 1 {
                return Err("partfrac: repeated complex poles aren't supported yet".into());
            }
            // r/(x-p) + r̄/(x-p̄) = (2Re(r) x - 2Re(r p̄)) / (x² - 2Re(p) x + |p|²)
            let top = add(mul(num_ex(2.0 * r.re), x()), num_ex(-2.0 * (r * p.conj()).re));
            let bottom = poly_ex(&[1.0, -2.0 * p.re, p.abs() * p.abs()], v);
            acc = add(acc, mul(top, pow(bottom, Ex::Num(-1.0))));
        }
    }
    Ok(acc)
}

fn factor_ex(e: &Ex, v: &str) -> R<Ex> {
    let (n, d) = to_rational(e, v).ok_or("factor: needs a polynomial or ratio of polynomials with numeric coefficients")?;
    let (n, d) = reduce_rational(&n, &d);
    let factors = |p: &[f64]| -> Ex {
        let p = trim(p);
        let lead = p[0];
        let mut acc = Ex::Num(lead);
        let rs = roots_c(&p);
        let mut used = vec![false; rs.len()];
        for i in 0..rs.len() {
            if used[i] {
                continue;
            }
            used[i] = true;
            let r = rs[i];
            if r.im.abs() < 1e-10 {
                acc = mul(acc, add(Ex::Var(v.into()), num_ex(-r.re)));
            } else {
                if let Some(j) = (i + 1..rs.len()).find(|&j| !used[j] && (rs[j] - r.conj()).abs() < 1e-8 * (1.0 + r.abs())) {
                    used[j] = true;
                }
                acc = mul(acc, poly_ex(&[1.0, -2.0 * r.re, r.abs() * r.abs()], v));
            }
        }
        acc
    };
    let top = factors(&n);
    if d.len() == 1 {
        return Ok(mul(top, Ex::Num(1.0 / d[0])));
    }
    Ok(mul(top, pow(factors(&d), Ex::Num(-1.0))))
}

fn limit(e: &Ex, v: &str, at: f64) -> R<Ex> {
    if let Some((n, d)) = to_rational(e, v) {
        let (n, d) = reduce_rational(&n, &d);
        if at.is_infinite() {
            let (dn, dd) = (n.len(), d.len());
            return Ok(Ex::Num(if dn < dd {
                0.0
            } else if dn == dd {
                n[0] / d[0]
            } else {
                f64::INFINITY * (n[0] / d[0]).signum() * if at < 0.0 && (dn - dd) % 2 == 1 { -1.0 } else { 1.0 }
            }));
        }
        let nv = polyval_c(&n, C::real(at)).re;
        let dv = polyval_c(&d, C::real(at)).re;
        return Ok(Ex::Num(if dv == 0.0 { if nv == 0.0 { f64::NAN } else { f64::INFINITY * nv.signum() } } else { nv / dv }));
    }
    // Numeric approach from both sides.
    let mut vars = BTreeMap::new();
    let x = if at.is_infinite() { at.signum() * 1e3 } else { at };
    let h = 1e-7 * (1.0 + x.abs());
    vars.insert(v.to_string(), x + h);
    let a = eval_num(e, &vars);
    vars.insert(v.to_string(), x - h);
    let bv = eval_num(e, &vars);
    match (a, bv) {
        (Some(a), Some(bb)) if (a - bb).abs() < 1e-4 * (1.0 + a.abs()) => {
            let m = (a + bb) / 2.0;
            Ok(match num_ex((m * 1e8).round() / 1e8) {
                Ex::Num(v) if v.abs() < 1e-10 => Ex::Num(0.0),
                e => e,
            })
        }
        (Some(a), _) if at.is_infinite() => Ok(Ex::Num(if a.abs() < 1e-12 { 0.0 } else { a })),
        _ => Err("limit: no limit found (the sides disagree)".into()),
    }
}

// ----- display -----

/// A number as an exact-looking fraction when it is one with a small denominator.
fn num_text(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Inf".into() } else { "-Inf".into() };
    }
    if v == v.round() && v.abs() < 1e12 {
        return format!("{}", v as i64);
    }
    if v.abs() < 1e-12 {
        return "0".into();
    }
    for q in 2..=1000i64 {
        let p = v * q as f64;
        if p.round() != 0.0 && (p - p.round()).abs() < 1e-9 * p.abs().max(1.0) {
            return format!("{}/{q}", p.round() as i64);
        }
    }
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

struct Disp<'a>(&'a Ex);

fn prec(e: &Ex) -> u8 {
    match e {
        Ex::Add(_) => 1,
        Ex::Mul(_) => 2,
        Ex::Num(v) if *v < 0.0 || num_text(*v).contains('/') => 2,
        Ex::Pow(..) => 3,
        _ => 4,
    }
}

fn wrap(e: &Ex, min: u8) -> String {
    let s = format!("{}", Disp(e));
    if prec(e) < min { format!("({s})") } else { s }
}

impl fmt::Display for Disp<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Ex::Num(v) => write!(f, "{}", num_text(*v)),
            Ex::Var(n) => write!(f, "{n}"),
            Ex::Add(items) => {
                // Highest power of the first variable first, constants last.
                let mut items = items.clone();
                items.sort_by(|a, b| degree_key(b).total_cmp(&degree_key(a)));
                for (k, it) in items.iter().enumerate() {
                    let (cf, rest) = split_coef(it);
                    if k == 0 {
                        write!(f, "{}", Disp(it))?;
                    } else if cf < 0.0 {
                        let pos = scale_ex(-cf, rest);
                        write!(f, " - {}", wrap(&pos, 2))?;
                    } else {
                        write!(f, " + {}", Disp(it))?;
                    }
                }
                Ok(())
            }
            Ex::Mul(items) => {
                let mut top: Vec<&Ex> = Vec::new();
                let mut bottom: Vec<Ex> = Vec::new();
                let mut coef = 1.0;
                for it in items {
                    match it {
                        Ex::Num(v) => coef *= v,
                        Ex::Pow(b, x) if matches!(**x, Ex::Num(p) if p < 0.0) => {
                            let Ex::Num(p) = **x else { continue };
                            bottom.push(pow((**b).clone(), Ex::Num(-p)));
                        }
                        other => top.push(other),
                    }
                }
                let mut s = String::new();
                if coef == -1.0 && !top.is_empty() {
                    s.push('-');
                } else if coef != 1.0 || top.is_empty() {
                    s.push_str(&num_text(coef));
                    if !top.is_empty() {
                        s.push('*');
                    }
                }
                let tops: Vec<String> = top.iter().map(|x| wrap(x, 3)).collect();
                s.push_str(&tops.join("*"));
                if !bottom.is_empty() {
                    let bots: Vec<String> = bottom.iter().map(|x| wrap(x, 3)).collect();
                    let den = if bots.len() > 1 { format!("({})", bots.join("*")) } else { bots[0].clone() };
                    // A lone `1/x` or `(…)/(…)`
                    if top.len() > 1 {
                        s = format!("({})", tops.join("*"));
                        if coef != 1.0 {
                            s = format!("{}*{s}", num_text(coef));
                        }
                    }
                    s.push('/');
                    s.push_str(&den);
                }
                write!(f, "{s}")
            }
            Ex::Pow(b, x) => {
                if let Ex::Num(p) = **x
                    && p < 0.0
                {
                    return write!(f, "1/{}", wrap(&pow((**b).clone(), Ex::Num(-p)), 4));
                }
                write!(f, "{}^{}", wrap(b, 4), wrap(x, 4))
            }
            Ex::Fn(n, args) => {
                if let Some((rows, cols, items)) = mat_parts(self.0) {
                    // One line per row, the columns aligned.
                    let cells: Vec<String> = items.iter().map(|x| format!("{}", Disp(x))).collect();
                    let widths: Vec<usize> = (0..cols).map(|j| (0..rows).map(|r| cells[j * rows + r].chars().count()).max().unwrap_or(0)).collect();
                    let lines: Vec<String> = (0..rows)
                        .map(|r| {
                            format!("[{}]", (0..cols).map(|j| format!("{:>w$}", cells[j * rows + r], w = widths[j])).collect::<Vec<_>>().join(", "))
                        })
                        .collect();
                    return write!(f, "{}", lines.join("\n"));
                }
                if n == "diff"
                    && let [inner, x, Ex::Num(k)] = args.as_slice()
                {
                    return if *k == 1.0 {
                        write!(f, "diff({}, {})", Disp(inner), Disp(x))
                    } else {
                        write!(f, "diff({}, {}, {})", Disp(inner), Disp(x), num_text(*k))
                    };
                }
                if n == "==" && args.len() == 2 {
                    return write!(f, "{} == {}", Disp(&args[0]), Disp(&args[1]));
                }
                let a: Vec<String> = args.iter().map(|x| format!("{}", Disp(x))).collect();
                write!(f, "{n}({})", a.join(", "))
            }
        }
    }
}

fn degree_key(e: &Ex) -> f64 {
    match e {
        Ex::Num(_) => -1.0,
        Ex::Var(_) => 1.0,
        Ex::Pow(b, x) if matches!(**b, Ex::Var(_)) => match **x {
            Ex::Num(p) => p,
            _ => 0.5,
        },
        Ex::Mul(items) => items.iter().map(degree_key).fold(0.0, f64::max),
        _ => 0.0,
    }
}

impl fmt::Display for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", Disp(&self.0))
    }
}

// ----- the language's view -----

fn to_ex(v: &Value) -> R<Ex> {
    match v {
        Value::Sym(s) => Ok(s.0.clone()),
        Value::Num(m) if m.len() == 1 => Ok(Ex::Num(m.data[0])),
        Value::Num(m) if m.len() > 1 => Ok(mat_new(m.rows, m.cols, m.data.iter().map(|v| Ex::Num(*v)).collect())),
        Value::Cplx(m) if m.len() == 1 => Ok(add(Ex::Num(m.data[0].re), mul(Ex::Num(m.data[0].im), Ex::Var("1i".into())))),
        Value::Cplx(_) => Err("complex matrices can't go into a symbolic expression".into()),
        Value::Str(s) => {
            // sym('x') or an expression string: parse it with the variables as symbols.
            if s.chars().all(|ch| ch.is_alphanumeric() || ch == '_') && s.chars().next().is_some_and(char::is_alphabetic) {
                Ok(Ex::Var(s.clone()))
            } else {
                let mut it = Interp::new();
                let e = Interp::parse_expr(s)?;
                let mut names = Vec::new();
                collect_idents(&e, &mut names);
                for n in names {
                    if !crate::mlang::builtins::exists(&n) {
                        it.set(&n, Value::Sym(Rc::new(Sym(Ex::Var(n.clone())))));
                    }
                }
                match it.eval_expr(&e)? {
                    Value::Sym(s) => Ok(s.0.clone()),
                    Value::Num(m) if m.len() == 1 => Ok(Ex::Num(m.data[0])),
                    _ => Err("sym: not an expression".into()),
                }
            }
        }
        other => Err(format!("a {} can't be part of a symbolic expression", other.type_name())),
    }
}

fn collect_idents(e: &crate::mlang::parser::Expr, out: &mut Vec<String>) {
    use crate::mlang::parser::Expr as E;
    match e {
        E::Ident(n) => out.push(n.clone()),
        E::Call(_, a) => a.iter().for_each(|x| collect_idents(x, out)),
        E::Unary(_, a) | E::Transpose(a, _) => collect_idents(a, out),
        E::Binary(_, a, b) => {
            collect_idents(a, out);
            collect_idents(b, out);
        }
        _ => {}
    }
}

fn symv(e: Ex) -> Value {
    Value::Sym(Rc::new(Sym(e)))
}

pub fn binary(op: &str, a: &Value, b: &Value) -> R<Value> {
    let x = to_ex(a)?;
    let y = to_ex(b)?;
    if mat_parts(&x).is_some() || mat_parts(&y).is_some() {
        return mat_binary(op, &x, &y).map(symv);
    }
    Ok(symv(match op {
        "+" => add(x, y),
        "-" => add(x, neg(y)),
        "*" | ".*" => mul(x, y),
        "/" | "./" => div(x, y),
        "\\" | ".\\" => div(y, x),
        "^" | ".^" => pow(x, y),
        "==" => Ex::Fn("==".into(), vec![x, y]),
        other => return Err(format!("operator {other} isn't defined for symbolic expressions")),
    }))
}

pub fn unary(op: &str, s: &Sym) -> R<Value> {
    match op {
        "-" => Ok(symv(neg(s.0.clone()))),
        "+" => Ok(symv(s.0.clone())),
        _ => Err("~ isn't defined for symbolic expressions".into()),
    }
}

pub fn concat(rows: &[Vec<Value>]) -> R<Value> {
    // [v; x] with v still empty (v = sym([])) is x.
    let kept: Vec<Vec<Value>> = rows
        .iter()
        .map(|r| r.iter().filter(|v| !matches!(v, Value::Num(m) if m.is_empty())).cloned().collect::<Vec<Value>>())
        .filter(|r| !r.is_empty())
        .collect();
    let rows = kept.as_slice();
    let all: Vec<&Value> = rows.iter().flatten().collect();
    if all.len() == 1 {
        return Ok(all[0].clone());
    }
    // Blocks side by side in each row, the rows one over another.
    let mut lines: Vec<(usize, usize, Vec<Ex>)> = Vec::new();
    for row in rows {
        let mut line: Option<(usize, usize, Vec<Ex>)> = None;
        for v in row {
            let e = to_ex(v)?;
            let (r, c, items) = mat_parts(&e).unwrap_or((1, 1, vec![e]));
            line = Some(match line {
                None => (r, c, items),
                Some((lr, lc, mut li)) => {
                    if lr != r {
                        return Err("horizontal dimensions mismatch in a symbolic matrix".into());
                    }
                    li.extend(items);
                    (lr, lc + c, li)
                }
            });
        }
        if let Some(l) = line {
            lines.push(l);
        }
    }
    let cols = lines.first().map_or(0, |l| l.1);
    if lines.iter().any(|l| l.1 != cols) {
        return Err("vertical dimensions mismatch in a symbolic matrix".into());
    }
    let total: usize = lines.iter().map(|l| l.0).sum();
    let mut items = vec![Ex::Num(0.0); total * cols];
    let mut at = 0;
    for (r, _, li) in &lines {
        for j in 0..cols {
            for i in 0..*r {
                items[j * total + at + i] = li[j * r + i].clone();
            }
        }
        at += r;
    }
    Ok(symv(mat_new(total, cols, items)))
}

/// `A(r, c) = x` where A or x is symbolic: A with that element set, grown if it has to.
/// `single` is a position given with one index, which counts along a vector.
pub fn assign_element(base: Option<&Value>, pos: (usize, usize), rhs: &Value) -> R<Value> {
    let (mut rows, mut cols, mut items) = match base {
        None => (0, 0, Vec::new()),
        Some(Value::Num(m)) if m.is_empty() => (0, 0, Vec::new()),
        Some(v) => {
            let e = to_ex(v)?;
            mat_parts(&e).unwrap_or((1, 1, vec![e]))
        }
    };
    let value = to_ex(rhs)?;
    if mat_parts(&value).is_some() {
        return Err("a symbolic matrix takes one element at a time: A(i, j) = x".into());
    }
    let (r, c) = pos;
    if r >= rows || c >= cols {
        let (nr, nc) = (rows.max(r + 1), cols.max(c + 1));
        let mut grown = vec![Ex::Num(0.0); nr * nc];
        for j in 0..cols {
            for i in 0..rows {
                grown[j * nr + i] = items[j * rows + i].clone();
            }
        }
        (rows, cols, items) = (nr, nc, grown);
    }
    items[c * rows + r] = value;
    Ok(symv(mat_new(rows, cols, items)))
}

/// Rows and columns: of the matrix, or 1 by 1.
pub fn shape(s: &Sym) -> (usize, usize) {
    mat_parts(&s.0).map_or((1, 1), |(r, c, _)| (r, c))
}

/// f(2) on an expression of one variable.
pub fn call_sym(s: &Sym, args: &[Value]) -> R<Value> {
    if let Some((rows, cols, items)) = mat_parts(&s.0) {
        // A(i, j) or A(k): the elements picked, as numbers count them (from 1, down the columns).
        let list = |v: &Value, size: usize| -> R<Vec<usize>> {
            match v {
                Value::Str(t) if t == ":" => Ok((0..size).collect()),
                other => {
                    let m = crate::mlang::interp::num(other.clone())?;
                    m.data
                        .iter()
                        .map(|x| {
                            if *x >= 1.0 && (*x as usize) <= size && x.fract() == 0.0 {
                                Ok(*x as usize - 1)
                            } else {
                                Err(format!("index {x} is out of bounds"))
                            }
                        })
                        .collect()
                }
            }
        };
        return match args {
            [k] => {
                let picks = list(k, items.len())?;
                Ok(symv(if picks.len() == 1 {
                    items[picks[0]].clone()
                } else {
                    mat_new(
                        if rows == 1 { 1 } else { picks.len() },
                        if rows == 1 { picks.len() } else { 1 },
                        picks.iter().map(|p| items[*p].clone()).collect(),
                    )
                }))
            }
            [r, c] => {
                let (rs, cs) = (list(r, rows)?, list(c, cols)?);
                let mut picked: Vec<Ex> = Vec::with_capacity(rs.len() * cs.len());
                for j in &cs {
                    for i in &rs {
                        picked.push(items[j * rows + i].clone());
                    }
                }
                Ok(symv(if picked.len() == 1 { picked[0].clone() } else { mat_new(rs.len(), cs.len(), picked) }))
            }
            _ => Err("a symbolic matrix takes one or two indices".into()),
        };
    }
    if matches!(s.0, Ex::Var(_)) && args.iter().all(|a| matches!(a, Value::Num(m) if m.is_scalar() && m.data[0] == 1.0)) {
        // A single symbol is a 1x1 matrix: x(1) is x.
        return Ok(symv(s.0.clone()));
    }
    let mut vs = Vec::new();
    vars_of(&s.0, &mut vs);
    if vs.len() != 1 || args.len() != 1 {
        return Err("f(x) on a symbolic expression needs exactly one variable in it; use subs(f, var, value)".into());
    }
    let with = to_ex(&args[0])?;
    Ok(symv(simplify_light(subst(&s.0, &vs[0], &with))))
}

fn simplify_light(e: Ex) -> Ex {
    let mut vs = Vec::new();
    vars_of(&e, &mut vs);
    if vs.is_empty()
        && let Some(v) = eval_num(&e, &BTreeMap::new())
    {
        return Ex::Num(clean_num(v));
    }
    e
}

fn sym_arg(args: &[Value], k: usize, f: &str) -> R<Ex> {
    to_ex(args.get(k).ok_or(format!("{f}: missing argument {}", k + 1))?)
}

fn var_arg(args: &[Value], k: usize) -> Option<String> {
    match args.get(k) {
        Some(Value::Sym(s)) => match &s.0 {
            Ex::Var(n) => Some(n.clone()),
            _ => None,
        },
        Some(Value::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// The variable an operation works on: given, else the default one (t, s, x, k, z…) present.
fn default_var(e: &Ex, prefer: &[&str]) -> Option<String> {
    let mut vs = Vec::new();
    vars_of(e, &mut vs);
    for p in prefer {
        if vs.iter().any(|v| v == p) {
            return Some((*p).to_string());
        }
    }
    vs.sort();
    vs.into_iter().next()
}

fn is_sym_call(args: &[Value]) -> bool {
    args.iter().any(|a| matches!(a, Value::Sym(_)))
}

pub fn builtin(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    // Numeric functions shared with symbolic ones: only take over when a symbol is involved.
    let shared =
        ["diff", "int", "double", "char", "solve", "expand", "factor", "limit", "heaviside", "dirac", "subs", "simplify", "taylor", "coeffs"];
    let elementwise = ["sin", "cos", "tan", "exp", "log", "sqrt", "abs", "sinh", "cosh", "atan"];
    if elementwise.contains(&name) && is_sym_call(args) {
        return Some(sym_arg(args, 0, name).map(|e| vec![symv(func(name, e))]));
    }
    if let Some(r) = extra(it, name, args) {
        return Some(r);
    }
    if !NAMES.contains(&name) {
        return None;
    }
    // On a matrix these work element by element.
    if is_sym_call(args)
        && matches!(
            name,
            "diff"
                | "int"
                | "subs"
                | "simplify"
                | "expand"
                | "factor"
                | "laplace"
                | "ilaplace"
                | "ztrans"
                | "iztrans"
                | "limit"
                | "taylor"
                | "partfrac"
                | "vpa"
                | "double"
        )
        && let Some(Value::Sym(first)) = args.first()
        && let Some((rows, cols, items)) = mat_parts(&first.0)
    {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let mut one = args.to_vec();
            one[0] = symv(item);
            match builtin(it, name, &one, 1) {
                Some(Ok(mut v)) if !v.is_empty() => match to_ex(&v.remove(0)) {
                    Ok(e) => out.push(e),
                    Err(e) => return Some(Err(e)),
                },
                Some(Err(e)) => return Some(Err(e)),
                _ => return Some(Err(format!("{name}: no result for an element of the matrix"))),
            }
        }
        if name == "double" {
            // Numbers, as a numeric matrix.
            let data: Option<Vec<f64>> = out.iter().map(|e| eval_num(e, &BTreeMap::new())).collect();
            return Some(match data {
                Some(d) => Ok(vec![Value::Num(crate::mlang::Matrix::new(rows, cols, d))]),
                None => Err("double: the matrix still has variables (use subs first)".into()),
            });
        }
        return Some(Ok(vec![symv(mat_new(rows, cols, out))]));
    }
    if shared.contains(&name) && !is_sym_call(args) {
        return match name {
            "diff" => None, // numeric diff in builtins
            "heaviside" => Some(crate::mlang::builtins::arg_m(args, 0, name).map(|m| {
                vec![Value::Num(m.map(|v| {
                    if v > 0.0 {
                        1.0
                    } else if v < 0.0 {
                        0.0
                    } else {
                        0.5
                    }
                }))]
            })),
            "dirac" => {
                Some(crate::mlang::builtins::arg_m(args, 0, name).map(|m| vec![Value::Num(m.map(|v| if v == 0.0 { f64::INFINITY } else { 0.0 }))]))
            }
            "double" => Some(match args.first() {
                Some(Value::Str(s)) => Ok(vec![Value::Num(Matrix::row(s.chars().map(|ch| ch as u32 as f64).collect()))]),
                Some(v) => Ok(vec![v.clone()]),
                None => Err("double: needs a value".into()),
            }),
            "char" => Some(Ok(vec![Value::Str(args.first().map(|v| v.to_string()).unwrap_or_default())])),
            _ => Some(Err(format!("{name}: give a symbolic expression (after syms x)"))),
        };
    }
    Some(sym_call(it, name, args, nout))
}

fn sym_call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    match name {
        "syms" => {
            for a in args {
                let n = a.to_string();
                if matches!(n.as_str(), "real" | "positive" | "integer" | "clear") {
                    continue;
                }
                // y(t): an unknown function of t.
                if let Some((fname, rest)) = n.split_once('(') {
                    let var = rest.trim_end_matches(')').trim().to_string();
                    SYMFUNS.with(|s| s.borrow_mut().insert(fname.to_string()));
                    it.set(&var, symv(Ex::Var(var.clone())));
                    it.set(fname, symv(Ex::Fn(fname.to_string(), vec![Ex::Var(var)])));
                    continue;
                }
                it.set(&n, symv(Ex::Var(n.clone())));
            }
            Ok(Vec::new())
        }
        "sym" => match args.first() {
            // sym([]): nothing yet; rows are added to it later.
            Some(Value::Num(m)) if m.is_empty() => Ok(vec![Value::Num(m.clone())]),
            _ => Ok(vec![symv(sym_arg(args, 0, f)?)]),
        },
        "laplace" => {
            let e = sym_arg(args, 0, f)?;
            let t = var_arg(args, 1).or_else(|| default_var(&e, &["t"])).unwrap_or_else(|| "t".into());
            let s = var_arg(args, 2).unwrap_or_else(|| if t == "s" { "z".into() } else { "s".into() });
            Ok(vec![symv(
                laplace(&e, &t, &s)
                    .or_else(|first| laplace_letters(&e, &t, &s).map_err(|second| if has_letters(&e, &t) { second } else { first }))?,
            )])
        }
        "ilaplace" => {
            let e = sym_arg(args, 0, f)?;
            let s = var_arg(args, 1).or_else(|| default_var(&e, &["s"])).unwrap_or_else(|| "s".into());
            let t = var_arg(args, 2).unwrap_or_else(|| if s == "t" { "x".into() } else { "t".into() });
            Ok(vec![symv(
                ilaplace(&e, &s, &t)
                    .or_else(|first| ilaplace_letters(&e, &s, &t).map_err(|second| if has_letters(&e, &s) { second } else { first }))?,
            )])
        }
        "ztrans" => {
            let e = sym_arg(args, 0, f)?;
            let k = var_arg(args, 1).or_else(|| default_var(&e, &["n", "k"])).unwrap_or_else(|| "n".into());
            let z = var_arg(args, 2).unwrap_or_else(|| "z".into());
            Ok(vec![symv(
                ztrans(&e, &k, &z).or_else(|first| ztrans_letters(&e, &k, &z).map_err(|second| if has_letters(&e, &k) { second } else { first }))?,
            )])
        }
        "iztrans" => {
            let e = sym_arg(args, 0, f)?;
            let z = var_arg(args, 1).or_else(|| default_var(&e, &["z"])).unwrap_or_else(|| "z".into());
            let k = var_arg(args, 2).unwrap_or_else(|| "n".into());
            Ok(vec![symv(iztrans(&e, &z, &k)?)])
        }
        "diff" => {
            let e = sym_arg(args, 0, f)?;
            let mut v = None;
            let mut n = 1;
            for a in &args[1..] {
                match a {
                    Value::Num(m) if m.len() == 1 => n = m.data[0] as usize,
                    other => v = var_arg(std::slice::from_ref(other), 0),
                }
            }
            let v = v.or_else(|| default_var(&e, &["x", "t", "s"])).ok_or("diff: the expression has no variable")?;
            let mut out = e;
            for _ in 0..n {
                out = diff(&out, &v);
            }
            Ok(vec![symv(out)])
        }
        "int" => {
            let e = sym_arg(args, 0, f)?;
            let (v, bounds) = match args.len() {
                1 => (default_var(&e, &["x", "t", "s"]), None),
                2 => (var_arg(args, 1), None),
                3 => (default_var(&e, &["x", "t", "s"]), Some((sym_arg(args, 1, f)?, sym_arg(args, 2, f)?))),
                _ => (var_arg(args, 1), Some((sym_arg(args, 2, f)?, sym_arg(args, 3, f)?))),
            };
            let v = v.ok_or("int: the expression has no variable")?;
            let anti = integrate(&e, &v).or_else(|first| int_letters(&e, &v).map_err(|_| first))?;
            match bounds {
                None => Ok(vec![symv(anti)]),
                Some((a, bb)) => {
                    let at = |x: &Ex| -> R<Ex> {
                        if let Ex::Num(val) = x
                            && val.is_infinite()
                        {
                            return limit(&anti, &v, *val);
                        }
                        Ok(simplify_light(subst(&anti, &v, x)))
                    };
                    let (fb, fa) = (at(&bb)?, at(&a)?);
                    Ok(vec![symv(simplify_light(add(fb, neg(fa))))])
                }
            }
        }
        "subs" => {
            let e = sym_arg(args, 0, f)?;
            if args.len() == 2 {
                // subs(f, value): the single variable.
                let v = default_var(&e, &["x", "t", "s", "z"]).ok_or("subs: the expression has no variable")?;
                let with = sym_arg(args, 1, f)?;
                return Ok(vec![symv(simplify_light(subst(&e, &v, &with)))]);
            }
            // subs(f, old, new): a variable, an expression, or lists of them (vectors, cells).
            let (olds, news) = (ex_list(&args[1])?, ex_list(&args[2])?);
            if news.len() != olds.len() && news.len() != 1 {
                return Err(format!("subs: {} thing(s) to replace and {} value(s)", olds.len(), news.len()));
            }
            // All at once: first to placeholders, so that a new value is not replaced in turn.
            let mut out = e;
            for (k, old) in olds.iter().enumerate() {
                out = replace_ex(&out, old, &Ex::Var(format!("\u{1}{k}")));
            }
            for k in 0..olds.len() {
                let with = if news.len() == 1 { &news[0] } else { &news[k] };
                out = subst(&out, &format!("\u{1}{k}"), with);
            }
            Ok(vec![symv(simplify_light(out))])
        }
        "simplify" | "simple" => Ok(vec![symv(simplify_ex(&sym_arg(args, 0, f)?))]),
        "expand" => Ok(vec![symv(expand(&sym_arg(args, 0, f)?))]),
        "factor" => {
            let e = sym_arg(args, 0, f)?;
            let v = default_var(&e, &["s", "z", "x"]).ok_or("factor: no variable")?;
            Ok(vec![symv(factor_ex(&e, &v)?)])
        }
        "collect" => {
            let e = sym_arg(args, 0, f)?;
            let v = var_arg(args, 1).or_else(|| default_var(&e, &["s", "z", "x"])).ok_or("collect: no variable")?;
            match to_rational(&e, &v) {
                Some((n, d)) => Ok(vec![symv(rational_ex(&n, &d, &v))]),
                None => match poly_coeffs(&e, &v, 12) {
                    Some(cs) => {
                        let x = Ex::Var(v.clone());
                        Ok(vec![symv(
                            cs.iter().enumerate().rev().fold(Ex::Num(0.0), |acc, (k, c)| add(acc, mul(c.clone(), pow(x.clone(), Ex::Num(k as f64))))),
                        )])
                    }
                    None => Ok(vec![symv(expand(&e))]),
                },
            }
        }
        "partfrac" => {
            let e = sym_arg(args, 0, f)?;
            let v = var_arg(args, 1).or_else(|| default_var(&e, &["s", "z", "x"])).ok_or("partfrac: no variable")?;
            Ok(vec![symv(partfrac(&e, &v)?)])
        }
        "numden" => {
            let e = sym_arg(args, 0, f)?;
            let v = default_var(&e, &["s", "z", "x"]).ok_or("numden: no variable")?;
            let (n, d) = to_rational(&e, &v).ok_or("numden: needs a ratio of polynomials")?;
            // As written: no cancelling (simplify does that).
            let (n, d) = (trim(&crate::control::clean(&n)), trim(&crate::control::clean(&d)));
            let k = if d[0] < 0.0 { -1.0 } else { 1.0 };
            Ok(vec![symv(poly_ex(&pscale(&n, k), &v)), symv(poly_ex(&pscale(&d, k), &v))])
        }
        "sym2poly" => {
            let e = sym_arg(args, 0, f)?;
            let v = default_var(&e, &["s", "z", "x"]);
            let p = match v {
                None => vec![eval_num(&e, &BTreeMap::new()).ok_or("sym2poly: not a polynomial")?],
                Some(v) => {
                    let (n, d) = to_rational(&e, &v).ok_or("sym2poly: not a polynomial with numeric coefficients")?;
                    let d = trim(&d);
                    if d.len() != 1 {
                        return Err("sym2poly: not a polynomial (it has a denominator)".into());
                    }
                    pscale(&trim(&n), 1.0 / d[0])
                }
            };
            Ok(vec![Value::Num(Matrix::row(p.into_iter().map(clean_num).collect()))])
        }
        "poly2sym" => {
            let p = crate::mlang::builtins::arg_m(args, 0, f)?;
            let v = var_arg(args, 1).unwrap_or_else(|| "x".into());
            Ok(vec![symv(poly_ex(&p.data, &v))])
        }
        "solve" => {
            let e = sym_arg(args, 0, f)?;
            let e = match e {
                Ex::Fn(n, a) if n == "==" => add(a[0].clone(), neg(a[1].clone())),
                other => other,
            };
            let v = var_arg(args, 1).or_else(|| default_var(&e, &["x", "s", "z", "t"])).ok_or("solve: no variable")?;
            let Some((n, _)) = to_rational(&e, &v) else {
                return Ok(vec![symv(solve_letters(&e, &v)?)]);
            };
            let r = roots_c(&trim(&n));
            if r.iter().all(|z| z.im == 0.0) && nout <= 1 && r.len() == 1 {
                return Ok(vec![symv(Ex::Num(clean_num(r[0].re)))]);
            }
            Ok(vec![CMatrix::column(r).into_value()])
        }
        "pretty" | "latex" => {
            let e = sym_arg(args, 0, f)?;
            it.out.push_str(&format!("\n  {}\n\n", Disp(&e)));
            Ok(Vec::new())
        }
        "char" => Ok(vec![Value::Str(format!("{}", Disp(&sym_arg(args, 0, f)?)))]),
        "double" | "vpa" => {
            let e = sym_arg(args, 0, f)?;
            match eval_num(&e, &BTreeMap::new()) {
                Some(v) => Ok(vec![Value::scalar(v)]),
                None if name == "vpa" => Ok(vec![symv(e)]),
                None => Err("double: the expression still has variables (use subs first)".into()),
            }
        }
        "limit" => {
            let e = sym_arg(args, 0, f)?;
            let v = var_arg(args, 1).or_else(|| default_var(&e, &["x", "s", "z", "t"])).ok_or("limit: no variable")?;
            let at = match args.get(2) {
                Some(a) => crate::mlang::interp::scalar(a, "limit point")?,
                None => 0.0,
            };
            Ok(vec![symv(limit(&e, &v, at)?)])
        }
        "heaviside" | "dirac" | "kroneckerDelta" => Ok(vec![symv(func(name, sym_arg(args, 0, f)?))]),
        "symvar" => {
            let e = sym_arg(args, 0, f)?;
            let mut vs = Vec::new();
            vars_of(&e, &mut vs);
            vs.sort();
            let n = vs.len();
            let mut items: Vec<Ex> = vs.into_iter().map(Ex::Var).collect();
            Ok(vec![if n == 1 { symv(items.remove(0)) } else { symv(mat_new(1, n, items)) }])
        }
        "isSymType" => Ok(vec![Value::scalar(1.0)]),
        "matlabFunction" => {
            let e = sym_arg(args, 0, f)?;
            let mut vs = Vec::new();
            vars_of(&e, &mut vs);
            vs.sort();
            let text = format!("@({}) {}", vs.join(","), Disp(&e).to_string().replace('*', ".*").replace('/', "./").replace('^', ".^"));
            Ok(vec![it.eval_value(&text)?])
        }
        "taylor" => {
            let e = sym_arg(args, 0, f)?;
            let v = default_var(&e, &["x", "t", "s"]).ok_or("taylor: no variable")?;
            let order = 6;
            let mut acc = Ex::Num(0.0);
            let mut d = e;
            for k in 0..order {
                let at = simplify_light(subst(&d, &v, &Ex::Num(0.0)));
                acc = add(acc, mul(mul(at, Ex::Num(1.0 / fact(k))), pow(Ex::Var(v.clone()), Ex::Num(k as f64))));
                d = diff(&d, &v);
            }
            Ok(vec![symv(acc)])
        }
        "coeffs" => {
            let e = sym_arg(args, 0, f)?;
            let v = default_var(&e, &["x", "s", "z"]).ok_or("coeffs: no variable")?;
            let Some((n, d)) = to_rational(&e, &v) else {
                let v = var_arg(args, 1).unwrap_or(v);
                let cs: Vec<Ex> = poly_coeffs(&e, &v, 12).ok_or("coeffs: not a polynomial")?.into_iter().filter(|c| !is_zero(c)).collect();
                return Ok(vec![symv(mat_new(1, cs.len(), cs))]);
            };
            let d = trim(&d);
            let mut p = pscale(&trim(&n), 1.0 / d[0]);
            p.reverse(); // lowest power first, as returned
            Ok(vec![Value::Num(Matrix::row(p))])
        }
        "fplot" | "ezplot" => {
            let e = sym_arg(args, 0, f)?;
            let v = default_var(&e, &["x", "t"]).unwrap_or_else(|| "x".into());
            let range = match args.get(1) {
                Some(Value::Num(m)) if m.len() >= 2 => (m.data[0], m.data[1]),
                _ => (-5.0, 5.0),
            };
            let n = 400;
            let mut xs = Vec::with_capacity(n + 1);
            let mut ys = Vec::with_capacity(n + 1);
            let mut vars = BTreeMap::new();
            for k in 0..=n {
                let x = range.0 + (range.1 - range.0) * k as f64 / n as f64;
                vars.insert(v.clone(), x);
                xs.push(x);
                ys.push(eval_num(&e, &vars).unwrap_or(f64::NAN));
            }
            crate::mlang::builtins_more::add_series(it, vec![crate::mlang::interp::Series::line(xs, ys)]);
            Ok(Vec::new())
        }
        "subexpr" => Ok(vec![symv(sym_arg(args, 0, f)?)]),
        _ => Err(format!("'{name}' isn't available yet")),
    }
}

/// For tests and the console: an expression as text.
pub fn text_of(v: &Value) -> String {
    match v {
        Value::Sym(s) => s.to_string(),
        other => other.to_string(),
    }
}

/// Evaluates an expression of one variable at many points (for plotting).
pub fn eval_at(e: &Sym, var: &str, xs: &[f64]) -> Vec<f64> {
    let mut vars = BTreeMap::new();
    xs.iter()
        .map(|x| {
            vars.insert(var.to_string(), *x);
            eval_num(&e.0, &vars).unwrap_or(f64::NAN)
        })
        .collect()
}

// ----- matrices of expressions -----

thread_local! {
    /// The names declared as unknown functions with `syms y(t)`.
    static SYMFUNS: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

fn is_symfun(name: &str) -> bool {
    SYMFUNS.with(|s| s.borrow().contains(name))
}

/// A matrix is kept as the function `matrix(rows, cols, elements…)`, the elements down the columns.
fn mat_new(rows: usize, cols: usize, items: Vec<Ex>) -> Ex {
    let mut args = vec![Ex::Num(rows as f64), Ex::Num(cols as f64)];
    args.extend(items);
    Ex::Fn("matrix".into(), args)
}

fn mat_parts(e: &Ex) -> Option<(usize, usize, Vec<Ex>)> {
    match e {
        Ex::Fn(n, args) if n == "matrix" && args.len() >= 2 => match (&args[0], &args[1]) {
            (Ex::Num(r), Ex::Num(c)) if args.len() == 2 + (*r as usize) * (*c as usize) => Some((*r as usize, *c as usize, args[2..].to_vec())),
            _ => None,
        },
        _ => None,
    }
}

/// Tidies an element: a ratio of polynomials in one variable is reduced; anything else is kept.
fn tidy(e: Ex) -> Ex {
    let mut vs = Vec::new();
    vars_of(&e, &mut vs);
    if vs.len() <= 1 { simplify_ex(&e) } else { e }
}

fn mat_mul(a: &(usize, usize, Vec<Ex>), b: &(usize, usize, Vec<Ex>)) -> R<Ex> {
    if a.1 != b.0 {
        return Err(format!("symbolic product: a {}x{} matrix can't multiply a {}x{} one", a.0, a.1, b.0, b.1));
    }
    let mut out = Vec::with_capacity(a.0 * b.1);
    for j in 0..b.1 {
        for i in 0..a.0 {
            let mut sum = Ex::Num(0.0);
            for k in 0..a.1 {
                sum = add(sum, mul(a.2[k * a.0 + i].clone(), b.2[j * b.0 + k].clone()));
            }
            out.push(tidy(sum));
        }
    }
    Ok(mat_new(a.0, b.1, out))
}

fn minor(m: &(usize, usize, Vec<Ex>), skip_r: usize, skip_c: usize) -> (usize, usize, Vec<Ex>) {
    let n = m.0;
    let mut items = Vec::with_capacity((n - 1) * (n - 1));
    for j in (0..n).filter(|j| *j != skip_c) {
        for i in (0..n).filter(|i| *i != skip_r) {
            items.push(m.2[j * n + i].clone());
        }
    }
    (n - 1, n - 1, items)
}

fn mat_det(m: &(usize, usize, Vec<Ex>)) -> R<Ex> {
    if m.0 != m.1 {
        return Err("det: the matrix must be square".into());
    }
    if m.0 > 6 {
        return Err("det: symbolic determinants are limited to 6x6".into());
    }
    Ok(match m.0 {
        0 => Ex::Num(1.0),
        1 => m.2[0].clone(),
        n => {
            let mut sum = Ex::Num(0.0);
            for j in 0..n {
                let term = mul(m.2[j * n].clone(), mat_det(&minor(m, 0, j))?);
                sum = add(sum, if j % 2 == 0 { term } else { neg(term) });
            }
            sum
        }
    })
}

fn mat_inv(m: &(usize, usize, Vec<Ex>)) -> R<Ex> {
    let n = m.0;
    let det = tidy(expand(&mat_det(m)?));
    if matches!(det, Ex::Num(v) if v == 0.0) {
        return Err("inv: the matrix is singular".into());
    }
    let mut out = vec![Ex::Num(0.0); n * n];
    for i in 0..n {
        for j in 0..n {
            // The adjugate is the transpose of the cofactors.
            let cof = if n == 1 { Ex::Num(1.0) } else { mat_det(&minor(m, j, i))? };
            let signed = if (i + j) % 2 == 0 { cof } else { neg(cof) };
            out[j * n + i] = tidy(div(expand(&signed), det.clone()));
        }
    }
    Ok(mat_new(n, n, out))
}

fn mat_transpose(m: &(usize, usize, Vec<Ex>)) -> Ex {
    let mut out = Vec::with_capacity(m.2.len());
    for i in 0..m.0 {
        for j in 0..m.1 {
            out.push(m.2[j * m.0 + i].clone());
        }
    }
    mat_new(m.1, m.0, out)
}

fn mat_binary(op: &str, x: &Ex, y: &Ex) -> R<Ex> {
    let scalar = |f: &dyn Fn(Ex, Ex) -> Ex, x: &Ex, y: &Ex| -> R<Ex> {
        match (mat_parts(x), mat_parts(y)) {
            (Some(a), Some(b)) => {
                if a.0 != b.0 || a.1 != b.1 {
                    return Err(format!("symbolic matrices of {}x{} and {}x{} don't match", a.0, a.1, b.0, b.1));
                }
                Ok(mat_new(a.0, a.1, a.2.into_iter().zip(b.2).map(|(p, q)| tidy(f(p, q))).collect()))
            }
            (Some(a), None) => Ok(mat_new(a.0, a.1, a.2.into_iter().map(|p| tidy(f(p, y.clone()))).collect())),
            (None, Some(b)) => Ok(mat_new(b.0, b.1, b.2.into_iter().map(|q| tidy(f(x.clone(), q))).collect())),
            (None, None) => Ok(f(x.clone(), y.clone())),
        }
    };
    match op {
        "+" => scalar(&add, x, y),
        "-" => scalar(&|p, q| add(p, neg(q)), x, y),
        ".*" => scalar(&mul, x, y),
        "./" => scalar(&div, x, y),
        ".^" => scalar(&pow, x, y),
        "==" => scalar(&|p, q| Ex::Fn("==".into(), vec![p, q]), x, y),
        "*" => match (mat_parts(x), mat_parts(y)) {
            (Some(a), Some(b)) => mat_mul(&a, &b),
            _ => scalar(&mul, x, y),
        },
        "/" => match (mat_parts(x), mat_parts(y)) {
            (Some(a), Some(b)) => mat_mul(&a, &mat_parts(&mat_inv(&b)?).ok_or("inv failed")?),
            (None, Some(b)) => scalar(&mul, x, &mat_inv(&b)?),
            _ => scalar(&div, x, y),
        },
        "\\" => match (mat_parts(x), mat_parts(y)) {
            (Some(a), Some(b)) => mat_mul(&mat_parts(&mat_inv(&a)?).ok_or("inv failed")?, &b),
            (Some(a), None) => scalar(&mul, &mat_inv(&a)?, y),
            _ => scalar(&|p, q| div(q, p), x, y),
        },
        "^" => match (mat_parts(x), y) {
            (Some(a), Ex::Num(p)) if p.fract() == 0.0 && p.abs() <= 12.0 && a.0 == a.1 => {
                let base = if *p < 0.0 { mat_parts(&mat_inv(&a)?).ok_or("inv failed")? } else { a.clone() };
                let n = a.0;
                let mut acc = (n, n, (0..n * n).map(|k| Ex::Num(f64::from(k % (n + 1) == 0))).collect::<Vec<_>>());
                for _ in 0..p.abs() as usize {
                    acc = mat_parts(&mat_mul(&acc, &base)?).ok_or("product failed")?;
                }
                Ok(mat_new(acc.0, acc.1, acc.2))
            }
            _ => Err("a symbolic matrix can only be raised to a whole power".into()),
        },
        other => Err(format!("operator {other} isn't defined for symbolic matrices")),
    }
}

fn var_list(v: Option<&Value>, f: &str) -> R<Vec<String>> {
    let e = to_ex(v.ok_or(format!("{f}: give the variables, as in {f}(f, [x y])"))?)?;
    let items = mat_parts(&e).map_or_else(|| vec![e.clone()], |m| m.2);
    items.into_iter().map(|x| if let Ex::Var(n) = x { Ok(n) } else { Err(format!("{f}: the second argument lists variables")) }).collect()
}

// ----- linear differential equations -----

/// Solves a linear equation with constant coefficients in an unknown function y(t).
fn dsolve(eq: &Ex, conds: &[Ex]) -> R<Ex> {
    let e = match eq {
        Ex::Fn(n, a) if n == "==" && a.len() == 2 => add(a[0].clone(), neg(a[1].clone())),
        other => other.clone(),
    };
    // The unknown: the first declared function that appears.
    fn find(e: &Ex) -> Option<(String, String)> {
        match e {
            Ex::Fn(n, a) if is_symfun(n) => match a.as_slice() {
                [Ex::Var(t)] => Some((n.clone(), t.clone())),
                _ => None,
            },
            Ex::Fn(_, a) | Ex::Add(a) | Ex::Mul(a) => a.iter().find_map(find),
            Ex::Pow(a, b) => find(a).or_else(|| find(b)),
            _ => None,
        }
    }
    let (y, t) = find(&e).ok_or("dsolve: declare the unknown first, as in syms y(t), and write the equation with diff(y, t)")?;
    // Put a plain variable in place of y and of each derivative.
    fn swap(e: &Ex, y: &str, top: &mut usize) -> Ex {
        match e {
            Ex::Fn(n, a) if n == "diff" && matches!(a.as_slice(), [Ex::Fn(m, _), _, Ex::Num(_)] if m == y) => {
                let Ex::Num(k) = a[2] else { return e.clone() };
                *top = (*top).max(k as usize);
                Ex::Var(format!("D{}__", k as usize))
            }
            Ex::Fn(n, _) if n == y => Ex::Var("D0__".into()),
            Ex::Fn(n, a) => Ex::Fn(n.clone(), a.iter().map(|x| swap(x, y, top)).collect()),
            Ex::Add(a) => a.iter().map(|x| swap(x, y, top)).fold(Ex::Num(0.0), add),
            Ex::Mul(a) => a.iter().map(|x| swap(x, y, top)).fold(Ex::Num(1.0), mul),
            Ex::Pow(a, b) => pow(swap(a, y, top), swap(b, y, top)),
            other => other.clone(),
        }
    }
    let mut order = 0;
    let plain = swap(&e, &y, &mut order);
    if order == 0 || order > 6 {
        return Err("dsolve: the equation needs a derivative of the unknown, of order 6 at most".into());
    }
    let with = |values: &dyn Fn(usize) -> f64, tv: f64| -> Option<f64> {
        let mut m = BTreeMap::new();
        m.insert(t.clone(), tv);
        for k in 0..=order {
            m.insert(format!("D{k}__"), values(k));
        }
        eval_num(&plain, &m)
    };
    let unsupported = "dsolve: only linear equations with constant coefficients are solved";
    let mut coef = vec![0.0; order + 1];
    for (k, c) in coef.iter_mut().enumerate() {
        let at = |tv: f64| -> Option<f64> { Some(with(&|j| f64::from(j == k), tv)? - with(&|_| 0.0, tv)?) };
        let (a, b) = (at(0.37).ok_or(unsupported)?, at(1.91).ok_or(unsupported)?);
        // Linear in the unknown: doubling it doubles its part.
        let double = with(&|j| 2.0 * f64::from(j == k), 0.37).ok_or(unsupported)? - with(&|_| 0.0, 0.37).ok_or(unsupported)?;
        if (a - b).abs() > 1e-9 * (1.0 + a.abs()) || (double - 2.0 * a).abs() > 1e-9 * (1.0 + a.abs()) {
            return Err(unsupported.into());
        }
        *c = clean_num(a);
    }
    if coef[order] == 0.0 {
        return Err(unsupported.into());
    }
    // What is left with the unknown at zero goes to the other side: P(D) y = f(t).
    let mut forcing = plain.clone();
    for k in 0..=order {
        forcing = subst(&forcing, &format!("D{k}__"), &Ex::Num(0.0));
    }
    let forcing = neg(forcing);
    let s = "s__";
    let p_of_s = (0..=order).fold(Ex::Num(0.0), |acc, k| add(acc, mul(Ex::Num(coef[k]), pow(Ex::Var(s.into()), Ex::Num(k as f64)))));
    let f_of_s = if matches!(simplify_light(forcing.clone()), Ex::Num(v) if v == 0.0) {
        Ex::Num(0.0)
    } else {
        laplace(&forcing, &t, s).map_err(|e| e.replace("laplace", "dsolve"))?
    };
    // The initial values given: y(0) and the derivatives at 0.
    let mut given: Vec<Option<f64>> = vec![None; order];
    for cnd in conds {
        let Ex::Fn(n, a) = cnd else { return Err("dsolve: write each condition as y(0) == value".into()) };
        if n != "==" || a.len() != 2 {
            return Err("dsolve: write each condition as y(0) == value".into());
        }
        let value = eval_num(&a[1], &BTreeMap::new()).ok_or("dsolve: the value of a condition must be a number")?;
        let (k, at) = match &a[0] {
            Ex::Fn(m, b) if *m == y => (0, b.first().cloned()),
            Ex::Fn(m, b) if m == "diff" => match b.as_slice() {
                [Ex::Fn(inner, c), _, Ex::Num(k)] if *inner == y => (*k as usize, c.first().cloned()),
                _ => return Err("dsolve: a condition must be on the unknown or on a derivative of it".into()),
            },
            _ => return Err("dsolve: a condition must be on the unknown or on a derivative of it".into()),
        };
        if !matches!(at, Some(Ex::Num(v)) if v == 0.0) {
            return Err("dsolve: only conditions at 0 are supported, as in y(0) == 1".into());
        }
        if k >= order {
            return Err("dsolve: a condition on a derivative of too high an order".into());
        }
        given[k] = Some(value);
    }
    // Y(s) = (F(s) + the initial values) / P(s), for chosen initial values.
    let response = |initial: &[f64], forced: bool| -> R<Ex> {
        let mut top = if forced { f_of_s.clone() } else { Ex::Num(0.0) };
        for (k, ck) in coef.iter().enumerate().skip(1) {
            for (j, y0) in initial.iter().enumerate().take(k) {
                top = add(top, mul(Ex::Num(ck * y0), pow(Ex::Var(s.into()), Ex::Num((k - 1 - j) as f64))));
            }
        }
        if matches!(simplify_light(top.clone()), Ex::Num(v) if v == 0.0) {
            return Ok(Ex::Num(0.0));
        }
        ilaplace(&div(top, p_of_s.clone()), s, &t).map_err(|e| e.replace("ilaplace", "dsolve"))
    };
    if given.iter().all(Option::is_some) {
        let initial: Vec<f64> = given.iter().map(|g| g.unwrap_or(0.0)).collect();
        return response(&initial, true);
    }
    if given.iter().any(Option::is_some) {
        return Err(format!("dsolve: give all {order} conditions (y(0) and its derivatives up to order {}) or none", order - 1));
    }
    // No conditions: a particular solution plus constants times the natural modes.
    let mut out = response(&vec![0.0; order], true)?;
    let desc: Vec<f64> = coef.iter().rev().copied().collect();
    let mut roots = crate::mlang::linalg::roots_c(&desc);
    roots.sort_by(|a, b| b.re.total_cmp(&a.re).then(b.im.total_cmp(&a.im)));
    let tv = || Ex::Var(t.clone());
    let mut n = 0;
    let mut used: Vec<(f64, f64, usize)> = Vec::new();
    for r in roots {
        if r.im < -1e-9 {
            continue;
        }
        let (re, im) = (clean_num(r.re), clean_num(r.im.max(0.0)));
        let repeat = used.iter().filter(|u| (u.0 - re).abs() < 1e-6 && (u.1 - im).abs() < 1e-6).count();
        used.push((re, im, repeat));
        let growth = mul(pow(tv(), Ex::Num(repeat as f64)), func("exp", mul(Ex::Num(re), tv())));
        let modes = if im.abs() < 1e-9 {
            vec![growth]
        } else {
            vec![mul(growth.clone(), func("cos", mul(Ex::Num(im), tv()))), mul(growth, func("sin", mul(Ex::Num(im), tv())))]
        };
        for m in modes {
            n += 1;
            out = add(out, mul(Ex::Var(format!("C{n}")), m));
        }
    }
    Ok(out)
}

// ----- Fourier transforms from a table -----

fn fourier(e: &Ex, t: &str, w: &str) -> R<Ex> {
    let at = |x: &Ex, v: f64| -> Option<f64> {
        let mut m = BTreeMap::new();
        m.insert(t.to_string(), v);
        eval_num(x, &m)
    };
    let wv = || Ex::Var(w.to_string());
    // A numeric factor in front.
    if let Ex::Mul(parts) = e
        && let Some(k) = parts.iter().position(|p| matches!(p, Ex::Num(_)))
    {
        let rest = parts.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, p)| p.clone()).fold(Ex::Num(1.0), mul);
        return Ok(mul(parts[k].clone(), fourier(&rest, t, w)?));
    }
    if let Ex::Add(parts) = e {
        let mut sum = Ex::Num(0.0);
        for p in parts {
            sum = add(sum, fourier(p, t, w)?);
        }
        return Ok(sum);
    }
    let mut vs = Vec::new();
    vars_of(e, &mut vs);
    if !vs.iter().any(|v| v == t) {
        // A constant: 2π·c·δ(w).
        return Ok(mul(mul(Ex::Num(2.0), mul(Ex::Var("pi".into()), e.clone())), func("dirac", wv())));
    }
    match e {
        Ex::Fn(n, a) if n == "dirac" && matches!(a.as_slice(), [Ex::Var(v)] if v == t) => return Ok(Ex::Num(1.0)),
        Ex::Fn(n, a) if n == "exp" && a.len() == 1 => {
            let (p1, m1, p2) = (at(&a[0], 1.0), at(&a[0], -1.0), at(&a[0], 2.0));
            if let (Some(p1), Some(m1), Some(p2)) = (p1, m1, p2)
                && p1 < 0.0
                && (p1 - m1).abs() < 1e-12
            {
                let k = -p1;
                if (p2 - 4.0 * p1).abs() < 1e-9 {
                    // exp(−k t²)  →  sqrt(π/k)·exp(−w²/(4k))
                    return Ok(mul(
                        func("sqrt", div(Ex::Var("pi".into()), Ex::Num(k))),
                        func("exp", neg(div(pow(wv(), Ex::Num(2.0)), Ex::Num(4.0 * k)))),
                    ));
                }
                if (p2 - 2.0 * p1).abs() < 1e-9 {
                    // exp(−k|t|)  →  2k/(k² + w²)
                    return Ok(div(Ex::Num(2.0 * k), add(Ex::Num(k * k), pow(wv(), Ex::Num(2.0)))));
                }
            }
        }
        Ex::Mul(parts) if parts.len() == 2 => {
            let step = parts.iter().position(|p| matches!(p, Ex::Fn(n, a) if n == "heaviside" && matches!(a.as_slice(), [Ex::Var(v)] if v == t)));
            if let Some(k) = step
                && let Ex::Fn(n, a) = &parts[1 - k]
                && n == "exp"
                && let (Some(p1), Some(m1)) = (at(&a[0], 1.0), at(&a[0], -1.0))
                && p1 < 0.0
                && (p1 + m1).abs() < 1e-12
            {
                // heaviside(t)·exp(−k t)  →  1/(k + i·w)
                return Ok(pow(add(Ex::Num(-p1), mul(wv(), Ex::Var("1i".into()))), Ex::Num(-1.0)));
            }
        }
        _ => {}
    }
    Err("fourier: only dirac(t), constants, exp(-a*t^2), exp(-a*abs(t)) and heaviside(t)*exp(-a*t), and sums of them, are in the table".into())
}

fn ifourier(e: &Ex, w: &str, x: &str) -> R<Ex> {
    let xv = || Ex::Var(x.to_string());
    let eval = |ex: &Ex, wv: f64, i: f64| -> Option<f64> {
        let mut m = BTreeMap::new();
        m.insert(w.to_string(), wv);
        m.insert("1i".to_string(), i);
        m.insert("pi".to_string(), std::f64::consts::PI);
        eval_num(ex, &m)
    };
    let mut vs = Vec::new();
    vars_of(e, &mut vs);
    if !vs.iter().any(|v| v == w) && !vs.iter().any(|v| v == "1i") {
        return Ok(mul(e.clone(), func("dirac", xv())));
    }
    if vs.iter().any(|v| v == "1i") {
        // c/(k + i·w): with i as a number, 1/F is c⁻¹(k + i·w), linear in i and in w.
        let inv = |wv: f64, i: f64| eval(e, wv, i).map(|v| 1.0 / v);
        if let (Some(a0), Some(a1), Some(b1)) = (inv(1.0, 0.0), inv(1.0, 1.0), inv(2.0, 1.0)) {
            let slope = a1 - a0;
            if slope.abs() > 1e-12 && ((b1 - a0) - 2.0 * slope).abs() < 1e-9 && a0 / slope > 0.0 {
                let k = clean_num(a0 / slope);
                return Ok(mul(Ex::Num(clean_num(1.0 / slope)), mul(func("exp", mul(Ex::Num(-k), xv())), func("heaviside", xv()))));
            }
        }
    } else if let (Some(f0), Some(f1), Some(f2)) = (eval(e, 0.0, 0.0), eval(e, 1.0, 0.0), eval(e, 2.0, 0.0)) {
        // c·2k/(k² + w²): 1/F is a parabola in w with no linear term.
        let (i0, i1, i2) = (1.0 / f0, 1.0 / f1, 1.0 / f2);
        let q = i1 - i0;
        if q > 1e-12 && ((i2 - i0) - 4.0 * q).abs() < 1e-9 * (1.0 + i2.abs()) && i0 / q > 0.0 {
            let k = clean_num((i0 / q).sqrt());
            let scale = clean_num(1.0 / (q * 2.0 * k));
            return Ok(mul(Ex::Num(scale), func("exp", mul(Ex::Num(-k), func("abs", xv())))));
        }
    }
    Err("ifourier: only constants, c/(a + 1i*w) and c/(a^2 + w^2) are in the table".into())
}

/// Functions that need a matrix or an equation: tried before the rest.
fn extra(it: &mut Interp, name: &str, args: &[Value]) -> Option<R<Vec<Value>>> {
    let symbolic = is_sym_call(args);
    let first = || -> R<Ex> { to_ex(args.first().ok_or(format!("{name}: missing argument"))?) };
    let square = |f: &str| -> R<(usize, usize, Vec<Ex>)> {
        let e = first()?;
        Ok(mat_parts(&e).unwrap_or_else(|| (1, 1, vec![e.clone()])))
            .and_then(|m| if m.0 == m.1 { Ok(m) } else { Err(format!("{f}: the matrix must be square")) })
    };
    let _ = &it;
    let out = match name {
        "det" if symbolic => square(name).and_then(|m| mat_det(&m)).map(|d| tidy(expand(&d))),
        "inv" if symbolic => square(name).and_then(|m| mat_inv(&m)),
        "transpose" if symbolic => first().map(|e| mat_parts(&e).map_or(e.clone(), |m| mat_transpose(&m))),
        "trace" if symbolic => square(name).map(|m| (0..m.0).fold(Ex::Num(0.0), |acc, k| add(acc, m.2[k * m.0 + k].clone()))),
        "size" | "numel" | "length" if symbolic && args.len() == 1 => {
            return Some(first().map(|e| {
                let (r, c) = mat_parts(&e).map_or((1, 1), |m| (m.0, m.1));
                vec![match name {
                    "size" => Value::Num(crate::mlang::Matrix::row(vec![r as f64, c as f64])),
                    "numel" => Value::scalar((r * c) as f64),
                    _ => Value::scalar(r.max(c) as f64),
                }]
            }));
        }
        "jacobian" | "gradient" | "hessian" => (|| {
            let e = first()?;
            let vars = match args.get(1) {
                Some(v) => var_list(Some(v), name)?,
                None => {
                    let mut vs = Vec::new();
                    vars_of(&e, &mut vs);
                    vs.sort();
                    vs
                }
            };
            let fs = mat_parts(&e).map_or_else(|| vec![e.clone()], |m| m.2);
            if name != "jacobian" && fs.len() != 1 {
                return Err(format!("{name}: give one expression, not a matrix"));
            }
            Ok(match name {
                "gradient" => mat_new(vars.len(), 1, vars.iter().map(|v| diff(&fs[0], v)).collect()),
                "hessian" => mat_new(
                    vars.len(),
                    vars.len(),
                    vars.iter().flat_map(|vj| vars.iter().map(move |vi| (vi, vj))).map(|(vi, vj)| diff(&diff(&fs[0], vi), vj)).collect(),
                ),
                _ => mat_new(fs.len(), vars.len(), vars.iter().flat_map(|v| fs.iter().map(move |g| diff(g, v))).collect()),
            })
        })(),
        "dsolve" => (|| {
            if matches!(args.first(), Some(Value::Str(_))) {
                return Err("dsolve: write the equation with symbols: syms y(t); dsolve(diff(y,t) == -2*y, y(0) == 1)".into());
            }
            let eq = first()?;
            let conds: Vec<Ex> = args[1..].iter().map(to_ex).collect::<R<_>>()?;
            dsolve(&eq, &conds)
        })(),
        "fourier" | "ifourier" => (|| {
            let e = first()?;
            let (from, to) = if name == "fourier" { ("t", "w") } else { ("w", "x") };
            let a = var_arg(args, 1).or_else(|| default_var(&e, &[from, "x", "t"]).filter(|v| v != "1i")).unwrap_or_else(|| from.into());
            let b = var_arg(args, 2).unwrap_or_else(|| if a == to { "v".into() } else { to.into() });
            if name == "fourier" { fourier(&e, &a, &b) } else { ifourier(&e, &a, &b) }
        })(),
        _ => return None,
    };
    Some(out.map(|e| vec![symv(e)]))
}

// ----- letters as coefficients -----
//
// The transforms and solvers above work with numeric coefficients. These take over when a
// coefficient is a symbol (`laplace(exp(-a*t))`, `solve(a*x + b, x)`): they read the expression's
// shape and use the table formulas, with the symbols carried along.

/// Whether the expression has symbols besides `v` (the mathematical constants aside).
fn has_letters(e: &Ex, v: &str) -> bool {
    let mut vs = Vec::new();
    vars_of(e, &mut vs);
    vs.iter().any(|x| x != v && x != "pi" && x != "1i")
}

fn free_of(e: &Ex, v: &str) -> bool {
    let mut vs = Vec::new();
    vars_of(e, &mut vs);
    !vs.iter().any(|x| x == v)
}

/// The value of `e` with every symbol at a fixed, unremarkable number (the k-th such set), and
/// `v` at `at`.
fn probe(e: &Ex, v: &str, at: f64, k: usize) -> Option<f64> {
    let mut vs = Vec::new();
    vars_of(e, &mut vs);
    let mut m = BTreeMap::new();
    for name in &vs {
        // The same number for a symbol wherever it appears.
        let h = name.bytes().fold(7u32, |acc, b| acc.wrapping_mul(31).wrapping_add(u32::from(b)));
        m.insert(name.clone(), 0.61 + 0.37 * f64::from(h % 17) / 17.0 + 0.23 * k as f64);
    }
    m.insert("pi".to_string(), std::f64::consts::PI);
    m.insert(v.to_string(), at);
    eval_num(e, &m)
}

fn is_zero(e: &Ex) -> bool {
    matches!(e, Ex::Num(v) if *v == 0.0) || (0..2).all(|k| probe(e, "\u{1}", 0.0, k).is_some_and(|v| v.abs() < 1e-10))
}

/// The coefficients of `e` as a polynomial in `v`, lowest power first, when it is one of degree
/// `max` or less; the coefficients may hold other symbols.
fn poly_coeffs(e: &Ex, v: &str, max: usize) -> Option<Vec<Ex>> {
    // Only sums, products and whole powers of `v`: a series that happens to fit is not one.
    fn shaped(e: &Ex, v: &str) -> bool {
        if free_of(e, v) {
            return true;
        }
        match e {
            Ex::Var(_) => true,
            Ex::Add(a) | Ex::Mul(a) => a.iter().all(|x| shaped(x, v)),
            Ex::Pow(b, x) => matches!(**x, Ex::Num(p) if p >= 0.0 && p.fract() == 0.0) && shaped(b, v),
            _ => false,
        }
    }
    if !shaped(e, v) {
        return None;
    }
    let e = expand(e);
    let mut d = e.clone();
    let mut cs = Vec::new();
    let mut fact = 1.0;
    for k in 0..=max {
        if k > 0 {
            d = diff(&d, v);
            fact *= k as f64;
        }
        let c = simplify_light(mul(Ex::Num(1.0 / fact), subst(&d, v, &Ex::Num(0.0))));
        if !free_of(&c, v) {
            return None;
        }
        cs.push(if is_zero(&c) { Ex::Num(0.0) } else { c });
        // Is the polynomial so far the whole expression?
        let whole = (0..2).all(|trial| {
            [0.83, -1.37].iter().all(|x| {
                let sum = cs.iter().enumerate().try_fold(0.0, |acc, (j, cj)| probe(cj, v, *x, trial).map(|cv| acc + cv * x.powi(j as i32)));
                match (probe(&e, v, *x, trial), sum) {
                    (Some(a), Some(b)) => (a - b).abs() < 1e-8 * (1.0 + a.abs()),
                    _ => false,
                }
            })
        });
        if whole {
            while cs.len() > 1 && matches!(cs.last(), Some(Ex::Num(z)) if *z == 0.0) {
                cs.pop();
            }
            return Some(cs);
        }
    }
    None
}

/// For `arg` = k·t + c with k and c free of t: (k, c).
fn rate_in(arg: &Ex, t: &str) -> Option<(Ex, Ex)> {
    let k = simplify_light(diff(arg, t));
    if !free_of(&k, t) {
        return None;
    }
    let c = simplify_light(subst(arg, t, &Ex::Num(0.0)));
    Some((k, if is_zero(&c) { Ex::Num(0.0) } else { c }))
}

fn terms_of(e: &Ex) -> Vec<Ex> {
    match e {
        Ex::Add(v) => v.clone(),
        other => vec![other.clone()],
    }
}

fn factors_of(e: &Ex) -> Vec<Ex> {
    match e {
        Ex::Mul(v) => v.clone(),
        other => vec![other.clone()],
    }
}

fn sq(e: Ex) -> Ex {
    pow(e, Ex::Num(2.0))
}

/// What a term of a signal is made of: coefficient · t^n · exp(rate·t) · sin or cos(w·t).
struct Shape {
    coef: Ex,
    power: usize,
    rate: Ex,
    trig: Option<(bool, Ex)>,
}

fn shape_of(term: &Ex, t: &str, what: &str) -> R<Shape> {
    let mut sh = Shape { coef: Ex::Num(1.0), power: 0, rate: Ex::Num(0.0), trig: None };
    let unsupported =
        || format!("{what}: with letters as coefficients, only sums of c*{t}^n*exp(a*{t}), also times sin(w*{t}) or cos(w*{t}), are in the table");
    for f in factors_of(term) {
        if free_of(&f, t) {
            sh.coef = mul(sh.coef, f);
            continue;
        }
        match &f {
            Ex::Var(_) => sh.power += 1,
            Ex::Pow(b, x) if matches!(&**b, Ex::Var(n) if n == t) && matches!(**x, Ex::Num(p) if p >= 1.0 && p.fract() == 0.0 && p <= 12.0) => {
                if let Ex::Num(p) = **x {
                    sh.power += p as usize;
                }
            }
            Ex::Pow(b, x) if free_of(b, t) => {
                // base^(r·t) = exp(r·log(base)·t)
                let (r, c) = rate_in(x, t).ok_or_else(unsupported)?;
                sh.rate = add(sh.rate, mul(r, func("log", (**b).clone())));
                sh.coef = mul(sh.coef, pow((**b).clone(), c));
            }
            Ex::Fn(n, a) if n == "exp" && a.len() == 1 => {
                let (k, c) = rate_in(&a[0], t).ok_or_else(unsupported)?;
                sh.rate = add(sh.rate, k);
                if !is_zero(&c) {
                    sh.coef = mul(sh.coef, func("exp", c));
                }
            }
            Ex::Fn(n, a) if (n == "sin" || n == "cos") && a.len() == 1 && sh.trig.is_none() => {
                let (w, c) = rate_in(&a[0], t).ok_or_else(unsupported)?;
                if !is_zero(&c) {
                    return Err(unsupported());
                }
                sh.trig = Some((n == "sin", w));
            }
            Ex::Fn(n, a) if n == "heaviside" && matches!(a.as_slice(), [Ex::Var(x)] if x == t) => {}
            _ => return Err(unsupported()),
        }
    }
    Ok(sh)
}

fn factorial(n: usize) -> f64 {
    (1..=n).map(|k| k as f64).product()
}

fn laplace_letters(e: &Ex, t: &str, s: &str) -> R<Ex> {
    let mut out = Ex::Num(0.0);
    for term in terms_of(&expand(e)) {
        let sh = shape_of(&term, t, "laplace")?;
        let shifted = add(Ex::Var(s.into()), neg(sh.rate.clone()));
        let image = match (&sh.trig, sh.power) {
            (None, n) => div(Ex::Num(factorial(n)), pow(shifted, Ex::Num(n as f64 + 1.0))),
            (Some((true, w)), 0) => div(w.clone(), add(sq(shifted), sq(w.clone()))),
            (Some((false, w)), 0) => div(shifted.clone(), add(sq(shifted), sq(w.clone()))),
            (Some((true, w)), 1) => div(mul(Ex::Num(2.0), mul(w.clone(), shifted.clone())), sq(add(sq(shifted), sq(w.clone())))),
            (Some((false, w)), 1) => div(add(sq(shifted.clone()), neg(sq(w.clone()))), sq(add(sq(shifted), sq(w.clone())))),
            _ => return Err(format!("laplace: {t}^n times a sine or cosine with letters is only in the table for n = 0 and 1")),
        };
        out = add(out, mul(sh.coef, image));
    }
    Ok(out)
}

fn ztrans_letters(e: &Ex, n: &str, z: &str) -> R<Ex> {
    let zv = || Ex::Var(z.to_string());
    let mut out = Ex::Num(0.0);
    for term in terms_of(&expand(e)) {
        let sh = shape_of(&term, n, "ztrans")?;
        // The base of the geometric part: exp(rate).
        let a = match &sh.rate {
            Ex::Num(v) if *v == 0.0 => Ex::Num(1.0),
            Ex::Mul(parts) if parts.len() == 2 && matches!(&parts[1], Ex::Fn(l, _) if l == "log") => match (&parts[0], &parts[1]) {
                (Ex::Num(r), Ex::Fn(_, b)) if *r == 1.0 => b[0].clone(),
                (r, Ex::Fn(_, b)) => pow(b[0].clone(), r.clone()),
                _ => func("exp", sh.rate.clone()),
            },
            Ex::Fn(l, b) if l == "log" => b[0].clone(),
            other => func("exp", other.clone()),
        };
        let gap = add(zv(), neg(a.clone()));
        let image = match (&sh.trig, sh.power) {
            (None, 0) => div(zv(), gap),
            (None, 1) => div(mul(a.clone(), zv()), sq(gap)),
            (None, 2) => div(mul(mul(a.clone(), zv()), add(zv(), a.clone())), pow(gap, Ex::Num(3.0))),
            (Some((sine, w)), 0) => {
                let den = add(add(sq(zv()), neg(mul(Ex::Num(2.0), mul(a.clone(), mul(zv(), func("cos", w.clone())))))), sq(a.clone()));
                if *sine {
                    div(mul(a.clone(), mul(zv(), func("sin", w.clone()))), den)
                } else {
                    div(mul(zv(), add(zv(), neg(mul(a.clone(), func("cos", w.clone()))))), den)
                }
            }
            _ => return Err(format!("ztrans: with letters, only a^{n}, {n}*a^{n}, {n}^2*a^{n} and a^{n} times sin or cos are in the table")),
        };
        out = add(out, mul(sh.coef, image));
    }
    Ok(out)
}

/// The value of a polynomial with these coefficients (lowest first) at `x`.
fn poly_at(cs: &[Ex], x: &Ex) -> Ex {
    cs.iter().rev().fold(Ex::Num(0.0), |acc, c| add(mul(acc, x.clone()), c.clone()))
}

fn sqrt_of(e: Ex) -> Ex {
    match &e {
        Ex::Pow(b, x) if matches!(**x, Ex::Num(p) if p == 2.0) => (**b).clone(),
        Ex::Num(v) if *v >= 0.0 => Ex::Num(clean_num(v.sqrt())),
        _ => func("sqrt", e),
    }
}

/// exp(−σt)·[n1/a·cos(ωt) + (n0 − n1σ)/(aω)·sin(ωt)] for (n1 s + n0)/(a s² + b s + c).
fn quadratic_inverse(n1: &Ex, n0: &Ex, q: &[Ex], t: &str) -> Ex {
    let (c, b, a) = (q[0].clone(), q[1].clone(), q[2].clone());
    let tv = Ex::Var(t.to_string());
    let sigma = simplify_light(div(b, mul(Ex::Num(2.0), a.clone())));
    let w2 = simplify_light(add(div(c, a.clone()), neg(sq(sigma.clone()))));
    let w = sqrt_of(w2);
    let cos_part = mul(div(n1.clone(), a.clone()), func("cos", mul(w.clone(), tv.clone())));
    let sin_gain = div(add(n0.clone(), neg(mul(n1.clone(), sigma.clone()))), mul(a, w.clone()));
    let sin_part = mul(sin_gain, func("sin", mul(w, tv.clone())));
    let wave = add(if is_zero(n1) { Ex::Num(0.0) } else { cos_part }, sin_part);
    if is_zero(&sigma) { wave } else { mul(func("exp", neg(mul(sigma, tv))), wave) }
}

fn ilaplace_letters(e: &Ex, s: &str, t: &str) -> R<Ex> {
    let unsupported = "ilaplace: with letters as coefficients, the denominator may have distinct factors of degree 1 and one of degree 2, or one factor of degree 1 repeated";
    let tv = || Ex::Var(t.to_string());
    let mut out = Ex::Num(0.0);
    for term in terms_of(e) {
        // A term with numbers only goes the usual way.
        if let Ok(done) = ilaplace(&term, s, t) {
            out = add(out, done);
            continue;
        }
        let mut top = Ex::Num(1.0);
        let mut scale = Ex::Num(1.0);
        let mut den: Vec<(Vec<Ex>, usize)> = Vec::new();
        let mut pending = factors_of(&term);
        while let Some(f) = pending.pop() {
            match &f {
                Ex::Pow(b, x) if matches!(**x, Ex::Num(p) if p < 0.0 && p.fract() == 0.0) && !free_of(b, s) => {
                    let Ex::Num(p) = **x else { continue };
                    if let Ex::Mul(inner) = &**b {
                        pending.extend(inner.iter().map(|g| pow(g.clone(), Ex::Num(p))));
                        continue;
                    }
                    let cs = poly_coeffs(b, s, 2).ok_or(unsupported)?;
                    den.push((cs, (-p) as usize));
                }
                _ if free_of(&f, s) => scale = mul(scale, f),
                _ => top = mul(top, f),
            }
        }
        let degree: usize = den.iter().map(|(cs, m)| (cs.len() - 1) * m).sum();
        if degree == 0 {
            return Err("ilaplace: the expression has no denominator in the variable".into());
        }
        let n = poly_coeffs(&top, s, degree.saturating_sub(1))
            .ok_or("ilaplace: the numerator must be a polynomial of lower degree than the denominator")?;
        let linear: Vec<&(Vec<Ex>, usize)> = den.iter().filter(|(cs, _)| cs.len() == 2).collect();
        let quadratic: Vec<&(Vec<Ex>, usize)> = den.iter().filter(|(cs, _)| cs.len() == 3).collect();
        let root = |cs: &[Ex]| simplify_light(neg(div(cs[0].clone(), cs[1].clone())));
        let piece = if den.len() == 1 && linear.len() == 1 && linear[0].1 > 1 {
            // c/(α s + β)^m
            let (cs, m) = linear[0];
            if n.len() != 1 {
                return Err(unsupported.into());
            }
            let gain = div(n[0].clone(), mul(pow(cs[1].clone(), Ex::Num(*m as f64)), Ex::Num(factorial(m - 1))));
            mul(gain, mul(pow(tv(), Ex::Num(*m as f64 - 1.0)), func("exp", mul(root(cs), tv()))))
        } else if den.iter().all(|(_, m)| *m == 1) && quadratic.len() <= 1 && (quadratic.is_empty() || linear.len() <= 1) {
            let mut sum = Ex::Num(0.0);
            let mut residues = Vec::new();
            for (i, (cs, _)) in linear.iter().enumerate() {
                let p = root(cs);
                let mut below = cs[1].clone();
                for (j, (other, _)) in linear.iter().enumerate() {
                    if j != i {
                        below = mul(below, poly_at(other, &p));
                    }
                }
                if let Some((q, _)) = quadratic.first() {
                    below = mul(below, poly_at(q, &p));
                }
                if is_zero(&below) {
                    return Err("ilaplace: two factors of the denominator share a root".into());
                }
                let res = simplify_light(div(poly_at(&n, &p), below));
                let mode = if is_zero(&p) { Ex::Num(1.0) } else { func("exp", mul(p.clone(), tv())) };
                sum = add(sum, mul(res.clone(), mode));
                residues.push((res, p, cs[1].clone()));
            }
            if let Some((q, _)) = quadratic.first() {
                let at = |k: usize| n.get(k).cloned().unwrap_or(Ex::Num(0.0));
                let (n1, n0) = match residues.first() {
                    None => (at(1), at(0)),
                    Some((res, p, alpha)) => {
                        // N/α − A·Q = (B s + C)(s − p)
                        let m = |k: usize| add(div(at(k), alpha.clone()), neg(mul(res.clone(), q[k].clone())));
                        let b = simplify_light(m(2));
                        let c = simplify_light(add(m(1), mul(p.clone(), b.clone())));
                        (b, c)
                    }
                };
                sum = add(sum, quadratic_inverse(&n1, &n0, q, t));
            }
            sum
        } else {
            return Err(unsupported.into());
        };
        out = add(out, mul(scale, piece));
    }
    Ok(out)
}

fn solve_letters(e: &Ex, v: &str) -> R<Ex> {
    let cs = poly_coeffs(e, v, 2).ok_or("solve: with letters as coefficients, only equations of degree 1 and 2 in the unknown are solved")?;
    match cs.as_slice() {
        [c0, c1] => Ok(simplify_light(neg(div(c0.clone(), c1.clone())))),
        [c, b, a] => {
            let disc = func("sqrt", add(sq(b.clone()), neg(mul(Ex::Num(4.0), mul(a.clone(), c.clone())))));
            let two_a = mul(Ex::Num(2.0), a.clone());
            let r1 = div(add(neg(b.clone()), neg(disc.clone())), two_a.clone());
            let r2 = div(add(neg(b.clone()), disc), two_a);
            Ok(mat_new(2, 1, vec![r1, r2]))
        }
        _ => Err("solve: the equation doesn't hold the unknown".into()),
    }
}

fn int_letters(e: &Ex, v: &str) -> R<Ex> {
    let x = || Ex::Var(v.to_string());
    if let Some(cs) = poly_coeffs(e, v, 12) {
        return Ok(cs
            .iter()
            .enumerate()
            .fold(Ex::Num(0.0), |acc, (k, c)| add(acc, mul(div(c.clone(), Ex::Num(k as f64 + 1.0)), pow(x(), Ex::Num(k as f64 + 1.0))))));
    }
    // c/(a x + b)  →  c/a · log(a x + b); c·exp(k x) → c/k·exp(k x)
    let mut coef = Ex::Num(1.0);
    let mut rest = Vec::new();
    for f in factors_of(e) {
        if free_of(&f, v) { coef = mul(coef, f) } else { rest.push(f) }
    }
    if let [one] = rest.as_slice() {
        match one {
            Ex::Pow(b, p) if matches!(**p, Ex::Num(m) if m == -1.0) => {
                if let Some(cs) = poly_coeffs(b, v, 1)
                    && cs.len() == 2
                {
                    return Ok(mul(div(coef, cs[1].clone()), func("log", (**b).clone())));
                }
            }
            Ex::Fn(n, a) if n == "exp" && a.len() == 1 => {
                if let Some((k, _)) = rate_in(&a[0], v)
                    && !is_zero(&k)
                {
                    return Ok(mul(div(coef, k), one.clone()));
                }
            }
            Ex::Fn(n, a) if (n == "sin" || n == "cos") && a.len() == 1 => {
                if let Some((k, _)) = rate_in(&a[0], v)
                    && !is_zero(&k)
                {
                    let anti = if n == "sin" { neg(func("cos", a[0].clone())) } else { func("sin", a[0].clone()) };
                    return Ok(mul(div(coef, k), anti));
                }
            }
            _ => {}
        }
    }
    Err("int: no closed form found for this expression".into())
}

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
        Ex::Fn(n, a) => func(n, subst(&a[0], name, with)),
    }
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
        Ex::Fn(n, a) => func(n, expand(&a[0])),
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
    expand(e)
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
        Value::Cplx(_) => Err("complex numbers can't go into a symbolic expression yet".into()),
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
    let all: Vec<&Value> = rows.iter().flatten().collect();
    if all.len() == 1 {
        return Ok(all[0].clone());
    }
    Err("symbolic matrices aren't supported yet: keep one expression per variable".into())
}

/// f(2) on an expression of one variable.
pub fn call_sym(s: &Sym, args: &[Value]) -> R<Value> {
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
    if !NAMES.contains(&name) {
        return None;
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
                it.set(&n, symv(Ex::Var(n.clone())));
            }
            Ok(Vec::new())
        }
        "sym" => Ok(vec![symv(sym_arg(args, 0, f)?)]),
        "laplace" => {
            let e = sym_arg(args, 0, f)?;
            let t = var_arg(args, 1).or_else(|| default_var(&e, &["t"])).unwrap_or_else(|| "t".into());
            let s = var_arg(args, 2).unwrap_or_else(|| if t == "s" { "z".into() } else { "s".into() });
            Ok(vec![symv(laplace(&e, &t, &s)?)])
        }
        "ilaplace" => {
            let e = sym_arg(args, 0, f)?;
            let s = var_arg(args, 1).or_else(|| default_var(&e, &["s"])).unwrap_or_else(|| "s".into());
            let t = var_arg(args, 2).unwrap_or_else(|| if s == "t" { "x".into() } else { "t".into() });
            Ok(vec![symv(ilaplace(&e, &s, &t)?)])
        }
        "ztrans" => {
            let e = sym_arg(args, 0, f)?;
            let k = var_arg(args, 1).or_else(|| default_var(&e, &["n", "k"])).unwrap_or_else(|| "n".into());
            let z = var_arg(args, 2).unwrap_or_else(|| "z".into());
            Ok(vec![symv(ztrans(&e, &k, &z)?)])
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
            let anti = integrate(&e, &v)?;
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
            let v = var_arg(args, 1).ok_or("subs(f, var, value)")?;
            let with = sym_arg(args, 2, f)?;
            Ok(vec![symv(simplify_light(subst(&e, &v, &with)))])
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
                None => Ok(vec![symv(expand(&e))]),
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
            let (n, _) = to_rational(&e, &v).ok_or("solve: only polynomial or rational equations with numeric coefficients are supported")?;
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
            let items = vs.into_iter().map(|v| symv(Ex::Var(v))).collect();
            Ok(vec![Value::Cell(Box::new(crate::mlang::value::Cell { rows: 1, cols: n, items }))])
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
            let (n, d) = to_rational(&e, &v).ok_or("coeffs: not a polynomial")?;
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

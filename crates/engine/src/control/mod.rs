//! Linear time-invariant systems as the language's `tf`, `zpk` and `ss` objects: conversions,
//! arithmetic (series, parallel, feedback), discretisation, time and frequency responses and
//! state-feedback design. Methods from standard texts: Ogata, *Modern Control Engineering* and
//! *Discrete-Time Control Systems*; Franklin, Powell & Workman, *Digital Control of Dynamic
//! Systems*; Golub & Van Loan, *Matrix Computations*.

pub mod design;
pub mod freq;
pub mod resp;

use std::fmt;

use crate::mlang::complex::{C, poly_from_roots};
use crate::mlang::linalg::{self, roots_c};
use crate::mlang::value::Matrix;

pub type R<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Tf,
    Zpk,
    Ss,
}

#[derive(Clone, Debug)]
pub enum Data {
    Tf { num: Vec<f64>, den: Vec<f64> },
    Zpk { z: Vec<C>, p: Vec<C>, k: f64 },
    Ss { a: Matrix, b: Matrix, c: Matrix, d: Matrix },
}

#[derive(Clone, Debug)]
pub struct Sys {
    pub data: Data,
    /// 0 for continuous time; the sample time in seconds for discrete time (-1: unspecified).
    pub ts: f64,
    /// Input delay: seconds (continuous) — discrete delays are folded into the denominator.
    pub delay: f64,
    /// The variable shown: 's', 'z', 'p' or 'q'.
    pub var: char,
    /// The names of the inputs and of the outputs, when given (`G.InputName = 'u'`): `connect`
    /// joins systems by them. Operations give systems without names.
    pub input_names: Vec<String>,
    pub output_names: Vec<String>,
}

/// Coefficients with the leading zeros removed (an all-zero polynomial stays `[0]`).
pub fn trim(p: &[f64]) -> Vec<f64> {
    let scale = p.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    let t: Vec<f64> = p.iter().copied().skip_while(|v| v.abs() <= 1e-14 * scale || *v == 0.0).collect();
    if t.is_empty() { vec![0.0] } else { t }
}

pub fn padd(a: &[f64], b: &[f64]) -> Vec<f64> {
    let n = a.len().max(b.len());
    let mut out = vec![0.0; n];
    for (i, v) in a.iter().enumerate() {
        out[n - a.len() + i] += v;
    }
    for (i, v) in b.iter().enumerate() {
        out[n - b.len() + i] += v;
    }
    out
}

pub fn pmul(a: &[f64], b: &[f64]) -> Vec<f64> {
    if a.is_empty() || b.is_empty() {
        return vec![0.0];
    }
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

pub fn pscale(a: &[f64], k: f64) -> Vec<f64> {
    a.iter().map(|v| v * k).collect()
}

pub fn ppow(a: &[f64], n: usize) -> Vec<f64> {
    (0..n).fold(vec![1.0], |acc, _| pmul(&acc, a))
}

/// Rounds away floating-point dust: coefficients far below the largest become 0.
pub fn clean(p: &[f64]) -> Vec<f64> {
    let scale = p.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    p.iter().map(|&v| if v.abs() < 1e-11 * scale { 0.0 } else { v }).collect()
}

fn real_if_close(z: &[C]) -> Vec<C> {
    z.iter().map(|v| if v.im.abs() < 1e-10 * (1.0 + v.re.abs()) { C::real(v.re) } else { *v }).collect()
}

impl Sys {
    pub fn tf(num: Vec<f64>, den: Vec<f64>, ts: f64) -> R<Self> {
        let den = trim(&den);
        if den.iter().all(|v| *v == 0.0) {
            return Err("tf: the denominator can't be zero".into());
        }
        let num = trim(&num);
        Ok(Self {
            data: Data::Tf { num, den },
            ts,
            delay: 0.0,
            var: if ts != 0.0 { 'z' } else { 's' },
            input_names: Vec::new(),
            output_names: Vec::new(),
        })
    }

    pub fn zpk(z: Vec<C>, p: Vec<C>, k: f64, ts: f64) -> Self {
        Self {
            data: Data::Zpk { z: real_if_close(&z), p: real_if_close(&p), k },
            ts,
            delay: 0.0,
            var: if ts != 0.0 { 'z' } else { 's' },
            input_names: Vec::new(),
            output_names: Vec::new(),
        }
    }

    pub fn ss(a: Matrix, b: Matrix, c: Matrix, d: Matrix, ts: f64) -> R<Self> {
        let n = a.rows;
        if a.cols != n || b.rows != n || c.cols != n || d.rows != c.rows || d.cols != b.cols {
            return Err(format!(
                "ss: sizes don't fit: A {}x{}, B {}x{}, C {}x{}, D {}x{}",
                a.rows, a.cols, b.rows, b.cols, c.rows, c.cols, d.rows, d.cols
            ));
        }
        Ok(Self {
            data: Data::Ss { a, b, c, d },
            ts,
            delay: 0.0,
            var: if ts != 0.0 { 'z' } else { 's' },
            input_names: Vec::new(),
            output_names: Vec::new(),
        })
    }

    /// A static gain.
    pub fn gain(k: f64, ts: f64) -> Self {
        Self {
            data: Data::Tf { num: vec![k], den: vec![1.0] },
            ts,
            delay: 0.0,
            var: if ts != 0.0 { 'z' } else { 's' },
            input_names: Vec::new(),
            output_names: Vec::new(),
        }
    }

    pub fn form(&self) -> Form {
        match self.data {
            Data::Tf { .. } => Form::Tf,
            Data::Zpk { .. } => Form::Zpk,
            Data::Ss { .. } => Form::Ss,
        }
    }

    pub fn class_name(&self) -> &'static str {
        match self.form() {
            Form::Tf => "tf",
            Form::Zpk => "zpk",
            Form::Ss => "ss",
        }
    }

    pub fn is_discrete(&self) -> bool {
        self.ts != 0.0
    }

    /// Outputs × inputs.
    pub fn io_size(&self) -> (usize, usize) {
        match &self.data {
            Data::Ss { c, b, .. } => (c.rows, b.cols),
            _ => (1, 1),
        }
    }

    pub fn is_siso(&self) -> bool {
        self.io_size() == (1, 1)
    }

    /// Numerator and denominator (single input, single output).
    pub fn tf_data(&self) -> R<(Vec<f64>, Vec<f64>)> {
        match &self.data {
            Data::Tf { num, den } => Ok((num.clone(), den.clone())),
            Data::Zpk { z, p, k } => Ok((pscale(&poly_from_roots(z), *k), poly_from_roots(p))),
            Data::Ss { a, b, c, d } => {
                if b.cols != 1 || c.rows != 1 {
                    return Err(format!("this {}x{} system has several inputs or outputs: take one with G(i,j) first", c.rows, b.cols));
                }
                // G(s) = C (sI - A)^-1 B + D = [det(sI - A + B C) + (D - 1) det(sI - A)] / det(sI - A)
                let den = linalg::charpoly(a)?;
                let bc = linalg::mul(b, c)?;
                let abc = linalg::add(a, &bc, -1.0);
                let p2 = linalg::charpoly(&abc)?;
                let num = padd(&p2, &pscale(&den, d.data[0] - 1.0));
                Ok((trim(&clean(&num)), den))
            }
        }
    }

    pub fn zpk_data(&self) -> R<(Vec<C>, Vec<C>, f64)> {
        match &self.data {
            Data::Zpk { z, p, k } => Ok((z.clone(), p.clone(), *k)),
            _ => {
                let (num, den) = self.tf_data()?;
                let num = trim(&num);
                let den = trim(&den);
                let k = if num.iter().all(|v| *v == 0.0) { 0.0 } else { num[0] / den[0] };
                let z = if k == 0.0 { Vec::new() } else { roots_c(&num) };
                Ok((real_if_close(&z), real_if_close(&roots_c(&den)), k))
            }
        }
    }

    /// A, B, C, D. A transfer function becomes the controller canonical form
    /// (A's first row is minus the denominator; B = [1; 0; …]).
    pub fn ss_data(&self) -> R<(Matrix, Matrix, Matrix, Matrix)> {
        if let Data::Ss { a, b, c, d } = &self.data {
            return Ok((a.clone(), b.clone(), c.clone(), d.clone()));
        }
        let (num, den) = self.tf_data()?;
        tf2ss(&num, &den)
    }

    pub fn with_form(&self, form: Form) -> R<Sys> {
        let mut out = self.clone();
        out.data = match form {
            Form::Tf => {
                let (n, d) = self.tf_data()?;
                Data::Tf { num: trim(&clean(&n)), den: trim(&clean(&d)) }
            }
            Form::Zpk => {
                let (z, p, k) = self.zpk_data()?;
                Data::Zpk { z, p, k }
            }
            Form::Ss => {
                let (a, b, c, d) = self.ss_data()?;
                Data::Ss { a, b, c, d }
            }
        };
        Ok(out)
    }

    pub fn poles(&self) -> R<Vec<C>> {
        match &self.data {
            Data::Zpk { p, .. } => Ok(p.clone()),
            Data::Ss { a, .. } => linalg::eigvals(a),
            Data::Tf { den, .. } => Ok(real_if_close(&roots_c(den))),
        }
    }

    pub fn zeros(&self) -> R<Vec<C>> {
        Ok(self.zpk_data()?.0)
    }

    /// The order (number of states or poles).
    pub fn order(&self) -> usize {
        match &self.data {
            Data::Ss { a, .. } => a.rows,
            Data::Zpk { p, .. } => p.len(),
            Data::Tf { den, .. } => trim(den).len() - 1,
        }
    }

    /// The form two operands combine into: state space over zero-pole-gain over transfer function.
    fn join_form(a: &Sys, b: &Sys) -> Form {
        match (a.form(), b.form()) {
            (Form::Ss, _) | (_, Form::Ss) => Form::Ss,
            (Form::Zpk, _) | (_, Form::Zpk) => Form::Zpk,
            _ => Form::Tf,
        }
    }

    fn join_ts(a: &Sys, b: &Sys) -> R<f64> {
        if a.ts == b.ts || b.is_static() {
            Ok(a.ts)
        } else if a.is_static() {
            Ok(b.ts)
        } else if a.ts == -1.0 || b.ts == -1.0 {
            Ok(a.ts.max(b.ts))
        } else {
            Err(format!("the systems have different sample times ({} and {})", a.ts, b.ts))
        }
    }

    /// A pure gain (no dynamics), which can join a system of any sample time.
    pub fn is_static(&self) -> bool {
        self.order() == 0 && self.delay == 0.0
    }

    fn finish(mut s: Sys, form: Form, ts: f64, var: char) -> R<Sys> {
        s.ts = ts;
        s.var = var;
        if s.form() != form { s.with_form(form) } else { Ok(s) }
    }

    fn var_of(a: &Sys, b: &Sys) -> char {
        if a.is_static() { b.var } else { a.var }
    }

    /// Series connection a·b (b first, then a).
    pub fn mul(a: &Sys, b: &Sys) -> R<Sys> {
        let ts = Self::join_ts(a, b)?;
        let form = Self::join_form(a, b);
        let var = Self::var_of(a, b);
        let delay = a.delay + b.delay;
        let mut out = if form == Form::Ss && (!a.is_siso() || !b.is_siso()) {
            let (a1, b1, c1, d1) = a.ss_data()?;
            let (a2, b2, c2, d2) = b.ss_data()?;
            // x = [x2; x1]: u -> b -> a
            if b.io_size().0 != a.io_size().1 {
                return Err("*: the outputs of the right system must match the inputs of the left".into());
            }
            let n2 = a2.rows;
            let n1 = a1.rows;
            let aa = linalg::blocks(&a2, &Matrix::filled(n2, n1, 0.0), &linalg::mul(&b1, &c2)?, &a1);
            let bb = vcat(&b2, &linalg::mul(&b1, &d2)?);
            let cc = hcat(&linalg::mul(&d1, &c2)?, &c1);
            let dd = linalg::mul(&d1, &d2)?;
            Sys::ss(aa, bb, cc, dd, ts)?
        } else if form == Form::Zpk {
            let (z1, p1, k1) = a.zpk_data()?;
            let (z2, p2, k2) = b.zpk_data()?;
            Sys::zpk([z1, z2].concat(), [p1, p2].concat(), k1 * k2, ts)
        } else {
            let (n1, d1) = a.tf_data()?;
            let (n2, d2) = b.tf_data()?;
            Sys::tf(pmul(&n1, &n2), pmul(&d1, &d2), ts)?
        };
        out.delay = delay;
        Self::finish(out, form, ts, var)
    }

    /// Parallel connection a + b.
    pub fn add(a: &Sys, b: &Sys) -> R<Sys> {
        let ts = Self::join_ts(a, b)?;
        let (da, db);
        let (a, b) = if a.delay != b.delay {
            da = a.delay_approximated()?;
            db = b.delay_approximated()?;
            (&da, &db)
        } else {
            (a, b)
        };
        let form = Self::join_form(a, b);
        let var = Self::var_of(a, b);
        let mut out = if form == Form::Ss && (!a.is_siso() || !b.is_siso()) {
            if a.io_size() != b.io_size() {
                return Err("+: the systems need the same number of inputs and outputs".into());
            }
            let (a1, b1, c1, d1) = a.ss_data()?;
            let (a2, b2, c2, d2) = b.ss_data()?;
            let aa = linalg::blocks(&a1, &Matrix::filled(a1.rows, a2.rows, 0.0), &Matrix::filled(a2.rows, a1.rows, 0.0), &a2);
            Sys::ss(aa, vcat(&b1, &b2), hcat(&c1, &c2), linalg::add(&d1, &d2, 1.0), ts)?
        } else {
            let (n1, d1) = a.tf_data()?;
            let (n2, d2) = b.tf_data()?;
            Sys::tf(padd(&pmul(&n1, &d2), &pmul(&n2, &d1)), pmul(&d1, &d2), ts)?
        };
        out.delay = a.delay.max(b.delay);
        Self::finish(out, form, ts, var)
    }

    pub fn neg(&self) -> R<Sys> {
        Sys::mul(&Sys::gain(-1.0, self.ts), self)
    }

    pub fn inv(&self) -> R<Sys> {
        if self.delay != 0.0 {
            return Err("can't invert a system with a delay".into());
        }
        let (n, d) = self.tf_data()?;
        if trim(&n).iter().all(|v| *v == 0.0) {
            return Err("can't invert a zero system".into());
        }
        let out = Sys::tf(d, n, self.ts)?;
        Self::finish(out, self.form(), self.ts, self.var)
    }

    pub fn powi(&self, k: i32) -> R<Sys> {
        let mut acc = Sys::gain(1.0, self.ts);
        acc.var = self.var;
        let base = if k < 0 { self.inv()? } else { self.clone() };
        for _ in 0..k.unsigned_abs() {
            acc = Sys::mul(&acc, &base)?;
        }
        Self::finish(acc, self.form(), self.ts, self.var)
    }

    /// Closed loop of g with h in the feedback path; `sign` -1 for negative feedback.
    /// The system with its delay replaced by a Padé approximation, noted as a warning.
    pub fn delay_approximated(&self) -> R<Sys> {
        if self.delay == 0.0 {
            return Ok(self.clone());
        }
        let (n, d) = design::pade(self.delay, PADE_ORDER);
        let mut plain = self.clone();
        plain.delay = 0.0;
        warn(format!("the delay of {} s was replaced by a Pade approximation of order {PADE_ORDER}", num_text(self.delay)));
        Sys::mul(&plain, &Sys::tf(n, d, 0.0)?)
    }

    pub fn feedback(g: &Sys, h: &Sys, sign: f64) -> R<Sys> {
        let ts = Self::join_ts(g, h)?;
        // A delay inside a loop has no rational closed form: use a Padé approximation of it.
        let (g, h) = (&g.delay_approximated()?, &h.delay_approximated()?);
        let form = Self::join_form(g, h);
        let var = Self::var_of(g, h);
        let out = if form == Form::Ss && (!g.is_siso() || !h.is_siso()) {
            let (a1, b1, c1, d1) = g.ss_data()?;
            let (a2, b2, c2, d2) = h.ss_data()?;
            if d1.data.iter().any(|v| *v != 0.0) && d2.data.iter().any(|v| *v != 0.0) {
                return Err("feedback: both systems pass the input straight through (D ≠ 0): not supported".into());
            }
            // u = r + sign·y2, y2 = H y1
            let s = sign;
            let aa = linalg::blocks(
                &linalg::add(&a1, &linalg::mul(&linalg::mul(&b1, &d2)?, &c1)?, s),
                &linalg::scale(&linalg::mul(&b1, &c2)?, s),
                &linalg::mul(&b2, &c1)?,
                &linalg::add(&a2, &linalg::mul(&linalg::mul(&b2, &d1)?, &c2)?, s),
            );
            let bb = vcat(&b1, &linalg::mul(&b2, &d1)?);
            let cc = hcat(&linalg::add(&c1, &linalg::mul(&linalg::mul(&d1, &d2)?, &c1)?, s), &linalg::scale(&linalg::mul(&d1, &c2)?, s));
            Sys::ss(aa, bb, cc, d1.clone(), ts)?
        } else {
            let (ng, dg) = g.tf_data()?;
            let (nh, dh) = h.tf_data()?;
            let num = pmul(&ng, &dh);
            let den = padd(&pmul(&dg, &dh), &pscale(&pmul(&ng, &nh), -sign));
            Sys::tf(num, den, ts)?
        };
        Self::finish(out, form, ts, var)
    }

    /// Cancels pole-zero pairs closer than `tol` (relative).
    pub fn minreal(&self, tol: f64) -> R<Sys> {
        let (mut z, mut p, k) = self.zpk_data()?;
        let mut i = 0;
        while i < z.len() {
            let zi = z[i];
            if let Some(j) = p.iter().position(|pj| (*pj - zi).abs() <= tol * (1.0 + zi.abs())) {
                p.remove(j);
                z.remove(i);
            } else {
                i += 1;
            }
        }
        let mut out = Sys::zpk(z, p, k, self.ts);
        out.delay = self.delay;
        out.var = self.var;
        let form = if self.form() == Form::Ss { Form::Tf } else { self.form() };
        out.with_form(form)
    }

    /// The static gain: G(0) for continuous time, G(1) for discrete time.
    pub fn dcgain(&self) -> R<f64> {
        let (n, d) = self.tf_data()?;
        let at = if self.is_discrete() { 1.0 } else { 0.0 };
        let nv = n.iter().fold(0.0, |acc, v| acc * at + v);
        let dv = d.iter().fold(0.0, |acc, v| acc * at + v);
        if dv.abs() < 1e-14 * (1.0 + nv.abs()) {
            return Ok(if nv == 0.0 { f64::NAN } else { f64::INFINITY.copysign(nv) });
        }
        Ok(nv / dv)
    }

    pub fn is_stable(&self) -> R<bool> {
        let p = self.poles()?;
        Ok(if self.is_discrete() { p.iter().all(|z| z.abs() < 1.0) } else { p.iter().all(|z| z.re < 0.0) })
    }

    /// One input-output channel of a MIMO state-space system.
    pub fn channel(&self, out: usize, inp: usize) -> R<Sys> {
        let (a, b, c, d) = self.ss_data()?;
        if out >= c.rows || inp >= b.cols {
            return Err(format!("index ({},{}) is outside this {}x{} system", out + 1, inp + 1, c.rows, b.cols));
        }
        let bb = linalg::sub_block(&b, 0, inp, b.rows, 1);
        let cc = linalg::sub_block(&c, out, 0, 1, c.cols);
        let dd = Matrix::scalar(d.get(out, inp));
        let mut s = Sys::ss(a, bb, cc, dd, self.ts)?;
        s.delay = self.delay;
        if self.form() != Form::Ss { s.with_form(self.form()) } else { Ok(s) }
    }
}

pub fn vcat(a: &Matrix, b: &Matrix) -> Matrix {
    crate::mlang::interp::vcat(&[a.clone(), b.clone()]).unwrap_or_else(|_| a.clone())
}

pub fn hcat(a: &Matrix, b: &Matrix) -> Matrix {
    crate::mlang::interp::hcat(&[a.clone(), b.clone()]).unwrap_or_else(|_| a.clone())
}

/// Controller canonical form of num/den.
pub fn tf2ss(num: &[f64], den: &[f64]) -> R<(Matrix, Matrix, Matrix, Matrix)> {
    let den = trim(den);
    let num = trim(num);
    if num.len() > den.len() {
        return Err("the transfer function is not proper (more zeros than poles): it has no state-space form".into());
    }
    let n = den.len() - 1;
    let lead = den[0];
    let a_coef: Vec<f64> = den.iter().map(|v| v / lead).collect();
    let mut b_coef = vec![0.0; n + 1 - num.len()];
    b_coef.extend(num.iter().map(|v| v / lead));
    let d = b_coef[0];
    let mut a = Matrix::filled(n, n, 0.0);
    for j in 0..n {
        a.set(0, j, -a_coef[j + 1]);
    }
    for i in 1..n {
        a.set(i, i - 1, 1.0);
    }
    let mut b = Matrix::filled(n, 1, 0.0);
    if n > 0 {
        b.set(0, 0, 1.0);
    }
    let c = Matrix::new(1, n, (0..n).map(|j| b_coef[j + 1] - d * a_coef[j + 1]).collect());
    Ok((a, b, c, Matrix::scalar(d)))
}

// ----- display -----

/// A coefficient as the console shows it: up to 4 significant digits.
pub fn num_text(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e9 {
        return format!("{}", v as i64);
    }
    let a = v.abs();
    if (1e-3..1e5).contains(&a) {
        let digits = (4 - a.log10().floor() as i32 - 1).clamp(0, 6) as usize;
        let s = format!("{v:.digits$}");
        return if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    }
    format!("{v:.3e}")
}

/// A polynomial in `var`: "s^2 + 3 s + 2".
pub fn poly_text(p: &[f64], var: char) -> String {
    let p = trim(&clean(p));
    let n = p.len() - 1;
    let mut out = String::new();
    for (k, &v) in p.iter().enumerate() {
        if v == 0.0 && !(p.len() == 1) {
            continue;
        }
        let pow = n - k;
        let neg = v < 0.0;
        let a = v.abs();
        if out.is_empty() {
            if neg {
                out.push('-');
            }
        } else {
            out.push_str(if neg { " - " } else { " + " });
        }
        let coef = num_text(a);
        let var_part = match pow {
            0 => String::new(),
            1 => var.to_string(),
            _ => format!("{var}^{pow}"),
        };
        if pow == 0 {
            out.push_str(&coef);
        } else if a == 1.0 {
            out.push_str(&var_part);
        } else {
            out.push_str(&format!("{coef} {var_part}"));
        }
    }
    if out.is_empty() { "0".into() } else { out }
}

/// A factor (s - p) or, for a complex pair, (s^2 + a s + b).
fn factors_text(roots: &[C], var: char) -> String {
    let mut out = String::new();
    let mut used = vec![false; roots.len()];
    for i in 0..roots.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let r = roots[i];
        if r.im != 0.0 {
            if let Some(j) = (i + 1..roots.len()).find(|&j| !used[j] && (roots[j] - r.conj()).abs() < 1e-8 * (1.0 + r.abs())) {
                used[j] = true;
            }
            out.push_str(&format!("({})", poly_text(&[1.0, -2.0 * r.re, r.abs() * r.abs()], var)));
        } else if r.re == 0.0 {
            out.push(var);
        } else {
            out.push_str(&format!("({})", poly_text(&[1.0, -r.re], var)));
        }
    }
    out
}

fn fraction(num: &str, den: &str) -> String {
    if den == "1" {
        return format!("  {num}\n");
    }
    let w = num.chars().count().max(den.chars().count());
    let pad = |s: &str| {
        let l = s.chars().count();
        format!("{}{}", " ".repeat((w - l) / 2), s)
    };
    format!("  {}\n  {}\n  {}\n", pad(num), "-".repeat(w), pad(den))
}

fn matrix_block(name: &str, m: &Matrix, row_prefix: char, col_prefix: char) -> String {
    let mut s = format!("  {name} =\n");
    let cells: Vec<String> = m.data.iter().map(|v| num_text(*v)).collect();
    let w = cells.iter().map(String::len).max().unwrap_or(1).max(4);
    s.push_str("      ");
    for col in 0..m.cols {
        s.push_str(&format!("  {:>w$}", format!("{col_prefix}{}", col + 1)));
    }
    s.push('\n');
    for r in 0..m.rows {
        s.push_str(&format!("   {:<3}", format!("{row_prefix}{}", r + 1)));
        for col in 0..m.cols {
            s.push_str(&format!("  {:>w$}", cells[col * m.rows + r]));
        }
        s.push('\n');
    }
    s.push('\n');
    s
}

/// The order of the Padé approximation used where a delay must become rational.
pub const PADE_ORDER: usize = 6;

thread_local! {
    static WARNINGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes something the user should know about a result; the interpreter prints it.
pub fn warn(text: String) {
    WARNINGS.with(|w| {
        let mut w = w.borrow_mut();
        if !w.contains(&text) {
            w.push(text);
        }
    });
}

pub fn take_warnings() -> Vec<String> {
    WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

impl fmt::Display for Sys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, " ")?;
        let tail = match &self.data {
            Data::Tf { num, den } => {
                write!(f, "{}", fraction(&poly_text(num, self.var), &poly_text(den, self.var)))?;
                writeln!(f, " ")?;
                format!("{}-time transfer function.", if self.is_discrete() { "Discrete" } else { "Continuous" })
            }
            Data::Zpk { z, p, k } => {
                let zt = factors_text(z, self.var);
                let kt = if *k == 1.0 && !zt.is_empty() { String::new() } else { num_text(*k) };
                let num = format!("{kt}{}{zt}", if !kt.is_empty() && !zt.is_empty() { " " } else { "" });
                let num = if num.is_empty() { "1".into() } else { num };
                let den = factors_text(p, self.var);
                write!(f, "{}", fraction(&num, if den.is_empty() { "1" } else { &den }))?;
                writeln!(f, " ")?;
                format!("{}-time zero/pole/gain model.", if self.is_discrete() { "Discrete" } else { "Continuous" })
            }
            Data::Ss { a, b, c, d } => {
                write!(f, "{}", matrix_block("A", a, 'x', 'x'))?;
                write!(f, "{}", matrix_block("B", b, 'x', 'u'))?;
                write!(f, "{}", matrix_block("C", c, 'y', 'x'))?;
                write!(f, "{}", matrix_block("D", d, 'y', 'u'))?;
                format!("{}-time state-space model.", if self.is_discrete() { "Discrete" } else { "Continuous" })
            }
        };
        if self.delay != 0.0 {
            writeln!(f, "Input delay: {} seconds", num_text(self.delay))?;
        }
        if self.is_discrete() {
            if self.ts > 0.0 {
                writeln!(f, "Sample time: {} seconds", num_text(self.ts))?;
            } else {
                writeln!(f, "Sample time: unspecified")?;
            }
        }
        writeln!(f, "{tail}")
    }
}

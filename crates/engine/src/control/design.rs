//! Discretisation (zero- and first-order hold, Tustin with optional pre-warping, matched poles
//! and zeros), its inverse, Padé approximation of delays, controllability and observability,
//! pole placement and linear-quadratic regulators.

use super::{Data, Form, R, Sys, padd, pmul, ppow, pscale, trim};
use crate::mlang::complex::C;
use crate::mlang::linalg::{self, add, blocks, expm, inverse, logm, mul, scale, sub_block};
use crate::mlang::value::Matrix;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    Zoh,
    Foh,
    Tustin { prewarp: Option<f64> },
    Matched,
    Impulse,
}

pub fn parse_method(name: &str, prewarp: Option<f64>) -> R<Method> {
    Ok(match name.to_ascii_lowercase().as_str() {
        "zoh" => Method::Zoh,
        "foh" => Method::Foh,
        "tustin" | "bilinear" => Method::Tustin { prewarp },
        "prewarp" => Method::Tustin { prewarp: Some(prewarp.ok_or("c2d(G, T, 'prewarp', w): give the pre-warping frequency w")?) },
        "matched" => Method::Matched,
        "impulse" => Method::Impulse,
        other => return Err(format!("unknown method '{other}': use zoh, foh, tustin, prewarp, matched or impulse")),
    })
}

/// Multiplies a discrete transfer function by z^-d (folds a whole-sample delay into it).
fn with_sample_delay(sys: Sys, d: usize) -> R<Sys> {
    if d == 0 {
        return Ok(sys);
    }
    let form = sys.form();
    let mut zd = vec![1.0];
    zd.extend(std::iter::repeat_n(0.0, d));
    let delay = Sys::tf(vec![1.0], zd, sys.ts)?;
    let out = Sys::mul(&sys, &delay)?;
    out.with_form(form)
}

/// [Φ, Γ] for x' = Ax + Bu held over `t` seconds: exp([[A, B], [0, 0]] t).
fn zoh_parts(a: &Matrix, b: &Matrix, t: f64) -> R<(Matrix, Matrix)> {
    let n = a.rows;
    let m = b.cols;
    let big = blocks(&scale(a, t), &scale(b, t), &Matrix::filled(m, n, 0.0), &Matrix::filled(m, m, 0.0));
    let e = expm(&big)?;
    Ok((sub_block(&e, 0, 0, n, n), sub_block(&e, 0, n, n, m)))
}

pub fn c2d(sys: &Sys, t: f64, method: Method) -> R<Sys> {
    if sys.is_discrete() {
        return Err("c2d: the system is already discrete".into());
    }
    if t.is_nan() || t <= 0.0 {
        return Err("c2d: the sample time must be positive".into());
    }
    let form = sys.form();
    let delay = sys.delay;
    let whole = (delay / t + 1e-9).floor();
    let frac = delay - whole * t;
    let frac = if frac.abs() < 1e-9 * t.max(1.0) { 0.0 } else { frac };
    let mut base = sys.clone();
    base.delay = 0.0;
    let out = match method {
        Method::Zoh => {
            let (a, b, c, d) = base.ss_data()?;
            if frac == 0.0 {
                let (phi, gamma) = zoh_parts(&a, &b, t)?;
                Sys::ss(phi, gamma, c, d, t)?
            } else {
                // A delay that is not a whole number of samples (modified z-transform): the input
                // reaches the plant θ = frac into the sample, so the state update uses this
                // sample's and the previous sample's input. One extra state holds the latter.
                if b.cols != 1 {
                    return Err("c2d: fractional delays only for one input".into());
                }
                let n = a.rows;
                let (phi, _) = zoh_parts(&a, &b, t)?;
                let (phi_rest, g1) = zoh_parts(&a, &b, t - frac)?;
                let (_, g_frac) = zoh_parts(&a, &b, frac)?;
                let g0 = mul(&phi_rest, &g_frac)?;
                let aa = blocks(&phi, &g0, &Matrix::filled(1, n, 0.0), &Matrix::filled(1, 1, 0.0));
                let bb = super::vcat(&g1, &Matrix::scalar(1.0));
                let cc = super::hcat(&c, &Matrix::filled(c.rows, 1, 0.0));
                Sys::ss(aa, bb, cc, d, t)?
            }
        }
        Method::Foh => {
            if frac != 0.0 {
                return Err("c2d 'foh': the delay must be a whole number of samples".into());
            }
            let (a, b, c, d) = base.ss_data()?;
            let n = a.rows;
            let m = b.cols;
            let size = n + 2 * m;
            let mut big = Matrix::filled(size, size, 0.0);
            for i in 0..n {
                for j in 0..n {
                    big.set(i, j, a.get(i, j) * t);
                }
                for j in 0..m {
                    big.set(i, n + j, b.get(i, j) * t);
                }
            }
            for j in 0..m {
                big.set(n + j, n + m + j, 1.0);
            }
            let e = expm(&big)?;
            let phi = sub_block(&e, 0, 0, n, n);
            let g1 = sub_block(&e, 0, n, n, m);
            let g2 = sub_block(&e, 0, n + m, n, m);
            // x[k+1] = Φ x + Γ1 u[k] + Γ2 (u[k+1] - u[k]); with ξ = x - Γ2 u it is causal.
            let bd = add(&add(&g1, &mul(&phi, &g2)?, 1.0), &g2, -1.0);
            let dd = add(&d, &mul(&c, &g2)?, 1.0);
            Sys::ss(phi, bd, c, dd, t)?
        }
        Method::Tustin { prewarp } => {
            if frac != 0.0 {
                return Err("c2d 'tustin': the delay must be a whole number of samples".into());
            }
            let k = match prewarp {
                Some(w) if w > 0.0 => w / (w * t / 2.0).tan(),
                _ => 2.0 / t,
            };
            let (num, den) = base.tf_data()?;
            let (nz, dz) = bilinear(&num, &den, k, false);
            Sys::tf(nz, dz, t)?
        }
        Method::Matched => {
            if frac != 0.0 {
                return Err("c2d 'matched': the delay must be a whole number of samples".into());
            }
            let (z, p, _k) = base.zpk_data()?;
            let zd: Vec<C> = z.iter().map(|v| (*v * C::real(t)).exp()).collect();
            let pd: Vec<C> = p.iter().map(|v| (*v * C::real(t)).exp()).collect();
            let mut zd = zd;
            // Zeros at infinity go to z = -1, keeping one sample of delay.
            while zd.len() + 1 < pd.len() {
                zd.push(C::real(-1.0));
            }
            let mut out = Sys::zpk(zd, pd, 1.0, t);
            // Match the gain at low frequency (or at a point off the poles and zeros).
            let s0 = C::real(0.0);
            let probe = |s: &Sys, at: C| super::freq::eval(s, at);
            let (mut cs, mut ds) = (probe(&base, s0)?, probe(&out, C::real(1.0))?);
            if !cs.abs().is_finite() || !ds.abs().is_finite() || ds.abs() < 1e-300 || cs.abs() < 1e-300 {
                let w = 0.1 / t;
                cs = probe(&base, C { re: 0.0, im: w })?;
                ds = probe(&out, C { re: 0.0, im: w * t }.exp())?;
            }
            if let Data::Zpk { k, .. } = &mut out.data {
                *k = cs.abs() / ds.abs() * if cs.re * ds.re < 0.0 { -1.0 } else { 1.0 };
            }
            out
        }
        Method::Impulse => {
            // Impulse invariance: G(z) = T · Σ r_i z / (z - e^{p_i T}) for simple poles.
            let (num, den) = base.tf_data()?;
            let (r, p, kd) = residue(&num, &den)?;
            if !kd.is_empty() && kd.iter().any(|v| *v != 0.0) {
                return Err("c2d 'impulse': the system must be strictly proper".into());
            }
            let mut acc = Sys::gain(0.0, t);
            for (ri, pi) in r.iter().zip(&p) {
                let zp = (*pi * C::real(t)).exp();
                // Complex terms come in conjugate pairs; add them as one real second-order term.
                if pi.im > 1e-12 {
                    let a = *ri * C::real(t);
                    // a z/(z - zp) + conj → (2Re(a) z² - 2Re(a conj(zp)) z) / (z² - 2Re(zp) z + |zp|²)
                    let num = vec![2.0 * a.re, -2.0 * (a * zp.conj()).re, 0.0];
                    let den = vec![1.0, -2.0 * zp.re, zp.abs() * zp.abs()];
                    acc = Sys::add(&acc, &Sys::tf(num, den, t)?)?;
                } else if pi.im.abs() <= 1e-12 {
                    acc = Sys::add(&acc, &Sys::tf(vec![ri.re * t, 0.0], vec![1.0, -zp.re], t)?)?;
                }
            }
            acc
        }
    };
    let mut out = with_sample_delay(out, whole as usize)?;
    out.var = 'z';
    out.with_form(form)
}

/// num(s)/den(s) with s = k (z - 1)/(z + 1), or the inverse z = (1 + s/k)/(1 - s/k).
pub fn bilinear(num: &[f64], den: &[f64], k: f64, inverse: bool) -> (Vec<f64>, Vec<f64>) {
    let num = trim(num);
    let den = trim(den);
    let n = (den.len().max(num.len())) - 1;
    let (p, q) = if inverse { (vec![1.0 / k, 1.0], vec![-1.0 / k, 1.0]) } else { (vec![k, -k], vec![1.0, 1.0]) };
    let map = |c: &[f64]| -> Vec<f64> {
        let deg = c.len() - 1;
        let mut acc = vec![0.0];
        for (j, &b) in c.iter().enumerate() {
            let pow = deg - j; // power of the old variable
            let term = pmul(&ppow(&p, pow), &ppow(&q, n - pow));
            acc = padd(&acc, &pscale(&term, b));
        }
        acc
    };
    let (a, b) = (map(&num), map(&den));
    let lead = trim(&b)[0];
    (trim(&pscale(&a, 1.0 / lead)), trim(&pscale(&b, 1.0 / lead)))
}

pub fn d2c(sys: &Sys, method: Method) -> R<Sys> {
    if !sys.is_discrete() {
        return Err("d2c: the system is already continuous".into());
    }
    let t = if sys.ts > 0.0 { sys.ts } else { return Err("d2c: the sample time is unspecified".into()) };
    let form = sys.form();
    let out = match method {
        Method::Zoh => {
            let (a, b, c, d) = sys.ss_data()?;
            let n = a.rows;
            let m = b.cols;
            let big = blocks(&a, &b, &Matrix::filled(m, n, 0.0), &Matrix::identity(m));
            let l = scale(&logm(&big)?, 1.0 / t);
            Sys::ss(sub_block(&l, 0, 0, n, n), sub_block(&l, 0, n, n, m), c, d, 0.0)?
        }
        Method::Tustin { prewarp } => {
            let k = match prewarp {
                Some(w) if w > 0.0 => w / (w * t / 2.0).tan(),
                _ => 2.0 / t,
            };
            let (num, den) = sys.tf_data()?;
            let (ns, ds) = bilinear(&num, &den, k, true);
            Sys::tf(ns, ds, 0.0)?
        }
        Method::Matched => {
            let (z, p, _) = sys.zpk_data()?;
            let to_s = |v: &C| -> R<C> {
                if v.abs() < 1e-12 {
                    return Err("d2c 'matched': a pole or zero at z = 0 has no continuous equivalent".into());
                }
                Ok(v.ln() / C::real(t))
            };
            let zs: Vec<C> = z.iter().filter(|v| (**v + C::real(1.0)).abs() > 1e-9).map(to_s).collect::<R<_>>()?;
            let ps: Vec<C> = p.iter().map(to_s).collect::<R<_>>()?;
            let mut out = Sys::zpk(zs, ps, 1.0, 0.0);
            let dg = sys.dcgain()?;
            let cg = out.dcgain()?;
            if dg.is_finite()
                && cg.is_finite()
                && cg != 0.0
                && let Data::Zpk { k, .. } = &mut out.data
            {
                *k = dg / cg;
            }
            out
        }
        Method::Foh | Method::Impulse => return Err("d2c: use 'zoh', 'tustin' or 'matched'".into()),
    };
    let mut out = out;
    out.var = 's';
    out.with_form(form)
}

/// The Padé approximation of e^{-sT} of order n: (num, den), highest power first.
pub fn pade(t: f64, n: usize) -> (Vec<f64>, Vec<f64>) {
    let fact = |k: usize| (1..=k).fold(1.0, |a, v| a * v as f64);
    let mut num = vec![0.0; n + 1];
    let mut den = vec![0.0; n + 1];
    for k in 0..=n {
        let coef = fact(2 * n - k) * fact(n) / (fact(2 * n) * fact(k) * fact(n - k)) * t.powi(k as i32);
        den[n - k] = coef;
        num[n - k] = coef * if k % 2 == 1 { -1.0 } else { 1.0 };
    }
    let lead = den[0];
    (pscale(&num, 1.0 / lead), pscale(&den, 1.0 / lead))
}

pub fn ctrb(a: &Matrix, b: &Matrix) -> R<Matrix> {
    let n = a.rows;
    let mut blocks_v = vec![b.clone()];
    for k in 1..n {
        let next = mul(a, &blocks_v[k - 1])?;
        blocks_v.push(next);
    }
    crate::mlang::interp::hcat(&blocks_v)
}

pub fn obsv(a: &Matrix, c: &Matrix) -> R<Matrix> {
    let n = a.rows;
    let mut rows = vec![c.clone()];
    for k in 1..n {
        let next = mul(&rows[k - 1], a)?;
        rows.push(next);
    }
    crate::mlang::interp::vcat(&rows)
}

/// The characteristic polynomial with the given roots, which must be real or in conjugate pairs.
fn desired_poly(p: &[C]) -> R<Vec<f64>> {
    for v in p {
        if v.im != 0.0 && !p.iter().any(|w| (*w - v.conj()).abs() < 1e-8 * (1.0 + v.abs())) {
            return Err("the desired poles must be real or come in complex-conjugate pairs".into());
        }
    }
    Ok(crate::mlang::complex::poly_from_roots(p))
}

/// Ackermann's formula: K = [0 … 0 1] · ctrb(A, b)⁻¹ · φ(A), for one input.
pub fn acker(a: &Matrix, b: &Matrix, p: &[C]) -> R<Matrix> {
    let n = a.rows;
    if b.cols != 1 {
        return Err("acker: B must have one column".into());
    }
    if p.len() != n {
        return Err(format!("acker: give {n} poles, one per state"));
    }
    let phi_c = desired_poly(p)?;
    // φ(A) = A^n + c1 A^(n-1) + … + cn I (Horner).
    let mut phi = Matrix::filled(n, n, 0.0);
    for &coef in &phi_c {
        phi = add(&mul(&phi, a)?, &Matrix::identity(n), coef);
    }
    let cm = ctrb(a, b)?;
    let rank = rank(&cm);
    if rank < n {
        return Err(format!("the system is not controllable (rank of ctrb = {rank} < {n})"));
    }
    let mut en = Matrix::filled(1, n, 0.0);
    en.set(0, n - 1, 1.0);
    mul(&mul(&en, &inverse(&cm)?)?, &phi)
}

fn rank(m: &Matrix) -> usize {
    let mut m = m.clone();
    let tol = 1e-9 * m.data.iter().fold(0.0f64, |a, v| a.max(v.abs())).max(1e-300);
    let mut rank = 0;
    for col in 0..m.cols {
        if rank == m.rows {
            break;
        }
        let p = (rank..m.rows).max_by(|&i, &j| m.get(i, col).abs().total_cmp(&m.get(j, col).abs())).unwrap_or(rank);
        if m.get(p, col).abs() <= tol {
            continue;
        }
        for k in 0..m.cols {
            let t = m.get(rank, k);
            m.set(rank, k, m.get(p, k));
            m.set(p, k, t);
        }
        for r in rank + 1..m.rows {
            let f = m.get(r, col) / m.get(rank, col);
            for k in 0..m.cols {
                m.set(r, k, m.get(r, k) - f * m.get(rank, k));
            }
        }
        rank += 1;
    }
    rank
}

/// Pole placement. One input: Ackermann. Several: a combination q of the inputs that keeps the
/// system controllable, then K = q · k (a rank-one gain, which places the poles exactly).
pub fn place(a: &Matrix, b: &Matrix, p: &[C]) -> R<Matrix> {
    if b.cols == 1 {
        return acker(a, b, p);
    }
    let n = a.rows;
    let m = b.cols;
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    for attempt in 0..40 {
        let q: Vec<f64> = (0..m)
            .map(|j| {
                if attempt == 0 {
                    1.0 + j as f64 * 0.37
                } else {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5
                }
            })
            .collect();
        let qm = Matrix::new(m, 1, q);
        let bq = mul(b, &qm)?;
        if rank(&ctrb(a, &bq)?) == n
            && let Ok(k) = acker(a, &bq, p)
        {
            return mul(&qm, &k);
        }
    }
    Err("place: the system is not controllable from its inputs".into())
}

/// The sign of a matrix by Newton's iteration with determinant scaling.
fn matrix_sign(h: &Matrix) -> R<Matrix> {
    let n = h.rows;
    let mut z = h.clone();
    for _ in 0..200 {
        let zi = inverse(&z)?;
        let det = crate::mlang::linalg::det(&z)?.abs();
        let cscale = if det > 0.0 && det.is_finite() { det.powf(-1.0 / n as f64) } else { 1.0 };
        let next = scale(&add(&scale(&z, cscale), &zi, 1.0 / cscale), 0.5);
        let diff = linalg::norm1(&add(&next, &z, -1.0));
        z = next;
        if diff < 1e-12 * linalg::norm1(&z) {
            break;
        }
    }
    Ok(z)
}

fn transpose(m: &Matrix) -> Matrix {
    m.transpose()
}

/// Continuous LQR: minimises ∫ xᵀQx + uᵀRu + 2xᵀNu. Returns (K, S, closed-loop poles).
pub fn lqr(a: &Matrix, b: &Matrix, q: &Matrix, r: &Matrix, nn: Option<&Matrix>) -> R<(Matrix, Matrix, Vec<C>)> {
    let n = a.rows;
    let ri = inverse(r)?;
    let zero_n = Matrix::filled(n, b.cols, 0.0);
    let nmat = nn.cloned().unwrap_or(zero_n);
    let a1 = add(a, &mul(&mul(b, &ri)?, &transpose(&nmat))?, -1.0);
    let q1 = add(q, &mul(&mul(&nmat, &ri)?, &transpose(&nmat))?, -1.0);
    let g = mul(&mul(b, &ri)?, &transpose(b))?;
    let h = blocks(&a1, &scale(&g, -1.0), &scale(&q1, -1.0), &scale(&transpose(&a1), -1.0));
    let w = matrix_sign(&h)?;
    let w11 = sub_block(&w, 0, 0, n, n);
    let w12 = sub_block(&w, 0, n, n, n);
    let w21 = sub_block(&w, n, 0, n, n);
    let w22 = sub_block(&w, n, n, n, n);
    let id = Matrix::identity(n);
    let m1 = super::vcat(&w12, &add(&w22, &id, 1.0));
    let m2 = scale(&super::vcat(&add(&w11, &id, 1.0), &w21), -1.0);
    // Least squares: P = (M1ᵀ M1)⁻¹ M1ᵀ M2, then symmetrise.
    let m1t = transpose(&m1);
    let p = mul(&inverse(&mul(&m1t, &m1)?)?, &mul(&m1t, &m2)?)?;
    let p = scale(&add(&p, &transpose(&p), 1.0), 0.5);
    if p.data.iter().any(|v| !v.is_finite()) {
        return Err("lqr: no stabilising solution (is (A, B) stabilisable and Q ≥ 0, R > 0?)".into());
    }
    let k = mul(&ri, &add(&mul(&transpose(b), &p)?, &transpose(&nmat), 1.0))?;
    let e = linalg::eigvals(&add(a, &mul(b, &k)?, -1.0))?;
    Ok((k, p, e))
}

/// Discrete LQR by iterating the Riccati equation to its fixed point.
pub fn dlqr(a: &Matrix, b: &Matrix, q: &Matrix, r: &Matrix) -> R<(Matrix, Matrix, Vec<C>)> {
    let mut p = q.clone();
    let at = transpose(a);
    let bt = transpose(b);
    for _ in 0..100_000 {
        let bpb = add(r, &mul(&mul(&bt, &p)?, b)?, 1.0);
        let k = mul(&inverse(&bpb)?, &mul(&mul(&bt, &p)?, a)?)?;
        let next = add(&add(&mul(&mul(&at, &p)?, a)?, &mul(&mul(&mul(&at, &p)?, b)?, &k)?, -1.0), q, 1.0);
        let diff = linalg::norm1(&add(&next, &p, -1.0));
        p = next;
        if diff <= 1e-12 * linalg::norm1(&p).max(1.0) {
            break;
        }
        if !diff.is_finite() {
            return Err("dlqr: the Riccati iteration diverged (is (A, B) stabilisable?)".into());
        }
    }
    let bpb = add(r, &mul(&mul(&bt, &p)?, b)?, 1.0);
    let k = mul(&inverse(&bpb)?, &mul(&mul(&bt, &p)?, a)?)?;
    let e = linalg::eigvals(&add(a, &mul(b, &k)?, -1.0))?;
    Ok((k, p, e))
}

/// Partial fractions of b(s)/a(s): residues r, poles p and the direct term k, with
/// b/a = Σ r_i/(s - p_i)^{m} … for repeated poles (in order of increasing power) + k(s).
pub fn residue(b: &[f64], a: &[f64]) -> R<(Vec<C>, Vec<C>, Vec<f64>)> {
    let a = trim(a);
    let mut b = trim(b);
    // Direct term by polynomial division.
    let mut k = Vec::new();
    if b.len() >= a.len() {
        let mut rem = b.clone();
        let mut q = vec![0.0; b.len() - a.len() + 1];
        for i in 0..q.len() {
            q[i] = rem[i] / a[0];
            for (j, av) in a.iter().enumerate() {
                rem[i + j] -= q[i] * av;
            }
        }
        k = q;
        b = trim(&rem[rem.len() - (a.len() - 1).max(1)..]);
    }
    let poles = crate::mlang::linalg::roots_c(&a);
    // Group equal poles.
    let mut groups: Vec<(C, usize)> = Vec::new();
    for p in poles {
        if let Some(g) = groups.iter_mut().find(|(q, _)| (*q - p).abs() < 1e-5 * (1.0 + p.abs())) {
            let m = g.1 as f64;
            g.0 = C { re: (g.0.re * m + p.re) / (m + 1.0), im: (g.0.im * m + p.im) / (m + 1.0) };
            g.1 += 1;
        } else {
            groups.push((p, 1));
        }
    }
    let n = a.len() - 1;
    if n == 0 {
        return Ok((Vec::new(), Vec::new(), k));
    }
    // Unknowns: one residue per (pole, power). Column for (p, j) is a(s)/(s-p)^j / a0.
    let mut cols: Vec<Vec<C>> = Vec::new();
    let mut labels: Vec<C> = Vec::new();
    let acx: Vec<C> = a.iter().map(|v| C::real(*v / a[0])).collect();
    for &(p, m) in &groups {
        for j in 1..=m {
            // Divide acx by (s - p) j times (synthetic division).
            let mut q = acx.clone();
            for _ in 0..j {
                let mut out = Vec::with_capacity(q.len() - 1);
                let mut carry = C::default();
                for &coef in q.iter().take(q.len() - 1) {
                    carry = carry * p + coef;
                    out.push(carry);
                }
                q = out;
            }
            // Pad to n coefficients (degree n-1).
            let mut col = vec![C::default(); n - q.len()];
            col.extend(q);
            cols.push(col);
            labels.push(p);
        }
    }
    let mut mat = crate::mlang::complex::CMatrix::new(n, n, vec![C::default(); n * n]);
    for (j, col) in cols.iter().enumerate() {
        for (i, v) in col.iter().enumerate() {
            mat.set(i, j, *v);
        }
    }
    let mut rhs_v = vec![C::default(); n];
    let bb: Vec<f64> = b.iter().map(|v| v / a[0]).collect();
    for (i, v) in bb.iter().enumerate() {
        if n >= bb.len() {
            rhs_v[n - bb.len() + i] = C::real(*v);
        }
    }
    let rhs = crate::mlang::complex::CMatrix::column(rhs_v);
    let r = crate::mlang::complex::solve(&mat, &rhs)?;
    Ok((r.data, labels, k))
}

/// Keeps the form a system arrived in when converting through state space.
pub fn same_form(orig: &Sys, s: Sys) -> R<Sys> {
    if orig.form() == Form::Ss { Ok(s) } else { s.with_form(orig.form()) }
}

//! Time responses: step, impulse, initial condition and arbitrary input. Continuous systems are
//! discretised exactly for the plotting step (matrix exponential), so the samples are the true
//! response, not an integration with error.

use super::{R, Sys};
use crate::mlang::linalg;
use crate::mlang::value::Matrix;

pub enum Input {
    Step,
    Impulse,
    Initial(Vec<f64>),
    /// Samples of the input at the times given (one input channel).
    Signal(Vec<f64>),
}

/// A final time that shows the response settle (about five of the slowest time constants), or
/// shows an unstable one grow for a while.
pub fn auto_tfinal(sys: &Sys) -> f64 {
    let poles = sys.poles().unwrap_or_default();
    let ts = if sys.ts > 0.0 { sys.ts } else { 1.0 };
    let as_s: Vec<(f64, f64)> = poles
        .iter()
        .map(|p| if sys.is_discrete() { if p.abs() < 1e-12 { (-50.0 / ts, 0.0) } else { (p.abs().ln() / ts, p.arg() / ts) } } else { (p.re, p.im) })
        .collect();
    let mut t: f64 = 0.0;
    for &(re, im) in &as_s {
        if re < -1e-9 {
            t = t.max(7.0 / -re);
            if im.abs() > 1e-9 {
                t = t.max(2.0 * std::f64::consts::PI / im.abs());
            }
        }
    }
    if t == 0.0 {
        t = 10.0;
    }
    let grow = as_s.iter().filter(|(re, _)| *re > 1e-9).map(|(re, _)| *re).fold(0.0f64, f64::max);
    if grow > 0.0 {
        t = t.min(5.0 / grow).max(1e-3);
    }
    if as_s.iter().any(|(re, _)| re.abs() <= 1e-9) {
        t = t.max(10.0f64.min(t * 3.0));
    }
    t += sys.delay;
    if sys.is_discrete() {
        // Whole samples, at least 10 and at most 4000.
        let n = (t / ts).ceil().clamp(10.0, 4000.0);
        return n * ts;
    }
    t.clamp(1e-6, 1e6)
}

/// A uniform time vector from 0 to `t_end`.
pub fn time_vector(sys: &Sys, t_end: f64) -> Vec<f64> {
    if sys.is_discrete() {
        let ts = if sys.ts > 0.0 { sys.ts } else { 1.0 };
        let n = (t_end / ts).round() as usize;
        return (0..=n.min(100_000)).map(|k| k as f64 * ts).collect();
    }
    let poles = sys.poles().unwrap_or_default();
    let fastest = poles.iter().map(|p| p.abs()).fold(0.0f64, f64::max);
    let mut n = 1000.0f64;
    if fastest > 0.0 {
        n = n.max(t_end * fastest * 5.0);
    }
    let n = n.min(20_000.0) as usize;
    (0..=n).map(|k| t_end * k as f64 / n as f64).collect()
}

/// The response of every output to input channel `inp` at the times `t` (uniformly spaced).
/// Returns one vector per output.
pub fn simulate(sys: &Sys, input: Input, inp: usize, t: &[f64]) -> R<Vec<Vec<f64>>> {
    let (a, b, c, d) = sys.ss_data()?;
    if inp >= b.cols {
        return Err(format!("input {} doesn't exist", inp + 1));
    }
    let n = a.rows;
    let outs = c.rows;
    let steps = t.len();
    let mut ys = vec![vec![0.0; steps]; outs];
    if steps == 0 {
        return Ok(ys);
    }
    let dt = if steps > 1 { t[1] - t[0] } else { 1.0 };
    let bcol: Vec<f64> = (0..n).map(|i| b.get(i, inp)).collect();
    let u_at = |k: usize| -> f64 {
        match &input {
            Input::Step => 1.0,
            Input::Impulse | Input::Initial(_) => 0.0,
            Input::Signal(u) => u.get(k).copied().unwrap_or(0.0),
        }
    };
    let mut x = vec![0.0; n];
    match &input {
        Input::Initial(x0) => {
            if x0.len() != n {
                return Err(format!("the initial state needs {n} values"));
            }
            x.copy_from_slice(x0);
        }
        Input::Impulse if !sys.is_discrete() => x.copy_from_slice(&bcol),
        _ => {}
    }
    let (phi, g1, g2) = if sys.is_discrete() {
        (a.clone(), Matrix::new(n, 1, bcol.clone()), Matrix::filled(n, 1, 0.0))
    } else {
        // [Φ Γ1 Γ2] from one exponential: first-order hold, exact for piecewise-linear inputs.
        let m = n + 2;
        let mut big = Matrix::filled(m, m, 0.0);
        for (i, bi) in bcol.iter().enumerate() {
            for j in 0..n {
                big.set(i, j, a.get(i, j) * dt);
            }
            big.set(i, n, bi * dt);
        }
        big.set(n, n + 1, 1.0);
        let e = linalg::expm(&big)?;
        (linalg::sub_block(&e, 0, 0, n, n), linalg::sub_block(&e, 0, n, n, 1), linalg::sub_block(&e, 0, n + 1, n, 1))
    };
    let discrete_impulse = sys.is_discrete() && matches!(input, Input::Impulse);
    let ts = if sys.ts > 0.0 { sys.ts } else { 1.0 };
    let mut xn = vec![0.0; n];
    for k in 0..steps {
        let u = if discrete_impulse { if k == 0 { 1.0 / ts } else { 0.0 } } else { u_at(k) };
        for (o, y) in ys.iter_mut().enumerate() {
            let mut v = d.get(o, inp) * if matches!(input, Input::Impulse) && !sys.is_discrete() { 0.0 } else { u };
            for (i, xi) in x.iter().enumerate() {
                v += c.get(o, i) * xi;
            }
            y[k] = v;
        }
        if k + 1 == steps {
            break;
        }
        let du = if sys.is_discrete() { 0.0 } else { u_at(k + 1) - u };
        for (i, xni) in xn.iter_mut().enumerate() {
            let mut v = g1.get(i, 0) * u + g2.get(i, 0) * du;
            for (j, xj) in x.iter().enumerate() {
                v += phi.get(i, j) * xj;
            }
            *xni = v;
        }
        x.copy_from_slice(&xn);
        if x.iter().any(|v| !v.is_finite()) {
            for y in &mut ys {
                for v in y.iter_mut().skip(k + 1) {
                    *v = f64::NAN;
                }
            }
            break;
        }
    }
    // A continuous input delay shifts the output in time.
    if sys.delay > 0.0 && !sys.is_discrete() {
        let shift = sys.delay / dt;
        for y in &mut ys {
            let orig = y.clone();
            for (k, v) in y.iter_mut().enumerate() {
                let src = k as f64 - shift;
                *v = if src < 0.0 {
                    0.0
                } else {
                    let i = src.floor() as usize;
                    let f = src - i as f64;
                    let a0 = orig.get(i).copied().unwrap_or(0.0);
                    let a1 = orig.get(i + 1).copied().unwrap_or(a0);
                    a0 + f * (a1 - a0)
                };
            }
        }
    }
    Ok(ys)
}

/// Step-response characteristics (2 % settling band, 10–90 % rise time).
#[derive(Clone, Debug, Default)]
pub struct StepInfo {
    pub rise_time: f64,
    pub settling_time: f64,
    pub settling_min: f64,
    pub settling_max: f64,
    pub overshoot: f64,
    pub undershoot: f64,
    pub peak: f64,
    pub peak_time: f64,
}

fn crossing(t: &[f64], y: &[f64], level: f64, up: bool) -> Option<f64> {
    for k in 1..y.len() {
        let (a, b) = (y[k - 1], y[k]);
        let hit = if up { a < level && b >= level } else { a > level && b <= level };
        if hit {
            let f = if b != a { (level - a) / (b - a) } else { 0.0 };
            return Some(t[k - 1] + f * (t[k] - t[k - 1]));
        }
    }
    if y.first().is_some_and(|v| if up { *v >= level } else { *v <= level }) {
        return t.first().copied();
    }
    None
}

pub fn stepinfo(t: &[f64], y: &[f64], yfinal: f64) -> StepInfo {
    let nan = f64::NAN;
    let (Some(&y0), true) = (y.first(), yfinal.is_finite()) else {
        return StepInfo {
            rise_time: nan,
            settling_time: nan,
            settling_min: nan,
            settling_max: nan,
            overshoot: nan,
            undershoot: nan,
            peak: nan,
            peak_time: nan,
        };
    };
    let delta = yfinal - y0;
    let (peak_k, peak) = y.iter().enumerate().fold((0, 0.0f64), |(bk, bv), (k, v)| if v.abs() > bv { (k, v.abs()) } else { (bk, bv) });
    if delta == 0.0 {
        return StepInfo {
            rise_time: 0.0,
            settling_time: 0.0,
            settling_min: y0,
            settling_max: y0,
            overshoot: 0.0,
            undershoot: 0.0,
            peak,
            peak_time: t[peak_k],
        };
    }
    let up = delta > 0.0;
    let r10 = crossing(t, y, y0 + 0.1 * delta, up);
    let r90 = crossing(t, y, y0 + 0.9 * delta, up);
    let rise_time = match (r10, r90) {
        (Some(a), Some(b)) => b - a,
        _ => nan,
    };
    let band = 0.02 * delta.abs();
    let last_out = y.iter().rposition(|v| (v - yfinal).abs() > band);
    let settling_time = match last_out {
        None => 0.0,
        Some(k) if k + 1 < t.len() => {
            let (a, b) = (y[k] - yfinal, y[k + 1] - yfinal);
            let lim = if a > 0.0 { band } else { -band };
            let f = if b != a { (lim - a) / (b - a) } else { 0.0 };
            t[k] + f.clamp(0.0, 1.0) * (t[k + 1] - t[k])
        }
        Some(_) => nan,
    };
    let after: Vec<f64> = match r90 {
        Some(tr) => t.iter().zip(y).filter(|(tt, _)| **tt >= tr).map(|(_, v)| *v).collect(),
        None => y.to_vec(),
    };
    let settling_min = after.iter().copied().fold(f64::INFINITY, f64::min);
    let settling_max = after.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let dir = delta.signum();
    let most = y.iter().map(|v| (v - y0) * dir).fold(f64::NEG_INFINITY, f64::max);
    let least = y.iter().map(|v| (v - y0) * dir).fold(f64::INFINITY, f64::min);
    let overshoot = (100.0 * (most - delta.abs()) / delta.abs()).max(0.0);
    let undershoot = (100.0 * -least / delta.abs()).max(0.0);
    StepInfo { rise_time, settling_time, settling_min, settling_max, overshoot, undershoot, peak, peak_time: t[peak_k] }
}

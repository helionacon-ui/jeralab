//! Frequency response (Bode, Nyquist, margins), root locus and damping.

use super::{R, Sys, trim};
use crate::mlang::complex::{C, CMatrix, c, polyval_c};
use crate::mlang::linalg::roots_c;

/// G at the complex point `s` (or z), including a continuous input delay.
pub fn eval(sys: &Sys, s: C) -> R<C> {
    let v = if sys.is_siso() {
        let (n, d) = sys.tf_data()?;
        polyval_c(&n, s) / polyval_c(&d, s)
    } else {
        return Err("frequency response: take one input and one output first, G(i,j)".into());
    };
    Ok(if sys.delay != 0.0 && !sys.is_discrete() { v * (C::real(-sys.delay) * s).exp() } else { v })
}

/// The point on the imaginary axis (or the unit circle) for frequency `w` in rad/s.
pub fn point(sys: &Sys, w: f64) -> C {
    if sys.is_discrete() {
        let ts = if sys.ts > 0.0 { sys.ts } else { 1.0 };
        c(0.0, w * ts).exp()
    } else {
        c(0.0, w)
    }
}

/// A logarithmic grid covering the poles' and zeros' frequencies, two decades either side.
pub fn auto_grid(sys: &Sys, points: usize) -> Vec<f64> {
    let mut fs: Vec<f64> = Vec::new();
    let ts = if sys.ts > 0.0 { sys.ts } else { 1.0 };
    for r in sys.poles().unwrap_or_default().into_iter().chain(sys.zeros().unwrap_or_default()) {
        let w = if sys.is_discrete() { if r.abs() > 1e-12 { r.ln().abs() / ts } else { 0.0 } } else { r.abs() };
        if w > 1e-9 && w.is_finite() {
            fs.push(w);
        }
    }
    let (lo, mut hi) = if fs.is_empty() {
        (0.1, 10.0)
    } else {
        let lo = fs.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = fs.iter().copied().fold(0.0, f64::max);
        (10f64.powf(lo.log10().floor() - 1.0), 10f64.powf(hi.log10().ceil() + 1.0))
    };
    if sys.delay > 0.0 && !sys.is_discrete() {
        hi = hi.max(10.0 / sys.delay);
    }
    if sys.is_discrete() {
        hi = std::f64::consts::PI / ts;
    }
    let lo = lo.min(hi / 100.0);
    let (a, b) = (lo.log10(), hi.log10());
    (0..points).map(|k| 10f64.powf(a + (b - a) * k as f64 / (points - 1).max(1) as f64)).collect()
}

/// The straight-line Bode diagram of a continuous system, as it is drawn by hand: magnitude in
/// dB and phase in degrees at each frequency of `w`. Every pole and zero bends the magnitude by
/// 20 dB per decade at its corner frequency and turns the phase 90° between a tenth of it and
/// ten times it; those at the origin slope and turn from the start.
pub fn bode_asymptotes(sys: &Sys, w: &[f64]) -> R<(Vec<f64>, Vec<f64>)> {
    if sys.is_discrete() {
        return Err("bodeasin: only for continuous systems".into());
    }
    let (zeros, poles, k) = sys.zpk_data()?;
    // The gain left when every root away from the origin is written as (1 − s/r).
    let mut gain = k;
    for (roots, power) in [(&zeros, 1), (&poles, -1)] {
        for r in roots.iter().filter(|r| r.abs() > 1e-9) {
            gain *= r.abs().powi(power);
            if r.re > 0.0 && r.im.abs() < 1e-9 * r.abs() {
                gain = -gain;
            }
        }
    }
    let mut mag = Vec::with_capacity(w.len());
    let mut phase = Vec::with_capacity(w.len());
    for &wk in w {
        let (mut db, mut deg) = (20.0 * gain.abs().max(1e-300).log10(), if gain < 0.0 { 180.0 } else { 0.0 });
        for (roots, sign) in [(&zeros, 1.0), (&poles, -1.0)] {
            for r in roots.iter() {
                let corner = r.abs();
                if corner <= 1e-9 {
                    db += sign * 20.0 * wk.log10();
                    deg += sign * 90.0;
                    continue;
                }
                if wk > corner {
                    db += sign * 20.0 * (wk / corner).log10();
                }
                // To the left of the imaginary axis a zero leads and a pole lags; to the right,
                // the other way round.
                let turn = if r.re > 0.0 { -90.0 } else { 90.0 };
                let along = ((wk / corner).log10() + 1.0) / 2.0;
                deg += sign * turn * along.clamp(0.0, 1.0);
            }
        }
        mag.push(db);
        phase.push(deg);
    }
    // The same turn of 360° as the true curve, so that the two lie together.
    if let (Some(&first), Ok((_, real, _))) = (phase.first(), bode(sys, &w[..w.len().min(1)])) {
        let shift = ((real.first().copied().unwrap_or(first) - first) / 360.0).round() * 360.0;
        phase.iter_mut().for_each(|p| *p += shift);
    }
    Ok((mag, phase))
}

/// Magnitude (absolute), phase in degrees (continuous, unwrapped) and the frequency response.
pub fn bode(sys: &Sys, w: &[f64]) -> R<(Vec<f64>, Vec<f64>, Vec<C>)> {
    let mut h = Vec::with_capacity(w.len());
    for &wk in w {
        h.push(eval(sys, point(sys, wk))?);
    }
    let mag: Vec<f64> = h.iter().map(|v| v.abs()).collect();
    let mut phase: Vec<f64> = Vec::with_capacity(h.len());
    let mut prev: Option<f64> = None;
    for v in &h {
        let mut p = v.arg().to_degrees();
        if let Some(q) = prev {
            while p - q > 180.0 {
                p -= 360.0;
            }
            while p - q < -180.0 {
                p += 360.0;
            }
        }
        phase.push(p);
        prev = Some(p);
    }
    // Start the phase where a textbook would: integrators give -90° per pole at origin, so pick
    // the branch closest to the low-frequency asymptote.
    if let Some(&p0) = phase.first() {
        let (n, d) = sys.tf_data().unwrap_or((vec![1.0], vec![1.0]));
        let at_origin = |p: &[f64]| {
            let t = trim(p);
            t.iter().rev().take_while(|v| **v == 0.0).count() as f64
        };
        let mut target = if sys.is_discrete() { 0.0 } else { -90.0 * (at_origin(&d) - at_origin(&n)) };
        // A negative low-frequency gain adds ±180°.
        let low = h.first().copied().unwrap_or(c(1.0, 0.0));
        let ref_dir = c(0.0, 1.0).powc(C::real(target / 90.0));
        if (low / ref_dir).re < 0.0 {
            target -= 180.0;
        }
        let shift = ((target - p0) / 360.0).round() * 360.0;
        for p in &mut phase {
            *p += shift;
        }
    }
    Ok((mag, phase, h))
}

fn bisect(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let (mut flo, _) = (f(lo), f(hi));
    for _ in 0..80 {
        let mid = (lo * hi).sqrt();
        let fm = f(mid);
        if (fm < 0.0) == (flo < 0.0) {
            lo = mid;
            flo = fm;
        } else {
            hi = mid;
        }
    }
    (lo * hi).sqrt()
}

#[derive(Clone, Debug)]
pub struct Margins {
    /// Gain margin (absolute, not dB) and where it is measured (phase = -180°).
    pub gm: f64,
    pub wcg: f64,
    /// Phase margin in degrees and the gain crossover frequency (|G| = 1).
    pub pm: f64,
    pub wcp: f64,
}

pub fn margin(sys: &Sys) -> R<Margins> {
    let mut w = auto_grid(sys, 4000);
    if let (Some(&lo), Some(&hi)) = (w.first(), w.last()) {
        let extra = if sys.is_discrete() { 1.0 } else { 100.0 };
        let (a, b) = ((lo / 100.0).log10(), (hi * extra).log10());
        w = (0..6000).map(|k| 10f64.powf(a + (b - a) * k as f64 / 5999.0)).collect();
        if sys.is_discrete() {
            let ts = if sys.ts > 0.0 { sys.ts } else { 1.0 };
            w.retain(|v| *v <= std::f64::consts::PI / ts);
        }
    }
    let (mag, phase, _) = bode(sys, &w)?;
    let mut out = Margins { gm: f64::INFINITY, wcg: f64::NAN, pm: f64::INFINITY, wcp: f64::NAN };
    // Gain crossovers: |G| = 1. The phase margin is the smallest over all of them.
    let mag_at = |wv: f64| eval(sys, point(sys, wv)).map(|h| h.abs().ln()).unwrap_or(0.0);
    for k in 1..w.len() {
        if (mag[k - 1] - 1.0) * (mag[k] - 1.0) <= 0.0 && mag[k - 1] != mag[k] {
            let wc = bisect(mag_at, w[k - 1], w[k]);
            let f = ((wc.ln() - w[k - 1].ln()) / (w[k].ln() - w[k - 1].ln())).clamp(0.0, 1.0);
            let ph = phase[k - 1] + f * (phase[k] - phase[k - 1]);
            let mut pm = (ph + 180.0) % 360.0;
            if pm > 180.0 {
                pm -= 360.0;
            }
            if pm < -180.0 {
                pm += 360.0;
            }
            if out.wcp.is_nan() || pm.abs() < out.pm.abs() {
                out.pm = pm;
                out.wcp = wc;
            }
        }
    }
    // Phase crossovers: phase = -180° (mod 360°). The gain margin is the smallest over all.
    for k in 1..w.len() {
        let (a, b) = (phase[k - 1], phase[k]);
        let lo = a.min(b);
        let hi = a.max(b);
        let m = ((lo + 180.0) / 360.0).ceil();
        let level = -180.0 + 360.0 * m;
        if level >= lo && level <= hi && a != b {
            let f = (level - a) / (b - a);
            let wc = (w[k - 1].ln() + f * (w[k].ln() - w[k - 1].ln())).exp();
            let g = eval(sys, point(sys, wc)).map(|h| h.abs()).unwrap_or(mag[k]);
            if g > 0.0 {
                let gm = 1.0 / g;
                if out.wcg.is_nan() || gm.ln().abs() < out.gm.ln().abs() {
                    out.gm = gm;
                    out.wcg = wc;
                }
            }
        }
    }
    Ok(out)
}

/// Branches of the root locus for gains `k`: roots of den + k·num, matched from one gain to
/// the next so each branch is a continuous line. Returns one vector of points per branch.
pub fn rlocus(sys: &Sys, ks: &[f64]) -> R<Vec<Vec<C>>> {
    let (n, d) = sys.tf_data()?;
    let n = trim(&n);
    let d = trim(&d);
    let order = d.len().max(n.len()) - 1;
    let mut branches: Vec<Vec<C>> = vec![Vec::with_capacity(ks.len()); order];
    let mut prev: Option<Vec<C>> = None;
    for &k in ks {
        let p = super::padd(&d, &super::pscale(&n, k));
        let mut r = roots_c(&trim(&p));
        while r.len() < order {
            r.push(c(f64::INFINITY, 0.0));
        }
        let ordered = match &prev {
            None => {
                r.sort_by(|a, b| a.re.total_cmp(&b.re).then(a.im.total_cmp(&b.im)));
                r
            }
            Some(pr) => {
                // Greedy nearest match to the previous gain's roots.
                let mut left: Vec<Option<C>> = r.into_iter().map(Some).collect();
                let mut out = Vec::with_capacity(order);
                for q in pr {
                    let best = left
                        .iter()
                        .enumerate()
                        .filter_map(|(i, v)| v.map(|v| (i, (v - *q).abs())))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(i, _)| i);
                    match best.and_then(|i| left[i].take()) {
                        Some(v) => out.push(v),
                        None => out.push(*q),
                    }
                }
                out
            }
        };
        for (b, v) in branches.iter_mut().zip(&ordered) {
            b.push(*v);
        }
        prev = Some(ordered);
    }
    Ok(branches)
}

/// Gains for the root locus: from 0 up to where the branches have gone well past the poles and
/// zeros (or, with as many zeros as poles, have nearly reached them).
pub fn rlocus_gains(sys: &Sys) -> R<Vec<f64>> {
    let (n, d) = sys.tf_data()?;
    let n = trim(&n);
    let d = trim(&d);
    let excess = d.len() as i64 - n.len() as i64;
    let feature = roots_c(&d).into_iter().chain(roots_c(&n)).map(|r| r.abs()).fold(1.0f64, f64::max);
    let reach = |k: f64| -> f64 {
        let p = super::padd(&d, &super::pscale(&n, k));
        roots_c(&trim(&p)).into_iter().map(|r| r.abs()).fold(0.0f64, f64::max)
    };
    let mut k_max = 1e-6;
    for _ in 0..120 {
        if excess > 0 && reach(k_max) > 6.0 * feature {
            break;
        }
        if excess <= 0 && k_max > 1e6 {
            break;
        }
        k_max *= 1.6;
    }
    let pts = 600;
    let mut ks = vec![0.0];
    for i in 0..pts {
        ks.push(k_max * 10f64.powf(-6.0 + 6.0 * i as f64 / (pts - 1) as f64));
    }
    Ok(ks)
}

/// Natural frequency, damping and the pole, for each pole (discrete poles through ln(z)/Ts).
pub fn damp(sys: &Sys) -> R<Vec<(C, f64, f64)>> {
    let ts = if sys.ts > 0.0 { sys.ts } else { 1.0 };
    let mut out: Vec<(C, f64, f64)> = sys
        .poles()?
        .into_iter()
        .map(|p| {
            let s = if sys.is_discrete() { if p.abs() > 0.0 { p.ln() / C::real(ts) } else { c(f64::NEG_INFINITY, 0.0) } } else { p };
            let wn = s.abs();
            let zeta = if wn > 0.0 { -s.re / wn } else { -1.0 };
            (p, wn, zeta)
        })
        .collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    Ok(out)
}

/// G(jω) for every ω as a complex column (any system, via state space when needed).
pub fn freqresp(sys: &Sys, w: &[f64]) -> R<CMatrix> {
    let mut out = Vec::with_capacity(w.len());
    for &wk in w {
        out.push(eval(sys, point(sys, wk))?);
    }
    Ok(CMatrix::column(out))
}

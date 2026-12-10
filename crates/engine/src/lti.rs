//! Linear time-invariant systems: a transfer function num(s)/den(s) in controllable canonical
//! state-space form (any textbook on state-space control, e.g. Ogata, *Modern Control
//! Engineering*, §2-4), stepped with fourth-order Runge–Kutta.

/// x' = A x + B u, y = C x + D u, for one input and one output, with A in companion form:
/// x1' = x2, …, x(n-1)' = xn, xn' = -an x1 - … - a1 xn + u.
#[derive(Clone, Debug, PartialEq)]
pub struct Companion {
    /// a1 … an (the denominator after dividing by its leading coefficient).
    pub a: Vec<f64>,
    /// The output weights for x1 … xn.
    pub c: Vec<f64>,
    pub d: f64,
}

impl Companion {
    /// `num` and `den` list coefficients from the highest power of s down.
    pub fn from_tf(num: &[f64], den: &[f64]) -> Result<Self, String> {
        let den: Vec<f64> = den.iter().copied().skip_while(|v| *v == 0.0).collect();
        let mut num: Vec<f64> = num.iter().copied().skip_while(|v| *v == 0.0).collect();
        if den.is_empty() {
            return Err("the denominator can't be zero".into());
        }
        if num.len() > den.len() {
            return Err("the numerator's degree is higher than the denominator's: the system is not proper".into());
        }
        let n = den.len() - 1;
        let lead = den[0];
        let a: Vec<f64> = den[1..].iter().map(|v| v / lead).collect();
        // Pad the numerator to n+1 coefficients: b0 s^n + … + bn.
        let mut padded = vec![0.0; n + 1 - num.len()];
        padded.append(&mut num);
        let bs: Vec<f64> = padded.iter().map(|v| v / lead).collect();
        let d = bs[0];
        // y = d u + Σ_k (b_k - d a_k) x(n-k+1), for k = 1..n.
        let mut c = vec![0.0; n];
        for k in 1..=n {
            c[n - k] = bs[k] - d * a[k - 1];
        }
        Ok(Self { a, c, d })
    }

    pub fn order(&self) -> usize {
        self.a.len()
    }

    /// True when the output depends on the input at the same instant (equal degrees).
    pub fn feedthrough(&self) -> bool {
        self.d != 0.0
    }

    pub fn output(&self, x: &[f64], u: f64) -> f64 {
        self.c.iter().zip(x).map(|(c, x)| c * x).sum::<f64>() + self.d * u
    }

    pub fn derivative(&self, x: &[f64], u: f64, dx: &mut [f64]) {
        let n = self.order();
        if n == 0 {
            return;
        }
        dx[..n - 1].copy_from_slice(&x[1..n]);
        let mut last = u;
        for (k, ak) in self.a.iter().enumerate() {
            // a1 multiplies xn, an multiplies x1.
            last -= ak * x[n - 1 - k];
        }
        dx[n - 1] = last;
    }
}

/// The response of num/den to the input `u(t)` from rest, sampled every `dt` up to `t_end`.
pub fn response(num: &[f64], den: &[f64], u: impl Fn(f64) -> f64, t_end: f64, dt: f64) -> Result<(Vec<f64>, Vec<f64>), String> {
    let sys = Companion::from_tf(num, den)?;
    if dt.is_nan() || t_end.is_nan() || dt <= 0.0 || t_end <= 0.0 {
        return Err("the time step and the final time must be positive".into());
    }
    let steps = (t_end / dt).round() as usize;
    if steps > 2_000_000 {
        return Err("too many time steps: raise the step or shorten the time".into());
    }
    let n = sys.order();
    let mut x = vec![0.0; n];
    let (mut k1, mut k2, mut k3, mut k4, mut tmp) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let mut ts = Vec::with_capacity(steps + 1);
    let mut ys = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 * dt;
        ts.push(t);
        ys.push(sys.output(&x, u(t)));
        if i == steps {
            break;
        }
        sys.derivative(&x, u(t), &mut k1);
        for j in 0..n {
            tmp[j] = x[j] + 0.5 * dt * k1[j];
        }
        sys.derivative(&tmp, u(t + 0.5 * dt), &mut k2);
        for j in 0..n {
            tmp[j] = x[j] + 0.5 * dt * k2[j];
        }
        sys.derivative(&tmp, u(t + 0.5 * dt), &mut k3);
        for j in 0..n {
            tmp[j] = x[j] + dt * k3[j];
        }
        sys.derivative(&tmp, u(t + dt), &mut k4);
        for j in 0..n {
            x[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
        }
    }
    Ok((ts, ys))
}

/// A final time that shows the slowest pole settle: about five time constants, from the
/// denominator's roots (at least 1 s, at most 1000 s).
pub fn settle_time(den: &[f64]) -> f64 {
    let roots = crate::mlang::linalg::roots(den);
    let slowest = roots.iter().map(|(re, _)| -re).filter(|v| *v > 1e-9).fold(f64::INFINITY, f64::min);
    let osc = roots.iter().map(|(_, im)| im.abs()).fold(0.0, f64::max);
    let mut t = if slowest.is_finite() { 5.0 / slowest } else { 10.0 };
    if osc > 0.0 {
        t = t.max(4.0 * std::f64::consts::PI / osc);
    }
    t.clamp(1.0, 1000.0)
}

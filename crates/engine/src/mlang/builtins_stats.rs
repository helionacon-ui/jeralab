//! Statistics: descriptive measures, the usual distributions (density, cumulative, quantile),
//! tests of means and variances, regression; and linear programming.

use super::builtins::{arg_m, arg_s, m1, nm, rng_next};
use super::builtins_ctrl::new_figure;
use super::interp::{Interp, R, Series};
use super::linalg;
use super::value::{Fields, Matrix, Value};

pub const NAMES: &[&str] = &[
    "mode", "range", "iqr", "prctile", "quantile", "corrcoef", "cov", "randi", "binopdf", "binocdf", "poisspdf", "poisscdf", "normpdf", "normcdf",
    "norminv", "tpdf", "tcdf", "tinv", "chi2pdf", "chi2cdf", "chi2inv", "fcdf", "finv", "exppdf", "expcdf", "expinv", "unifpdf", "unifcdf", "ttest",
    "ttest2", "vartest", "vartest2", "chi2gof", "anova1", "fitlm", "regress", "boxplot", "linprog", "zscore", "skewness", "kurtosis", "erf", "erfc",
    "gamma", "gammaln", "beta",
];

// ----- special functions -----

pub fn ln_gamma(x: f64) -> f64 {
    // Lanczos approximation (g = 7, 9 terms).
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        // Reflection.
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin().abs()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let t = x + 7.5;
    let sum = G.iter().enumerate().skip(1).fold(G[0], |acc, (k, g)| acc + g / (x + k as f64));
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// The regularized lower incomplete gamma function P(a, x).
pub fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        let (mut term, mut sum, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..500 {
            n += 1.0;
            term *= x / n;
            sum += term;
            if term.abs() < sum.abs() * 1e-16 {
                break;
            }
        }
        (sum.ln() - x + a * x.ln() - ln_gamma(a)).exp().min(1.0)
    } else {
        // Continued fraction for Q(a, x) (modified Lentz).
        let tiny = 1e-300;
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / tiny;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..500 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < tiny {
                d = tiny;
            }
            c = b + an / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let delta = d * c;
            h *= delta;
            if (delta - 1.0).abs() < 1e-16 {
                break;
            }
        }
        1.0 - ((-x + a * x.ln() - ln_gamma(a)).exp() * h).min(1.0)
    }
}

/// The regularized incomplete beta function I_x(a, b).
pub fn beta_i(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let front = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    let cf = |x: f64, a: f64, b: f64| -> f64 {
        let tiny = 1e-300;
        let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
        let mut c = 1.0;
        let mut d = 1.0 - qab * x / qap;
        if d.abs() < tiny {
            d = tiny;
        }
        d = 1.0 / d;
        let mut h = d;
        for m in 1..400 {
            let m = m as f64;
            let aa = m * (b - m) * x / ((qam + 2.0 * m) * (a + 2.0 * m));
            d = 1.0 + aa * d;
            if d.abs() < tiny {
                d = tiny;
            }
            c = 1.0 + aa / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            h *= d * c;
            let aa = -(a + m) * (qab + m) * x / ((a + 2.0 * m) * (qap + 2.0 * m));
            d = 1.0 + aa * d;
            if d.abs() < tiny {
                d = tiny;
            }
            c = 1.0 + aa / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let delta = d * c;
            h *= delta;
            if (delta - 1.0).abs() < 1e-16 {
                break;
            }
        }
        h
    };
    if x < (a + 1.0) / (a + b + 2.0) { front * cf(x, a, b) / a } else { 1.0 - front * cf(1.0 - x, b, a) / b }
}

pub fn erf(x: f64) -> f64 {
    let p = gamma_p(0.5, x * x);
    if x >= 0.0 { p } else { -p }
}

pub fn norm_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}

pub fn t_cdf(t: f64, v: f64) -> f64 {
    let p = 0.5 * beta_i(v / (v + t * t), 0.5 * v, 0.5);
    if t > 0.0 { 1.0 - p } else { p }
}

pub fn chi2_cdf(x: f64, k: f64) -> f64 {
    gamma_p(0.5 * k, 0.5 * x.max(0.0))
}

pub fn f_cdf(x: f64, d1: f64, d2: f64) -> f64 {
    if x <= 0.0 { 0.0 } else { beta_i(d1 * x / (d1 * x + d2), 0.5 * d1, 0.5 * d2) }
}

/// The x at which an increasing `cdf` reaches `p`, by bisection.
fn quantile_of(cdf: impl Fn(f64) -> f64, p: f64, mut lo: f64, mut hi: f64) -> f64 {
    if !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return lo;
    }
    if p == 1.0 {
        return f64::INFINITY;
    }
    while cdf(hi) < p && hi < 1e12 {
        hi *= 2.0;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if cdf(mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

pub fn norm_inv(p: f64) -> f64 {
    if p <= 0.0 {
        return if p == 0.0 { f64::NEG_INFINITY } else { f64::NAN };
    }
    quantile_of(norm_cdf, p, -40.0, 40.0)
}

pub fn t_inv(p: f64, v: f64) -> f64 {
    if p < 0.5 { -quantile_of(|t| t_cdf(t, v), 1.0 - p, 0.0, 10.0) } else { quantile_of(|t| t_cdf(t, v), p, 0.0, 10.0) }
}

// ----- descriptive -----

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// The sample variance (divides by n − 1).
fn variance(x: &[f64]) -> f64 {
    let m = mean(x);
    x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (x.len() as f64 - 1.0)
}

fn sorted(x: &[f64]) -> Vec<f64> {
    let mut s: Vec<f64> = x.iter().copied().filter(|v| !v.is_nan()).collect();
    s.sort_by(|a, b| a.total_cmp(b));
    s
}

/// The p-th percentile, with the midpoint rule: the k-th sorted value is the 100(k − 0.5)/n-th.
fn percentile(s: &[f64], p: f64) -> f64 {
    let n = s.len();
    if n == 0 {
        return f64::NAN;
    }
    let pos = p / 100.0 * n as f64 + 0.5;
    if pos <= 1.0 {
        return s[0];
    }
    if pos >= n as f64 {
        return s[n - 1];
    }
    let k = pos.floor() as usize;
    s[k - 1] + (pos - k as f64) * (s[k] - s[k - 1])
}

/// A vector as one sample; a matrix as one sample per column.
fn samples(m: &Matrix) -> Vec<Vec<f64>> {
    if m.rows == 1 || m.cols == 1 { vec![m.data.clone()] } else { (0..m.cols).map(|j| (0..m.rows).map(|r| m.get(r, j)).collect()).collect() }
}

fn per_sample(m: &Matrix, f: impl Fn(&[f64]) -> f64) -> Value {
    Value::Num(Matrix::row(samples(m).iter().map(|s| f(s)).collect()))
}

fn each(args: &[Value], name: &str, f: impl Fn(f64) -> f64) -> R<Vec<Value>> {
    Ok(nm(arg_m(args, 0, name)?.map(f)))
}

fn opt(args: &[Value], k: usize, name: &str, default: f64) -> R<f64> {
    match args.get(k) {
        Some(Value::Num(m)) if m.is_empty() => Ok(default),
        Some(_) => arg_s(args, k, name),
        None => Ok(default),
    }
}

fn logical(b: bool) -> Value {
    Value::Num(Matrix::logical(1, 1, vec![f64::from(b)]))
}

fn stats_struct(pairs: &[(&str, f64)]) -> Value {
    let mut f = Fields::new();
    for (k, v) in pairs {
        f.insert((*k).to_string(), Value::scalar(*v));
    }
    Value::Struct(Box::new(f))
}

// ----- linear programming -----

/// Minimizes c·y over y ≥ 0 with M y = rhs (rhs ≥ 0), by the two-phase simplex method with
/// Bland's rule. Returns y, or which way it failed.
fn simplex(m: &[Vec<f64>], rhs: &[f64], cost: &[f64]) -> Result<Vec<f64>, &'static str> {
    let (rows, n) = (m.len(), cost.len());
    // Tableau columns: the n variables, one artificial per row, the right-hand side.
    let width = n + rows + 1;
    let mut t: Vec<Vec<f64>> = (0..rows)
        .map(|r| {
            let mut line = vec![0.0; width];
            line[..n].copy_from_slice(&m[r]);
            line[n + r] = 1.0;
            line[width - 1] = rhs[r];
            line
        })
        .collect();
    let mut basis: Vec<usize> = (n..n + rows).collect();
    let pivot = |t: &mut Vec<Vec<f64>>, basis: &mut Vec<usize>, r: usize, col: usize| {
        let p = t[r][col];
        for v in &mut t[r] {
            *v /= p;
        }
        let line = t[r].clone();
        for (k, other) in t.iter_mut().enumerate() {
            if k != r && other[col] != 0.0 {
                let f = other[col];
                for (v, l) in other.iter_mut().zip(&line) {
                    *v -= f * l;
                }
            }
        }
        basis[r] = col;
    };
    let run = |t: &mut Vec<Vec<f64>>, basis: &mut Vec<usize>, cost: &[f64], allowed: usize| -> Result<(), &'static str> {
        for _ in 0..20_000 {
            // Reduced costs; Bland: the first column that improves.
            let enter = (0..allowed).find(|&j| {
                let z: f64 = (0..rows).map(|r| cost[basis[r]] * t[r][j]).sum();
                cost[j] - z < -1e-9
            });
            let Some(col) = enter else { return Ok(()) };
            let mut leave: Option<(usize, f64)> = None;
            for r in 0..rows {
                if t[r][col] > 1e-9 {
                    let ratio = t[r][width - 1] / t[r][col];
                    if leave.is_none_or(|(lr, best)| ratio < best - 1e-12 || ((ratio - best).abs() <= 1e-12 && basis[r] < basis[lr])) {
                        leave = Some((r, ratio));
                    }
                }
            }
            let Some((r, _)) = leave else { return Err("unbounded") };
            pivot(t, basis, r, col);
        }
        Err("no convergence")
    };
    let mut phase1 = vec![0.0; n + rows];
    for c in &mut phase1[n..] {
        *c = 1.0;
    }
    run(&mut t, &mut basis, &phase1, n + rows)?;
    let infeasible: f64 = (0..rows).filter(|&r| basis[r] >= n).map(|r| t[r][width - 1]).sum();
    if infeasible > 1e-7 {
        return Err("infeasible");
    }
    // Artificials still in the basis at zero: swap them out where a variable can take the row.
    for r in 0..rows {
        if basis[r] >= n
            && let Some(col) = (0..n).find(|&j| t[r][j].abs() > 1e-9)
        {
            pivot(&mut t, &mut basis, r, col);
        }
    }
    let mut phase2 = vec![0.0; n + rows];
    phase2[..n].copy_from_slice(cost);
    run(&mut t, &mut basis, &phase2, n)?;
    let mut y = vec![0.0; n];
    for r in 0..rows {
        if basis[r] < n {
            y[basis[r]] = t[r][width - 1];
        }
    }
    Ok(y)
}

fn linprog(args: &[Value]) -> R<Vec<Value>> {
    let f = "linprog";
    let c = arg_m(args, 0, f)?.data;
    let n = c.len();
    let get = |k: usize| -> R<Matrix> {
        match args.get(k) {
            Some(Value::Num(m)) => Ok(m.clone()),
            None => Ok(Matrix::empty()),
            Some(_) => arg_m(args, k, f),
        }
    };
    let (a, b, aeq, beq, lb, ub) = (get(1)?, get(2)?, get(3)?, get(4)?, get(5)?, get(6)?);
    if (!a.is_empty() && (a.cols != n || a.rows != b.len())) || (!aeq.is_empty() && (aeq.cols != n || aeq.rows != beq.len())) {
        return Err("linprog: the sizes of f, A, b (and Aeq, beq) don't agree".into());
    }
    let lower = |j: usize| lb.data.get(j).copied().unwrap_or(f64::NEG_INFINITY);
    let upper = |j: usize| ub.data.get(j).copied().unwrap_or(f64::INFINITY);
    // x_j = lower_j + p_j with p_j ≥ 0, or p_j − q_j when x_j has no lower bound.
    let mut columns: Vec<(usize, f64)> = Vec::new();
    for j in 0..n {
        columns.push((j, 1.0));
        if lower(j) == f64::NEG_INFINITY {
            columns.push((j, -1.0));
        }
    }
    let shift = |j: usize| if lower(j).is_finite() { lower(j) } else { 0.0 };
    // Every row as (coefficients over x, kind, right-hand side): kind 0 is "≤", 1 is "=".
    let mut rows: Vec<(Vec<f64>, u8, f64)> = Vec::new();
    for (r, right) in b.data.iter().enumerate().take(a.rows) {
        rows.push(((0..n).map(|j| a.get(r, j)).collect(), 0, *right));
    }
    for (r, right) in beq.data.iter().enumerate().take(aeq.rows) {
        rows.push(((0..n).map(|j| aeq.get(r, j)).collect(), 1, *right));
    }
    for j in 0..n {
        if upper(j).is_finite() {
            let mut line = vec![0.0; n];
            line[j] = 1.0;
            rows.push((line, 0, upper(j)));
        }
    }
    let slacks = rows.iter().filter(|r| r.1 == 0).count();
    let total = columns.len() + slacks;
    let (mut m, mut rhs) = (Vec::new(), Vec::new());
    let mut slack = 0;
    for (coef, kind, right) in &rows {
        let mut line = vec![0.0; total];
        for (k, (j, sign)) in columns.iter().enumerate() {
            line[k] = coef[*j] * sign;
        }
        let mut right = right - (0..n).map(|j| coef[j] * shift(j)).sum::<f64>();
        if *kind == 0 {
            line[columns.len() + slack] = 1.0;
            slack += 1;
        }
        if right < 0.0 {
            right = -right;
            for v in &mut line {
                *v = -*v;
            }
        }
        m.push(line);
        rhs.push(right);
    }
    let mut cost = vec![0.0; total];
    for (k, (j, sign)) in columns.iter().enumerate() {
        cost[k] = c[*j] * sign;
    }
    match simplex(&m, &rhs, &cost) {
        Ok(y) => {
            let mut x: Vec<f64> = (0..n).map(shift).collect();
            for (k, (j, sign)) in columns.iter().enumerate() {
                x[*j] += sign * y[k];
            }
            let fval: f64 = x.iter().zip(&c).map(|(a, b)| a * b).sum();
            let mut xm = Matrix::filled(n, 1, 0.0);
            xm.data = x.iter().map(|v| if v.abs() < 1e-12 { 0.0 } else { *v }).collect();
            Ok(vec![Value::Num(xm), Value::scalar(fval), Value::scalar(1.0)])
        }
        Err("infeasible") => Err("linprog: no point satisfies the constraints".into()),
        Err("unbounded") => Err("linprog: the problem is unbounded".into()),
        Err(e) => Err(format!("linprog: {e}")),
    }
}

// ----- the functions -----

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    NAMES.contains(&name).then(|| inner(it, name, args, nout))
}

fn inner(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    match name {
        "erf" => each(args, f, erf),
        "erfc" => each(args, f, |x| 1.0 - erf(x)),
        "gammaln" => each(args, f, ln_gamma),
        "gamma" => {
            each(args, f, |x| if x > 0.0 && x.fract() == 0.0 && x < 171.0 { (1..x as u64).map(|k| k as f64).product() } else { ln_gamma(x).exp() })
        }
        "beta" => {
            let (a, b) = (arg_s(args, 0, f)?, arg_s(args, 1, f)?);
            Ok(m1((ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b)).exp()))
        }
        "mode" => Ok(vec![per_sample(&arg_m(args, 0, f)?, |x| {
            let s = sorted(x);
            let (mut best, mut count, mut k) = (f64::NAN, 0, 0);
            while k < s.len() {
                let run = s[k..].iter().take_while(|v| **v == s[k]).count();
                if run > count {
                    (best, count) = (s[k], run);
                }
                k += run;
            }
            best
        })]),
        "range" => Ok(vec![per_sample(&arg_m(args, 0, f)?, |x| {
            let s = sorted(x);
            s.last().copied().unwrap_or(f64::NAN) - s.first().copied().unwrap_or(f64::NAN)
        })]),
        "iqr" => Ok(vec![per_sample(&arg_m(args, 0, f)?, |x| {
            let s = sorted(x);
            percentile(&s, 75.0) - percentile(&s, 25.0)
        })]),
        "skewness" | "kurtosis" => Ok(vec![per_sample(&arg_m(args, 0, f)?, |x| {
            let (m, n) = (mean(x), x.len() as f64);
            let moment = |k: i32| x.iter().map(|v| (v - m).powi(k)).sum::<f64>() / n;
            if name == "skewness" { moment(3) / moment(2).powf(1.5) } else { moment(4) / moment(2).powi(2) }
        })]),
        "zscore" => {
            let x = arg_m(args, 0, f)?;
            let (m, s) = (mean(&x.data), variance(&x.data).sqrt());
            Ok(nm(x.map(|v| (v - m) / s)))
        }
        "prctile" | "quantile" => {
            let x = arg_m(args, 0, f)?;
            let p = arg_m(args, 1, f)?;
            let scale = if name == "quantile" { 100.0 } else { 1.0 };
            let all = samples(&x);
            if all.len() == 1 {
                let s = sorted(&all[0]);
                return Ok(nm(p.map(|q| percentile(&s, q * scale))));
            }
            let mut out = Matrix::filled(p.len(), all.len(), 0.0);
            for (j, col) in all.iter().enumerate() {
                let s = sorted(col);
                for (r, q) in p.data.iter().enumerate() {
                    out.set(r, j, percentile(&s, q * scale));
                }
            }
            Ok(nm(out))
        }
        "corrcoef" | "cov" => {
            let x = arg_m(args, 0, f)?;
            let cols: Vec<Vec<f64>> = match args.get(1) {
                Some(_) => vec![x.data.clone(), arg_m(args, 1, f)?.data],
                None if x.rows == 1 || x.cols == 1 => vec![x.data.clone()],
                None => samples(&x),
            };
            if cols.iter().any(|c| c.len() != cols[0].len()) || cols[0].len() < 2 {
                return Err(format!("{f}: the samples need the same length, 2 or more"));
            }
            let n = cols[0].len() as f64;
            let means: Vec<f64> = cols.iter().map(|c| mean(c)).collect();
            let cov = |a: usize, b: usize| cols[a].iter().zip(&cols[b]).map(|(u, v)| (u - means[a]) * (v - means[b])).sum::<f64>() / (n - 1.0);
            let k = cols.len();
            let mut out = Matrix::filled(k, k, 0.0);
            for a in 0..k {
                for b in 0..k {
                    out.set(a, b, if name == "cov" { cov(a, b) } else { cov(a, b) / (cov(a, a) * cov(b, b)).sqrt() });
                }
            }
            Ok(nm(out))
        }
        "randi" => {
            let lim = arg_m(args, 0, f)?;
            let (lo, hi) =
                if lim.len() >= 2 { (lim.data[0], lim.data[1]) } else { (1.0, lim.data.first().copied().ok_or("randi: give the largest value")?) };
            let r = if args.len() > 1 { arg_s(args, 1, f)? as usize } else { 1 };
            let c = if args.len() > 2 { arg_s(args, 2, f)? as usize } else { r };
            if hi < lo || r.saturating_mul(c) > 10_000_000 {
                return Err("randi: bad limits or size".into());
            }
            let mut m = Matrix::filled(r, c, 0.0);
            for v in &mut m.data {
                *v = lo + (rng_next(it) * (hi - lo + 1.0)).floor();
            }
            Ok(nm(m))
        }
        "binopdf" | "binocdf" => {
            let (n, p) = (arg_s(args, 1, f)?, arg_s(args, 2, f)?);
            let pdf = move |k: f64| {
                if k < 0.0 || k > n || k.fract() != 0.0 {
                    0.0
                } else if p <= 0.0 || p >= 1.0 {
                    f64::from((p <= 0.0 && k == 0.0) || (p >= 1.0 && k == n))
                } else {
                    (ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0) + k * p.ln() + (n - k) * (1.0 - p).ln()).exp()
                }
            };
            each(
                args,
                f,
                |k| if name == "binopdf" { pdf(k) } else { (0..=k.floor().clamp(-1.0, n) as i64).map(|j| pdf(j as f64)).sum::<f64>().min(1.0) },
            )
        }
        "poisspdf" | "poisscdf" => {
            let lambda = arg_s(args, 1, f)?;
            let pdf = move |k: f64| if k < 0.0 || k.fract() != 0.0 { 0.0 } else { (k * lambda.ln() - lambda - ln_gamma(k + 1.0)).exp() };
            each(args, f, |k| if name == "poisspdf" { pdf(k) } else { (0..=k.floor().max(-1.0) as i64).map(|j| pdf(j as f64)).sum::<f64>().min(1.0) })
        }
        "normpdf" | "normcdf" | "norminv" => {
            let (mu, sigma) = (opt(args, 1, f, 0.0)?, opt(args, 2, f, 1.0)?);
            each(args, f, |x| match name {
                "normpdf" => (-0.5 * ((x - mu) / sigma).powi(2)).exp() / (sigma * (2.0 * std::f64::consts::PI).sqrt()),
                "normcdf" => norm_cdf((x - mu) / sigma),
                _ => mu + sigma * norm_inv(x),
            })
        }
        "tpdf" | "tcdf" | "tinv" => {
            let v = arg_s(args, 1, f)?;
            each(args, f, |x| match name {
                "tpdf" => {
                    (ln_gamma(0.5 * (v + 1.0)) - ln_gamma(0.5 * v)).exp() / (v * std::f64::consts::PI).sqrt()
                        * (1.0 + x * x / v).powf(-0.5 * (v + 1.0))
                }
                "tcdf" => t_cdf(x, v),
                _ => t_inv(x, v),
            })
        }
        "chi2pdf" | "chi2cdf" | "chi2inv" => {
            let k = arg_s(args, 1, f)?;
            each(args, f, |x| match name {
                "chi2pdf" if x <= 0.0 => 0.0,
                "chi2pdf" => ((0.5 * k - 1.0) * x.ln() - 0.5 * x - 0.5 * k * 2f64.ln() - ln_gamma(0.5 * k)).exp(),
                "chi2cdf" => chi2_cdf(x, k),
                _ => quantile_of(|t| chi2_cdf(t, k), x, 0.0, k + 10.0),
            })
        }
        "fcdf" | "finv" => {
            let (d1, d2) = (arg_s(args, 1, f)?, arg_s(args, 2, f)?);
            each(args, f, |x| if name == "fcdf" { f_cdf(x, d1, d2) } else { quantile_of(|t| f_cdf(t, d1, d2), x, 0.0, 10.0) })
        }
        "exppdf" | "expcdf" | "expinv" => {
            let mu = opt(args, 1, f, 1.0)?;
            each(args, f, |x| match name {
                "exppdf" => {
                    if x < 0.0 {
                        0.0
                    } else {
                        (-x / mu).exp() / mu
                    }
                }
                "expcdf" => 1.0 - (-x.max(0.0) / mu).exp(),
                _ => -mu * (1.0 - x).ln(),
            })
        }
        "unifpdf" | "unifcdf" => {
            let (a, b) = (opt(args, 1, f, 0.0)?, opt(args, 2, f, 1.0)?);
            each(args, f, |x| if name == "unifpdf" { f64::from(x >= a && x <= b) / (b - a) } else { ((x - a) / (b - a)).clamp(0.0, 1.0) })
        }
        "ttest" => {
            let x = arg_m(args, 0, f)?.data;
            let m0 = opt(args, 1, f, 0.0)?;
            let n = x.len() as f64;
            if n < 2.0 {
                return Err("ttest: needs 2 or more values".into());
            }
            let (m, s) = (mean(&x), variance(&x).sqrt());
            let t = (m - m0) / (s / n.sqrt());
            let p = 2.0 * (1.0 - t_cdf(t.abs(), n - 1.0));
            let half = t_inv(0.975, n - 1.0) * s / n.sqrt();
            let mut ci = Matrix::filled(2, 1, 0.0);
            ci.data = vec![m - half, m + half];
            Ok(vec![logical(p < 0.05), Value::scalar(p), Value::Num(ci), stats_struct(&[("tstat", t), ("df", n - 1.0), ("sd", s)])])
        }
        "ttest2" => {
            let (x, y) = (arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data);
            let (n1, n2) = (x.len() as f64, y.len() as f64);
            if n1 < 2.0 || n2 < 2.0 {
                return Err("ttest2: each sample needs 2 or more values".into());
            }
            let df = n1 + n2 - 2.0;
            let sp = (((n1 - 1.0) * variance(&x) + (n2 - 1.0) * variance(&y)) / df).sqrt();
            let se = sp * (1.0 / n1 + 1.0 / n2).sqrt();
            let d = mean(&x) - mean(&y);
            let t = d / se;
            let p = 2.0 * (1.0 - t_cdf(t.abs(), df));
            let half = t_inv(0.975, df) * se;
            let mut ci = Matrix::filled(2, 1, 0.0);
            ci.data = vec![d - half, d + half];
            Ok(vec![logical(p < 0.05), Value::scalar(p), Value::Num(ci), stats_struct(&[("tstat", t), ("df", df), ("sd", sp)])])
        }
        "vartest" => {
            let x = arg_m(args, 0, f)?.data;
            let v0 = arg_s(args, 1, f)?;
            let df = x.len() as f64 - 1.0;
            let chi = df * variance(&x) / v0;
            let cdf = chi2_cdf(chi, df);
            let p = 2.0 * cdf.min(1.0 - cdf);
            Ok(vec![logical(p < 0.05), Value::scalar(p), nm(Matrix::empty()).remove(0), stats_struct(&[("chisqstat", chi), ("df", df)])])
        }
        "vartest2" => {
            let (x, y) = (arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data);
            let (d1, d2) = (x.len() as f64 - 1.0, y.len() as f64 - 1.0);
            let fs = variance(&x) / variance(&y);
            let cdf = f_cdf(fs, d1, d2);
            let p = 2.0 * cdf.min(1.0 - cdf);
            Ok(vec![logical(p < 0.05), Value::scalar(p), nm(Matrix::empty()).remove(0), stats_struct(&[("fstat", fs), ("df1", d1), ("df2", d2)])])
        }
        "chi2gof" => {
            // Against a normal distribution with the sample's mean and deviation, in 10 bins,
            // joining bins at the ends until each expects 5 or more.
            let x = arg_m(args, 0, f)?.data;
            let n = x.len() as f64;
            let s = sorted(&x);
            if s.len() < 10 {
                return Err("chi2gof: needs 10 or more values".into());
            }
            let (m, sd) = (mean(&x), variance(&x).sqrt());
            let (lo, hi) = (s[0], s[s.len() - 1]);
            let bins = 10;
            let width = (hi - lo) / bins as f64;
            let mut observed = vec![0.0; bins];
            for v in &s {
                observed[(((v - lo) / width) as usize).min(bins - 1)] += 1.0;
            }
            let edge = |k: usize| {
                if k == 0 {
                    f64::NEG_INFINITY
                } else if k == bins {
                    f64::INFINITY
                } else {
                    lo + k as f64 * width
                }
            };
            let cdf = |e: f64| if e.is_infinite() { f64::from(e > 0.0) } else { norm_cdf((e - m) / sd) };
            let mut expected: Vec<f64> = (0..bins).map(|k| n * (cdf(edge(k + 1)) - cdf(edge(k)))).collect();
            while expected.len() > 2 && expected[0] < 5.0 {
                expected[1] += expected[0];
                observed[1] += observed[0];
                expected.remove(0);
                observed.remove(0);
            }
            while expected.len() > 2 && expected[expected.len() - 1] < 5.0 {
                let k = expected.len() - 1;
                expected[k - 1] += expected[k];
                observed[k - 1] += observed[k];
                expected.pop();
                observed.pop();
            }
            let stat: f64 = observed.iter().zip(&expected).map(|(o, e)| (o - e) * (o - e) / e).sum();
            let df = expected.len() as f64 - 3.0;
            if df < 1.0 {
                return Err("chi2gof: too few bins are left to test; more data is needed".into());
            }
            let p = 1.0 - chi2_cdf(stat, df);
            Ok(vec![logical(p < 0.05), Value::scalar(p), stats_struct(&[("chi2stat", stat), ("df", df)])])
        }
        "anova1" => {
            let groups = samples(&arg_m(args, 0, f)?);
            let k = groups.len() as f64;
            let n: f64 = groups.iter().map(|g| g.len() as f64).sum();
            if k < 2.0 || n <= k {
                return Err("anova1: give a matrix with one group per column".into());
            }
            let grand = groups.iter().flatten().sum::<f64>() / n;
            let ssb: f64 = groups.iter().map(|g| g.len() as f64 * (mean(g) - grand).powi(2)).sum();
            let ssw: f64 = groups.iter().map(|g| g.iter().map(|v| (v - mean(g)).powi(2)).sum::<f64>()).sum();
            let (msb, msw) = (ssb / (k - 1.0), ssw / (n - k));
            let fs = msb / msw;
            let p = 1.0 - f_cdf(fs, k - 1.0, n - k);
            it.out.push_str(&format!(
                "ANOVA Table\nSource        SS       df        MS         F     Prob>F\nColumns {ssb:>9.4} {:>6} {msb:>10.4} {fs:>9.4} {p:>9.4}\nError   {ssw:>9.4} {:>6} {msw:>10.4}\nTotal   {:>9.4} {:>6}\n",
                k - 1.0,
                n - k,
                ssb + ssw,
                n - 1.0
            ));
            Ok(m1(p))
        }
        "fitlm" | "regress" => {
            // y = b0 + b1·x1 + … by least squares (regress takes y first and X with its own column of ones).
            let (xm, y) = if name == "fitlm" { (arg_m(args, 0, f)?, arg_m(args, 1, f)?.data) } else { (arg_m(args, 1, f)?, arg_m(args, 0, f)?.data) };
            let xm = if xm.rows == 1 && xm.cols == y.len() { xm.transpose() } else { xm };
            let n = y.len();
            if xm.rows != n {
                return Err(format!("{f}: x and y need the same number of rows"));
            }
            let extra = usize::from(name == "fitlm");
            let p = xm.cols + extra;
            if n <= p {
                return Err(format!("{f}: more observations than coefficients are needed"));
            }
            let mut design = Matrix::filled(n, p, 1.0);
            for r in 0..n {
                for j in 0..xm.cols {
                    design.set(r, j + extra, xm.get(r, j));
                }
            }
            let dt = design.transpose();
            let xtx_inv = linalg::inverse(&linalg::mul(&dt, &design)?).map_err(|_| format!("{f}: the columns of x are dependent"))?;
            let mut ym = Matrix::filled(n, 1, 0.0);
            ym.data = y.clone();
            let beta = linalg::mul(&xtx_inv, &linalg::mul(&dt, &ym)?)?;
            if name == "regress" {
                return Ok(nm(beta));
            }
            let fitted = linalg::mul(&design, &beta)?;
            let sse: f64 = y.iter().zip(&fitted.data).map(|(a, b)| (a - b) * (a - b)).sum();
            let sst: f64 = y.iter().map(|v| (v - mean(&y)).powi(2)).sum();
            let df = (n - p) as f64;
            let mse = sse / df;
            let mut table = Matrix::filled(p, 4, 0.0);
            for (j, estimate) in beta.data.iter().enumerate().take(p) {
                let se = (mse * xtx_inv.get(j, j)).sqrt();
                let t = estimate / se;
                table.set(j, 0, *estimate);
                table.set(j, 1, se);
                table.set(j, 2, t);
                table.set(j, 3, 2.0 * (1.0 - t_cdf(t.abs(), df)));
            }
            if nout == 0 {
                it.out.push_str(
                    "Linear regression model:  y ~ 1 + x\n\nEstimated Coefficients:\n                 Estimate          SE       tStat      pValue\n",
                );
                for j in 0..p {
                    let label = if j == 0 { "(Intercept)".to_string() } else { format!("x{j}") };
                    it.out.push_str(&format!(
                        "  {label:<12} {:>10.5} {:>11.5} {:>11.4} {:>11.4e}\n",
                        table.get(j, 0),
                        table.get(j, 1),
                        table.get(j, 2),
                        table.get(j, 3)
                    ));
                }
                it.out.push_str(&format!(
                    "\nNumber of observations: {n}, Error degrees of freedom: {df}\nRoot Mean Squared Error: {:.4}\nR-squared: {:.4}\n",
                    mse.sqrt(),
                    1.0 - sse / sst
                ));
                return Ok(Vec::new());
            }
            let mut out = Fields::new();
            out.insert("Coefficients".into(), Value::Num(table));
            out.insert("Rsquared".into(), Value::scalar(1.0 - sse / sst));
            out.insert("RMSE".into(), Value::scalar(mse.sqrt()));
            out.insert("NumObservations".into(), Value::scalar(n as f64));
            out.insert("DFE".into(), Value::scalar(df));
            Ok(vec![Value::Struct(Box::new(out))])
        }
        "boxplot" => {
            let groups = samples(&arg_m(args, 0, f)?);
            let ax = new_figure(it).axes_mut();
            let blue = Some([0x1f, 0x4f, 0xd1]);
            let mut push = |x: Vec<f64>, y: Vec<f64>, rgb: Option<[u8; 3]>, marker: bool| {
                let mut s = Series::line(x, y);
                s.rgb = rgb;
                if marker {
                    s.line = false;
                    s.marker = Some('+');
                }
                ax.series.push(s);
            };
            for (k, g) in groups.iter().enumerate() {
                let s = sorted(g);
                if s.is_empty() {
                    continue;
                }
                let (q1, q2, q3) = (percentile(&s, 25.0), percentile(&s, 50.0), percentile(&s, 75.0));
                let reach = 1.5 * (q3 - q1);
                let low = s.iter().copied().find(|v| *v >= q1 - reach).unwrap_or(q1);
                let high = s.iter().rev().copied().find(|v| *v <= q3 + reach).unwrap_or(q3);
                let c = k as f64 + 1.0;
                let (l, r) = (c - 0.25, c + 0.25);
                push(vec![l, r, r, l, l], vec![q1, q1, q3, q3, q1], blue, false);
                push(vec![l, r], vec![q2, q2], Some([0xd6, 0x2e, 0x2e]), false);
                push(vec![c, c], vec![q3, high], None.or(Some([0x30, 0x30, 0x30])), false);
                push(vec![c, c], vec![q1, low], Some([0x30, 0x30, 0x30]), false);
                push(vec![c - 0.12, c + 0.12], vec![high, high], Some([0x30, 0x30, 0x30]), false);
                push(vec![c - 0.12, c + 0.12], vec![low, low], Some([0x30, 0x30, 0x30]), false);
                let out: Vec<f64> = s.iter().copied().filter(|v| *v < low || *v > high).collect();
                if !out.is_empty() {
                    push(vec![c; out.len()], out, Some([0xd6, 0x2e, 0x2e]), true);
                }
            }
            ax.xlim = Some((0.4, groups.len() as f64 + 0.6));
            ax.grid = true;
            Ok(Vec::new())
        }
        "linprog" => linprog(args),
        _ => Err(format!("'{name}' is not defined")),
    }
}

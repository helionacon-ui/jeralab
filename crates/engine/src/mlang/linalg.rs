//! Dense linear algebra for the script language: Gauss–Jordan elimination with partial pivoting.

use super::value::Matrix;

type R<T> = Result<T, String>;

pub fn inverse(a: &Matrix) -> R<Matrix> {
    if a.rows != a.cols {
        return Err(format!("inverse: the matrix must be square, not {}x{}", a.rows, a.cols));
    }
    let n = a.rows;
    let mut m = a.clone();
    let mut inv = Matrix::identity(n);
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| m.get(i, col).abs().total_cmp(&m.get(j, col).abs())).unwrap_or(col);
        if m.get(pivot, col).abs() < 1e-14 {
            return Err("matrix is singular to machine precision".into());
        }
        swap_rows(&mut m, col, pivot);
        swap_rows(&mut inv, col, pivot);
        let p = m.get(col, col);
        for c in 0..n {
            m.set(col, c, m.get(col, c) / p);
            inv.set(col, c, inv.get(col, c) / p);
        }
        for r in 0..n {
            if r != col {
                let f = m.get(r, col);
                if f != 0.0 {
                    for c in 0..n {
                        m.set(r, c, m.get(r, c) - f * m.get(col, c));
                        inv.set(r, c, inv.get(r, c) - f * inv.get(col, c));
                    }
                }
            }
        }
    }
    Ok(inv)
}

pub fn det(a: &Matrix) -> R<f64> {
    if a.rows != a.cols {
        return Err(format!("det: the matrix must be square, not {}x{}", a.rows, a.cols));
    }
    let n = a.rows;
    let mut m = a.clone();
    let mut d = 1.0;
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| m.get(i, col).abs().total_cmp(&m.get(j, col).abs())).unwrap_or(col);
        if m.get(pivot, col) == 0.0 {
            return Ok(0.0);
        }
        if pivot != col {
            swap_rows(&mut m, col, pivot);
            d = -d;
        }
        let p = m.get(col, col);
        d *= p;
        for r in col + 1..n {
            let f = m.get(r, col) / p;
            for c in col..n {
                m.set(r, c, m.get(r, c) - f * m.get(col, c));
            }
        }
    }
    Ok(d)
}

fn swap_rows(m: &mut Matrix, a: usize, b: usize) {
    if a == b {
        return;
    }
    for c in 0..m.cols {
        let t = m.get(a, c);
        m.set(a, c, m.get(b, c));
        m.set(b, c, t);
    }
}

/// Roots of a polynomial (highest power first), as the eigenvalues of its companion matrix,
/// found with the Durand–Kerner iteration. Returns (real, imaginary) pairs.
pub fn roots(p: &[f64]) -> Vec<(f64, f64)> {
    let mut p: Vec<f64> = p.iter().copied().skip_while(|v| *v == 0.0).collect();
    let mut zeros_at_origin = 0;
    while p.len() > 1 && p.last() == Some(&0.0) {
        p.pop();
        zeros_at_origin += 1;
    }
    let n = p.len().saturating_sub(1);
    let mut out = Vec::new();
    if n > 0 {
        let lead = p[0];
        let c: Vec<f64> = p.iter().map(|v| v / lead).collect();
        let eval = |z: (f64, f64)| -> (f64, f64) {
            let mut acc = (0.0, 0.0);
            for &k in &c {
                acc = (acc.0 * z.0 - acc.1 * z.1 + k, acc.0 * z.1 + acc.1 * z.0);
            }
            acc
        };
        let mut zs: Vec<(f64, f64)> = (0..n)
            .map(|k| {
                let ang = 0.4 + 2.0 * std::f64::consts::PI * k as f64 / n as f64;
                let r = 1.0 + c.iter().skip(1).map(|v| v.abs()).fold(0.0, f64::max);
                (r * ang.cos(), r * ang.sin())
            })
            .collect();
        for _ in 0..500 {
            let mut moved = 0.0f64;
            for i in 0..n {
                let num = eval(zs[i]);
                let mut den = (1.0, 0.0);
                for j in 0..n {
                    if i != j {
                        let d = (zs[i].0 - zs[j].0, zs[i].1 - zs[j].1);
                        den = (den.0 * d.0 - den.1 * d.1, den.0 * d.1 + den.1 * d.0);
                    }
                }
                let mag = den.0 * den.0 + den.1 * den.1;
                if mag == 0.0 {
                    continue;
                }
                let q = ((num.0 * den.0 + num.1 * den.1) / mag, (num.1 * den.0 - num.0 * den.1) / mag);
                zs[i] = (zs[i].0 - q.0, zs[i].1 - q.1);
                moved = moved.max(q.0.abs() + q.1.abs());
            }
            if moved < 1e-14 {
                break;
            }
        }
        for z in &mut zs {
            if z.1.abs() < 1e-9 * (1.0 + z.0.abs()) {
                z.1 = 0.0;
            }
        }
        out = zs;
    }
    out.extend(std::iter::repeat_n((0.0, 0.0), zeros_at_origin));
    out
}

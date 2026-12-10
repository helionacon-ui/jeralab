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

// ---------------------------------------------------------------------------------------------
// Helpers for real matrices, and the matrix functions control design needs.

use super::complex::{C, CMatrix, c};

pub fn mul(a: &Matrix, b: &Matrix) -> R<Matrix> {
    super::interp::matmul(a, b)
}

pub fn add(a: &Matrix, b: &Matrix, k: f64) -> Matrix {
    // a + k b, same sizes.
    Matrix::new(a.rows, a.cols, a.data.iter().zip(&b.data).map(|(x, y)| x + k * y).collect())
}

pub fn scale(a: &Matrix, k: f64) -> Matrix {
    a.map(|v| v * k)
}

pub fn norm1(a: &Matrix) -> f64 {
    (0..a.cols).map(|c| (0..a.rows).map(|r| a.get(r, c).abs()).sum::<f64>()).fold(0.0, f64::max)
}

/// Solves A X = B (A square) by Gaussian elimination with partial pivoting.
pub fn solve(a: &Matrix, b: &Matrix) -> R<Matrix> {
    let x = super::complex::solve(&CMatrix::from_real(a), &CMatrix::from_real(b))?;
    Ok(x.re())
}

/// Blocks [[a, b], [c, d]] put together (sizes must agree).
pub fn blocks(a: &Matrix, b: &Matrix, cm: &Matrix, d: &Matrix) -> Matrix {
    let (r1, c1) = (a.rows, a.cols);
    let rows = r1 + cm.rows;
    let cols = c1 + b.cols;
    let mut out = Matrix::filled(rows, cols, 0.0);
    for r in 0..rows {
        for col in 0..cols {
            let v = match (r < r1, col < c1) {
                (true, true) => a.get(r, col),
                (true, false) => b.get(r, col - c1),
                (false, true) => cm.get(r - r1, col),
                (false, false) => d.get(r - r1, col - c1),
            };
            out.set(r, col, v);
        }
    }
    out
}

pub fn sub_block(a: &Matrix, r0: usize, c0: usize, rows: usize, cols: usize) -> Matrix {
    let mut out = Matrix::filled(rows, cols, 0.0);
    for r in 0..rows {
        for col in 0..cols {
            out.set(r, col, a.get(r0 + r, c0 + col));
        }
    }
    out
}

/// The matrix exponential: scaling and squaring with a degree-6 Padé approximant
/// (Golub & Van Loan, *Matrix Computations*, algorithm 11.3.1).
pub fn expm(a: &Matrix) -> R<Matrix> {
    if a.rows != a.cols {
        return Err("expm: the matrix must be square".into());
    }
    let n = a.rows;
    if n == 0 {
        return Ok(a.clone());
    }
    let norm = norm1(a);
    let j = if norm > 0.5 { (norm / 0.5).log2().ceil().max(0.0) as i32 } else { 0 };
    let a = scale(a, 0.5f64.powi(j));
    let q = 6;
    let mut cc = 1.0;
    let mut x = Matrix::identity(n);
    let mut nn = Matrix::identity(n);
    let mut dd = Matrix::identity(n);
    for k in 1..=q {
        cc = cc * (q - k + 1) as f64 / (k * (2 * q - k + 1)) as f64;
        x = mul(&a, &x)?;
        nn = add(&nn, &x, cc);
        dd = add(&dd, &x, if k % 2 == 0 { cc } else { -cc });
    }
    let mut f = solve(&dd, &nn)?;
    for _ in 0..j {
        f = mul(&f, &f)?;
    }
    Ok(f)
}

/// The principal square root, by the Denman–Beavers iteration.
pub fn sqrtm(a: &Matrix) -> R<Matrix> {
    let mut y = a.clone();
    let mut z = Matrix::identity(a.rows);
    for _ in 0..100 {
        let yi = inverse(&y)?;
        let zi = inverse(&z)?;
        let y2 = scale(&add(&y, &zi, 1.0), 0.5);
        let z2 = scale(&add(&z, &yi, 1.0), 0.5);
        let diff = norm1(&add(&y2, &y, -1.0));
        y = y2;
        z = z2;
        if diff <= 1e-14 * norm1(&y).max(1e-300) {
            break;
        }
    }
    Ok(y)
}

/// The principal logarithm, by inverse scaling and squaring: square roots until the matrix is
/// near I, then log(I+E) = 2·atanh(E (2I+E)⁻¹) as a series.
pub fn logm(a: &Matrix) -> R<Matrix> {
    let n = a.rows;
    let id = Matrix::identity(n);
    let mut x = a.clone();
    let mut k = 0;
    while norm1(&add(&x, &id, -1.0)) > 0.25 {
        x = sqrtm(&x)?;
        k += 1;
        if k > 60 {
            return Err("logm: the matrix has no real logarithm (a negative eigenvalue?)".into());
        }
    }
    let e = add(&x, &id, -1.0);
    let y = mul(&e, &inverse(&add(&scale(&id, 2.0), &e, 1.0))?)?;
    let y2 = mul(&y, &y)?;
    let mut term = y.clone();
    let mut sum = y.clone();
    for j in 1..60 {
        term = mul(&term, &y2)?;
        let t = scale(&term, 1.0 / (2 * j + 1) as f64);
        sum = add(&sum, &t, 1.0);
        if norm1(&t) < 1e-17 {
            break;
        }
    }
    Ok(scale(&sum, 2.0 * 2f64.powi(k)))
}

/// Reduces to upper Hessenberg form with Householder reflections (similarity, same eigenvalues).
fn hessenberg(a: &Matrix) -> Matrix {
    let n = a.rows;
    let mut h = a.clone();
    for k in 0..n.saturating_sub(2) {
        let alpha: f64 = (k + 1..n).map(|i| h.get(i, k).powi(2)).sum::<f64>().sqrt();
        if alpha < 1e-300 {
            continue;
        }
        let x0 = h.get(k + 1, k);
        let alpha = if x0 > 0.0 { -alpha } else { alpha };
        let mut v = vec![0.0; n];
        v[k + 1] = x0 - alpha;
        for (i, vi) in v.iter_mut().enumerate().skip(k + 2) {
            *vi = h.get(i, k);
        }
        let vn: f64 = v.iter().map(|x| x * x).sum();
        if vn < 1e-300 {
            continue;
        }
        // H = (I - 2vvᵀ/vᵀv) H (I - 2vvᵀ/vᵀv)
        for col in 0..n {
            let d: f64 = (k + 1..n).map(|i| v[i] * h.get(i, col)).sum::<f64>() * 2.0 / vn;
            for (i, vi) in v.iter().enumerate().skip(k + 1) {
                h.set(i, col, h.get(i, col) - d * vi);
            }
        }
        for r in 0..n {
            let d: f64 = (k + 1..n).map(|j| h.get(r, j) * v[j]).sum::<f64>() * 2.0 / vn;
            for (j, vj) in v.iter().enumerate().skip(k + 1) {
                h.set(r, j, h.get(r, j) - d * vj);
            }
        }
    }
    h
}

/// The characteristic polynomial det(sI - A), highest power first.
pub fn charpoly(a: &Matrix) -> R<Vec<f64>> {
    if a.rows != a.cols {
        return Err("poly: the matrix must be square".into());
    }
    let n = a.rows;
    let h = hessenberg(a);
    // p_k(s) = det(sI - H[0..k, 0..k]), by expansion along the last column of a Hessenberg matrix.
    let mut ps: Vec<Vec<f64>> = vec![vec![1.0]];
    for k in 1..=n {
        // (s - h_kk) p_{k-1}
        let prev = &ps[k - 1];
        let mut pk = vec![0.0; prev.len() + 1];
        for (i, &v) in prev.iter().enumerate() {
            pk[i] += v;
            pk[i + 1] -= h.get(k - 1, k - 1) * v;
        }
        let mut prod = 1.0;
        for i in (1..k).rev() {
            prod *= h.get(i, i - 1);
            let coeff = h.get(i - 1, k - 1) * prod;
            let pi = &ps[i - 1];
            // subtract coeff * p_{i-1}, aligned at the low end
            let off = pk.len() - pi.len();
            for (j, &v) in pi.iter().enumerate() {
                pk[off + j] -= coeff * v;
            }
        }
        ps.push(pk);
    }
    Ok(ps.pop().unwrap_or_else(|| vec![1.0]))
}

/// Roots of a real polynomial as complex numbers, polished with Newton's method.
pub fn roots_c(p: &[f64]) -> Vec<C> {
    let raw = roots(p);
    let trimmed: Vec<f64> = p.iter().copied().skip_while(|v| *v == 0.0).collect();
    raw.into_iter()
        .map(|(re, im)| {
            let mut z = c(re, im);
            if trimmed.len() > 1 {
                let dp: Vec<f64> = trimmed.iter().enumerate().take(trimmed.len() - 1).map(|(k, v)| v * (trimmed.len() - 1 - k) as f64).collect();
                for _ in 0..3 {
                    let f = super::complex::polyval_c(&trimmed, z);
                    let d = super::complex::polyval_c(&dp, z);
                    if d.abs() < 1e-300 {
                        break;
                    }
                    let step = f / d;
                    if !step.re.is_finite() || !step.im.is_finite() || step.abs() > 1e-3 * (1.0 + z.abs()) {
                        break;
                    }
                    z = z - step;
                }
            }
            if z.im.abs() < 1e-10 * (1.0 + z.re.abs()) {
                z.im = 0.0;
            }
            z
        })
        .collect()
}

pub fn is_symmetric(a: &Matrix) -> bool {
    a.rows == a.cols && (0..a.rows).all(|r| (0..r).all(|col| (a.get(r, col) - a.get(col, r)).abs() <= 1e-12 * (1.0 + a.get(r, col).abs())))
}

/// Eigenvalues and eigenvectors of a symmetric matrix by cyclic Jacobi rotations.
/// Returns (values ascending, vectors as columns).
pub fn eig_sym(a: &Matrix) -> (Vec<f64>, Matrix) {
    let n = a.rows;
    let mut m = a.clone();
    let mut v = Matrix::identity(n);
    for _ in 0..100 {
        let off: f64 = (0..n).flat_map(|r| (0..n).filter(move |col| *col != r).map(move |col| (r, col))).map(|(r, col)| m.get(r, col).powi(2)).sum();
        if off < 1e-30 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = m.get(p, q);
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (m.get(q, q) - m.get(p, p)) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let cs = 1.0 / (t * t + 1.0).sqrt();
                let sn = t * cs;
                for k in 0..n {
                    let mkp = m.get(k, p);
                    let mkq = m.get(k, q);
                    m.set(k, p, cs * mkp - sn * mkq);
                    m.set(k, q, sn * mkp + cs * mkq);
                }
                for k in 0..n {
                    let mpk = m.get(p, k);
                    let mqk = m.get(q, k);
                    m.set(p, k, cs * mpk - sn * mqk);
                    m.set(q, k, sn * mpk + cs * mqk);
                }
                for k in 0..n {
                    let vkp = v.get(k, p);
                    let vkq = v.get(k, q);
                    v.set(k, p, cs * vkp - sn * vkq);
                    v.set(k, q, sn * vkp + cs * vkq);
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| m.get(i, i).total_cmp(&m.get(j, j)));
    let vals: Vec<f64> = order.iter().map(|&i| m.get(i, i)).collect();
    let mut vs = Matrix::filled(n, n, 0.0);
    for (k, &i) in order.iter().enumerate() {
        for r in 0..n {
            vs.set(r, k, v.get(r, i));
        }
    }
    (vals, vs)
}

/// Eigenvalues (any real square matrix): exact for symmetric ones by Jacobi, else the roots of
/// the characteristic polynomial from the Hessenberg form.
pub fn eigvals(a: &Matrix) -> R<Vec<C>> {
    if a.rows != a.cols {
        return Err("eig: the matrix must be square".into());
    }
    if is_symmetric(a) {
        return Ok(eig_sym(a).0.into_iter().map(C::real).collect());
    }
    let p = charpoly(a)?;
    let mut r = roots_c(&p);
    r.sort_by(|x, y| x.re.total_cmp(&y.re).then(x.im.total_cmp(&y.im)));
    Ok(r)
}

/// A unit vector v with (A - λI) v ≈ 0.
pub fn null_vector(a: &CMatrix, lambda: C) -> CMatrix {
    let n = a.rows;
    let mut m = a.clone();
    for k in 0..n {
        let v = m.get(k, k) - lambda;
        m.set(k, k, v);
    }
    // Row echelon form with full pivoting on columns; the last pivot column found free.
    let scale = m.data.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1e-300);
    let tol = 1e-9 * scale;
    let mut pivots: Vec<usize> = Vec::new();
    let mut row = 0;
    for col in 0..n {
        if row >= n {
            break;
        }
        let p = (row..n).max_by(|&i, &j| m.get(i, col).abs().total_cmp(&m.get(j, col).abs())).unwrap_or(row);
        if m.get(p, col).abs() <= tol {
            continue;
        }
        for k in 0..n {
            let t = m.get(row, k);
            m.set(row, k, m.get(p, k));
            m.set(p, k, t);
        }
        let piv = m.get(row, col);
        for k in 0..n {
            let v = m.get(row, k) / piv;
            m.set(row, k, v);
        }
        for r in 0..n {
            if r != row {
                let f = m.get(r, col);
                if !f.is_zero() {
                    for k in 0..n {
                        let v = m.get(r, k) - f * m.get(row, k);
                        m.set(r, k, v);
                    }
                }
            }
        }
        pivots.push(col);
        row += 1;
    }
    let free = (0..n).find(|col| !pivots.contains(col)).unwrap_or(n.saturating_sub(1));
    let mut v = vec![C::default(); n];
    v[free] = c(1.0, 0.0);
    for (r, &pc) in pivots.iter().enumerate() {
        v[pc] = -m.get(r, free);
    }
    let norm = v.iter().map(|x| x.abs().powi(2)).sum::<f64>().sqrt().max(1e-300);
    // Sign convention: make the largest component positive and real-leaning.
    let big = v.iter().copied().max_by(|x, y| x.abs().total_cmp(&y.abs())).unwrap_or(c(1.0, 0.0));
    let phase = if big.abs() > 0.0 { big.conj() / C::real(big.abs()) } else { c(1.0, 0.0) };
    let phase = if phase.re < 0.0 && phase.im.abs() < 1e-12 {
        c(-1.0, 0.0)
    } else if phase.im.abs() < 1e-12 {
        c(1.0, 0.0)
    } else {
        phase
    };
    CMatrix::column(v.into_iter().map(|x| x * phase / C::real(norm)).collect())
}

/// Solves A X + X Aᵀ + Q = 0 (continuous Lyapunov) by the Kronecker form.
pub fn lyap(a: &Matrix, q: &Matrix) -> R<Matrix> {
    let n = a.rows;
    if n > 30 {
        return Err("lyap: at most 30 states".into());
    }
    let id = Matrix::identity(n);
    // (I ⊗ A + A ⊗ I) vec(X) = -vec(Q)
    let mut k = Matrix::filled(n * n, n * n, 0.0);
    for i in 0..n {
        for j in 0..n {
            for p in 0..n {
                for r in 0..n {
                    let v = id.get(i, j) * a.get(p, r) + a.get(i, j) * id.get(p, r);
                    k.set(i * n + p, j * n + r, v);
                }
            }
        }
    }
    let rhs = Matrix::new(n * n, 1, q.data.iter().map(|v| -v).collect());
    let x = solve(&k, &rhs)?;
    Ok(Matrix::new(n, n, x.data))
}

/// Solves A X Aᵀ - X + Q = 0 (discrete Lyapunov).
pub fn dlyap(a: &Matrix, q: &Matrix) -> R<Matrix> {
    let n = a.rows;
    if n > 30 {
        return Err("dlyap: at most 30 states".into());
    }
    // (A ⊗ A - I) vec(X) = -vec(Q)
    let mut k = Matrix::filled(n * n, n * n, 0.0);
    for i in 0..n {
        for j in 0..n {
            for p in 0..n {
                for r in 0..n {
                    let mut v = a.get(i, j) * a.get(p, r);
                    if i * n + p == j * n + r {
                        v -= 1.0;
                    }
                    k.set(i * n + p, j * n + r, v);
                }
            }
        }
    }
    let rhs = Matrix::new(n * n, 1, q.data.iter().map(|v| -v).collect());
    let x = solve(&k, &rhs)?;
    Ok(Matrix::new(n, n, x.data))
}

/// A \ B: the exact solution for a square A, least squares for a tall one, the minimum-norm
/// solution for a wide one.
pub fn solve_ls(a: &Matrix, b: &Matrix) -> R<Matrix> {
    if a.rows != b.rows {
        return Err(format!("operator \\: A has {} rows but B has {}", a.rows, b.rows));
    }
    let at = a.transpose();
    if a.rows == a.cols {
        return solve(a, b);
    }
    if a.rows > a.cols { solve(&mul(&at, a)?, &mul(&at, b)?) } else { mul(&at, &solve(&mul(a, &at)?, b)?) }
}

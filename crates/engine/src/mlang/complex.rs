//! Complex numbers and complex matrices. A result whose imaginary parts are all zero goes back to
//! a real matrix ([`CMatrix::into_value`]), as the language does.

use std::ops::{Add, Div, Mul, Neg, Sub};

use super::value::{Matrix, Value};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

pub const fn c(re: f64, im: f64) -> C {
    C { re, im }
}

impl C {
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
    pub fn conj(self) -> C {
        c(self.re, -self.im)
    }
    pub fn exp(self) -> C {
        let m = self.re.exp();
        c(m * self.im.cos(), m * self.im.sin())
    }
    pub fn ln(self) -> C {
        c(self.abs().ln(), self.arg())
    }
    pub fn sqrt(self) -> C {
        if self.im == 0.0 {
            return if self.re >= 0.0 { c(self.re.sqrt(), 0.0) } else { c(0.0, (-self.re).sqrt()) };
        }
        let r = self.abs();
        let re = ((r + self.re) / 2.0).sqrt();
        let im = ((r - self.re) / 2.0).sqrt().copysign(self.im);
        c(re, im)
    }
    pub fn powc(self, e: C) -> C {
        if self.re == 0.0 && self.im == 0.0 {
            return if e.re == 0.0 && e.im == 0.0 { c(1.0, 0.0) } else { C::default() };
        }
        if e.im == 0.0 && e.re == e.re.trunc() && e.re.abs() <= 64.0 {
            return self.powi(e.re as i32);
        }
        (e * self.ln()).exp()
    }
    pub fn powi(self, n: i32) -> C {
        let mut base = if n < 0 { c(1.0, 0.0) / self } else { self };
        let mut k = n.unsigned_abs();
        let mut acc = c(1.0, 0.0);
        while k > 0 {
            if k & 1 == 1 {
                acc = acc * base;
            }
            base = base * base;
            k >>= 1;
        }
        acc
    }
    pub fn sin(self) -> C {
        c(self.re.sin() * self.im.cosh(), self.re.cos() * self.im.sinh())
    }
    pub fn cos(self) -> C {
        c(self.re.cos() * self.im.cosh(), -self.re.sin() * self.im.sinh())
    }
    pub fn is_zero(self) -> bool {
        self.re == 0.0 && self.im == 0.0
    }
    pub fn real(v: f64) -> C {
        c(v, 0.0)
    }
}

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        c(self.re + o.re, self.im + o.im)
    }
}
impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        c(self.re - o.re, self.im - o.im)
    }
}
impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        c(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}
impl Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        if o.im == 0.0 {
            return c(self.re / o.re, self.im / o.re);
        }
        // Smith's method, to avoid overflow.
        if o.re.abs() >= o.im.abs() {
            let r = o.im / o.re;
            let d = o.re + o.im * r;
            c((self.re + self.im * r) / d, (self.im - self.re * r) / d)
        } else {
            let r = o.re / o.im;
            let d = o.re * r + o.im;
            c((self.re * r + self.im) / d, (self.im * r - self.re) / d)
        }
    }
}
impl Neg for C {
    type Output = C;
    fn neg(self) -> C {
        c(-self.re, -self.im)
    }
}

/// Evaluates a real polynomial (highest power first) at a complex point.
pub fn polyval_c(p: &[f64], x: C) -> C {
    p.iter().fold(C::default(), |acc, &k| acc * x + C::real(k))
}

/// A real polynomial from its roots; conjugate pairs give real coefficients (tiny imaginary
/// parts from rounding are dropped).
pub fn poly_from_roots(roots: &[C]) -> Vec<f64> {
    let mut p = vec![c(1.0, 0.0)];
    for &r in roots {
        let mut next = vec![C::default(); p.len() + 1];
        for (k, &a) in p.iter().enumerate() {
            next[k] = next[k] + a;
            next[k + 1] = next[k + 1] - a * r;
        }
        p = next;
    }
    p.into_iter().map(|v| v.re).collect()
}

/// A complex matrix, column-major like [`Matrix`].
#[derive(Clone, Debug, PartialEq)]
pub struct CMatrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<C>,
}

impl CMatrix {
    pub fn new(rows: usize, cols: usize, data: Vec<C>) -> Self {
        Self { rows, cols, data }
    }
    pub fn from_real(m: &Matrix) -> Self {
        Self::new(m.rows, m.cols, m.data.iter().map(|&v| C::real(v)).collect())
    }
    pub fn from_parts(re: &Matrix, im: &Matrix) -> Self {
        Self::new(re.rows, re.cols, re.data.iter().zip(&im.data).map(|(&a, &b)| c(a, b)).collect())
    }
    pub fn scalar(v: C) -> Self {
        Self::new(1, 1, vec![v])
    }
    pub fn column(v: Vec<C>) -> Self {
        let n = v.len();
        Self::new(n, 1, v)
    }
    pub fn len(&self) -> usize {
        self.data.len()
    }
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    pub fn is_scalar(&self) -> bool {
        self.rows == 1 && self.cols == 1
    }
    pub fn get(&self, r: usize, col: usize) -> C {
        self.data[col * self.rows + r]
    }
    pub fn set(&mut self, r: usize, col: usize, v: C) {
        let rows = self.rows;
        self.data[col * rows + r] = v;
    }
    pub fn re(&self) -> Matrix {
        Matrix::new(self.rows, self.cols, self.data.iter().map(|v| v.re).collect())
    }
    pub fn im(&self) -> Matrix {
        Matrix::new(self.rows, self.cols, self.data.iter().map(|v| v.im).collect())
    }
    pub fn map(&self, f: impl Fn(C) -> C) -> Self {
        Self::new(self.rows, self.cols, self.data.iter().map(|&v| f(v)).collect())
    }
    pub fn transpose(&self, conjugate: bool) -> Self {
        let mut t = Self::new(self.cols, self.rows, vec![C::default(); self.len()]);
        for r in 0..self.rows {
            for col in 0..self.cols {
                let v = self.get(r, col);
                t.set(col, r, if conjugate { v.conj() } else { v });
            }
        }
        t
    }
    /// Real when every imaginary part is exactly zero.
    pub fn into_value(self) -> Value {
        if self.data.iter().all(|v| v.im == 0.0) { Value::Num(self.re()) } else { Value::Cplx(self) }
    }
}

type R<T> = Result<T, String>;

pub fn broadcast(a: &CMatrix, b: &CMatrix, f: impl Fn(C, C) -> C, op: &str) -> R<CMatrix> {
    let ok_r = a.rows == b.rows || a.rows == 1 || b.rows == 1;
    let ok_c = a.cols == b.cols || a.cols == 1 || b.cols == 1;
    if !ok_r || !ok_c {
        return Err(format!("operator {op}: sizes {}x{} and {}x{} don't match", a.rows, a.cols, b.rows, b.cols));
    }
    let rows = if a.rows == 1 { b.rows } else { a.rows };
    let cols = if a.cols == 1 { b.cols } else { a.cols };
    let mut out = CMatrix::new(rows, cols, vec![C::default(); rows * cols]);
    for col in 0..cols {
        for r in 0..rows {
            let x = a.get(if a.rows == 1 { 0 } else { r }, if a.cols == 1 { 0 } else { col });
            let y = b.get(if b.rows == 1 { 0 } else { r }, if b.cols == 1 { 0 } else { col });
            out.set(r, col, f(x, y));
        }
    }
    Ok(out)
}

pub fn matmul(a: &CMatrix, b: &CMatrix) -> R<CMatrix> {
    if a.is_scalar() || b.is_scalar() {
        return broadcast(a, b, |x, y| x * y, "*");
    }
    if a.cols != b.rows {
        return Err(format!("operator *: inner sizes don't match ({}x{} times {}x{})", a.rows, a.cols, b.rows, b.cols));
    }
    let mut out = CMatrix::new(a.rows, b.cols, vec![C::default(); a.rows * b.cols]);
    for col in 0..b.cols {
        for k in 0..a.cols {
            let y = b.get(k, col);
            if y.is_zero() {
                continue;
            }
            for r in 0..a.rows {
                let v = out.get(r, col) + a.get(r, k) * y;
                out.set(r, col, v);
            }
        }
    }
    Ok(out)
}

/// Solves A X = B by Gaussian elimination with partial pivoting (A square).
pub fn solve(a: &CMatrix, b: &CMatrix) -> R<CMatrix> {
    if a.rows != a.cols {
        return Err(format!("the matrix must be square, not {}x{}", a.rows, a.cols));
    }
    if a.rows != b.rows {
        return Err("operator \\: the number of rows doesn't match".into());
    }
    let n = a.rows;
    let mut m = a.clone();
    let mut x = b.clone();
    for col in 0..n {
        let p = (col..n).max_by(|&i, &j| m.get(i, col).abs().total_cmp(&m.get(j, col).abs())).unwrap_or(col);
        if m.get(p, col).abs() < 1e-14 {
            return Err("matrix is singular to machine precision".into());
        }
        if p != col {
            for k in 0..n {
                let t = m.get(col, k);
                m.set(col, k, m.get(p, k));
                m.set(p, k, t);
            }
            for k in 0..x.cols {
                let t = x.get(col, k);
                x.set(col, k, x.get(p, k));
                x.set(p, k, t);
            }
        }
        let piv = m.get(col, col);
        for r in 0..n {
            if r == col {
                continue;
            }
            let f = m.get(r, col) / piv;
            if f.is_zero() {
                continue;
            }
            for k in col..n {
                let v = m.get(r, k) - f * m.get(col, k);
                m.set(r, k, v);
            }
            for k in 0..x.cols {
                let v = x.get(r, k) - f * x.get(col, k);
                x.set(r, k, v);
            }
        }
    }
    for r in 0..n {
        let piv = m.get(r, r);
        for k in 0..x.cols {
            let v = x.get(r, k) / piv;
            x.set(r, k, v);
        }
    }
    Ok(x)
}

pub fn inverse(a: &CMatrix) -> R<CMatrix> {
    let n = a.rows;
    let mut id = CMatrix::new(n, n, vec![C::default(); n * n]);
    for k in 0..n {
        id.set(k, k, c(1.0, 0.0));
    }
    solve(a, &id)
}

pub fn det(a: &CMatrix) -> R<C> {
    if a.rows != a.cols {
        return Err(format!("det: the matrix must be square, not {}x{}", a.rows, a.cols));
    }
    let n = a.rows;
    let mut m = a.clone();
    let mut d = c(1.0, 0.0);
    for col in 0..n {
        let p = (col..n).max_by(|&i, &j| m.get(i, col).abs().total_cmp(&m.get(j, col).abs())).unwrap_or(col);
        if m.get(p, col).is_zero() {
            return Ok(C::default());
        }
        if p != col {
            for k in 0..n {
                let t = m.get(col, k);
                m.set(col, k, m.get(p, k));
                m.set(p, k, t);
            }
            d = -d;
        }
        let piv = m.get(col, col);
        d = d * piv;
        for r in col + 1..n {
            let f = m.get(r, col) / piv;
            for k in col..n {
                let v = m.get(r, k) - f * m.get(col, k);
                m.set(r, k, v);
            }
        }
    }
    Ok(d)
}

/// A complex number as the console shows it: `1.5000 + 2.0000i`.
pub fn fmt_c(v: C, decimals: usize) -> String {
    let re = format!("{:.*}", decimals, v.re);
    let sign = if v.im < 0.0 || (v.im == 0.0 && v.im.is_sign_negative()) { '-' } else { '+' };
    format!("{re} {sign} {:.*}i", decimals, v.im.abs())
}

impl std::fmt::Display for CMatrix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_scalar() {
            return write!(f, "{}", fmt_c(self.data[0], 4));
        }
        let cells: Vec<String> = self.data.iter().map(|&v| fmt_c(v, 4)).collect();
        let w = cells.iter().map(String::len).max().unwrap_or(1);
        for r in 0..self.rows {
            writeln!(f)?;
            for col in 0..self.cols {
                write!(f, "  {:>w$}", cells[col * self.rows + r])?;
            }
        }
        Ok(())
    }
}

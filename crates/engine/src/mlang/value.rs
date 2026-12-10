//! Values of the script language: real matrices (a scalar is 1×1) and character strings.

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    /// Column-major, as the language indexes it (`A(k)` walks down the columns).
    pub data: Vec<f64>,
    /// Made by a comparison or a logical operator: as an index it selects where it is true.
    pub logical: bool,
}

impl Matrix {
    pub fn new(rows: usize, cols: usize, data: Vec<f64>) -> Self {
        debug_assert_eq!(rows * cols, data.len());
        Self { rows, cols, data, logical: false }
    }
    pub fn scalar(v: f64) -> Self {
        Self::new(1, 1, vec![v])
    }
    pub fn empty() -> Self {
        Self::new(0, 0, Vec::new())
    }
    pub fn filled(rows: usize, cols: usize, v: f64) -> Self {
        Self::new(rows, cols, vec![v; rows * cols])
    }
    pub fn identity(n: usize) -> Self {
        let mut m = Self::filled(n, n, 0.0);
        for i in 0..n {
            m.set(i, i, 1.0);
        }
        m
    }
    pub fn logical(rows: usize, cols: usize, data: Vec<f64>) -> Self {
        Self { logical: true, ..Self::new(rows, cols, data) }
    }
    pub fn row(data: Vec<f64>) -> Self {
        Self::new(1, data.len(), data)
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
    pub fn is_vector(&self) -> bool {
        self.rows == 1 || self.cols == 1
    }
    pub fn get(&self, r: usize, c: usize) -> f64 {
        self.data[c * self.rows + r]
    }
    pub fn set(&mut self, r: usize, c: usize, v: f64) {
        let rows = self.rows;
        self.data[c * rows + r] = v;
    }
    pub fn transpose(&self) -> Self {
        let mut t = Self::filled(self.cols, self.rows, 0.0);
        for r in 0..self.rows {
            for c in 0..self.cols {
                t.set(c, r, self.get(r, c));
            }
        }
        t
    }
    pub fn map(&self, f: impl Fn(f64) -> f64) -> Self {
        Self::new(self.rows, self.cols, self.data.iter().map(|&v| f(v)).collect())
    }
    /// Grows to at least `rows`×`cols`, filling with zeros (assignment past the end).
    pub fn grow(&mut self, rows: usize, cols: usize) {
        if rows <= self.rows && cols <= self.cols {
            return;
        }
        let (nr, nc) = (rows.max(self.rows), cols.max(self.cols));
        let mut m = Self::filled(nr, nc, 0.0);
        for r in 0..self.rows {
            for c in 0..self.cols {
                m.set(r, c, self.get(r, c));
            }
        }
        *self = m;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Num(Matrix),
    Str(String),
}

impl Value {
    pub fn scalar(v: f64) -> Self {
        Value::Num(Matrix::scalar(v))
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Num(_) => "matrix",
            Value::Str(_) => "string",
        }
    }
}

fn fmt_num(v: f64) -> String {
    if v.is_nan() {
        "NaN".into()
    } else if v.is_infinite() {
        if v > 0.0 { "Inf".into() } else { "-Inf".into() }
    } else if v == v.trunc() && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else if v.abs() >= 1e5 || v.abs() < 1e-4 {
        format!("{v:.4e}")
    } else {
        format!("{v:.4}")
    }
}

impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return write!(f, "[](0x0)");
        }
        if self.is_scalar() {
            return write!(f, "{}", fmt_num(self.data[0]));
        }
        // One format for the whole matrix: whole numbers if every element is one, else 4 decimals.
        let all_int = self.data.iter().all(|v| !v.is_finite() || (v.fract() == 0.0 && v.abs() < 1e15));
        let big = self.data.iter().any(|v| v.is_finite() && (v.abs() >= 1e5 || (v.abs() < 1e-4 && *v != 0.0)));
        let cells: Vec<String> = self
            .data
            .iter()
            .map(|&v| {
                if all_int || !v.is_finite() {
                    fmt_num(v)
                } else if big {
                    format!("{v:.4e}")
                } else {
                    format!("{v:.4}")
                }
            })
            .collect();
        let w = cells.iter().map(String::len).max().unwrap_or(1);
        for r in 0..self.rows {
            writeln!(f)?;
            for c in 0..self.cols {
                write!(f, "  {:>w$}", cells[c * self.rows + r])?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Num(m) => write!(f, "{m}"),
            Value::Str(s) => write!(f, "{s}"),
        }
    }
}

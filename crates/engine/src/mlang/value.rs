//! Values of the script language: real matrices (a scalar is 1×1) and character strings.

use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use super::complex::CMatrix;
use super::parser::Expr;
use crate::control::Sys;
use crate::sym::Sym;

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

/// A function value: a handle to a named function (`@sin`, `@myfun`) or an anonymous one
/// (`@(t) exp(-t)`), which keeps the variables it used from where it was made.
#[derive(Clone, Debug)]
pub enum Func {
    Named(String),
    Anon { params: Vec<String>, body: Box<Expr>, captured: BTreeMap<String, Value>, text: String },
}

/// The fields of a struct, in the order they were made (as `fieldnames` and the display show).
#[derive(Clone, Debug, Default)]
pub struct Fields(Vec<(String, Value)>);

impl Fields {
    pub fn new() -> Self {
        Self(Vec::new())
    }
    pub fn get(&self, k: &str) -> Option<&Value> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    pub fn contains_key(&self, k: &str) -> bool {
        self.0.iter().any(|(n, _)| n == k)
    }
    /// Sets a field, keeping its place if it exists.
    pub fn insert(&mut self, k: String, v: Value) {
        match self.0.iter_mut().find(|(n, _)| *n == k) {
            Some(slot) => slot.1 = v,
            None => self.0.push((k, v)),
        }
    }
    pub fn remove(&mut self, k: &str) -> Option<Value> {
        let i = self.0.iter().position(|(n, _)| n == k)?;
        Some(self.0.remove(i).1)
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|(n, _)| n)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.0.iter().map(|(n, v)| (n, v))
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A cell array: any values, in a grid (column-major).
#[derive(Clone, Debug)]
pub struct Cell {
    pub rows: usize,
    pub cols: usize,
    pub items: Vec<Value>,
}

#[derive(Clone, Debug)]
pub enum Value {
    Num(Matrix),
    Cplx(CMatrix),
    Str(String),
    /// A linear system: transfer function, zero-pole-gain or state space.
    Sys(Box<Sys>),
    Struct(Box<Fields>),
    Cell(Box<Cell>),
    Func(Rc<Func>),
    Sym(Rc<Sym>),
}

impl Value {
    pub fn scalar(v: f64) -> Self {
        Value::Num(Matrix::scalar(v))
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Num(_) => "double",
            Value::Cplx(_) => "complex",
            Value::Str(_) => "char",
            Value::Sys(s) => s.class_name(),
            Value::Struct(_) => "struct",
            Value::Cell(_) => "cell",
            Value::Func(_) => "function_handle",
            Value::Sym(_) => "sym",
        }
    }
    /// Rows and columns, as `size` reports them.
    pub fn dims(&self) -> (usize, usize) {
        match self {
            Value::Num(m) => (m.rows, m.cols),
            Value::Cplx(m) => (m.rows, m.cols),
            Value::Str(s) => (if s.is_empty() { 0 } else { 1 }, s.chars().count()),
            Value::Cell(c) => (c.rows, c.cols),
            Value::Sys(s) => s.io_size(),
            Value::Sym(s) => crate::sym::shape(s),
            Value::Struct(_) | Value::Func(_) => (1, 1),
        }
    }
    pub fn str_from_chars(m: &Matrix) -> Value {
        Value::Str(m.data.iter().map(|&c| char::from_u32(c as u32).unwrap_or('?')).collect())
    }
}

impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return write!(f, "[]({}x{})", self.rows, self.cols);
        }
        if self.is_scalar() {
            return write!(f, "{}", super::display::scalar(self.data[0], false));
        }
        write!(f, "{}", super::display::matrix_rows(self, false).join("\n"))
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Num(m) => write!(f, "{m}"),
            Value::Cplx(m) => write!(f, "{m}"),
            Value::Str(s) => write!(f, "{s}"),
            Value::Sys(s) => write!(f, "{s}"),
            Value::Struct(fields) => {
                for (k, v) in fields.iter() {
                    let text = match v {
                        Value::Num(m) if m.is_scalar() => format!("{m}"),
                        Value::Str(s) => format!("'{s}'"),
                        Value::Sym(s) => format!("{s}"),
                        Value::Func(fun) => format!("{}", Value::Func(fun.clone())),
                        other => {
                            let (r, c) = other.dims();
                            format!("[{r}x{c} {}]", other.type_name())
                        }
                    };
                    writeln!(f, "    {k}: {text}")?;
                }
                Ok(())
            }
            Value::Cell(c) => {
                for r in 0..c.rows {
                    write!(f, "  {{")?;
                    for col in 0..c.cols {
                        let v = &c.items[col * c.rows + r];
                        let text = match v {
                            Value::Str(s) => format!("'{s}'"),
                            Value::Num(m) if m.is_scalar() => format!("{m}"),
                            other => {
                                let (rr, cc) = other.dims();
                                format!("[{rr}x{cc} {}]", other.type_name())
                            }
                        };
                        write!(f, " {text}")?;
                    }
                    writeln!(f, " }}")?;
                }
                Ok(())
            }
            Value::Func(fun) => match fun.as_ref() {
                Func::Named(n) => write!(f, "@{n}"),
                Func::Anon { text, .. } => write!(f, "{text}"),
            },
            Value::Sym(s) => write!(f, "{s}"),
        }
    }
}

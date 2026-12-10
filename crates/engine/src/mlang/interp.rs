//! Runs parsed statements against a workspace of variables, collecting printed text and figures.

use std::collections::BTreeMap;

use super::builtins;
use super::lexer::lex;
use super::parser::{Expr, LValue, Parser, Stmt};
use super::value::{Matrix, Value};

/// One line drawn by `plot`.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub label: Option<String>,
    /// A colour letter from the format string (`'r'`, `'b--'`), if one was given.
    pub color: Option<char>,
    pub dashed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figure {
    pub title: String,
    pub xlabel: String,
    pub ylabel: String,
    pub grid: bool,
    pub series: Vec<Series>,
}

/// What a statement asks of the loop around it.
enum Flow {
    Next,
    Break,
    Continue,
}

pub struct Interp {
    pub vars: BTreeMap<String, Value>,
    pub out: String,
    pub figures: Vec<Figure>,
    /// `hold on`: the next `plot` adds to the current figure.
    pub hold: bool,
    pub(crate) current_fig: Option<usize>,
    pub(crate) rng: u64,
    /// Set by `clc`, for the console to clear its scrollback.
    pub clear_screen: bool,
    steps: u64,
}

/// A script stops after this many statements, so an endless loop can't freeze the app.
pub const STEP_LIMIT: u64 = 20_000_000;

pub type R<T> = Result<T, String>;

impl Default for Interp {
    fn default() -> Self {
        Self::new()
    }
}

impl Interp {
    pub fn new() -> Self {
        Self {
            vars: BTreeMap::new(),
            out: String::new(),
            figures: Vec::new(),
            hold: false,
            current_fig: None,
            rng: 0x2545_F491_4F6C_DD1D,
            clear_screen: false,
            steps: 0,
        }
    }

    /// Runs a script or a console line. Text it prints goes to `self.out`.
    pub fn run(&mut self, src: &str) -> R<()> {
        let toks = lex(src)?;
        let prog = Parser::new(toks).program()?;
        self.steps = 0;
        match self.block(&prog)? {
            Flow::Next => Ok(()),
            _ => Err("'break' or 'continue' outside a loop".into()),
        }
    }

    /// Evaluates one expression, for a block parameter such as `2*K` or `[1 3 2]`.
    pub fn eval_str(&mut self, src: &str) -> R<Matrix> {
        let e = Self::parse_expr(src)?;
        match self.eval(&e, &[])? {
            Value::Num(m) => Ok(m),
            Value::Str(_) => Err(format!("'{src}' is text, not a number")),
        }
    }

    /// Parses an expression once, to evaluate it many times with [`Interp::eval_expr`].
    pub fn parse_expr(src: &str) -> R<Expr> {
        Parser::new(lex(src)?).whole_expr()
    }

    pub fn eval_expr(&mut self, e: &Expr) -> R<Value> {
        self.eval(e, &[])
    }

    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.out)
    }

    pub fn set(&mut self, name: &str, v: Value) {
        self.vars.insert(name.to_string(), v);
    }

    fn block(&mut self, stmts: &[Stmt]) -> R<Flow> {
        for s in stmts {
            self.steps += 1;
            if self.steps > STEP_LIMIT {
                return Err("stopped: the script ran too long (an endless loop?)".into());
            }
            match self.stmt(s)? {
                Flow::Next => {}
                f => return Ok(f),
            }
        }
        Ok(Flow::Next)
    }

    fn stmt(&mut self, s: &Stmt) -> R<Flow> {
        match s {
            Stmt::Expr { e, print, line } => {
                // A bare call to a command (`plot(...)`, `disp(...)`) leaves no `ans`.
                let v = self.eval_stmt_expr(e).map_err(|m| at(*line, m))?;
                if let Some(v) = v {
                    self.vars.insert("ans".into(), v.clone());
                    if *print {
                        self.show("ans", &v);
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::Assign { targets, e, print, line } => {
                self.assign(targets, e, *print).map_err(|m| at(*line, m))?;
                Ok(Flow::Next)
            }
            Stmt::If { arms, otherwise } => {
                for (cond, body) in arms {
                    let c = self.eval(cond, &[])?;
                    if truthy(&c) {
                        return self.block(body);
                    }
                }
                self.block(otherwise)
            }
            Stmt::For { var, e, body } => {
                let v = self.eval(e, &[])?;
                let m = match v {
                    Value::Num(m) => m,
                    Value::Str(s) => Matrix::row(s.chars().map(|c| c as u32 as f64).collect()),
                };
                for c in 0..m.cols {
                    let col: Vec<f64> = (0..m.rows).map(|r| m.get(r, c)).collect();
                    self.vars.insert(var.clone(), Value::Num(Matrix::new(m.rows, 1, col)));
                    match self.block(body)? {
                        Flow::Break => break,
                        Flow::Next | Flow::Continue => {}
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::While { cond, body } => {
                loop {
                    let c = self.eval(cond, &[])?;
                    if !truthy(&c) {
                        break;
                    }
                    self.steps += 1;
                    if self.steps > STEP_LIMIT {
                        return Err("stopped: the loop ran too long (an endless loop?)".into());
                    }
                    match self.block(body)? {
                        Flow::Break => break,
                        Flow::Next | Flow::Continue => {}
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::Break => Ok(Flow::Break),
            Stmt::Continue => Ok(Flow::Continue),
        }
    }

    fn eval_stmt_expr(&mut self, e: &Expr) -> R<Option<Value>> {
        match e {
            Expr::Call(name, args) if !self.vars.contains_key(name) => {
                let vals = self.eval_args(args)?;
                let mut outs = builtins::call(self, name, &vals, 1)?;
                Ok(if outs.is_empty() { None } else { Some(outs.remove(0)) })
            }
            Expr::Ident(name) if !self.vars.contains_key(name) && builtins::exists(name) => {
                let mut outs = builtins::call(self, name, &[], 1)?;
                Ok(if outs.is_empty() { None } else { Some(outs.remove(0)) })
            }
            _ => self.eval(e, &[]).map(Some),
        }
    }

    pub(crate) fn show(&mut self, name: &str, v: &Value) {
        match v {
            Value::Num(m) if m.is_scalar() || m.is_empty() => self.out.push_str(&format!("{name} = {m}\n")),
            Value::Num(m) => self.out.push_str(&format!("{name} ={m}\n\n")),
            Value::Str(s) => self.out.push_str(&format!("{name} = {s}\n")),
        }
    }

    fn assign(&mut self, targets: &[LValue], e: &Expr, print: bool) -> R<()> {
        if targets.len() > 1 {
            let (name, args) = match e {
                Expr::Call(n, a) if !self.vars.contains_key(n) => (n, a),
                _ => return Err("several outputs need a function call on the right".into()),
            };
            let vals = self.eval_args(args)?;
            let outs = builtins::call(self, name, &vals, targets.len())?;
            if outs.len() < targets.len() {
                return Err(format!("{name} gives {} output(s), not {}", outs.len(), targets.len()));
            }
            for (t, v) in targets.iter().zip(outs) {
                if t.name != "~" {
                    if print {
                        self.show(&t.name, &v);
                    }
                    self.vars.insert(t.name.clone(), v);
                }
            }
            return Ok(());
        }
        let t = &targets[0];
        let v = self.eval(e, &[])?;
        match &t.index {
            None => {
                if print {
                    self.show(&t.name, &v);
                }
                self.vars.insert(t.name.clone(), v);
            }
            Some(idx) => {
                let mut base = match self.vars.get(&t.name) {
                    Some(Value::Num(m)) => m.clone(),
                    Some(Value::Str(_)) => return Err(format!("can't index into the text '{}'", t.name)),
                    None => Matrix::empty(),
                };
                let rhs = match v {
                    Value::Num(m) => m,
                    Value::Str(_) => return Err("can't put text into a matrix element".into()),
                };
                let dims = [base.rows, base.cols, base.len()];
                let idx_vals = self.eval_index(idx, dims)?;
                assign_index(&mut base, &idx_vals, &rhs)?;
                let v = Value::Num(base);
                if print {
                    self.show(&t.name, &v);
                }
                self.vars.insert(t.name.clone(), v);
            }
        }
        Ok(())
    }

    fn eval_args(&mut self, args: &[Expr]) -> R<Vec<Value>> {
        args.iter().map(|a| self.eval(a, &[])).collect()
    }

    /// Index arguments; `end` is the size along that dimension (`dims`: rows, cols, numel).
    fn eval_index(&mut self, args: &[Expr], dims: [usize; 3]) -> R<Vec<Index>> {
        let n = args.len();
        let mut out = Vec::with_capacity(n);
        for (k, a) in args.iter().enumerate() {
            let end = if n == 1 {
                dims[2]
            } else if k == 0 {
                dims[0]
            } else {
                dims[1]
            };
            match a {
                Expr::All => out.push(Index::All),
                _ => match self.eval(a, &[end as f64])? {
                    Value::Num(m) => out.push(Index::from_matrix(&m)?),
                    Value::Str(_) => return Err("an index must be a number".into()),
                },
            }
        }
        Ok(out)
    }

    /// `end_stack`: the value of `end` inside the innermost index being evaluated.
    pub(crate) fn eval(&mut self, e: &Expr, end_stack: &[f64]) -> R<Value> {
        Ok(match e {
            Expr::Num(v) => Value::scalar(*v),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::End => match end_stack.last() {
                Some(v) => Value::scalar(*v),
                None => return Err("'end' outside an index".into()),
            },
            Expr::All => return Err("':' outside an index".into()),
            Expr::Ident(name) => match self.vars.get(name) {
                Some(v) => v.clone(),
                None if builtins::exists(name) => {
                    let mut outs = builtins::call(self, name, &[], 1)?;
                    if outs.is_empty() {
                        return Err(format!("{name} gives no value"));
                    }
                    outs.remove(0)
                }
                None => return Err(format!("'{name}' is not defined")),
            },
            Expr::Unary(op, a) => {
                let a = num(self.eval(a, end_stack)?)?;
                match *op {
                    "-" => Value::Num(a.map(|v| -v)),
                    "+" => Value::Num(a),
                    _ => Value::Num(Matrix::logical(a.rows, a.cols, a.data.iter().map(|&v| b(v == 0.0)).collect())),
                }
            }
            Expr::Transpose(a) => match self.eval(a, end_stack)? {
                Value::Num(m) => Value::Num(m.transpose()),
                s @ Value::Str(_) => s,
            },
            Expr::Binary(op, l, r) => {
                // Short-circuit operators.
                if *op == "&&" || *op == "||" {
                    let lv = truthy(&self.eval(l, end_stack)?);
                    if (*op == "&&" && !lv) || (*op == "||" && lv) {
                        return Ok(Value::Num(Matrix::logical(1, 1, vec![b(lv)])));
                    }
                    let rv = truthy(&self.eval(r, end_stack)?);
                    return Ok(Value::Num(Matrix::logical(1, 1, vec![b(rv)])));
                }
                let lv = self.eval(l, end_stack)?;
                let rv = self.eval(r, end_stack)?;
                if let (Value::Str(a), Value::Str(bb)) = (&lv, &rv)
                    && (*op == "==" || *op == "~=")
                {
                    let eq = a == bb;
                    return Ok(Value::Num(Matrix::logical(1, 1, vec![b(if *op == "==" { eq } else { !eq })])));
                }
                Value::Num(binary(op, &num(lv)?, &num(rv)?)?)
            }
            Expr::Range(a, step, z) => {
                let a = scalar(&self.eval(a, end_stack)?, "range start")?;
                let s = match step {
                    Some(s) => scalar(&self.eval(s, end_stack)?, "range step")?,
                    None => 1.0,
                };
                let z = scalar(&self.eval(z, end_stack)?, "range end")?;
                Value::Num(range(a, s, z)?)
            }
            Expr::Matrix(rows) => {
                let mut built: Vec<Matrix> = Vec::new();
                for row in rows {
                    let mut parts = Vec::new();
                    for item in row {
                        parts.push(match self.eval(item, end_stack)? {
                            Value::Num(m) => m,
                            Value::Str(s) => {
                                if rows.len() == 1 && row.len() == 1 {
                                    return Ok(Value::Str(s));
                                }
                                // Concatenating text: join as text when every part is text.
                                if row.iter().all(|e| matches!(e, Expr::Str(_))) {
                                    let joined: String =
                                        row.iter().filter_map(|e| if let Expr::Str(s) = e { Some(s.as_str()) } else { None }).collect();
                                    return Ok(Value::Str(joined));
                                }
                                Matrix::row(s.chars().map(|c| c as u32 as f64).collect())
                            }
                        });
                    }
                    built.push(hcat(&parts)?);
                }
                Value::Num(vcat(&built)?)
            }
            Expr::Call(name, args) => {
                if let Some(var) = self.vars.get(name) {
                    let base = match var {
                        Value::Num(m) => m.clone(),
                        Value::Str(s) => Matrix::row(s.chars().map(|c| c as u32 as f64).collect()),
                    };
                    let is_str = matches!(var, Value::Str(_));
                    let idx = self.eval_index(args, [base.rows, base.cols, base.len()])?;
                    let m = index(&base, &idx)?;
                    if is_str {
                        return Ok(Value::Str(m.data.iter().map(|&c| char::from_u32(c as u32).unwrap_or('?')).collect()));
                    }
                    Value::Num(m)
                } else {
                    let vals = self.eval_args(args)?;
                    let mut outs = builtins::call(self, name, &vals, 1)?;
                    if outs.is_empty() {
                        return Err(format!("{name} gives no value to use here"));
                    }
                    outs.remove(0)
                }
            }
        })
    }
}

fn at(line: usize, m: String) -> String {
    if m.starts_with("line ") { m } else { format!("line {line}: {m}") }
}

pub(crate) fn b(v: bool) -> f64 {
    if v { 1.0 } else { 0.0 }
}

pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Num(m) => !m.is_empty() && m.data.iter().all(|&x| x != 0.0 && !x.is_nan()),
        Value::Str(s) => !s.is_empty(),
    }
}

pub(crate) fn num(v: Value) -> R<Matrix> {
    match v {
        Value::Num(m) => Ok(m),
        Value::Str(s) => Ok(Matrix::row(s.chars().map(|c| c as u32 as f64).collect())),
    }
}

pub(crate) fn scalar(v: &Value, what: &str) -> R<f64> {
    match v {
        Value::Num(m) if !m.is_empty() => Ok(m.data[0]),
        _ => Err(format!("the {what} must be a number")),
    }
}

pub(crate) fn range(a: f64, s: f64, z: f64) -> R<Matrix> {
    if s == 0.0 || (z - a) / s < 0.0 || !a.is_finite() || !z.is_finite() {
        return Ok(Matrix::new(1, 0, Vec::new()));
    }
    let n = ((z - a) / s + 1e-10).floor() as usize + 1;
    if n > 50_000_000 {
        return Err("range too long".into());
    }
    Ok(Matrix::row((0..n).map(|k| a + k as f64 * s).collect()))
}

pub(crate) fn hcat(parts: &[Matrix]) -> R<Matrix> {
    let parts: Vec<&Matrix> = parts.iter().filter(|m| !m.is_empty()).collect();
    let Some(first) = parts.first() else { return Ok(Matrix::empty()) };
    let rows = first.rows;
    if parts.iter().any(|m| m.rows != rows) {
        return Err("horizontal dimensions mismatch: the parts of a row need the same number of rows".into());
    }
    let mut data = Vec::new();
    let mut cols = 0;
    for m in parts {
        data.extend_from_slice(&m.data);
        cols += m.cols;
    }
    Ok(Matrix::new(rows, cols, data))
}

pub(crate) fn vcat(parts: &[Matrix]) -> R<Matrix> {
    let parts: Vec<&Matrix> = parts.iter().filter(|m| !m.is_empty()).collect();
    let Some(first) = parts.first() else { return Ok(Matrix::empty()) };
    let cols = first.cols;
    if parts.iter().any(|m| m.cols != cols) {
        return Err("vertical dimensions mismatch: every row needs the same number of columns".into());
    }
    let rows: usize = parts.iter().map(|m| m.rows).sum();
    let mut out = Matrix::filled(rows, cols, 0.0);
    let mut r0 = 0;
    for m in parts {
        for r in 0..m.rows {
            for c in 0..cols {
                out.set(r0 + r, c, m.get(r, c));
            }
        }
        r0 += m.rows;
    }
    Ok(out)
}

/// Element by element, with a scalar or a size-1 dimension stretched to fit the other side.
pub(crate) fn broadcast(a: &Matrix, bm: &Matrix, f: impl Fn(f64, f64) -> f64, op: &str) -> R<Matrix> {
    let rows = if a.rows == bm.rows || bm.rows == 1 {
        a.rows
    } else if a.rows == 1 {
        bm.rows
    } else {
        0
    };
    let cols = if a.cols == bm.cols || bm.cols == 1 {
        a.cols
    } else if a.cols == 1 {
        bm.cols
    } else {
        0
    };
    let ok_r = a.rows == bm.rows || a.rows == 1 || bm.rows == 1;
    let ok_c = a.cols == bm.cols || a.cols == 1 || bm.cols == 1;
    if !ok_r || !ok_c {
        return Err(format!("operator {op}: sizes {}x{} and {}x{} don't match", a.rows, a.cols, bm.rows, bm.cols));
    }
    let mut out = Matrix::filled(rows, cols, 0.0);
    for c in 0..cols {
        for r in 0..rows {
            let x = a.get(if a.rows == 1 { 0 } else { r }, if a.cols == 1 { 0 } else { c });
            let y = bm.get(if bm.rows == 1 { 0 } else { r }, if bm.cols == 1 { 0 } else { c });
            out.set(r, c, f(x, y));
        }
    }
    Ok(out)
}

pub(crate) fn matmul(a: &Matrix, bm: &Matrix) -> R<Matrix> {
    if a.is_scalar() || bm.is_scalar() {
        return broadcast(a, bm, |x, y| x * y, "*");
    }
    if a.cols != bm.rows {
        return Err(format!("operator *: inner sizes don't match ({}x{} times {}x{})", a.rows, a.cols, bm.rows, bm.cols));
    }
    let mut out = Matrix::filled(a.rows, bm.cols, 0.0);
    for c in 0..bm.cols {
        for k in 0..a.cols {
            let y = bm.get(k, c);
            if y == 0.0 {
                continue;
            }
            for r in 0..a.rows {
                let v = out.get(r, c) + a.get(r, k) * y;
                out.set(r, c, v);
            }
        }
    }
    Ok(out)
}

fn binary(op: &str, a: &Matrix, bm: &Matrix) -> R<Matrix> {
    let cmp = |f: fn(f64, f64) -> bool| -> R<Matrix> {
        let mut m = broadcast(a, bm, |x, y| b(f(x, y)), op)?;
        m.logical = true;
        Ok(m)
    };
    match op {
        "+" => broadcast(a, bm, |x, y| x + y, op),
        "-" => broadcast(a, bm, |x, y| x - y, op),
        ".*" => broadcast(a, bm, |x, y| x * y, op),
        "./" => broadcast(a, bm, |x, y| x / y, op),
        ".^" => broadcast(a, bm, f64::powf, op),
        "*" => matmul(a, bm),
        "/" => {
            if bm.is_scalar() {
                broadcast(a, bm, |x, y| x / y, op)
            } else {
                // A / B = A * inv(B)
                let inv = super::linalg::inverse(bm)?;
                matmul(a, &inv)
            }
        }
        "^" => {
            if a.is_scalar() && bm.is_scalar() {
                Ok(Matrix::scalar(a.data[0].powf(bm.data[0])))
            } else if bm.is_scalar() && a.rows == a.cols {
                let p = bm.data[0];
                if p != p.trunc() {
                    return Err("matrix ^ needs a whole-number power (use .^ for each element)".into());
                }
                let mut base = if p < 0.0 { super::linalg::inverse(a)? } else { a.clone() };
                let mut n = p.abs() as u64;
                let mut acc = Matrix::identity(a.rows);
                while n > 0 {
                    if n & 1 == 1 {
                        acc = matmul(&acc, &base)?;
                    }
                    base = matmul(&base, &base)?;
                    n >>= 1;
                }
                Ok(acc)
            } else {
                Err("operator ^ needs a square matrix and a scalar power (use .^ for each element)".into())
            }
        }
        "==" => cmp(|x, y| x == y),
        "~=" => cmp(|x, y| x != y),
        "<" => cmp(|x, y| x < y),
        "<=" => cmp(|x, y| x <= y),
        ">" => cmp(|x, y| x > y),
        ">=" => cmp(|x, y| x >= y),
        "&" => cmp(|x, y| x != 0.0 && y != 0.0),
        "|" => cmp(|x, y| x != 0.0 || y != 0.0),
        _ => Err(format!("operator {op} is not supported")),
    }
}

/// One index argument: every element, a list of 1-based positions, or a mask.
#[derive(Debug)]
pub(crate) enum Index {
    All,
    List(Vec<usize>, (usize, usize)),
}

impl Index {
    fn from_matrix(m: &Matrix) -> R<Index> {
        if m.logical {
            let list: Vec<usize> = m.data.iter().enumerate().filter(|(_, v)| **v != 0.0).map(|(k, _)| k).collect();
            let n = list.len();
            let shape = if m.rows == 1 { (1, n) } else { (n, 1) };
            return Ok(Index::List(list, shape));
        }
        let mut list = Vec::with_capacity(m.len());
        for &v in &m.data {
            if v < 1.0 || v != v.trunc() {
                return Err(format!("index {} is out of bounds; indices start at 1 and are whole numbers", super::value::Value::scalar(v)));
            }
            list.push(v as usize - 1);
        }
        Ok(Index::List(list, (m.rows, m.cols)))
    }
    fn resolve(&self, size: usize) -> Vec<usize> {
        match self {
            Index::All => (0..size).collect(),
            Index::List(l, _) => l.clone(),
        }
    }
}

fn index(m: &Matrix, idx: &[Index]) -> R<Matrix> {
    match idx.len() {
        0 => Ok(m.clone()),
        1 => {
            let list = idx[0].resolve(m.len());
            let mut data = Vec::with_capacity(list.len());
            for &k in &list {
                match m.data.get(k) {
                    Some(v) => data.push(*v),
                    None => return Err(format!("index ({}) out of bound; value {} out of bound {}", k + 1, k + 1, m.len())),
                }
            }
            let n = data.len();
            let out = match &idx[0] {
                Index::All => Matrix::new(n, 1, data),
                Index::List(_, (r, c)) => {
                    if m.is_vector() && !(*r > 1 && *c > 1) {
                        if m.rows == 1 { Matrix::new(1, n, data) } else { Matrix::new(n, 1, data) }
                    } else {
                        Matrix::new(*r, *c, data)
                    }
                }
            };
            Ok(out)
        }
        2 => {
            let rs = idx[0].resolve(m.rows);
            let cs = idx[1].resolve(m.cols);
            let mut out = Matrix::filled(rs.len(), cs.len(), 0.0);
            for (j, &c) in cs.iter().enumerate() {
                for (i, &r) in rs.iter().enumerate() {
                    if r >= m.rows || c >= m.cols {
                        return Err(format!("index ({},{}) out of bound {}x{}", r + 1, c + 1, m.rows, m.cols));
                    }
                    out.set(i, j, m.get(r, c));
                }
            }
            Ok(out)
        }
        _ => Err("only one or two indices are supported".into()),
    }
}

fn assign_index(m: &mut Matrix, idx: &[Index], rhs: &Matrix) -> R<()> {
    // Deleting: A(i) = [] or A(:, j) = []
    if rhs.is_empty() {
        return delete(m, idx);
    }
    match idx.len() {
        1 => {
            let list = idx[0].resolve(m.len());
            if !rhs.is_scalar() && rhs.len() != list.len() {
                return Err(format!("=: {} elements on the left, {} on the right", list.len(), rhs.len()));
            }
            if let Some(&max) = list.iter().max()
                && max >= m.len()
            {
                if m.is_empty() || m.rows == 1 {
                    m.grow(1, max + 1);
                } else if m.cols == 1 {
                    m.grow(max + 1, 1);
                } else {
                    return Err("A(I) = X: X can't grow a matrix by a single index".into());
                }
            }
            for (k, &p) in list.iter().enumerate() {
                m.data[p] = if rhs.is_scalar() { rhs.data[0] } else { rhs.data[k] };
            }
            Ok(())
        }
        2 => {
            let rs = idx[0].resolve(if m.is_empty() && matches!(idx[0], Index::All) { rhs.rows } else { m.rows });
            let cs = idx[1].resolve(if m.is_empty() && matches!(idx[1], Index::All) { rhs.cols } else { m.cols });
            if !rhs.is_scalar() && (rhs.len() != rs.len() * cs.len()) {
                return Err(format!("=: a {}x{} block can't take a {}x{} value", rs.len(), cs.len(), rhs.rows, rhs.cols));
            }
            let max_r = rs.iter().max().map_or(0, |v| v + 1);
            let max_c = cs.iter().max().map_or(0, |v| v + 1);
            m.grow(max_r, max_c);
            let mut k = 0;
            for &c in &cs {
                for &r in &rs {
                    m.set(r, c, if rhs.is_scalar() { rhs.data[0] } else { rhs.data[k] });
                    k += 1;
                }
            }
            Ok(())
        }
        _ => Err("only one or two indices are supported".into()),
    }
}

fn delete(m: &mut Matrix, idx: &[Index]) -> R<()> {
    match idx.len() {
        1 => {
            let drop = idx[0].resolve(m.len());
            let keep: Vec<f64> = m.data.iter().enumerate().filter(|(k, _)| !drop.contains(k)).map(|(_, v)| *v).collect();
            let n = keep.len();
            *m = if m.cols == 1 && m.rows > 1 { Matrix::new(n, 1, keep) } else { Matrix::new(1, n, keep) };
            Ok(())
        }
        2 => {
            if matches!(idx[0], Index::All) {
                let drop = idx[1].resolve(m.cols);
                let cols: Vec<usize> = (0..m.cols).filter(|c| !drop.contains(c)).collect();
                let mut out = Matrix::filled(m.rows, cols.len(), 0.0);
                for (j, &c) in cols.iter().enumerate() {
                    for r in 0..m.rows {
                        out.set(r, j, m.get(r, c));
                    }
                }
                *m = out;
                Ok(())
            } else if matches!(idx[1], Index::All) {
                let drop = idx[0].resolve(m.rows);
                let rows: Vec<usize> = (0..m.rows).filter(|r| !drop.contains(r)).collect();
                let mut out = Matrix::filled(rows.len(), m.cols, 0.0);
                for c in 0..m.cols {
                    for (i, &r) in rows.iter().enumerate() {
                        out.set(i, c, m.get(r, c));
                    }
                }
                *m = out;
                Ok(())
            } else {
                Err("a null assignment can only delete whole rows or columns".into())
            }
        }
        _ => Err("only one or two indices are supported".into()),
    }
}

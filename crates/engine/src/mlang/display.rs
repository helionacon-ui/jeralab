//! How values are printed in the command window, laid out as the familiar consoles do:
//! `x = 5` for a scalar, and for a matrix the name, a blank line, right-aligned columns indented
//! by three spaces and another blank line. Five significant digits ("short") or sixteen ("long").

use super::complex::{C, CMatrix};
use super::value::{Matrix, Value};

/// A scalar on its own: 3, -2.5000, 3.1416, 31.416, 1.2346e+05.
pub fn scalar(v: f64, long: bool) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Inf".into() } else { "-Inf".into() };
    }
    if v == v.trunc() && v.abs() < 1e10 {
        return format!("{}", v as i64);
    }
    let sig: i32 = if long { 16 } else { 5 };
    let a = v.abs();
    let before = a.log10().floor() as i32 + 1;
    if before >= sig || a < 1e-5 {
        return exp(v, (sig - 1) as usize);
    }
    let decimals = if before <= 0 { (sig - 1 - before) as usize } else { (sig - before) as usize };
    format!("{v:.decimals$}")
}

/// 1.2346e+05 (two-digit exponent with sign, as consoles print it).
pub fn exp(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$e}");
    match s.split_once('e') {
        Some((m, e)) => {
            let (sign, d) = if let Some(d) = e.strip_prefix('-') { ('-', d) } else { ('+', e) };
            format!("{m}e{sign}{d:0>2}")
        }
        None => s,
    }
}

/// The cells of a real matrix as text, all in one format, and an optional common scale factor
/// line ("Columns … 1.0e+05 *").
fn real_cells(m: &Matrix, long: bool) -> (Option<String>, Vec<String>) {
    let finite: Vec<f64> = m.data.iter().copied().filter(|v| v.is_finite()).collect();
    let all_int = finite.iter().all(|v| v.fract() == 0.0 && v.abs() < 1e10);
    let special = |v: f64| -> Option<String> {
        if v.is_nan() {
            Some("NaN".into())
        } else if v.is_infinite() {
            Some(if v > 0.0 { "Inf".into() } else { "-Inf".into() })
        } else {
            None
        }
    };
    if all_int {
        return (None, m.data.iter().map(|&v| special(v).unwrap_or_else(|| format!("{}", v as i64))).collect());
    }
    let max = finite.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    let decimals = if long { 15 } else { 4 };
    if !(1e-3..1e5).contains(&max) {
        // A common power of ten, so the columns stay readable.
        let p = max.log10().floor() as i32;
        let k = 10f64.powi(p);
        let header = format!("  {} *", exp(k, 1));
        return (Some(header), m.data.iter().map(|&v| special(v).unwrap_or_else(|| format!("{:.*}", decimals, v / k))).collect());
    }
    (None, m.data.iter().map(|&v| special(v).unwrap_or_else(|| format!("{v:.decimals$}"))).collect())
}

/// Rows of a matrix, each indented by three spaces with right-aligned columns.
pub fn matrix_rows(m: &Matrix, long: bool) -> Vec<String> {
    let (header, cells) = real_cells(m, long);
    let w = cells.iter().map(|c| c.chars().count()).max().unwrap_or(1);
    let mut rows = Vec::new();
    if let Some(h) = header {
        rows.push(h);
        rows.push(String::new());
    }
    for r in 0..m.rows {
        let mut line = String::new();
        for col in 0..m.cols {
            line.push_str("   ");
            line.push_str(&format!("{:>w$}", cells[col * m.rows + r]));
        }
        rows.push(line);
    }
    rows
}

fn complex_cell(v: C, int: bool, long: bool) -> (String, String) {
    let d = if long { 15 } else { 4 };
    let re = if int { format!("{}", v.re as i64) } else { format!("{:.*}", d, v.re) };
    let im = if int { format!("{}", v.im.abs() as i64) } else { format!("{:.*}", d, v.im.abs()) };
    (re, format!("{} {}i", if v.im < 0.0 || (v.im == 0.0 && v.im.is_sign_negative()) { '-' } else { '+' }, im))
}

pub fn complex_scalar(v: C, long: bool) -> String {
    let int = v.re.fract() == 0.0 && v.im.fract() == 0.0 && v.re.abs() < 1e10 && v.im.abs() < 1e10;
    let (re, im) = complex_cell(v, int, long);
    format!("{re} {im}")
}

pub fn cmatrix_rows(m: &CMatrix, long: bool) -> Vec<String> {
    let int = m.data.iter().all(|v| v.re.fract() == 0.0 && v.im.fract() == 0.0 && v.re.abs() < 1e10 && v.im.abs() < 1e10);
    let cells: Vec<(String, String)> = m.data.iter().map(|v| complex_cell(*v, int, long)).collect();
    let wr = cells.iter().map(|c| c.0.len()).max().unwrap_or(1);
    let wi = cells.iter().map(|c| c.1.len()).max().unwrap_or(1);
    (0..m.rows)
        .map(|r| {
            let mut line = String::new();
            for col in 0..m.cols {
                let (re, im) = &cells[col * m.rows + r];
                line.push_str(&format!("   {re:>wr$} {im:<wi$}"));
            }
            line.trim_end().to_string()
        })
        .collect()
}

/// `name = value` as the command window prints it after an assignment without `;`.
pub fn show(name: &str, v: &Value, long: bool) -> String {
    match v {
        Value::Num(m) if m.is_empty() => format!("{name} = []({}x{})\n", m.rows, m.cols),
        Value::Num(m) if m.is_scalar() => format!("{name} = {}\n", scalar(m.data[0], long)),
        Value::Num(m) => format!("{name} =\n\n{}\n\n", matrix_rows(m, long).join("\n")),
        Value::Cplx(m) if m.is_scalar() => format!("{name} = {}\n", complex_scalar(m.data[0], long)),
        Value::Cplx(m) => format!("{name} =\n\n{}\n\n", cmatrix_rows(m, long).join("\n")),
        Value::Str(s) => format!("{name} = {s}\n"),
        Value::Struct(f) => {
            let mut s = format!("{name} =\n\n  scalar structure containing the fields:\n\n");
            for (k, v) in f.iter() {
                s.push_str(&nested(k, v, long, 4));
            }
            s.push('\n');
            s
        }
        Value::Cell(c) => {
            let mut s = format!("{name} =\n{{\n");
            for col in 0..c.cols {
                for r in 0..c.rows {
                    s.push_str(&nested(&format!("[{},{}]", r + 1, col + 1), &c.items[col * c.rows + r], long, 2));
                }
            }
            s.push_str("}\n\n");
            s
        }
        Value::Func(_) => format!("{name} =\n\n{v}\n\n"),
        Value::Sys(sys) => format!("{name} =\n{sys}\n"),
        Value::Sym(e) => format!("{name} =\n\n  {}\n\n", e.to_string().replace('\n', "\n  ")),
    }
}

/// A field or cell item, indented: scalars and text on one line, matrices below.
fn nested(label: &str, v: &Value, long: bool, indent: usize) -> String {
    let pad = " ".repeat(indent);
    match v {
        Value::Num(m) if m.is_scalar() => format!("{pad}{label} = {}\n", scalar(m.data[0], long)),
        Value::Num(m) if m.is_empty() => format!("{pad}{label} = []({}x{})\n", m.rows, m.cols),
        Value::Cplx(m) if m.is_scalar() => format!("{pad}{label} = {}\n", complex_scalar(m.data[0], long)),
        Value::Str(s) => format!("{pad}{label} = {s}\n"),
        Value::Num(m) => {
            let rows: Vec<String> = matrix_rows(m, long).into_iter().map(|r| format!("{pad}{r}")).collect();
            format!("{pad}{label} =\n\n{}\n\n", rows.join("\n"))
        }
        Value::Func(_) | Value::Sym(_) => format!("{pad}{label} = {v}\n"),
        other => {
            let (r, c) = other.dims();
            format!("{pad}{label} = [{r}x{c} {}]\n", other.type_name())
        }
    }
}

/// What `disp` prints: the value without its name.
pub fn disp(v: &Value, long: bool) -> String {
    match v {
        Value::Num(m) if m.is_empty() => String::new(),
        Value::Num(m) if m.is_scalar() => format!("{}\n", scalar(m.data[0], long)),
        Value::Num(m) => format!("{}\n", matrix_rows(m, long).join("\n")),
        Value::Cplx(m) if m.is_scalar() => format!("{}\n", complex_scalar(m.data[0], long)),
        Value::Cplx(m) => format!("{}\n", cmatrix_rows(m, long).join("\n")),
        Value::Str(s) => format!("{s}\n"),
        other => {
            let s = show("x", other, long);
            let body = s.split_once('\n').map_or(s.as_str(), |(_, b)| b).trim_matches('\n').to_string();
            format!("{body}\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalars_keep_five_significant_digits() {
        assert_eq!(scalar(std::f64::consts::PI, false), "3.1416");
        assert_eq!(scalar(31.41592, false), "31.416");
        assert_eq!(scalar(0.5, false), "0.5000");
        assert_eq!(scalar(123456.7, false), "1.2346e+05");
        assert_eq!(scalar(-2.0, false), "-2");
    }
}

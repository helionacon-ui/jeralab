//! Extra engineering built-ins used across the degree: signal processing (fft/ifft, sinc,
//! waveforms, moving average, phase unwrap), reciprocal trig, nth root, and integer/bit and
//! hexadecimal helpers for the digital and computing courses. Written from public documentation.

use std::f64::consts::PI;

use super::builtins::{arg_m, arg_s, arg_str, m1, nm};
use super::complex::{C, CMatrix, c};
use super::interp::{Interp, R};
use super::value::{Matrix, Value};

pub const NAMES: &[&str] = &[
    "sec", "csc", "cot", "sech", "csch", "coth", "nthroot", "sinc", "unwrap", "sawtooth", "tripuls", "rectpuls", "bitand", "bitor", "bitxor",
    "bitshift", "dec2hex", "hex2dec", "movmean", "fft", "ifft", "scale", "rescale", "ma2pc", "pc2ma", "eng2ma", "ma2eng", "eng2pc", "pc2eng",
];

pub fn call(_it: &mut Interp, name: &str, args: &[Value], _nout: usize) -> Option<R<Vec<Value>>> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some(run(name, args))
}

/// Broadcasts a binary op over two matrices (scalar with matrix, or equal shapes).
fn bc(a: &Matrix, b: &Matrix, op: impl Fn(f64, f64) -> f64, f: &str) -> R<Matrix> {
    if a.is_scalar() {
        return Ok(Matrix::new(b.rows, b.cols, b.data.iter().map(|y| op(a.data[0], *y)).collect()));
    }
    if b.is_scalar() {
        return Ok(Matrix::new(a.rows, a.cols, a.data.iter().map(|x| op(*x, b.data[0])).collect()));
    }
    if a.rows == b.rows && a.cols == b.cols {
        return Ok(Matrix::new(a.rows, a.cols, a.data.iter().zip(&b.data).map(|(x, y)| op(*x, *y)).collect()));
    }
    Err(format!("{f}: tamaños incompatibles"))
}

fn bitop(args: &[Value], f: &str, op: impl Fn(i64, i64) -> i64) -> R<Vec<Value>> {
    let a = arg_m(args, 0, f)?;
    let b = arg_m(args, 1, f)?;
    Ok(nm(bc(&a, &b, |x, y| op(x.round() as i64, y.round() as i64) as f64, f)?))
}

/// Real nth root: for a negative value and an odd n it returns the real (negative) root.
fn nthroot(v: f64, n: f64) -> f64 {
    if v < 0.0 && (n.round() - n).abs() < 1e-9 && (n as i64) % 2 != 0 { -(-v).powf(1.0 / n) } else { v.powf(1.0 / n) }
}

/// Discrete Fourier transform of one vector (O(n^2); fine for the sizes used in class).
fn dft(x: &[C], inverse: bool) -> Vec<C> {
    let n = x.len();
    if n == 0 {
        return Vec::new();
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut out = vec![C::default(); n];
    for (k, o) in out.iter_mut().enumerate() {
        let mut s = C::default();
        for (t, xt) in x.iter().enumerate() {
            let ang = sign * 2.0 * PI * (k as f64) * (t as f64) / (n as f64);
            s = s + *xt * c(ang.cos(), ang.sin());
        }
        *o = if inverse { s * C::real(1.0 / n as f64) } else { s };
    }
    out
}

/// fft/ifft of a vector (keeping its orientation) or column by column of a matrix, as Octave does.
fn transform(m: &CMatrix, inverse: bool) -> CMatrix {
    if m.rows <= 1 {
        return CMatrix::new(m.rows, m.cols, dft(&m.data, inverse));
    }
    let mut data = vec![C::default(); m.rows * m.cols];
    for col in 0..m.cols {
        let seg = &m.data[col * m.rows..(col + 1) * m.rows];
        let o = dft(seg, inverse);
        data[col * m.rows..(col + 1) * m.rows].copy_from_slice(&o);
    }
    CMatrix::new(m.rows, m.cols, data)
}

fn as_complex(args: &[Value], f: &str) -> R<CMatrix> {
    match args.first() {
        Some(Value::Cplx(cm)) => Ok(cm.clone()),
        _ => Ok(CMatrix::from_real(&arg_m(args, 0, f)?)),
    }
}

fn run(name: &str, args: &[Value]) -> R<Vec<Value>> {
    let f = name;
    match name {
        // Reciprocal trigonometric and hyperbolic functions.
        "sec" => Ok(nm(arg_m(args, 0, f)?.map(|v| 1.0 / v.cos()))),
        "csc" => Ok(nm(arg_m(args, 0, f)?.map(|v| 1.0 / v.sin()))),
        "cot" => Ok(nm(arg_m(args, 0, f)?.map(|v| 1.0 / v.tan()))),
        "sech" => Ok(nm(arg_m(args, 0, f)?.map(|v| 1.0 / v.cosh()))),
        "csch" => Ok(nm(arg_m(args, 0, f)?.map(|v| 1.0 / v.sinh()))),
        "coth" => Ok(nm(arg_m(args, 0, f)?.map(|v| 1.0 / v.tanh()))),

        "nthroot" => {
            let x = arg_m(args, 0, f)?;
            let n = arg_s(args, 1, f)?;
            Ok(nm(x.map(|v| nthroot(v, n))))
        }

        // Normalised sinc: sin(pi x)/(pi x), and 1 at x = 0.
        "sinc" => Ok(nm(arg_m(args, 0, f)?.map(|v| if v == 0.0 { 1.0 } else { (PI * v).sin() / (PI * v) }))),

        // Sawtooth wave of period 2*pi, rising from -1 to 1.
        "sawtooth" => Ok(nm(arg_m(args, 0, f)?.map(|v| {
            let p = v / (2.0 * PI);
            2.0 * (p - p.floor()) - 1.0
        }))),

        // Triangular pulse of width w (default 1), centred at 0.
        "tripuls" => {
            let x = arg_m(args, 0, f)?;
            let w = if args.len() > 1 { arg_s(args, 1, f)? } else { 1.0 };
            Ok(nm(x.map(|v| {
                let a = (2.0 * v / w).abs();
                if a < 1.0 { 1.0 - a } else { 0.0 }
            })))
        }

        // Rectangular pulse of width w (default 1), centred at 0.
        "rectpuls" => {
            let x = arg_m(args, 0, f)?;
            let w = if args.len() > 1 { arg_s(args, 1, f)? } else { 1.0 };
            Ok(nm(x.map(|v| if v >= -w / 2.0 && v < w / 2.0 { 1.0 } else { 0.0 })))
        }

        // Moving average over a window of k samples (centred, shrinking at the ends).
        "movmean" => {
            let v = arg_m(args, 0, f)?;
            let k = (arg_s(args, 1, f)?.round() as usize).max(1);
            let d = &v.data;
            let n = d.len();
            let back = (k - 1) / 2;
            let fwd = k / 2;
            let out: Vec<f64> = (0..n)
                .map(|i| {
                    let lo = i.saturating_sub(back);
                    let hi = (i + fwd + 1).min(n);
                    let w = &d[lo..hi];
                    w.iter().sum::<f64>() / w.len() as f64
                })
                .collect();
            Ok(nm(Matrix::new(v.rows, v.cols, out)))
        }

        // Phase unwrap: remove jumps larger than pi by adding multiples of 2*pi.
        "unwrap" => {
            let v = arg_m(args, 0, f)?;
            let mut d = v.data.clone();
            for i in 1..d.len() {
                let mut diff = d[i] - d[i - 1];
                while diff > PI {
                    d[i] -= 2.0 * PI;
                    diff -= 2.0 * PI;
                }
                while diff < -PI {
                    d[i] += 2.0 * PI;
                    diff += 2.0 * PI;
                }
            }
            Ok(nm(Matrix::new(v.rows, v.cols, d)))
        }

        // Integer and bit helpers for the digital and computing courses.
        "bitand" => bitop(args, f, |a, b| a & b),
        "bitor" => bitop(args, f, |a, b| a | b),
        "bitxor" => bitop(args, f, |a, b| a ^ b),
        "bitshift" => bitop(args, f, |a, n| if n >= 0 { a << n } else { a >> (-n) }),
        "dec2hex" => {
            let n = arg_s(args, 0, f)?.max(0.0).round() as u64;
            let s = format!("{n:X}");
            let s = if args.len() > 1 {
                let w = arg_s(args, 1, f)?.max(0.0) as usize;
                format!("{s:0>w$}")
            } else {
                s
            };
            Ok(vec![Value::Str(s)])
        }
        "hex2dec" => {
            let s = arg_str(args, 0).ok_or(format!("{f}: hace falta una cadena hexadecimal"))?;
            let n = i64::from_str_radix(s.trim(), 16).map_err(|_| format!("{f}: «{s}» no es hexadecimal"))?;
            Ok(m1(n as f64))
        }

        // Fourier transform and its inverse.
        "fft" => Ok(vec![transform(&as_complex(args, f)?, false).into_value()]),
        "ifft" => {
            let mut cm = transform(&as_complex(args, f)?, true);
            for z in cm.data.iter_mut() {
                if z.im.abs() < 1e-12 {
                    z.im = 0.0;
                }
            }
            Ok(vec![cm.into_value()])
        }

        // Instrumentación: escalar variables y señales (temperatura, caudal, presión…).
        // Mapa lineal de [inlo,inhi] a [outlo,outhi].
        "scale" => {
            let x = arg_m(args, 0, f)?;
            let il = arg_s(args, 1, f)?;
            let ih = arg_s(args, 2, f)?;
            let ol = arg_s(args, 3, f)?;
            let oh = arg_s(args, 4, f)?;
            Ok(nm(x.map(|v| ol + (v - il) / (ih - il) * (oh - ol))))
        }
        // Lleva el mínimo y el máximo de x al rango [a,b] (por defecto 0 a 1), como en MATLAB.
        "rescale" => {
            let x = arg_m(args, 0, f)?;
            let (a, b) = if args.len() >= 3 { (arg_s(args, 1, f)?, arg_s(args, 2, f)?) } else { (0.0, 1.0) };
            let lo = x.data.iter().cloned().fold(f64::INFINITY, f64::min);
            let hi = x.data.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let span = hi - lo;
            Ok(nm(x.map(|v| if span == 0.0 { a } else { a + (v - lo) / span * (b - a) })))
        }
        // Lazo analógico 4-20 mA y porcentaje de span.
        "ma2pc" => Ok(nm(arg_m(args, 0, f)?.map(|i| (i - 4.0) / 16.0 * 100.0))),
        "pc2ma" => Ok(nm(arg_m(args, 0, f)?.map(|p| 4.0 + p / 100.0 * 16.0))),
        // Entre valor de ingeniería (lo..hi) y los 4-20 mA del transmisor.
        "eng2ma" => {
            let x = arg_m(args, 0, f)?;
            let lo = arg_s(args, 1, f)?;
            let hi = arg_s(args, 2, f)?;
            Ok(nm(x.map(|v| 4.0 + (v - lo) / (hi - lo) * 16.0)))
        }
        "ma2eng" => {
            let x = arg_m(args, 0, f)?;
            let lo = arg_s(args, 1, f)?;
            let hi = arg_s(args, 2, f)?;
            Ok(nm(x.map(|i| lo + (i - 4.0) / 16.0 * (hi - lo))))
        }
        // Entre valor de ingeniería (lo..hi) y el porcentaje de span.
        "eng2pc" => {
            let x = arg_m(args, 0, f)?;
            let lo = arg_s(args, 1, f)?;
            let hi = arg_s(args, 2, f)?;
            Ok(nm(x.map(|v| (v - lo) / (hi - lo) * 100.0)))
        }
        "pc2eng" => {
            let x = arg_m(args, 0, f)?;
            let lo = arg_s(args, 1, f)?;
            let hi = arg_s(args, 2, f)?;
            Ok(nm(x.map(|p| lo + p / 100.0 * (hi - lo))))
        }

        _ => unreachable!("builtins_eng: {name}"),
    }
}

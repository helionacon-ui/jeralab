//! Extra engineering built-ins used across the degree: signal processing (fft/ifft, sinc,
//! waveforms, moving average, phase unwrap), reciprocal trig, nth root, and integer/bit and
//! hexadecimal helpers for the digital and computing courses. Written from public documentation.

use std::f64::consts::PI;

use super::builtins::{arg_m, arg_s, arg_str, m1, nm};
use super::complex::{C, CMatrix, c};
use super::interp::{Interp, R};
use super::value::{Fields, Matrix, Value};

pub const NAMES: &[&str] = &[
    "sec",
    "csc",
    "cot",
    "sech",
    "csch",
    "coth",
    "nthroot",
    "sinc",
    "unwrap",
    "sawtooth",
    "tripuls",
    "rectpuls",
    "bitand",
    "bitor",
    "bitxor",
    "bitshift",
    "dec2hex",
    "hex2dec",
    "movmean",
    "fft",
    "ifft",
    "scale",
    "rescale",
    "ma2pc",
    "pc2ma",
    "eng2ma",
    "ma2eng",
    "eng2pc",
    "pc2eng",
    "tc2mv",
    "mv2tc",
    "pt100",
    "pt100inv",
    "pt1000",
    "pt1000inv",
    "dpflow",
    "dpflow_pc",
    "znopen",
    "znclosed",
    "cohencoon",
    "lambdatune",
    // Compatibilidad MATLAB: manipulación de matrices, conjuntos e índices.
    "rot90",
    "circshift",
    "sortrows",
    "union",
    "intersect",
    "setdiff",
    "strfind",
    "ndgrid",
    "sub2ind",
    "ind2sub",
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

fn poly_mv(t: f64, c: &[f64]) -> f64 {
    c.iter().rev().fold(0.0, |acc, &ci| acc * t + ci)
}

/// Thermocouple emf in mV from temperature in °C (NIST ITS-90 forward polynomials).
/// Type K adds an exponential term above 0 °C. Ranges: K 0–1372 °C, J 0–760 °C.
fn tc_mv(t: f64, ty: char) -> f64 {
    match ty {
        'K' => {
            const C: [f64; 10] = [
                -1.760413686e-2,
                3.892120497e-2,
                1.855877003e-5,
                -9.945759287e-8,
                3.184094572e-10,
                -5.607284489e-13,
                5.607505906e-16,
                -3.202072000e-19,
                9.715114715e-23,
                -1.210472128e-26,
            ];
            poly_mv(t, &C) + 0.1185976 * (-1.183432e-4 * (t - 126.9686).powi(2)).exp()
        }
        _ => {
            // Type J, 0–760 °C.
            const C: [f64; 9] = [
                0.0,
                5.038118781e-2,
                3.047583693e-5,
                -8.568106572e-8,
                1.322819530e-10,
                -1.705295834e-13,
                2.094809070e-16,
                -1.253839534e-19,
                1.563172570e-23,
            ];
            poly_mv(t, &C)
        }
    }
}

/// Inverse by bisection: temperature in °C from emf in mV (tc_mv is monotonic in range).
fn tc_temp(mv: f64, ty: char) -> f64 {
    let (mut lo, mut hi) = if ty == 'K' { (0.0_f64, 1372.0_f64) } else { (0.0_f64, 760.0_f64) };
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if tc_mv(mid, ty) < mv { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

/// RTD resistance in ohms from temperature (Callendar–Van Dusen); r0 is 100 (Pt100) or 1000 (Pt1000).
fn rtd_ohm(t: f64, r0: f64) -> f64 {
    const A: f64 = 3.9083e-3;
    const B: f64 = -5.775e-7;
    const C: f64 = -4.183e-12;
    if t >= 0.0 { r0 * (1.0 + A * t + B * t * t) } else { r0 * (1.0 + A * t + B * t * t + C * (t - 100.0) * t.powi(3)) }
}

/// Temperature in °C from RTD resistance: closed form for t ≥ 0, bisection below 0.
fn rtd_temp(r: f64, r0: f64) -> f64 {
    const A: f64 = 3.9083e-3;
    const B: f64 = -5.775e-7;
    if r >= r0 {
        (-A + (A * A - 4.0 * B * (1.0 - r / r0)).sqrt()) / (2.0 * B)
    } else {
        let (mut lo, mut hi) = (-200.0_f64, 0.0_f64);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if rtd_ohm(mid, r0) < r { hi = mid } else { lo = mid }
        }
        0.5 * (lo + hi)
    }
}

/// Reads an optional P/PI/PID controller type argument (default PID).
fn pid_type(args: &[Value], idx: usize) -> String {
    arg_str(args, idx).map(|s| s.trim().to_ascii_uppercase()).unwrap_or_else(|| "PID".to_string())
}

fn sorted_unique(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v.dedup();
    v
}

fn row(v: Vec<f64>) -> Vec<Value> {
    let n = v.len();
    nm(Matrix::new(1, n, v))
}

/// Builds a {Kp, Ti, Td, Ki, Kd} struct from the three standard-form gains.
fn pid_struct(kp: f64, ti: f64, td: f64) -> Vec<Value> {
    let ki = if ti.is_finite() && ti != 0.0 { kp / ti } else { 0.0 };
    let kd = kp * td;
    let mut m = Fields::new();
    for (k, v) in [("Kp", kp), ("Ti", ti), ("Td", td), ("Ki", ki), ("Kd", kd)] {
        m.insert(k.to_string(), Value::scalar(v));
    }
    vec![Value::Struct(Box::new(m))]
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

        // Termopares (tipo K y J): temperatura °C ↔ milivoltios.
        "tc2mv" => {
            let x = arg_m(args, 0, f)?;
            let ty = arg_str(args, 1).and_then(|s| s.trim().chars().next()).map(|c| c.to_ascii_uppercase()).unwrap_or('K');
            Ok(nm(x.map(|t| tc_mv(t, ty))))
        }
        "mv2tc" => {
            let x = arg_m(args, 0, f)?;
            let ty = arg_str(args, 1).and_then(|s| s.trim().chars().next()).map(|c| c.to_ascii_uppercase()).unwrap_or('K');
            Ok(nm(x.map(|mv| tc_temp(mv, ty))))
        }
        // RTD Pt100 y Pt1000: temperatura °C ↔ resistencia (ohmios).
        "pt100" => Ok(nm(arg_m(args, 0, f)?.map(|t| rtd_ohm(t, 100.0)))),
        "pt100inv" => Ok(nm(arg_m(args, 0, f)?.map(|r| rtd_temp(r, 100.0)))),
        "pt1000" => Ok(nm(arg_m(args, 0, f)?.map(|t| rtd_ohm(t, 1000.0)))),
        "pt1000inv" => Ok(nm(arg_m(args, 0, f)?.map(|r| rtd_temp(r, 1000.0)))),
        // Caudal por presión diferencial (placa orificio): señal en % con raíz cuadrada.
        "dpflow" => {
            let x = arg_m(args, 0, f)?;
            let qmax = arg_s(args, 1, f)?;
            Ok(nm(x.map(|pc| qmax * (pc.max(0.0) / 100.0).sqrt())))
        }
        "dpflow_pc" => {
            let x = arg_m(args, 0, f)?;
            let qmax = arg_s(args, 1, f)?;
            Ok(nm(x.map(|q| (q / qmax).powi(2) * 100.0)))
        }

        // Sintonía de PID. Devuelven {Kp, Ti, Td, Ki, Kd}.
        // Ziegler–Nichols en lazo abierto (curva de reacción FOPDT: K, retardo L, constante T).
        "znopen" => {
            let k = arg_s(args, 0, f)?;
            let l = arg_s(args, 1, f)?;
            let t = arg_s(args, 2, f)?;
            let base = t / (k * l);
            match pid_type(args, 3).as_str() {
                "P" => Ok(pid_struct(base, f64::INFINITY, 0.0)),
                "PI" => Ok(pid_struct(0.9 * base, 3.33 * l, 0.0)),
                _ => Ok(pid_struct(1.2 * base, 2.0 * l, 0.5 * l)),
            }
        }
        // Ziegler–Nichols en lazo cerrado (ganancia última Ku y periodo último Pu).
        "znclosed" => {
            let ku = arg_s(args, 0, f)?;
            let pu = arg_s(args, 1, f)?;
            match pid_type(args, 2).as_str() {
                "P" => Ok(pid_struct(0.5 * ku, f64::INFINITY, 0.0)),
                "PI" => Ok(pid_struct(0.45 * ku, pu / 1.2, 0.0)),
                _ => Ok(pid_struct(0.6 * ku, pu / 2.0, pu / 8.0)),
            }
        }
        // Cohen–Coon (curva de reacción FOPDT: K, retardo L, constante T).
        "cohencoon" => {
            let k = arg_s(args, 0, f)?;
            let l = arg_s(args, 1, f)?;
            let t = arg_s(args, 2, f)?;
            let base = t / (k * l);
            let r = l / t;
            match pid_type(args, 3).as_str() {
                "P" => Ok(pid_struct(base * (1.0 + r / 3.0), f64::INFINITY, 0.0)),
                "PI" => Ok(pid_struct(base * (0.9 + r / 12.0), l * (30.0 + 3.0 * r) / (9.0 + 20.0 * r), 0.0)),
                _ => Ok(pid_struct(base * (4.0 / 3.0 + r / 4.0), l * (32.0 + 6.0 * r) / (13.0 + 8.0 * r), l * 4.0 / (11.0 + 2.0 * r))),
            }
        }
        // Lambda / IMC para un proceso FOPDT: PI con constante de lazo cerrado deseada lambda.
        "lambdatune" => {
            let k = arg_s(args, 0, f)?;
            let l = arg_s(args, 1, f)?;
            let t = arg_s(args, 2, f)?;
            let lambda = arg_s(args, 3, f)?;
            Ok(pid_struct(t / (k * (lambda + l)), t, 0.0))
        }

        // Rotar una matriz 90° (sentido antihorario), k veces.
        "rot90" => {
            let m = arg_m(args, 0, f)?;
            let k = if args.len() > 1 { (arg_s(args, 1, f)?.round() as i64).rem_euclid(4) } else { 1 };
            let mut cur = m;
            for _ in 0..k {
                let (nr, nc) = (cur.rows, cur.cols);
                let mut data = vec![0.0; nr * nc];
                for i in 0..nc {
                    for j in 0..nr {
                        data[j * nc + i] = cur.data[(nc - 1 - i) * nr + j];
                    }
                }
                cur = Matrix::new(nc, nr, data);
            }
            Ok(nm(cur))
        }
        // Desplazamiento circular (de un vector, o de las filas de una matriz).
        "circshift" => {
            let m = arg_m(args, 0, f)?;
            let n = arg_s(args, 1, f)?.round() as i64;
            let (nr, nc) = (m.rows, m.cols);
            if nr <= 1 || nc <= 1 {
                let len = m.data.len() as i64;
                if len == 0 {
                    return Ok(nm(m));
                }
                let sh = ((n % len) + len) % len;
                let mut data = vec![0.0; m.data.len()];
                for (i, &v) in m.data.iter().enumerate() {
                    data[((i as i64 + sh) % len) as usize] = v;
                }
                Ok(nm(Matrix::new(nr, nc, data)))
            } else {
                let len = nr as i64;
                let sh = ((n % len) + len) % len;
                let mut data = vec![0.0; nr * nc];
                for j in 0..nc {
                    for i in 0..nr {
                        let ni = ((i as i64 + sh) % len) as usize;
                        data[j * nr + ni] = m.data[j * nr + i];
                    }
                }
                Ok(nm(Matrix::new(nr, nc, data)))
            }
        }
        // Ordenar las filas de una matriz (por la 1ª columna, luego la 2ª…).
        "sortrows" => {
            let m = arg_m(args, 0, f)?;
            let (nr, nc) = (m.rows, m.cols);
            let mut rows: Vec<Vec<f64>> = (0..nr).map(|i| (0..nc).map(|j| m.data[j * nr + i]).collect()).collect();
            rows.sort_by(|x, y| {
                x.iter()
                    .zip(y)
                    .map(|(a, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                    .find(|o| *o != std::cmp::Ordering::Equal)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut data = vec![0.0; nr * nc];
            for (i, r) in rows.iter().enumerate() {
                for (j, &val) in r.iter().enumerate() {
                    data[j * nr + i] = val;
                }
            }
            Ok(nm(Matrix::new(nr, nc, data)))
        }
        // Conjuntos: unión, intersección y diferencia (devuelven valores únicos, ordenados).
        "union" => {
            let a = arg_m(args, 0, f)?;
            let b = arg_m(args, 1, f)?;
            let mut all = a.data.clone();
            all.extend_from_slice(&b.data);
            Ok(row(sorted_unique(all)))
        }
        "intersect" => {
            let a = arg_m(args, 0, f)?;
            let b = arg_m(args, 1, f)?;
            let bs = sorted_unique(b.data.clone());
            let keep: Vec<f64> =
                a.data.iter().cloned().filter(|x| bs.binary_search_by(|p| p.partial_cmp(x).unwrap_or(std::cmp::Ordering::Equal)).is_ok()).collect();
            Ok(row(sorted_unique(keep)))
        }
        "setdiff" => {
            let a = arg_m(args, 0, f)?;
            let b = arg_m(args, 1, f)?;
            let bs = sorted_unique(b.data.clone());
            let keep: Vec<f64> =
                a.data.iter().cloned().filter(|x| bs.binary_search_by(|p| p.partial_cmp(x).unwrap_or(std::cmp::Ordering::Equal)).is_err()).collect();
            Ok(row(sorted_unique(keep)))
        }
        // Posiciones (base 1) de un patrón dentro de una cadena.
        "strfind" => {
            let s = arg_str(args, 0).ok_or(format!("{f}: hace falta una cadena"))?;
            let pat = arg_str(args, 1).ok_or(format!("{f}: hace falta el patrón"))?;
            let mut pos = Vec::new();
            if !pat.is_empty() {
                let (sb, pb) = (s.as_bytes(), pat.as_bytes());
                let mut i = 0;
                while i + pb.len() <= sb.len() {
                    if &sb[i..i + pb.len()] == pb {
                        pos.push((i + 1) as f64);
                    }
                    i += 1;
                }
            }
            Ok(row(pos))
        }
        // Rejilla para funciones de dos variables (como meshgrid pero con X variando por filas).
        "ndgrid" => {
            let x = arg_m(args, 0, f)?;
            let y = if args.len() > 1 { arg_m(args, 1, f)? } else { arg_m(args, 0, f)? };
            let (nx, ny) = (x.data.len(), y.data.len());
            let mut xd = vec![0.0; nx * ny];
            let mut yd = vec![0.0; nx * ny];
            for j in 0..ny {
                for i in 0..nx {
                    xd[j * nx + i] = x.data[i];
                    yd[j * nx + i] = y.data[j];
                }
            }
            Ok(vec![nm(Matrix::new(nx, ny, xd)).remove(0), nm(Matrix::new(nx, ny, yd)).remove(0)])
        }
        // Índice lineal ↔ fila/columna (tamaño [filas, columnas]).
        "sub2ind" => {
            let sz = arg_m(args, 0, f)?;
            let nr = *sz.data.first().unwrap_or(&1.0);
            let r = arg_m(args, 1, f)?;
            let c = arg_m(args, 2, f)?;
            Ok(nm(bc(&r, &c, |ri, ci| (ci - 1.0) * nr + ri, f)?))
        }
        "ind2sub" => {
            let sz = arg_m(args, 0, f)?;
            let nr = *sz.data.first().unwrap_or(&1.0);
            let idx = arg_m(args, 1, f)?;
            let rd: Vec<f64> = idx.data.iter().map(|&k| (k - 1.0).rem_euclid(nr) + 1.0).collect();
            let cd: Vec<f64> = idx.data.iter().map(|&k| ((k - 1.0) / nr).floor() + 1.0).collect();
            Ok(vec![nm(Matrix::new(idx.rows, idx.cols, rd)).remove(0), nm(Matrix::new(idx.rows, idx.cols, cd)).remove(0)])
        }

        _ => unreachable!("builtins_eng: {name}"),
    }
}

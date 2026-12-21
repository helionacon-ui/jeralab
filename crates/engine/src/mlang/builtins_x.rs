//! More built-ins: PID controllers, signal generation, discrete filters, Riccati equations,
//! stability tables, variables saved to files, and `help` for one function. Also the cases where
//! a system goes to a function that otherwise takes numbers (`exp(-T*s)`, `norm(G)`).

use super::builtins::{arg_m, arg_s, arg_str, m1, nm};
use super::builtins_ctrl::{bode_plot, ccol, col, need_sys, new_figure, sysv};
use super::complex::{C, c, polyval_c};
use super::interp::{Interp, LineStyle, R, Series, num};
use super::linalg;
use super::value::{Fields, Matrix, Value};
use crate::control::design::{self, Method};
use crate::control::{Sys, freq, trim, warn};

pub const NAMES: &[&str] = &[
    "pid",
    "pidstd",
    "sigma",
    "rlocfind",
    "gensig",
    "care",
    "dare",
    "residuez",
    "filter",
    "impz",
    "freqz",
    "d2d",
    "routh",
    "jury",
    "hasdelay",
    "set",
    "get",
    "cart2pol",
    "pol2cart",
    "hist",
    "histogram",
    "save",
    "load",
    "csvread",
    "csvwrite",
    "dlmread",
    "dlmwrite",
    "readmatrix",
    "writematrix",
    "doc",
    "which",
    "lookfor",
    "print",
    "saveas",
    "ltiview",
    "linearSystemAnalyzer",
    "sisotool",
    "rltool",
    "controlSystemDesigner",
    "stepDataOptions",
    "contour",
    "contourf",
    "type",
    "cd",
    "diary",
    "edit",
    "open",
    "magic",
    "demo",
    "ejemplos",
    "examples",
];

/// One line of help for the functions people ask about most (shown in Spanish, as the app is).
const HINTS: &[(&str, &str)] = &[
    ("adelanto", "C = adelanto(G, MF)  ·  adelanto(G, MF, K)  ·  [C, info] = adelanto(G, MF): red de adelanto por Bode, con sus pasos"),
    ("atraso", "C = atraso(G, MF)  ·  atraso(G, MF, K): red de atraso por Bode, con sus pasos"),
    ("adelanto_ldr", "C = adelanto_ldr(G, sd)  ·  adelanto_ldr(G, zeta, wn): red de adelanto por el lugar de las raíces"),
    ("atraso_ldr", "C = atraso_ldr(G, sd)  ·  atraso_ldr(G, sd, beta): red de atraso por el lugar de las raíces"),
    ("sumblk", "S = sumblk('e = r - y'): sumador con nombres de señales, para connect"),
    ("connect", "T = connect(G, C, S, 'r', 'y'): une sistemas por los nombres de sus señales (G.InputName, G.OutputName)"),
    ("tf", "G = tf(num, den)  ·  G = tf(num, den, Ts)  ·  s = tf('s')  ·  z = tf('z', Ts)"),
    ("zpk", "G = zpk(ceros, polos, ganancia)  ·  zpk(G) convierte"),
    ("ss", "G = ss(A, B, C, D)  ·  G = ss(A, B, C, D, Ts)  ·  ss(G) convierte"),
    ("step", "step(G)  ·  step(G, tfinal)  ·  step(G1, G2)  ·  [y, t] = step(G)"),
    ("impulse", "impulse(G)  ·  [y, t] = impulse(G)"),
    ("lsim", "lsim(G, u, t)  ·  y = lsim(G, u, t)"),
    ("bode", "bode(G)  ·  bode(G, w)  ·  [mag, fase, w] = bode(G)"),
    ("bodeasin", "bodeasin(G)  ·  bodeasin(G, [w1 w2])  ·  [dB, fase, w] = bodeasin(G)"),
    ("margin", "margin(G) dibuja  ·  [Gm, Pm, Wcg, Wcp] = margin(G)"),
    ("nyquist", "nyquist(G)  ·  [re, im, w] = nyquist(G)"),
    ("rlocus", "rlocus(G)  ·  r = rlocus(G, k)"),
    ("rlocfind", "[k, polos] = rlocfind(G, p)  con p el punto del plano, p. ej. -1+2i"),
    ("feedback", "T = feedback(G, H)  ·  feedback(G, 1)  ·  feedback(G, H, +1)"),
    ("series", "series(G1, G2) = G2*G1"),
    ("parallel", "parallel(G1, G2) = G1+G2"),
    ("c2d", "Gd = c2d(G, Ts)  ·  c2d(G, Ts, 'zoh'|'foh'|'tustin'|'matched'|'impulse')"),
    ("d2c", "G = d2c(Gd)  ·  d2c(Gd, 'tustin')"),
    ("d2d", "G2 = d2d(Gd, Ts_nuevo)"),
    ("pid", "C = pid(Kp, Ki, Kd)  ·  pid(Kp, Ki, Kd, Tf)   →   Kp + Ki/s + Kd*s/(Tf*s+1)"),
    ("pidstd", "C = pidstd(Kp, Ti, Td)  ·  pidstd(Kp, Ti, Td, N)"),
    ("pade", "[num, den] = pade(T, n)  ·  pade(G, n)"),
    ("place", "K = place(A, B, polos)"),
    ("acker", "K = acker(A, B, polos)"),
    ("lqr", "[K, S, e] = lqr(A, B, Q, R)"),
    ("ctrb", "Co = ctrb(A, B)  ·  rank(Co)"),
    ("obsv", "Ob = obsv(A, C)"),
    ("stepinfo", "S = stepinfo(G)  →  RiseTime, SettlingTime, Overshoot, Peak, PeakTime"),
    ("damp", "damp(G)  ·  [wn, zeta, polos] = damp(G)"),
    ("pole", "p = pole(G)"),
    ("zero", "z = zero(G)"),
    ("dcgain", "k = dcgain(G)"),
    ("minreal", "Gm = minreal(G)"),
    ("pzmap", "pzmap(G)"),
    ("residue", "[r, p, k] = residue(num, den)"),
    ("routh", "routh(p) muestra la tabla de Routh del polinomio p"),
    ("jury", "jury(p) muestra la tabla de Jury del polinomio p en z"),
    ("laplace", "syms t s;  F = laplace(f)  ·  f = ilaplace(F)"),
    ("ztrans", "syms n z;  F = ztrans(f)  ·  f = iztrans(F)"),
    ("syms", "syms x y z   crea variables simbólicas"),
    ("solve", "solve(ecuacion, x)  ·  solve(a*x^2 + b*x + c, x)"),
    ("plot", "plot(x, y)  ·  plot(x, y, 'r--', 'LineWidth', 2)  ·  hold on, grid on, xlabel, title, legend"),
    ("subplot", "subplot(filas, columnas, k)"),
    ("ode45", "[t, y] = ode45(@(t, y) f, [t0 tf], y0)"),
    ("save", "save nombre  ·  save nombre a b   (matrices y textos, en la carpeta de la app)"),
    ("load", "load nombre   (lo guardado con save, o una tabla de números en texto o CSV)"),
    ("gensig", "[u, t] = gensig('sin'|'square'|'pulse', periodo, tfinal, Ts)"),
    ("filter", "y = filter(b, a, x)"),
];

fn sys_of(v: Option<&Value>) -> Option<&Sys> {
    match v {
        Some(Value::Sys(s)) => Some(s),
        _ => None,
    }
}

fn pid(kp: f64, ki: f64, kd: f64, tf: f64, ts: f64) -> R<Sys> {
    // Kp + Ki/s + Kd·s/(Tf·s + 1)
    let (mut n, mut d) = if tf == 0.0 { (vec![kd, kp, ki], vec![1.0, 0.0]) } else { (vec![kp * tf + kd, kp + ki * tf, ki], vec![tf, 1.0, 0.0]) };
    if ki == 0.0 {
        n.pop();
        d.pop();
    }
    if ts != 0.0 {
        return Err("pid: discrete controllers aren't built here; use c2d(pid(Kp, Ki, Kd, Tf), Ts, 'tustin')".into());
    }
    Sys::tf(trim(&n), d, 0.0)
}

fn file_path(it: &Interp, name: &str, default_ext: &str) -> R<std::path::PathBuf> {
    let dir = it.data_dir.as_ref().ok_or("there is no folder for files here")?;
    // Only a name: files stay inside the app's folder.
    let base = std::path::Path::new(name).file_name().and_then(|n| n.to_str()).ok_or("that is not a file name")?;
    let base = if base.contains('.') { base.to_string() } else { format!("{base}.{default_ext}") };
    Ok(dir.join(base))
}

fn number_table(text: &str) -> R<Matrix> {
    let mut rows: Vec<Vec<f64>> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('%') {
            continue;
        }
        let row: Result<Vec<f64>, _> =
            line.split(|ch: char| ch == ',' || ch == ';' || ch.is_whitespace()).filter(|p| !p.is_empty()).map(str::parse::<f64>).collect();
        match row {
            Ok(r) => rows.push(r),
            // A header line of names is skipped; anything else after data is an error.
            Err(_) if rows.is_empty() => continue,
            Err(_) => return Err(format!("'{line}' is not a row of numbers")),
        }
    }
    let cols = rows.first().map_or(0, Vec::len);
    if rows.iter().any(|r| r.len() != cols) {
        return Err("the rows have different numbers of columns".into());
    }
    let mut m = Matrix::filled(rows.len(), cols, 0.0);
    for (i, r) in rows.iter().enumerate() {
        for (j, v) in r.iter().enumerate() {
            m.set(i, j, *v);
        }
    }
    Ok(m)
}

const SAVE_HEADER: &str = "# JeraMath variables 1";
/// Headers that files saved under the app's earlier names carry.
const OLD_SAVE_HEADERS: &[&str] = &["# JeraLab variables 1", "# OctaveCraft variables 1"];

fn save_text(it: &Interp, names: &[String]) -> (String, Vec<String>) {
    let mut out = String::from(SAVE_HEADER);
    out.push('\n');
    let mut skipped = Vec::new();
    for (name, v) in &it.vars {
        if !names.is_empty() && !names.contains(name) {
            continue;
        }
        match v {
            Value::Num(m) => {
                out.push_str(&format!(
                    "# name: {name}\n# type: {}\n# rows: {}\n# columns: {}\n",
                    if m.logical { "bool" } else { "matrix" },
                    m.rows,
                    m.cols
                ));
                for r in 0..m.rows {
                    let line: Vec<String> = (0..m.cols).map(|j| format!("{}", m.get(r, j))).collect();
                    out.push_str(&line.join(" "));
                    out.push('\n');
                }
            }
            Value::Cplx(m) => {
                out.push_str(&format!("# name: {name}\n# type: complex\n# rows: {}\n# columns: {}\n", m.rows, m.cols));
                for r in 0..m.rows {
                    let line: Vec<String> = (0..m.cols).map(|j| format!("{} {}", m.get(r, j).re, m.get(r, j).im)).collect();
                    out.push_str(&line.join(" "));
                    out.push('\n');
                }
            }
            Value::Str(s) => out.push_str(&format!("# name: {name}\n# type: string\n# rows: 1\n# columns: 1\n{}\n", s.replace('\n', "\\n"))),
            other => skipped.push(format!("{name} ({})", other.type_name())),
        }
    }
    (out, skipped)
}

fn load_text(it: &mut Interp, text: &str, stem: &str) -> R<Vec<String>> {
    if text.starts_with("MATLAB") {
        return Err("load: binary .mat files of other programs can't be read; export the data there as text or CSV".into());
    }
    if !text.starts_with(SAVE_HEADER) && !OLD_SAVE_HEADERS.iter().any(|h| text.starts_with(h)) {
        let m = number_table(text).map_err(|e| format!("load: {e}"))?;
        let name: String = stem.chars().map(|ch| if ch.is_alphanumeric() || ch == '_' { ch } else { '_' }).collect();
        it.set(&name, Value::Num(m));
        return Ok(vec![name]);
    }
    let mut loaded = Vec::new();
    let mut lines = text.lines().skip(1).peekable();
    while let Some(line) = lines.next() {
        let Some(name) = line.strip_prefix("# name: ") else { continue };
        let mut field = |key: &str| -> R<String> {
            lines
                .next()
                .and_then(|l| l.strip_prefix(&format!("# {key}: ")).map(str::to_string))
                .ok_or_else(|| format!("load: the file is damaged near '{name}'"))
        };
        let kind = field("type")?;
        let rows: usize = field("rows")?.parse().map_err(|_| "load: bad size")?;
        let cols: usize = field("columns")?.parse().map_err(|_| "load: bad size")?;
        if kind == "string" {
            it.set(name, Value::Str(lines.next().unwrap_or("").replace("\\n", "\n")));
            loaded.push(name.to_string());
            continue;
        }
        let per = if kind == "complex" { 2 } else { 1 };
        let mut flat = Vec::with_capacity(rows * cols * per);
        for _ in 0..rows {
            let l = lines.next().ok_or("load: the file ends too soon")?;
            for p in l.split_whitespace() {
                flat.push(p.parse::<f64>().map_err(|_| format!("load: '{p}' is not a number"))?);
            }
        }
        if flat.len() != rows * cols * per {
            return Err(format!("load: '{name}' has the wrong number of values"));
        }
        if kind == "complex" {
            let mut m = super::complex::CMatrix::new(rows, cols, vec![c(0.0, 0.0); rows * cols]);
            for r in 0..rows {
                for j in 0..cols {
                    m.set(r, j, c(flat[(r * cols + j) * 2], flat[(r * cols + j) * 2 + 1]));
                }
            }
            it.set(name, Value::Cplx(m));
        } else {
            let mut m = if kind == "bool" { Matrix::logical(rows, cols, vec![0.0; rows * cols]) } else { Matrix::filled(rows, cols, 0.0) };
            for r in 0..rows {
                for j in 0..cols {
                    m.set(r, j, flat[r * cols + j]);
                }
            }
            it.set(name, Value::Num(m));
        }
        loaded.push(name.to_string());
    }
    Ok(loaded)
}

/// `G.Ts = 0.1`, `G.InputDelay = 2`, `G.num = [1 2]`…
pub fn sys_set_field(s: &mut Sys, f: &str, v: &Value) -> R<()> {
    let first = |v: &Value| -> R<Matrix> {
        match v {
            Value::Cell(cl) => num(cl.items.first().cloned().ok_or("empty cell")?),
            other => num(other.clone()),
        }
    };
    let scalar = |v: &Value| -> R<f64> { first(v)?.data.first().copied().ok_or_else(|| "expected a number".to_string()) };
    match f {
        "num" | "Numerator" => {
            let (_, d) = s.tf_data()?;
            let (ts, delay, var) = (s.ts, s.delay, s.var);
            *s = Sys::tf(first(v)?.data, d, ts)?;
            (s.delay, s.var) = (delay, var);
        }
        "den" | "Denominator" => {
            let (n, _) = s.tf_data()?;
            let (ts, delay, var) = (s.ts, s.delay, s.var);
            *s = Sys::tf(n, first(v)?.data, ts)?;
            (s.delay, s.var) = (delay, var);
        }
        "A" | "a" | "B" | "b" | "C" | "c" | "D" | "d" => {
            let (mut a, mut b, mut cm, mut d) = s.ss_data()?;
            let m = first(v)?;
            match f.to_ascii_lowercase().as_str() {
                "a" => a = m,
                "b" => b = m,
                "c" => cm = m,
                _ => d = m,
            }
            let (ts, delay) = (s.ts, s.delay);
            *s = Sys::ss(a, b, cm, d, ts)?;
            s.delay = delay;
        }
        "Ts" => {
            let ts = scalar(v)?;
            if (ts != 0.0) != s.is_discrete() {
                return Err("Ts: use c2d or d2c to change between continuous and discrete".into());
            }
            s.ts = ts;
        }
        "InputDelay" | "IODelay" | "OutputDelay" | "ioDelay" => {
            let t = scalar(v)?;
            if s.is_discrete() {
                return Err("delays of discrete systems are set by multiplying by z^-k".into());
            }
            if t < 0.0 {
                return Err("a delay can't be negative".into());
            }
            s.delay = t;
        }
        "Variable" => s.var = v.to_string().chars().next().unwrap_or(s.var),
        // Labels: kept nowhere, as nothing here reads them.
        "InputName" | "OutputName" | "u" | "y" => {
            let names: Vec<String> = match v {
                Value::Cell(cl) => cl.items.iter().map(ToString::to_string).collect(),
                other => vec![other.to_string()],
            };
            let (ny, nu) = s.io_size();
            let input = matches!(f, "InputName" | "u");
            if names.len() != if input { nu } else { ny } {
                return Err(format!(
                    "{f}: the system has {} {}, and {} names were given",
                    if input { nu } else { ny },
                    if input { "inputs" } else { "outputs" },
                    names.len()
                ));
            }
            if input { s.input_names = names } else { s.output_names = names }
        }
        "Name" | "StateName" | "Notes" | "UserData" | "TimeUnit" | "InputUnit" | "OutputUnit" | "InputGroup" | "OutputGroup" => {}
        other => return Err(format!("a system has no property '{other}' that can be set")),
    }
    Ok(())
}

fn routh_table(p: &[f64]) -> (Matrix, usize, bool) {
    let n = p.len();
    let cols = n.div_ceil(2);
    let mut t = Matrix::filled(n, cols, 0.0);
    for (k, v) in p.iter().enumerate() {
        t.set(k % 2, k / 2, *v);
    }
    let mut special = false;
    for r in 2..n {
        // A whole row of zeros: use the derivative of the auxiliary polynomial of the row above.
        let above_zero = (0..cols).all(|j| t.get(r - 1, j).abs() < 1e-12);
        if above_zero {
            special = true;
            let order = n - r; // the degree of the row r-2 polynomial is n-1-(r-2)
            for j in 0..cols {
                let power = order as f64 + 1.0 - 2.0 * j as f64;
                t.set(r - 1, j, t.get(r - 2, j) * power.max(0.0));
            }
        }
        if t.get(r - 1, 0).abs() < 1e-12 {
            // A zero in the first column: a small positive number takes its place.
            special = true;
            t.set(r - 1, 0, 1e-9);
        }
        for j in 0..cols - 1 {
            let v = (t.get(r - 1, 0) * t.get(r - 2, j + 1) - t.get(r - 2, 0) * t.get(r - 1, j + 1)) / t.get(r - 1, 0);
            t.set(r, j, if v.abs() < 1e-12 { 0.0 } else { v });
        }
    }
    let first: Vec<f64> = (0..n).map(|r| t.get(r, 0)).collect();
    let changes = first.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
    (t, changes, special)
}

fn jury_table(p: &[f64]) -> (Vec<Vec<f64>>, bool) {
    // P(z) = a0 z^n + … + an with a0 > 0; rows hold the coefficients from the constant term up.
    let lead = p[0];
    let mut asc: Vec<f64> = p.iter().rev().map(|v| if lead < 0.0 { -v } else { *v }).collect();
    let n = asc.len() - 1;
    let at = |z: f64| asc.iter().rev().fold(0.0, |acc, v| acc * z + v);
    let mut stable = asc[0].abs() < asc[n] && at(1.0) > 0.0 && (if n.is_multiple_of(2) { at(-1.0) > 0.0 } else { at(-1.0) < 0.0 });
    let mut rows = Vec::new();
    while asc.len() >= 3 {
        rows.push(asc.clone());
        rows.push(asc.iter().rev().copied().collect());
        let m = asc.len() - 1;
        let next: Vec<f64> = (0..m).map(|k| asc[0] * asc[k] - asc[m] * asc[m - k]).collect();
        if next.len() >= 3 {
            stable &= next[0].abs() > next[next.len() - 1].abs();
        }
        asc = next;
    }
    rows.truncate(rows.len().saturating_sub(1).max(1));
    (rows, stable)
}

fn filter(b: &[f64], a: &[f64], x: &[f64]) -> R<Vec<f64>> {
    let a0 = *a.first().filter(|v| **v != 0.0).ok_or("filter: the first coefficient of a can't be zero")?;
    let mut y = vec![0.0; x.len()];
    for n in 0..x.len() {
        let mut acc = 0.0;
        for (k, bk) in b.iter().enumerate().take(n + 1) {
            acc += bk * x[n - k];
        }
        for (k, ak) in a.iter().enumerate().skip(1).take(n) {
            acc -= ak * y[n - k];
        }
        y[n] = acc / a0;
    }
    Ok(y)
}

fn hinf(sys: &Sys) -> R<f64> {
    if !sys.is_stable()? && sys.poles()?.iter().any(|p| if sys.is_discrete() { p.abs() > 1.0 + 1e-9 } else { p.re > 1e-9 }) {
        return Ok(f64::INFINITY);
    }
    let top = if sys.is_discrete() { std::f64::consts::PI / sys.ts.abs().max(1e-12) } else { 1e6 };
    let gain = |w: f64| -> f64 {
        let p = if sys.is_discrete() { c(0.0, w * sys.ts.abs()).exp() } else { c(0.0, w) };
        freq::eval(sys, p).map(|v| v.abs()).unwrap_or(f64::INFINITY)
    };
    let n = 4000;
    let ws: Vec<f64> =
        (0..=n).map(|k| if sys.is_discrete() { top * k as f64 / n as f64 } else { 10f64.powf(-6.0 + 12.0 * k as f64 / n as f64) }).collect();
    let mut best = (gain(0.0), 0usize);
    for (k, w) in ws.iter().enumerate() {
        let g = gain(*w);
        if g > best.0 {
            best = (g, k);
        }
    }
    // Refine around the best sample by golden-section search.
    let (mut lo, mut hi) = (ws[best.1.saturating_sub(1)], ws[(best.1 + 1).min(n)]);
    let phi = 0.618_033_988_75;
    for _ in 0..60 {
        let (x1, x2) = (hi - phi * (hi - lo), lo + phi * (hi - lo));
        if gain(x1) > gain(x2) {
            hi = x2;
        } else {
            lo = x1;
        }
    }
    Ok(best.0.max(gain(0.5 * (lo + hi))))
}

fn h2(sys: &Sys) -> R<f64> {
    if !sys.is_stable()? {
        return Ok(f64::INFINITY);
    }
    let (a, b, cm, d) = sys.ss_data()?;
    let bbt = linalg::mul(&b, &b.transpose())?;
    let x = if sys.is_discrete() {
        linalg::dlyap(&a, &bbt)?
    } else {
        if d.data.iter().any(|v| *v != 0.0) {
            return Ok(f64::INFINITY);
        }
        linalg::lyap(&a, &bbt)?
    };
    let mut m = linalg::mul(&linalg::mul(&cm, &x)?, &cm.transpose())?;
    if sys.is_discrete() {
        m = linalg::add(&m, &linalg::mul(&d, &d.transpose())?, 1.0);
    }
    let trace: f64 = (0..m.rows.min(m.cols)).map(|k| m.get(k, k)).sum();
    Ok(trace.max(0.0).sqrt())
}

fn vec_shape(like: &Matrix, data: Vec<f64>) -> Value {
    if like.rows == 1 { Value::Num(Matrix::row(data)) } else { col(data) }
}

/// The help text for a command name: its usage from HINTS, what kind of thing it is, or the
/// nearest names. Used by `help`/`doc` and by the in-app command search.
pub fn help_text(it: &Interp, word: &str) -> String {
    if it.vars.contains_key(word) {
        format!("'{word}' es una variable del espacio de trabajo.")
    } else if it.functions.contains_key(word) {
        format!("'{word}' es una función definida en un script.")
    } else if let Some((_, hint)) = HINTS.iter().find(|(n, _)| *n == word) {
        format!("{word}:  {hint}")
    } else if super::builtins::exists(word) {
        format!("'{word}' es una función incluida en JeraMath (sin texto de ayuda todavía).")
    } else {
        let near: Vec<&str> = super::builtins::all_names().into_iter().filter(|n| n.contains(word)).take(12).collect();
        if near.is_empty() { format!("'{word}' no existe en JeraMath.") } else { format!("'{word}' no existe. Parecidas: {}", near.join(", ")) }
    }
}

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    let f = name;
    // Functions of numbers that also take a system.
    match (name, sys_of(args.first())) {
        ("exp", Some(s)) => {
            return Some((|| {
                let (n, d) = s.tf_data()?;
                let (n, d) = (trim(&n), trim(&d));
                if s.is_discrete() || n.len() != 2 || n[1] != 0.0 || d.len() != 1 || -n[0] / d[0] <= 0.0 {
                    return Err("exp of a system is only defined as a delay: exp(-T*s) with T > 0".into());
                }
                let mut g = Sys::gain(1.0, 0.0);
                g.delay = -n[0] / d[0];
                Ok(vec![sysv(g)])
            })());
        }
        ("inv", Some(s)) => return Some(s.inv().map(|g| vec![sysv(g)])),
        ("norm", Some(s)) => {
            return Some((|| {
                let inf = match args.get(1) {
                    None => false,
                    Some(Value::Str(t)) => t.eq_ignore_ascii_case("inf"),
                    Some(v) => num(v.clone())?.data.first().is_some_and(|x| x.is_infinite()),
                };
                Ok(m1(if inf { hinf(s)? } else { h2(s)? }))
            })());
        }
        ("tf", None) => {
            // tf({n11, n12; n21, n22}, {d11, …}): one transfer function per input-output pair.
            if let Some(Value::Cell(nc)) = args.first()
                && nc.items.len() > 1
            {
                return Some((|| {
                    let ts = match args.get(2) {
                        Some(v @ Value::Num(_)) => num(v.clone())?.data.first().copied().unwrap_or(0.0),
                        _ => 0.0,
                    };
                    let mut rows = Vec::new();
                    for r in 0..nc.rows {
                        let mut line = Vec::new();
                        for j in 0..nc.cols {
                            let k = j * nc.rows + r;
                            let den = match args.get(1) {
                                Some(Value::Cell(dc)) if dc.items.len() == nc.items.len() => num(dc.items[k].clone())?.data,
                                Some(Value::Cell(dc)) if dc.items.len() == 1 => num(dc.items[0].clone())?.data,
                                Some(v @ Value::Num(_)) => num(v.clone())?.data,
                                _ => return Err("tf: the denominators need the same layout as the numerators".into()),
                            };
                            line.push(sysv(Sys::tf(num(nc.items[k].clone())?.data, den, ts)?));
                        }
                        rows.push(line);
                    }
                    Ok(vec![super::builtins_ctrl::sys_concat(&rows)?])
                })());
            }
            return None;
        }
        ("step" | "stepplot", Some(_)) => {
            // step(G, opt) with opt = stepDataOptions('StepAmplitude', A)
            if let Some(Value::Struct(o)) = args.last()
                && let Some(amp) = o.get("StepAmplitude")
            {
                return Some((|| {
                    let k = num(amp.clone())?.data.first().copied().unwrap_or(1.0);
                    let mut scaled = Vec::new();
                    for a in &args[..args.len() - 1] {
                        scaled.push(match a {
                            Value::Sys(s) => sysv(Sys::mul(&Sys::gain(k, s.ts), s)?),
                            other => other.clone(),
                        });
                    }
                    super::builtins::call(it, "step", &scaled, nout)
                })());
            }
            return None;
        }
        _ => {}
    }
    if name == "help" {
        if args.is_empty() {
            return None;
        }
    } else if !NAMES.contains(&name) {
        return None;
    }
    Some(inner(it, f, args, nout))
}

fn inner(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    match name {
        "help" | "doc" | "which" | "lookfor" | "type" => {
            let word = arg_str(args, 0).ok_or(format!("{f}: which function?"))?;
            it.out.push_str(&help_text(it, &word));
            it.out.push('\n');
            Ok(Vec::new())
        }
        "pid" => {
            let g = |k: usize| if args.len() > k { arg_s(args, k, f) } else { Ok(0.0) };
            if args.is_empty() {
                return Ok(vec![sysv(Sys::gain(1.0, 0.0))]);
            }
            if let Some(Value::Sys(s)) = args.first() {
                return Ok(vec![sysv((**s).clone())]);
            }
            Ok(vec![sysv(pid(g(0)?, g(1)?, g(2)?, g(3)?, g(4)?)?)])
        }
        "pidstd" => {
            let kp = arg_s(args, 0, f)?;
            let ti = if args.len() > 1 { arg_s(args, 1, f)? } else { f64::INFINITY };
            let td = if args.len() > 2 { arg_s(args, 2, f)? } else { 0.0 };
            let n = if args.len() > 3 { arg_s(args, 3, f)? } else { f64::INFINITY };
            Ok(vec![sysv(pid(kp, if ti.is_finite() { kp / ti } else { 0.0 }, kp * td, if n.is_finite() && n != 0.0 { td / n } else { 0.0 }, 0.0)?)])
        }
        "pidtune" => Err(
            "pidtune: automatic tuning isn't available; tune with rlocus, margin or Ziegler-Nichols and build the controller with pid(Kp, Ki, Kd)"
                .into(),
        ),
        "sigma" => {
            let s = need_sys(args, 0, f)?;
            if !s.is_siso() {
                return Err("sigma: only systems of one input and one output".into());
            }
            bode_plot(it, &[s], None, true, Some("Singular Values".into()))?;
            Ok(Vec::new())
        }
        "rlocfind" => {
            let s = need_sys(args, 0, f)?;
            let p = match args.get(1) {
                Some(Value::Cplx(m)) if !m.is_empty() => m.get(0, 0),
                Some(Value::Num(m)) if !m.is_empty() => c(m.data[0], 0.0),
                _ => return Err("rlocfind: give the point, as in rlocfind(G, -1+2i) (picking it on the plot isn't available)".into()),
            };
            let g = freq::eval(&s, p)?;
            if g.abs() == 0.0 {
                return Err("rlocfind: the gain is infinite at a zero".into());
            }
            let k = 1.0 / g.abs();
            // One list per branch of the locus, each with the pole at this gain.
            let poles: Vec<C> = freq::rlocus(&s, &[k])?.into_iter().filter_map(|branch| branch.first().copied()).collect();
            Ok(vec![Value::scalar(k), ccol(poles)])
        }
        "gensig" => {
            let kind = arg_str(args, 0).ok_or("gensig: the first argument is 'sin', 'square' or 'pulse'")?;
            let tau = arg_s(args, 1, f)?;
            let tf = if args.len() > 2 { arg_s(args, 2, f)? } else { 5.0 * tau };
            let ts = if args.len() > 3 { arg_s(args, 3, f)? } else { tau / 64.0 };
            if tau <= 0.0 || ts <= 0.0 || tf / ts > 2e6 {
                return Err("gensig: the period and the sample time must be positive".into());
            }
            let n = (tf / ts + 1e-9).floor() as usize;
            let t: Vec<f64> = (0..=n).map(|k| k as f64 * ts).collect();
            let u: Vec<f64> = t
                .iter()
                .map(|t| {
                    let ph = (t / tau).rem_euclid(1.0);
                    match kind.as_str() {
                        "sin" | "sine" => (2.0 * std::f64::consts::PI * t / tau).sin(),
                        "square" => f64::from(ph >= 0.5 - 1e-12),
                        _ => f64::from(ph * tau < ts - 1e-12),
                    }
                })
                .collect();
            if !matches!(kind.as_str(), "sin" | "sine" | "square" | "pulse") {
                return Err("gensig: the kind is 'sin', 'square' or 'pulse'".into());
            }
            Ok(vec![col(u), col(t)])
        }
        "care" | "dare" => {
            let (a, b, q) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?, arg_m(args, 2, f)?);
            let r = if args.len() > 3 { arg_m(args, 3, f)? } else { Matrix::identity(b.cols) };
            let (k, x, e) = if name == "care" { design::lqr(&a, &b, &q, &r, None)? } else { design::dlqr(&a, &b, &q, &r)? };
            Ok(vec![Value::Num(x), ccol(e), Value::Num(k)])
        }
        "residuez" => {
            let (b, a) = (arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data);
            let a0 = *a.first().filter(|v| **v != 0.0).ok_or("residuez: the first coefficient of a can't be zero")?;
            // In x = z^-1 the coefficients ascend; divide in descending powers of x.
            let (mut num_d, den_d): (Vec<f64>, Vec<f64>) = (b.iter().rev().copied().collect(), a.iter().rev().copied().collect());
            let den_d = trim(&den_d);
            let mut k_desc = Vec::new();
            while num_d.len() >= den_d.len() && !den_d.is_empty() {
                let q = num_d[0] / den_d[0];
                k_desc.push(q);
                for (i, d) in den_d.iter().enumerate() {
                    num_d[i] -= q * d;
                }
                num_d.remove(0);
            }
            let k: Vec<f64> = k_desc.into_iter().rev().collect();
            let poles = linalg::roots_c(&a);
            for (i, p) in poles.iter().enumerate() {
                if poles.iter().enumerate().any(|(j, q)| j != i && (*p - *q).abs() < 1e-7 * (1.0 + p.abs())) {
                    return Err("residuez: repeated poles aren't supported".into());
                }
            }
            let mut r = Vec::new();
            for (i, p) in poles.iter().enumerate() {
                if p.abs() < 1e-12 {
                    return Err("residuez: a pole at z = 0; divide the polynomials first".into());
                }
                let x = c(1.0, 0.0) / *p;
                let mut den = c(a0, 0.0);
                for (j, q) in poles.iter().enumerate() {
                    if j != i {
                        den = den * (c(1.0, 0.0) - *q * x);
                    }
                }
                r.push(polyval_c(&num_d, x) / den);
            }
            Ok(vec![ccol(r), ccol(poles), Value::Num(Matrix::row(k))])
        }
        "filter" => {
            let (b, a, x) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?, arg_m(args, 2, f)?);
            let y = filter(&b.data, &a.data, &x.data)?;
            Ok(vec![vec_shape(&x, y)])
        }
        "impz" => {
            let (b, a) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?);
            let n = if args.len() > 2 { arg_s(args, 2, f)?.max(1.0) as usize } else { 30 };
            let mut x = vec![0.0; n];
            x[0] = 1.0;
            let h = filter(&b.data, &a.data, &x)?;
            let t: Vec<f64> = (0..n).map(|k| k as f64).collect();
            if nout == 0 {
                let ax = new_figure(it).axes_mut();
                let mut s = Series::line(t, h);
                s.style = LineStyle::Stem;
                s.marker = Some('o');
                ax.series.push(s);
                ax.title = "Impulse Response".into();
                ax.xlabel = "n (samples)".into();
                ax.ylabel = "Amplitude".into();
                ax.grid = true;
                return Ok(Vec::new());
            }
            Ok(vec![col(h), col(t)])
        }
        "freqz" => {
            let (b, a) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?);
            let n = if args.len() > 2 { arg_s(args, 2, f)?.max(2.0) as usize } else { 512 };
            let w: Vec<f64> = (0..n).map(|k| std::f64::consts::PI * k as f64 / n as f64).collect();
            // B and A are polynomials in z^-1.
            let at = |p: &[f64], w: f64| p.iter().enumerate().fold(c(0.0, 0.0), |acc, (k, v)| acc + c(0.0, -w * k as f64).exp() * c(*v, 0.0));
            let h: Vec<C> = w.iter().map(|w| at(&b.data, *w) / at(&a.data, *w)).collect();
            if nout == 0 {
                let ax = new_figure(it).axes_mut();
                ax.series.push(Series::line(
                    w.iter().map(|w| w / std::f64::consts::PI).collect(),
                    h.iter().map(|v| 20.0 * v.abs().max(1e-300).log10()).collect(),
                ));
                ax.title = "Frequency Response".into();
                ax.xlabel = "Normalized Frequency (×π rad/sample)".into();
                ax.ylabel = "Magnitude (dB)".into();
                ax.grid = true;
                return Ok(Vec::new());
            }
            Ok(vec![ccol(h), col(w)])
        }
        "d2d" => {
            let s = need_sys(args, 0, f)?;
            let ts = arg_s(args, 1, f)?;
            if !s.is_discrete() || s.ts <= 0.0 || ts <= 0.0 {
                return Err("d2d: needs a discrete system with a sample time, and a new positive sample time".into());
            }
            Ok(vec![sysv(design::c2d(&design::d2c(&s, Method::Zoh)?, ts, Method::Zoh)?)])
        }
        "routh" => {
            let p = trim(&arg_m(args, 0, f)?.data);
            if p.len() < 2 {
                return Err("routh: give the coefficients of a polynomial of degree 1 or more".into());
            }
            let (t, changes, special) = routh_table(&p);
            if nout == 0 {
                it.out.push_str("Routh table:\n");
                let n = p.len() - 1;
                for (r, line) in super::display::matrix_rows(&t, false).iter().enumerate() {
                    it.out.push_str(&format!("  s^{:<2}{line}\n", n - r));
                }
                if special {
                    it.out.push_str("(a zero in the first column or a row of zeros was replaced, as the method says)\n");
                }
                it.out.push_str(&format!(
                    "Sign changes in the first column: {changes}  ->  {}\n",
                    if changes == 0 { "no roots in the right half-plane".to_string() } else { format!("{changes} root(s) in the right half-plane") }
                ));
                return Ok(Vec::new());
            }
            Ok(vec![Value::Num(t), Value::scalar(changes as f64)])
        }
        "jury" => {
            let p = trim(&arg_m(args, 0, f)?.data);
            if p.len() < 3 {
                return Err("jury: give the coefficients of a polynomial in z of degree 2 or more".into());
            }
            let (rows, stable) = jury_table(&p);
            let width = rows.first().map_or(0, Vec::len);
            let mut t = Matrix::filled(rows.len(), width, 0.0);
            for (i, r) in rows.iter().enumerate() {
                for (j, v) in r.iter().enumerate() {
                    t.set(i, j, *v);
                }
            }
            if nout == 0 {
                it.out.push_str("Jury table (columns z^0, z^1, ...):\n");
                for line in super::display::matrix_rows(&t, false) {
                    it.out.push_str(&format!("{line}\n"));
                }
                it.out.push_str(if stable {
                    "All the roots are inside the unit circle: stable.\n"
                } else {
                    "The conditions fail: there are roots on or outside the unit circle.\n"
                });
                return Ok(Vec::new());
            }
            Ok(vec![Value::Num(t), Value::Num(Matrix::logical(1, 1, vec![f64::from(stable)]))])
        }
        "magic" => {
            let n = arg_s(args, 0, f)? as usize;
            let mut m = Matrix::filled(n, n, 0.0);
            if n % 2 == 1 {
                // The siamese method: up and right, down when the cell is taken.
                let (mut r, mut c0) = (0usize, n / 2);
                for k in 1..=n * n {
                    m.set(r, c0, k as f64);
                    let (nr, nc) = ((r + n - 1) % n, (c0 + 1) % n);
                    if m.get(nr, nc) != 0.0 {
                        r = (r + 1) % n;
                    } else {
                        (r, c0) = (nr, nc);
                    }
                }
            } else if n.is_multiple_of(4) && n > 0 {
                for r in 0..n {
                    for j in 0..n {
                        let k = (r * n + j + 1) as f64;
                        let keep = (r % 4 == j % 4) || (r % 4 + j % 4 == 3);
                        m.set(r, j, if keep { (n * n + 1) as f64 - k } else { k });
                    }
                }
            } else {
                return Err("magic: only odd sizes and multiples of 4 are available".into());
            }
            Ok(nm(m))
        }
        "demo" | "ejemplos" | "examples" => {
            it.show_examples = true;
            Ok(Vec::new())
        }
        "hasdelay" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![f64::from(need_sys(args, 0, f)?.delay != 0.0)]))]),
        "get" => {
            let s = need_sys(args, 0, f)?;
            let prop = arg_str(args, 1).ok_or("get: which property? as in get(G, 'num')")?;
            Ok(vec![super::builtins_ctrl::sys_field(&s, &prop)?])
        }
        "set" => {
            let mut s = need_sys(args, 0, f)?;
            for pair in args[1..].chunks(2) {
                let [Value::Str(prop), v] = pair else { return Err("set: give pairs of a property name and its value".into()) };
                sys_set_field(&mut s, prop, v)?;
            }
            if nout == 0 {
                warn("set(G, ...) doesn't change G here: write G = set(G, ...) or G.Property = value".into());
            }
            Ok(vec![sysv(s)])
        }
        "cart2pol" | "pol2cart" => {
            let (a, b) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?);
            if a.len() != b.len() {
                return Err(format!("{f}: the two arguments need the same size"));
            }
            let (mut p, mut q) = (a.clone(), a.clone());
            for k in 0..a.len() {
                let (u, v) = if name == "cart2pol" {
                    (b.data[k].atan2(a.data[k]), a.data[k].hypot(b.data[k]))
                } else {
                    (b.data[k] * a.data[k].cos(), b.data[k] * a.data[k].sin())
                };
                p.data[k] = u;
                q.data[k] = v;
            }
            Ok(vec![Value::Num(p), Value::Num(q)])
        }
        "hist" | "histogram" => {
            let y = arg_m(args, 0, f)?;
            let bins = if args.len() > 1 { arg_s(args, 1, f)?.max(1.0) as usize } else { 10 };
            let vals: Vec<f64> = y.data.iter().copied().filter(|v| v.is_finite()).collect();
            let (lo, hi) = vals.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
            if vals.is_empty() {
                return Err(format!("{f}: no data"));
            }
            let width = if hi > lo { (hi - lo) / bins as f64 } else { 1.0 };
            let mut counts = vec![0.0; bins];
            for v in &vals {
                counts[(((v - lo) / width) as usize).min(bins - 1)] += 1.0;
            }
            let centers: Vec<f64> = (0..bins).map(|k| lo + (k as f64 + 0.5) * width).collect();
            if nout == 0 {
                return super::builtins::call(it, "bar", &[Value::Num(Matrix::row(centers)), Value::Num(Matrix::row(counts))], 0);
            }
            Ok(vec![Value::Num(Matrix::row(counts)), Value::Num(Matrix::row(centers))])
        }
        "save" => {
            let file = arg_str(args, 0).unwrap_or_else(|| "variables".into());
            let names: Vec<String> = args.iter().skip(1).map(ToString::to_string).filter(|n| !n.starts_with('-')).collect();
            if let Some(missing) = names.iter().find(|n| !it.vars.contains_key(*n)) {
                return Err(format!("save: there is no variable '{missing}'"));
            }
            let path = file_path(it, &file, "mat")?;
            let (text, skipped) = save_text(it, &names);
            std::fs::write(&path, text).map_err(|e| format!("save: {e}"))?;
            if !skipped.is_empty() {
                warn(format!("save: only matrices and texts are saved; left out: {}", skipped.join(", ")));
            }
            Ok(Vec::new())
        }
        "load" => {
            let file = arg_str(args, 0).ok_or("load: which file?")?;
            let path = file_path(it, &file, "mat")?;
            let bytes = std::fs::read(&path).map_err(|_| {
                format!("load: there is no file '{}' in the app's folder", path.file_name().and_then(|n| n.to_str()).unwrap_or(&file))
            })?;
            let text = String::from_utf8(bytes)
                .map_err(|_| "load: binary .mat files of other programs can't be read; export the data there as text or CSV")?;
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("datos").to_string();
            load_text(it, &text, &stem)?;
            Ok(Vec::new())
        }
        "csvread" | "dlmread" | "readmatrix" => {
            let file = arg_str(args, 0).ok_or(format!("{f}: which file?"))?;
            let path = file_path(it, &file, "csv")?;
            let text = std::fs::read_to_string(&path).map_err(|_| format!("{f}: there is no readable file '{file}' in the app's folder"))?;
            Ok(nm(number_table(&text).map_err(|e| format!("{f}: {e}"))?))
        }
        "csvwrite" | "dlmwrite" | "writematrix" => {
            let (file, m) = match (args.first(), args.get(1)) {
                (Some(Value::Str(s)), Some(v)) | (Some(v), Some(Value::Str(s))) => (s.clone(), num(v.clone())?),
                _ => return Err(format!("{f}: give a file name and a matrix")),
            };
            let path = file_path(it, &file, "csv")?;
            let mut text = String::new();
            for r in 0..m.rows {
                let line: Vec<String> = (0..m.cols).map(|j| format!("{}", m.get(r, j))).collect();
                text.push_str(&line.join(","));
                text.push('\n');
            }
            std::fs::write(&path, text).map_err(|e| format!("{f}: {e}"))?;
            Ok(Vec::new())
        }
        "stepDataOptions" => {
            let mut o = Fields::new();
            o.insert("InputOffset".into(), Value::scalar(0.0));
            o.insert("StepAmplitude".into(), Value::scalar(1.0));
            for pair in args.chunks(2) {
                let [Value::Str(k), v] = pair else { return Err("stepDataOptions: give pairs of a name and a value".into()) };
                if k != "StepAmplitude" {
                    return Err(format!("stepDataOptions: only 'StepAmplitude' is supported, not '{k}'"));
                }
                o.insert(k.clone(), v.clone());
            }
            Ok(vec![Value::Struct(Box::new(o))])
        }
        "ltiview" | "linearSystemAnalyzer" => {
            warn(format!("{f}: the interactive viewer isn't available; this is the step response"));
            let systems: Vec<Value> = args.iter().filter(|a| matches!(a, Value::Sys(_))).cloned().collect();
            super::builtins::call(it, "step", &systems, 0)
        }
        "sisotool" | "rltool" | "controlSystemDesigner" => {
            warn(format!("{f}: the interactive designer isn't available; this is the root locus"));
            let systems: Vec<Value> = args.iter().filter(|a| matches!(a, Value::Sys(_))).take(1).cloned().collect();
            super::builtins::call(it, "rlocus", &systems, 0)
        }
        "print" | "saveas" => Err(format!("{f}: figures can't be saved to a file yet; take a screenshot of the plot")),
        "contour" | "contourf" => Err(format!("{f}: plots in three dimensions aren't available yet")),
        "cd" | "diary" | "edit" | "open" => Err(format!("{f}: not available in the app; scripts and models open from the folder panel")),
        _ => Err(format!("'{name}' is not defined")),
    }
}

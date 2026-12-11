//! Built-ins that take any kind of value: complex-aware maths, sizes and types, structs and
//! cells, function handles, plotting with subplots and log axes, linear algebra (eigenvectors,
//! SVD, matrix functions) and numerical methods (ODE solvers, root finding, minimisation,
//! integration). Returns `None` for a name it doesn't know.

use std::rc::Rc;

use super::builtins::{arg_m, arg_s, arg_str, conv, cumulative, general, m1, nm, polyval, short};
use super::complex::{C, CMatrix, c, fmt_c, polyval_c};
use super::interp::{Axes, Figure, Interp, LineStyle, R, Series, b, cnum, concat, num};
use super::linalg;
use super::value::{Cell, Fields, Func, Matrix, Value};

pub const NAMES: &[&str] = &[
    "i",
    "j",
    "I",
    "J",
    "sin",
    "cos",
    "exp",
    "log",
    "sqrt",
    "abs",
    "angle",
    "arg",
    "real",
    "imag",
    "conj",
    "isreal",
    "complex",
    "sum",
    "prod",
    "mean",
    "cumsum",
    "max",
    "min",
    "sort",
    "find",
    "transpose",
    "inv",
    "det",
    "diag",
    "polyval",
    "poly",
    "roots",
    "num2str",
    "int2str",
    "size",
    "numel",
    "length",
    "ndims",
    "isempty",
    "isscalar",
    "isvector",
    "isrow",
    "iscolumn",
    "isnumeric",
    "ischar",
    "iscell",
    "isstruct",
    "isa",
    "class",
    "islogical",
    "is_function_handle",
    "disp",
    "display",
    "plot",
    "stairs",
    "stem",
    "semilogx",
    "semilogy",
    "loglog",
    "scatter",
    "bar",
    "area",
    "title",
    "xlabel",
    "ylabel",
    "legend",
    "grid",
    "hold",
    "figure",
    "clf",
    "close",
    "axis",
    "xlim",
    "ylim",
    "subplot",
    "sgtitle",
    "suptitle",
    "text",
    "gtext",
    "who",
    "whos",
    "exist",
    "isfield",
    "struct",
    "fieldnames",
    "rmfield",
    "setfield",
    "getfield",
    "cell",
    "cellfun",
    "arrayfun",
    "feval",
    "func2str",
    "str2func",
    "ode45",
    "ode23s",
    "ode23t",
    "ode23",
    "ode15s",
    "ode113",
    "fzero",
    "fsolve",
    "fminsearch",
    "fminbnd",
    "integral",
    "quad",
    "quadl",
    "input",
    "pause",
    "drawnow",
    "beep",
    "keyboard",
    "eig",
    "expm",
    "logm",
    "sqrtm",
    "svd",
    "norm",
    "cond",
    "pinv",
    "null",
    "orth",
    "help",
    "strrep",
    "strsplit",
    "strjoin",
    "strtrim",
    "polyder",
    "polyint",
    "meshgrid",
    "isequal",
    "deal",
    "cat",
    "horzcat",
    "vertcat",
    "num2cell",
    "cell2mat",
    "nargin",
    "nargout",
    "lsqr",
    "linsolve",
    "mldivide",
    "tril",
    "triu",
    "chol",
    "lu",
    "qr",
    "rref",
    "length",
    "numel",
    "fprintf_",
    "datestr",
    "now",
    "clock",
    "cputime",
    "isvarname",
    "contains",
    "regexprep",
    "abs",
    "sign",
    "hypot",
    "isinf",
    "isnan",
    "isfinite",
    "dec2bin",
    "bin2dec",
    "floor",
    "ceil",
    "round",
    "fix",
];

pub(crate) fn cell_of(items: Vec<Value>, column: bool) -> Value {
    let n = items.len();
    Value::Cell(Box::new(Cell { rows: if column { n } else { 1 }, cols: if column { 1 } else { n }, items }))
}

fn logical(v: bool) -> Vec<Value> {
    vec![Value::Num(Matrix::logical(1, 1, vec![b(v)]))]
}

fn arg_c(args: &[Value], k: usize, f: &str) -> R<CMatrix> {
    match args.get(k) {
        Some(v) => cnum(v.clone()),
        None => Err(format!("{f}: needs at least {} argument(s)", k + 1)),
    }
}

fn is_complex(args: &[Value]) -> bool {
    args.iter().any(|a| matches!(a, Value::Cplx(_)))
}

/// Applies f to each element (complex), going back to real when every result is real.
fn cmap(args: &[Value], f: &str, g: impl Fn(C) -> C) -> R<Vec<Value>> {
    Ok(vec![arg_c(args, 0, f)?.map(g).into_value()])
}

fn creduce(m: &CMatrix, f: impl Fn(&[C]) -> C) -> CMatrix {
    if m.rows == 1 || m.cols == 1 {
        return CMatrix::scalar(f(&m.data));
    }
    CMatrix::new(1, m.cols, (0..m.cols).map(|col| f(&m.data[col * m.rows..(col + 1) * m.rows])).collect())
}

// ----- plotting -----

fn current_figure(it: &mut Interp) -> &mut Figure {
    let idx = match it.current_fig {
        Some(i) if i < it.figures.len() => i,
        _ => {
            it.figures.push(Figure::single());
            it.figures.len() - 1
        }
    };
    it.current_fig = Some(idx);
    &mut it.figures[idx]
}

/// The axes plotting goes to; without `hold on` they are cleared first.
pub(crate) fn plot_axes(it: &mut Interp) -> &mut Axes {
    let hold = it.hold;
    let ax = current_figure(it).axes_mut();
    if !hold {
        let keep_title = std::mem::take(&mut ax.title);
        *ax = Axes { title: keep_title, ..Axes::default() };
        ax.title.clear();
    }
    ax
}

const PROPS: [&str; 12] = [
    "linewidth",
    "markersize",
    "color",
    "displayname",
    "linestyle",
    "marker",
    "markerfacecolor",
    "markeredgecolor",
    "fontsize",
    "location",
    "interpreter",
    "fontweight",
];

/// Plot arguments: y | x, y | x, y, fmt | x1, y1, fmt1, x2, y2, … plus name/value pairs.
pub fn plot_series(args: &[Value]) -> R<Vec<Series>> {
    let mut out = Vec::new();
    let mut pending: Vec<Value> = Vec::new();
    let mut k = 0;
    let mut label: Option<String> = None;
    let mut rgb: Option<[u8; 3]> = None;
    let mut width: Option<f32> = None;
    let flush = |pending: &mut Vec<Value>, fmt: Option<&str>, out: &mut Vec<Series>| -> R<()> {
        if pending.is_empty() {
            return Ok(());
        }
        let (x, y): (Matrix, Matrix) = if pending.len() == 1 {
            let v = pending.remove(0);
            if let Value::Cplx(z) = v {
                // plot(z): real against imaginary part.
                (z.re(), z.im())
            } else {
                let y = num(v)?;
                let n = if y.rows == 1 || y.cols == 1 { y.len() } else { y.rows };
                (Matrix::row((1..=n).map(|v| v as f64).collect()), y)
            }
        } else {
            let y = num(pending.remove(1))?;
            let x = num(pending.remove(0))?;
            (x, y)
        };
        let (mut color, mut dashed, mut marker, mut line) = (None, false, None, true);
        if let Some(f) = fmt {
            color = f.chars().find(|ch| "rgbcmykw".contains(*ch));
            dashed = f.contains("--") || f.contains(':') || f.contains("-.");
            marker = f.chars().find(|ch| "ox*.+sd^v<>ph".contains(*ch)).filter(|m| !(*m == '.' && f.contains("-.")));
            line = marker.is_none() || f.contains('-') || f.contains(':');
        }
        let ys: Vec<Vec<f64>> = if y.rows == 1 || y.cols == 1 {
            vec![y.data.clone()]
        } else if (x.rows == 1 || x.cols == 1) && x.len() == y.cols && x.len() != y.rows {
            let t = y.transpose();
            (0..t.cols).map(|col| t.data[col * t.rows..(col + 1) * t.rows].to_vec()).collect()
        } else {
            (0..y.cols).map(|col| y.data[col * y.rows..(col + 1) * y.rows].to_vec()).collect()
        };
        for yv in ys {
            let xv = if x.len() == yv.len() {
                x.data.clone()
            } else if x.rows == yv.len() && x.cols > 1 {
                x.data[..yv.len()].to_vec()
            } else {
                return Err(format!("plot: x has {} points but y has {}", x.len(), yv.len()));
            };
            out.push(Series { color, dashed, marker, line, ..Series::line(xv, yv) });
        }
        Ok(())
    };
    while k < args.len() {
        match &args[k] {
            Value::Str(f) if PROPS.contains(&f.to_ascii_lowercase().as_str()) => {
                if f.eq_ignore_ascii_case("displayname")
                    && let Some(Value::Str(l)) = args.get(k + 1)
                {
                    label = Some(l.clone());
                }
                if f.eq_ignore_ascii_case("linewidth")
                    && let Some(Value::Num(m)) = args.get(k + 1)
                    && !m.is_empty()
                {
                    width = Some(m.data[0] as f32);
                }
                if f.eq_ignore_ascii_case("color") {
                    match args.get(k + 1) {
                        Some(Value::Num(m)) if m.len() >= 3 => {
                            let ch = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                            rgb = Some([ch(m.data[0]), ch(m.data[1]), ch(m.data[2])]);
                        }
                        Some(Value::Str(name)) => {
                            rgb = match name.as_str() {
                                "red" | "r" => Some([224, 27, 27]),
                                "green" | "g" => Some([28, 163, 42]),
                                "blue" | "b" => Some([27, 47, 224]),
                                "black" | "k" => Some([16, 16, 16]),
                                "cyan" | "c" => Some([16, 184, 200]),
                                "magenta" | "m" => Some([200, 32, 200]),
                                "yellow" | "y" => Some([216, 192, 0]),
                                _ => None,
                            };
                        }
                        _ => {}
                    }
                }
                k += 2;
                continue;
            }
            Value::Str(f) => {
                let f = f.clone();
                flush(&mut pending, Some(&f), &mut out)?;
            }
            v => {
                if pending.len() == 2 {
                    flush(&mut pending, None, &mut out)?;
                }
                pending.push(v.clone());
            }
        }
        k += 1;
    }
    flush(&mut pending, None, &mut out)?;
    if let (Some(l), Some(last)) = (label, out.last_mut()) {
        last.label = Some(l);
    }
    for s in &mut out {
        if rgb.is_some() {
            s.rgb = rgb;
        }
        if width.is_some() {
            s.width = width;
        }
    }
    Ok(out)
}

fn on_off(args: &[Value], current: bool) -> bool {
    match arg_str(args, 0).as_deref() {
        Some("on") | Some("minor") => true,
        Some("off") => false,
        _ => !current,
    }
}

/// Draws lines on the current axes, as `plot` does (also used by step, bode, rlocus…).
pub fn add_series(it: &mut Interp, series: Vec<Series>) {
    let ax = plot_axes(it);
    ax.series.extend(series);
}

// ----- numerical methods -----

fn call_scalar(it: &mut Interp, f: &Value, x: f64) -> R<f64> {
    let out = it.call_value(f, vec![Value::scalar(x)], 1)?;
    match out.first() {
        Some(Value::Num(m)) if !m.is_empty() => Ok(m.data[0]),
        Some(Value::Sym(s)) => s.to_number().ok_or_else(|| "the function gave a symbolic value".into()),
        _ => Err("the function must give one number".into()),
    }
}

fn call_vec(it: &mut Interp, f: &Value, args: Vec<Value>) -> R<Vec<f64>> {
    let out = it.call_value(f, args, 1)?;
    match out.into_iter().next() {
        Some(v) => Ok(num(v)?.data),
        None => Err("the function gives no value".into()),
    }
}

/// Dormand–Prince 5(4) with adaptive steps (Hairer, Nørsett & Wanner, *Solving Ordinary
/// Differential Equations I*, §II.5). Returns the times and the states at each.
fn ode_dp(it: &mut Interp, f: &Value, tspan: &[f64], y0: &[f64], rtol: f64, atol: f64) -> R<(Vec<f64>, Vec<Vec<f64>>)> {
    const A: [[f64; 6]; 6] = [
        [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
        [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
        [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
        [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
        [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
    ];
    const CC: [f64; 7] = [0.0, 0.2, 0.3, 0.8, 8.0 / 9.0, 1.0, 1.0];
    const E: [f64; 7] = [71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0];
    let n = y0.len();
    let t0 = tspan[0];
    let tf = tspan[tspan.len() - 1];
    let dir = if tf >= t0 { 1.0 } else { -1.0 };
    let deriv = |it: &mut Interp, t: f64, y: &[f64]| -> R<Vec<f64>> {
        let d = call_vec(it, f, vec![Value::scalar(t), Value::Num(Matrix::new(n, 1, y.to_vec()))])?;
        if d.len() != n {
            return Err(format!("the ODE function gives {} values but the state has {n}", d.len()));
        }
        Ok(d)
    };
    let mut t = t0;
    let mut y = y0.to_vec();
    let mut ts = vec![t];
    let mut ys = vec![y.clone()];
    let mut h = ((tf - t0).abs() / 100.0).max(1e-12) * dir;
    let mut k1 = deriv(it, t, &y)?;
    let mut steps = 0;
    while (tf - t) * dir > 1e-12 * tf.abs().max(1.0) {
        steps += 1;
        if steps > 200_000 {
            return Err("ode45: too many steps (a stiff or diverging system?)".into());
        }
        if (t + h - tf) * dir > 0.0 {
            h = tf - t;
        }
        let mut ks = vec![k1.clone()];
        for s in 0..6 {
            let yi: Vec<f64> = (0..n).map(|i| y[i] + h * (0..=s).map(|j| A[s][j] * ks[j][i]).sum::<f64>()).collect();
            ks.push(deriv(it, t + CC[s + 1] * h, &yi)?);
        }
        // ks[6] is f at the 5th-order solution (FSAL).
        let y5: Vec<f64> = (0..n).map(|i| y[i] + h * (0..6).map(|j| A[5][j] * ks[j][i]).sum::<f64>()).collect();
        let err = (0..n)
            .map(|i| {
                let e = h * (0..7).map(|j| E[j] * ks[j][i]).sum::<f64>();
                let sc = atol + rtol * y[i].abs().max(y5[i].abs());
                (e / sc).powi(2)
            })
            .sum::<f64>()
            / n.max(1) as f64;
        let err = err.sqrt();
        if err <= 1.0 || h.abs() < 1e-14 {
            t += h;
            y = y5;
            k1 = ks[6].clone();
            ts.push(t);
            ys.push(y.clone());
            if y.iter().any(|v| !v.is_finite()) {
                return Err("ode45: the solution diverged".into());
            }
        }
        let factor = if err == 0.0 { 5.0 } else { (0.9 * err.powf(-0.2)).clamp(0.2, 5.0) };
        h *= factor;
    }
    if tspan.len() > 2 {
        // Values at the requested times, by linear interpolation of the accepted steps.
        let mut out_y = Vec::with_capacity(tspan.len());
        let mut j = 0;
        for &tq in tspan {
            while j + 1 < ts.len() && (ts[j + 1] - tq) * dir < 0.0 {
                j += 1;
            }
            let (ta, tb) = (ts[j], ts[(j + 1).min(ts.len() - 1)]);
            let fr = if tb != ta { (tq - ta) / (tb - ta) } else { 0.0 };
            let yb = &ys[(j + 1).min(ys.len() - 1)];
            out_y.push((0..n).map(|i| ys[j][i] + fr * (yb[i] - ys[j][i])).collect());
        }
        return Ok((tspan.to_vec(), out_y));
    }
    // Densify a little for smooth plots: 4 points per step.
    let mut dt = Vec::new();
    let mut dy = Vec::new();
    for k in 0..ts.len() {
        if k > 0 {
            for q in 1..4 {
                let fr = q as f64 / 4.0;
                dt.push(ts[k - 1] + fr * (ts[k] - ts[k - 1]));
                dy.push((0..n).map(|i| ys[k - 1][i] + fr * (ys[k][i] - ys[k - 1][i])).collect::<Vec<f64>>());
            }
        }
        dt.push(ts[k]);
        dy.push(ys[k].clone());
    }
    Ok((dt, dy))
}

fn options_tol(args: &[Value]) -> (f64, f64) {
    let mut rtol = 1e-3;
    let mut atol = 1e-6;
    if let Some(Value::Struct(o)) = args.get(3) {
        if let Some(Value::Num(m)) = o.get("RelTol")
            && !m.is_empty()
        {
            rtol = m.data[0];
        }
        if let Some(Value::Num(m)) = o.get("AbsTol")
            && !m.is_empty()
        {
            atol = m.data[0];
        }
    }
    (rtol, atol)
}

fn fzero(it: &mut Interp, f: &Value, x0: &Matrix) -> R<f64> {
    let (mut a, mut bb) = if x0.len() >= 2 {
        (x0.data[0], x0.data[1])
    } else {
        // Look outward from x0 for a sign change.
        let x = x0.data.first().copied().unwrap_or(0.0);
        let fx = call_scalar(it, f, x)?;
        if fx == 0.0 {
            return Ok(x);
        }
        let mut found = None;
        let mut dx = if x == 0.0 { 0.01 } else { x.abs() / 50.0 };
        for _ in 0..200 {
            for cand in [x - dx, x + dx] {
                let fc = call_scalar(it, f, cand)?;
                if fc.is_finite() && fc * fx <= 0.0 {
                    found = Some(if cand < x { (cand, x) } else { (x, cand) });
                    break;
                }
            }
            if found.is_some() {
                break;
            }
            dx *= 1.6;
        }
        found.ok_or("fzero: found no sign change around the starting point")?
    };
    let mut fa = call_scalar(it, f, a)?;
    let mut fb = call_scalar(it, f, bb)?;
    if fa * fb > 0.0 {
        return Err("fzero: the function has the same sign at both ends of the interval".into());
    }
    // Bisection with secant steps (Illinois method).
    let mut side = 0;
    for _ in 0..200 {
        let cc = (a * fb - bb * fa) / (fb - fa);
        let cc = if cc.is_finite() && cc > a.min(bb) && cc < a.max(bb) { cc } else { (a + bb) / 2.0 };
        let fc = call_scalar(it, f, cc)?;
        if fc == 0.0 || (bb - a).abs() < 1e-15 * (1.0 + cc.abs()) {
            return Ok(cc);
        }
        if fc * fb < 0.0 {
            a = bb;
            fa = fb;
            side = 0;
        } else {
            if side == 1 {
                fa /= 2.0;
            }
            side = 1;
        }
        bb = cc;
        fb = fc;
        if (bb - a).abs() < 1e-14 * (1.0 + bb.abs()) {
            break;
        }
    }
    Ok(bb)
}

fn fminsearch(it: &mut Interp, f: &Value, x0: &Matrix) -> R<(Matrix, f64)> {
    let n = x0.len();
    let eval = |it: &mut Interp, x: &[f64]| -> R<f64> {
        let out = it.call_value(f, vec![Value::Num(Matrix::new(x0.rows, x0.cols, x.to_vec()))], 1)?;
        match out.first() {
            Some(Value::Num(m)) if !m.is_empty() => Ok(m.data[0]),
            _ => Err("fminsearch: the function must give one number".into()),
        }
    };
    let mut simplex: Vec<Vec<f64>> = vec![x0.data.clone()];
    for i in 0..n {
        let mut p = x0.data.clone();
        p[i] = if p[i] != 0.0 { p[i] * 1.05 } else { 0.00025 };
        simplex.push(p);
    }
    let mut fv: Vec<f64> = simplex.iter().map(|p| eval(it, p)).collect::<R<_>>()?;
    for _ in 0..200 * n.max(1) {
        let mut order: Vec<usize> = (0..=n).collect();
        order.sort_by(|&a, &bb| fv[a].total_cmp(&fv[bb]));
        simplex = order.iter().map(|&k| simplex[k].clone()).collect();
        fv = order.iter().map(|&k| fv[k]).collect();
        if (fv[n] - fv[0]).abs() <= 1e-8 * (1.0 + fv[0].abs())
            && simplex.iter().all(|p| p.iter().zip(&simplex[0]).all(|(a, bb)| (a - bb).abs() <= 1e-8 * (1.0 + bb.abs())))
        {
            break;
        }
        let centroid: Vec<f64> = (0..n).map(|i| simplex[..n].iter().map(|p| p[i]).sum::<f64>() / n as f64).collect();
        let along = |t: f64| -> Vec<f64> { (0..n).map(|i| centroid[i] + t * (simplex[n][i] - centroid[i])).collect() };
        let xr = along(-1.0);
        let fr = eval(it, &xr)?;
        if fr < fv[0] {
            let xe = along(-2.0);
            let fe = eval(it, &xe)?;
            if fe < fr {
                simplex[n] = xe;
                fv[n] = fe;
            } else {
                simplex[n] = xr;
                fv[n] = fr;
            }
        } else if fr < fv[n - 1] {
            simplex[n] = xr;
            fv[n] = fr;
        } else {
            let (xc, fc) = if fr < fv[n] {
                let x = along(-0.5);
                let fx = eval(it, &x)?;
                (x, fx)
            } else {
                let x = along(0.5);
                let fx = eval(it, &x)?;
                (x, fx)
            };
            if fc < fv[n].min(fr) {
                simplex[n] = xc;
                fv[n] = fc;
            } else {
                for k in 1..=n {
                    simplex[k] = (0..n).map(|i| simplex[0][i] + 0.5 * (simplex[k][i] - simplex[0][i])).collect();
                    fv[k] = eval(it, &simplex[k])?;
                }
            }
        }
    }
    let best = (0..=n).min_by(|&a, &bb| fv[a].total_cmp(&fv[bb])).unwrap_or(0);
    Ok((Matrix::new(x0.rows, x0.cols, simplex[best].clone()), fv[best]))
}

fn integral(it: &mut Interp, f: &Value, a: f64, bb: f64) -> R<f64> {
    // Adaptive Simpson; infinite limits through x = t/(1-t²).
    if a.is_infinite() || bb.is_infinite() {
        let g = |it: &mut Interp, t: f64| -> R<f64> {
            let x = t / (1.0 - t * t);
            let dx = (1.0 + t * t) / (1.0 - t * t).powi(2);
            Ok(call_scalar(it, f, x)? * dx)
        };
        let ta = if a.is_infinite() { -1.0 + 1e-9 } else { solve_t(a) };
        let tb = if bb.is_infinite() { 1.0 - 1e-9 } else { solve_t(bb) };
        return simpson(it, &g, ta, tb, 1e-10, 40);
    }
    let g = |it: &mut Interp, x: f64| call_scalar(it, f, x);
    simpson(it, &g, a, bb, 1e-10, 40)
}

fn solve_t(x: f64) -> f64 {
    // t/(1-t²) = x → x t² + t - x = 0
    if x == 0.0 { 0.0 } else { (-1.0 + (1.0 + 4.0 * x * x).sqrt()) / (2.0 * x) }
}

fn simpson(it: &mut Interp, g: &dyn Fn(&mut Interp, f64) -> R<f64>, a: f64, bb: f64, tol: f64, depth: usize) -> R<f64> {
    let m = (a + bb) / 2.0;
    let (fa, fm, fb) = (g(it, a)?, g(it, m)?, g(it, bb)?);
    let whole = (bb - a) / 6.0 * (fa + 4.0 * fm + fb);
    simpson_rec(it, g, a, bb, fa, fm, fb, whole, tol, depth)
}

#[allow(clippy::too_many_arguments)]
fn simpson_rec(
    it: &mut Interp,
    g: &dyn Fn(&mut Interp, f64) -> R<f64>,
    a: f64,
    bb: f64,
    fa: f64,
    fm: f64,
    fb: f64,
    whole: f64,
    tol: f64,
    depth: usize,
) -> R<f64> {
    let m = (a + bb) / 2.0;
    let (lm, rm) = ((a + m) / 2.0, (m + bb) / 2.0);
    let (flm, frm) = (g(it, lm)?, g(it, rm)?);
    let left = (m - a) / 6.0 * (fa + 4.0 * flm + fm);
    let right = (bb - m) / 6.0 * (fm + 4.0 * frm + fb);
    if depth == 0 || (left + right - whole).abs() <= 15.0 * tol {
        return Ok(left + right + (left + right - whole) / 15.0);
    }
    Ok(simpson_rec(it, g, a, m, fa, flm, fm, left, tol / 2.0, depth - 1)? + simpson_rec(it, g, m, bb, fm, frm, fb, right, tol / 2.0, depth - 1)?)
}

// ----- linear algebra -----

/// Singular values (descending) and the right singular vectors, from AᵀA.
fn svd_parts(a: &Matrix) -> (Vec<f64>, Matrix) {
    let ata = linalg::mul(&a.transpose(), a).unwrap_or_else(|_| Matrix::identity(a.cols));
    let (vals, vecs) = linalg::eig_sym(&ata);
    let n = vals.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&x, &y| vals[y].total_cmp(&vals[x]));
    let s: Vec<f64> = order.iter().map(|&k| vals[k].max(0.0).sqrt()).collect();
    let mut v = Matrix::filled(n, n, 0.0);
    for (j, &k) in order.iter().enumerate() {
        for r in 0..n {
            v.set(r, j, vecs.get(r, k));
        }
    }
    (s, v)
}

fn gram_schmidt_complete(u: &mut Matrix, from: usize) {
    let m = u.rows;
    let mut col = from;
    let mut e = 0;
    while col < u.cols && e < m {
        let mut v: Vec<f64> = (0..m).map(|r| if r == e { 1.0 } else { 0.0 }).collect();
        for j in 0..col {
            let d: f64 = (0..m).map(|r| u.get(r, j) * v[r]).sum();
            for (r, vr) in v.iter_mut().enumerate() {
                *vr -= d * u.get(r, j);
            }
        }
        let nrm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        e += 1;
        if nrm > 1e-8 {
            for (r, vr) in v.iter().enumerate() {
                u.set(r, col, vr / nrm);
            }
            col += 1;
        }
    }
}

fn svd_full(a: &Matrix) -> (Matrix, Matrix, Matrix) {
    let (s, v) = svd_parts(a);
    let (m, n) = (a.rows, a.cols);
    let mut u = Matrix::filled(m, m, 0.0);
    let mut filled = 0;
    let av = linalg::mul(a, &v).unwrap_or_else(|_| Matrix::filled(m, n, 0.0));
    for j in 0..n.min(m) {
        if s[j] > 1e-12 * s[0].max(1e-300) {
            for r in 0..m {
                u.set(r, j, av.get(r, j) / s[j]);
            }
            filled = j + 1;
        } else {
            break;
        }
    }
    gram_schmidt_complete(&mut u, filled);
    let mut sm = Matrix::filled(m, n, 0.0);
    for (k, sv) in s.iter().enumerate().take(m.min(n)) {
        sm.set(k, k, *sv);
    }
    (u, sm, v)
}

fn eig_values(a: &Matrix) -> R<Vec<C>> {
    linalg::eigvals(a)
}

fn eig_full(a: &CMatrix) -> R<(CMatrix, CMatrix)> {
    let n = a.rows;
    let real = a.data.iter().all(|v| v.im == 0.0);
    if real {
        let ar = a.re();
        if linalg::is_symmetric(&ar) {
            let (vals, vecs) = linalg::eig_sym(&ar);
            let mut d = CMatrix::new(n, n, vec![C::default(); n * n]);
            for (k, v) in vals.iter().enumerate() {
                d.set(k, k, C::real(*v));
            }
            return Ok((CMatrix::from_real(&vecs), d));
        }
    }
    let vals = if real { eig_values(&a.re())? } else { return Err("eig: complex matrices aren't supported yet".into()) };
    let mut vmat = CMatrix::new(n, n, vec![C::default(); n * n]);
    let mut d = CMatrix::new(n, n, vec![C::default(); n * n]);
    for (k, &lam) in vals.iter().enumerate() {
        let v = linalg::null_vector(a, lam);
        for (r, x) in v.data.iter().enumerate() {
            vmat.set(r, k, *x);
        }
        d.set(k, k, lam);
    }
    Ok((vmat, d))
}

fn class_of(v: &Value) -> &'static str {
    match v {
        Value::Num(m) if m.logical => "logical",
        Value::Cplx(_) => "double",
        other => other.type_name(),
    }
}

fn values_equal(a: &Value, bv: &Value) -> bool {
    match (a, bv) {
        (Value::Num(x), Value::Num(y)) => x.rows == y.rows && x.cols == y.cols && x.data == y.data,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Cplx(x), Value::Cplx(y)) => x == y,
        (Value::Cell(x), Value::Cell(y)) => x.rows == y.rows && x.cols == y.cols && x.items.iter().zip(&y.items).all(|(p, q)| values_equal(p, q)),
        (Value::Struct(x), Value::Struct(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| values_equal(v, w))),
        _ => a.to_string() == bv.to_string(),
    }
}

fn to_cell_items(v: &Value) -> Vec<Value> {
    match v {
        Value::Cell(cl) => cl.items.clone(),
        Value::Num(m) => m.data.iter().map(|x| Value::scalar(*x)).collect(),
        Value::Cplx(m) => m.data.iter().map(|x| CMatrix::scalar(*x).into_value()).collect(),
        Value::Str(s) => s.chars().map(|ch| Value::Str(ch.to_string())).collect(),
        other => vec![other.clone()],
    }
}

fn label_list(args: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Value::Str(s)
                if !matches!(
                    s.to_ascii_lowercase().as_str(),
                    "location" | "show" | "hide" | "off" | "boxoff" | "best" | "northeast" | "southeast" | "northwest" | "southwest"
                ) =>
            {
                out.push(s.clone())
            }
            Value::Cell(cl) => out.extend(cl.items.iter().map(|v| v.to_string())),
            _ => {}
        }
    }
    out
}

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    call_inner(it, name, args, nout)
}

fn call_inner(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    let f = name;
    let cplx = is_complex(args);
    let r: R<Vec<Value>> = (|| -> R<Vec<Value>> {
        match name {
            "i" | "j" | "I" | "J" => Ok(vec![Value::Cplx(CMatrix::scalar(c(0.0, 1.0)))]),
            "sin" if cplx => cmap(args, f, C::sin),
            "cos" if cplx => cmap(args, f, C::cos),
            "sin" => Ok(nm(arg_m(args, 0, f)?.map(f64::sin))),
            "cos" => Ok(nm(arg_m(args, 0, f)?.map(f64::cos))),
            "exp" if cplx => cmap(args, f, C::exp),
            "exp" => Ok(nm(arg_m(args, 0, f)?.map(f64::exp))),
            "log" => {
                let m = arg_c(args, 0, f)?;
                if !cplx && m.data.iter().all(|v| v.re >= 0.0) { Ok(nm(m.re().map(f64::ln))) } else { Ok(vec![m.map(C::ln).into_value()]) }
            }
            "sqrt" => {
                let m = arg_c(args, 0, f)?;
                if !cplx && m.data.iter().all(|v| v.re >= 0.0) { Ok(nm(m.re().map(f64::sqrt))) } else { Ok(vec![m.map(C::sqrt).into_value()]) }
            }
            "abs" => Ok(nm(arg_c(args, 0, f)?.map(|v| C::real(v.abs())).re())),
            "angle" | "arg" => Ok(nm(arg_c(args, 0, f)?.map(|v| C::real(v.arg())).re())),
            "real" => Ok(nm(arg_c(args, 0, f)?.re())),
            "imag" => Ok(nm(arg_c(args, 0, f)?.im())),
            "conj" => cmap(args, f, C::conj),
            "isreal" => Ok(logical(!cplx)),
            "complex" => {
                let re = arg_m(args, 0, f)?;
                let im = if args.len() > 1 { arg_m(args, 1, f)? } else { Matrix::filled(re.rows, re.cols, 0.0) };
                Ok(vec![Value::Cplx(super::complex::broadcast(&CMatrix::from_real(&re), &CMatrix::from_real(&im), |a, bb| c(a.re, bb.re), f)?)])
            }
            "sum" => {
                let m = arg_c(args, 0, f)?;
                if args.len() > 1 && arg_s(args, 1, f)? == 2.0 {
                    let t = m.transpose(false);
                    return Ok(vec![creduce(&t, |s| s.iter().fold(C::default(), |a, v| a + *v)).transpose(false).into_value()]);
                }
                Ok(vec![creduce(&m, |s| s.iter().fold(C::default(), |a, v| a + *v)).into_value()])
            }
            "prod" => Ok(vec![creduce(&arg_c(args, 0, f)?, |s| s.iter().fold(c(1.0, 0.0), |a, v| a * *v)).into_value()]),
            "mean" => {
                let m = arg_c(args, 0, f)?;
                if args.len() > 1 && arg_s(args, 1, f)? == 2.0 {
                    let t = m.transpose(false);
                    return Ok(vec![
                        creduce(&t, |s| s.iter().fold(C::default(), |a, v| a + *v) / C::real(s.len() as f64)).transpose(false).into_value(),
                    ]);
                }
                Ok(vec![creduce(&m, |s| s.iter().fold(C::default(), |a, v| a + *v) / C::real(s.len() as f64)).into_value()])
            }
            "cumsum" if !cplx => Ok(nm(cumulative(&arg_m(args, 0, f)?, |a, bb| a + bb))),
            "cumsum" => {
                let m = arg_c(args, 0, f)?;
                let mut acc = C::default();
                let data = m.data.iter().map(|v| {
                    acc = acc + *v;
                    acc
                });
                Ok(vec![CMatrix::new(m.rows, m.cols, data.collect()).into_value()])
            }
            "max" | "min" => {
                let is_max = name == "max";
                let better = move |a: f64, bb: f64| if is_max { a > bb } else { a < bb };
                if cplx {
                    // Complex: compare by magnitude.
                    let m = arg_c(args, 0, f)?;
                    let k = (0..m.len()).filter(|&k| !m.data[k].abs().is_nan()).fold(None, |best: Option<usize>, k| match best {
                        None => Some(k),
                        Some(bk) if better(m.data[k].abs(), m.data[bk].abs()) => Some(k),
                        b => b,
                    });
                    return Ok(match k {
                        Some(k) => vec![CMatrix::scalar(m.data[k]).into_value(), Value::scalar(k as f64 + 1.0)],
                        None => vec![Value::Num(Matrix::empty())],
                    });
                }
                let a = arg_m(args, 0, f)?;
                if args.len() >= 2 {
                    let bm = arg_m(args, 1, f)?;
                    if !bm.is_empty() {
                        return Ok(nm(super::interp::broadcast(&a, &bm, |x, y| if better(y, x) || x.is_nan() { y } else { x }, f)?));
                    }
                    if args.len() >= 3 && arg_s(args, 2, f)? == 2.0 {
                        let t = a.transpose();
                        let r = call_inner(it, name, &[Value::Num(t)], nout).unwrap_or_else(|| Ok(Vec::new()))?;
                        return Ok(r
                            .into_iter()
                            .map(|v| match v {
                                Value::Num(m) => Value::Num(m.transpose()),
                                o => o,
                            })
                            .collect());
                    }
                }
                if a.is_empty() {
                    return Ok(vec![Value::Num(Matrix::empty()), Value::Num(Matrix::empty())]);
                }
                let pick = |s: &[f64]| -> (f64, usize) {
                    let mut best = (f64::NAN, 0);
                    for (k, &v) in s.iter().enumerate() {
                        if !v.is_nan() && (best.0.is_nan() || better(v, best.0)) {
                            best = (v, k);
                        }
                    }
                    best
                };
                if a.rows == 1 || a.cols == 1 {
                    let (v, k) = pick(&a.data);
                    return Ok(vec![Value::scalar(v), Value::scalar(k as f64 + 1.0)]);
                }
                let (mut vals, mut idx) = (Vec::new(), Vec::new());
                for col in 0..a.cols {
                    let (v, k) = pick(&a.data[col * a.rows..(col + 1) * a.rows]);
                    vals.push(v);
                    idx.push(k as f64 + 1.0);
                }
                Ok(vec![Value::Num(Matrix::row(vals)), Value::Num(Matrix::row(idx))])
            }
            "sort" => {
                let desc = arg_str(args, 1).is_some_and(|s| s.eq_ignore_ascii_case("descend"));
                if cplx {
                    let m = arg_c(args, 0, f)?;
                    let mut idx: Vec<usize> = (0..m.len()).collect();
                    idx.sort_by(|&a, &bb| {
                        let o = m.data[a].abs().total_cmp(&m.data[bb].abs()).then(m.data[a].arg().total_cmp(&m.data[bb].arg()));
                        if desc { o.reverse() } else { o }
                    });
                    let sorted = CMatrix::new(m.rows, m.cols, idx.iter().map(|&k| m.data[k]).collect());
                    return Ok(vec![sorted.into_value(), Value::Num(Matrix::new(m.rows, m.cols, idx.iter().map(|&k| k as f64 + 1.0).collect()))]);
                }
                if let Some(Value::Cell(cl)) = args.first() {
                    let mut items: Vec<String> = cl.items.iter().map(|v| v.to_string()).collect();
                    items.sort();
                    if desc {
                        items.reverse();
                    }
                    return Ok(vec![cell_of(items.into_iter().map(Value::Str).collect(), cl.cols == 1)]);
                }
                let m = arg_m(args, 0, f)?;
                let mut idx: Vec<usize> = (0..m.len()).collect();
                if m.rows == 1 || m.cols == 1 {
                    idx.sort_by(|&a, &bb| if desc { m.data[bb].total_cmp(&m.data[a]) } else { m.data[a].total_cmp(&m.data[bb]) });
                    let sorted: Vec<f64> = idx.iter().map(|&k| m.data[k]).collect();
                    let order: Vec<f64> = idx.iter().map(|&k| k as f64 + 1.0).collect();
                    return Ok(vec![Value::Num(Matrix::new(m.rows, m.cols, sorted)), Value::Num(Matrix::new(m.rows, m.cols, order))]);
                }
                let mut out = m.clone();
                for col in 0..m.cols {
                    let s = &mut out.data[col * m.rows..(col + 1) * m.rows];
                    s.sort_by(|a, bb| if desc { bb.total_cmp(a) } else { a.total_cmp(bb) });
                }
                Ok(nm(out))
            }
            "find" => {
                let m = arg_c(args, 0, f)?;
                let mut k: Vec<f64> = m.data.iter().enumerate().filter(|(_, v)| !v.is_zero()).map(|(k, _)| k as f64 + 1.0).collect();
                if args.len() > 1 {
                    k.truncate(arg_s(args, 1, f)? as usize);
                }
                let n = k.len();
                if nout >= 2 {
                    let rows: Vec<f64> = k.iter().map(|&p| ((p as usize - 1) % m.rows.max(1)) as f64 + 1.0).collect();
                    let cols: Vec<f64> = k.iter().map(|&p| ((p as usize - 1) / m.rows.max(1)) as f64 + 1.0).collect();
                    return Ok(vec![Value::Num(Matrix::new(n, 1, rows)), Value::Num(Matrix::new(n, 1, cols))]);
                }
                Ok(nm(if m.rows == 1 { Matrix::row(k) } else { Matrix::new(n, 1, k) }))
            }
            "transpose" => match args.first() {
                Some(Value::Cplx(m)) => Ok(vec![Value::Cplx(m.transpose(false))]),
                _ => Ok(nm(arg_m(args, 0, f)?.transpose())),
            },
            "inv" => {
                if cplx {
                    return Ok(vec![super::complex::inverse(&arg_c(args, 0, f)?)?.into_value()]);
                }
                let m = arg_m(args, 0, f)?;
                match linalg::inverse(&m) {
                    Ok(v) => Ok(nm(v)),
                    Err(_) => {
                        it.out.push_str("warning: matrix singular to machine precision\n");
                        Ok(nm(Matrix::filled(m.rows, m.cols, f64::INFINITY)))
                    }
                }
            }
            "det" => {
                if cplx {
                    return Ok(vec![CMatrix::scalar(super::complex::det(&arg_c(args, 0, f)?)?).into_value()]);
                }
                Ok(m1(linalg::det(&arg_m(args, 0, f)?)?))
            }
            "diag" => {
                let m = arg_c(args, 0, f)?;
                let k = if args.len() > 1 { arg_s(args, 1, f)? as i64 } else { 0 };
                if m.rows == 1 || m.cols == 1 {
                    let n = m.len() + k.unsigned_abs() as usize;
                    let mut out = CMatrix::new(n, n, vec![C::default(); n * n]);
                    for (i, v) in m.data.iter().enumerate() {
                        let (r, col) = if k >= 0 { (i, i + k as usize) } else { (i + (-k) as usize, i) };
                        out.set(r, col, *v);
                    }
                    Ok(vec![out.into_value()])
                } else {
                    let n = m.rows.min(m.cols);
                    Ok(vec![CMatrix::column((0..n).map(|k| m.get(k, k)).collect()).into_value()])
                }
            }
            "polyval" => {
                let p = arg_m(args, 0, f)?;
                if cplx || matches!(args.get(1), Some(Value::Cplx(_))) {
                    let x = arg_c(args, 1, f)?;
                    return Ok(vec![x.map(|z| polyval_c(&p.data, z)).into_value()]);
                }
                Ok(nm(polyval(&p, &arg_m(args, 1, f)?)))
            }
            "poly" => {
                let m = arg_c(args, 0, f)?;
                if m.rows == m.cols && m.rows > 1 {
                    return Ok(nm(Matrix::row(linalg::charpoly(&m.re())?)));
                }
                if m.is_empty() {
                    return Ok(m1(1.0));
                }
                let p = super::complex::poly_from_roots(&m.data);
                Ok(nm(Matrix::row(p.into_iter().map(|v| if v.abs() < 1e-14 { 0.0 } else { v }).collect())))
            }
            "roots" => {
                let p = arg_m(args, 0, f)?;
                let r = linalg::roots_c(&p.data);
                Ok(vec![CMatrix::column(r).into_value()])
            }
            "num2str" | "int2str" => match args.first() {
                Some(Value::Str(s)) => Ok(vec![Value::Str(s.clone())]),
                Some(Value::Cplx(m)) => Ok(vec![Value::Str(m.data.iter().map(|v| fmt_c(*v, 4)).collect::<Vec<_>>().join("  "))]),
                Some(Value::Sym(s)) => Ok(vec![Value::Str(s.to_string())]),
                Some(v) => {
                    let m = num(v.clone())?;
                    if name == "int2str" {
                        return Ok(vec![Value::Str(m.data.iter().map(|x| format!("{}", x.round() as i64)).collect::<Vec<_>>().join("  "))]);
                    }
                    if args.len() > 1 {
                        if let Some(fmt) = arg_str(args, 1) {
                            return Ok(vec![Value::Str(super::builtins::format(&fmt, &args[..1])?)]);
                        }
                        let p = arg_s(args, 1, f)? as usize;
                        return Ok(vec![Value::Str(m.data.iter().map(|v| general(*v, p)).collect::<Vec<_>>().join("  "))]);
                    }
                    if m.rows > 1 {
                        let rows: Vec<String> =
                            (0..m.rows).map(|r| (0..m.cols).map(|col| short(m.get(r, col))).collect::<Vec<_>>().join("  ")).collect();
                        return Ok(vec![Value::Str(rows.join("\n"))]);
                    }
                    Ok(vec![Value::Str(m.data.iter().map(|v| short(*v)).collect::<Vec<_>>().join("  "))])
                }
                None => Err("num2str: needs an argument".into()),
            },
            "size" => {
                let v = args.first().ok_or("size: needs an argument")?;
                let (r, cc) = v.dims();
                if args.len() >= 2 {
                    let d = arg_s(args, 1, f)?;
                    return Ok(m1(if d == 1.0 {
                        r as f64
                    } else if d == 2.0 {
                        cc as f64
                    } else {
                        1.0
                    }));
                }
                if nout >= 2 {
                    let mut out = vec![Value::scalar(r as f64), Value::scalar(cc as f64)];
                    for _ in 2..nout {
                        out.push(Value::scalar(1.0));
                    }
                    return Ok(out);
                }
                Ok(nm(Matrix::row(vec![r as f64, cc as f64])))
            }
            "numel" => {
                let (r, cc) = args.first().ok_or("numel: needs an argument")?.dims();
                Ok(m1((r * cc) as f64))
            }
            "length" => {
                let (r, cc) = args.first().ok_or("length: needs an argument")?.dims();
                Ok(m1(if r * cc == 0 { 0.0 } else { r.max(cc) as f64 }))
            }
            "ndims" => Ok(m1(2.0)),
            "isempty" => {
                let (r, cc) = args.first().ok_or("isempty: needs an argument")?.dims();
                Ok(logical(r * cc == 0))
            }
            "isscalar" => Ok(logical(args.first().is_some_and(|v| v.dims() == (1, 1)))),
            "isvector" => Ok(logical(args.first().is_some_and(|v| {
                let (r, cc) = v.dims();
                (r == 1 || cc == 1) && r * cc >= 1
            }))),
            "isrow" => Ok(logical(args.first().is_some_and(|v| v.dims().0 == 1))),
            "iscolumn" => Ok(logical(args.first().is_some_and(|v| v.dims().1 == 1))),
            "isnumeric" => Ok(logical(matches!(args.first(), Some(Value::Num(m)) if !m.logical) || matches!(args.first(), Some(Value::Cplx(_))))),
            "islogical" => Ok(logical(matches!(args.first(), Some(Value::Num(m)) if m.logical))),
            "ischar" => Ok(logical(matches!(args.first(), Some(Value::Str(_))))),
            "iscell" => Ok(logical(matches!(args.first(), Some(Value::Cell(_))))),
            "isstruct" => Ok(logical(matches!(args.first(), Some(Value::Struct(_))))),
            "is_function_handle" => Ok(logical(matches!(args.first(), Some(Value::Func(_))))),
            "class" => Ok(vec![Value::Str(class_of(args.first().ok_or("class: needs an argument")?).to_string())]),
            "isa" => {
                let cl = arg_str(args, 1).unwrap_or_default();
                let v = args.first().ok_or("isa: needs a value")?;
                let k = class_of(v);
                Ok(logical(
                    k == cl
                        || (cl == "numeric" && matches!(v, Value::Num(_) | Value::Cplx(_)))
                        || (cl == "float" && k == "double")
                        || (cl == "lti" && matches!(v, Value::Sys(_))),
                ))
            }
            "isinf" => {
                let m = arg_c(args, 0, f)?;
                Ok(vec![Value::Num(Matrix::logical(m.rows, m.cols, m.data.iter().map(|v| b(v.re.is_infinite() || v.im.is_infinite())).collect()))])
            }
            "isnan" => {
                let m = arg_c(args, 0, f)?;
                Ok(vec![Value::Num(Matrix::logical(m.rows, m.cols, m.data.iter().map(|v| b(v.re.is_nan() || v.im.is_nan())).collect()))])
            }
            "isfinite" => {
                let m = arg_c(args, 0, f)?;
                Ok(vec![Value::Num(Matrix::logical(m.rows, m.cols, m.data.iter().map(|v| b(v.re.is_finite() && v.im.is_finite())).collect()))])
            }
            "floor" | "ceil" | "round" | "fix" => {
                let g: fn(f64) -> f64 = match name {
                    "floor" => f64::floor,
                    "ceil" => f64::ceil,
                    "round" => f64::round,
                    _ => f64::trunc,
                };
                if args.len() > 1 && name == "round" {
                    let d = arg_s(args, 1, f)?;
                    let k = 10f64.powf(d);
                    return Ok(nm(arg_m(args, 0, f)?.map(|v| (v * k).round() / k)));
                }
                if cplx {
                    return cmap(args, f, |v| c(g(v.re), g(v.im)));
                }
                Ok(nm(arg_m(args, 0, f)?.map(g)))
            }
            "sign" if cplx => cmap(args, f, |v| if v.is_zero() { v } else { v / C::real(v.abs()) }),
            "sign" => Ok(nm(arg_m(args, 0, f)?.map(|v| {
                if v > 0.0 {
                    1.0
                } else if v < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }))),
            "hypot" => Ok(nm(super::interp::broadcast(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?, f64::hypot, f)?)),
            "disp" | "display" => {
                let v = args.first().ok_or("disp: needs an argument")?;
                let text = super::display::disp(v, it.long_format);
                it.out.push_str(&text);
                Ok(Vec::new())
            }
            "format" => {
                it.long_format = matches!(arg_str(args, 0).as_deref(), Some("long" | "longg" | "long g"));
                Ok(Vec::new())
            }
            "plot" | "stairs" | "stem" | "semilogx" | "semilogy" | "loglog" | "scatter" | "bar" | "area" => {
                let mut series = plot_series(args)?;
                for s in &mut series {
                    match name {
                        "stairs" => s.style = LineStyle::Stairs,
                        "stem" => {
                            s.style = LineStyle::Stem;
                            if s.marker.is_none() {
                                s.marker = Some('o');
                            }
                        }
                        "bar" => s.style = LineStyle::Stem,
                        "scatter" => {
                            s.line = false;
                            if s.marker.is_none() {
                                s.marker = Some('o');
                            }
                        }
                        _ => {}
                    }
                }
                let ax = plot_axes(it);
                ax.series.extend(series);
                if name == "semilogx" || name == "loglog" {
                    ax.xlog = true;
                }
                if name == "semilogy" || name == "loglog" {
                    ax.ylog = true;
                }
                Ok(Vec::new())
            }
            "title" | "xlabel" | "ylabel" | "sgtitle" | "suptitle" => {
                let s = match args.first() {
                    Some(Value::Cell(cl)) => cl.items.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "),
                    Some(v) => v.to_string(),
                    None => String::new(),
                };
                let fig = current_figure(it);
                if name == "sgtitle" || name == "suptitle" {
                    fig.title = s;
                    return Ok(Vec::new());
                }
                let ax = fig.axes_mut();
                match name {
                    "title" => ax.title = s,
                    "xlabel" => ax.xlabel = s,
                    _ => ax.ylabel = s,
                }
                Ok(Vec::new())
            }
            "text" | "gtext" => {
                let x = arg_s(args, 0, f)?;
                let y = arg_s(args, 1, f)?;
                let s = args.get(2).map(|v| v.to_string()).unwrap_or_default();
                current_figure(it).axes_mut().notes.push((x, y, s));
                Ok(Vec::new())
            }
            "legend" => {
                if matches!(arg_str(args, 0).as_deref(), Some("off" | "hide")) {
                    for s in &mut current_figure(it).axes_mut().series {
                        s.label = None;
                    }
                    return Ok(Vec::new());
                }
                let labels = label_list(args);
                let ax = current_figure(it).axes_mut();
                let mut l = labels.into_iter();
                for s in ax.series.iter_mut().filter(|s| !s.guide) {
                    match l.next() {
                        Some(t) => s.label = Some(t),
                        None => break,
                    }
                }
                Ok(Vec::new())
            }
            "grid" => {
                let ax = current_figure(it).axes_mut();
                ax.grid = on_off(args, ax.grid);
                Ok(Vec::new())
            }
            "hold" => {
                it.hold = on_off(args, it.hold);
                Ok(Vec::new())
            }
            "figure" => {
                if let Some(Value::Num(m)) = args.first()
                    && !m.is_empty()
                {
                    let k = (m.data[0].max(1.0) as usize).min(50);
                    while it.figures.len() < k {
                        it.figures.push(Figure::single());
                    }
                    it.current_fig = Some(k - 1);
                } else {
                    it.figures.push(Figure::single());
                    it.current_fig = Some(it.figures.len() - 1);
                }
                it.hold = false;
                Ok(Vec::new())
            }
            "subplot" => {
                let (rows, cols, pos) = if args.len() >= 3 {
                    (arg_s(args, 0, f)? as usize, arg_s(args, 1, f)? as usize, arg_m(args, 2, f)?.data.first().copied().unwrap_or(1.0) as usize)
                } else {
                    let v = arg_s(args, 0, f)? as usize;
                    (v / 100, (v / 10) % 10, v % 10)
                };
                if rows == 0 || cols == 0 || pos == 0 || pos > rows * cols {
                    return Err(format!("subplot({rows}, {cols}, {pos}): the position must be from 1 to {}", rows * cols));
                }
                let fig = current_figure(it);
                if fig.rows != rows || fig.cols != cols {
                    // A new grid replaces the old axes (as when the layout changes).
                    if fig.axes.iter().all(|(_, a)| a.series.is_empty()) || fig.rows * fig.cols <= 1 {
                        fig.axes.clear();
                    }
                    fig.rows = rows;
                    fig.cols = cols;
                }
                fig.current = pos - 1;
                fig.axes_mut();
                Ok(Vec::new())
            }
            "clf" => {
                if let Some(i) = it.current_fig
                    && let Some(fig) = it.figures.get_mut(i)
                {
                    *fig = Figure::single();
                }
                Ok(Vec::new())
            }
            "close" => {
                if arg_str(args, 0).as_deref() == Some("all") {
                    it.figures.clear();
                    it.current_fig = None;
                } else if let Some(i) = it.current_fig
                    && i < it.figures.len()
                {
                    it.figures.remove(i);
                    it.current_fig = if it.figures.is_empty() { None } else { Some(it.figures.len() - 1) };
                }
                Ok(Vec::new())
            }
            "axis" => {
                let ax = current_figure(it).axes_mut();
                match args.first() {
                    Some(Value::Num(m)) if m.len() >= 4 => {
                        ax.xlim = Some((m.data[0], m.data[1]));
                        ax.ylim = Some((m.data[2], m.data[3]));
                    }
                    Some(Value::Str(s)) => match s.as_str() {
                        "equal" | "square" | "image" => ax.equal = true,
                        "auto" | "tight" | "normal" => {
                            ax.xlim = None;
                            ax.ylim = None;
                            ax.equal = false;
                        }
                        _ => {}
                    },
                    _ => {}
                }
                Ok(Vec::new())
            }
            "xlim" | "ylim" => {
                let m = arg_m(args, 0, f)?;
                if m.len() < 2 {
                    return Err(format!("{f}([min max])"));
                }
                let ax = current_figure(it).axes_mut();
                if name == "xlim" {
                    ax.xlim = Some((m.data[0], m.data[1]));
                } else {
                    ax.ylim = Some((m.data[0], m.data[1]));
                }
                Ok(Vec::new())
            }
            "who" | "whos" => {
                let mut s = String::from("Variables:\n");
                for (k, v) in &it.vars {
                    let (r, cc) = v.dims();
                    s.push_str(&format!("  {k:<14} {:<10} {}\n", format!("{r}x{cc}"), class_of(v)));
                }
                it.out.push_str(&s);
                Ok(Vec::new())
            }
            "exist" => {
                let n = arg_str(args, 0).unwrap_or_default();
                Ok(m1(if it.vars.contains_key(&n) {
                    1.0
                } else if it.functions.contains_key(&n) {
                    2.0
                } else if super::builtins::exists(&n) {
                    5.0
                } else {
                    0.0
                }))
            }
            "struct" => {
                let mut fields = Fields::new();
                let mut k = 0;
                while k + 1 < args.len() {
                    let key = args[k].to_string();
                    let v = match &args[k + 1] {
                        Value::Cell(cl) if cl.items.len() == 1 => cl.items[0].clone(),
                        v => v.clone(),
                    };
                    fields.insert(key, v);
                    k += 2;
                }
                Ok(vec![Value::Struct(Box::new(fields))])
            }
            "fieldnames" => match args.first() {
                Some(Value::Struct(m)) => Ok(vec![cell_of(m.keys().map(|k| Value::Str(k.clone())).collect(), true)]),
                _ => Err("fieldnames: needs a struct".into()),
            },
            "isfield" => {
                let has = match (args.first(), args.get(1)) {
                    (Some(Value::Struct(m)), Some(Value::Str(k))) => m.contains_key(k),
                    _ => false,
                };
                Ok(logical(has))
            }
            "rmfield" => match (args.first(), arg_str(args, 1)) {
                (Some(Value::Struct(m)), Some(k)) => {
                    let mut m = m.clone();
                    m.remove(&k);
                    Ok(vec![Value::Struct(m)])
                }
                _ => Err("rmfield(s, 'name')".into()),
            },
            "setfield" => match (args.first(), arg_str(args, 1), args.get(2)) {
                (Some(Value::Struct(m)), Some(k), Some(v)) => {
                    let mut m = m.clone();
                    m.insert(k, v.clone());
                    Ok(vec![Value::Struct(m)])
                }
                _ => Err("setfield(s, 'name', value)".into()),
            },
            "getfield" => match (args.first(), arg_str(args, 1)) {
                (Some(Value::Struct(m)), Some(k)) => m.get(&k).cloned().map(|v| vec![v]).ok_or_else(|| format!("no field '{k}'")),
                _ => Err("getfield(s, 'name')".into()),
            },
            "cell" => {
                let r = if args.is_empty() { 0 } else { arg_s(args, 0, f)? as usize };
                let cc = if args.len() > 1 { arg_s(args, 1, f)? as usize } else { r };
                Ok(vec![Value::Cell(Box::new(Cell { rows: r, cols: cc, items: vec![Value::Num(Matrix::empty()); r * cc] }))])
            }
            "num2cell" => {
                let v = args.first().ok_or("num2cell: needs a value")?;
                let (r, cc) = v.dims();
                Ok(vec![Value::Cell(Box::new(Cell { rows: r, cols: cc, items: to_cell_items(v) }))])
            }
            "cell2mat" => match args.first() {
                Some(Value::Cell(cl)) => {
                    let mut rows = Vec::new();
                    for r in 0..cl.rows {
                        rows.push((0..cl.cols).map(|col| cl.items[col * cl.rows + r].clone()).collect());
                    }
                    Ok(vec![concat(rows)?])
                }
                _ => Err("cell2mat: needs a cell array".into()),
            },
            "feval" => {
                let fv = args.first().ok_or("feval: needs a function")?.clone();
                it.call_value(&fv, args[1..].to_vec(), nout.max(1))
            }
            "func2str" => Ok(vec![Value::Str(args.first().map(|v| v.to_string()).unwrap_or_default())]),
            "str2func" => {
                let s = arg_str(args, 0).ok_or("str2func: needs text")?;
                if s.starts_with('@') {
                    return Ok(vec![it.eval_value(&s)?]);
                }
                Ok(vec![Value::Func(Rc::new(Func::Named(s)))])
            }
            "arrayfun" | "cellfun" => {
                let fv = args.first().ok_or(format!("{f}: needs a function"))?.clone();
                let uniform = !args.iter().enumerate().any(|(k, a)| {
                    matches!(a, Value::Str(s) if s.eq_ignore_ascii_case("UniformOutput"))
                        && matches!(args.get(k + 1), Some(Value::Num(m)) if m.data.first() == Some(&0.0))
                });
                let inputs: Vec<&Value> =
                    args[1..].iter().take_while(|a| !matches!(a, Value::Str(s) if s.eq_ignore_ascii_case("UniformOutput"))).collect();
                let first = inputs.first().ok_or(format!("{f}: needs an array"))?;
                let (r, cc) = first.dims();
                let lists: Vec<Vec<Value>> = inputs.iter().map(|v| to_cell_items(v)).collect();
                let fv = if let Value::Str(n) = &fv { Value::Func(Rc::new(Func::Named(n.clone()))) } else { fv };
                let mut outs = Vec::with_capacity(r * cc);
                for k in 0..r * cc {
                    let a: Vec<Value> = lists.iter().map(|l| l.get(k).cloned().unwrap_or(Value::Num(Matrix::empty()))).collect();
                    let mut o = it.call_value(&fv, a, 1)?;
                    outs.push(if o.is_empty() { Value::Num(Matrix::empty()) } else { o.remove(0) });
                }
                if uniform {
                    let mut data = Vec::with_capacity(outs.len());
                    for o in &outs {
                        match o {
                            Value::Num(m) if m.len() == 1 => data.push(m.data[0]),
                            _ => return Err(format!("{f}: every result must be one number (or use 'UniformOutput', false)")),
                        }
                    }
                    return Ok(nm(Matrix::new(r, cc, data)));
                }
                Ok(vec![Value::Cell(Box::new(Cell { rows: r, cols: cc, items: outs }))])
            }
            "deal" => {
                if args.len() == 1 {
                    return Ok(vec![args[0].clone(); nout.max(1)]);
                }
                Ok(args.to_vec())
            }
            "isequal" => {
                let a = args.first().ok_or("isequal: needs two values")?;
                Ok(logical(args[1..].iter().all(|x| values_equal(a, x))))
            }
            "cat" | "horzcat" | "vertcat" => {
                let (dim, items) =
                    if name == "cat" { (arg_s(args, 0, f)? as usize, &args[1..]) } else { (if name == "horzcat" { 2 } else { 1 }, args) };
                let rows = if dim == 1 { items.iter().map(|v| vec![v.clone()]).collect() } else { vec![items.to_vec()] };
                Ok(vec![concat(rows)?])
            }
            "ode45" | "ode23" | "ode15s" | "ode113" | "ode23s" | "ode23t" => {
                let fv = args.first().ok_or(format!("{f}(@(t,y) …, tspan, y0)"))?.clone();
                let tspan = arg_m(args, 1, f)?;
                let y0 = arg_m(args, 2, f)?;
                if tspan.len() < 2 {
                    return Err(format!("{f}: tspan needs a start and an end"));
                }
                let (mut rtol, atol) = options_tol(args);
                if name == "ode23" {
                    rtol = rtol.max(1e-3);
                }
                let (ts, ys) = ode_dp(it, &fv, &tspan.data, &y0.data, rtol, atol)?;
                let n = y0.len();
                let m = ts.len();
                let mut ym = Matrix::filled(m, n, 0.0);
                for (k, row) in ys.iter().enumerate() {
                    for (i, v) in row.iter().enumerate() {
                        ym.set(k, i, *v);
                    }
                }
                if nout == 0 {
                    let series = (0..n).map(|i| Series::line(ts.clone(), ys.iter().map(|r| r[i]).collect())).collect();
                    add_series(it, series);
                    return Ok(Vec::new());
                }
                Ok(vec![Value::Num(Matrix::new(m, 1, ts)), Value::Num(ym)])
            }
            "fzero" | "fsolve" => {
                let fv = args.first().ok_or(format!("{f}(@(x) …, x0)"))?.clone();
                let x0 = arg_m(args, 1, f)?;
                let x = fzero(it, &fv, &x0)?;
                let fx = call_scalar(it, &fv, x)?;
                Ok(vec![Value::scalar(x), Value::scalar(fx), Value::scalar(1.0)])
            }
            "fminsearch" => {
                let fv = args.first().ok_or("fminsearch(@(x) …, x0)")?.clone();
                let x0 = arg_m(args, 1, f)?;
                let (x, fx) = fminsearch(it, &fv, &x0)?;
                Ok(vec![Value::Num(x), Value::scalar(fx)])
            }
            "fminbnd" => {
                let fv = args.first().ok_or("fminbnd(@(x) …, a, b)")?.clone();
                let (mut a, mut bb) = (arg_s(args, 1, f)?, arg_s(args, 2, f)?);
                let g = (5f64.sqrt() - 1.0) / 2.0;
                for _ in 0..200 {
                    let x1 = bb - g * (bb - a);
                    let x2 = a + g * (bb - a);
                    if call_scalar(it, &fv, x1)? < call_scalar(it, &fv, x2)? {
                        bb = x2;
                    } else {
                        a = x1;
                    }
                    if (bb - a).abs() < 1e-12 * (1.0 + a.abs()) {
                        break;
                    }
                }
                let x = (a + bb) / 2.0;
                let fx = call_scalar(it, &fv, x)?;
                Ok(vec![Value::scalar(x), Value::scalar(fx)])
            }
            "integral" | "quad" | "quadl" => {
                let fv = args.first().ok_or(format!("{f}(@(x) …, a, b)"))?.clone();
                let a = arg_s(args, 1, f)?;
                let bb = arg_s(args, 2, f)?;
                Ok(m1(integral(it, &fv, a, bb)?))
            }
            "pkg" | "more" | "echo" => Ok(Vec::new()),
            "warning" => {
                // warning('off', …) / warning off: nothing to do; otherwise print it.
                match args.first() {
                    Some(Value::Str(s)) if matches!(s.as_str(), "off" | "on" | "query" | "error") => Ok(Vec::new()),
                    Some(Value::Str(fmt)) => {
                        let s = super::builtins::format(fmt, &args[1..])?;
                        it.out.push_str(&format!("warning: {s}\n"));
                        Ok(Vec::new())
                    }
                    _ => Ok(Vec::new()),
                }
            }
            "clearvars" => {
                it.vars.clear();
                Ok(Vec::new())
            }
            "squeeze" => Ok(vec![args.first().cloned().ok_or("squeeze: needs a value")?]),
            "flip" => {
                let m = arg_m(args, 0, f)?;
                let data: Vec<f64> = if m.rows == 1 || m.cols == 1 {
                    m.data.iter().rev().copied().collect()
                } else {
                    (0..m.cols).flat_map(|col| (0..m.rows).rev().map(move |r| (r, col))).map(|(r, col)| m.get(r, col)).collect()
                };
                Ok(nm(Matrix::new(m.rows, m.cols, data)))
            }
            "mag2db" => Ok(nm(arg_m(args, 0, f)?.map(|v| 20.0 * v.log10()))),
            "db2mag" => Ok(nm(arg_m(args, 0, f)?.map(|v| 10f64.powf(v / 20.0)))),
            "wrapTo180" => Ok(nm(arg_m(args, 0, f)?.map(|v| (v + 180.0).rem_euclid(360.0) - 180.0))),
            "wrapToPi" => Ok(nm(arg_m(args, 0, f)?.map(|v| (v + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI))),
            "input" => {
                // The app asks the user and runs the script again with the answer in the queue.
                let prompt = arg_str(args, 0).unwrap_or_default();
                let Some(answer) = it.input_answers.pop_front() else {
                    return Err(format!("{}{prompt}", super::interp::INPUT_MARK));
                };
                if args.len() > 1 {
                    return Ok(vec![Value::Str(answer)]);
                }
                if answer.trim().is_empty() {
                    return Ok(nm(Matrix::empty()));
                }
                it.eval_value(&answer).map(|v| vec![v]).map_err(|e| format!("input: {e}"))
            }
            "keyboard" => Err("keyboard: not available in the app".into()),
            "pause" | "drawnow" | "beep" => {
                // A pause or drawnow inside a loop marks one animation frame.
                if name != "beep"
                    && let Some(k) = it.current_fig
                    && let Some(fig) = it.figures.get_mut(k)
                {
                    fig.snapshot();
                }
                Ok(Vec::new())
            }
            "eig" => {
                if let (Some(Value::Num(a)), Some(Value::Num(bm))) = (args.first(), args.get(1)) {
                    // Generalised: eig(A, B) = eig(B \ A).
                    let m = linalg::solve(bm, a)?;
                    return Ok(vec![CMatrix::column(eig_values(&m)?).into_value()]);
                }
                let a = arg_c(args, 0, f)?;
                if a.rows != a.cols {
                    return Err("eig: the matrix must be square".into());
                }
                if nout >= 2 {
                    let (v, d) = eig_full(&a)?;
                    return Ok(vec![v.into_value(), d.into_value()]);
                }
                if cplx {
                    return Err("eig: complex matrices aren't supported yet".into());
                }
                Ok(vec![CMatrix::column(eig_values(&a.re())?).into_value()])
            }
            "expm" => Ok(nm(linalg::expm(&arg_m(args, 0, f)?)?)),
            "logm" => Ok(nm(linalg::logm(&arg_m(args, 0, f)?)?)),
            "sqrtm" => Ok(nm(linalg::sqrtm(&arg_m(args, 0, f)?)?)),
            "svd" => {
                let a = arg_m(args, 0, f)?;
                if nout >= 2 {
                    let (u, s, v) = svd_full(&a);
                    return Ok(vec![Value::Num(u), Value::Num(s), Value::Num(v)]);
                }
                let (s, _) = svd_parts(&a);
                let k = a.rows.min(a.cols);
                Ok(nm(Matrix::new(k, 1, s.into_iter().take(k).collect())))
            }
            "norm" => {
                let a = arg_c(args, 0, f)?;
                let p = args.get(1);
                let pstr = arg_str(args, 1);
                if a.rows == 1 || a.cols == 1 {
                    let pv = match (pstr.as_deref(), p) {
                        (Some("inf" | "Inf"), _) => f64::INFINITY,
                        (Some("fro"), _) => 2.0,
                        (_, Some(v)) => super::interp::scalar(v, "norm order")?,
                        _ => 2.0,
                    };
                    let mags: Vec<f64> = a.data.iter().map(|v| v.abs()).collect();
                    return Ok(m1(if pv.is_infinite() {
                        mags.iter().fold(0.0, |x, y| if pv > 0.0 { x.max(*y) } else { x.min(*y) })
                    } else {
                        mags.iter().map(|v| v.powf(pv)).sum::<f64>().powf(1.0 / pv)
                    }));
                }
                let ar = a.re();
                match (pstr.as_deref(), p) {
                    (Some("fro"), _) => Ok(m1(a.data.iter().map(|v| v.abs() * v.abs()).sum::<f64>().sqrt())),
                    (Some("inf" | "Inf"), _) => {
                        Ok(m1((0..ar.rows).map(|r| (0..ar.cols).map(|col| ar.get(r, col).abs()).sum::<f64>()).fold(0.0, f64::max)))
                    }
                    (_, Some(Value::Num(m))) if m.data.first() == Some(&1.0) => Ok(m1(linalg::norm1(&ar))),
                    (_, Some(Value::Num(m))) if m.data.first().is_some_and(|v| v.is_infinite()) => {
                        Ok(m1((0..ar.rows).map(|r| (0..ar.cols).map(|col| ar.get(r, col).abs()).sum::<f64>()).fold(0.0, f64::max)))
                    }
                    _ => Ok(m1(svd_parts(&ar).0.first().copied().unwrap_or(0.0))),
                }
            }
            "cond" => {
                let (s, _) = svd_parts(&arg_m(args, 0, f)?);
                let mn = s.iter().copied().fold(f64::INFINITY, f64::min);
                Ok(m1(if mn == 0.0 { f64::INFINITY } else { s[0] / mn }))
            }
            "pinv" => {
                let a = arg_m(args, 0, f)?;
                let (u, s, v) = svd_full(&a);
                let tol = (a.rows.max(a.cols) as f64) * s.data.iter().fold(0.0f64, |x, y| x.max(y.abs())) * f64::EPSILON;
                let mut si = Matrix::filled(a.cols, a.rows, 0.0);
                for k in 0..a.rows.min(a.cols) {
                    let sv = s.get(k, k);
                    if sv > tol {
                        si.set(k, k, 1.0 / sv);
                    }
                }
                Ok(nm(linalg::mul(&linalg::mul(&v, &si)?, &u.transpose())?))
            }
            "null" | "orth" => {
                let a = arg_m(args, 0, f)?;
                let (u, s, v) = svd_full(&a);
                let sv: Vec<f64> = (0..a.rows.min(a.cols)).map(|k| s.get(k, k)).collect();
                let tol = (a.rows.max(a.cols) as f64) * sv.first().copied().unwrap_or(0.0) * f64::EPSILON * 10.0;
                let rank = sv.iter().filter(|x| **x > tol).count();
                let (src, from, to) = if name == "null" { (&v, rank, a.cols) } else { (&u, 0, rank) };
                let mut out = Matrix::filled(src.rows, to - from, 0.0);
                for (j, col) in (from..to).enumerate() {
                    for r in 0..src.rows {
                        out.set(r, j, src.get(r, col));
                    }
                }
                Ok(nm(out))
            }
            "linsolve" | "mldivide" | "lsqr" => Ok(nm(linalg::solve_ls(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?)?)),
            "tril" | "triu" => {
                let mut a = arg_m(args, 0, f)?;
                let k = if args.len() > 1 { arg_s(args, 1, f)? as i64 } else { 0 };
                for r in 0..a.rows {
                    for col in 0..a.cols {
                        let d = col as i64 - r as i64;
                        let keep = if name == "tril" { d <= k } else { d >= k };
                        if !keep {
                            a.set(r, col, 0.0);
                        }
                    }
                }
                Ok(nm(a))
            }
            "chol" => {
                let a = arg_m(args, 0, f)?;
                let n = a.rows;
                let mut l = Matrix::filled(n, n, 0.0);
                for j in 0..n {
                    let mut d = a.get(j, j);
                    for k in 0..j {
                        d -= l.get(j, k).powi(2);
                    }
                    if d <= 0.0 {
                        return Err("chol: the matrix is not positive definite".into());
                    }
                    let ljj = d.sqrt();
                    l.set(j, j, ljj);
                    for i in j + 1..n {
                        let mut s = a.get(i, j);
                        for k in 0..j {
                            s -= l.get(i, k) * l.get(j, k);
                        }
                        l.set(i, j, s / ljj);
                    }
                }
                Ok(nm(l.transpose()))
            }
            "lu" => {
                let a = arg_m(args, 0, f)?;
                let n = a.rows;
                let mut u = a.clone();
                let mut l = Matrix::identity(n);
                let mut p = Matrix::identity(n);
                for k in 0..n.min(a.cols) {
                    let piv = (k..n).max_by(|&x, &y| u.get(x, k).abs().total_cmp(&u.get(y, k).abs())).unwrap_or(k);
                    if piv != k {
                        for col in 0..a.cols {
                            let t = u.get(k, col);
                            u.set(k, col, u.get(piv, col));
                            u.set(piv, col, t);
                        }
                        for col in 0..n {
                            let t = p.get(k, col);
                            p.set(k, col, p.get(piv, col));
                            p.set(piv, col, t);
                        }
                        for col in 0..k {
                            let t = l.get(k, col);
                            l.set(k, col, l.get(piv, col));
                            l.set(piv, col, t);
                        }
                    }
                    if u.get(k, k) == 0.0 {
                        continue;
                    }
                    for r in k + 1..n {
                        let m = u.get(r, k) / u.get(k, k);
                        l.set(r, k, m);
                        for col in k..a.cols {
                            u.set(r, col, u.get(r, col) - m * u.get(k, col));
                        }
                    }
                }
                if nout >= 3 {
                    return Ok(vec![Value::Num(l), Value::Num(u), Value::Num(p)]);
                }
                let pl = linalg::mul(&p.transpose(), &l)?;
                Ok(vec![Value::Num(pl), Value::Num(u)])
            }
            "qr" => {
                // Gram–Schmidt (modified): A = Q R.
                let a = arg_m(args, 0, f)?;
                let (m, n) = (a.rows, a.cols);
                let mut q = Matrix::filled(m, m, 0.0);
                let mut r = Matrix::filled(m, n, 0.0);
                let mut filled = 0;
                for j in 0..n {
                    let mut v: Vec<f64> = (0..m).map(|i| a.get(i, j)).collect();
                    for k in 0..filled {
                        let d: f64 = (0..m).map(|i| q.get(i, k) * v[i]).sum();
                        r.set(k, j, d);
                        for (i, vi) in v.iter_mut().enumerate() {
                            *vi -= d * q.get(i, k);
                        }
                    }
                    let nrm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
                    if filled < m && nrm > 1e-12 {
                        r.set(filled, j, nrm);
                        for (i, vi) in v.iter().enumerate() {
                            q.set(i, filled, vi / nrm);
                        }
                        filled += 1;
                    }
                }
                gram_schmidt_complete(&mut q, filled);
                Ok(vec![Value::Num(q), Value::Num(r)])
            }
            "rref" => {
                let mut a = arg_m(args, 0, f)?;
                let mut row = 0;
                for col in 0..a.cols {
                    if row >= a.rows {
                        break;
                    }
                    let p = (row..a.rows).max_by(|&x, &y| a.get(x, col).abs().total_cmp(&a.get(y, col).abs())).unwrap_or(row);
                    if a.get(p, col).abs() < 1e-12 {
                        continue;
                    }
                    for k in 0..a.cols {
                        let t = a.get(row, k);
                        a.set(row, k, a.get(p, k));
                        a.set(p, k, t);
                    }
                    let pv = a.get(row, col);
                    for k in 0..a.cols {
                        a.set(row, k, a.get(row, k) / pv);
                    }
                    for r in 0..a.rows {
                        if r != row {
                            let fct = a.get(r, col);
                            for k in 0..a.cols {
                                a.set(r, k, a.get(r, k) - fct * a.get(row, k));
                            }
                        }
                    }
                    row += 1;
                }
                Ok(nm(a.map(|v| if v.abs() < 1e-12 { 0.0 } else { v })))
            }
            "polyder" => {
                let p = arg_m(args, 0, f)?;
                if args.len() > 1 {
                    let q = arg_m(args, 1, f)?;
                    let prod = conv(&p.data, &q.data);
                    let n = prod.len();
                    return Ok(nm(Matrix::row(prod.iter().enumerate().take(n.saturating_sub(1)).map(|(k, v)| v * (n - 1 - k) as f64).collect())));
                }
                let n = p.len();
                if n <= 1 {
                    return Ok(m1(0.0));
                }
                Ok(nm(Matrix::row(p.data.iter().enumerate().take(n - 1).map(|(k, v)| v * (n - 1 - k) as f64).collect())))
            }
            "polyint" => {
                let p = arg_m(args, 0, f)?;
                let k = if args.len() > 1 { arg_s(args, 1, f)? } else { 0.0 };
                let n = p.len();
                let mut out: Vec<f64> = p.data.iter().enumerate().map(|(i, v)| v / (n - i) as f64).collect();
                out.push(k);
                Ok(nm(Matrix::row(out)))
            }
            "meshgrid" => {
                let x = arg_m(args, 0, f)?;
                let y = if args.len() > 1 { arg_m(args, 1, f)? } else { x.clone() };
                let (nx, ny) = (x.len(), y.len());
                let mut xx = Matrix::filled(ny, nx, 0.0);
                let mut yy = Matrix::filled(ny, nx, 0.0);
                for (r, yv) in y.data.iter().enumerate() {
                    for (col, xv) in x.data.iter().enumerate() {
                        xx.set(r, col, *xv);
                        yy.set(r, col, *yv);
                    }
                }
                Ok(vec![Value::Num(xx), Value::Num(yy)])
            }
            "strrep" => {
                let s = arg_str(args, 0).unwrap_or_default();
                let a = arg_str(args, 1).unwrap_or_default();
                let bb = arg_str(args, 2).unwrap_or_default();
                Ok(vec![Value::Str(if a.is_empty() { s } else { s.replace(&a, &bb) })])
            }
            "regexprep" => Err("regexprep is not available yet: use strrep".into()),
            "strsplit" => {
                let s = arg_str(args, 0).unwrap_or_default();
                let d = arg_str(args, 1).unwrap_or_else(|| " ".into());
                Ok(vec![cell_of(s.split(d.as_str()).map(|p| Value::Str(p.to_string())).collect(), false)])
            }
            "strjoin" => match args.first() {
                Some(Value::Cell(cl)) => {
                    let d = arg_str(args, 1).unwrap_or_else(|| " ".into());
                    Ok(vec![Value::Str(cl.items.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(&d))])
                }
                _ => Err("strjoin: needs a cell array of text".into()),
            },
            "strtrim" => Ok(vec![Value::Str(arg_str(args, 0).unwrap_or_default().trim().to_string())]),
            "contains" => {
                let s = arg_str(args, 0).unwrap_or_default();
                let p = arg_str(args, 1).unwrap_or_default();
                Ok(logical(s.contains(&p)))
            }
            "isvarname" => {
                let s = arg_str(args, 0).unwrap_or_default();
                Ok(logical(s.chars().next().is_some_and(char::is_alphabetic) && s.chars().all(|ch| ch.is_alphanumeric() || ch == '_')))
            }
            "dec2bin" => Ok(vec![Value::Str(format!("{:b}", arg_s(args, 0, f)? as u64))]),
            "bin2dec" => Ok(m1(u64::from_str_radix(&arg_str(args, 0).unwrap_or_default(), 2).map_err(|e| e.to_string())? as f64)),
            "now" | "clock" | "cputime" | "datestr" => Err(format!("{name}: there is no clock in scripts yet")),
            "help" => {
                let names = super::builtins::all_names();
                it.out.push_str(&format!("{} funciones disponibles:\n", names.len()));
                for chunk in names.chunks(8) {
                    it.out.push_str("  ");
                    it.out.push_str(&chunk.join(", "));
                    it.out.push('\n');
                }
                Ok(Vec::new())
            }
            "nargin" | "nargout" => Err(format!("'{name}' only exists inside a function")),
            _ => Err(String::from("\u{0}")),
        }
    })();
    match r {
        Err(e) if e == "\u{0}" => None,
        other => Some(other),
    }
}

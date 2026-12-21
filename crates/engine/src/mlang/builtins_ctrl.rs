//! The control functions of the script language: building systems (`tf`, `zpk`, `ss`, `filt`),
//! connecting them, discretising, time and frequency responses with their plots, root locus,
//! pole-zero maps and state-feedback design. Returns `None` for a name it doesn't know.

use std::collections::BTreeMap;

use super::builtins::{arg_m, arg_s, arg_str, m1, nm};
use super::complex::{C, CMatrix, c};
use super::interp::{Figure, Interp, LineStyle, R, Series, num};
use super::value::{Cell, Fields, Matrix, Value};
use crate::control::design::{self, Method};
use crate::control::freq;
use crate::control::resp::{self, Input};
use crate::control::{Form, Sys, num_text, pmul, trim};

pub const NAMES: &[&str] = &[
    "tf",
    "zpk",
    "ss",
    "filt",
    "tfdata",
    "zpkdata",
    "ssdata",
    "tf2ss",
    "ss2tf",
    "tf2zp",
    "zp2tf",
    "series",
    "parallel",
    "feedback",
    "minreal",
    "pole",
    "zero",
    "dcgain",
    "damp",
    "pzmap",
    "pzplot",
    "step",
    "stepplot",
    "impulse",
    "impulseplot",
    "initial",
    "lsim",
    "dstep",
    "dimpulse",
    "dlsim",
    "stepinfo",
    "lsiminfo",
    "bode",
    "bodeplot",
    "bodemag",
    "bodeasin",
    "nyquist",
    "nyquistplot",
    "nichols",
    "margin",
    "allmargin",
    "freqresp",
    "evalfr",
    "rlocus",
    "rlocusplot",
    "sgrid",
    "zgrid",
    "c2d",
    "d2c",
    "pade",
    "ctrb",
    "obsv",
    "place",
    "acker",
    "lqr",
    "dlqr",
    "lqe",
    "lyap",
    "dlyap",
    "gram",
    "residue",
    "isstable",
    "order",
    "isct",
    "isdt",
    "printsys",
    "totaldelay",
    "append",
    "ss2ss",
    "canon",
    "lqry",
    "kalman",
    "estim",
    "reg",
    "isproper",
    "issiso",
    "bandwidth",
    "getpeakgain",
    "norm_h2",
    "impulseinfo",
];

fn sys_arg(v: &Value) -> Option<Sys> {
    match v {
        Value::Sys(s) => Some((**s).clone()),
        Value::Num(m) if m.len() == 1 => Some(Sys::gain(m.data[0], 0.0)),
        _ => None,
    }
}

pub(crate) fn need_sys(args: &[Value], k: usize, f: &str) -> R<Sys> {
    args.get(k).and_then(sys_arg).ok_or_else(|| format!("{f}: argument {} must be a system (tf, zpk or ss)", k + 1))
}

pub(crate) fn sysv(s: Sys) -> Value {
    Value::Sys(Box::new(s))
}

pub(crate) fn col(v: Vec<f64>) -> Value {
    let n = v.len();
    Value::Num(Matrix::new(n, 1, v))
}

pub(crate) fn row(v: Vec<f64>) -> Value {
    Value::Num(Matrix::row(v))
}

pub(crate) fn ccol(v: Vec<C>) -> Value {
    CMatrix::column(v).into_value()
}

fn cell1(v: Value) -> Value {
    Value::Cell(Box::new(Cell { rows: 1, cols: 1, items: vec![v] }))
}

/// Name/value options after the positional arguments: `'InputDelay', 0.5`, `'Variable', 'z^-1'`.
fn options(args: &[Value]) -> (Vec<Value>, BTreeMap<String, Value>) {
    let mut pos = Vec::new();
    let mut opts = BTreeMap::new();
    let mut k = 0;
    while k < args.len() {
        if let Value::Str(s) = &args[k]
            && k + 1 < args.len()
            && matches!(
                s.to_ascii_lowercase().as_str(),
                "inputdelay" | "iodelay" | "outputdelay" | "variable" | "ts" | "name" | "inputname" | "outputname" | "statename"
            )
        {
            opts.insert(s.to_ascii_lowercase(), args[k + 1].clone());
            k += 2;
            continue;
        }
        pos.push(args[k].clone());
        k += 1;
    }
    (pos, opts)
}

fn apply_options(mut s: Sys, opts: &BTreeMap<String, Value>) -> R<Sys> {
    let mut delay = 0.0;
    for key in ["inputdelay", "iodelay", "outputdelay"] {
        if let Some(v) = opts.get(key) {
            delay += num(v.clone())?.data.first().copied().unwrap_or(0.0);
        }
    }
    if let Some(Value::Num(m)) = opts.get("ts") {
        s.ts = m.data.first().copied().unwrap_or(0.0);
        if s.ts != 0.0 {
            s.var = 'z';
        }
    }
    if let Some(Value::Str(v)) = opts.get("variable") {
        s.var = match v.as_str() {
            "p" => 'p',
            "q" => 'q',
            "z" | "z^-1" | "q^-1" => 'z',
            _ => s.var,
        };
    }
    if delay > 0.0 {
        if s.is_discrete() {
            // Whole samples: fold z^-d into the system.
            let d = delay.round() as usize;
            let mut zd = vec![1.0];
            zd.extend(std::iter::repeat_n(0.0, d));
            let form = s.form();
            s = Sys::mul(&s, &Sys::tf(vec![1.0], zd, s.ts)?)?.with_form(form)?;
        } else {
            s.delay += delay;
        }
    }
    Ok(s)
}

/// Systems listed in a call (several systems may share one plot), then the rest.
fn split_systems(args: &[Value]) -> (Vec<Sys>, Vec<Value>) {
    let mut systems = Vec::new();
    let mut rest = Vec::new();
    for a in args {
        match a {
            Value::Sys(s) => systems.push((**s).clone()),
            Value::Str(_) if !systems.is_empty() && rest.is_empty() => {} // line format: ignored
            other => rest.push(other.clone()),
        }
    }
    (systems, rest)
}

pub(crate) fn new_figure(it: &mut Interp) -> &mut Figure {
    if !it.hold {
        let idx = match it.current_fig {
            Some(i) if i < it.figures.len() => i,
            _ => {
                it.figures.push(Figure::single());
                it.figures.len() - 1
            }
        };
        it.current_fig = Some(idx);
        // Responses replace what the current figure had, as a new plot does.
        it.figures[idx] = Figure::single();
    }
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

fn response_plot(it: &mut Interp, systems: &[Sys], input: &dyn Fn(&Sys) -> Input, t_end: Option<f64>, title: &str) -> R<()> {
    let mut series = Vec::new();
    let multi = systems.len() > 1;
    for (k, s) in systems.iter().enumerate() {
        let te = t_end.unwrap_or_else(|| resp::auto_tfinal(s));
        let t = resp::time_vector(s, te);
        let inp = input(s);
        let (ny, nu) = s.io_size();
        let inputs = if matches!(inp, Input::Initial(_)) { 1 } else { nu };
        for j in 0..inputs {
            let inp = input(s);
            let ys = resp::simulate(s, inp, j, &t)?;
            for (o, y) in ys.into_iter().enumerate() {
                let mut ser = Series::line(t.clone(), y);
                if s.is_discrete() {
                    ser.style = LineStyle::Stairs;
                }
                if ny * inputs > 1 {
                    ser.label = Some(format!("{}u{} → y{}", if multi { format!("sys{} ", k + 1) } else { String::new() }, j + 1, o + 1));
                } else if multi {
                    ser.label = Some(format!("sys{}", k + 1));
                }
                series.push(ser);
            }
        }
        // The final value as a dashed guide, for a stable system's step response.
        if title.starts_with("Step Response") && s.is_siso() && s.is_stable().unwrap_or(false) {
            let fv = s.dcgain().unwrap_or(f64::NAN);
            if fv.is_finite() {
                let mut g = Series::line(vec![0.0, te], vec![fv, fv]);
                g.dashed = true;
                g.guide = true;
                series.push(g);
            }
        }
    }
    let fig = new_figure(it);
    let ax = fig.axes_mut();
    ax.series.extend(series);
    ax.title = title.into();
    ax.xlabel = "Time (seconds)".into();
    ax.ylabel = "Amplitude".into();
    ax.grid = true;
    Ok(())
}

fn t_spec(rest: &[Value]) -> R<Option<Matrix>> {
    match rest.first() {
        Some(Value::Num(m)) if !m.is_empty() => Ok(Some(m.clone())),
        _ => Ok(None),
    }
}

/// [y, t] (or the plot) for step, impulse and initial.
fn time_response(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    // Legacy form: step(num, den[, t]).
    let (systems, rest) = if matches!(args.first(), Some(Value::Num(_))) && matches!(args.get(1), Some(Value::Num(_))) {
        let s = Sys::tf(arg_m(args, 0, name)?.data, arg_m(args, 1, name)?.data, 0.0)?;
        (vec![s], args[2..].to_vec())
    } else {
        split_systems(args)
    };
    if systems.is_empty() {
        return Err(format!("{name}: give a system, e.g. {name}(tf(1, [1 1]))"));
    }
    let mut x0: Vec<f64> = Vec::new();
    let mut rest = rest;
    if name == "initial" {
        x0 = num(rest.first().cloned().ok_or("initial(sys, x0)")?)?.data;
        rest.remove(0);
    }
    let tspec = t_spec(&rest)?;
    let kind = name.to_string();
    let x0c = x0.clone();
    let make = move |_: &Sys| -> Input {
        match kind.as_str() {
            "impulse" => Input::Impulse,
            "initial" => Input::Initial(x0c.clone()),
            _ => Input::Step,
        }
    };
    if nout == 0 {
        let title = match name {
            "impulse" => "Impulse Response",
            "initial" => "Response to Initial Conditions",
            _ => "Step Response",
        };
        let t_end = tspec.as_ref().map(|m| m.data.last().copied().unwrap_or(10.0));
        return response_plot(it, &systems, &make, t_end, title).map(|_| Vec::new());
    }
    let s = &systems[0];
    let t: Vec<f64> = match &tspec {
        Some(m) if m.len() > 1 => m.data.clone(),
        Some(m) => resp::time_vector(s, m.data[0]),
        None => resp::time_vector(s, resp::auto_tfinal(s)),
    };
    let ys = resp::simulate(s, make(s), 0, &t)?;
    let n = t.len();
    let ny = ys.len();
    let mut ym = Matrix::filled(n, ny, 0.0);
    for (o, y) in ys.iter().enumerate() {
        for (k, v) in y.iter().enumerate() {
            ym.set(k, o, *v);
        }
    }
    Ok(vec![Value::Num(ym), col(t)])
}

fn stepinfo_struct(info: &resp::StepInfo) -> Value {
    let mut m = Fields::new();
    for (k, v) in [
        ("RiseTime", info.rise_time),
        ("SettlingTime", info.settling_time),
        ("SettlingMin", info.settling_min),
        ("SettlingMax", info.settling_max),
        ("Overshoot", info.overshoot),
        ("Undershoot", info.undershoot),
        ("Peak", info.peak),
        ("PeakTime", info.peak_time),
    ] {
        m.insert(k.to_string(), Value::scalar(v));
    }
    Value::Struct(Box::new(m))
}

pub(crate) fn bode_plot(it: &mut Interp, systems: &[Sys], w: Option<&[f64]>, mag_only: bool, title: Option<String>) -> R<()> {
    let mut mags = Vec::new();
    let mut phases = Vec::new();
    for (k, s) in systems.iter().enumerate() {
        let grid = match w {
            Some(w) => w.to_vec(),
            None => freq::auto_grid(s, 500),
        };
        let (mag, phase, _) = freq::bode(s, &grid)?;
        let mut m = Series::line(grid.clone(), mag.iter().map(|v| 20.0 * v.log10()).collect());
        let mut p = Series::line(grid, phase);
        if systems.len() > 1 {
            m.label = Some(format!("sys{}", k + 1));
            p.label = Some(format!("sys{}", k + 1));
        }
        mags.push(m);
        phases.push(p);
    }
    let fig = new_figure(it);
    if mag_only {
        let ax = fig.axes_mut();
        ax.series = mags;
        ax.xlog = true;
        ax.grid = true;
        ax.title = title.unwrap_or_else(|| "Bode Diagram".into());
        ax.xlabel = "Frequency (rad/s)".into();
        ax.ylabel = "Magnitude (dB)".into();
        return Ok(());
    }
    fig.rows = 2;
    fig.cols = 1;
    fig.axes.clear();
    fig.current = 0;
    {
        let ax = fig.axes_mut();
        ax.series = mags;
        ax.xlog = true;
        ax.grid = true;
        ax.title = title.unwrap_or_else(|| "Bode Diagram".into());
        ax.ylabel = "Magnitude (dB)".into();
    }
    fig.current = 1;
    {
        let ax = fig.axes_mut();
        ax.series = phases;
        ax.xlog = true;
        ax.grid = true;
        ax.xlabel = "Frequency (rad/s)".into();
        ax.ylabel = "Phase (deg)".into();
    }
    Ok(())
}

fn marker_series(points: &[C], marker: char, color: char) -> Series {
    let mut s = Series::line(points.iter().map(|p| p.re).collect(), points.iter().map(|p| p.im).collect());
    s.line = false;
    s.marker = Some(marker);
    s.color = Some(color);
    s
}

fn unit_circle() -> Series {
    let n = 200;
    let mut s = Series::line(
        (0..=n).map(|k| (k as f64 / n as f64 * std::f64::consts::TAU).cos()).collect(),
        (0..=n).map(|k| (k as f64 / n as f64 * std::f64::consts::TAU).sin()).collect(),
    );
    s.dashed = true;
    s.guide = true;
    s
}

fn pz_plot(it: &mut Interp, s: &Sys, title: &str) -> R<()> {
    let p = s.poles()?;
    let z = s.zeros()?;
    let fig = new_figure(it);
    let ax = fig.axes_mut();
    if s.is_discrete() {
        ax.series.push(unit_circle());
    }
    ax.series.push(marker_series(&p, 'x', 'b'));
    if !z.is_empty() {
        ax.series.push(marker_series(&z, 'o', 'r'));
    }
    ax.title = title.into();
    ax.xlabel = "Real Axis".into();
    ax.ylabel = "Imaginary Axis".into();
    ax.grid = true;
    ax.equal = true;
    Ok(())
}

/// Lines of constant damping and natural frequency (s-plane) or their images in the z-plane.
fn grid_lines(it: &mut Interp, discrete: bool) {
    let fig = match it.current_fig.and_then(|i| it.figures.get_mut(i)) {
        Some(f) => f,
        None => {
            it.figures.push(Figure::single());
            it.current_fig = Some(it.figures.len() - 1);
            let k = it.figures.len() - 1;
            &mut it.figures[k]
        }
    };
    let ax = fig.axes_mut();
    let mut lines = Vec::new();
    if discrete {
        lines.push(unit_circle());
        for k in 1..10 {
            let zeta = k as f64 / 10.0;
            let wd = (1.0 - zeta * zeta).sqrt();
            let n = 100;
            let pts: Vec<C> = (0..=n)
                .map(|q| {
                    let wn = std::f64::consts::PI / wd * q as f64 / n as f64;
                    (c(-zeta * wn, wn * wd)).exp()
                })
                .collect();
            let mut s = Series::line(pts.iter().map(|p| p.re).collect(), pts.iter().map(|p| p.im).collect());
            s.guide = true;
            lines.push(s.clone());
            s.y = s.y.iter().map(|v| -v).collect();
            lines.push(s);
        }
        for k in 1..=10 {
            let wn = k as f64 * std::f64::consts::PI / 10.0;
            let n = 60;
            let pts: Vec<C> = (0..=n)
                .map(|q| {
                    let th = std::f64::consts::FRAC_PI_2 * q as f64 / n as f64;
                    (c(-wn * th.sin(), wn * th.cos())).exp()
                })
                .collect();
            let mut s = Series::line(pts.iter().map(|p| p.re).collect(), pts.iter().map(|p| p.im).collect());
            s.guide = true;
            lines.push(s.clone());
            s.y = s.y.iter().map(|v| -v).collect();
            lines.push(s);
        }
    } else {
        let reach = ax.series.iter().flat_map(|s| s.x.iter().zip(&s.y).map(|(x, y)| x.hypot(*y))).filter(|v| v.is_finite()).fold(1.0f64, f64::max);
        for k in 1..10 {
            let zeta = k as f64 / 10.0;
            let th = zeta.acos();
            for sign in [1.0, -1.0] {
                let mut s = Series::line(vec![0.0, -reach * th.cos()], vec![0.0, sign * reach * th.sin()]);
                s.guide = true;
                lines.push(s);
            }
        }
        for k in 1..=4 {
            let r = reach * k as f64 / 4.0;
            let n = 60;
            let mut s = Series::line(
                (0..=n).map(|q| -r * (std::f64::consts::PI * q as f64 / n as f64 - std::f64::consts::FRAC_PI_2).cos()).collect(),
                (0..=n).map(|q| r * (std::f64::consts::PI * q as f64 / n as f64 - std::f64::consts::FRAC_PI_2).sin()).collect(),
            );
            s.guide = true;
            lines.push(s);
        }
    }
    // Guides go underneath.
    let mut all = lines;
    all.append(&mut ax.series);
    ax.series = all;
    ax.grid = false;
}

fn method_arg(args: &[Value], k: usize) -> R<Method> {
    let name = arg_str(args, k).unwrap_or_else(|| "zoh".into());
    let prewarp = args.get(k + 1).and_then(|v| match v {
        Value::Num(m) if !m.is_empty() => Some(m.data[0]),
        Value::Struct(o) => o.get("PrewarpFrequency").and_then(|v| if let Value::Num(m) = v { m.data.first().copied() } else { None }),
        _ => None,
    });
    design::parse_method(&name, prewarp)
}

fn roots_arg(args: &[Value], k: usize, f: &str) -> R<Vec<C>> {
    match args.get(k) {
        Some(Value::Cplx(m)) => Ok(m.data.clone()),
        Some(v) => Ok(num(v.clone())?.data.into_iter().map(C::real).collect()),
        None => Err(format!("{f}: missing argument {}", k + 1)),
    }
}

fn abcd(args: &[Value], f: &str) -> R<(Matrix, Matrix, Matrix, Matrix)> {
    if let Some(Value::Sys(s)) = args.first() {
        return s.ss_data();
    }
    let a = arg_m(args, 0, f)?;
    let b = arg_m(args, 1, f)?;
    let c = if args.len() > 2 { arg_m(args, 2, f)? } else { Matrix::filled(0, a.rows, 0.0) };
    let d = if args.len() > 3 { arg_m(args, 3, f)? } else { Matrix::filled(c.rows, b.cols, 0.0) };
    Ok((a, b, c, d))
}

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some(call_inner(it, name, args, nout))
}

fn call_inner(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    match name {
        "tf" | "zpk" | "ss" => {
            let (pos, opts) = options(args);
            // tf('s'), tf('z', Ts)
            if let Some(Value::Str(v)) = pos.first() {
                let ts = if pos.len() > 1 {
                    arg_s(&pos, 1, f)?
                } else if v == "z" || v == "q" {
                    -1.0
                } else {
                    0.0
                };
                let mut s = Sys::tf(vec![1.0, 0.0], vec![1.0], ts)?;
                s.var = v.chars().next().unwrap_or('s');
                let form = if name == "zpk" {
                    Form::Zpk
                } else if name == "ss" {
                    Form::Ss
                } else {
                    Form::Tf
                };
                return Ok(vec![sysv(apply_options(s.with_form(form)?, &opts)?)]);
            }
            // Conversion: tf(sys), zpk(sys), ss(sys)
            if let Some(Value::Sys(s)) = pos.first() {
                let form = match name {
                    "tf" => Form::Tf,
                    "zpk" => Form::Zpk,
                    _ => Form::Ss,
                };
                return Ok(vec![sysv(apply_options(s.with_form(form)?, &opts)?)]);
            }
            let s = match name {
                "tf" => {
                    if pos.len() == 1 {
                        Sys::gain(arg_s(&pos, 0, f)?, 0.0)
                    } else {
                        let num_v = match pos.first() {
                            Some(Value::Cell(cl)) => num(cl.items.first().cloned().ok_or("tf: empty cell")?)?.data,
                            _ => arg_m(&pos, 0, f)?.data,
                        };
                        let den_v = match pos.get(1) {
                            Some(Value::Cell(cl)) => num(cl.items.first().cloned().ok_or("tf: empty cell")?)?.data,
                            _ => arg_m(&pos, 1, f)?.data,
                        };
                        let ts = if pos.len() > 2 { arg_s(&pos, 2, f)? } else { 0.0 };
                        Sys::tf(num_v, den_v, ts)?
                    }
                }
                "zpk" => {
                    if pos.len() == 1 {
                        Sys::zpk(Vec::new(), Vec::new(), arg_s(&pos, 0, f)?, 0.0)
                    } else {
                        let z = roots_arg(&pos, 0, f)?;
                        let p = roots_arg(&pos, 1, f)?;
                        let k = arg_s(&pos, 2, f)?;
                        let ts = if pos.len() > 3 { arg_s(&pos, 3, f)? } else { 0.0 };
                        Sys::zpk(z, p, k, ts)
                    }
                }
                _ => {
                    if pos.len() == 1 {
                        let d = arg_m(&pos, 0, f)?;
                        Sys::ss(Matrix::filled(0, 0, 0.0), Matrix::filled(0, d.cols, 0.0), Matrix::filled(d.rows, 0, 0.0), d, 0.0)?
                    } else {
                        let a = arg_m(&pos, 0, f)?;
                        let b = arg_m(&pos, 1, f)?;
                        let c = arg_m(&pos, 2, f)?;
                        let d = if pos.len() > 3 { arg_m(&pos, 3, f)? } else { Matrix::filled(c.rows, b.cols, 0.0) };
                        let d = if d.len() == 1 && c.rows * b.cols != 1 { Matrix::filled(c.rows, b.cols, d.data[0]) } else { d };
                        let ts = if pos.len() > 4 { arg_s(&pos, 4, f)? } else { 0.0 };
                        Sys::ss(a, b, c, d, ts)?
                    }
                }
            };
            Ok(vec![sysv(apply_options(s, &opts)?)])
        }
        "filt" => {
            // Polynomials in z^-1 (DSP convention).
            let mut n = arg_m(args, 0, f)?.data;
            let mut d = arg_m(args, 1, f)?.data;
            let ts = if args.len() > 2 { arg_s(args, 2, f)? } else { -1.0 };
            let l = n.len().max(d.len());
            n.resize(l, 0.0);
            d.resize(l, 0.0);
            let mut s = Sys::tf(n, d, ts)?;
            s.var = 'z';
            Ok(vec![sysv(s)])
        }
        "tfdata" => {
            let s = need_sys(args, 0, f)?;
            let (n, d) = s.tf_data()?;
            let (n, d) = (trim(&n), trim(&d));
            // Pad the numerator to the denominator's length, as is returned.
            let mut np = vec![0.0; d.len().saturating_sub(n.len())];
            np.extend(n);
            let v = arg_str(args, 1).is_some_and(|s| s == "v");
            if v {
                Ok(vec![row(np), row(d), Value::scalar(s.ts.max(0.0))])
            } else {
                Ok(vec![cell1(row(np)), cell1(row(d)), Value::scalar(s.ts.max(0.0))])
            }
        }
        "zpkdata" => {
            let s = need_sys(args, 0, f)?;
            let (z, p, k) = s.zpk_data()?;
            let v = arg_str(args, 1).is_some_and(|s| s == "v");
            if v {
                Ok(vec![ccol(z), ccol(p), Value::scalar(k), Value::scalar(s.ts.max(0.0))])
            } else {
                Ok(vec![cell1(ccol(z)), cell1(ccol(p)), Value::scalar(k), Value::scalar(s.ts.max(0.0))])
            }
        }
        "ssdata" => {
            let s = need_sys(args, 0, f)?;
            let (a, b, c, d) = s.ss_data()?;
            Ok(vec![Value::Num(a), Value::Num(b), Value::Num(c), Value::Num(d), Value::scalar(s.ts.max(0.0))])
        }
        "tf2ss" => {
            let (a, b, c, d) = crate::control::tf2ss(&arg_m(args, 0, f)?.data, &arg_m(args, 1, f)?.data)?;
            Ok(vec![Value::Num(a), Value::Num(b), Value::Num(c), Value::Num(d)])
        }
        "ss2tf" => {
            let (a, b, c, d) = abcd(args, f)?;
            let iu = if args.len() > 4 { arg_s(args, 4, f)? as usize - 1 } else { 0 };
            let s = Sys::ss(a, b, c, d, 0.0)?.channel(0, iu)?;
            let (n, dd) = s.tf_data()?;
            let mut np = vec![0.0; dd.len().saturating_sub(n.len())];
            np.extend(n);
            Ok(vec![row(np), row(dd)])
        }
        "tf2zp" => {
            let s = Sys::tf(arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data, 0.0)?;
            let (z, p, k) = s.zpk_data()?;
            Ok(vec![ccol(z), ccol(p), Value::scalar(k)])
        }
        "zp2tf" => {
            let s = Sys::zpk(roots_arg(args, 0, f)?, roots_arg(args, 1, f)?, arg_s(args, 2, f)?, 0.0);
            let (n, d) = s.tf_data()?;
            let mut np = vec![0.0; d.len().saturating_sub(n.len())];
            np.extend(n);
            Ok(vec![row(np), row(d)])
        }
        "series" => Ok(vec![sysv(Sys::mul(&need_sys(args, 1, f)?, &need_sys(args, 0, f)?)?)]),
        "parallel" => Ok(vec![sysv(Sys::add(&need_sys(args, 0, f)?, &need_sys(args, 1, f)?)?)]),
        "feedback" => {
            let g = need_sys(args, 0, f)?;
            let h = if args.len() > 1 { need_sys(args, 1, f)? } else { Sys::gain(1.0, g.ts) };
            let sign = if args.len() > 2 { arg_s(args, 2, f)? } else { -1.0 };
            Ok(vec![sysv(Sys::feedback(&g, &h, if sign > 0.0 { 1.0 } else { -1.0 })?)])
        }
        "minreal" => {
            let s = need_sys(args, 0, f)?;
            let tol = if args.len() > 1 { arg_s(args, 1, f)? } else { 1e-5 };
            if nout == 0 || nout == 1 {
                let (z0, p0) = (s.zeros()?.len(), s.poles()?.len());
                let r = s.minreal(tol)?;
                let removed = p0.saturating_sub(r.poles()?.len());
                if removed > 0 {
                    it.out.push_str(&format!("{removed} state{} removed.\n", if removed == 1 { "" } else { "s" }));
                }
                let _ = z0;
                return Ok(vec![sysv(r)]);
            }
            Ok(vec![sysv(s.minreal(tol)?)])
        }
        "pole" => Ok(vec![ccol(need_sys(args, 0, f)?.poles()?)]),
        "zero" => {
            let s = need_sys(args, 0, f)?;
            let (z, _, k) = s.zpk_data()?;
            Ok(vec![ccol(z), Value::scalar(k)])
        }
        "dcgain" => Ok(m1(need_sys(args, 0, f)?.dcgain()?)),
        "isstable" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![if need_sys(args, 0, f)?.is_stable()? { 1.0 } else { 0.0 }]))]),
        "isproper" => {
            let s = need_sys(args, 0, f)?;
            let ok = match s.tf_data() {
                Ok((n, d)) => trim(&n).len() <= trim(&d).len(),
                Err(_) => true,
            };
            Ok(vec![Value::Num(Matrix::logical(1, 1, vec![if ok { 1.0 } else { 0.0 }]))])
        }
        "issiso" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![if need_sys(args, 0, f)?.is_siso() { 1.0 } else { 0.0 }]))]),
        "order" => Ok(m1(need_sys(args, 0, f)?.order() as f64)),
        "isct" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![if need_sys(args, 0, f)?.is_discrete() { 0.0 } else { 1.0 }]))]),
        "isdt" => Ok(vec![Value::Num(Matrix::logical(1, 1, vec![if need_sys(args, 0, f)?.is_discrete() { 1.0 } else { 0.0 }]))]),
        "totaldelay" => Ok(m1(need_sys(args, 0, f)?.delay)),
        "damp" => {
            let s = need_sys(args, 0, f)?;
            let rows = freq::damp(&s)?;
            if nout >= 1 {
                return Ok(vec![
                    col(rows.iter().map(|r| r.1).collect()),
                    col(rows.iter().map(|r| r.2).collect()),
                    ccol(rows.iter().map(|r| r.0).collect()),
                ]);
            }
            let mut out = String::from("\n");
            out.push_str(&format!("  {:<26} {:>12} {:>24} {:>24}\n", "Pole", "Damping", "Frequency (rad/seconds)", "Time Constant (seconds)"));
            for (p, wn, z) in rows {
                let pt = if p.im == 0.0 { num_text(p.re) } else { super::complex::fmt_c(p, 2) };
                let tau = if s.is_discrete() {
                    let ts = if s.ts > 0.0 { s.ts } else { 1.0 };
                    let sv = p.ln() / C::real(ts);
                    if sv.re < 0.0 { -1.0 / sv.re } else { f64::NAN }
                } else if p.re < 0.0 {
                    -1.0 / p.re
                } else {
                    f64::NAN
                };
                out.push_str(&format!(
                    "  {:<26} {:>12} {:>14} {:>16}\n",
                    pt,
                    num_text((z * 1e4).round() / 1e4),
                    num_text((wn * 1e4).round() / 1e4),
                    if tau.is_finite() { num_text((tau * 1e4).round() / 1e4) } else { "-".into() }
                ));
            }
            it.out.push_str(&out);
            Ok(Vec::new())
        }
        "pzmap" | "pzplot" => {
            let s = need_sys(args, 0, f)?;
            if nout >= 1 {
                return Ok(vec![ccol(s.poles()?), ccol(s.zeros()?)]);
            }
            pz_plot(it, &s, "Pole-Zero Map")?;
            Ok(Vec::new())
        }
        "step" | "stepplot" | "impulse" | "impulseplot" | "initial" => {
            let base = name.trim_end_matches("plot");
            time_response(it, base, args, nout)
        }
        "lsim" | "dlsim" => {
            // lsim(sys, u, t[, x0]) or lsim(num, den, u, t); dlsim(num, den, u)
            let (s, rest) = if let Some(Value::Sys(s)) = args.first() {
                ((**s).clone(), args[1..].to_vec())
            } else {
                let ts = if name == "dlsim" { 1.0 } else { 0.0 };
                (Sys::tf(arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data, ts)?, args[2..].to_vec())
            };
            let u = num(rest.first().cloned().ok_or(format!("{f}: give the input u"))?)?;
            let t = match rest.get(1) {
                Some(v) => num(v.clone())?.data,
                None => {
                    let ts = if s.ts > 0.0 { s.ts } else { 1.0 };
                    (0..u.len()).map(|k| k as f64 * ts).collect()
                }
            };
            if u.len() != t.len() && u.rows != t.len() {
                return Err(format!("{f}: u has {} samples but t has {}", u.len(), t.len()));
            }
            let x0 = rest.get(2).map(|v| num(v.clone())).transpose()?;
            let mut ys = resp::simulate(&s, Input::Signal(u.data[..t.len()].to_vec()), 0, &t)?;
            if let Some(x0) = x0 {
                let free = resp::simulate(&s, Input::Initial(x0.data.clone()), 0, &t)?;
                for (y, fr) in ys.iter_mut().zip(free) {
                    for (a, bb) in y.iter_mut().zip(fr) {
                        *a += bb;
                    }
                }
            }
            if nout == 0 {
                let mut series = vec![{
                    let mut sr = Series::line(t.clone(), u.data[..t.len()].to_vec());
                    sr.guide = true;
                    sr.label = Some("u".into());
                    sr
                }];
                for (o, y) in ys.into_iter().enumerate() {
                    let mut sr = Series::line(t.clone(), y);
                    if s.is_discrete() {
                        sr.style = LineStyle::Stairs;
                    }
                    sr.label = Some(if o == 0 { "y".into() } else { format!("y{}", o + 1) });
                    series.push(sr);
                }
                let fig = new_figure(it);
                let ax = fig.axes_mut();
                ax.series = series;
                ax.title = "Linear Simulation Results".into();
                ax.xlabel = "Time (seconds)".into();
                ax.ylabel = "Amplitude".into();
                ax.grid = true;
                return Ok(Vec::new());
            }
            let n = t.len();
            let ny = ys.len();
            let mut ym = Matrix::filled(n, ny, 0.0);
            for (o, y) in ys.iter().enumerate() {
                for (k, v) in y.iter().enumerate() {
                    ym.set(k, o, *v);
                }
            }
            Ok(vec![Value::Num(ym), col(t)])
        }
        "dstep" | "dimpulse" => {
            let s = Sys::tf(arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data, 1.0)?;
            let n = if args.len() > 2 { arg_s(args, 2, f)? as usize } else { (resp::auto_tfinal(&s) as usize).clamp(10, 2000) };
            let t: Vec<f64> = (0..n).map(|k| k as f64).collect();
            let u: Vec<f64> = if name == "dstep" { vec![1.0; n] } else { (0..n).map(|k| if k == 0 { 1.0 } else { 0.0 }).collect() };
            let ys = resp::simulate(&s, Input::Signal(u), 0, &t)?;
            let y = ys.into_iter().next().unwrap_or_default();
            if nout == 0 {
                let mut sr = Series::line(t, y);
                sr.style = LineStyle::Stem;
                sr.marker = Some('o');
                let fig = new_figure(it);
                let ax = fig.axes_mut();
                ax.series = vec![sr];
                ax.title = if name == "dstep" { "Step Response".into() } else { "Impulse Response".into() };
                ax.xlabel = "Samples".into();
                ax.ylabel = "Amplitude".into();
                ax.grid = true;
                return Ok(Vec::new());
            }
            Ok(vec![col(y)])
        }
        "stepinfo" | "lsiminfo" | "impulseinfo" => {
            if let Some(Value::Sys(s)) = args.first() {
                let te = resp::auto_tfinal(s);
                let t = resp::time_vector(s, te * 2.0);
                let y = resp::simulate(s, Input::Step, 0, &t)?.into_iter().next().unwrap_or_default();
                let yf = s.dcgain()?;
                return Ok(vec![stepinfo_struct(&resp::stepinfo(&t, &y, yf))]);
            }
            let y = arg_m(args, 0, f)?.data;
            let t = if args.len() > 1 { arg_m(args, 1, f)?.data } else { (0..y.len()).map(|k| k as f64).collect() };
            let yf = if args.len() > 2 { arg_s(args, 2, f)? } else { y.last().copied().unwrap_or(f64::NAN) };
            Ok(vec![stepinfo_struct(&resp::stepinfo(&t, &y, yf))])
        }
        "bode" | "bodeplot" | "bodemag" => {
            let (systems, rest) = split_systems(args);
            if systems.is_empty() {
                return Err(format!("{f}: give a system"));
            }
            let w: Option<Vec<f64>> = match rest.first() {
                Some(Value::Num(m)) if m.len() == 2 => {
                    let (a, bb) = (m.data[0].log10(), m.data[1].log10());
                    Some((0..500).map(|k| 10f64.powf(a + (bb - a) * k as f64 / 499.0)).collect())
                }
                Some(Value::Num(m)) if m.len() > 2 => Some(m.data.clone()),
                Some(Value::Cell(cl)) if cl.items.len() == 2 => {
                    let a = num(cl.items[0].clone())?.data[0].log10();
                    let bb = num(cl.items[1].clone())?.data[0].log10();
                    Some((0..500).map(|k| 10f64.powf(a + (bb - a) * k as f64 / 499.0)).collect())
                }
                _ => None,
            };
            if nout >= 1 {
                let s = &systems[0];
                let grid = w.clone().unwrap_or_else(|| freq::auto_grid(s, 500));
                let (mag, phase, _) = freq::bode(s, &grid)?;
                return Ok(vec![col(mag), col(phase), col(grid)]);
            }
            bode_plot(it, &systems, w.as_deref(), name == "bodemag", None)?;
            Ok(Vec::new())
        }
        "bodeasin" => {
            // The Bode diagram with its straight-line approximation over it.
            let s = match args.first() {
                Some(Value::Sys(s)) => (**s).clone(),
                _ => return Err("bodeasin: give a system".into()),
            };
            let grid = match args.get(1) {
                Some(Value::Num(m)) if m.len() == 2 => {
                    let (a, bb) = (m.data[0].log10(), m.data[1].log10());
                    (0..500).map(|k| 10f64.powf(a + (bb - a) * k as f64 / 499.0)).collect()
                }
                Some(Value::Num(m)) if m.len() > 2 => m.data.clone(),
                _ => freq::auto_grid(&s, 500),
            };
            let (mag, phase) = freq::bode_asymptotes(&s, &grid)?;
            if nout >= 1 {
                return Ok(vec![col(mag), col(phase), col(grid)]);
            }
            bode_plot(it, std::slice::from_ref(&s), Some(&grid), false, Some("Bode: real y asintótico".into()))?;
            let fig = it.figures.last_mut().ok_or("bodeasin: no figure")?;
            for (k, y) in [mag, phase].into_iter().enumerate() {
                let mut line = Series::line(grid.clone(), y);
                line.dashed = true;
                line.color = Some('r');
                line.label = Some("asintótico".into());
                if let Some((_, ax)) = fig.axes.get_mut(k) {
                    if let Some(real) = ax.series.first_mut() {
                        real.label = Some("real".into());
                    }
                    ax.series.push(line);
                }
            }
            Ok(Vec::new())
        }
        "margin" | "allmargin" => {
            // margin(sys) or margin(mag, phase, w)
            let s = match args.first() {
                Some(Value::Sys(s)) => (**s).clone(),
                _ => return Err("margin: give a system".into()),
            };
            let m = freq::margin(&s)?;
            if name == "allmargin" {
                let mut st = Fields::new();
                st.insert("GainMargin".to_string(), Value::scalar(m.gm));
                st.insert("GMFrequency".to_string(), Value::scalar(m.wcg));
                st.insert("PhaseMargin".to_string(), Value::scalar(m.pm));
                st.insert("PMFrequency".to_string(), Value::scalar(m.wcp));
                st.insert(
                    "Stable".to_string(),
                    Value::scalar(if Sys::feedback(&s, &Sys::gain(1.0, s.ts), -1.0).and_then(|c| c.is_stable()).unwrap_or(false) {
                        1.0
                    } else {
                        0.0
                    }),
                );
                return Ok(vec![Value::Struct(Box::new(st))]);
            }
            if nout >= 1 {
                return Ok(vec![Value::scalar(m.gm), Value::scalar(m.pm), Value::scalar(m.wcg), Value::scalar(m.wcp)]);
            }
            let gm_db = 20.0 * m.gm.log10();
            let title = format!(
                "Gm = {} dB (at {} rad/s), Pm = {} deg (at {} rad/s)",
                if gm_db.is_finite() { num_text((gm_db * 100.0).round() / 100.0) } else { "Inf".into() },
                if m.wcg.is_nan() { "-".into() } else { num_text((m.wcg * 1000.0).round() / 1000.0) },
                if m.pm.is_finite() { num_text((m.pm * 100.0).round() / 100.0) } else { "Inf".into() },
                if m.wcp.is_nan() { "-".into() } else { num_text((m.wcp * 1000.0).round() / 1000.0) },
            );
            bode_plot(it, &[s], None, false, Some(title))?;
            Ok(Vec::new())
        }
        "nyquist" | "nyquistplot" | "nichols" => {
            let (systems, rest) = split_systems(args);
            let s = systems.first().cloned().ok_or(format!("{f}: give a system"))?;
            let w = match rest.first() {
                Some(Value::Num(m)) if m.len() > 2 => m.data.clone(),
                _ => freq::auto_grid(&s, 1500),
            };
            let (mag, phase, h) = freq::bode(&s, &w)?;
            if nout >= 1 {
                if name == "nichols" {
                    return Ok(vec![col(mag), col(phase), col(w)]);
                }
                return Ok(vec![col(h.iter().map(|v| v.re).collect()), col(h.iter().map(|v| v.im).collect()), col(w)]);
            }
            let fig = new_figure(it);
            let ax = fig.axes_mut();
            if name == "nichols" {
                ax.series.push(Series::line(phase, mag.iter().map(|v| 20.0 * v.log10()).collect()));
                let mut crit = Series::line(vec![-180.0], vec![0.0]);
                crit.line = false;
                crit.marker = Some('+');
                crit.color = Some('r');
                ax.series.push(crit);
                ax.title = "Nichols Chart".into();
                ax.xlabel = "Phase (deg)".into();
                ax.ylabel = "Magnitude (dB)".into();
            } else {
                // Clip far excursions (poles on the axis) so the plot stays readable.
                let lim = h.iter().map(|v| v.abs()).filter(|v| v.is_finite()).fold(0.0f64, f64::max).min(1e3);
                let pts: Vec<C> = h.iter().map(|v| if v.abs() > lim * 1.01 { *v / C::real(v.abs()) * C::real(lim) } else { *v }).collect();
                ax.series.push(Series::line(pts.iter().map(|v| v.re).collect(), pts.iter().map(|v| v.im).collect()));
                let mut neg = Series::line(pts.iter().rev().map(|v| v.re).collect(), pts.iter().rev().map(|v| -v.im).collect());
                neg.dashed = true;
                ax.series.push(neg);
                let mut crit = Series::line(vec![-1.0], vec![0.0]);
                crit.line = false;
                crit.marker = Some('+');
                crit.color = Some('r');
                ax.series.push(crit);
                ax.title = "Nyquist Diagram".into();
                ax.xlabel = "Real Axis".into();
                ax.ylabel = "Imaginary Axis".into();
                ax.equal = true;
            }
            ax.grid = true;
            Ok(Vec::new())
        }
        "freqresp" => {
            let s = need_sys(args, 0, f)?;
            let w = arg_m(args, 1, f)?.data;
            Ok(vec![freq::freqresp(&s, &w)?.into_value()])
        }
        "evalfr" => {
            let s = need_sys(args, 0, f)?;
            let x = match args.get(1) {
                Some(Value::Cplx(m)) => m.data[0],
                Some(v) => C::real(num(v.clone())?.data.first().copied().unwrap_or(0.0)),
                None => return Err("evalfr(sys, s)".into()),
            };
            Ok(vec![CMatrix::scalar(freq::eval(&s, x)?).into_value()])
        }
        "bandwidth" => {
            let s = need_sys(args, 0, f)?;
            let dc = s.dcgain()?.abs();
            let w = freq::auto_grid(&s, 4000);
            let (mag, _, _) = freq::bode(&s, &w)?;
            let lim = dc / 2f64.sqrt();
            Ok(m1(w.iter().zip(&mag).find(|(_, m)| **m < lim).map(|(w, _)| *w).unwrap_or(f64::INFINITY)))
        }
        "getpeakgain" => {
            let s = need_sys(args, 0, f)?;
            let w = freq::auto_grid(&s, 4000);
            let (mag, _, _) = freq::bode(&s, &w)?;
            let (k, m) = mag.iter().enumerate().fold((0, 0.0f64), |a, (k, v)| if *v > a.1 { (k, *v) } else { a });
            Ok(vec![Value::scalar(m), Value::scalar(w[k])])
        }
        "rlocus" | "rlocusplot" => {
            let s = need_sys(args, 0, f)?;
            let ks = match args.get(1) {
                Some(Value::Num(m)) if !m.is_empty() => m.data.clone(),
                _ => freq::rlocus_gains(&s)?,
            };
            let branches = freq::rlocus(&s, &ks)?;
            if nout >= 1 {
                let nb = branches.len();
                let nk = ks.len();
                let mut m = CMatrix::new(nb, nk, vec![C::default(); nb * nk]);
                for (i, b) in branches.iter().enumerate() {
                    for (j, v) in b.iter().enumerate() {
                        m.set(i, j, *v);
                    }
                }
                return Ok(vec![m.into_value(), row(ks)]);
            }
            let p = s.poles()?;
            let z = s.zeros()?;
            let fig = new_figure(it);
            let ax = fig.axes_mut();
            for b in &branches {
                let pts: Vec<&C> = b.iter().filter(|v| v.re.is_finite() && v.im.is_finite() && v.abs() < 1e6).collect();
                ax.series.push(Series::line(pts.iter().map(|v| v.re).collect(), pts.iter().map(|v| v.im).collect()));
            }
            if s.is_discrete() {
                ax.series.insert(0, unit_circle());
            }
            ax.series.push(marker_series(&p, 'x', 'b'));
            if !z.is_empty() {
                ax.series.push(marker_series(&z, 'o', 'r'));
            }
            ax.title = "Root Locus".into();
            ax.xlabel = "Real Axis".into();
            ax.ylabel = "Imaginary Axis".into();
            ax.grid = true;
            ax.equal = true;
            Ok(Vec::new())
        }
        "sgrid" | "zgrid" => {
            grid_lines(it, name == "zgrid");
            Ok(Vec::new())
        }
        "c2d" => {
            let s = need_sys(args, 0, f)?;
            let ts = arg_s(args, 1, f)?;
            let m = method_arg(args, 2)?;
            Ok(vec![sysv(design::c2d(&s, ts, m)?)])
        }
        "d2c" => {
            let s = need_sys(args, 0, f)?;
            let m = method_arg(args, 1)?;
            Ok(vec![sysv(design::d2c(&s, m)?)])
        }
        "pade" => {
            if let Some(Value::Sys(s)) = args.first() {
                let n = if args.len() > 1 { arg_s(args, 1, f)? as usize } else { 1 };
                let mut base = (**s).clone();
                let tau = base.delay;
                base.delay = 0.0;
                if tau == 0.0 {
                    return Ok(vec![sysv(base)]);
                }
                let (pn, pd) = design::pade(tau, n);
                let form = base.form();
                return Ok(vec![sysv(Sys::mul(&base, &Sys::tf(pn, pd, 0.0)?)?.with_form(form)?)]);
            }
            let t = arg_s(args, 0, f)?;
            let n = if args.len() > 1 { arg_s(args, 1, f)? as usize } else { 1 };
            let (pn, pd) = design::pade(t, n);
            if nout == 0 {
                bode_plot(it, &[Sys::tf(pn, pd, 0.0)?], None, false, Some(format!("Pade approximation of order {n}")))?;
                return Ok(Vec::new());
            }
            Ok(vec![row(pn), row(pd)])
        }
        "ctrb" => {
            let (a, b, _, _) = abcd(args, f)?;
            Ok(nm(design::ctrb(&a, &b)?))
        }
        "obsv" => {
            if let Some(Value::Sys(s)) = args.first() {
                let (a, _, c, _) = s.ss_data()?;
                return Ok(nm(design::obsv(&a, &c)?));
            }
            Ok(nm(design::obsv(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?)?))
        }
        "place" | "acker" => {
            let (a, b) = if let Some(Value::Sys(s)) = args.first() {
                let (a, b, _, _) = s.ss_data()?;
                (a, b)
            } else {
                (arg_m(args, 0, f)?, arg_m(args, 1, f)?)
            };
            let p = roots_arg(args, if matches!(args.first(), Some(Value::Sys(_))) { 1 } else { 2 }, f)?;
            let k = if name == "acker" { design::acker(&a, &b, &p)? } else { design::place(&a, &b, &p)? };
            Ok(nm(k))
        }
        "lqr" | "dlqr" | "lqry" => {
            let (a, b, q, r, nn, discrete) = if let Some(Value::Sys(s)) = args.first() {
                let (a, b, c, _) = s.ss_data()?;
                let mut q = arg_m(args, 1, f)?;
                if name == "lqry" {
                    q = super::linalg::mul(&super::linalg::mul(&c.transpose(), &q)?, &c)?;
                }
                let r = arg_m(args, 2, f)?;
                let nn = if args.len() > 3 { Some(arg_m(args, 3, f)?) } else { None };
                (a, b, q, r, nn, s.is_discrete())
            } else {
                let nn = if args.len() > 4 { Some(arg_m(args, 4, f)?) } else { None };
                (arg_m(args, 0, f)?, arg_m(args, 1, f)?, arg_m(args, 2, f)?, arg_m(args, 3, f)?, nn, name == "dlqr")
            };
            let (k, p, e) = if discrete { design::dlqr(&a, &b, &q, &r)? } else { design::lqr(&a, &b, &q, &r, nn.as_ref())? };
            Ok(vec![Value::Num(k), Value::Num(p), ccol(e)])
        }
        "lqe" | "kalman" => {
            // lqe(A, G, C, Q, R): the estimator gain L = lqr(Aᵀ, Cᵀ, G Q Gᵀ, R)ᵀ.
            let (a, g, c, q, r) = if let Some(Value::Sys(s)) = args.first() {
                let (a, b, c, _) = s.ss_data()?;
                (a, b, c, arg_m(args, 1, f)?, arg_m(args, 2, f)?)
            } else {
                (arg_m(args, 0, f)?, arg_m(args, 1, f)?, arg_m(args, 2, f)?, arg_m(args, 3, f)?, arg_m(args, 4, f)?)
            };
            let gqg = super::linalg::mul(&super::linalg::mul(&g, &q)?, &g.transpose())?;
            let (l, p, e) = design::lqr(&a.transpose(), &c.transpose(), &gqg, &r, None)?;
            Ok(vec![Value::Num(l.transpose()), Value::Num(p), ccol(e)])
        }
        "estim" | "reg" => {
            // reg(sys, K, L): the observer-based controller; estim(sys, L): the estimator.
            let s = need_sys(args, 0, f)?;
            let (a, b, c, _d) = s.ss_data()?;
            let (k, l) =
                if name == "reg" { (arg_m(args, 1, f)?, arg_m(args, 2, f)?) } else { (Matrix::filled(b.cols, a.rows, 0.0), arg_m(args, 1, f)?) };
            let lc = super::linalg::mul(&l, &c)?;
            let bk = super::linalg::mul(&b, &k)?;
            if name == "reg" {
                // x̂' = (A - B K - L C) x̂ + L y,  u = -K x̂
                let ac = super::linalg::add(&super::linalg::add(&a, &bk, -1.0), &lc, -1.0);
                let ctrl = Sys::ss(ac, l.clone(), super::linalg::scale(&k, -1.0), Matrix::filled(k.rows, l.cols, 0.0), s.ts)?;
                return Ok(vec![sysv(ctrl)]);
            }
            // x̂' = (A - L C) x̂ + [B L] [u; y],  outputs ŷ and x̂
            let ae = super::linalg::add(&a, &lc, -1.0);
            let be = crate::control::hcat(&b, &l);
            let ce = crate::control::vcat(&c, &Matrix::identity(a.rows));
            let de = Matrix::filled(ce.rows, be.cols, 0.0);
            Ok(vec![sysv(Sys::ss(ae, be, ce, de, s.ts)?)])
        }
        "lyap" => Ok(nm(super::linalg::lyap(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?)?)),
        "dlyap" => Ok(nm(super::linalg::dlyap(&arg_m(args, 0, f)?, &arg_m(args, 1, f)?)?)),
        "gram" => {
            let s = need_sys(args, 0, f)?;
            let (a, b, c, _) = s.ss_data()?;
            let kind = arg_str(args, 1).unwrap_or_else(|| "c".into());
            let (aa, q) =
                if kind == "o" { (a.transpose(), super::linalg::mul(&c.transpose(), &c)?) } else { (a, super::linalg::mul(&b, &b.transpose())?) };
            let g = if s.is_discrete() { super::linalg::dlyap(&aa, &q)? } else { super::linalg::lyap(&aa, &q)? };
            Ok(nm(g))
        }
        "residue" => {
            if args.len() >= 3 {
                // [b, a] = residue(r, p, k): back to a ratio of polynomials.
                let r = roots_arg(args, 0, f)?;
                let p = roots_arg(args, 1, f)?;
                let k = arg_m(args, 2, f)?.data;
                let den = super::complex::poly_from_roots(&p);
                let mut numc = vec![C::default(); den.len().saturating_sub(1).max(1)];
                for (i, ri) in r.iter().enumerate() {
                    // r_i · Π_{j≠i}(s - p_j)
                    let others: Vec<C> = p.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, v)| *v).collect();
                    let mut term = vec![C::real(1.0)];
                    for o in others {
                        let mut next = vec![C::default(); term.len() + 1];
                        for (q, a) in term.iter().enumerate() {
                            next[q] = next[q] + *a;
                            next[q + 1] = next[q + 1] - *a * o;
                        }
                        term = next;
                    }
                    let off = numc.len() - term.len();
                    for (q, a) in term.iter().enumerate() {
                        numc[off + q] = numc[off + q] + *a * *ri;
                    }
                }
                let mut num_r: Vec<f64> = numc.iter().map(|v| v.re).collect();
                if !k.is_empty() {
                    num_r = crate::control::padd(&num_r, &pmul(&k, &den));
                }
                return Ok(vec![row(trim(&num_r)), row(den)]);
            }
            let (r, p, k) = design::residue(&arg_m(args, 0, f)?.data, &arg_m(args, 1, f)?.data)?;
            Ok(vec![ccol(r), ccol(p), row(k)])
        }
        "printsys" => {
            let s = Sys::tf(arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data, 0.0)?;
            it.out.push_str(&format!("{s}\n"));
            Ok(Vec::new())
        }
        "append" => {
            let mut acc: Option<Sys> = None;
            for a in args {
                let s = sys_arg(a).ok_or("append: every argument must be a system")?;
                acc = Some(match acc {
                    None => s.with_form(Form::Ss)?,
                    Some(x) => block_diag(&x, &s)?,
                });
            }
            Ok(vec![sysv(acc.ok_or("append: give systems")?)])
        }
        "ss2ss" => {
            let s = need_sys(args, 0, f)?;
            let t = arg_m(args, 1, f)?;
            let (a, b, c, d) = s.ss_data()?;
            let ti = super::linalg::inverse(&t)?;
            let a2 = super::linalg::mul(&super::linalg::mul(&t, &a)?, &ti)?;
            Ok(vec![sysv(Sys::ss(a2, super::linalg::mul(&t, &b)?, super::linalg::mul(&c, &ti)?, d, s.ts)?)])
        }
        "canon" => {
            let s = need_sys(args, 0, f)?;
            let kind = arg_str(args, 1).unwrap_or_else(|| "modal".into());
            let (a, b, c, d) = s.ss_data()?;
            if kind == "companion" {
                let (n_, d_) = s.tf_data()?;
                let (a2, b2, c2, d2) = crate::control::tf2ss(&n_, &d_)?;
                // Observable companion: the transpose of the controller form.
                return Ok(vec![sysv(Sys::ss(a2.transpose(), c2.transpose(), b2.transpose(), d2, s.ts)?)]);
            }
            // Modal form for real, distinct eigenvalues.
            let e = super::linalg::eigvals(&a)?;
            if e.iter().any(|v| v.im != 0.0) {
                return Err("canon 'modal': complex eigenvalues aren't supported yet".into());
            }
            let n = a.rows;
            let mut v = Matrix::filled(n, n, 0.0);
            for (k, lam) in e.iter().enumerate() {
                let vec = super::linalg::null_vector(&CMatrix::from_real(&a), *lam);
                for (r, x) in vec.data.iter().enumerate() {
                    v.set(r, k, x.re);
                }
            }
            let t = super::linalg::inverse(&v)?;
            let a2 = super::linalg::mul(&super::linalg::mul(&t, &a)?, &v)?;
            Ok(vec![sysv(Sys::ss(a2, super::linalg::mul(&t, &b)?, super::linalg::mul(&c, &v)?, d, s.ts)?), Value::Num(t)])
        }
        "norm_h2" => Err("norm_h2: not available yet".into()),
        _ => Err(format!("'{name}' is not available yet")),
    }
}

fn block_diag(a: &Sys, b: &Sys) -> R<Sys> {
    let (a1, b1, c1, d1) = a.ss_data()?;
    let (a2, b2, c2, d2) = b.ss_data()?;
    let z = |r, c| Matrix::filled(r, c, 0.0);
    let aa = super::linalg::blocks(&a1, &z(a1.rows, a2.cols), &z(a2.rows, a1.cols), &a2);
    let bb = super::linalg::blocks(&b1, &z(b1.rows, b2.cols), &z(b2.rows, b1.cols), &b2);
    let cc = super::linalg::blocks(&c1, &z(c1.rows, c2.cols), &z(c2.rows, c1.cols), &c2);
    let dd = super::linalg::blocks(&d1, &z(d1.rows, d2.cols), &z(d2.rows, d1.cols), &d2);
    Sys::ss(aa, bb, cc, dd, a.ts)
}

/// `[G1 G2; G3 G4]`: a system with several inputs and outputs.
pub fn sys_concat(rows: &[Vec<Value>]) -> R<Value> {
    let mut row_sys: Vec<Sys> = Vec::new();
    for r in rows {
        let mut acc: Option<Sys> = None;
        for v in r {
            let s = sys_arg(v).ok_or("[…]: only systems and numbers can be combined into a system")?;
            acc = Some(match acc {
                None => s.with_form(Form::Ss)?,
                Some(x) => {
                    // Side by side: same outputs, more inputs.
                    let (a1, b1, c1, d1) = x.ss_data()?;
                    let (a2, b2, c2, d2) = s.ss_data()?;
                    if c1.rows != c2.rows {
                        return Err("[G1 G2]: the systems need the same number of outputs".into());
                    }
                    let z = |r, c| Matrix::filled(r, c, 0.0);
                    let aa = super::linalg::blocks(&a1, &z(a1.rows, a2.cols), &z(a2.rows, a1.cols), &a2);
                    let bb = super::linalg::blocks(&b1, &z(b1.rows, b2.cols), &z(b2.rows, b1.cols), &b2);
                    Sys::ss(aa, bb, crate::control::hcat(&c1, &c2), crate::control::hcat(&d1, &d2), x.ts.max(s.ts))?
                }
            });
        }
        row_sys.push(acc.ok_or("empty row")?);
    }
    let mut acc: Option<Sys> = None;
    for s in row_sys {
        acc = Some(match acc {
            None => s,
            Some(x) => {
                let (a1, b1, c1, d1) = x.ss_data()?;
                let (a2, b2, c2, d2) = s.ss_data()?;
                if b1.cols != b2.cols {
                    return Err("[G1; G2]: the systems need the same number of inputs".into());
                }
                let z = |r, c| Matrix::filled(r, c, 0.0);
                let aa = super::linalg::blocks(&a1, &z(a1.rows, a2.cols), &z(a2.rows, a1.cols), &a2);
                let cc = super::linalg::blocks(&c1, &z(c1.rows, c2.cols), &z(c2.rows, c1.cols), &c2);
                Sys::ss(aa, crate::control::vcat(&b1, &b2), cc, crate::control::vcat(&d1, &d2), x.ts.max(s.ts))?
            }
        });
    }
    Ok(sysv(acc.ok_or("empty")?))
}

/// G.num, G.den, G.Ts, G.A… (the properties scripts read most).
pub fn sys_field(s: &Sys, f: &str) -> R<Value> {
    Ok(match f {
        "num" | "Numerator" => cell1(row(s.tf_data()?.0)),
        "den" | "Denominator" => cell1(row(s.tf_data()?.1)),
        "Ts" => Value::scalar(s.ts.max(0.0)),
        "InputName" | "OutputName" => {
            let names = if f == "InputName" { &s.input_names } else { &s.output_names };
            Value::Cell(Box::new(super::value::Cell {
                rows: names.len(),
                cols: usize::from(!names.is_empty()),
                items: names.iter().map(|n| Value::Str(n.clone())).collect(),
            }))
        }
        "Z" => cell1(ccol(s.zpk_data()?.0)),
        "P" => cell1(ccol(s.zpk_data()?.1)),
        "K" => Value::scalar(s.zpk_data()?.2),
        "A" | "a" => Value::Num(s.ss_data()?.0),
        "B" | "b" => Value::Num(s.ss_data()?.1),
        "C" | "c" => Value::Num(s.ss_data()?.2),
        "D" | "d" => Value::Num(s.ss_data()?.3),
        "InputDelay" | "IODelay" => Value::scalar(s.delay),
        "Variable" => Value::Str(s.var.to_string()),
        _ => return Err(format!("a system has no property '{f}'")),
    })
}

/// Operators with systems: G + H (parallel), G * H (series), G / H, k * G, G ^ n, -G.
pub fn sys_binary(op: &str, a: Value, b: Value) -> R<Value> {
    let ts_of = |v: &Value| if let Value::Sys(s) = v { s.ts } else { 0.0 };
    let ts = if matches!(a, Value::Sys(_)) { ts_of(&a) } else { ts_of(&b) };
    let as_sys = |v: &Value| -> R<Sys> {
        match v {
            Value::Sys(s) => Ok((**s).clone()),
            Value::Num(m) if m.len() == 1 => Ok(Sys::gain(m.data[0], ts)),
            other => Err(format!("can't combine a system with a {}", other.type_name())),
        }
    };
    let out = match op {
        "+" => Sys::add(&as_sys(&a)?, &as_sys(&b)?)?,
        "-" => Sys::add(&as_sys(&a)?, &as_sys(&b)?.neg()?)?,
        "*" | ".*" => Sys::mul(&as_sys(&a)?, &as_sys(&b)?)?,
        "/" | "./" => Sys::mul(&as_sys(&a)?, &as_sys(&b)?.inv()?)?,
        "\\" => Sys::mul(&as_sys(&a)?.inv()?, &as_sys(&b)?)?,
        "^" | ".^" => {
            let n = match &b {
                Value::Num(m) if m.len() == 1 && m.data[0].fract() == 0.0 => m.data[0] as i32,
                _ => return Err("G^n needs a whole number n".into()),
            };
            as_sys(&a)?.powi(n)?
        }
        "==" | "~=" => {
            let eq = a.to_string() == b.to_string();
            return Ok(Value::Num(Matrix::logical(1, 1, vec![if (op == "==") == eq { 1.0 } else { 0.0 }])));
        }
        _ => return Err(format!("operator {op} isn't defined for systems")),
    };
    Ok(sysv(out))
}

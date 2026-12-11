//! Compensators as control courses design them (phase lead and phase lag, by the Bode diagram or
//! by the root locus), each with the steps of its calculation; and joining systems by the names
//! of their signals.

use super::builtins::{arg_s, arg_str};
use super::builtins_ctrl::{need_sys, sysv};
use super::builtins_robot::crossing;
use super::complex::{C, c};
use super::interp::{Interp, R, num};
use super::linalg;
use super::value::{Fields, Matrix, Value};
use crate::control::{Sys, freq};

pub const NAMES: &[&str] = &["adelanto", "atraso", "adelanto_ldr", "atraso_ldr", "sumblk", "connect"];

fn n4(v: f64) -> String {
    super::display::scalar(v, false)
}

/// The frequency where the gain of `g` first falls through `level`.
fn gain_crossing(g: &Sys, level: f64) -> R<Option<f64>> {
    let mut last: Option<(f64, f64)> = None;
    for k in 0..=2400 {
        let w = 10f64.powf(-4.0 + 9.0 * k as f64 / 2400.0);
        let m = freq::eval(g, c(0.0, w))?.abs();
        if let Some((pw, pm)) = last
            && pm > level
            && m <= level
        {
            // Interpolate in logarithms: gains fall as straight lines there.
            let t = (pm.ln() - level.ln()) / (pm.ln() - m.ln());
            return Ok(Some(pw * (w / pw).powf(t)));
        }
        last = Some((w, m));
    }
    Ok(None)
}

fn lead_lag(k: f64, zero_t: f64, pole_t: f64) -> R<Sys> {
    // K·(zero_t·s + 1)/(pole_t·s + 1)
    Sys::tf(vec![k * zero_t, k], vec![pole_t, 1.0], 0.0)
}

fn info(pairs: &[(&str, f64)]) -> Value {
    let mut f = Fields::new();
    for (k, v) in pairs {
        f.insert((*k).to_string(), Value::scalar(*v));
    }
    Value::Struct(Box::new(f))
}

fn plant(args: &[Value], f: &str) -> R<Sys> {
    let g = need_sys(args, 0, f)?;
    if g.is_discrete() || !g.is_siso() {
        return Err(format!("{f}: needs a continuous system of one input and one output"));
    }
    g.delay_approximated()
}

/// Phase lead by the Bode diagram: the phase margin `mf` for the loop `k`·G.
fn lead_bode(it: &mut Interp, g: &Sys, mf: f64, k: f64, say: bool) -> R<Vec<Value>> {
    let f = "adelanto";
    let loop0 = Sys::mul(&Sys::gain(k, 0.0), g)?;
    let m0 = freq::margin(&loop0)?;
    if !m0.pm.is_finite() || !m0.wcp.is_finite() {
        return Err(format!("{f}: the loop never crosses 0 dB, so it has no phase margin to raise; give a gain, as in adelanto(G, MF, K)"));
    }
    if m0.pm >= mf {
        return Err(format!("{f}: the loop already has a phase margin of {} degrees", n4(m0.pm)));
    }
    let mut best: Option<(Sys, f64, f64, f64, f64, f64, f64)> = None;
    for extra in [5.0, 8.0, 12.0, 16.0, 20.0, 25.0, 30.0] {
        let phi = mf - m0.pm + extra;
        if phi > 65.0 {
            break;
        }
        let alpha = (1.0 - phi.to_radians().sin()) / (1.0 + phi.to_radians().sin());
        let Some(wm) = gain_crossing(&loop0, alpha.sqrt())? else { break };
        let t = 1.0 / (wm * alpha.sqrt());
        let comp = lead_lag(k, t, alpha * t)?;
        let got = freq::margin(&Sys::mul(&comp, g)?)?;
        let better = best.as_ref().is_none_or(|b| got.pm > b.6);
        if better {
            best = Some((comp, extra, phi, alpha, wm, t, got.pm));
        }
        if got.pm >= mf - 0.5 {
            break;
        }
    }
    let Some((comp, extra, phi, alpha, wm, t, pm)) = best else {
        return Err(format!(
            "{f}: one lead network would have to add more than 65 degrees ({} are missing); lower the gain, use two networks in series, or a lag network with atraso(G, MF)",
            n4(mf - m0.pm)
        ));
    };
    if say {
        it.out.push_str(&format!(
            "Red de adelanto de fase (método de Bode)\n\
             \x20 1. Sin compensar: margen de fase {} grados, cruce en {} rad/s\n\
             \x20 2. Fase que añade la red: {} - {} + {} de holgura = {} grados\n\
             \x20 3. alfa = (1 - sen(fi))/(1 + sen(fi)) = {}\n\
             \x20 4. Nuevo cruce, donde |K*G| = raiz(alfa) ({} dB): wm = {} rad/s\n\
             \x20 5. T = 1/(wm*raiz(alfa)) = {} s  ->  cero en s = {}, polo en s = {}\n\
             \x20 6. C(s) = K*(T*s + 1)/(alfa*T*s + 1), con K = {}\n\
             \x20 7. Compensado: margen de fase {} grados\n",
            n4(m0.pm),
            n4(m0.wcp),
            n4(mf),
            n4(m0.pm),
            n4(extra),
            n4(phi),
            n4(alpha),
            n4(20.0 * alpha.sqrt().log10()),
            n4(wm),
            n4(t),
            n4(-1.0 / t),
            n4(-1.0 / (alpha * t)),
            n4(k),
            n4(pm)
        ));
        if pm < mf - 0.5 {
            it.out.push_str("     (no llega al margen pedido: prueba con menos ganancia o con dos redes)\n");
        }
    }
    Ok(vec![sysv(comp), info(&[("alfa", alpha), ("T", t), ("wm", wm), ("fase", phi), ("MF", pm), ("cero", -1.0 / t), ("polo", -1.0 / (alpha * t))])])
}

/// Phase lag by the Bode diagram: the phase margin `mf` for the loop `k`·G.
fn lag_bode(it: &mut Interp, g: &Sys, mf: f64, k: f64, say: bool) -> R<Vec<Value>> {
    let f = "atraso";
    let loop0 = Sys::mul(&Sys::gain(k, 0.0), g)?;
    let m0 = freq::margin(&loop0)?;
    let mut last = None;
    for extra in [6.0, 9.0, 12.0, 15.0] {
        let target = -180.0 + mf + extra;
        let Some((wc, gain)) = crossing(&loop0, target)? else {
            return Err(format!("{f}: the phase of the loop never reaches {} degrees: a lag network can't give that margin", n4(target)));
        };
        if gain <= 1.0 {
            return Err(format!("{f}: at {} rad/s the gain is already below 1: the loop has the margin without a network", n4(wc)));
        }
        let t = 10.0 / wc;
        let comp = lead_lag(k, t, gain * t)?;
        let got = freq::margin(&Sys::mul(&comp, g)?)?;
        last = Some((comp, extra, target, wc, gain, t, got.pm));
        if got.pm >= mf - 0.5 {
            break;
        }
    }
    let (comp, extra, target, wc, beta, t, pm) = last.ok_or("atraso: no network found")?;
    if say {
        it.out.push_str(&format!(
            "Red de atraso de fase (método de Bode)\n\
             \x20 1. Sin compensar: margen de fase {} grados, cruce en {} rad/s\n\
             \x20 2. Fase buscada en el nuevo cruce: -180 + {} + {} de holgura = {} grados\n\
             \x20 3. Esa fase se da en wc = {} rad/s, donde |K*G| = {} ({} dB)\n\
             \x20 4. beta = {} (lo que hay que atenuar)\n\
             \x20 5. Cero una década por debajo: 1/T = wc/10  ->  T = {} s\n\
             \x20    cero en s = {}, polo en s = {}\n\
             \x20 6. C(s) = K*(T*s + 1)/(beta*T*s + 1), con K = {}\n\
             \x20 7. Compensado: margen de fase {} grados\n",
            n4(m0.pm),
            n4(m0.wcp),
            n4(mf),
            n4(extra),
            n4(target),
            n4(wc),
            n4(beta),
            n4(20.0 * beta.log10()),
            n4(beta),
            n4(t),
            n4(-1.0 / t),
            n4(-1.0 / (beta * t)),
            n4(k),
            n4(pm)
        ));
    }
    Ok(vec![sysv(comp), info(&[("beta", beta), ("T", t), ("wc", wc), ("MF", pm), ("cero", -1.0 / t), ("polo", -1.0 / (beta * t))])])
}

/// The closed-loop pole asked for: a complex number, or a damping ratio and a natural frequency.
fn wanted_pole(args: &[Value], f: &str) -> R<(C, usize)> {
    match args.get(1) {
        Some(Value::Cplx(m)) if !m.is_empty() => Ok((c(m.get(0, 0).re, m.get(0, 0).im.abs()), 2)),
        Some(_) if args.len() >= 3 && !matches!(args[2], Value::Str(_)) => {
            let (zeta, wn) = (arg_s(args, 1, f)?, arg_s(args, 2, f)?);
            if !(0.0..1.0).contains(&zeta) || wn <= 0.0 {
                return Err(format!("{f}: give a damping ratio between 0 and 1 and a positive natural frequency"));
            }
            Ok((c(-zeta * wn, wn * (1.0 - zeta * zeta).sqrt()), 3))
        }
        _ => Err(format!(
            "{f}: give the closed-loop pole wanted, as in {f}(G, -2+2i), or the damping ratio and the natural frequency, as in {f}(G, 0.5, 4)"
        )),
    }
}

fn lead_locus(it: &mut Interp, g: &Sys, sd: C, say: bool) -> R<Vec<Value>> {
    let f = "adelanto_ldr";
    if sd.re >= 0.0 || sd.im <= 0.0 {
        return Err(format!("{f}: the pole wanted must be complex and in the left half-plane"));
    }
    let at = freq::eval(g, sd)?;
    let angle = at.im.atan2(at.re).to_degrees();
    // What is missing for the angles to add up to an odd multiple of 180°.
    let lack = (-180.0 - angle).rem_euclid(360.0);
    let lack = if lack > 180.0 { lack - 360.0 } else { lack };
    if lack <= 0.5 {
        return Err(format!(
            "{f}: at that point the angle of G is {} degrees: no lead is needed (a gain or a lag network places the pole)",
            n4(angle)
        ));
    }
    if lack > 75.0 {
        return Err(format!("{f}: the network would have to add {} degrees, too many for one; use two in series", n4(lack)));
    }
    // The bisector method: bisect the angle between the horizontal to the left and the line to
    // the origin, and open half the lack to each side.
    let to_origin = (-sd.im).atan2(-sd.re);
    let left = std::f64::consts::PI;
    let bisector = 0.5 * (left + if to_origin < 0.0 { to_origin + 2.0 * std::f64::consts::PI } else { to_origin });
    let hit = |dir: f64| sd.re - sd.im * dir.cos() / dir.sin();
    let half = 0.5 * lack.to_radians();
    let (x1, x2) = (hit(bisector + half), hit(bisector - half));
    let (zero, pole) = (x1.max(x2), x1.min(x2));
    if zero >= 0.0 {
        return Err(format!("{f}: the zero would fall in the right half-plane; choose a pole further to the left"));
    }
    let unit = Sys::tf(vec![1.0, -zero], vec![1.0, -pole], 0.0)?;
    let kc = 1.0 / freq::eval(&Sys::mul(&unit, g)?, sd)?.abs();
    let comp = Sys::tf(vec![kc, -kc * zero], vec![1.0, -pole], 0.0)?;
    let closed = Sys::feedback(&Sys::mul(&comp, g)?, &Sys::gain(1.0, 0.0), -1.0)?.poles()?;
    let near = closed.iter().map(|p| (*p - sd).abs()).fold(f64::INFINITY, f64::min);
    if say {
        it.out.push_str(&format!(
            "Red de adelanto de fase (lugar de las raíces, método de la bisectriz)\n\
             \x20 1. Polo deseado: sd = {} + {}i\n\
             \x20 2. Ángulo de G(sd) = {} grados  ->  faltan {} grados para -180\n\
             \x20 3. Bisectriz del ángulo entre la horizontal y la recta al origen; se abre {} grados a cada lado\n\
             \x20 4. Cero en s = {}, polo en s = {}\n\
             \x20 5. Condición de módulo: Kc = 1/|(sd - cero)/(sd - polo)*G(sd)| = {}\n\
             \x20 6. C(s) = Kc*(s - cero)/(s - polo)\n\
             \x20 7. Polos del lazo cerrado: el más cercano a sd queda a {}\n",
            n4(sd.re),
            n4(sd.im),
            n4(angle),
            n4(lack),
            n4(0.5 * lack),
            n4(zero),
            n4(pole),
            n4(kc),
            n4(near)
        ));
    }
    Ok(vec![sysv(comp), info(&[("Kc", kc), ("cero", zero), ("polo", pole), ("fase", lack)])])
}

fn lag_locus(it: &mut Interp, g: &Sys, sd: C, beta: f64, say: bool) -> R<Vec<Value>> {
    let f = "atraso_ldr";
    if sd.re >= 0.0 || beta <= 1.0 {
        return Err(format!("{f}: the pole must be in the left half-plane and the factor greater than 1"));
    }
    // A zero and a pole close to the origin, a factor beta apart: they raise the gain at low
    // frequency by beta and barely move the locus near sd.
    let zero = -sd.re.abs() / 10.0;
    let pole = zero / beta;
    let unit = Sys::tf(vec![1.0, -zero], vec![1.0, -pole], 0.0)?;
    let at = freq::eval(&unit, sd)?;
    let shift = at.im.atan2(at.re).to_degrees();
    let kc = 1.0 / freq::eval(&Sys::mul(&unit, g)?, sd)?.abs();
    let comp = Sys::tf(vec![kc, -kc * zero], vec![1.0, -pole], 0.0)?;
    let closed = Sys::feedback(&Sys::mul(&comp, g)?, &Sys::gain(1.0, 0.0), -1.0)?.poles()?;
    let near = closed.iter().map(|p| (*p - sd).abs()).fold(f64::INFINITY, f64::min);
    if say {
        it.out.push_str(&format!(
            "Red de atraso de fase (lugar de las raíces)\n\
             \x20 1. Polo dominante que se quiere conservar: sd = {} + {}i\n\
             \x20 2. Cero cerca del origen, a la décima parte de la parte real: s = {}\n\
             \x20 3. Polo beta = {} veces más cerca del origen: s = {}\n\
             \x20 4. La red gira el ángulo en sd solo {} grados\n\
             \x20 5. Condición de módulo: Kc = {}\n\
             \x20 6. C(s) = Kc*(s - cero)/(s - polo): la ganancia a baja frecuencia sube {} veces\n\
             \x20 7. Polos del lazo cerrado: el más cercano a sd queda a {}\n",
            n4(sd.re),
            n4(sd.im),
            n4(zero),
            n4(beta),
            n4(pole),
            n4(shift),
            n4(kc),
            n4(kc * beta),
            n4(near)
        ));
    }
    Ok(vec![sysv(comp), info(&[("Kc", kc), ("cero", zero), ("polo", pole), ("beta", beta)])])
}

// ----- joining systems by the names of their signals -----

/// A block for `connect`: its state-space matrices and the names of its inputs and outputs.
struct Block {
    a: Matrix,
    b: Matrix,
    c: Matrix,
    d: Matrix,
    ins: Vec<String>,
    outs: Vec<String>,
}

fn names_of(v: &Value) -> Vec<String> {
    match v {
        Value::Cell(cl) => cl.items.iter().map(ToString::to_string).collect(),
        other => vec![other.to_string()],
    }
}

/// `e = r - y`: one output that adds and subtracts inputs.
fn sum_block(text: &str) -> R<Value> {
    let (out, rhs) = text.split_once('=').ok_or("sumblk: write it as 'e = r - y'")?;
    let mut ins = Vec::new();
    let mut signs = Vec::new();
    let mut sign = 1.0;
    let mut word = String::new();
    for ch in rhs.chars().chain(std::iter::once('+')) {
        if ch == '+' || ch == '-' {
            if !word.trim().is_empty() {
                ins.push(word.trim().to_string());
                signs.push(sign);
            }
            word.clear();
            sign = if ch == '-' { -1.0 } else { 1.0 };
        } else {
            word.push(ch);
        }
    }
    if ins.is_empty() || out.trim().is_empty() {
        return Err("sumblk: write it as 'e = r - y'".into());
    }
    let mut f = Fields::new();
    f.insert("class__".into(), Value::Str("sumblk".into()));
    f.insert("OutputName".into(), Value::Str(out.trim().to_string()));
    f.insert(
        "InputName".into(),
        Value::Cell(Box::new(super::value::Cell { rows: ins.len(), cols: 1, items: ins.into_iter().map(Value::Str).collect() })),
    );
    f.insert("signs".into(), Value::Num(Matrix::row(signs)));
    Ok(Value::Struct(Box::new(f)))
}

fn block_of(v: &Value, k: usize) -> R<Option<(Block, f64)>> {
    match v {
        Value::Sys(s) => {
            let s = s.delay_approximated()?;
            let (ny, nu) = s.io_size();
            if s.input_names.len() != nu || s.output_names.len() != ny {
                return Err(format!(
                    "connect: system {} has no names for its signals: set them first, as in G.InputName = 'u'; G.OutputName = 'y'",
                    k + 1
                ));
            }
            let (a, b, cm, d) = s.ss_data()?;
            Ok(Some((Block { a, b, c: cm, d, ins: s.input_names.clone(), outs: s.output_names.clone() }, s.ts)))
        }
        Value::Struct(f) if matches!(f.get("class__"), Some(Value::Str(cl)) if cl == "sumblk") => {
            let signs = num(f.get("signs").cloned().ok_or("connect: bad sum block")?)?;
            let ins = names_of(f.get("InputName").ok_or("connect: bad sum block")?);
            let outs = names_of(f.get("OutputName").ok_or("connect: bad sum block")?);
            let n = ins.len();
            let mut d = Matrix::filled(1, n, 0.0);
            d.data = signs.data;
            Ok(Some((Block { a: Matrix::filled(0, 0, 0.0), b: Matrix::filled(0, n, 0.0), c: Matrix::filled(1, 0, 0.0), d, ins, outs }, f64::NAN)))
        }
        _ => Ok(None),
    }
}

fn connect(args: &[Value]) -> R<Vec<Value>> {
    let mut blocks = Vec::new();
    let mut ts: Option<f64> = None;
    let mut rest = Vec::new();
    for (k, v) in args.iter().enumerate() {
        match block_of(v, k)? {
            Some((b, t)) => {
                if !t.is_nan() {
                    if ts.is_some_and(|x| x != t) {
                        return Err("connect: the systems have different sample times".into());
                    }
                    ts = Some(t);
                }
                blocks.push(b);
            }
            None => rest.push(v),
        }
    }
    let [ext_in, ext_out] = rest.as_slice() else {
        return Err("connect: after the systems, give the names of the inputs and of the outputs, as in connect(G, C, S, 'r', 'y')".into());
    };
    let (ext_in, ext_out) = (names_of(ext_in), names_of(ext_out));
    let nx: usize = blocks.iter().map(|b| b.a.rows).sum();
    let nu: usize = blocks.iter().map(|b| b.ins.len()).sum();
    let ny: usize = blocks.iter().map(|b| b.outs.len()).sum();
    // Every block side by side: x' = A x + B u, y = C x + D u.
    let (mut a, mut b, mut cm, mut d) =
        (Matrix::filled(nx, nx, 0.0), Matrix::filled(nx, nu, 0.0), Matrix::filled(ny, nx, 0.0), Matrix::filled(ny, nu, 0.0));
    let (mut in_names, mut out_names) = (Vec::new(), Vec::new());
    let (mut x0, mut u0, mut y0) = (0, 0, 0);
    for blk in &blocks {
        let (n, m, p) = (blk.a.rows, blk.ins.len(), blk.outs.len());
        for i in 0..n {
            for j in 0..n {
                a.set(x0 + i, x0 + j, blk.a.get(i, j));
            }
            for j in 0..m {
                b.set(x0 + i, u0 + j, blk.b.get(i, j));
            }
        }
        for i in 0..p {
            for j in 0..n {
                cm.set(y0 + i, x0 + j, blk.c.get(i, j));
            }
            for j in 0..m {
                d.set(y0 + i, u0 + j, blk.d.get(i, j));
            }
        }
        in_names.extend(blk.ins.iter().cloned());
        out_names.extend(blk.outs.iter().cloned());
        (x0, u0, y0) = (x0 + n, u0 + m, y0 + p);
    }
    // Each block input takes an outside input or the block output of its name: u = K y + E r.
    let mut k = Matrix::filled(nu, ny, 0.0);
    let mut e = Matrix::filled(nu, ext_in.len(), 0.0);
    for (i, name) in in_names.iter().enumerate() {
        if let Some(j) = ext_in.iter().position(|n| n == name) {
            e.set(i, j, 1.0);
        } else if let Some(j) = out_names.iter().position(|n| n == name) {
            k.set(i, j, 1.0);
        } else {
            return Err(format!("connect: the signal '{name}' comes from nowhere: no system gives it and it is not one of the inputs"));
        }
    }
    for name in &ext_in {
        if !in_names.contains(name) {
            return Err(format!("connect: no system takes the input '{name}'"));
        }
    }
    let mut pick = Matrix::filled(ext_out.len(), ny, 0.0);
    for (i, name) in ext_out.iter().enumerate() {
        let j = out_names.iter().position(|n| n == name).ok_or(format!("connect: no system gives the output '{name}'"))?;
        pick.set(i, j, 1.0);
    }
    // y = M (C x + D E r) with M = (I − D K)⁻¹.
    let mut idk = linalg::mul(&d, &k)?;
    for v in &mut idk.data {
        *v = -*v;
    }
    for i in 0..ny {
        idk.set(i, i, idk.get(i, i) + 1.0);
    }
    let m = linalg::inverse(&idk)
        .map_err(|_| "connect: the connection has an algebraic loop (signals that depend on themselves with no dynamics between)")?;
    let mc = linalg::mul(&m, &cm)?;
    let mde = linalg::mul(&linalg::mul(&m, &d)?, &e)?;
    let a_cl = linalg::add(&a, &linalg::mul(&linalg::mul(&b, &k)?, &mc)?, 1.0);
    let b_cl = linalg::mul(&b, &linalg::add(&linalg::mul(&k, &mde)?, &e, 1.0))?;
    let c_cl = linalg::mul(&pick, &mc)?;
    let d_cl = linalg::mul(&pick, &mde)?;
    let mut out = Sys::ss(a_cl, b_cl, c_cl, d_cl, ts.unwrap_or(0.0))?;
    out.input_names = ext_in;
    out.output_names = ext_out;
    Ok(vec![sysv(out)])
}

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    NAMES.contains(&name).then(|| inner(it, name, args, nout))
}

fn inner(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    let say = nout <= 1;
    match name {
        "adelanto" | "atraso" => {
            let g = plant(args, f)?;
            if args.len() < 2 {
                return Err(format!(
                    "{f}: give the phase margin wanted in degrees, as in {f}(G, 50), and a gain if the error asks for one: {f}(G, 50, K)"
                ));
            }
            let mf = arg_s(args, 1, f)?;
            let k = if args.len() > 2 { arg_s(args, 2, f)? } else { 1.0 };
            if !(5.0..=85.0).contains(&mf) || k <= 0.0 {
                return Err(format!("{f}: the phase margin goes between 5 and 85 degrees, and the gain is positive"));
            }
            if name == "adelanto" { lead_bode(it, &g, mf, k, say) } else { lag_bode(it, &g, mf, k, say) }
        }
        "adelanto_ldr" => {
            let g = plant(args, f)?;
            let (sd, _) = wanted_pole(args, f)?;
            lead_locus(it, &g, sd, say)
        }
        "atraso_ldr" => {
            let g = plant(args, f)?;
            let (sd, used) = wanted_pole(args, f)?;
            let beta = if args.len() > used { arg_s(args, used, f)? } else { 10.0 };
            lag_locus(it, &g, sd, beta, say)
        }
        "sumblk" => Ok(vec![sum_block(&arg_str(args, 0).ok_or("sumblk: write it as sumblk('e = r - y')")?)?]),
        "connect" => connect(args),
        _ => Err(format!("'{name}' is not defined")),
    }
}

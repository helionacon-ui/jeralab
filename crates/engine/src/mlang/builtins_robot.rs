//! Robot kinematics as textbooks teach it (rotations, homogeneous transforms, Denavit-Hartenberg
//! links, serial arms, trajectories), plots in three dimensions, automatic PID tuning, and
//! running block models from a script.

use super::builtins::{arg_m, arg_s, arg_str, m1, nm};
use super::builtins_ctrl::{need_sys, new_figure, sysv};
use super::complex::{C, c, polyval_c};
use super::interp::{Axes, Interp, R, Series, num};
use super::linalg;
use super::value::{Cell, Fields, Matrix, Value};
use crate::control::{Sys, freq};
use crate::diagram::Diagram;

pub const NAMES: &[&str] = &[
    "rotx",
    "roty",
    "rotz",
    "trotx",
    "troty",
    "trotz",
    "transl",
    "rpy2tr",
    "rpy2r",
    "tr2rpy",
    "eul2tr",
    "eul2r",
    "tr2eul",
    "t2r",
    "r2t",
    "trplot",
    "tranimate",
    "Link",
    "Revolute",
    "Prismatic",
    "SerialLink",
    "mdl_puma560",
    "mdl_irb140",
    "mdl_planar2",
    "jtraj",
    "ctraj",
    "tpoly",
    "lspb",
    "mstraj",
    "trvec2tform",
    "tform2trvec",
    "eul2rotm",
    "rotm2eul",
    "eul2tform",
    "tform2eul",
    "tform2rotm",
    "rotm2tform",
    "loadrobot",
    "rigidBodyTree",
    "rigidBody",
    "rigidBodyJoint",
    "inverseKinematics",
    "plot3",
    "mesh",
    "surf",
    "surfc",
    "meshc",
    "waterfall",
    "compass",
    "freqs",
    "pidtune",
    "pidTuner",
    "sim",
    "open_system",
    "load_system",
    "set_param",
    "get_param",
    "simulink",
    "linmod",
    "linearize",
];

const PI: f64 = std::f64::consts::PI;

// ----- small matrix helpers -----

fn mat(rows: &[&[f64]]) -> Matrix {
    let mut m = Matrix::filled(rows.len(), rows.first().map_or(0, |r| r.len()), 0.0);
    for (i, r) in rows.iter().enumerate() {
        for (j, v) in r.iter().enumerate() {
            m.set(i, j, if v.abs() < 1e-15 { 0.0 } else { *v });
        }
    }
    m
}

fn rot(axis: char, a: f64) -> Matrix {
    let (s, c) = a.sin_cos();
    match axis {
        'x' => mat(&[&[1.0, 0.0, 0.0], &[0.0, c, -s], &[0.0, s, c]]),
        'y' => mat(&[&[c, 0.0, s], &[0.0, 1.0, 0.0], &[-s, 0.0, c]]),
        _ => mat(&[&[c, -s, 0.0], &[s, c, 0.0], &[0.0, 0.0, 1.0]]),
    }
}

fn homogeneous(r: &Matrix, p: [f64; 3]) -> Matrix {
    let mut t = Matrix::identity(4);
    for (i, pi) in p.iter().enumerate() {
        for j in 0..3 {
            t.set(i, j, r.get(i, j));
        }
        t.set(i, 3, *pi);
    }
    t
}

fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    let mut m = Matrix::filled(a.rows, b.cols, 0.0);
    for i in 0..a.rows {
        for j in 0..b.cols {
            let v: f64 = (0..a.cols).map(|k| a.get(i, k) * b.get(k, j)).sum();
            m.set(i, j, if v.abs() < 1e-15 { 0.0 } else { v });
        }
    }
    m
}

/// The angle of an argument, in radians: `'deg'` after it means it came in degrees.
fn angle(args: &[Value], k: usize, f: &str) -> R<f64> {
    let a = arg_s(args, k, f)?;
    Ok(if in_degrees(args) { a.to_radians() } else { a })
}

fn in_degrees(args: &[Value]) -> bool {
    args.iter().any(|a| matches!(a, Value::Str(s) if s == "deg"))
}

/// Three numbers given as three arguments or as one vector.
fn triple(args: &[Value], f: &str) -> R<[f64; 3]> {
    let first = arg_m(args, 0, f)?;
    if first.len() >= 3 {
        return Ok([first.data[0], first.data[1], first.data[2]]);
    }
    Ok([arg_s(args, 0, f)?, arg_s(args, 1, f)?, arg_s(args, 2, f)?])
}

fn need_transform(args: &[Value], k: usize, f: &str) -> R<Matrix> {
    let m = arg_m(args, k, f)?;
    if (m.rows == 4 && m.cols == 4) || (m.rows == 3 && m.cols == 3) { Ok(m) } else { Err(format!("{f}: expected a 3x3 rotation or a 4x4 transform")) }
}

fn rpy_matrix(a: [f64; 3]) -> Matrix {
    // Roll about x, pitch about y, yaw about z: R = Rz(yaw)·Ry(pitch)·Rx(roll).
    mul(&mul(&rot('z', a[2]), &rot('y', a[1])), &rot('x', a[0]))
}

fn rpy_of(r: &Matrix) -> [f64; 3] {
    let pitch = (-r.get(2, 0)).atan2(r.get(0, 0).hypot(r.get(1, 0)));
    [r.get(2, 1).atan2(r.get(2, 2)), pitch, r.get(1, 0).atan2(r.get(0, 0))]
}

fn euler_matrix(a: [f64; 3]) -> Matrix {
    mul(&mul(&rot('z', a[0]), &rot('y', a[1])), &rot('z', a[2]))
}

fn euler_of(r: &Matrix) -> [f64; 3] {
    let phi = if r.get(0, 2).abs() < 1e-12 && r.get(1, 2).abs() < 1e-12 { 0.0 } else { r.get(1, 2).atan2(r.get(0, 2)) };
    let (sp, cp) = phi.sin_cos();
    let theta = (cp * r.get(0, 2) + sp * r.get(1, 2)).atan2(r.get(2, 2));
    let psi = (-sp * r.get(0, 0) + cp * r.get(1, 0)).atan2(-sp * r.get(0, 1) + cp * r.get(1, 1));
    [phi, theta, psi]
}

fn row3(a: [f64; 3], degrees: bool) -> Value {
    Value::Num(Matrix::row(a.iter().map(|v| if degrees { v.to_degrees() } else { *v }).collect()))
}

// ----- quaternions, for interpolating rotations -----

fn quat_of(r: &Matrix) -> [f64; 4] {
    let tr = r.get(0, 0) + r.get(1, 1) + r.get(2, 2);
    let mut q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [0.25 * s, (r.get(2, 1) - r.get(1, 2)) / s, (r.get(0, 2) - r.get(2, 0)) / s, (r.get(1, 0) - r.get(0, 1)) / s]
    } else if r.get(0, 0) > r.get(1, 1) && r.get(0, 0) > r.get(2, 2) {
        let s = (1.0 + r.get(0, 0) - r.get(1, 1) - r.get(2, 2)).sqrt() * 2.0;
        [(r.get(2, 1) - r.get(1, 2)) / s, 0.25 * s, (r.get(0, 1) + r.get(1, 0)) / s, (r.get(0, 2) + r.get(2, 0)) / s]
    } else if r.get(1, 1) > r.get(2, 2) {
        let s = (1.0 + r.get(1, 1) - r.get(0, 0) - r.get(2, 2)).sqrt() * 2.0;
        [(r.get(0, 2) - r.get(2, 0)) / s, (r.get(0, 1) + r.get(1, 0)) / s, 0.25 * s, (r.get(1, 2) + r.get(2, 1)) / s]
    } else {
        let s = (1.0 + r.get(2, 2) - r.get(0, 0) - r.get(1, 1)).sqrt() * 2.0;
        [(r.get(1, 0) - r.get(0, 1)) / s, (r.get(0, 2) + r.get(2, 0)) / s, (r.get(1, 2) + r.get(2, 1)) / s, 0.25 * s]
    };
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    for v in &mut q {
        *v /= n;
    }
    q
}

fn quat_matrix(q: [f64; 4]) -> Matrix {
    let [w, x, y, z] = q;
    mat(&[
        &[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        &[2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
        &[2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
    ])
}

fn slerp(a: [f64; 4], mut b: [f64; 4], s: f64) -> [f64; 4] {
    let mut dot: f64 = a.iter().zip(&b).map(|(u, v)| u * v).sum();
    if dot < 0.0 {
        dot = -dot;
        for v in &mut b {
            *v = -*v;
        }
    }
    let theta = dot.clamp(-1.0, 1.0).acos();
    let (wa, wb) = if theta < 1e-9 { (1.0 - s, s) } else { (((1.0 - s) * theta).sin() / theta.sin(), (s * theta).sin() / theta.sin()) };
    [wa * a[0] + wb * b[0], wa * a[1] + wb * b[1], wa * a[2] + wb * b[2], wa * a[3] + wb * b[3]]
}

// ----- trajectories -----

/// The quintic that goes from 0 to 1 with zero speed and acceleration at both ends.
fn quintic(tau: f64) -> (f64, f64, f64) {
    let (t2, t3) = (tau * tau, tau * tau * tau);
    (10.0 * t3 - 15.0 * t3 * tau + 6.0 * t3 * t2, 30.0 * t2 - 60.0 * t3 + 30.0 * t2 * t2, 60.0 * tau - 180.0 * t2 + 120.0 * t3)
}

/// A trapezoidal speed profile from 0 to 1 in n samples: position at each.
fn trapezoid(n: usize) -> Vec<f64> {
    if n < 2 {
        return vec![1.0; n];
    }
    let tf = (n - 1) as f64;
    let v = 1.5 / tf;
    let tb = (v * tf - 1.0) / v;
    let a = v / tb;
    (0..n)
        .map(|k| {
            let t = k as f64;
            if t <= tb {
                0.5 * a * t * t
            } else if t <= tf - tb {
                0.5 * (1.0 - v * tf) + v * t
            } else {
                1.0 - 0.5 * a * tf * tf + a * tf * t - 0.5 * a * t * t
            }
        })
        .collect()
}

// ----- links and arms -----

/// One joint by its Denavit-Hartenberg row: θ, d, a, α; prismatic or revolute; joint offset.
#[derive(Clone, Copy, Debug)]
struct Joint {
    theta: f64,
    d: f64,
    a: f64,
    alpha: f64,
    prismatic: bool,
    offset: f64,
}

impl Joint {
    fn value(self) -> Value {
        let mut f = Fields::new();
        f.insert("class__".into(), Value::Str("Link".into()));
        for (k, v) in [
            ("theta", self.theta),
            ("d", self.d),
            ("a", self.a),
            ("alpha", self.alpha),
            ("sigma", f64::from(self.prismatic)),
            ("offset", self.offset),
        ] {
            f.insert(k.into(), Value::scalar(v));
        }
        Value::Struct(Box::new(f))
    }

    fn from(v: &Value) -> R<Joint> {
        let Value::Struct(f) = v else { return Err("SerialLink: expected links made with Link, Revolute or Prismatic".into()) };
        let g = |k: &str| -> R<f64> {
            num(f.get(k).cloned().ok_or("that is not a link")?)?.data.first().copied().ok_or_else(|| "that is not a link".to_string())
        };
        Ok(Joint { theta: g("theta")?, d: g("d")?, a: g("a")?, alpha: g("alpha")?, prismatic: g("sigma")? != 0.0, offset: g("offset")? })
    }

    /// The transform of this link at joint value q.
    fn transform(self, q: f64) -> Matrix {
        let q = q + self.offset;
        let (theta, d) = if self.prismatic { (self.theta, q) } else { (q, self.d) };
        let (st, ct) = theta.sin_cos();
        let (sa, ca) = self.alpha.sin_cos();
        mat(&[&[ct, -st * ca, st * sa, self.a * ct], &[st, ct * ca, -ct * sa, self.a * st], &[0.0, sa, ca, d], &[0.0, 0.0, 0.0, 1.0]])
    }
}

fn arm_value(name: &str, joints: &[Joint]) -> Value {
    let mut f = Fields::new();
    f.insert("class__".into(), Value::Str("SerialLink".into()));
    f.insert("name".into(), Value::Str(name.into()));
    f.insert("n".into(), Value::scalar(joints.len() as f64));
    let mut dh = Matrix::filled(joints.len(), 6, 0.0);
    for (i, j) in joints.iter().enumerate() {
        for (k, v) in [j.theta, j.d, j.a, j.alpha, f64::from(j.prismatic), j.offset].into_iter().enumerate() {
            dh.set(i, k, v);
        }
    }
    f.insert("dh".into(), Value::Num(dh));
    f.insert("links".into(), Value::Cell(Box::new(Cell { rows: 1, cols: joints.len(), items: joints.iter().map(|j| j.value()).collect() })));
    Value::Struct(Box::new(f))
}

fn arm_of(v: &Value) -> R<Vec<Joint>> {
    let Value::Struct(f) = v else { return Err("expected a robot made with SerialLink".into()) };
    let dh = num(f.get("dh").cloned().ok_or("expected a robot made with SerialLink")?)?;
    Ok((0..dh.rows)
        .map(|i| Joint {
            theta: dh.get(i, 0),
            d: dh.get(i, 1),
            a: dh.get(i, 2),
            alpha: dh.get(i, 3),
            prismatic: dh.get(i, 4) != 0.0,
            offset: dh.get(i, 5),
        })
        .collect())
}

/// The frames of the base and of every link at q.
fn frames(arm: &[Joint], q: &[f64]) -> Vec<Matrix> {
    let mut t = Matrix::identity(4);
    let mut out = vec![t.clone()];
    for (j, qi) in arm.iter().zip(q) {
        t = mul(&t, &j.transform(*qi));
        out.push(t.clone());
    }
    out
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn column(t: &Matrix, j: usize) -> [f64; 3] {
    [t.get(0, j), t.get(1, j), t.get(2, j)]
}

/// The geometric Jacobian in the base frame: rows vx, vy, vz, ωx, ωy, ωz.
fn jacobian(arm: &[Joint], q: &[f64]) -> Matrix {
    let fr = frames(arm, q);
    let end = column(&fr[arm.len()], 3);
    let mut j = Matrix::filled(6, arm.len(), 0.0);
    for (i, joint) in arm.iter().enumerate() {
        let (z, o) = (column(&fr[i], 2), column(&fr[i], 3));
        let (lin, ang) = if joint.prismatic { (z, [0.0; 3]) } else { (cross(z, [end[0] - o[0], end[1] - o[1], end[2] - o[2]]), z) };
        for k in 0..3 {
            j.set(k, i, if lin[k].abs() < 1e-15 { 0.0 } else { lin[k] });
            j.set(k + 3, i, ang[k]);
        }
    }
    j
}

/// Joint values that take the tool to `target`, by damped least squares from `q0`. `mask` picks
/// which of x, y, z and the three rotations count.
fn inverse(arm: &[Joint], target: &Matrix, q0: &[f64], mask: &[f64]) -> R<Vec<f64>> {
    let rows: Vec<usize> = (0..6).filter(|k| mask.get(*k).copied().unwrap_or(1.0) != 0.0).collect();
    if rows.len() > arm.len() {
        return Err(format!("ikine: the arm has {} joints: give a 'mask' with {} ones or fewer, as in 'mask', [1 1 0 0 0 0]", arm.len(), arm.len()));
    }
    let mut q = q0.to_vec();
    let mut lambda = 1e-3;
    let error = |q: &[f64]| -> Vec<f64> {
        let t = frames(arm, q).pop().unwrap_or_else(|| Matrix::identity(4));
        let mut e = [0.0; 6];
        for (k, ek) in e.iter_mut().enumerate().take(3) {
            *ek = target.get(k, 3) - t.get(k, 3);
        }
        // Half the sum of the cross products of matching axes: zero when the rotations agree.
        for axis in 0..3 {
            let w = cross(column(&t, axis), column(target, axis));
            for k in 0..3 {
                e[k + 3] += 0.5 * w[k];
            }
        }
        rows.iter().map(|k| e[*k]).collect()
    };
    let size = |e: &[f64]| e.iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut e = error(&q);
    for _ in 0..2000 {
        if size(&e) < 1e-10 {
            return Ok(q.iter().map(|v| if v.abs() < 1e-9 { 0.0 } else { *v }).collect());
        }
        let full = jacobian(arm, &q);
        let mut j = Matrix::filled(rows.len(), arm.len(), 0.0);
        for (r, k) in rows.iter().enumerate() {
            for col in 0..arm.len() {
                j.set(r, col, full.get(*k, col));
            }
        }
        let jt = j.transpose();
        let mut jjt = linalg::mul(&j, &jt)?;
        for k in 0..rows.len() {
            jjt.set(k, k, jjt.get(k, k) + lambda);
        }
        let mut em = Matrix::filled(rows.len(), 1, 0.0);
        em.data = e.clone();
        let step = linalg::mul(&jt, &linalg::mul(&linalg::inverse(&jjt)?, &em)?)?;
        let trial: Vec<f64> = q.iter().zip(&step.data).map(|(a, b)| a + b).collect();
        let te = error(&trial);
        if size(&te) < size(&e) {
            q = trial;
            e = te;
            lambda = (lambda * 0.5).max(1e-12);
        } else {
            lambda *= 4.0;
            if lambda > 1e8 {
                break;
            }
        }
    }
    Err("ikine: no solution found from this starting point; give another with 'q0', or check that the pose can be reached".into())
}

/// The inverse from `q0`, and if that start leads nowhere, from other starts spread over the
/// joints' turn (always the same ones, so the answer repeats).
fn inverse_any(arm: &[Joint], target: &Matrix, q0: &[f64], mask: &[f64]) -> R<Vec<f64>> {
    let first = inverse(arm, target, q0, mask);
    if first.is_ok() {
        return first;
    }
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..60 {
        let start: Vec<f64> = arm
            .iter()
            .map(|j| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let u = (seed >> 11) as f64 / (1u64 << 53) as f64;
                if j.prismatic { u } else { (2.0 * u - 1.0) * PI }
            })
            .collect();
        if let Ok(q) = inverse(arm, target, &start, mask) {
            // Angles between −π and π.
            return Ok(q.iter().zip(arm).map(|(v, j)| if j.prismatic { *v } else { (v + PI).rem_euclid(2.0 * PI) - PI }).collect());
        }
    }
    first
}

fn option<'a>(args: &'a [Value], key: &str) -> Option<&'a Value> {
    args.windows(2).find(|w| matches!(&w[0], Value::Str(s) if s == key)).map(|w| &w[1])
}

fn joint_from_options(args: &[Value], prismatic: bool, f: &str) -> R<Joint> {
    let get = |k: &str| -> R<f64> {
        match option(args, k) {
            Some(v) => num(v.clone())?.data.first().copied().ok_or(format!("{f}: '{k}' needs a number")),
            None => Ok(0.0),
        }
    };
    Ok(Joint { theta: get("theta")?, d: get("d")?, a: get("a")?, alpha: get("alpha")?, prismatic, offset: get("offset")? })
}

// ----- plots in three dimensions -----

/// One polyline in space and its colour.
type Line3 = (Vec<[f64; 3]>, Option<[u8; 3]>, bool);

/// Draws lines in space on a flat chart, seen from the usual corner (azimuth −37.5°, elevation
/// 30°), inside a box with the range of each axis written at its ends.
fn plot3d(it: &mut Interp, lines: &[Line3], names: [&str; 3], title: &str) {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for (pts, _, _) in lines {
        for p in pts {
            for k in 0..3 {
                if p[k].is_finite() {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
    }
    for k in 0..3 {
        if !lo[k].is_finite() {
            (lo[k], hi[k]) = (0.0, 1.0);
        }
        if hi[k] - lo[k] < 1e-12 {
            (lo[k], hi[k]) = (lo[k] - 0.5, hi[k] + 0.5);
        }
    }
    let (az, el) = ((-37.5f64).to_radians(), 30f64.to_radians());
    let project = |p: [f64; 3]| -> (f64, f64) {
        let n: Vec<f64> = (0..3).map(|k| (p[k] - lo[k]) / (hi[k] - lo[k]) - 0.5).collect();
        let (x, y, z) = (n[0], n[1], n[2]);
        (az.cos() * x + az.sin() * y, -el.sin() * (-az.sin() * x + az.cos() * y) + el.cos() * z)
    };
    let ax = new_figure(it).axes_mut();
    *ax = Axes { title: title.into(), bare: true, equal: true, ..Default::default() };
    // The box: the floor and the two back walls.
    let corner = |i: usize, j: usize, k: usize| [[lo[0], hi[0]][i], [lo[1], hi[1]][j], [lo[2], hi[2]][k]];
    let edges = [
        [corner(0, 0, 0), corner(1, 0, 0)],
        [corner(1, 0, 0), corner(1, 1, 0)],
        [corner(1, 1, 0), corner(0, 1, 0)],
        [corner(0, 1, 0), corner(0, 0, 0)],
        [corner(0, 1, 0), corner(0, 1, 1)],
        [corner(1, 1, 0), corner(1, 1, 1)],
        [corner(0, 0, 0), corner(0, 0, 1)],
        [corner(0, 1, 1), corner(1, 1, 1)],
        [corner(0, 1, 1), corner(0, 0, 1)],
    ];
    for e in edges {
        let (a, b) = (project(e[0]), project(e[1]));
        let mut s = Series::line(vec![a.0, b.0], vec![a.1, b.1]);
        s.rgb = Some([0x9a, 0xa0, 0xad]);
        s.width = Some(1.0);
        s.guide = true;
        ax.series.push(s);
    }
    for (pts, rgb, markers) in lines {
        let (xs, ys): (Vec<f64>, Vec<f64>) = pts.iter().map(|p| project(*p)).unzip();
        let mut s = Series::line(xs, ys);
        s.rgb = *rgb;
        if *markers {
            s.marker = Some('o');
        }
        ax.series.push(s);
    }
    let short = |v: f64| super::display::scalar(v, false);
    let mut note = |p: [f64; 3], text: String| {
        let (x, y) = project(p);
        ax.notes.push((x, y, text));
    };
    note(corner(0, 0, 0), format!("{} = {}", names[0], short(lo[0])));
    note(corner(1, 0, 0), format!("{} = {}", names[0], short(hi[0])));
    note(corner(1, 1, 0), format!("{} = {}", names[1], short(hi[1])));
    note(corner(0, 0, 1), format!("{} = {}", names[2], short(hi[2])));
    note(corner(1, 0, 0), String::new());
    let _ = lo[1];
}

/// A colour for a height between 0 and 1: from blue through green to yellow.
fn height_colour(f: f64) -> [u8; 3] {
    let f = f.clamp(0.0, 1.0);
    let stops = [[0x2b, 0x3f, 0xb5], [0x1f, 0x9e, 0x89], [0x6c, 0xc2, 0x4a], [0xf2, 0xd0, 0x1f]];
    let pos = f * 3.0;
    let k = (pos.floor() as usize).min(2);
    let t = pos - k as f64;
    [0, 1, 2].map(|i| (stops[k][i] as f64 + t * (stops[k + 1][i] as f64 - stops[k][i] as f64)).round() as u8)
}

fn surface(it: &mut Interp, args: &[Value], f: &str) -> R<()> {
    let (x, y, z) = if args.len() >= 3 && !matches!(args[1], Value::Str(_)) {
        (arg_m(args, 0, f)?, arg_m(args, 1, f)?, arg_m(args, 2, f)?)
    } else {
        let z = arg_m(args, 0, f)?;
        (Matrix::row((1..=z.cols).map(|v| v as f64).collect()), Matrix::row((1..=z.rows).map(|v| v as f64).collect()), z)
    };
    let at = |m: &Matrix, r: usize, col: usize, along_x: bool| -> f64 {
        if m.rows == z.rows && m.cols == z.cols {
            m.get(r, col)
        } else if along_x {
            m.data.get(col).copied().unwrap_or(f64::NAN)
        } else {
            m.data.get(r).copied().unwrap_or(f64::NAN)
        }
    };
    if (x.len() != z.cols && x.len() != z.len()) || (y.len() != z.rows && y.len() != z.len()) {
        return Err(format!("{f}: X, Y and Z need matching sizes (use meshgrid)"));
    }
    if z.rows > 200 || z.cols > 200 {
        return Err(format!("{f}: the grid is too fine to draw; use 200 points or fewer per side"));
    }
    let (zlo, zhi) = z.data.iter().filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    let colour = |v: f64| Some(height_colour(if zhi > zlo { (v - zlo) / (zhi - zlo) } else { 0.5 }));
    let point = |r: usize, col: usize| [at(&x, r, col, true), at(&y, r, col, false), z.get(r, col)];
    let mut lines: Vec<Line3> = Vec::new();
    // Each grid segment on its own, so its colour follows its height.
    for r in 0..z.rows {
        for col in 0..z.cols {
            if col + 1 < z.cols {
                lines.push((vec![point(r, col), point(r, col + 1)], colour(0.5 * (z.get(r, col) + z.get(r, col + 1))), false));
            }
            if r + 1 < z.rows {
                lines.push((vec![point(r, col), point(r + 1, col)], colour(0.5 * (z.get(r, col) + z.get(r + 1, col))), false));
            }
        }
    }
    plot3d(it, &lines, ["x", "y", "z"], "");
    Ok(())
}

fn draw_arm(it: &mut Interp, arm: &[Joint], q: &Matrix, name: &str) {
    let rows = if q.cols == arm.len() { q.rows } else { 1 };
    let pose = |r: usize| -> Vec<f64> { if q.cols == arm.len() { (0..arm.len()).map(|j| q.get(r, j)).collect() } else { q.data.clone() } };
    let origins = |qv: &[f64]| -> Vec<[f64; 3]> { frames(arm, qv).iter().map(|t| column(t, 3)).collect() };
    let mut lines: Vec<Line3> = Vec::new();
    if rows > 1 {
        // A trajectory: the path of the tool, the first pose faint and the last one strong.
        lines.push(((0..rows).map(|r| origins(&pose(r)).pop().unwrap_or([0.0; 3])).collect(), Some([0xe0, 0x7b, 0x1f]), false));
        lines.push((origins(&pose(0)), Some([0xa9, 0xb4, 0xcc]), true));
    }
    lines.push((origins(&pose(rows - 1)), Some([0x1f, 0x4f, 0xd1]), true));
    // Room around the arm, so a flat arm still shows in a box.
    let reach: f64 = arm.iter().map(|j| j.a.abs() + j.d.abs()).sum::<f64>().max(0.1);
    lines.push((vec![[-reach, -reach, 0.0], [-reach, -reach, 0.0]], Some([0xff, 0xff, 0xff]), false));
    lines.push((vec![[reach, reach, reach * 0.5], [reach, reach, reach * 0.5]], Some([0xff, 0xff, 0xff]), false));
    plot3d(it, &lines, ["x", "y", "z"], name);
}

// ----- automatic PID tuning -----

/// The frequency where the phase of `g` first falls to `target` degrees, and the gain there.
pub(crate) fn crossing(g: &Sys, target: f64) -> R<Option<(f64, f64)>> {
    let mut unwrapped = 0.0;
    let mut last: Option<(f64, f64)> = None;
    for k in 0..=1600 {
        let w = 10f64.powf(-4.0 + 8.0 * k as f64 / 1600.0);
        let v = freq::eval(g, c(0.0, w))?;
        let mut phase = v.im.atan2(v.re).to_degrees();
        if let Some((_, prev)) = last {
            while phase - prev > 180.0 {
                phase -= 360.0;
            }
            while phase - prev < -180.0 {
                phase += 360.0;
            }
        } else if phase > 0.0 && g.dcgain().is_ok_and(|d| d > 0.0) {
            phase -= 360.0 * (phase / 360.0).ceil();
        }
        unwrapped = phase;
        if let Some((pw, prev)) = last
            && prev > target
            && phase <= target
        {
            let t = (prev - target) / (prev - phase);
            let wc = pw * (w / pw).powf(t);
            return Ok(Some((wc, freq::eval(g, c(0.0, wc))?.abs())));
        }
        last = Some((w, phase));
    }
    let _ = unwrapped;
    Ok(None)
}

/// From the crossover frequency and the gain the controller needs there, its (Kp, Ki, Kd).
type Shape = fn(f64, f64) -> (f64, f64, f64);

/// A PID of the given kind for `g`, aiming at a phase margin of 60°. Returns (Kp, Ki, Kd).
fn tune(g: &Sys, kind: &str) -> R<(f64, f64, f64)> {
    if g.is_discrete() {
        return Err("pidtune: tune the continuous plant and discretize the controller with c2d(C, Ts, 'tustin')".into());
    }
    if !g.is_siso() {
        return Err("pidtune: only plants of one input and one output".into());
    }
    let plain = g.delay_approximated()?;
    // The phase the plant must have at the crossover so that, with the controller's own phase
    // there, 60° are left.
    let (plant_phase, shape): (f64, Shape) = match kind {
        "P" => (-120.0, |_, k| (k, 0.0, 0.0)),
        "I" => (-30.0, |wc, k| (0.0, k * wc, 0.0)),
        // Ti = 10/wc: the integral takes 5.7° at the crossover.
        "PI" => (-114.3, |wc, k| (k / 1.005, k / 1.005 * wc / 10.0, 0.0)),
        // Td = tan(30°)/wc: the derivative gives 30°.
        "PD" => (-150.0, |wc, k| (k / 1.1547, 0.0, k / 1.1547 * 0.57735 / wc)),
        // Ti = 4·Td and 30° of lead at the crossover.
        "PID" | "PIDF" => (-150.0, |wc, k| {
            let td = 0.866 / wc;
            (k / 1.1547, k / 1.1547 / (4.0 * td), k / 1.1547 * td)
        }),
        other => return Err(format!("pidtune: the kind is 'P', 'I', 'PI', 'PD' or 'PID', not '{other}'")),
    };
    let found = match crossing(&plain, plant_phase)? {
        Some(v) => v,
        None => {
            // The phase never gets there (a first-order plant): cross at ten times its corner.
            let slowest = plain.poles()?.iter().map(|p| p.abs()).filter(|m| *m > 1e-9).fold(f64::INFINITY, f64::min);
            let wc = if slowest.is_finite() { 10.0 * slowest } else { 1.0 };
            (wc, freq::eval(&plain, c(0.0, wc))?.abs())
        }
    };
    let (wc, gain) = found;
    if gain <= 0.0 || !gain.is_finite() {
        return Err("pidtune: the plant has no gain where the loop should cross".into());
    }
    let (mut kp, mut ki, mut kd) = shape(wc, 1.0 / gain);
    if plain.dcgain().is_ok_and(|d| d < 0.0) {
        (kp, ki, kd) = (-kp, -ki, -kd);
    }
    // Make sure the loop it closes is stable; if not, lower the gain.
    for _ in 0..40 {
        let ctrl = controller(kp, ki, kd)?;
        if Sys::feedback(&Sys::mul(&ctrl, &plain)?, &Sys::gain(1.0, 0.0), -1.0)?.is_stable()? {
            return Ok((kp, ki, kd));
        }
        (kp, ki, kd) = (kp * 0.5, ki * 0.5, kd * 0.5);
    }
    Err("pidtune: no stabilizing controller of this kind was found".into())
}

fn controller(kp: f64, ki: f64, kd: f64) -> R<Sys> {
    // A small filter on the derivative keeps the controller proper.
    let tf = if kd != 0.0 && kp != 0.0 { (kd / kp).abs() / 100.0 } else { 0.0 };
    let (mut n, mut d) = if tf == 0.0 { (vec![kd, kp, ki], vec![1.0, 0.0]) } else { (vec![kp * tf + kd, kp + ki * tf, ki], vec![tf, 1.0, 0.0]) };
    if ki == 0.0 {
        n.pop();
        d.pop();
    }
    Sys::tf(crate::control::trim(&n), d, 0.0)
}

// ----- block models from a script -----

fn model<'a>(it: &'a mut Interp, name: &str) -> R<&'a mut Diagram> {
    let key = name.trim_end_matches(".slx").trim_end_matches(".mdl").trim_end_matches(".ocd.json").to_string();
    if !it.models.contains_key(&key) {
        let from_file =
            it.data_dir.as_ref().map(|d| d.join("diagramas").join(format!("{key}.ocd.json"))).and_then(|p| std::fs::read_to_string(p).ok());
        let d = match from_file {
            Some(text) => Diagram::from_json(&text).map_err(|e| format!("the model '{key}' can't be read: {e}"))?,
            None => crate::diagram::examples().into_iter().find(|d| d.name == key).ok_or(format!(
                "there is no model '{key}': save it from the model editor first (models of other programs, like .slx files, can't be opened)"
            ))?,
        };
        it.models.insert(key.clone(), d);
    }
    it.models.get_mut(&key).ok_or_else(|| "model lost".to_string())
}

fn set_param(d: &mut Diagram, path: &str, key: &str, value: &str) -> R<()> {
    let Some((_, block_name)) = path.split_once('/') else {
        match key {
            "StopTime" => d.stop_time = value.to_string(),
            "FixedStep" | "MaxStep" => d.step = value.to_string(),
            other => return Err(format!("set_param: a model has 'StopTime' and 'FixedStep', not '{other}'")),
        }
        return Ok(());
    };
    let names: Vec<String> = d.blocks.iter().map(|b| b.name.clone()).collect();
    let block = d
        .blocks
        .iter_mut()
        .find(|b| b.name.eq_ignore_ascii_case(block_name))
        .ok_or(format!("set_param: the model has no block '{block_name}'; it has: {}", names.join(", ")))?;
    let params = block.kind.params();
    let english = [
        ("Gain", 0),
        ("Value", 0),
        ("Numerator", 0),
        ("Denominator", 1),
        ("P", 0),
        ("I", 1),
        ("D", 2),
        ("Amplitude", 0),
        ("Frequency", 1),
        ("Phase", 2),
        ("Slope", 0),
    ];
    let index = params
        .iter()
        .position(|p| p.key.eq_ignore_ascii_case(key) || p.label.eq_ignore_ascii_case(key))
        .or_else(|| english.iter().find(|(n, i)| n.eq_ignore_ascii_case(key) && *i < params.len()).map(|(_, i)| *i))
        .ok_or_else(|| {
            format!(
                "set_param: the block '{block_name}' has no parameter '{key}'; it has: {}",
                params.iter().map(|p| p.key).collect::<Vec<_>>().join(", ")
            )
        })?;
    block.params[index] = value.to_string();
    Ok(())
}

fn field_name(s: &str) -> String {
    let mut out: String = s.chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == '_' { ch } else { '_' }).collect();
    if out.chars().next().is_none_or(|ch| !ch.is_ascii_alphabetic()) {
        out.insert(0, 's');
    }
    out
}

fn column_value(v: &[f64]) -> Value {
    let mut m = Matrix::filled(v.len(), 1, 0.0);
    m.data = v.to_vec();
    Value::Num(m)
}

// ----- the functions -----

pub fn call(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> Option<R<Vec<Value>>> {
    if let Some(method) = name.strip_prefix("SerialLink.") {
        return Some(arm_method(it, method, args, nout));
    }
    if name.starts_with("Link.") {
        return Some(Err("a link has no methods here: read its fields (theta, d, a, alpha)".into()));
    }
    NAMES.contains(&name).then(|| inner(it, name, args, nout))
}

fn arm_method(it: &mut Interp, method: &str, args: &[Value], _nout: usize) -> R<Vec<Value>> {
    let arm = arm_of(args.first().ok_or("no robot")?)?;
    let name = match &args[0] {
        Value::Struct(f) => f.get("name").map(ToString::to_string).unwrap_or_default(),
        _ => String::new(),
    };
    let rest = &args[1..];
    let joints = |k: usize| -> R<Vec<f64>> {
        let q = arg_m(rest, k, method)?;
        if q.len() != arm.len() {
            return Err(format!("{method}: the arm has {} joints, and q has {} values", arm.len(), q.len()));
        }
        Ok(q.data)
    };
    match method {
        "fkine" => {
            let q = arg_m(rest, 0, method)?;
            if q.cols == arm.len() && q.rows > 1 {
                // One pose per row: a cell with the transform of each.
                let items: Vec<Value> = (0..q.rows)
                    .map(|r| {
                        Value::Num(frames(&arm, &(0..q.cols).map(|j| q.get(r, j)).collect::<Vec<_>>()).pop().unwrap_or_else(|| Matrix::identity(4)))
                    })
                    .collect();
                return Ok(vec![Value::Cell(Box::new(Cell { rows: 1, cols: items.len(), items }))]);
            }
            Ok(nm(frames(&arm, &joints(0)?).pop().unwrap_or_else(|| Matrix::identity(4))))
        }
        "ikine" | "ikcon" | "ikunc" => {
            let target = need_transform(rest, 0, method)?;
            if target.rows != 4 {
                return Err("ikine: give the pose as a 4x4 transform".into());
            }
            let positional: Vec<&Value> = rest[1..].iter().take_while(|v| !matches!(v, Value::Str(_))).collect();
            let q0 = match option(rest, "q0").or(positional.first().copied()) {
                Some(v) => num(v.clone())?.data,
                None => vec![0.0; arm.len()],
            };
            let mask = match option(rest, "mask").or(positional.get(1).copied()) {
                Some(v) => num(v.clone())?.data,
                None => vec![1.0; 6],
            };
            if q0.len() != arm.len() {
                return Err(format!("ikine: 'q0' needs {} values", arm.len()));
            }
            Ok(vec![Value::Num(Matrix::row(inverse_any(&arm, &target, &q0, &mask)?))])
        }
        "jacob0" => Ok(nm(jacobian(&arm, &joints(0)?))),
        "jacobe" | "jacobn" => {
            // The same velocities, seen from the tool frame.
            let q = joints(0)?;
            let j = jacobian(&arm, &q);
            let t = frames(&arm, &q).pop().unwrap_or_else(|| Matrix::identity(4));
            let mut out = Matrix::filled(6, arm.len(), 0.0);
            for col in 0..arm.len() {
                for block in 0..2 {
                    for i in 0..3 {
                        let v: f64 = (0..3).map(|k| t.get(k, i) * j.get(block * 3 + k, col)).sum();
                        out.set(block * 3 + i, col, if v.abs() < 1e-15 { 0.0 } else { v });
                    }
                }
            }
            Ok(nm(out))
        }
        "maniplty" => {
            let j = jacobian(&arm, &joints(0)?);
            let jt = j.transpose();
            // With fewer than six joints, how well the tool moves: the three rows of its velocity.
            let m = if arm.len() >= 6 {
                linalg::mul(&j, &jt)?
            } else {
                let rows = if arm.len() <= 3 { 3 } else { 6 };
                let mut jv = Matrix::filled(rows, arm.len(), 0.0);
                for r in 0..rows {
                    for col in 0..arm.len() {
                        jv.set(r, col, j.get(r, col));
                    }
                }
                linalg::mul(&jv.transpose(), &jv)?
            };
            Ok(m1(linalg::det(&m)?.max(0.0).sqrt()))
        }
        "plot" | "animate" => {
            let q = arg_m(rest, 0, method)?;
            if q.cols != arm.len() && q.len() != arm.len() {
                return Err(format!("plot: the arm has {} joints: give q with {} columns", arm.len(), arm.len()));
            }
            draw_arm(it, &arm, &q, &name);
            Ok(Vec::new())
        }
        "display" | "disp" => {
            it.out.push_str(&format!("{name}: {} joints\n   j     theta         d         a     alpha  kind\n", arm.len()));
            for (i, j) in arm.iter().enumerate() {
                let (theta, d) = if j.prismatic {
                    (format!("{:>9.4}", j.theta), format!("{:>9}", format!("q{}", i + 1)))
                } else {
                    (format!("{:>9}", format!("q{}", i + 1)), format!("{:>9.4}", j.d))
                };
                it.out.push_str(&format!("  {:>2} {theta} {d} {:>9.4} {:>9.4}  {}\n", i + 1, j.a, j.alpha, if j.prismatic { "P" } else { "R" }));
            }
            Ok(Vec::new())
        }
        "teach" => Err("teach: moving the robot with sliders isn't available; use r.plot(q)".into()),
        "ikine6s" => {
            crate::control::warn("ikine6s: the closed-form inverse isn't available; this is one numeric solution, as r.ikine(T) gives".into());
            let target = need_transform(rest, 0, method)?;
            // Start away from the straight pose, where the arm is singular.
            let q0: Vec<f64> = (0..arm.len()).map(|k| 0.2 + 0.1 * k as f64).collect();
            Ok(vec![Value::Num(Matrix::row(inverse_any(&arm, &target, &q0, &[1.0; 6])?))])
        }
        "rne" | "gravload" | "inertia" | "coriolis" | "accel" | "fdyn" => {
            Err(format!("{method}: dynamics (masses and inertias) aren't available; only kinematics and trajectories"))
        }
        other => Err(format!("a robot has no '{other}' here; it has fkine, ikine, jacob0, jacobe, maniplty, plot and display")),
    }
}

fn inner(it: &mut Interp, name: &str, args: &[Value], nout: usize) -> R<Vec<Value>> {
    let f = name;
    match name {
        "rotx" | "roty" | "rotz" => Ok(nm(rot(name.as_bytes()[3] as char, angle(args, 0, f)?))),
        "trotx" | "troty" | "trotz" => Ok(nm(homogeneous(&rot(name.as_bytes()[4] as char, angle(args, 0, f)?), [0.0; 3]))),
        "transl" => {
            let first = arg_m(args, 0, f)?;
            if first.rows == 4 && first.cols == 4 {
                // The translation of a transform.
                let mut p = Matrix::filled(3, 1, 0.0);
                p.data = vec![first.get(0, 3), first.get(1, 3), first.get(2, 3)];
                return Ok(nm(p));
            }
            Ok(nm(homogeneous(&Matrix::identity(3), triple(args, f)?)))
        }
        "rpy2tr" | "rpy2r" | "eul2tr" | "eul2r" => {
            let mut a = triple(args, f)?;
            if in_degrees(args) {
                a = a.map(f64::to_radians);
            }
            let r = if name.starts_with("rpy") { rpy_matrix(a) } else { euler_matrix(a) };
            Ok(nm(if name.ends_with("tr") { homogeneous(&r, [0.0; 3]) } else { r }))
        }
        "tr2rpy" => Ok(vec![row3(rpy_of(&need_transform(args, 0, f)?), in_degrees(args))]),
        "tr2eul" => Ok(vec![row3(euler_of(&need_transform(args, 0, f)?), in_degrees(args))]),
        "t2r" | "tform2rotm" => {
            let t = need_transform(args, 0, f)?;
            let mut r = Matrix::identity(3);
            for i in 0..3 {
                for j in 0..3 {
                    r.set(i, j, t.get(i, j));
                }
            }
            Ok(nm(r))
        }
        "r2t" | "rotm2tform" => Ok(nm(homogeneous(&need_transform(args, 0, f)?, [0.0; 3]))),
        "trvec2tform" => {
            let p = arg_m(args, 0, f)?;
            if p.len() != 3 {
                return Err("trvec2tform: give [x y z]".into());
            }
            Ok(nm(homogeneous(&Matrix::identity(3), [p.data[0], p.data[1], p.data[2]])))
        }
        "tform2trvec" => {
            let t = need_transform(args, 0, f)?;
            Ok(vec![Value::Num(Matrix::row(vec![t.get(0, 3), t.get(1, 3), t.get(2, 3)]))])
        }
        "eul2rotm" | "eul2tform" => {
            // Angles about z, y and x, in that order.
            let e = arg_m(args, 0, f)?;
            if e.len() != 3 {
                return Err(format!("{f}: give [z y x] angles"));
            }
            let r = rpy_matrix([e.data[2], e.data[1], e.data[0]]);
            Ok(nm(if name == "eul2tform" { homogeneous(&r, [0.0; 3]) } else { r }))
        }
        "rotm2eul" | "tform2eul" => {
            let a = rpy_of(&need_transform(args, 0, f)?);
            Ok(vec![Value::Num(Matrix::row(vec![a[2], a[1], a[0]]))])
        }
        "trplot" | "tranimate" => {
            let t = need_transform(args, 0, f)?;
            let o = if t.rows == 4 { column(&t, 3) } else { [0.0; 3] };
            let frame = option(args, "frame").map(ToString::to_string).unwrap_or_default();
            let colours = [[0xd6, 0x2e, 0x2e], [0x1e, 0x8e, 0x3e], [0x1f, 0x4f, 0xd1]];
            let mut lines: Vec<Line3> =
                (0..3).map(|k| (vec![o, [o[0] + t.get(0, k), o[1] + t.get(1, k), o[2] + t.get(2, k)]], Some(colours[k]), false)).collect();
            // The world frame, faint, for reference.
            lines.push((vec![[0.0; 3], [0.0; 3]], Some([0x9a, 0xa0, 0xad]), true));
            plot3d(it, &lines, ["x", "y", "z"], &format!("{{{frame}}}: X red, Y green, Z blue"));
            Ok(Vec::new())
        }
        "Link" => {
            let row = arg_m(args, 0, f)?;
            if row.len() < 4 {
                return Err("Link: give [theta d a alpha], and a fifth 1 for a prismatic joint".into());
            }
            if args.iter().any(|a| matches!(a, Value::Str(s) if s == "modified")) {
                return Err("Link: only the standard Denavit-Hartenberg convention is supported".into());
            }
            Ok(vec![
                Joint {
                    theta: row.data[0],
                    d: row.data[1],
                    a: row.data[2],
                    alpha: row.data[3],
                    prismatic: row.data.get(4).is_some_and(|s| *s != 0.0),
                    offset: 0.0,
                }
                .value(),
            ])
        }
        "Revolute" | "Prismatic" => Ok(vec![joint_from_options(args, name == "Prismatic", f)?.value()]),
        "SerialLink" => {
            let joints: Vec<Joint> = match args.first() {
                Some(Value::Cell(cl)) => cl.items.iter().map(Joint::from).collect::<R<_>>()?,
                Some(v @ Value::Struct(_)) => vec![Joint::from(v)?],
                Some(Value::Num(m)) if m.cols >= 4 => (0..m.rows)
                    .map(|i| Joint {
                        theta: m.get(i, 0),
                        d: m.get(i, 1),
                        a: m.get(i, 2),
                        alpha: m.get(i, 3),
                        prismatic: m.cols > 4 && m.get(i, 4) != 0.0,
                        offset: 0.0,
                    })
                    .collect(),
                _ => return Err("SerialLink: give the links, as in SerialLink(L) with L(1) = Link([theta d a alpha])".into()),
            };
            if joints.is_empty() {
                return Err("SerialLink: no links".into());
            }
            let name = option(args, "name").map(ToString::to_string).unwrap_or_else(|| "robot".into());
            Ok(vec![arm_value(&name, &joints)])
        }
        "mdl_puma560" | "mdl_irb140" | "mdl_planar2" => {
            let rev = |d: f64, a: f64, alpha: f64, offset: f64| Joint { theta: 0.0, d, a, alpha, prismatic: false, offset };
            let h = PI / 2.0;
            let zero6 = Value::Num(Matrix::row(vec![0.0; 6]));
            match name {
                "mdl_puma560" => {
                    let arm = [
                        rev(0.0, 0.0, h, 0.0),
                        rev(0.0, 0.4318, 0.0, 0.0),
                        rev(0.15005, 0.0203, -h, 0.0),
                        rev(0.4318, 0.0, h, 0.0),
                        rev(0.0, 0.0, -h, 0.0),
                        rev(0.0, 0.0, 0.0, 0.0),
                    ];
                    it.set("p560", arm_value("Puma 560", &arm));
                    it.set("qz", zero6);
                    it.set("qr", Value::Num(Matrix::row(vec![0.0, h, -h, 0.0, 0.0, 0.0])));
                    it.set("qs", Value::Num(Matrix::row(vec![0.0, 0.0, -h, 0.0, 0.0, 0.0])));
                    it.set("qn", Value::Num(Matrix::row(vec![0.0, PI / 4.0, PI, 0.0, PI / 4.0, 0.0])));
                }
                "mdl_irb140" => {
                    // From the dimensions of the data sheet: 352, 70, 360, 380 and 65 mm.
                    let arm = [
                        rev(0.352, 0.070, -h, 0.0),
                        rev(0.0, 0.360, 0.0, -h),
                        rev(0.0, 0.0, h, PI),
                        rev(0.380, 0.0, -h, 0.0),
                        rev(0.0, 0.0, h, 0.0),
                        rev(0.065, 0.0, 0.0, 0.0),
                    ];
                    it.set("irb140", arm_value("IRB 140", &arm));
                    it.set("qz", zero6);
                    it.set("qr", Value::Num(Matrix::row(vec![0.0, 0.0, 0.0, 0.0, h, 0.0])));
                }
                _ => {
                    it.set("p2", arm_value("two link", &[rev(0.0, 1.0, 0.0, 0.0), rev(0.0, 1.0, 0.0, 0.0)]));
                    it.set("qz", Value::Num(Matrix::row(vec![0.0, 0.0])));
                }
            }
            Ok(Vec::new())
        }
        "tpoly" | "lspb" => {
            let (s0, sf) = (arg_s(args, 0, f)?, arg_s(args, 1, f)?);
            let n = arg_s(args, 2, f)?.max(1.0) as usize;
            if n > 2_000_000 {
                return Err(format!("{f}: too many points"));
            }
            let scale = if n > 1 { (n - 1) as f64 } else { 1.0 };
            let (mut s, mut sd, mut sdd) = (Vec::new(), Vec::new(), Vec::new());
            if name == "tpoly" {
                for k in 0..n {
                    let (p, v, a) = quintic(k as f64 / scale);
                    s.push(s0 + (sf - s0) * p);
                    sd.push((sf - s0) * v / scale);
                    sdd.push((sf - s0) * a / (scale * scale));
                }
            } else {
                let p = trapezoid(n);
                for k in 0..n {
                    s.push(s0 + (sf - s0) * p[k]);
                    sd.push((sf - s0) * if k == 0 { 0.0 } else { p[k] - p[k - 1] });
                }
                sdd = (0..n).map(|k| if k == 0 { 0.0 } else { sd[k] - sd[k - 1] }).collect();
            }
            Ok(vec![column_value(&s), column_value(&sd), column_value(&sdd)])
        }
        "jtraj" => {
            let (q0, q1) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?);
            let n = arg_s(args, 2, f)?.max(1.0) as usize;
            if q0.len() != q1.len() || n.saturating_mul(q0.len()) > 5_000_000 {
                return Err("jtraj: the two poses need the same number of joints".into());
            }
            let m = q0.len();
            let scale = if n > 1 { (n - 1) as f64 } else { 1.0 };
            let (mut q, mut qd, mut qdd) = (Matrix::filled(n, m, 0.0), Matrix::filled(n, m, 0.0), Matrix::filled(n, m, 0.0));
            for k in 0..n {
                let (p, v, a) = quintic(k as f64 / scale);
                for j in 0..m {
                    let span = q1.data[j] - q0.data[j];
                    q.set(k, j, q0.data[j] + span * p);
                    qd.set(k, j, span * v);
                    qdd.set(k, j, span * a);
                }
            }
            Ok(vec![Value::Num(q), Value::Num(qd), Value::Num(qdd)])
        }
        "ctraj" => {
            let (t0, t1) = (need_transform(args, 0, f)?, need_transform(args, 1, f)?);
            let n = arg_s(args, 2, f)?.max(1.0) as usize;
            if t0.rows != 4 || t1.rows != 4 || n > 100_000 {
                return Err("ctraj: give two 4x4 transforms and the number of steps".into());
            }
            let (qa, qb) = (quat_of(&t0), quat_of(&t1));
            let items: Vec<Value> = trapezoid(n)
                .into_iter()
                .map(|s| {
                    let p = [0, 1, 2].map(|k| t0.get(k, 3) + s * (t1.get(k, 3) - t0.get(k, 3)));
                    Value::Num(homogeneous(&quat_matrix(slerp(qa, qb, s)), p))
                })
                .collect();
            crate::control::warn(
                "ctraj: arrays of three dimensions aren't available, so the poses come in a cell: use Ts{k} where you would write Ts(:,:,k)".into(),
            );
            Ok(vec![Value::Cell(Box::new(Cell { rows: 1, cols: items.len(), items }))])
        }
        "mstraj" => {
            // mstraj(P, QDMAX, TSEG, Q0, DT, TACC): a path Q0 -> P(1) -> ... -> P(m).
            // Segment j lasts TSEG(j), or, from the speed limit, max_k |dq_k|/QDMAX(k) rounded
            // up to a whole number of samples. TACC smooths the velocity change at each way
            // point. (JeraLab's own build; numbers may differ a little from other programs.)
            let p_mat = arg_m(args, 0, f)?;
            let q0 = arg_m(args, 3, f)?;
            let n = q0.len();
            if p_mat.cols != n || n == 0 {
                return Err("mstraj: Q0 and each row of P must have the same number of columns (axes)".into());
            }
            let m = p_mat.rows;
            if m == 0 {
                return Err("mstraj: P needs at least one way point (one row)".into());
            }
            let dt = arg_s(args, 4, f)?;
            if dt <= 0.0 {
                return Err("mstraj: the sample time DT must be positive".into());
            }
            let tacc = if args.len() > 5 { arg_s(args, 5, f)?.max(0.0) } else { 0.0 };
            let qdmax = arg_m(args, 1, f).ok().filter(|v| !v.is_empty());
            let tseg = arg_m(args, 2, f).ok().filter(|v| !v.is_empty());
            if let Some(ref q) = qdmax
                && q.len() != n
            {
                return Err("mstraj: QDMAX needs one value per axis".into());
            }
            if let Some(ref t) = tseg
                && t.len() != m
            {
                return Err("mstraj: TSEG needs one time per segment (one per row of P)".into());
            }
            if qdmax.is_none() && tseg.is_none() {
                return Err("mstraj: give either QDMAX (speed per axis) or TSEG (time per segment)".into());
            }
            // The way points, Q0 first.
            let point = |j: usize| -> Vec<f64> { if j == 0 { q0.data.clone() } else { (0..n).map(|k| p_mat.get(j - 1, k)).collect() } };
            // Segment times and constant velocities.
            let mut times = Vec::with_capacity(m);
            let mut vels: Vec<Vec<f64>> = Vec::with_capacity(m);
            for j in 1..=m {
                let (a, b) = (point(j - 1), point(j));
                let dq: Vec<f64> = (0..n).map(|k| b[k] - a[k]).collect();
                let tj = match (&tseg, &qdmax) {
                    (Some(t), _) => t.data[j - 1],
                    (_, Some(qd)) => {
                        let raw = dq.iter().zip(&qd.data).map(|(d, m)| if *m != 0.0 { (d / m).abs() } else { 0.0 }).fold(0.0, f64::max);
                        (raw / dt).ceil().max(1.0) * dt
                    }
                    _ => return Err("mstraj: give either QDMAX or TSEG".into()),
                };
                if tj <= 0.0 {
                    return Err("mstraj: every segment time must be positive".into());
                }
                times.push(tj);
                vels.push((0..n).map(|k| dq[k] / tj).collect());
            }
            let total: f64 = times.iter().sum();
            // Segment boundaries in time.
            let mut bound = vec![0.0];
            let mut acc = 0.0;
            for t in &times {
                acc += t;
                bound.push(acc);
            }
            // Velocity of axis k at time t: the segment's, blended over TACC around each way
            // point (and ramped from or to zero at the ends).
            let vel = |t: f64, k: usize| -> f64 {
                let seg = bound.iter().position(|&b| t < b).unwrap_or(m).saturating_sub(1).min(m - 1);
                let v_here = vels[seg][k];
                if tacc <= 0.0 {
                    return v_here;
                }
                let half = (tacc * 0.5).min(times[seg] * 0.5);
                // Start ramp 0 -> v_1.
                if t < half {
                    return v_here * (t / half);
                }
                // End ramp v_m -> 0.
                if t > total - half {
                    return v_here * ((total - t) / half).max(0.0);
                }
                // Blend at the interior way point at bound[seg] (start of this segment).
                if seg > 0 && t < bound[seg] + half {
                    let v_prev = vels[seg - 1][k];
                    let x = (t - (bound[seg] - half)) / tacc; // 0..1 across the window
                    return v_prev + (v_here - v_prev) * x.clamp(0.0, 1.0);
                }
                // Blend into the next way point at bound[seg+1].
                if seg + 1 < m && t > bound[seg + 1] - half {
                    let v_next = vels[seg + 1][k];
                    let x = (t - (bound[seg + 1] - half)) / tacc;
                    return v_here + (v_next - v_here) * x.clamp(0.0, 1.0);
                }
                v_here
            };
            let steps = (total / dt).round().max(1.0) as usize + 1;
            if steps.saturating_mul(n) > 5_000_000 {
                return Err("mstraj: too many samples; use a larger DT".into());
            }
            let mut q = Matrix::filled(steps, n, 0.0);
            if tacc <= 0.0 {
                // No blend: exact straight lines between the way points.
                for i in 0..steps {
                    let t = (i as f64 * dt).min(total);
                    let seg = bound.iter().position(|&b| t < b).unwrap_or(m).saturating_sub(1).min(m - 1);
                    let frac = ((t - bound[seg]) / times[seg]).clamp(0.0, 1.0);
                    let (a, b) = (point(seg), point(seg + 1));
                    for (k, (av, bv)) in a.iter().zip(&b).enumerate() {
                        q.set(i, k, av + (bv - av) * frac);
                    }
                }
            } else {
                let mut pos = q0.data.clone();
                for (k, p) in pos.iter().enumerate() {
                    q.set(0, k, *p);
                }
                for i in 1..steps {
                    let t = i as f64 * dt;
                    for (k, p) in pos.iter_mut().enumerate() {
                        // The trapezoid rule over the step.
                        let v = 0.5 * (vel(t - dt, k) + vel(t.min(total), k));
                        *p += v * dt;
                        q.set(i, k, *p);
                    }
                }
                for (k, v) in point(m).into_iter().enumerate() {
                    q.set(steps - 1, k, v);
                }
            }
            Ok(vec![Value::Num(q)])
        }
        "loadrobot" | "rigidBodyTree" | "rigidBody" | "rigidBodyJoint" | "inverseKinematics" => {
            Err(format!("{f}: robots of that toolbox aren't available; build the arm with Link and SerialLink, or load mdl_puma560 or mdl_irb140"))
        }
        "plot3" => {
            let (x, y, z) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?, arg_m(args, 2, f)?);
            if x.len() != y.len() || x.len() != z.len() {
                return Err("plot3: x, y and z need the same length".into());
            }
            let pts: Vec<[f64; 3]> = (0..x.len()).map(|k| [x.data[k], y.data[k], z.data[k]]).collect();
            plot3d(it, &[(pts, Some([0x1f, 0x4f, 0xd1]), false)], ["x", "y", "z"], "");
            Ok(Vec::new())
        }
        "mesh" | "surf" | "surfc" | "meshc" | "waterfall" => {
            surface(it, args, f)?;
            Ok(Vec::new())
        }
        "compass" => {
            let z: Vec<C> = match args.first() {
                Some(Value::Cplx(m)) => m.data.clone(),
                Some(_) if args.len() >= 2 => {
                    let (u, v) = (arg_m(args, 0, f)?, arg_m(args, 1, f)?);
                    u.data.iter().zip(&v.data).map(|(a, b)| c(*a, *b)).collect()
                }
                _ => arg_m(args, 0, f)?.data.iter().map(|v| c(*v, 0.0)).collect(),
            };
            let reach = z.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1e-12);
            let ax = new_figure(it).axes_mut();
            // The circle of the largest phasor, then one arrow per phasor.
            let (cx, cy): (Vec<f64>, Vec<f64>) =
                (0..=90).map(|k| (reach * (k as f64 * PI / 45.0).cos(), reach * (k as f64 * PI / 45.0).sin())).unzip();
            let mut circle = Series::line(cx, cy);
            circle.guide = true;
            circle.rgb = Some([0x9a, 0xa0, 0xad]);
            ax.series.push(circle);
            for v in &z {
                let (len, ang) = (v.abs(), v.im.atan2(v.re));
                let head = 0.1 * len.max(0.3 * reach);
                let tip = |da: f64| ((len - head) * 1.0, da);
                let (l, r) = (tip(0.12), tip(-0.12));
                let pt = |rad: f64, da: f64| (rad * (ang + da).cos(), rad * (ang + da).sin());
                let (pl, pr) = (pt(l.0, l.1 * reach / len.max(1e-12)), pt(r.0, r.1 * reach / len.max(1e-12)));
                ax.series.push(Series::line(vec![0.0, v.re, pl.0, v.re, pr.0], vec![0.0, v.im, pl.1, v.im, pr.1]));
            }
            ax.equal = true;
            ax.grid = true;
            Ok(Vec::new())
        }
        "freqs" => {
            let (b, a) = (arg_m(args, 0, f)?.data, arg_m(args, 1, f)?.data);
            let w = if args.len() > 2 { arg_m(args, 2, f)?.data } else { (0..200).map(|k| 10f64.powf(-2.0 + 4.0 * k as f64 / 199.0)).collect() };
            let h: Vec<C> = w.iter().map(|w| polyval_c(&b, c(0.0, *w)) / polyval_c(&a, c(0.0, *w))).collect();
            if nout == 0 {
                let ax = new_figure(it).axes_mut();
                ax.series.push(Series::line(w.clone(), h.iter().map(|v| v.abs()).collect()));
                ax.xlog = true;
                ax.ylog = true;
                ax.grid = true;
                ax.title = "Frequency Response".into();
                ax.xlabel = "Frequency (rad/s)".into();
                ax.ylabel = "Magnitude".into();
                return Ok(Vec::new());
            }
            let mut out = super::complex::CMatrix::new(1, h.len(), h);
            out.rows = 1;
            Ok(vec![Value::Cplx(out), Value::Num(Matrix::row(w))])
        }
        "pidtune" => {
            let g = need_sys(args, 0, f)?;
            let kind = arg_str(args, 1).unwrap_or_else(|| "PI".into()).to_uppercase();
            let (kp, ki, kd) = tune(&g, &kind)?;
            crate::control::warn(
                "pidtune: tuned by JeraMath's own rule (60 degrees of phase margin); the gains differ from those of other programs".into(),
            );
            Ok(vec![sysv(controller(kp, ki, kd)?), {
                let mut info = Fields::new();
                info.insert("Kp".into(), Value::scalar(kp));
                info.insert("Ki".into(), Value::scalar(ki));
                info.insert("Kd".into(), Value::scalar(kd));
                Value::Struct(Box::new(info))
            }])
        }
        "pidTuner" => Err("pidTuner: the interactive tuner isn't available; use C = pidtune(G, 'PID')".into()),
        "simulink" => {
            it.out.push_str("The block library is in the model editor (tab MODELO).\n");
            Ok(Vec::new())
        }
        "open_system" | "load_system" => {
            let name = arg_str(args, 0).ok_or(format!("{f}: which model?"))?;
            let key = model(it, &name)?.name.clone();
            if f == "open_system" {
                it.open_request = Some(key);
            }
            Ok(Vec::new())
        }
        "set_param" => {
            let path = arg_str(args, 0).ok_or("set_param: give 'model/Block', the parameter and its value")?;
            let model_name = path.split('/').next().unwrap_or(&path).to_string();
            for pair in args[1..].chunks(2) {
                let [Value::Str(k), v] = pair else { return Err("set_param: give pairs of a parameter and its value".into()) };
                let value = v.to_string();
                set_param(model(it, &model_name)?, &path, k, &value)?;
            }
            Ok(Vec::new())
        }
        "get_param" => {
            let path = arg_str(args, 0).ok_or("get_param: give 'model/Block' and the parameter")?;
            let key = arg_str(args, 1).ok_or("get_param: which parameter?")?;
            let (model_name, block_name) = path.split_once('/').ok_or("get_param: give 'model/Block'")?;
            let d = model(it, model_name)?;
            let b = d.blocks.iter().find(|b| b.name.eq_ignore_ascii_case(block_name)).ok_or(format!("get_param: no block '{block_name}'"))?;
            let i = b
                .kind
                .params()
                .iter()
                .position(|p| p.key.eq_ignore_ascii_case(&key) || p.label.eq_ignore_ascii_case(&key))
                .ok_or(format!("get_param: no parameter '{key}'"))?;
            Ok(vec![Value::Str(b.params[i].clone())])
        }
        "sim" => {
            let name = arg_str(args, 0).ok_or("sim: which model? as in sim('lazo_pid')")?;
            let mut d = model(it, &name)?.clone();
            for pair in args[1..].chunks(2) {
                let [Value::Str(k), v] = pair else { return Err("sim: give pairs of an option and its value".into()) };
                let own = d.name.clone();
                set_param(&mut d, &own, k, &v.to_string())?;
            }
            let res = crate::sim::simulate(&d, it).map_err(|e| format!("sim: {}", e.message))?;
            let mut out = Fields::new();
            out.insert("tout".into(), column_value(&res.t));
            for (k, sc) in res.scopes.iter().enumerate() {
                let mut m = Matrix::filled(res.t.len(), sc.signals.len(), 0.0);
                for (j, sig) in sc.signals.iter().enumerate() {
                    for (r, v) in sig.iter().enumerate().take(res.t.len()) {
                        m.set(r, j, *v);
                    }
                }
                if k == 0 {
                    out.insert("simout".into(), Value::Num(m.clone()));
                    out.insert("yout".into(), Value::Num(m.clone()));
                }
                out.insert(field_name(&sc.name), Value::Num(m));
            }
            Ok(vec![Value::Struct(Box::new(out))])
        }
        "linmod" | "linearize" => Err(format!("{f}: linearizing a block model isn't available yet; write the system with tf or ss")),
        _ => Err(format!("'{name}' is not defined")),
    }
}

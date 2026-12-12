//! Simulating a [`Diagram`]: parameters are evaluated in the script workspace, blocks are put in
//! an order where every block that passes its input straight through comes after its sources,
//! and the continuous states advance with fixed-step fourth-order Runge–Kutta.

use crate::diagram::{Block, Diagram, Kind, Port};
use crate::lti::Companion;
use crate::mlang::parser::Expr;
use crate::mlang::{Interp, Matrix, Value};

/// What one scope recorded: one row per signal, each as long as [`SimResult::t`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScopeTrace {
    pub block: u32,
    pub name: String,
    pub signals: Vec<Vec<f64>>,
    /// Every input comes from a sampled (discrete) block: draw as a staircase.
    pub discrete: bool,
}

/// The output of one block over the whole run, for the signal inspector.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockTrace {
    pub block: u32,
    pub name: String,
    pub values: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimResult {
    pub t: Vec<f64>,
    pub scopes: Vec<ScopeTrace>,
    /// Every non-scope block's output over time, in block order.
    pub traces: Vec<BlockTrace>,
}

/// A simulation error, tied to the block it is about when there is one (for the editor to mark).
#[derive(Clone, Debug, PartialEq)]
pub struct SimError {
    pub block: Option<u32>,
    pub message: String,
}

impl std::fmt::Display for SimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

fn err(block: &Block, message: impl Into<String>) -> SimError {
    SimError { block: Some(block.id), message: format!("{}: {}", block.name, message.into()) }
}

/// The relation a comparator tests between its two inputs.
#[derive(Clone, Copy)]
enum Rel {
    Gt,
    Ge,
    Lt,
    Le,
    Eq,
    Ne,
}

/// The boolean function a logic block applies to its inputs (nonzero means true).
#[derive(Clone, Copy)]
enum Logic {
    And,
    Or,
    Not,
    Xor,
    Nand,
    Nor,
}

/// How a rounding block maps its input to an integer.
#[derive(Clone, Copy)]
enum Round {
    Floor,
    Ceil,
    Nearest,
    Trunc,
}

/// A block with its parameters turned into numbers.
enum Op {
    Constant(f64),
    Step {
        time: f64,
        initial: f64,
        final_: f64,
    },
    Ramp {
        slope: f64,
        start: f64,
    },
    Sine {
        amp: f64,
        w: f64,
        phase: f64,
        bias: f64,
    },
    Pulse {
        amp: f64,
        period: f64,
        high: f64,
    },
    Clock,
    Gain(f64),
    Sum(Vec<f64>),
    Product,
    Function(Box<Expr>),
    Integrator {
        x0: f64,
    },
    Derivative,
    Lti(Companion),
    Delay {
        delay: f64,
        initial: f64,
    },
    Saturation {
        lo: f64,
        hi: f64,
    },
    Abs,
    Sign,
    DeadZone {
        lo: f64,
        hi: f64,
    },
    Quantizer {
        step: f64,
    },
    Bias {
        offset: f64,
    },
    /// `true` keeps the largest input, `false` the smallest.
    MinMax {
        want_max: bool,
    },
    /// On–off output with hysteresis: switches at `on`/`off`, holds in between.
    Relay {
        on: f64,
        off: f64,
        on_val: f64,
        off_val: f64,
    },
    /// Limits how fast the output may change (slope per second), up and down.
    RateLimiter {
        rising: f64,
        falling: f64,
        initial: f64,
    },
    /// Forward-Euler accumulator sampled every `ts`.
    DiscreteIntegrator {
        ts: f64,
        initial: f64,
    },
    /// Piecewise-linear curve: input mapped through breakpoints `xs` to values `ys`.
    Lookup {
        xs: Vec<f64>,
        ys: Vec<f64>,
    },
    /// Passes input 0 when the control (input 1) reaches `threshold`, else input 2.
    Switch {
        threshold: f64,
    },
    /// Reproducible uniform noise in `[mean-amplitude, mean+amplitude)`, sampled every `ts`.
    Noise {
        mean: f64,
        amplitude: f64,
        ts: f64,
        seed: u64,
    },
    /// Sum of each input times its weight.
    WeightedSum {
        weights: Vec<f64>,
    },
    /// Mechanical play: the output only moves once the input leaves a band of half-width `half`.
    Backlash {
        half: f64,
        initial: f64,
    },
    /// Backward difference `(u[k] - u[k-1]) / ts`, sampled every `ts`.
    DiscreteDerivative {
        ts: f64,
    },
    /// Bilinear surface: inputs x and y mapped through `z` (column-major, `ys.len()` rows).
    Lookup2D {
        xs: Vec<f64>,
        ys: Vec<f64>,
        z: Vec<f64>,
    },
    /// Reproducible two-level pseudo-random pulses, a fresh draw every `ts`.
    RandomPulses {
        low: f64,
        high: f64,
        ts: f64,
        seed: u64,
    },
    /// Transport delay whose delay time comes from the second input (0..=`max`).
    VarDelay {
        max: f64,
        initial: f64,
    },
    /// Integrator whose output is clamped to `[lo, hi]`, with anti-windup (stops integrating
    /// outward at a limit).
    LimitedIntegrator {
        x0: f64,
        lo: f64,
        hi: f64,
    },
    /// Compares its two inputs, giving 1.0 or 0.0.
    Comparator {
        rel: Rel,
    },
    /// A boolean function of its inputs (nonzero means true), giving 1.0 or 0.0.
    LogicGate {
        op: Logic,
    },
    /// Sine whose angular frequency sweeps linearly from `f0` to `f1` over `dur`, then holds `f1`.
    Chirp {
        amp: f64,
        f0: f64,
        f1: f64,
        dur: f64,
    },
    /// First-order discrete low-pass `y = alpha*u + (1-alpha)*y_prev`, sampled every `ts`.
    Ema {
        alpha: f64,
        ts: f64,
    },
    /// Holds the first input, re-sampling it whenever the second input rises through zero.
    TrigHold {
        initial: f64,
    },
    /// Average of the last `n` input samples, sampled every `ts`.
    MovingAverage {
        n: usize,
        ts: f64,
    },
    /// Rounds the input to an integer by `mode`.
    Rounding {
        mode: Round,
    },
    /// Gives 1.0 on the step where the input crosses zero, else 0.0.
    ZeroCross,
    Scope,
    /// Sampled blocks: they act at multiples of `ts` and hold their output in between.
    Zoh {
        ts: f64,
    },
    UnitDelay {
        ts: f64,
        initial: f64,
    },
    DiscreteLti {
        sys: Companion,
        ts: f64,
    },
}

struct Node {
    block: Block,
    op: Op,
    /// Where each input comes from: (node index, output port).
    inputs: Vec<(usize, usize)>,
    /// First continuous state in the shared state vector.
    state_at: usize,
    states: usize,
    /// The output depends on the input at the same instant.
    feedthrough: bool,
}

fn scalar_param(it: &mut Interp, b: &Block, key: &str) -> Result<f64, SimError> {
    let src = b.param(key);
    let m = it.eval_str(src).map_err(|e| err(b, format!("parameter '{key}' = {src}: {e}")))?;
    if m.len() != 1 {
        return Err(err(b, format!("parameter '{key}' must be one number, not a {}x{} matrix", m.rows, m.cols)));
    }
    if !m.data[0].is_finite() {
        return Err(err(b, format!("parameter '{key}' is not a finite number")));
    }
    Ok(m.data[0])
}

fn vector_param(it: &mut Interp, b: &Block, key: &str) -> Result<Vec<f64>, SimError> {
    let src = b.param(key);
    let m: Matrix = it.eval_str(src).map_err(|e| err(b, format!("parameter '{key}' = {src}: {e}")))?;
    if !m.is_vector() && !m.is_empty() {
        return Err(err(b, format!("parameter '{key}' must be a row of coefficients")));
    }
    Ok(m.data)
}

fn matrix_param(it: &mut Interp, b: &Block, key: &str) -> Result<(usize, usize, Vec<f64>), SimError> {
    let src = b.param(key);
    let m: Matrix = it.eval_str(src).map_err(|e| err(b, format!("parameter '{key}' = {src}: {e}")))?;
    Ok((m.rows, m.cols, m.data))
}

/// The lower breakpoint index and the fraction within that segment, clamped to the ends.
fn segment(bp: &[f64], v: f64) -> (usize, f64) {
    let n = bp.len();
    if v <= bp[0] {
        return (0, 0.0);
    }
    if v >= bp[n - 1] {
        return (n - 2, 1.0);
    }
    let mut i = 0;
    while i + 1 < n && bp[i + 1] < v {
        i += 1;
    }
    (i, (v - bp[i]) / (bp[i + 1] - bp[i]))
}

/// Bilinear interpolation of `(x, y)` over a surface `z` stored column-major with `ys.len()` rows.
fn lookup_2d(xs: &[f64], ys: &[f64], z: &[f64], x: f64, y: f64) -> f64 {
    let ny = ys.len();
    let (ix, tx) = segment(xs, x);
    let (iy, ty) = segment(ys, y);
    let at = |cx: usize, cy: usize| z[cx * ny + cy];
    let lo = at(ix, iy) + tx * (at(ix + 1, iy) - at(ix, iy));
    let hi = at(ix, iy + 1) + tx * (at(ix + 1, iy + 1) - at(ix, iy + 1));
    lo + ty * (hi - lo)
}

fn sample_time(it: &mut Interp, b: &Block) -> Result<f64, SimError> {
    let ts = scalar_param(it, b, "ts")?;
    if ts <= 0.0 {
        return Err(err(b, "the sample time must be positive"));
    }
    Ok(ts)
}

/// Linear interpolation of `x` over the breakpoints `xs` (strictly increasing) to `ys`,
/// clamped to the end values outside the range. `xs` and `ys` have equal length ≥ 2.
fn lookup_1d(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    let n = xs.len();
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[n - 1] {
        return ys[n - 1];
    }
    let mut i = 0;
    while i + 1 < n && xs[i + 1] < x {
        i += 1;
    }
    let t = (x - xs[i]) / (xs[i + 1] - xs[i]);
    ys[i] + t * (ys[i + 1] - ys[i])
}

/// A reproducible uniform draw in `[0, 1)` from `(seed, node, index)` via splitmix64,
/// so a noise block gives the same sequence every run and differs between blocks.
fn unit_noise(seed: u64, node: usize, index: u64) -> f64 {
    let mut z = seed
        .wrapping_add((node as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(index.wrapping_mul(0xD1B5_4A32_D192_ED03))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

fn compile(it: &mut Interp, b: &Block) -> Result<(Op, usize, bool), SimError> {
    Ok(match b.kind {
        Kind::Constant => (Op::Constant(scalar_param(it, b, "value")?), 0, false),
        Kind::Step => (
            Op::Step { time: scalar_param(it, b, "time")?, initial: scalar_param(it, b, "initial")?, final_: scalar_param(it, b, "final")? },
            0,
            false,
        ),
        Kind::Ramp => (Op::Ramp { slope: scalar_param(it, b, "slope")?, start: scalar_param(it, b, "start")? }, 0, false),
        Kind::Sine => (
            Op::Sine {
                amp: scalar_param(it, b, "amplitude")?,
                w: scalar_param(it, b, "frequency")?,
                phase: scalar_param(it, b, "phase")?,
                bias: scalar_param(it, b, "bias")?,
            },
            0,
            false,
        ),
        Kind::Pulse => {
            let period = scalar_param(it, b, "period")?;
            if period <= 0.0 {
                return Err(err(b, "the period must be positive"));
            }
            let duty = scalar_param(it, b, "duty")?.clamp(0.0, 100.0);
            (Op::Pulse { amp: scalar_param(it, b, "amplitude")?, period, high: period * duty / 100.0 }, 0, false)
        }
        Kind::Clock => (Op::Clock, 0, false),
        Kind::Gain => (Op::Gain(scalar_param(it, b, "gain")?), 0, true),
        Kind::Sum => (Op::Sum(b.signs()), 0, true),
        Kind::Product => (Op::Product, 0, true),
        Kind::Function => {
            let e = Interp::parse_expr(b.param("expr")).map_err(|e| err(b, format!("expression: {e}")))?;
            (Op::Function(Box::new(e)), 0, true)
        }
        Kind::Integrator => (Op::Integrator { x0: scalar_param(it, b, "initial")? }, 1, false),
        Kind::Derivative => (Op::Derivative, 0, false),
        Kind::TransferFn => {
            let num = vector_param(it, b, "num")?;
            let den = vector_param(it, b, "den")?;
            let sys = Companion::from_tf(&num, &den).map_err(|e| err(b, e))?;
            let n = sys.order();
            let ft = sys.feedthrough();
            (Op::Lti(sys), n, ft)
        }
        Kind::Pid => {
            // Kp + Ki/s + Kd·N·s/(s+N) = (a s² + b s + c) / (s² + N s), with
            // a = Kp + Kd·N, b = Kp·N + Ki, c = Ki·N.
            let (kp, ki, kd, n) = (scalar_param(it, b, "kp")?, scalar_param(it, b, "ki")?, scalar_param(it, b, "kd")?, scalar_param(it, b, "n")?);
            if n <= 0.0 {
                return Err(err(b, "the derivative filter N must be positive"));
            }
            let sys = Companion::from_tf(&[kp + kd * n, kp * n + ki, ki * n], &[1.0, n, 0.0]).map_err(|e| err(b, e))?;
            let order = sys.order();
            let ft = sys.feedthrough();
            (Op::Lti(sys), order, ft)
        }
        Kind::Delay => {
            let delay = scalar_param(it, b, "delay")?;
            if delay < 0.0 {
                return Err(err(b, "the delay can't be negative"));
            }
            (Op::Delay { delay, initial: scalar_param(it, b, "initial")? }, 0, false)
        }
        Kind::Saturation => {
            let hi = scalar_param(it, b, "upper")?;
            let lo = scalar_param(it, b, "lower")?;
            if lo > hi {
                return Err(err(b, "the lower limit is above the upper limit"));
            }
            (Op::Saturation { lo, hi }, 0, true)
        }
        Kind::Abs => (Op::Abs, 0, true),
        Kind::Sign => (Op::Sign, 0, true),
        Kind::DeadZone => {
            let hi = scalar_param(it, b, "upper")?;
            let lo = scalar_param(it, b, "lower")?;
            if lo > hi {
                return Err(err(b, "the lower limit is above the upper limit"));
            }
            (Op::DeadZone { lo, hi }, 0, true)
        }
        Kind::Quantizer => {
            let step = scalar_param(it, b, "step")?;
            if step <= 0.0 {
                return Err(err(b, "the quantization interval must be positive"));
            }
            (Op::Quantizer { step }, 0, true)
        }
        Kind::Bias => (Op::Bias { offset: scalar_param(it, b, "bias")? }, 0, true),
        Kind::MinMax => {
            let op = b.param("op").trim().to_lowercase();
            let want_max = match op.as_str() {
                "max" | "máx" | "max." | "mayor" => true,
                "min" | "mín" | "min." | "menor" => false,
                _ => return Err(err(b, "the function must be min or max")),
            };
            (Op::MinMax { want_max }, 0, true)
        }
        Kind::Relay => {
            let on = scalar_param(it, b, "on")?;
            let off = scalar_param(it, b, "off")?;
            if on < off {
                return Err(err(b, "the switch-on point must not be below the switch-off point"));
            }
            (Op::Relay { on, off, on_val: scalar_param(it, b, "on_val")?, off_val: scalar_param(it, b, "off_val")? }, 0, true)
        }
        Kind::RateLimiter => {
            let rising = scalar_param(it, b, "rising")?;
            let falling = scalar_param(it, b, "falling")?;
            if rising < 0.0 {
                return Err(err(b, "the rising slope limit can't be negative"));
            }
            if falling > 0.0 {
                return Err(err(b, "the falling slope limit can't be positive"));
            }
            (Op::RateLimiter { rising, falling, initial: scalar_param(it, b, "initial")? }, 0, true)
        }
        Kind::DiscreteIntegrator => (Op::DiscreteIntegrator { ts: sample_time(it, b)?, initial: scalar_param(it, b, "initial")? }, 0, false),
        Kind::Lookup => {
            let xs = vector_param(it, b, "x")?;
            let ys = vector_param(it, b, "y")?;
            if xs.len() < 2 {
                return Err(err(b, "the lookup table needs at least two points"));
            }
            if xs.len() != ys.len() {
                return Err(err(b, "the input and output lists must be the same length"));
            }
            if xs.windows(2).any(|w| w[1] <= w[0]) {
                return Err(err(b, "the input points must be strictly increasing"));
            }
            (Op::Lookup { xs, ys }, 0, true)
        }
        Kind::Switch => (Op::Switch { threshold: scalar_param(it, b, "threshold")? }, 0, true),
        Kind::Noise => {
            let amplitude = scalar_param(it, b, "amplitude")?;
            if amplitude < 0.0 {
                return Err(err(b, "the amplitude can't be negative"));
            }
            let seed = scalar_param(it, b, "seed")?;
            (Op::Noise { mean: scalar_param(it, b, "mean")?, amplitude, ts: sample_time(it, b)?, seed: seed as i64 as u64 }, 0, true)
        }
        Kind::WeightedSum => {
            let weights = vector_param(it, b, "weights")?;
            if weights.is_empty() {
                return Err(err(b, "give at least one weight"));
            }
            (Op::WeightedSum { weights }, 0, true)
        }
        Kind::Backlash => {
            let width = scalar_param(it, b, "width")?;
            if width < 0.0 {
                return Err(err(b, "the play width can't be negative"));
            }
            (Op::Backlash { half: width / 2.0, initial: scalar_param(it, b, "initial")? }, 0, true)
        }
        Kind::DiscreteDerivative => (Op::DiscreteDerivative { ts: sample_time(it, b)? }, 0, true),
        Kind::Lookup2D => {
            let xs = vector_param(it, b, "x")?;
            let ys = vector_param(it, b, "y")?;
            let (rows, cols, z) = matrix_param(it, b, "z")?;
            if xs.len() < 2 || ys.len() < 2 {
                return Err(err(b, "give at least two points on each axis"));
            }
            if xs.windows(2).any(|w| w[1] <= w[0]) || ys.windows(2).any(|w| w[1] <= w[0]) {
                return Err(err(b, "the axis points must be strictly increasing"));
            }
            if rows != ys.len() || cols != xs.len() {
                return Err(err(b, "the matrix must have one row per y point and one column per x point"));
            }
            (Op::Lookup2D { xs, ys, z }, 0, true)
        }
        Kind::RandomPulses => {
            let seed = scalar_param(it, b, "seed")?;
            (
                Op::RandomPulses {
                    low: scalar_param(it, b, "low")?,
                    high: scalar_param(it, b, "high")?,
                    ts: sample_time(it, b)?,
                    seed: seed as i64 as u64,
                },
                0,
                true,
            )
        }
        Kind::VarDelay => {
            let max = scalar_param(it, b, "max")?;
            if max < 0.0 {
                return Err(err(b, "the maximum delay can't be negative"));
            }
            (Op::VarDelay { max, initial: scalar_param(it, b, "initial")? }, 0, false)
        }
        Kind::LimitedIntegrator => {
            let lo = scalar_param(it, b, "lower")?;
            let hi = scalar_param(it, b, "upper")?;
            if lo >= hi {
                return Err(err(b, "the lower limit must be below the upper limit"));
            }
            (Op::LimitedIntegrator { x0: scalar_param(it, b, "initial")?, lo, hi }, 1, false)
        }
        Kind::Comparator => {
            let rel = match b.param("op").trim() {
                ">" => Rel::Gt,
                ">=" | "≥" => Rel::Ge,
                "<" => Rel::Lt,
                "<=" | "≤" => Rel::Le,
                "==" | "=" => Rel::Eq,
                "!=" | "≠" | "~=" => Rel::Ne,
                _ => return Err(err(b, "the relation must be >, >=, <, <=, == or !=")),
            };
            (Op::Comparator { rel }, 0, true)
        }
        Kind::LogicOp => {
            let op = match b.param("op").trim().to_lowercase().as_str() {
                "and" | "y" => Logic::And,
                "or" | "o" => Logic::Or,
                "not" | "no" => Logic::Not,
                "xor" => Logic::Xor,
                "nand" => Logic::Nand,
                "nor" => Logic::Nor,
                _ => return Err(err(b, "the operation must be and, or, not, xor, nand or nor")),
            };
            (Op::LogicGate { op }, 0, true)
        }
        Kind::Chirp => {
            let dur = scalar_param(it, b, "dur")?;
            if dur <= 0.0 {
                return Err(err(b, "the sweep duration must be positive"));
            }
            (Op::Chirp { amp: scalar_param(it, b, "amplitude")?, f0: scalar_param(it, b, "f0")?, f1: scalar_param(it, b, "f1")?, dur }, 0, true)
        }
        Kind::Ema => {
            let alpha = scalar_param(it, b, "alpha")?;
            if !(0.0..=1.0).contains(&alpha) {
                return Err(err(b, "the smoothing factor must be between 0 and 1"));
            }
            (Op::Ema { alpha, ts: sample_time(it, b)? }, 0, true)
        }
        Kind::TrigHold => (Op::TrigHold { initial: scalar_param(it, b, "initial")? }, 0, true),
        Kind::MovingAverage => {
            let n = b.param("window").trim().parse::<usize>().unwrap_or(0);
            if n < 1 {
                return Err(err(b, "the window must be at least one sample"));
            }
            (Op::MovingAverage { n, ts: sample_time(it, b)? }, 0, true)
        }
        Kind::Rounding => {
            let mode = match b.param("mode").trim().to_lowercase().as_str() {
                "piso" | "floor" | "suelo" => Round::Floor,
                "techo" | "ceil" => Round::Ceil,
                "redondeo" | "round" | "redondear" => Round::Nearest,
                "truncado" | "trunc" | "truncar" => Round::Trunc,
                _ => return Err(err(b, "the mode must be piso, techo, redondeo or truncado")),
            };
            (Op::Rounding { mode }, 0, true)
        }
        Kind::ZeroCross => (Op::ZeroCross, 0, true),
        Kind::Scope => (Op::Scope, 0, true),
        Kind::ZeroOrderHold => (Op::Zoh { ts: sample_time(it, b)? }, 0, true),
        Kind::UnitDelay => (Op::UnitDelay { ts: sample_time(it, b)?, initial: scalar_param(it, b, "initial")? }, 0, false),
        Kind::DiscreteTf => {
            let num = vector_param(it, b, "num")?;
            let den = vector_param(it, b, "den")?;
            let sys = Companion::from_tf(&num, &den).map_err(|e| err(b, e))?;
            let ft = sys.feedthrough();
            (Op::DiscreteLti { sys, ts: sample_time(it, b)? }, 0, ft)
        }
        Kind::LtiSystem => {
            let src = b.param("sys");
            let v = it.eval_value(src).map_err(|e| err(b, format!("{src}: {e}")))?;
            let sys = match v {
                Value::Sys(s) => *s,
                Value::Num(m) if m.len() == 1 => crate::control::Sys::gain(m.data[0], 0.0),
                other => return Err(err(b, format!("{src} is a {}, not a system (tf, zpk or ss)", other.type_name()))),
            };
            if !sys.is_siso() {
                return Err(err(b, "the system must have one input and one output (take one with G(i,j))"));
            }
            if sys.delay != 0.0 {
                return Err(err(b, "the system has a delay: add a Delay block, or use pade(G, n)"));
            }
            let (num, den) = sys.tf_data().map_err(|e| err(b, e))?;
            let comp = Companion::from_tf(&num, &den).map_err(|e| err(b, e))?;
            let ft = comp.feedthrough();
            if sys.is_discrete() {
                let ts = if sys.ts > 0.0 { sys.ts } else { return Err(err(b, "a discrete system needs its sample time")) };
                (Op::DiscreteLti { sys: comp, ts }, 0, ft)
            } else {
                let n = comp.order();
                (Op::Lti(comp), n, ft)
            }
        }
    })
}

/// Workspace variable names for scope data: the scope's name if it is a valid identifier.
pub fn var_name(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, 'x');
    }
    s
}

pub struct Simulation {
    nodes: Vec<Node>,
    order: Vec<usize>,
    n_states: usize,
    /// Derivative blocks: (previous input, previous time) and the held output.
    deriv_mem: Vec<Option<(f64, f64)>>,
    deriv_out: Vec<f64>,
    /// Delay blocks: (time, input) history.
    history: Vec<Vec<(f64, f64)>>,
    /// Sampled blocks: their states, held outputs and the index of their next sample.
    dstate: Vec<Vec<f64>>,
    held: Vec<f64>,
    next_hit: Vec<u64>,
    /// True while the outputs computed are those of a recorded step (not a Runge–Kutta stage).
    major: bool,
    /// The fixed step `h`, so blocks that limit a rate know the time between major steps.
    step: f64,
}

impl Simulation {
    pub fn new(d: &Diagram, it: &mut Interp) -> Result<Self, SimError> {
        if d.blocks.is_empty() {
            return Err(SimError { block: None, message: "the diagram is empty: add blocks from the palette".into() });
        }
        let mut nodes = Vec::with_capacity(d.blocks.len());
        let mut n_states = 0;
        for b in &d.blocks {
            let (op, states, feedthrough) = compile(it, b)?;
            nodes.push(Node { block: b.clone(), op, inputs: Vec::new(), state_at: n_states, states, feedthrough });
            n_states += states;
        }
        let index_of = |id: u32| d.blocks.iter().position(|b| b.id == id);
        for (k, b) in d.blocks.iter().enumerate() {
            for port in 0..b.inputs() {
                let src = d.source_of(Port { block: b.id, port }).and_then(|p| index_of(p.block).map(|i| (i, p.port)));
                match src {
                    Some(s) => nodes[k].inputs.push(s),
                    None => return Err(err(b, format!("input {} is not connected", port + 1))),
                }
            }
        }
        let order = Self::order(&nodes)?;
        let n = nodes.len();
        let dstate = nodes
            .iter()
            .map(|nd| match &nd.op {
                Op::DiscreteLti { sys, .. } => vec![0.0; sys.order()],
                Op::UnitDelay { initial, .. } => vec![*initial],
                Op::DiscreteIntegrator { initial, .. } => vec![*initial],
                Op::DiscreteDerivative { .. } => vec![0.0],
                Op::TrigHold { .. } => vec![0.0],
                Op::MovingAverage { n, .. } => vec![0.0; *n],
                Op::ZeroCross => vec![0.0],
                _ => Vec::new(),
            })
            .collect();
        let held = nodes
            .iter()
            .map(|nd| match &nd.op {
                Op::UnitDelay { initial, .. } => *initial,
                Op::Relay { off_val, .. } => *off_val,
                Op::RateLimiter { initial, .. } => *initial,
                Op::DiscreteIntegrator { initial, .. } => *initial,
                Op::Noise { mean, .. } => *mean,
                Op::Backlash { initial, .. } => *initial,
                Op::RandomPulses { low, .. } => *low,
                Op::TrigHold { initial } => *initial,
                _ => 0.0,
            })
            .collect();
        Ok(Self {
            nodes,
            order,
            n_states,
            deriv_mem: vec![None; n],
            deriv_out: vec![0.0; n],
            history: vec![Vec::new(); n],
            dstate,
            held,
            next_hit: vec![0; n],
            major: false,
            step: 0.0,
        })
    }

    /// Kahn's algorithm over the links into blocks with direct feedthrough.
    fn order(nodes: &[Node]) -> Result<Vec<usize>, SimError> {
        let n = nodes.len();
        let mut indeg = vec![0usize; n];
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (k, node) in nodes.iter().enumerate() {
            if node.feedthrough {
                for &(src, _) in &node.inputs {
                    indeg[k] += 1;
                    next[src].push(k);
                }
            }
        }
        let mut queue: Vec<usize> = (0..n).filter(|&k| indeg[k] == 0).collect();
        let mut order = Vec::with_capacity(n);
        while let Some(k) = queue.pop() {
            order.push(k);
            for &m in &next[k] {
                indeg[m] -= 1;
                if indeg[m] == 0 {
                    queue.push(m);
                }
            }
        }
        if order.len() < n {
            let stuck = (0..n).find(|&k| indeg[k] > 0).unwrap_or(0);
            return Err(SimError {
                block: Some(nodes[stuck].block.id),
                message: format!(
                    "algebraic loop through {}: every path in a feedback loop needs an integrator, a strictly proper transfer function, a delay or a derivative",
                    nodes[stuck].block.name
                ),
            });
        }
        Ok(order)
    }

    fn initial_state(&self) -> Vec<f64> {
        let mut x = vec![0.0; self.n_states];
        for node in &self.nodes {
            if let Op::Integrator { x0 } = node.op {
                x[node.state_at] = x0;
            }
            if let Op::LimitedIntegrator { x0, lo, hi } = node.op {
                x[node.state_at] = x0.clamp(lo, hi);
            }
        }
        x
    }

    fn delayed(&self, k: usize, t: f64, delay: f64, initial: f64) -> f64 {
        let h = &self.history[k];
        let target = t - delay;
        if h.is_empty() || target < h[0].0 {
            return initial;
        }
        // The history is in time order: find the samples around the target.
        let i = h.partition_point(|(tt, _)| *tt <= target);
        if i >= h.len() {
            return h[h.len() - 1].1;
        }
        if i == 0 {
            return h[0].1;
        }
        let (t0, u0) = h[i - 1];
        let (t1, u1) = h[i];
        if t1 == t0 { u1 } else { u0 + (u1 - u0) * (target - t0) / (t1 - t0) }
    }

    /// Every block's output at time `t` for the states `x`.
    fn outputs(&mut self, it: &mut Interp, t: f64, x: &[f64], y: &mut [f64]) -> Result<(), SimError> {
        for idx in 0..self.order.len() {
            let k = self.order[idx];
            let node = &self.nodes[k];
            let u = |i: usize| -> f64 { node.inputs.get(i).map_or(0.0, |&(s, _)| y[s]) };
            let x0 = &x[node.state_at..node.state_at + node.states];
            let v = match &node.op {
                Op::Constant(c) => *c,
                Op::Step { time, initial, final_ } => {
                    if t >= *time {
                        *final_
                    } else {
                        *initial
                    }
                }
                Op::Ramp { slope, start } => {
                    if t >= *start {
                        slope * (t - start)
                    } else {
                        0.0
                    }
                }
                Op::Sine { amp, w, phase, bias } => amp * (w * t + phase).sin() + bias,
                Op::Pulse { amp, period, high } => {
                    if t.rem_euclid(*period) < *high {
                        *amp
                    } else {
                        0.0
                    }
                }
                Op::Clock => t,
                Op::Gain(g) => g * u(0),
                Op::Sum(signs) => signs.iter().enumerate().map(|(i, s)| s * u(i)).sum(),
                Op::Product => (0..node.inputs.len()).map(u).product(),
                Op::Function(e) => {
                    it.set("u", Value::scalar(u(0)));
                    it.set("t", Value::scalar(t));
                    match it.eval_expr(e) {
                        Ok(Value::Num(m)) if m.len() == 1 => m.data[0],
                        Ok(_) => return Err(err(&node.block, "the expression must give one number")),
                        Err(e) => return Err(err(&node.block, e)),
                    }
                }
                Op::Integrator { .. } => x0[0],
                Op::Derivative => self.deriv_out[k],
                Op::Lti(sys) => sys.output(x0, if sys.feedthrough() { u(0) } else { 0.0 }),
                Op::Delay { delay, initial } => self.delayed(k, t, *delay, *initial),
                Op::Saturation { lo, hi } => u(0).clamp(*lo, *hi),
                Op::Abs => u(0).abs(),
                Op::Sign => {
                    let x = u(0);
                    if x > 0.0 {
                        1.0
                    } else if x < 0.0 {
                        -1.0
                    } else {
                        0.0
                    }
                }
                Op::DeadZone { lo, hi } => {
                    let x = u(0);
                    if x > *hi {
                        x - hi
                    } else if x < *lo {
                        x - lo
                    } else {
                        0.0
                    }
                }
                Op::Quantizer { step } => (u(0) / step).round() * step,
                Op::Bias { offset } => u(0) + offset,
                Op::MinMax { want_max } => {
                    let n = node.inputs.len().max(1);
                    let mut acc = u(0);
                    for i in 1..n {
                        acc = if *want_max { acc.max(u(i)) } else { acc.min(u(i)) };
                    }
                    acc
                }
                Op::Relay { on, off, on_val, off_val } => {
                    if self.major {
                        let x = u(0);
                        self.held[k] = if x >= *on {
                            *on_val
                        } else if x <= *off {
                            *off_val
                        } else {
                            self.held[k]
                        };
                    }
                    self.held[k]
                }
                Op::RateLimiter { rising, falling, .. } => {
                    if self.major {
                        let prev = self.held[k];
                        let up = prev + rising * self.step;
                        let down = prev + falling * self.step;
                        self.held[k] = u(0).clamp(down, up);
                    }
                    self.held[k]
                }
                Op::Lookup { xs, ys } => lookup_1d(xs, ys, u(0)),
                Op::Switch { threshold } => {
                    if u(1) >= *threshold {
                        u(0)
                    } else {
                        u(2)
                    }
                }
                Op::WeightedSum { weights } => weights.iter().enumerate().map(|(i, w)| w * u(i)).sum(),
                Op::Lookup2D { xs, ys, z } => lookup_2d(xs, ys, z, u(0), u(1)),
                Op::VarDelay { max, initial } => self.delayed(k, t, u(1).clamp(0.0, *max), *initial),
                Op::Chirp { amp, f0, f1, dur } => {
                    let phase = if t <= *dur { f0 * t + (f1 - f0) / (2.0 * dur) * t * t } else { dur * (f0 + f1) / 2.0 + f1 * (t - dur) };
                    amp * phase.sin()
                }
                Op::Rounding { mode } => {
                    let x = u(0);
                    match mode {
                        Round::Floor => x.floor(),
                        Round::Ceil => x.ceil(),
                        Round::Nearest => x.round(),
                        Round::Trunc => x.trunc(),
                    }
                }
                Op::ZeroCross => {
                    if self.major {
                        let prev = self.dstate[k][0];
                        let cur = u(0);
                        let crossed = (prev < 0.0 && cur >= 0.0) || (prev > 0.0 && cur <= 0.0);
                        self.held[k] = if crossed && prev != 0.0 { 1.0 } else { 0.0 };
                        self.dstate[k][0] = cur;
                    }
                    self.held[k]
                }
                Op::TrigHold { .. } => {
                    if self.major {
                        let trig = u(1);
                        if self.dstate[k][0] <= 0.0 && trig > 0.0 {
                            self.held[k] = u(0);
                        }
                        self.dstate[k][0] = trig;
                    }
                    self.held[k]
                }
                Op::LimitedIntegrator { lo, hi, .. } => x0[0].clamp(*lo, *hi),
                Op::Comparator { rel } => {
                    let (a, b) = (u(0), u(1));
                    let hit = match rel {
                        Rel::Gt => a > b,
                        Rel::Ge => a >= b,
                        Rel::Lt => a < b,
                        Rel::Le => a <= b,
                        Rel::Eq => a == b,
                        Rel::Ne => a != b,
                    };
                    if hit { 1.0 } else { 0.0 }
                }
                Op::LogicGate { op } => {
                    let n = node.inputs.len().max(1);
                    let on = |i: usize| u(i) != 0.0;
                    let r = match op {
                        Logic::And => (0..n).all(on),
                        Logic::Or => (0..n).any(on),
                        Logic::Not => !on(0),
                        Logic::Xor => (0..n).filter(|&i| on(i)).count() % 2 == 1,
                        Logic::Nand => !(0..n).all(on),
                        Logic::Nor => !(0..n).any(on),
                    };
                    if r { 1.0 } else { 0.0 }
                }
                Op::Backlash { half, .. } => {
                    if self.major {
                        let x = u(0);
                        let y = self.held[k];
                        self.held[k] = if x > y + half {
                            x - half
                        } else if x < y - half {
                            x + half
                        } else {
                            y
                        };
                    }
                    self.held[k]
                }
                Op::Scope => 0.0,
                Op::Zoh { ts }
                | Op::UnitDelay { ts, .. }
                | Op::DiscreteLti { ts, .. }
                | Op::DiscreteIntegrator { ts, .. }
                | Op::Noise { ts, .. }
                | Op::RandomPulses { ts, .. }
                | Op::Ema { ts, .. }
                | Op::MovingAverage { ts, .. }
                | Op::DiscreteDerivative { ts } => {
                    let ts = *ts;
                    let hit = self.major && t + 1e-9 * ts.max(1.0) >= self.next_hit[k] as f64 * ts;
                    if hit {
                        let uk = u(0);
                        let out = match &node.op {
                            Op::Zoh { .. } => uk,
                            Op::UnitDelay { .. } => self.dstate[k][0],
                            Op::DiscreteLti { sys, .. } => sys.output(&self.dstate[k], uk),
                            Op::DiscreteIntegrator { .. } => self.dstate[k][0],
                            Op::Noise { mean, amplitude, seed, .. } => mean + amplitude * (2.0 * unit_noise(*seed, k, self.next_hit[k]) - 1.0),
                            Op::RandomPulses { low, high, seed, .. } => {
                                if unit_noise(*seed, k, self.next_hit[k]) < 0.5 {
                                    *low
                                } else {
                                    *high
                                }
                            }
                            Op::Ema { alpha, .. } => alpha * uk + (1.0 - alpha) * self.held[k],
                            Op::MovingAverage { n, .. } => self.dstate[k].iter().sum::<f64>() / *n as f64,
                            Op::DiscreteDerivative { ts } => (uk - self.dstate[k][0]) / ts,
                            _ => 0.0,
                        };
                        self.held[k] = out;
                    }
                    self.held[k]
                }
            };
            if !v.is_finite() {
                return Err(err(
                    &node.block,
                    format!("the signal became {} at t = {t:.4} s (it diverged?)", if v.is_nan() { "NaN" } else { "infinite" }),
                ));
            }
            y[k] = v;
        }
        Ok(())
    }

    fn derivatives(&self, y: &[f64], x: &[f64], dx: &mut [f64]) {
        for node in &self.nodes {
            let u = node.inputs.first().map_or(0.0, |&(s, _)| y[s]);
            match &node.op {
                Op::Integrator { .. } => dx[node.state_at] = u,
                Op::LimitedIntegrator { lo, hi, .. } => {
                    let s = x[node.state_at];
                    // Anti-windup: don't integrate further once the state is pushing past a limit.
                    dx[node.state_at] = if (s >= *hi && u > 0.0) || (s <= *lo && u < 0.0) { 0.0 } else { u };
                }
                Op::Lti(sys) => {
                    let r = node.state_at..node.state_at + node.states;
                    sys.derivative(&x[r.clone()], u, &mut dx[r]);
                }
                _ => {}
            }
        }
    }

    /// Runs from 0 to `t_end` with step `h`, recording every scope at every step.
    pub fn run(&mut self, it: &mut Interp, t_end: f64, h: f64) -> Result<SimResult, SimError> {
        if !h.is_finite() || !t_end.is_finite() || h <= 0.0 || t_end <= 0.0 {
            return Err(SimError { block: None, message: "the final time and the step must be positive numbers".into() });
        }
        let steps = (t_end / h).round() as usize;
        if steps > 1_000_000 {
            return Err(SimError { block: None, message: format!("{steps} steps is too many: make the step larger or the time shorter") });
        }
        self.step = h;
        let n = self.nodes.len();
        let mut x = self.initial_state();
        let ns = self.n_states;
        let (mut k1, mut k2, mut k3, mut k4, mut tmp) = (vec![0.0; ns], vec![0.0; ns], vec![0.0; ns], vec![0.0; ns], vec![0.0; ns]);
        let mut y = vec![0.0; n];
        let scopes: Vec<usize> = (0..n).filter(|&k| matches!(self.nodes[k].op, Op::Scope)).collect();
        let mut result = SimResult {
            t: Vec::with_capacity(steps + 1),
            scopes: scopes
                .iter()
                .map(|&k| ScopeTrace {
                    block: self.nodes[k].block.id,
                    name: self.nodes[k].block.name.clone(),
                    signals: vec![Vec::with_capacity(steps + 1); self.nodes[k].inputs.len()],
                    discrete: self.nodes[k].inputs.iter().all(|&(s, _)| {
                        matches!(
                            self.nodes[s].op,
                            Op::Zoh { .. }
                                | Op::UnitDelay { .. }
                                | Op::DiscreteLti { .. }
                                | Op::DiscreteIntegrator { .. }
                                | Op::Noise { .. }
                                | Op::RandomPulses { .. }
                                | Op::Ema { .. }
                                | Op::TrigHold { .. }
                                | Op::MovingAverage { .. }
                                | Op::DiscreteDerivative { .. }
                        )
                    }),
                })
                .collect(),
            traces: Vec::new(),
        };
        // Every block but the scopes is traced for the signal inspector, in block order.
        let traced: Vec<usize> = (0..n).filter(|&k| !matches!(self.nodes[k].op, Op::Scope)).collect();
        result.traces = traced
            .iter()
            .map(|&k| BlockTrace { block: self.nodes[k].block.id, name: self.nodes[k].block.name.clone(), values: Vec::with_capacity(steps + 1) })
            .collect();
        for i in 0..=steps {
            let t = i as f64 * h;
            self.major = true;
            self.outputs(it, t, &x, &mut y)?;
            self.major = false;
            // Record, and update the blocks that remember past inputs.
            result.t.push(t);
            for (s, &k) in scopes.iter().enumerate() {
                for (j, &(src, _)) in self.nodes[k].inputs.iter().enumerate() {
                    result.scopes[s].signals[j].push(y[src]);
                }
            }
            for (ti, &k) in traced.iter().enumerate() {
                result.traces[ti].values.push(y[k]);
            }
            for k in 0..n {
                // Sampled blocks advance their state at their sample instants.
                if let Op::Zoh { ts }
                | Op::UnitDelay { ts, .. }
                | Op::DiscreteLti { ts, .. }
                | Op::DiscreteIntegrator { ts, .. }
                | Op::Noise { ts, .. }
                | Op::RandomPulses { ts, .. }
                | Op::Ema { ts, .. }
                | Op::MovingAverage { ts, .. }
                | Op::DiscreteDerivative { ts } = self.nodes[k].op
                    && t + 1e-9 * ts.max(1.0) >= self.next_hit[k] as f64 * ts
                {
                    let uk = self.nodes[k].inputs.first().map_or(0.0, |&(s, _)| y[s]);
                    match &self.nodes[k].op {
                        Op::UnitDelay { .. } => self.dstate[k][0] = uk,
                        Op::DiscreteLti { sys, .. } => {
                            let mut next = vec![0.0; sys.order()];
                            sys.derivative(&self.dstate[k], uk, &mut next);
                            self.dstate[k] = next;
                        }
                        Op::DiscreteIntegrator { .. } => self.dstate[k][0] += ts * uk,
                        Op::DiscreteDerivative { .. } => self.dstate[k][0] = uk,
                        Op::MovingAverage { .. } => {
                            let buf = &mut self.dstate[k];
                            buf.rotate_right(1);
                            buf[0] = uk;
                        }
                        _ => {}
                    }
                    while t + 1e-9 * ts.max(1.0) >= self.next_hit[k] as f64 * ts {
                        self.next_hit[k] += 1;
                    }
                }
                let u = self.nodes[k].inputs.first().map(|&(s, _)| y[s]);
                match self.nodes[k].op {
                    Op::Derivative => {
                        if let Some(u) = u {
                            if let Some((pu, pt)) = self.deriv_mem[k]
                                && t > pt
                            {
                                self.deriv_out[k] = (u - pu) / (t - pt);
                            }
                            self.deriv_mem[k] = Some((u, t));
                        }
                    }
                    Op::Delay { delay, .. } => {
                        if let Some(u) = u {
                            let hist = &mut self.history[k];
                            hist.push((t, u));
                            // Keep only what the delay can still reach.
                            let keep_from = t - delay - 2.0 * h;
                            let cut = hist.partition_point(|(tt, _)| *tt < keep_from);
                            if cut > 1024 {
                                hist.drain(..cut - 1);
                            }
                        }
                    }
                    Op::VarDelay { max, .. } => {
                        if let Some(u) = u {
                            let hist = &mut self.history[k];
                            hist.push((t, u));
                            // Keep enough history to reach back the largest delay allowed.
                            let keep_from = t - max - 2.0 * h;
                            let cut = hist.partition_point(|(tt, _)| *tt < keep_from);
                            if cut > 1024 {
                                hist.drain(..cut - 1);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if i == steps || ns == 0 {
                continue;
            }
            self.derivatives(&y, &x, &mut k1);
            for j in 0..ns {
                tmp[j] = x[j] + 0.5 * h * k1[j];
            }
            self.outputs(it, t + 0.5 * h, &tmp, &mut y)?;
            self.derivatives(&y, &tmp, &mut k2);
            for j in 0..ns {
                tmp[j] = x[j] + 0.5 * h * k2[j];
            }
            self.outputs(it, t + 0.5 * h, &tmp, &mut y)?;
            self.derivatives(&y, &tmp, &mut k3);
            for j in 0..ns {
                tmp[j] = x[j] + h * k3[j];
            }
            self.outputs(it, t + h, &tmp, &mut y)?;
            self.derivatives(&y, &tmp, &mut k4);
            for j in 0..ns {
                x[j] += h / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }
        }
        Ok(result)
    }
}

/// Evaluates the diagram's time settings, simulates it, and puts the results in the workspace:
/// `t_sim` (a column) and, for each scope, a matrix with one column per input.
pub fn simulate(d: &Diagram, it: &mut Interp) -> Result<SimResult, SimError> {
    let t_end = it.eval_str(&d.stop_time).map_err(|e| SimError { block: None, message: format!("final time: {e}") })?;
    let h = it.eval_str(&d.step).map_err(|e| SimError { block: None, message: format!("step: {e}") })?;
    let (Some(&t_end), Some(&h)) = (t_end.data.first(), h.data.first()) else {
        return Err(SimError { block: None, message: "the final time and the step must be numbers".into() });
    };
    // Function blocks set `u` and `t` while they run: put back what the workspace had.
    let saved: Vec<(&str, Option<Value>)> = ["u", "t"].iter().map(|k| (*k, it.vars.get(*k).cloned())).collect();
    let run = Simulation::new(d, it).and_then(|mut sim| sim.run(it, t_end, h));
    for (k, v) in saved {
        match v {
            Some(v) => it.set(k, v),
            None => {
                it.vars.remove(k);
            }
        }
    }
    let res = run?;
    let n = res.t.len();
    it.set("t_sim", Value::Num(Matrix::new(n, 1, res.t.clone())));
    for sc in &res.scopes {
        let mut data = Vec::with_capacity(n * sc.signals.len());
        for s in &sc.signals {
            data.extend_from_slice(s);
        }
        it.set(&var_name(&sc.name), Value::Num(Matrix::new(n, sc.signals.len(), data)));
    }
    Ok(res)
}

/// Results as CSV text: time, then one column per scope input.
pub fn to_csv(res: &SimResult) -> String {
    let mut s = String::from("t");
    for sc in &res.scopes {
        for j in 0..sc.signals.len() {
            s.push_str(&format!(",{}_{}", sc.name, j + 1));
        }
    }
    s.push('\n');
    for (i, t) in res.t.iter().enumerate() {
        s.push_str(&format!("{t}"));
        for sc in &res.scopes {
            for sig in &sc.signals {
                s.push_str(&format!(",{}", sig[i]));
            }
        }
        s.push('\n');
    }
    s
}

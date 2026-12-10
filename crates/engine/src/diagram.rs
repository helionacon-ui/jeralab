//! A block diagram: blocks with parameters (written as script expressions, so they can use
//! workspace variables such as `K` or `[1 2 1]`) and links from an output port to an input port.
//! Saved as JSON (`.ocd.json`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Constant,
    Step,
    Ramp,
    Sine,
    Pulse,
    Clock,
    Gain,
    Sum,
    Product,
    Integrator,
    Derivative,
    TransferFn,
    Pid,
    Saturation,
    Delay,
    Function,
    Scope,
    ZeroOrderHold,
    UnitDelay,
    DiscreteTf,
    LtiSystem,
}

/// Where a block sits in the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Sources,
    Math,
    Continuous,
    Nonlinear,
    Discrete,
    Sinks,
}

pub struct Param {
    pub key: &'static str,
    /// Shown next to the field.
    pub label: &'static str,
    pub default: &'static str,
}

macro_rules! p {
    ($key:literal, $label:literal, $default:literal) => {
        Param { key: $key, label: $label, default: $default }
    };
}

impl Kind {
    pub const ALL: [Kind; 21] = [
        Kind::Constant,
        Kind::Step,
        Kind::Ramp,
        Kind::Sine,
        Kind::Pulse,
        Kind::Clock,
        Kind::Gain,
        Kind::Sum,
        Kind::Product,
        Kind::Function,
        Kind::Integrator,
        Kind::Derivative,
        Kind::TransferFn,
        Kind::Pid,
        Kind::Delay,
        Kind::LtiSystem,
        Kind::Saturation,
        Kind::ZeroOrderHold,
        Kind::UnitDelay,
        Kind::DiscreteTf,
        Kind::Scope,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Kind::Constant => "Constante",
            Kind::Step => "Escalón",
            Kind::Ramp => "Rampa",
            Kind::Sine => "Seno",
            Kind::Pulse => "Pulsos",
            Kind::Clock => "Reloj",
            Kind::Gain => "Ganancia",
            Kind::Sum => "Suma",
            Kind::Product => "Producto",
            Kind::Integrator => "Integrador",
            Kind::Derivative => "Derivada",
            Kind::TransferFn => "Función de transferencia",
            Kind::Pid => "PID",
            Kind::Saturation => "Saturación",
            Kind::Delay => "Retardo",
            Kind::Function => "Función f(u)",
            Kind::Scope => "Osciloscopio",
            Kind::ZeroOrderHold => "Retenedor de orden cero",
            Kind::UnitDelay => "Retardo unitario",
            Kind::DiscreteTf => "Función de transferencia discreta",
            Kind::LtiSystem => "Sistema LTI",
        }
    }

    /// A short name for new blocks (`Gain1`, `Scope2`…), also the workspace variable a scope fills.
    pub fn stem(self) -> &'static str {
        match self {
            Kind::Constant => "Const",
            Kind::Step => "Escalon",
            Kind::Ramp => "Rampa",
            Kind::Sine => "Seno",
            Kind::Pulse => "Pulsos",
            Kind::Clock => "Reloj",
            Kind::Gain => "K",
            Kind::Sum => "Suma",
            Kind::Product => "Prod",
            Kind::Integrator => "Int",
            Kind::Derivative => "Der",
            Kind::TransferFn => "G",
            Kind::Pid => "PID",
            Kind::Saturation => "Sat",
            Kind::Delay => "Ret",
            Kind::Function => "Fcn",
            Kind::Scope => "Scope",
            Kind::ZeroOrderHold => "ZOH",
            Kind::UnitDelay => "Z",
            Kind::DiscreteTf => "Gz",
            Kind::LtiSystem => "LTI",
        }
    }

    pub fn group(self) -> Group {
        match self {
            Kind::Constant | Kind::Step | Kind::Ramp | Kind::Sine | Kind::Pulse | Kind::Clock => Group::Sources,
            Kind::Gain | Kind::Sum | Kind::Product | Kind::Function => Group::Math,
            Kind::Integrator | Kind::Derivative | Kind::TransferFn | Kind::Pid | Kind::Delay | Kind::LtiSystem => Group::Continuous,
            Kind::ZeroOrderHold | Kind::UnitDelay | Kind::DiscreteTf => Group::Discrete,
            Kind::Saturation => Group::Nonlinear,
            Kind::Scope => Group::Sinks,
        }
    }

    pub fn params(self) -> &'static [Param] {
        match self {
            Kind::Constant => &[p!("value", "Valor", "1")],
            Kind::Step => &[p!("time", "Instante (s)", "1"), p!("initial", "Valor inicial", "0"), p!("final", "Valor final", "1")],
            Kind::Ramp => &[p!("slope", "Pendiente", "1"), p!("start", "Inicio (s)", "0")],
            Kind::Sine => &[
                p!("amplitude", "Amplitud", "1"),
                p!("frequency", "Frecuencia (rad/s)", "1"),
                p!("phase", "Fase (rad)", "0"),
                p!("bias", "Desplazamiento", "0"),
            ],
            Kind::Pulse => &[p!("amplitude", "Amplitud", "1"), p!("period", "Periodo (s)", "2"), p!("duty", "Ciclo de trabajo (%)", "50")],
            Kind::Clock => &[],
            Kind::Gain => &[p!("gain", "Ganancia", "1")],
            Kind::Sum => &[p!("signs", "Signos", "+-")],
            Kind::Product => &[p!("inputs", "Entradas", "2")],
            Kind::Function => &[p!("expr", "Expresión en u y t", "sin(u)")],
            Kind::Integrator => &[p!("initial", "Condición inicial", "0")],
            Kind::Derivative => &[],
            Kind::TransferFn => &[p!("num", "Numerador", "[1]"), p!("den", "Denominador", "[1 1]")],
            Kind::Pid => &[p!("kp", "Kp", "1"), p!("ki", "Ki", "0"), p!("kd", "Kd", "0"), p!("n", "Filtro derivativo N", "100")],
            Kind::Delay => &[p!("delay", "Retardo (s)", "1"), p!("initial", "Salida inicial", "0")],
            Kind::Saturation => &[p!("upper", "Límite superior", "0.5"), p!("lower", "Límite inferior", "-0.5")],
            Kind::Scope => &[p!("inputs", "Entradas", "1")],
            Kind::ZeroOrderHold => &[p!("ts", "Periodo de muestreo (s)", "0.1")],
            Kind::UnitDelay => &[p!("ts", "Periodo de muestreo (s)", "0.1"), p!("initial", "Valor inicial", "0")],
            Kind::DiscreteTf => {
                &[p!("num", "Numerador (en z)", "[1]"), p!("den", "Denominador (en z)", "[1 -0.5]"), p!("ts", "Periodo de muestreo (s)", "0.1")]
            }
            Kind::LtiSystem => &[p!("sys", "Sistema (variable tf, zpk o ss)", "tf(1, [1 1])")],
        }
    }

    pub fn outputs(self) -> usize {
        if self == Kind::Scope { 0 } else { 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: u32,
    pub kind: Kind,
    pub name: String,
    /// Centre on the canvas, in canvas units.
    pub pos: [f32; 2],
    /// One expression per parameter, in the order of [`Kind::params`].
    pub params: Vec<String>,
}

impl Block {
    pub fn param(&self, key: &str) -> &str {
        let defs = self.kind.params();
        match defs.iter().position(|p| p.key == key) {
            Some(i) => self.params.get(i).map_or(defs[i].default, String::as_str),
            None => "",
        }
    }

    /// The number of input ports, which for some blocks follows a parameter.
    pub fn inputs(&self) -> usize {
        match self.kind {
            Kind::Constant | Kind::Step | Kind::Ramp | Kind::Sine | Kind::Pulse | Kind::Clock => 0,
            Kind::Sum => self.param("signs").chars().filter(|c| *c == '+' || *c == '-').count().clamp(1, 8),
            Kind::Product | Kind::Scope => self.param("inputs").trim().parse::<usize>().unwrap_or(2).clamp(1, 8),
            _ => 1,
        }
    }

    /// The sign of each input of a Sum.
    pub fn signs(&self) -> Vec<f64> {
        let s: Vec<f64> = self
            .param("signs")
            .chars()
            .filter_map(|c| match c {
                '+' => Some(1.0),
                '-' => Some(-1.0),
                _ => None,
            })
            .collect();
        if s.is_empty() { vec![1.0] } else { s }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Port {
    pub block: u32,
    pub port: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: Port,
    pub to: Port,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Diagram {
    pub name: String,
    pub blocks: Vec<Block>,
    pub links: Vec<Link>,
    /// Final time and fixed step, as expressions.
    pub stop_time: String,
    pub step: String,
    #[serde(default)]
    pub next_id: u32,
}

impl Default for Diagram {
    fn default() -> Self {
        Self { name: "sin_titulo".into(), blocks: Vec::new(), links: Vec::new(), stop_time: "10".into(), step: "0.01".into(), next_id: 1 }
    }
}

pub const FILE_EXTENSION: &str = "ocd.json";

impl Diagram {
    pub fn block(&self, id: u32) -> Option<&Block> {
        self.blocks.iter().find(|b| b.id == id)
    }
    pub fn block_mut(&mut self, id: u32) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|b| b.id == id)
    }

    /// Adds a block with default parameters and a fresh name; returns its id.
    pub fn add(&mut self, kind: Kind, pos: [f32; 2]) -> u32 {
        let id = self.next_id.max(self.blocks.iter().map(|b| b.id + 1).max().unwrap_or(1));
        self.next_id = id + 1;
        let mut n = 1;
        let name = loop {
            let candidate = format!("{}{n}", kind.stem());
            if !self.blocks.iter().any(|b| b.name == candidate) {
                break candidate;
            }
            n += 1;
        };
        let params = kind.params().iter().map(|p| p.default.to_string()).collect();
        self.blocks.push(Block { id, kind, name, pos, params });
        id
    }

    pub fn remove(&mut self, id: u32) {
        self.blocks.retain(|b| b.id != id);
        self.links.retain(|l| l.from.block != id && l.to.block != id);
    }

    /// Connects an output to an input; an input takes only one link, so an old one is replaced.
    pub fn connect(&mut self, from: Port, to: Port) -> Result<(), String> {
        let (Some(src), Some(dst)) = (self.block(from.block), self.block(to.block)) else {
            return Err("that block no longer exists".into());
        };
        if from.port >= src.kind.outputs() || to.port >= dst.inputs() {
            return Err("that port does not exist".into());
        }
        self.links.retain(|l| l.to != to);
        self.links.push(Link { from, to });
        Ok(())
    }

    /// Drops links to ports that no longer exist (after a Sum lost a sign, say).
    pub fn prune(&mut self) {
        let ok = |d: &Diagram, l: &Link| {
            d.block(l.from.block).is_some_and(|b| l.from.port < b.kind.outputs()) && d.block(l.to.block).is_some_and(|b| l.to.port < b.inputs())
        };
        let keep: Vec<Link> = self.links.iter().copied().filter(|l| ok(self, l)).collect();
        self.links = keep;
    }

    pub fn source_of(&self, to: Port) -> Option<Port> {
        self.links.iter().find(|l| l.to == to).map(|l| l.from)
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        let mut d: Diagram = serde_json::from_str(s).map_err(|e| format!("not an OctaveCraft diagram: {e}"))?;
        // Files from an older version may lack parameters added since: fill the defaults.
        for b in &mut d.blocks {
            let defs = b.kind.params();
            while b.params.len() < defs.len() {
                b.params.push(defs[b.params.len()].default.to_string());
            }
        }
        d.next_id = d.next_id.max(d.blocks.iter().map(|b| b.id + 1).max().unwrap_or(1));
        d.prune();
        Ok(d)
    }
}

/// Ready-made diagrams for the Examples menu.
pub fn examples() -> Vec<Diagram> {
    let mut out = Vec::new();

    // 1. First-order system's step response.
    let mut d = Diagram { name: "primer_orden".into(), stop_time: "8".into(), ..Default::default() };
    let s = d.add(Kind::Step, [80.0, 120.0]);
    let g = d.add(Kind::TransferFn, [320.0, 120.0]);
    let sc = d.add(Kind::Scope, [560.0, 160.0]);
    if let Some(b) = d.block_mut(g) {
        b.params = vec!["[1]".into(), "[2 1]".into()];
    }
    if let Some(b) = d.block_mut(sc) {
        b.params = vec!["2".into()];
    }
    let _ = d.connect(Port { block: s, port: 0 }, Port { block: g, port: 0 });
    let _ = d.connect(Port { block: g, port: 0 }, Port { block: sc, port: 0 });
    let _ = d.connect(Port { block: s, port: 0 }, Port { block: sc, port: 1 });
    out.push(d);

    // 2. Unity feedback with a PID around a second-order plant.
    let mut d = Diagram { name: "lazo_pid".into(), stop_time: "10".into(), ..Default::default() };
    let r = d.add(Kind::Step, [60.0, 140.0]);
    let sum = d.add(Kind::Sum, [240.0, 140.0]);
    let pid = d.add(Kind::Pid, [420.0, 140.0]);
    let g = d.add(Kind::TransferFn, [620.0, 140.0]);
    let sc = d.add(Kind::Scope, [840.0, 120.0]);
    if let Some(b) = d.block_mut(r) {
        b.params = vec!["0".into(), "0".into(), "1".into()];
    }
    if let Some(b) = d.block_mut(pid) {
        b.params = vec!["2".into(), "1".into(), "0.5".into(), "100".into()];
    }
    if let Some(b) = d.block_mut(g) {
        b.params = vec!["[1]".into(), "[1 3 2]".into()];
    }
    if let Some(b) = d.block_mut(sc) {
        b.params = vec!["2".into()];
    }
    let _ = d.connect(Port { block: r, port: 0 }, Port { block: sum, port: 0 });
    let _ = d.connect(Port { block: sum, port: 0 }, Port { block: pid, port: 0 });
    let _ = d.connect(Port { block: pid, port: 0 }, Port { block: g, port: 0 });
    let _ = d.connect(Port { block: g, port: 0 }, Port { block: sum, port: 1 });
    let _ = d.connect(Port { block: g, port: 0 }, Port { block: sc, port: 0 });
    let _ = d.connect(Port { block: r, port: 0 }, Port { block: sc, port: 1 });
    out.push(d);

    // 3. Mass–spring–damper from two integrators: x'' = (F - c x' - k x) / m.
    let mut d = Diagram { name: "masa_muelle".into(), stop_time: "20".into(), ..Default::default() };
    let f = d.add(Kind::Step, [60.0, 100.0]);
    let sum = d.add(Kind::Sum, [230.0, 110.0]);
    let inv_m = d.add(Kind::Gain, [400.0, 110.0]);
    let i1 = d.add(Kind::Integrator, [570.0, 110.0]);
    let i2 = d.add(Kind::Integrator, [740.0, 110.0]);
    let c = d.add(Kind::Gain, [570.0, 260.0]);
    let k = d.add(Kind::Gain, [740.0, 360.0]);
    let sc = d.add(Kind::Scope, [910.0, 110.0]);
    if let Some(b) = d.block_mut(f) {
        b.params = vec!["0".into(), "0".into(), "1".into()];
    }
    if let Some(b) = d.block_mut(sum) {
        b.params = vec!["+--".into()];
    }
    if let Some(b) = d.block_mut(inv_m) {
        b.params = vec!["1/1".into()];
    }
    if let Some(b) = d.block_mut(c) {
        b.params = vec!["0.5".into()];
    }
    if let Some(b) = d.block_mut(k) {
        b.params = vec!["2".into()];
    }
    let _ = d.connect(Port { block: f, port: 0 }, Port { block: sum, port: 0 });
    let _ = d.connect(Port { block: sum, port: 0 }, Port { block: inv_m, port: 0 });
    let _ = d.connect(Port { block: inv_m, port: 0 }, Port { block: i1, port: 0 });
    let _ = d.connect(Port { block: i1, port: 0 }, Port { block: i2, port: 0 });
    let _ = d.connect(Port { block: i1, port: 0 }, Port { block: c, port: 0 });
    let _ = d.connect(Port { block: c, port: 0 }, Port { block: sum, port: 1 });
    let _ = d.connect(Port { block: i2, port: 0 }, Port { block: k, port: 0 });
    let _ = d.connect(Port { block: k, port: 0 }, Port { block: sum, port: 2 });
    let _ = d.connect(Port { block: i2, port: 0 }, Port { block: sc, port: 0 });
    out.push(d);

    // 4. Digital control: a discrete PI (T = 0.1 s) holding its output on a continuous plant.
    let mut d = Diagram { name: "control_digital".into(), stop_time: "6".into(), step: "0.005".into(), ..Default::default() };
    let r = d.add(Kind::Step, [60.0, 140.0]);
    let sum = d.add(Kind::Sum, [230.0, 140.0]);
    let c = d.add(Kind::DiscreteTf, [420.0, 140.0]);
    let g = d.add(Kind::TransferFn, [640.0, 140.0]);
    let sc = d.add(Kind::Scope, [860.0, 120.0]);
    if let Some(b) = d.block_mut(r) {
        b.params = vec!["0".into(), "0".into(), "1".into()];
    }
    if let Some(b) = d.block_mut(c) {
        // C(z) = Kp + Ki·T·z/(z − 1) with Kp = 1.5, Ki = 3
        b.params = vec!["[1.8 -1.5]".into(), "[1 -1]".into(), "0.1".into()];
    }
    if let Some(b) = d.block_mut(g) {
        b.params = vec!["[1]".into(), "[1 1]".into()];
    }
    if let Some(b) = d.block_mut(sc) {
        b.params = vec!["2".into()];
    }
    let _ = d.connect(Port { block: r, port: 0 }, Port { block: sum, port: 0 });
    let _ = d.connect(Port { block: sum, port: 0 }, Port { block: c, port: 0 });
    let _ = d.connect(Port { block: c, port: 0 }, Port { block: g, port: 0 });
    let _ = d.connect(Port { block: g, port: 0 }, Port { block: sum, port: 1 });
    let _ = d.connect(Port { block: g, port: 0 }, Port { block: sc, port: 0 });
    let _ = d.connect(Port { block: c, port: 0 }, Port { block: sc, port: 1 });
    out.push(d);

    out
}

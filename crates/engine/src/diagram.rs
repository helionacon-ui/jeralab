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
    Abs,
    Sign,
    DeadZone,
    Quantizer,
    Bias,
    MinMax,
    Relay,
    RateLimiter,
    DiscreteIntegrator,
    Lookup,
    Switch,
    Noise,
    WeightedSum,
    Backlash,
    DiscreteDerivative,
    Lookup2D,
    RandomPulses,
    VarDelay,
    LimitedIntegrator,
    Comparator,
    LogicOp,
    Chirp,
    Ema,
    TrigHold,
    MovingAverage,
    Rounding,
    ZeroCross,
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
    pub const ALL: [Kind; 48] = [
        Kind::Constant,
        Kind::Step,
        Kind::Ramp,
        Kind::Sine,
        Kind::Pulse,
        Kind::Clock,
        Kind::Noise,
        Kind::RandomPulses,
        Kind::Chirp,
        Kind::Gain,
        Kind::Sum,
        Kind::Product,
        Kind::Function,
        Kind::Bias,
        Kind::MinMax,
        Kind::WeightedSum,
        Kind::Integrator,
        Kind::LimitedIntegrator,
        Kind::Derivative,
        Kind::TransferFn,
        Kind::Pid,
        Kind::Delay,
        Kind::VarDelay,
        Kind::LtiSystem,
        Kind::Saturation,
        Kind::Abs,
        Kind::Sign,
        Kind::DeadZone,
        Kind::Quantizer,
        Kind::Relay,
        Kind::RateLimiter,
        Kind::Lookup,
        Kind::Lookup2D,
        Kind::Switch,
        Kind::Backlash,
        Kind::Comparator,
        Kind::LogicOp,
        Kind::Rounding,
        Kind::ZeroCross,
        Kind::ZeroOrderHold,
        Kind::UnitDelay,
        Kind::DiscreteTf,
        Kind::DiscreteIntegrator,
        Kind::DiscreteDerivative,
        Kind::Ema,
        Kind::TrigHold,
        Kind::MovingAverage,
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
            Kind::Abs => "Valor absoluto",
            Kind::Sign => "Signo",
            Kind::DeadZone => "Zona muerta",
            Kind::Quantizer => "Cuantizador",
            Kind::Bias => "Sesgo",
            Kind::MinMax => "Mínimo/Máximo",
            Kind::Relay => "Relé con histéresis",
            Kind::RateLimiter => "Limitador de pendiente",
            Kind::DiscreteIntegrator => "Integrador discreto",
            Kind::Lookup => "Tabla de consulta 1-D",
            Kind::Switch => "Conmutador",
            Kind::Noise => "Generador de ruido",
            Kind::WeightedSum => "Combinación ponderada",
            Kind::Backlash => "Juego mecánico",
            Kind::DiscreteDerivative => "Derivada discreta",
            Kind::Lookup2D => "Tabla de consulta 2-D",
            Kind::RandomPulses => "Generador de pulsos aleatorios",
            Kind::VarDelay => "Retardo variable",
            Kind::LimitedIntegrator => "Integrador con límites",
            Kind::Comparator => "Comparador",
            Kind::LogicOp => "Operador lógico",
            Kind::Chirp => "Barrido de frecuencia",
            Kind::Ema => "Filtro exponencial",
            Kind::TrigHold => "Muestreo con disparo",
            Kind::MovingAverage => "Media móvil",
            Kind::Rounding => "Redondeo",
            Kind::ZeroCross => "Detector de cruce por cero",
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
            Kind::Abs => "Abs",
            Kind::Sign => "Signo",
            Kind::DeadZone => "ZonaMuerta",
            Kind::Quantizer => "Cuant",
            Kind::Bias => "Sesgo",
            Kind::MinMax => "MinMax",
            Kind::Relay => "Rele",
            Kind::RateLimiter => "Pendiente",
            Kind::DiscreteIntegrator => "IntD",
            Kind::Lookup => "Tabla",
            Kind::Switch => "Conm",
            Kind::Noise => "Ruido",
            Kind::WeightedSum => "Comb",
            Kind::Backlash => "Juego",
            Kind::DiscreteDerivative => "DerD",
            Kind::Lookup2D => "Tabla2",
            Kind::RandomPulses => "Prbs",
            Kind::VarDelay => "RetVar",
            Kind::LimitedIntegrator => "IntLim",
            Kind::Comparator => "Comp",
            Kind::LogicOp => "Logica",
            Kind::Chirp => "Barrido",
            Kind::Ema => "FiltExp",
            Kind::TrigHold => "Disparo",
            Kind::MovingAverage => "Media",
            Kind::Rounding => "Redond",
            Kind::ZeroCross => "Cruce",
        }
    }

    pub fn group(self) -> Group {
        match self {
            Kind::Constant | Kind::Step | Kind::Ramp | Kind::Sine | Kind::Pulse | Kind::Clock | Kind::Noise | Kind::RandomPulses | Kind::Chirp => {
                Group::Sources
            }
            Kind::Gain | Kind::Sum | Kind::Product | Kind::Function | Kind::Bias | Kind::MinMax | Kind::WeightedSum => Group::Math,
            Kind::Integrator
            | Kind::LimitedIntegrator
            | Kind::Derivative
            | Kind::TransferFn
            | Kind::Pid
            | Kind::Delay
            | Kind::VarDelay
            | Kind::LtiSystem => Group::Continuous,
            Kind::ZeroOrderHold
            | Kind::UnitDelay
            | Kind::DiscreteTf
            | Kind::DiscreteIntegrator
            | Kind::DiscreteDerivative
            | Kind::Ema
            | Kind::TrigHold
            | Kind::MovingAverage => Group::Discrete,
            Kind::Saturation
            | Kind::Abs
            | Kind::Sign
            | Kind::DeadZone
            | Kind::Quantizer
            | Kind::Relay
            | Kind::RateLimiter
            | Kind::Lookup
            | Kind::Lookup2D
            | Kind::Switch
            | Kind::Backlash
            | Kind::Comparator
            | Kind::LogicOp
            | Kind::Rounding
            | Kind::ZeroCross => Group::Nonlinear,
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
            Kind::Abs => &[],
            Kind::Sign => &[],
            Kind::DeadZone => &[p!("upper", "Límite superior", "0.5"), p!("lower", "Límite inferior", "-0.5")],
            Kind::Quantizer => &[p!("step", "Intervalo de cuantización", "0.1")],
            Kind::Bias => &[p!("bias", "Desplazamiento", "0")],
            Kind::MinMax => &[p!("op", "Función (min o max)", "max"), p!("inputs", "Entradas", "2")],
            Kind::Relay => &[
                p!("on", "Punto de activación", "0.5"),
                p!("off", "Punto de desactivación", "-0.5"),
                p!("on_val", "Salida activada", "1"),
                p!("off_val", "Salida desactivada", "0"),
            ],
            Kind::RateLimiter => &[
                p!("rising", "Pendiente máxima de subida", "1"),
                p!("falling", "Pendiente máxima de bajada", "-1"),
                p!("initial", "Salida inicial", "0"),
            ],
            Kind::DiscreteIntegrator => &[p!("ts", "Periodo de muestreo (s)", "0.1"), p!("initial", "Condición inicial", "0")],
            Kind::Lookup => &[p!("x", "Puntos de entrada (crecientes)", "[-1 0 1]"), p!("y", "Valores de salida", "[-1 0 1]")],
            Kind::Switch => &[p!("threshold", "Umbral de la señal de control (puerto central)", "0")],
            Kind::Noise => &[
                p!("mean", "Media", "0"),
                p!("amplitude", "Amplitud (±)", "1"),
                p!("ts", "Periodo de muestreo (s)", "0.1"),
                p!("seed", "Semilla", "0"),
            ],
            Kind::WeightedSum => &[p!("weights", "Pesos (uno por entrada)", "[1 1]")],
            Kind::Backlash => &[p!("width", "Ancho del juego", "1"), p!("initial", "Salida inicial", "0")],
            Kind::DiscreteDerivative => &[p!("ts", "Periodo de muestreo (s)", "0.1")],
            Kind::Lookup2D => &[
                p!("x", "Puntos en x (crecientes)", "[0 1]"),
                p!("y", "Puntos en y (crecientes)", "[0 1]"),
                p!("z", "Matriz de salida (filas = y, columnas = x)", "[0 1; 1 2]"),
            ],
            Kind::RandomPulses => {
                &[p!("low", "Nivel bajo", "0"), p!("high", "Nivel alto", "1"), p!("ts", "Periodo de muestreo (s)", "0.5"), p!("seed", "Semilla", "0")]
            }
            Kind::VarDelay => &[p!("max", "Retardo máximo (s)", "1"), p!("initial", "Valor inicial", "0")],
            Kind::LimitedIntegrator => {
                &[p!("initial", "Condición inicial", "0"), p!("lower", "Límite inferior", "-1"), p!("upper", "Límite superior", "1")]
            }
            Kind::Comparator => &[p!("op", "Relación (>, >=, <, <=, ==, !=)", ">")],
            Kind::LogicOp => &[p!("op", "Operación (and, or, not, xor, nand, nor)", "and"), p!("inputs", "Entradas", "2")],
            Kind::Chirp => &[
                p!("amplitude", "Amplitud", "1"),
                p!("f0", "Frecuencia inicial (rad/s)", "1"),
                p!("f1", "Frecuencia final (rad/s)", "10"),
                p!("dur", "Duración del barrido (s)", "10"),
            ],
            Kind::Ema => &[p!("alpha", "Factor de suavizado (0..1)", "0.2"), p!("ts", "Periodo de muestreo (s)", "0.1")],
            Kind::TrigHold => &[p!("initial", "Valor inicial", "0")],
            Kind::MovingAverage => &[p!("window", "Ventana (nº de muestras)", "5"), p!("ts", "Periodo de muestreo (s)", "0.1")],
            Kind::Rounding => &[p!("mode", "Modo (piso, techo, redondeo, truncado)", "redondeo")],
            Kind::ZeroCross => &[],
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
            Kind::Constant | Kind::Step | Kind::Ramp | Kind::Sine | Kind::Pulse | Kind::Clock | Kind::Noise | Kind::RandomPulses | Kind::Chirp => 0,
            Kind::Sum => self.param("signs").chars().filter(|c| *c == '+' || *c == '-').count().clamp(1, 8),
            Kind::Product | Kind::Scope | Kind::MinMax | Kind::LogicOp => self.param("inputs").trim().parse::<usize>().unwrap_or(2).clamp(1, 8),
            Kind::Switch => 3,
            Kind::Lookup2D | Kind::VarDelay | Kind::Comparator | Kind::TrigHold => 2,
            Kind::WeightedSum => self
                .param("weights")
                .split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '[' || c == ']')
                .filter(|s| !s.is_empty())
                .count()
                .clamp(1, 8),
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
        let mut d: Diagram = serde_json::from_str(s).map_err(|e| format!("not a JeraMath diagram: {e}"))?;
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
    let f = d.add(Kind::Step, [60.0, 110.0]);
    let sum = d.add(Kind::Sum, [300.0, 110.0]);
    let inv_m = d.add(Kind::Gain, [440.0, 110.0]);
    let i1 = d.add(Kind::Integrator, [610.0, 110.0]);
    let i2 = d.add(Kind::Integrator, [780.0, 110.0]);
    let c = d.add(Kind::Gain, [180.0, 230.0]);
    let k = d.add(Kind::Gain, [180.0, -10.0]);
    let sc = d.add(Kind::Scope, [960.0, 110.0]);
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

    // More examples, as tables: the blocks with their place and parameters, then the wires
    // (from block, to block, to input).
    type Blocks<'a> = &'a [(Kind, [f32; 2], &'a [&'a str])];
    let table = |name: &str, stop: &str, step: &str, blocks: Blocks, wires: &[(usize, usize, usize)]| {
        let mut d = Diagram { name: name.into(), stop_time: stop.into(), ..Default::default() };
        if !step.is_empty() {
            d.step = step.into();
        }
        let ids: Vec<u32> = blocks
            .iter()
            .map(|(kind, pos, params)| {
                let id = d.add(*kind, *pos);
                if let Some(b) = d.block_mut(id)
                    && !params.is_empty()
                {
                    b.params = params.iter().map(ToString::to_string).collect();
                }
                id
            })
            .collect();
        for (from, to, port) in wires {
            let _ = d.connect(Port { block: ids[*from], port: 0 }, Port { block: ids[*to], port: *port });
        }
        d
    };

    // Second-order system: overshoot and settling.
    out.push(table(
        "segundo_orden",
        "6",
        "",
        &[
            (Kind::Step, [80.0, 120.0], &["0", "0", "1"]),
            (Kind::TransferFn, [320.0, 120.0], &["[4]", "[1 1.2 4]"]),
            (Kind::Scope, [560.0, 140.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // Proportional control of a plant with no integrator: a steady error remains.
    out.push(table(
        "lazo_proporcional",
        "8",
        "",
        &[
            (Kind::Step, [60.0, 140.0], &["0", "0", "1"]),
            (Kind::Sum, [230.0, 140.0], &["+-"]),
            (Kind::Gain, [400.0, 140.0], &["4"]),
            (Kind::TransferFn, [590.0, 140.0], &["[1]", "[1 3 2]"]),
            (Kind::Scope, [800.0, 120.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 1, 1), (3, 4, 0), (0, 4, 1)],
    ));

    // Following a ramp: the error of a type-1 loop settles at a constant.
    out.push(table(
        "seguimiento_rampa",
        "10",
        "",
        &[
            (Kind::Ramp, [60.0, 140.0], &["1", "0"]),
            (Kind::Sum, [230.0, 140.0], &["+-"]),
            (Kind::Gain, [400.0, 140.0], &["5"]),
            (Kind::TransferFn, [590.0, 140.0], &["[1]", "[1 2 0]"]),
            (Kind::Scope, [800.0, 120.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 1, 1), (3, 4, 0), (0, 4, 1)],
    ));

    // A PI loop whose actuator saturates: slower response and overshoot from wind-up.
    out.push(table(
        "saturacion_actuador",
        "15",
        "",
        &[
            (Kind::Step, [60.0, 140.0], &["0", "0", "2"]),
            (Kind::Sum, [220.0, 140.0], &["+-"]),
            (Kind::Pid, [380.0, 140.0], &["4", "2", "0", "100"]),
            (Kind::Saturation, [550.0, 140.0], &["1.5", "-1.5"]),
            (Kind::TransferFn, [730.0, 140.0], &["[1]", "[2 1]"]),
            (Kind::Scope, [930.0, 120.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 4, 0), (4, 1, 1), (4, 5, 0), (3, 5, 1)],
    ));

    // A PI loop around a plant with a one-second delay.
    out.push(table(
        "planta_con_retardo",
        "25",
        "",
        &[
            (Kind::Step, [60.0, 140.0], &["0", "0", "1"]),
            (Kind::Sum, [220.0, 140.0], &["+-"]),
            (Kind::Pid, [380.0, 140.0], &["0.6", "0.3", "0", "100"]),
            (Kind::Delay, [550.0, 140.0], &["1", "0"]),
            (Kind::TransferFn, [730.0, 140.0], &["[1]", "[2 1]"]),
            (Kind::Scope, [930.0, 120.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 4, 0), (4, 1, 1), (4, 5, 0), (0, 5, 1)],
    ));

    // A PID loop that rejects a disturbance entering at the plant input at t = 8 s.
    out.push(table(
        "rechazo_perturbacion",
        "16",
        "",
        &[
            (Kind::Step, [60.0, 140.0], &["0", "0", "1"]),
            (Kind::Sum, [220.0, 140.0], &["+-"]),
            (Kind::Pid, [380.0, 140.0], &["3", "2", "0.5", "100"]),
            (Kind::Sum, [550.0, 140.0], &["++"]),
            (Kind::TransferFn, [730.0, 140.0], &["[1]", "[1 3 2]"]),
            (Kind::Scope, [930.0, 120.0], &["2"]),
            (Kind::Step, [380.0, 300.0], &["8", "0", "1"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (6, 3, 1), (3, 4, 0), (4, 1, 1), (4, 5, 0), (0, 5, 1)],
    ));

    // A sine of 10 rad/s through a first-order low-pass filter: smaller and delayed.
    out.push(table(
        "filtro_paso_bajo",
        "4",
        "",
        &[
            (Kind::Sine, [80.0, 120.0], &["1", "10", "0", "0"]),
            (Kind::TransferFn, [320.0, 120.0], &["[1]", "[0.5 1]"]),
            (Kind::Scope, [560.0, 140.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // The derivative of a sine is a cosine.
    out.push(table(
        "derivada_de_un_seno",
        "10",
        "",
        &[(Kind::Sine, [80.0, 120.0], &["1", "1", "0", "0"]), (Kind::Derivative, [320.0, 120.0], &[]), (Kind::Scope, [560.0, 140.0], &["2"])],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // Charge and discharge of a capacitor (RC = 0.2 s) with a square wave.
    out.push(table(
        "circuito_rc",
        "4",
        "",
        &[
            (Kind::Pulse, [80.0, 120.0], &["5", "2", "50"]),
            (Kind::TransferFn, [320.0, 120.0], &["[1]", "[0.2 1]"]),
            (Kind::Scope, [560.0, 140.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // Series RLC circuit: voltage of the capacitor for a step (L = 0.1 H, R = 1 ohm, C = 0.01 F).
    out.push(table(
        "circuito_rlc",
        "1.5",
        "0.001",
        &[
            (Kind::Step, [80.0, 120.0], &["0.1", "0", "1"]),
            (Kind::TransferFn, [320.0, 120.0], &["[1]", "[0.001 0.01 1]"]),
            (Kind::Scope, [560.0, 140.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // DC motor: armature, torque constant, rotor and back-EMF; speed and current.
    out.push(table(
        "motor_cc",
        "3",
        "0.002",
        &[
            (Kind::Step, [60.0, 200.0], &["0.2", "0", "12"]),
            (Kind::Sum, [200.0, 200.0], &["+-"]),
            (Kind::TransferFn, [370.0, 200.0], &["[1]", "[0.01 1]"]),
            (Kind::Gain, [550.0, 200.0], &["0.05"]),
            (Kind::TransferFn, [730.0, 200.0], &["[1]", "[0.001 0.0005]"]),
            (Kind::Scope, [960.0, 200.0], &["2"]),
            (Kind::Gain, [120.0, 330.0], &["0.05"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 4, 0), (4, 6, 0), (6, 1, 1), (4, 5, 0), (2, 5, 1)],
    ));

    // Pendulum with friction, not linearised: theta'' = -(g/l) sin(theta) - b theta', released at 2 rad.
    out.push(table(
        "pendulo",
        "15",
        "",
        &[
            (Kind::Sum, [240.0, 200.0], &["|--"]),
            (Kind::Integrator, [400.0, 200.0], &["0"]),
            (Kind::Integrator, [580.0, 200.0], &["2"]),
            (Kind::Function, [120.0, 330.0], &["9.81*sin(u)"]),
            (Kind::Gain, [140.0, 70.0], &["0.4"]),
            (Kind::Scope, [780.0, 200.0], &["1"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 0, 0), (1, 4, 0), (4, 0, 1), (2, 5, 0)],
    ));

    // Van der Pol oscillator: x'' = mu (1 - x^2) x' - x, with mu = 1.5. It ends in a limit cycle.
    out.push(table(
        "van_der_pol",
        "30",
        "",
        &[
            (Kind::Sum, [620.0, 200.0], &["|+-"]),
            (Kind::Integrator, [760.0, 200.0], &["0"]),
            (Kind::Integrator, [940.0, 200.0], &["0.5"]),
            (Kind::Function, [200.0, 360.0], &["1 - u^2"]),
            (Kind::Product, [400.0, 360.0], &["2"]),
            (Kind::Gain, [550.0, 360.0], &["1.5"]),
            (Kind::Scope, [1140.0, 200.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 4, 0), (1, 4, 1), (4, 5, 0), (5, 0, 0), (2, 0, 1), (2, 6, 0), (1, 6, 1)],
    ));

    // A sine sampled and held every 0.4 s, next to the original.
    out.push(table(
        "muestreo",
        "8",
        "0.005",
        &[(Kind::Sine, [80.0, 120.0], &["1", "2", "0", "0"]), (Kind::ZeroOrderHold, [320.0, 120.0], &["0.4"]), (Kind::Scope, [560.0, 140.0], &["2"])],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // A discrete first-order filter, y[k] = 0.8 y[k-1] + 0.2 u[k], smoothing a square wave.
    out.push(table(
        "filtro_digital",
        "8",
        "0.005",
        &[
            (Kind::Pulse, [80.0, 120.0], &["1", "4", "50"]),
            (Kind::DiscreteTf, [320.0, 120.0], &["[0.2 0]", "[1 -0.8]", "0.1"]),
            (Kind::Scope, [560.0, 140.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // An integrator in discrete time made of a sum and a unit delay: it counts the samples of a constant.
    out.push(table(
        "retardo_unitario",
        "3",
        "0.005",
        &[
            (Kind::Constant, [80.0, 120.0], &["1"]),
            (Kind::Sum, [260.0, 120.0], &["++"]),
            (Kind::UnitDelay, [450.0, 120.0], &["0.25", "0"]),
            (Kind::Scope, [650.0, 120.0], &["1"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 1, 1), (2, 3, 0)],
    ));

    // A block that takes its system from an expression of the command window: tf, zpk or ss.
    out.push(table(
        "sistema_de_una_variable",
        "8",
        "",
        &[
            (Kind::Step, [80.0, 120.0], &["0", "0", "1"]),
            (Kind::LtiSystem, [320.0, 120.0], &["zpk([], [-1 -2], 4)"]),
            (Kind::Scope, [560.0, 140.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (0, 2, 1)],
    ));

    // Cascade control: a fast inner speed loop (PI) inside a position loop (P).
    out.push(table(
        "control_en_cascada",
        "6",
        "0.002",
        &[
            (Kind::Step, [40.0, 200.0], &["0", "0", "1"]),
            (Kind::Sum, [170.0, 200.0], &["+-"]),
            (Kind::Gain, [290.0, 200.0], &["6"]),
            (Kind::Sum, [430.0, 200.0], &["+-"]),
            (Kind::Pid, [570.0, 200.0], &["8", "40", "0", "100"]),
            (Kind::TransferFn, [740.0, 200.0], &["[1]", "[0.2 1]"]),
            (Kind::Integrator, [920.0, 200.0], &["0"]),
            (Kind::Scope, [1120.0, 200.0], &["2"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (3, 4, 0), (4, 5, 0), (5, 3, 1), (5, 6, 0), (6, 1, 1), (6, 7, 0), (0, 7, 1)],
    ));

    // Feedforward: the disturbance d (a step at t = 5 s) enters the plant from above; it is
    // measured and Kff·d is added to the command first. Kff = −1 cancels it; set the gain to 0
    // to see the loop alone. "+|+" makes a round sum take its second input from above.
    out.push(table(
        "feedforward",
        "12",
        "0.005",
        &[
            (Kind::Step, [70.0, 220.0], &["0", "0", "1"]),
            (Kind::Sum, [210.0, 220.0], &["+-"]),
            (Kind::Pid, [350.0, 220.0], &["3", "2", "0", "100"]),
            (Kind::Sum, [490.0, 220.0], &["+|+"]),
            (Kind::Sum, [600.0, 220.0], &["+|+"]),
            (Kind::TransferFn, [770.0, 220.0], &["[1]", "[1 3 2]"]),
            (Kind::Scope, [990.0, 220.0], &["1"]),
            (Kind::Step, [130.0, 40.0], &["5", "0", "1"]),
            (Kind::Gain, [340.0, 130.0], &["-1"]),
        ],
        &[(0, 1, 0), (1, 2, 0), (2, 3, 0), (8, 3, 1), (3, 4, 0), (7, 4, 1), (7, 8, 0), (4, 5, 0), (5, 1, 1), (5, 6, 0)],
    ));

    // The same disturbance (at t = 3 s, before the fast part) on two loops with the same outer
    // P = 6: in cascade (above) the inner PI cancels it; the single loop (below) keeps an
    // offset of 1/6.
    out.push(table(
        "cascada_frente_a_un_lazo",
        "8",
        "0.002",
        &[
            (Kind::Step, [60.0, 280.0], &["0", "0", "1"]),
            (Kind::Sum, [190.0, 140.0], &["+-"]),
            (Kind::Gain, [310.0, 140.0], &["6"]),
            (Kind::Sum, [440.0, 140.0], &["+-"]),
            (Kind::Pid, [580.0, 140.0], &["8", "40", "0", "100"]),
            (Kind::Sum, [720.0, 140.0], &["+|+"]),
            (Kind::TransferFn, [870.0, 140.0], &["[1]", "[0.2 1]"]),
            (Kind::Integrator, [1060.0, 140.0], &["0"]),
            (Kind::Step, [560.0, 40.0], &["3", "0", "1"]),
            (Kind::Sum, [190.0, 420.0], &["+-"]),
            (Kind::Gain, [310.0, 420.0], &["6"]),
            (Kind::Sum, [720.0, 420.0], &["+|+"]),
            (Kind::TransferFn, [870.0, 420.0], &["[1]", "[0.2 1]"]),
            (Kind::Integrator, [1060.0, 420.0], &["0"]),
            (Kind::Step, [560.0, 310.0], &["3", "0", "1"]),
            (Kind::Scope, [1300.0, 280.0], &["2"]),
        ],
        &[
            (0, 1, 0),
            (1, 2, 0),
            (2, 3, 0),
            (3, 4, 0),
            (4, 5, 0),
            (8, 5, 1),
            (5, 6, 0),
            (6, 3, 1),
            (6, 7, 0),
            (7, 1, 1),
            (7, 15, 0),
            (0, 9, 0),
            (9, 10, 0),
            (10, 11, 0),
            (14, 11, 1),
            (11, 12, 0),
            (12, 13, 0),
            (13, 9, 1),
            (13, 15, 1),
        ],
    ));

    // Transposed direct form II of H(z) = 0.5/(z² − z + 0.5) (b = [0 0 0.5], a = [1 −1 0.5]),
    // next to the same H(z) as one block: both step responses land on the scope.
    //   y = b0·x + s1,   s1 ← b1·x − a1·y + s2,   s2 ← b2·x − a2·y
    out.push(table(
        "ep2_directa_ii_t",
        "19",
        "0.1",
        &[
            (Kind::Step, [30.0, 620.0], &["0", "0", "1"]),
            (Kind::Gain, [730.0, 470.0], &["0"]),
            (Kind::Gain, [470.0, 470.0], &["0"]),
            (Kind::Gain, [180.0, 470.0], &["0.5"]),
            (Kind::Sum, [820.0, 300.0], &["++"]),
            (Kind::UnitDelay, [690.0, 300.0], &["1", "0"]),
            (Kind::Sum, [560.0, 300.0], &["++-"]),
            (Kind::UnitDelay, [430.0, 300.0], &["1", "0"]),
            (Kind::Sum, [300.0, 300.0], &["|+-"]),
            (Kind::Gain, [470.0, 170.0], &["-1"]),
            (Kind::Gain, [210.0, 170.0], &["0.5"]),
            (Kind::DiscreteTf, [560.0, 720.0], &["[0.5]", "[1 -1 0.5]", "1"]),
            (Kind::Scope, [1060.0, 420.0], &["2"]),
        ],
        &[
            (0, 1, 0),
            (0, 2, 0),
            (0, 3, 0),
            (3, 8, 0),
            (10, 8, 1),
            (8, 7, 0),
            (7, 6, 0),
            (2, 6, 1),
            (9, 6, 2),
            (6, 5, 0),
            (5, 4, 0),
            (1, 4, 1),
            (4, 9, 0),
            (4, 10, 0),
            (4, 12, 0),
            (0, 11, 0),
            (11, 12, 1),
        ],
    ));

    out
}

//! The block-diagram editor. Made for fingers and the S Pen as much as a mouse:
//!
//! * drag a block to move it; drag the empty canvas to pan; pinch (or ctrl + wheel) to zoom;
//! * drag from an output port (right side) to an input port (left side) or onto a block to link;
//! * or tap an output port, then tap the block or input to link to — easier on a phone;
//! * tap a block to select it and edit its parameters.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use jeralab_engine::diagram::{Block, Diagram, Kind, Link, Port};
use jeralab_engine::mlang::Interp;
use jeralab_engine::sim::SimResult;

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    None,
    Pan,
    Block { id: u32, grab: Vec2, moved: bool },
    Link { from: Port },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Output(Port),
    Input(Port),
    Block(u32),
    Nothing,
}

pub struct Canvas {
    pub offset: Vec2,
    pub zoom: f32,
    drag: Drag,
    /// An output tapped, waiting for the input to link it to.
    pub pending: Option<Port>,
    /// Fit the view to the diagram on the next frame.
    pub fit_next: bool,
    /// Where the last block from the palette went, so the next one doesn't cover it.
    add_cursor: u32,
}

impl Default for Canvas {
    fn default() -> Self {
        Self { offset: vec2(40.0, 40.0), zoom: 1.0, drag: Drag::None, pending: None, fit_next: true, add_cursor: 0 }
    }
}

impl Canvas {
    /// True while a drag (moving a block, drawing a link or panning) is in progress, so the
    /// undo history waits for the gesture to finish before recording it.
    pub fn is_interacting(&self) -> bool {
        !matches!(self.drag, Drag::None)
    }
}

/// What to highlight while painting, and the last simulation (scopes show their trace).
#[derive(Clone, Copy)]
struct Marks<'a> {
    selected: Option<u32>,
    error_block: Option<u32>,
    pointer: Option<Pos2>,
    sim: Option<&'a SimResult>,
}

/// What a frame of the editor produced: a status message, and a block that was tapped (to open
/// its parameters or, for a scope, its window).
pub struct CanvasOut {
    pub message: Option<String>,
    pub opened: Option<u32>,
}

const W: f32 = 120.0;

/// Where a wire comes into an input: from the left (the usual), or, on a round sum, from below
/// or from above.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Bottom,
    Top,
}

impl Side {
    /// The way a wire travels as it arrives.
    fn dir(self) -> Vec2 {
        match self {
            Side::Left => vec2(1.0, 0.0),
            Side::Bottom => vec2(0.0, -1.0),
            Side::Top => vec2(0.0, 1.0),
        }
    }
}

/// Diameter of a round sum.
const SUM_D: f32 = 44.0;

/// A sum with up to three inputs is drawn round, as in control diagrams: the first input comes in
/// from the left, the second from below and the third from above. A '|' in its signs leaves a
/// place empty, so "+|+" takes the second input from above. None for a sum drawn as a box.
pub fn round_sum_sides(b: &Block) -> Option<Vec<Side>> {
    if b.kind != Kind::Sum {
        return None;
    }
    const SLOTS: [Side; 3] = [Side::Left, Side::Bottom, Side::Top];
    let mut out = Vec::new();
    let mut k = 0;
    for c in b.param("signs").chars() {
        match c {
            '+' | '-' => {
                out.push(*SLOTS.get(k)?);
                k += 1;
            }
            '|' => k += 1,
            _ => {}
        }
    }
    if out.is_empty() {
        out.push(Side::Left);
    }
    Some(out)
}

/// The side an input is reached from.
pub fn input_side(b: &Block, k: usize) -> Side {
    round_sum_sides(b).and_then(|s| s.get(k).copied()).unwrap_or(Side::Left)
}

pub fn block_rect(b: &Block) -> Rect {
    if round_sum_sides(b).is_some() {
        return Rect::from_center_size(pos2(b.pos[0], b.pos[1]), vec2(SUM_D, SUM_D));
    }
    let h = (b.inputs() as f32 * 26.0 + 14.0).max(64.0);
    let w = if matches!(b.kind, Kind::TransferFn | Kind::Function | Kind::DiscreteTf | Kind::LtiSystem) { W + 30.0 } else { W };
    Rect::from_center_size(pos2(b.pos[0], b.pos[1]), vec2(w, h))
}

pub fn input_pos(b: &Block, k: usize) -> Pos2 {
    let r = block_rect(b);
    if let Some(sides) = round_sum_sides(b) {
        return match sides.get(k).copied().unwrap_or(Side::Left) {
            Side::Left => pos2(r.left(), r.center().y),
            Side::Bottom => pos2(r.center().x, r.bottom()),
            Side::Top => pos2(r.center().x, r.top()),
        };
    }
    let n = b.inputs().max(1);
    pos2(r.left(), r.top() + r.height() * (k as f32 + 1.0) / (n as f32 + 1.0))
}

pub fn output_pos(b: &Block) -> Pos2 {
    let r = block_rect(b);
    pos2(r.right(), r.center().y)
}

/// Clearance of a wire that goes round blocks, and the extra step for each one nested inside it.
const DETOUR: f32 = 30.0;
const NEST: f32 = 22.0;

/// A wire that cannot go straight (it runs backwards, or reaches a round sum from the wrong
/// side) goes round, below or above: its horizontal span, the height of its row and the side.
fn detour_span(d: &Diagram, l: &Link) -> Option<(f32, f32, f32, bool)> {
    let (a, b) = (d.block(l.from.block)?, d.block(l.to.block)?);
    let (from, to) = (output_pos(a), input_pos(b, l.to.port));
    let backward = to.x < from.x + 30.0;
    match input_side(b, l.to.port) {
        // Feedback goes round below, unless it is going up to a block higher than its source.
        Side::Left => backward.then_some((to.x - 22.0, from.x + 22.0, from.y, to.y > from.y - 10.0)),
        side => {
            let below = side == Side::Bottom;
            let right_way = if below { from.y > to.y + 10.0 } else { from.y < to.y - 10.0 };
            // Into a round sum from below or above, a short step to the right is enough.
            let backward = to.x < from.x + 10.0;
            if right_way && (!backward || gap_between(block_rect(a), block_rect(b), below).is_some()) {
                return None;
            }
            let x0 = from.x + 22.0;
            Some((to.x.min(x0), to.x.max(x0), from.y, below))
        }
    }
}

/// The height halfway between a source block and the round sum it feeds from below (or above),
/// when there is room there for a wire to cross.
fn gap_between(src: Rect, sum: Rect, below: bool) -> Option<f32> {
    let (hi, lo) = if below { (sum.bottom(), src.top()) } else { (src.bottom(), sum.top()) };
    (lo - hi > 16.0).then_some((hi + lo) / 2.0)
}

/// How far below (or above) a detour runs: clear of the blocks of its row over its span, and
/// outside every other detour of the row that it encloses.
fn detour_level(d: &Diagram, l: &Link, span: (f32, f32, f32, bool)) -> f32 {
    let (lo, hi, row, below) = span;
    let (Some(a), Some(b)) = (d.block(l.from.block), d.block(l.to.block)) else { return row };
    let (ra, rb) = (block_rect(a), block_rect(b));
    let (top, bottom) = (ra.top().min(rb.top()) - 10.0, ra.bottom().max(rb.bottom()) + 10.0);
    let mut edge = if below { ra.bottom().max(rb.bottom()) } else { ra.top().min(rb.top()) };
    for o in &d.blocks {
        let r = block_rect(o);
        if r.right() > lo && r.left() < hi && r.top() < bottom && r.bottom() > top {
            edge = if below { edge.max(r.bottom()) } else { edge.min(r.top()) };
        }
    }
    let nested = d
        .links
        .iter()
        .filter(|o| *o != l)
        .filter_map(|o| detour_span(d, o))
        .filter(|&(lo2, hi2, row2, below2)| {
            below2 == below && (row2 - row).abs() < 80.0 && lo2 >= lo - 1.0 && hi2 <= hi + 1.0 && (hi2 - lo2) < (hi - lo) - 1.0
        })
        .count() as f32;
    if below { edge + DETOUR + NEST * nested } else { edge - DETOUR - NEST * nested }
}

/// The corners `wire` draws between an output and a left input, in diagram coordinates.
fn plain_path(a: Pos2, b: Pos2) -> Vec<Pos2> {
    let mid = if (a.y - b.y).abs() > 40.0 { (b.x - 22.0).max(a.x + 12.0) } else { a.x + ((b.x - a.x) * 0.5).max(12.0) };
    if (a.y - b.y).abs() < 0.5 { vec![a, b] } else { vec![a, pos2(mid, a.y), pos2(mid, b.y), b] }
}

/// For a forward wire whose plain path would run through other blocks, the height of a lane
/// round them: over them if it goes to the upper half of its block, under them if to the lower
/// half (so it never crosses the wires coming into the other inputs), and outside the detours
/// that already run there. None if the plain path is clear.
fn over_lane(d: &Diagram, l: &Link, from: Pos2, to: Pos2) -> Option<f32> {
    let path = plain_path(from, to);
    let hits = |r: Rect| path.windows(2).any(|w| Rect::from_two_pos(w[0], w[1]).expand(1.0).intersects(r));
    let blocked: Vec<Rect> =
        d.blocks.iter().filter(|o| o.id != l.from.block && o.id != l.to.block).map(block_rect).filter(|r| hits(r.expand(3.0))).collect();
    if blocked.is_empty() {
        return None;
    }
    let below = d.block(l.to.block).is_some_and(|b| to.y > block_rect(b).center().y + 1.0);
    let mut lane = if below {
        blocked.iter().map(|r| r.bottom()).fold(f32::MIN, f32::max) + 26.0
    } else {
        blocked.iter().map(|r| r.top()).fold(f32::MAX, f32::min) - 26.0
    };
    // Step outside every detour on that side that runs along the same stretch.
    let mut levels: Vec<f32> = d
        .links
        .iter()
        .filter(|o| *o != l)
        .filter_map(|o| detour_span(d, o).map(|sp| (o, sp)))
        .filter(|(_, (lo, hi, _, b))| *b == below && *hi > from.x && *lo < to.x)
        .map(|(o, sp)| detour_level(d, o, sp))
        .collect();
    levels.sort_by(|a, b| if below { a.total_cmp(b) } else { b.total_cmp(a) });
    for level in levels {
        if (below && lane < level + 14.0) || (!below && lane > level - 14.0) {
            lane = if below { lane.max(level + NEST) } else { lane.min(level - NEST) };
        }
    }
    Some(lane)
}

/// The corners of a wire, in diagram coordinates; None for one that simply runs forwards into a
/// left input (drawn by `wire`).
pub fn route(d: &Diagram, l: &Link) -> Option<Vec<Pos2>> {
    let (a, b) = (d.block(l.from.block)?, d.block(l.to.block)?);
    let (from, to) = (output_pos(a), input_pos(b, l.to.port));
    let side = input_side(b, l.to.port);
    let Some(span) = detour_span(d, l) else {
        if side == Side::Left {
            // Forwards: straight unless it would run through other blocks; then over them.
            let lane = over_lane(d, l, from, to)?;
            // It leaves at the same place as the detours of its source, so wires of one signal share it.
            return Some(vec![from, pos2(from.x + 22.0, from.y), pos2(from.x + 22.0, lane), pos2(to.x - 22.0, lane), pos2(to.x - 22.0, to.y), to]);
        }
        if to.x < from.x + 10.0
            && let Some(y) = gap_between(block_rect(a), block_rect(b), side == Side::Bottom)
        {
            // From a block below (or above) and to the right: out, into the gap, across, in.
            return Some(vec![from, pos2(from.x + 22.0, from.y), pos2(from.x + 22.0, y), pos2(to.x, y), to]);
        }
        return Some(vec![from, pos2(to.x, from.y), to]);
    };
    let y = detour_level(d, l, span);
    Some(match side {
        Side::Left => vec![from, pos2(from.x + 22.0, from.y), pos2(from.x + 22.0, y), pos2(to.x - 22.0, y), pos2(to.x - 22.0, to.y), to],
        _ => vec![from, pos2(from.x + 22.0, from.y), pos2(from.x + 22.0, y), pos2(to.x, y), to],
    })
}

/// A polynomial given as a row of coefficients, written in s ("2s² + 3s + 1").
fn poly_text(src: &str) -> String {
    poly_text_in(src, 's')
}

fn poly_text_in(src: &str, var: char) -> String {
    let mut it = Interp::new();
    let Ok(m) = it.eval_str(src) else { return src.to_string() };
    let c: Vec<f64> = m.data.iter().copied().skip_while(|v| *v == 0.0).collect();
    if c.is_empty() {
        return "0".into();
    }
    let n = c.len() - 1;
    let mut out = String::new();
    for (k, &v) in c.iter().enumerate() {
        if v == 0.0 {
            continue;
        }
        let pow = n - k;
        let sign = if v < 0.0 { "−" } else { "+" };
        if out.is_empty() {
            if v < 0.0 {
                out.push('−');
            }
        } else {
            out.push_str(&format!(" {sign} "));
        }
        let a = v.abs();
        let num = if a.fract() == 0.0 { format!("{}", a as i64) } else { format!("{a:.3}").trim_end_matches('0').to_string() };
        if pow == 0 || a != 1.0 {
            out.push_str(&num);
        }
        match pow {
            0 => {}
            1 => out.push(var),
            2 => out.push_str(&format!("{var}²")),
            3 => out.push_str(&format!("{var}³")),
            p => out.push_str(&format!("{var}^{p}")),
        }
    }
    out
}

impl Canvas {
    fn to_screen(&self, rect: Rect, p: Pos2) -> Pos2 {
        rect.min + self.offset + p.to_vec2() * self.zoom
    }
    fn to_canvas(&self, rect: Rect, p: Pos2) -> Pos2 {
        ((p - rect.min - self.offset) / self.zoom).to_pos2()
    }

    /// A free spot near the middle of what is on screen, for a block added from the palette.
    pub fn spot_for_new(&mut self, view: Rect) -> [f32; 2] {
        let local = Rect::from_min_size(Pos2::ZERO, view.size());
        let c = self.to_canvas(local, local.center());
        let k = self.add_cursor % 6;
        self.add_cursor += 1;
        [(c.x + k as f32 * 24.0 - 60.0).round(), (c.y + k as f32 * 24.0 - 60.0).round()]
    }

    fn hit(&self, d: &Diagram, rect: Rect, p: Pos2) -> Hit {
        let reach = 22.0; // screen points: a finger's width
        let mut best: Option<(f32, Hit)> = None;
        for b in &d.blocks {
            if b.kind.outputs() > 0 {
                let dist = self.to_screen(rect, output_pos(b)).distance(p);
                if dist < reach && best.is_none_or(|(bd, _)| dist < bd) {
                    best = Some((dist, Hit::Output(Port { block: b.id, port: 0 })));
                }
            }
            for k in 0..b.inputs() {
                let dist = self.to_screen(rect, input_pos(b, k)).distance(p);
                if dist < reach && best.is_none_or(|(bd, _)| dist < bd) {
                    best = Some((dist, Hit::Input(Port { block: b.id, port: k })));
                }
            }
        }
        if let Some((_, h)) = best {
            return h;
        }
        let cp = self.to_canvas(rect, p);
        // The topmost (last drawn) block wins.
        for b in d.blocks.iter().rev() {
            if block_rect(b).expand(4.0).contains(cp) {
                return Hit::Block(b.id);
            }
        }
        Hit::Nothing
    }

    /// The input a link dropped onto a block should go to: the first free one, else the only one.
    fn input_for_block(d: &Diagram, id: u32) -> Option<Port> {
        let b = d.block(id)?;
        let n = b.inputs();
        (0..n).map(|k| Port { block: id, port: k }).find(|p| d.source_of(*p).is_none()).or(if n == 1 {
            Some(Port { block: id, port: 0 })
        } else {
            None
        })
    }

    pub fn fit(&mut self, d: &Diagram, size: Vec2) {
        // The blocks, and the wires that go round below or above them.
        let wires = d.links.iter().filter_map(|l| route(d, l)).flatten().map(|p| Rect::from_center_size(p, Vec2::ZERO));
        let Some(bb) = d.blocks.iter().map(block_rect).chain(wires).reduce(|a, b| a.union(b)) else {
            self.zoom = 1.0;
            self.offset = vec2(40.0, 40.0);
            return;
        };
        let bb = bb.expand(30.0);
        // Never so small that blocks can't be read or tapped: on a phone held upright, a wide
        // diagram starts at its left end and the rest is a swipe away.
        self.zoom = (size.x / bb.width()).min(size.y / bb.height()).clamp(0.6, 1.6);
        self.offset = size / 2.0 - bb.center().to_vec2() * self.zoom;
        if bb.width() * self.zoom > size.x {
            self.offset.x = -bb.left() * self.zoom;
        }
    }

    /// Draws the diagram and handles touch. Returns a status message when a link was made or refused.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        d: &mut Diagram,
        selected: &mut Option<u32>,
        error_block: Option<u32>,
        sim: Option<&SimResult>,
    ) -> CanvasOut {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let pal = theme::palette(ui.visuals().dark_mode);
        let mut message = None;
        let mut opened = None;
        if self.fit_next {
            self.fit(d, rect.size());
            self.fit_next = false;
        }

        // Pinch and wheel zoom around the fingers or the pointer; two-finger pan.
        let (zoom, pan, multi) = ui.input(|i| {
            let mt = i.multi_touch();
            let z = mt.map_or(i.zoom_delta(), |m| m.zoom_delta);
            let pan = mt.map_or(Vec2::ZERO, |m| m.translation_delta);
            (z, pan, mt.is_some())
        });
        if resp.hovered() || multi {
            if (zoom - 1.0).abs() > 1e-4 {
                let center = ui.input(|i| i.multi_touch().map(|m| m.center_pos).or(i.pointer.hover_pos())).unwrap_or(rect.center());
                let before = self.to_canvas(rect, center);
                self.zoom = (self.zoom * zoom).clamp(0.25, 3.0);
                let after = self.to_screen(rect, before);
                self.offset += center - after;
            }
            self.offset += pan;
            if !multi {
                let scroll = ui.input(|i| i.smooth_scroll_delta);
                if !ui.input(|i| i.modifiers.command) {
                    self.offset += scroll;
                }
            }
        }

        // Dragging.
        if multi {
            self.drag = Drag::None;
        } else if resp.drag_started() {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or_default();
            self.drag = match self.hit(d, rect, origin) {
                Hit::Output(p) => Drag::Link { from: p },
                Hit::Block(id) | Hit::Input(Port { block: id, .. }) => {
                    *selected = Some(id);
                    let pos = d.block(id).map_or(Pos2::ZERO, |b| pos2(b.pos[0], b.pos[1]));
                    // Bring it to the front.
                    if let Some(k) = d.blocks.iter().position(|b| b.id == id) {
                        let b = d.blocks.remove(k);
                        d.blocks.push(b);
                    }
                    Drag::Block { id, grab: pos - self.to_canvas(rect, origin), moved: false }
                }
                Hit::Nothing => Drag::Pan,
            };
        }
        let pointer = resp.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos()));
        if resp.dragged() {
            let at = pointer.map(|p| self.to_canvas(rect, p));
            match &mut self.drag {
                Drag::Pan => self.offset += resp.drag_delta(),
                Drag::Block { id, grab, moved } => {
                    if let (Some(at), Some(b)) = (at, d.block_mut(*id)) {
                        let c = at + *grab;
                        b.pos = [c.x, c.y];
                        *moved = true;
                    }
                }
                Drag::Link { .. } | Drag::None => {}
            }
        }
        if resp.drag_stopped() {
            match self.drag {
                Drag::Block { id, moved: true, .. } => {
                    if let Some(b) = d.block_mut(id) {
                        b.pos = [(b.pos[0] / 10.0).round() * 10.0, (b.pos[1] / 10.0).round() * 10.0];
                    }
                }
                Drag::Link { from } => {
                    if let Some(p) = pointer {
                        let to = match self.hit(d, rect, p) {
                            Hit::Input(port) => Some(port),
                            Hit::Block(id) if id != from.block => Self::input_for_block(d, id),
                            _ => None,
                        };
                        if let Some(to) = to {
                            message = Some(self.link(d, from, to));
                        }
                    }
                }
                _ => {}
            }
            self.drag = Drag::None;
        }

        // Taps.
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            match self.hit(d, rect, p) {
                Hit::Output(port) => {
                    self.pending = if self.pending == Some(port) { None } else { Some(port) };
                    *selected = Some(port.block);
                    if self.pending.is_some() {
                        message = Some("Ahora toca el bloque o la entrada a la que conectar".into());
                    }
                }
                Hit::Input(port) => {
                    if let Some(from) = self.pending.take() {
                        message = Some(self.link(d, from, port));
                    } else {
                        *selected = Some(port.block);
                    }
                }
                Hit::Block(id) => {
                    if let Some(from) = self.pending.take()
                        && from.block != id
                    {
                        match Self::input_for_block(d, id) {
                            Some(to) => message = Some(self.link(d, from, to)),
                            None => message = Some("Ese bloque no tiene entradas libres: toca una entrada concreta".into()),
                        }
                    } else {
                        *selected = Some(id);
                        opened = Some(id);
                    }
                }
                Hit::Nothing => {
                    *selected = None;
                    self.pending = None;
                }
            }
        }

        self.paint(ui, rect, d, Marks { selected: *selected, error_block, pointer, sim }, &pal);
        CanvasOut { message, opened }
    }

    fn link(&mut self, d: &mut Diagram, from: Port, to: Port) -> String {
        if from.block == to.block && d.block(from.block).is_some_and(|b| !matches!(b.kind, Kind::Integrator | Kind::TransferFn | Kind::Delay)) {
            return "Un bloque no puede alimentarse a sí mismo directamente".into();
        }
        match d.connect(from, to) {
            Ok(()) => {
                let a = d.block(from.block).map_or("", |b| b.name.as_str());
                let b = d.block(to.block).map_or("", |b| b.name.as_str());
                format!("Conectado {a} → {b} (entrada {})", to.port + 1)
            }
            Err(e) => e,
        }
    }

    fn paint(&self, ui: &egui::Ui, rect: Rect, d: &Diagram, marks: Marks<'_>, pal: &theme::Palette) {
        let Marks { selected, error_block, pointer, sim } = marks;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, pal.canvas);
        // Dot grid.
        let step = 20.0 * self.zoom;
        if step > 6.0 {
            let start = rect.min + vec2(self.offset.x.rem_euclid(step), self.offset.y.rem_euclid(step));
            let mut y = start.y;
            while y < rect.bottom() {
                let mut x = start.x;
                while x < rect.right() {
                    painter.circle_filled(pos2(x, y), 1.1, pal.dots);
                    x += step;
                }
                y += step;
            }
        }
        let z = self.zoom;
        let s = |p: Pos2| self.to_screen(rect, p);

        // Links.
        for l in &d.links {
            let (Some(a), Some(b)) = (d.block(l.from.block), d.block(l.to.block)) else { continue };
            let color = if selected == Some(a.id) || selected == Some(b.id) { pal.accent } else { pal.link };
            let (from, to) = (output_pos(a), input_pos(b, l.to.port));
            if let Some(pts) = route(d, l) {
                // Feedback goes round below the blocks; a round sum is reached from its side.
                let pts: Vec<Pos2> = pts.iter().map(|p| s(*p)).collect();
                painter.add(Shape::line(pts.clone(), Stroke::new(1.5, color)));
                arrow_to(&painter, pts[pts.len() - 1], input_side(b, l.to.port).dir(), color, z);
            } else {
                wire(&painter, s(from), s(to), color, z);
            }
            // A dot where a signal branches off to several inputs.
            if d.links.iter().filter(|o| o.from == l.from).count() > 1 {
                painter.circle_filled(s(from + vec2(12.0, 0.0)), 3.0 * z.max(0.7), color);
            }
        }
        // A link being dragged, or waiting for its second tap.
        if let Drag::Link { from } = self.drag
            && let (Some(b), Some(p)) = (d.block(from.block), pointer)
        {
            wire(&painter, s(output_pos(b)), p, pal.accent, z);
        }

        let title_font = FontId::proportional(15.0 * z);
        let name_font = FontId::proportional(12.5 * z);
        for b in &d.blocks {
            let r = Rect::from_min_max(s(block_rect(b).min), s(block_rect(b).max));
            if !r.intersects(rect.expand(50.0)) {
                continue;
            }
            let is_sel = selected == Some(b.id);
            let is_err = error_block == Some(b.id);
            let border = if is_err {
                pal.error
            } else if is_sel {
                pal.accent
            } else {
                pal.block_border
            };
            let width = if is_sel || is_err { 2.4 } else { 1.4 };
            let radius = 1.5 * z;
            let round = round_sum_sides(b);
            if is_sel {
                if round.is_some() {
                    painter.circle_filled(r.center(), r.width() * 0.5 + 4.0, pal.accent.gamma_multiply(0.12));
                } else {
                    painter.rect_filled(r.expand(4.0), radius, pal.accent.gamma_multiply(0.12));
                }
            }
            if let Some(sides) = &round {
                // A round sum, with each sign just inside the place its wire comes in.
                painter.circle(r.center(), r.width() * 0.5, pal.block, Stroke::new(width, border));
                for (k, side) in sides.iter().enumerate() {
                    let sign = b.signs().get(k).copied().unwrap_or(1.0);
                    let p = s(input_pos(b, k)) + side.dir() * (12.0 * z);
                    let (h, st) = (4.5 * z, Stroke::new(1.8 * z.max(0.7), pal.text));
                    painter.line_segment([p - vec2(h, 0.0), p + vec2(h, 0.0)], st);
                    if sign >= 0.0 {
                        painter.line_segment([p - vec2(0.0, h), p + vec2(0.0, h)], st);
                    }
                }
            } else if b.kind == Kind::Gain {
                // A gain is drawn as the usual triangle.
                let tri =
                    vec![r.left_top() + vec2(4.0 * z, 2.0 * z), pos2(r.right() - 4.0 * z, r.center().y), r.left_bottom() + vec2(4.0 * z, -2.0 * z)];
                painter.add(Shape::convex_polygon(tri, pal.block, Stroke::new(width, border)));
            } else {
                painter.rect(r, radius, pal.block, Stroke::new(width, border), StrokeKind::Inside);
            }
            if round.is_none() {
                self.symbol(&painter, b, r, &title_font, pal);
            }
            if round.is_none() {
                painter.text(
                    pos2(r.center().x, r.bottom() + 4.0 * z),
                    Align2::CENTER_TOP,
                    &b.name,
                    name_font.clone(),
                    if is_err { pal.error } else { pal.text },
                );
            }
            if b.kind == Kind::Scope
                && let Some(trace) = sim.and_then(|res| res.scopes.iter().find(|t| t.block == b.id).map(|t| (res, t)))
            {
                scope_trace(&painter, r, trace.0, trace.1, pal, z);
            }

            // Ports: an open arrowhead into the block for each input (red until it is linked) and
            // one out of it for the output.
            for k in 0..b.inputs() {
                let p = s(input_pos(b, k));
                let linked = d.source_of(Port { block: b.id, port: k }).is_some();
                if !linked {
                    let h = 6.0 * z.max(0.7);
                    let (dv, n) = (input_side(b, k).dir(), vec2(-input_side(b, k).dir().y, input_side(b, k).dir().x));
                    painter.add(Shape::line(vec![p - dv * (h * 1.6) + n * h, p - dv * 2.0, p - dv * (h * 1.6) - n * h], Stroke::new(1.6, pal.error)));
                }
                if b.kind == Kind::Sum && round.is_none() {
                    let sign = b.signs().get(k).copied().unwrap_or(1.0);
                    painter.text(
                        p + vec2(8.0 * z, 0.0),
                        Align2::LEFT_CENTER,
                        if sign < 0.0 { "−" } else { "+" },
                        FontId::proportional(14.0 * z),
                        pal.text,
                    );
                }
            }
            if b.kind.outputs() > 0 {
                let p = s(output_pos(b));
                let pending = self.pending == Some(Port { block: b.id, port: 0 });
                let h = 6.0 * z.max(0.7);
                let used = d.links.iter().any(|l| l.from.block == b.id);
                if pending {
                    painter.circle_stroke(p + vec2(h, 0.0), h + 7.0, Stroke::new(2.0, pal.accent));
                }
                if !used || pending {
                    let col = if pending { pal.accent } else { pal.link };
                    painter.add(Shape::line(vec![p + vec2(2.0, -h), p + vec2(2.0 + h * 1.6, 0.0), p + vec2(2.0, h)], Stroke::new(1.6, col)));
                }
            }
        }

        if d.blocks.is_empty() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Arrastra aquí bloques desde la biblioteca, o abre un ejemplo",
                FontId::proportional(17.0),
                pal.text_dim,
            );
        }
    }

    fn symbol(&self, painter: &egui::Painter, b: &Block, r: Rect, font: &FontId, pal: &theme::Palette) {
        let z = self.zoom;
        let c = r.center();
        let text = |t: &str, f: &FontId| {
            painter.text(c, Align2::CENTER_CENTER, t, f.clone(), pal.text);
        };
        let clip =
            |s: &str, n: usize| if s.chars().count() > n { format!("{}…", s.chars().take(n - 1).collect::<String>()) } else { s.to_string() };
        match b.kind {
            Kind::TransferFn => {
                let num = clip(&poly_text(b.param("num")), 16);
                let den = clip(&poly_text(b.param("den")), 16);
                let f = FontId::proportional(13.5 * z);
                painter.text(c - vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, num, f.clone(), pal.text);
                painter.line_segment([c + vec2(-r.width() * 0.38, 0.0), c + vec2(r.width() * 0.38, 0.0)], Stroke::new(1.2, pal.text));
                painter.text(c + vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, den, f, pal.text);
            }
            Kind::Scope => {
                let screen = Rect::from_center_size(c, vec2(r.width() * 0.62, r.height() * 0.5).min(vec2(80.0 * z, 40.0 * z)));
                painter.rect_filled(screen, 0.0, pal.plot_bg);
                painter.rect_stroke(screen, 0.0, Stroke::new(1.2, pal.block_border), StrokeKind::Inside);
                let pts: Vec<Pos2> = (0..=24)
                    .map(|k| {
                        let f = k as f32 / 24.0;
                        pos2(screen.left() + f * screen.width(), screen.center().y - (f * 9.0).sin() * screen.height() * 0.3 * (1.0 - f * 0.5))
                    })
                    .collect();
                painter.add(Shape::line(pts, Stroke::new(1.6, pal.series[0])));
            }
            Kind::Saturation => {
                let w = 22.0 * z;
                let pts = vec![c + vec2(-w, w * 0.6), c + vec2(-w * 0.45, w * 0.6), c + vec2(w * 0.45, -w * 0.6), c + vec2(w, -w * 0.6)];
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::Step => {
                let w = 20.0 * z;
                let pts = vec![c + vec2(-w, w * 0.6), c + vec2(0.0, w * 0.6), c + vec2(0.0, -w * 0.6), c + vec2(w, -w * 0.6)];
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::Sine => {
                let w = 24.0 * z;
                let pts: Vec<Pos2> = (0..=30)
                    .map(|k| {
                        let f = k as f32 / 30.0;
                        c + vec2(-w + 2.0 * w * f, -(f * std::f32::consts::TAU).sin() * w * 0.5)
                    })
                    .collect();
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::Ramp => {
                let w = 20.0 * z;
                painter.add(Shape::line(vec![c + vec2(-w, w * 0.6), c + vec2(w, -w * 0.6)], Stroke::new(2.0, pal.text)));
            }
            Kind::Pulse => {
                let w = 22.0 * z;
                let h = w * 0.55;
                let pts = vec![
                    c + vec2(-w, h),
                    c + vec2(-w * 0.6, h),
                    c + vec2(-w * 0.6, -h),
                    c + vec2(-w * 0.1, -h),
                    c + vec2(-w * 0.1, h),
                    c + vec2(w * 0.3, h),
                    c + vec2(w * 0.3, -h),
                    c + vec2(w * 0.8, -h),
                    c + vec2(w * 0.8, h),
                    c + vec2(w, h),
                ];
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::Gain => {
                painter.text(c - vec2(10.0 * z, 0.0), Align2::CENTER_CENTER, clip(b.param("gain"), 7), font.clone(), pal.text);
            }
            Kind::Constant => text(&clip(b.param("value"), 9), font),
            Kind::Clock => text("t", &FontId::proportional(20.0 * z)),
            Kind::Sum => text("Σ", &FontId::proportional(24.0 * z)),
            Kind::Product => text("×", &FontId::proportional(24.0 * z)),
            Kind::Integrator => text("1/s", &FontId::proportional(18.0 * z)),
            Kind::Derivative => text("du/dt", font),
            Kind::Pid => text("PID", &FontId::proportional(18.0 * z)),
            Kind::Delay => text(&format!("T = {}", clip(b.param("delay"), 6)), font),
            Kind::Function => text(&format!("f(u) = {}", clip(b.param("expr"), 12)), &FontId::proportional(13.0 * z)),
            Kind::DiscreteTf => {
                let num = clip(&poly_text_in(b.param("num"), 'z'), 16);
                let den = clip(&poly_text_in(b.param("den"), 'z'), 16);
                let f = FontId::proportional(13.5 * z);
                painter.text(c - vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, num, f.clone(), pal.text);
                painter.line_segment([c + vec2(-r.width() * 0.38, 0.0), c + vec2(r.width() * 0.38, 0.0)], Stroke::new(1.2, pal.text));
                painter.text(c + vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, den, f, pal.text);
                painter.text(
                    r.right_bottom() - vec2(6.0 * z, 4.0 * z),
                    Align2::RIGHT_BOTTOM,
                    format!("T={}", clip(b.param("ts"), 6)),
                    FontId::proportional(10.0 * z),
                    pal.text_dim,
                );
            }
            Kind::UnitDelay => text("1/z", &FontId::proportional(18.0 * z)),
            Kind::ZeroOrderHold => {
                let w = 20.0 * z;
                let h = 10.0 * z;
                let pts = vec![
                    c + vec2(-w, h),
                    c + vec2(-w * 0.5, h),
                    c + vec2(-w * 0.5, 0.0),
                    c + vec2(0.0, 0.0),
                    c + vec2(0.0, -h),
                    c + vec2(w * 0.5, -h),
                    c + vec2(w * 0.5, -h * 0.4),
                    c + vec2(w, -h * 0.4),
                ];
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::LtiSystem => {
                painter.text(c - vec2(0.0, 9.0 * z), Align2::CENTER_CENTER, "LTI", FontId::proportional(15.0 * z), pal.text);
                painter.text(c + vec2(0.0, 11.0 * z), Align2::CENTER_CENTER, clip(b.param("sys"), 16), FontId::monospace(12.0 * z), pal.text_dim);
            }
            Kind::Abs => text("|u|", &FontId::proportional(18.0 * z)),
            Kind::Sign => {
                // The signum staircase: low, a jump at the origin, high.
                let w = 20.0 * z;
                let h = w * 0.55;
                let pts = vec![c + vec2(-w, h), c + vec2(0.0, h), c + vec2(0.0, -h), c + vec2(w, -h)];
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::DeadZone => {
                // Flat in the middle, sloping away on both sides.
                let w = 22.0 * z;
                let a = w * 0.35;
                let pts = vec![c + vec2(-w, -w * 0.5), c + vec2(-a, 0.0), c + vec2(a, 0.0), c + vec2(w, w * 0.5)];
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::Quantizer => {
                // A rising staircase.
                let w = 22.0 * z;
                let h = w * 0.5;
                let mut pts = Vec::new();
                for i in 0..4 {
                    let x0 = -w + (i as f32) * (2.0 * w / 4.0);
                    let x1 = -w + ((i + 1) as f32) * (2.0 * w / 4.0);
                    let y = h - (i as f32) * (2.0 * h / 3.0);
                    pts.push(c + vec2(x0, y));
                    pts.push(c + vec2(x1, y));
                }
                painter.add(Shape::line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::Bias => text(&format!("u + {}", clip(b.param("bias"), 6)), &FontId::proportional(13.0 * z)),
            Kind::MinMax => {
                let op = b.param("op").trim().to_lowercase();
                let label = if op.starts_with("min") || op.starts_with("mín") || op.starts_with("men") { "mín" } else { "máx" };
                text(label, &FontId::proportional(16.0 * z));
            }
            Kind::Relay => {
                // The hysteresis loop: a lower branch switching up, an upper branch switching down.
                let w = 20.0 * z;
                let h = 11.0 * z;
                let a = 7.0 * z;
                painter.add(Shape::line(vec![c + vec2(-w, h), c + vec2(a, h), c + vec2(a, -h)], Stroke::new(2.0, pal.text)));
                painter.add(Shape::line(vec![c + vec2(w, -h), c + vec2(-a, -h), c + vec2(-a, h)], Stroke::new(2.0, pal.text)));
            }
            Kind::RateLimiter => {
                // A ramp that levels off: the output can only rise so fast.
                let w = 22.0 * z;
                let h = w * 0.5;
                painter.add(Shape::line(vec![c + vec2(-w, h), c + vec2(w * 0.1, -h), c + vec2(w, -h)], Stroke::new(2.0, pal.text)));
            }
            Kind::DiscreteIntegrator => {
                let f = FontId::proportional(13.5 * z);
                painter.text(c - vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, "T", f.clone(), pal.text);
                painter.line_segment([c + vec2(-r.width() * 0.3, 0.0), c + vec2(r.width() * 0.3, 0.0)], Stroke::new(1.2, pal.text));
                painter.text(c + vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, "z − 1", f, pal.text);
            }
            Kind::Lookup => {
                // A nonlinear curve through its breakpoints.
                let w = 22.0 * z;
                let h = 13.0 * z;
                let pts = vec![c + vec2(-w, h), c + vec2(-w * 0.3, h * 0.1), c + vec2(w * 0.35, -h * 0.4), c + vec2(w, -h)];
                painter.add(Shape::line(pts.clone(), Stroke::new(2.0, pal.text)));
                for p in &pts {
                    painter.circle_filled(*p, 1.8 * z, pal.text);
                }
            }
            Kind::Switch => {
                // A throw selecting one of two inputs onto the output.
                let w = 20.0 * z;
                let h = 11.0 * z;
                let in_hi = c + vec2(-w, -h);
                let in_lo = c + vec2(-w, h);
                let out = c + vec2(w, 0.0);
                let pivot = c + vec2(-w * 0.2, 0.0);
                painter.line_segment([pivot, out], Stroke::new(2.0, pal.text));
                painter.line_segment([in_lo, pivot], Stroke::new(2.0, pal.text));
                painter.line_segment([in_hi, c + vec2(-w * 0.45, -h * 0.55)], Stroke::new(2.0, pal.text_dim));
                for p in [in_hi, in_lo, out] {
                    painter.circle_filled(p, 1.8 * z, pal.text);
                }
            }
            Kind::Noise => {
                // A jagged random trace.
                let w = 22.0 * z;
                let h = 12.0 * z;
                let ys = [0.2f32, -0.7, 0.5, -0.3, 0.9, -0.5, 0.3];
                let step = 2.0 * w / (ys.len() as f32 - 1.0);
                let pts: Vec<_> = ys.iter().enumerate().map(|(i, yy)| c + vec2(-w + i as f32 * step, yy * h)).collect();
                painter.add(Shape::line(pts, Stroke::new(1.8, pal.text)));
            }
            Kind::WeightedSum => {
                painter.text(c - vec2(0.0, 6.0 * z), Align2::CENTER_CENTER, "Σ", FontId::proportional(20.0 * z), pal.text);
                painter.text(c + vec2(0.0, 12.0 * z), Align2::CENTER_CENTER, "wᵢ·uᵢ", FontId::proportional(10.0 * z), pal.text_dim);
            }
            Kind::Backlash => {
                // The backlash loop: a slanted parallelogram (engaged branches plus the play).
                let w = 20.0 * z;
                let h = 11.0 * z;
                let a = 8.0 * z;
                let pts = vec![c + vec2(-w, h), c + vec2(w - a, h), c + vec2(w, -h), c + vec2(-w + a, -h)];
                painter.add(Shape::closed_line(pts, Stroke::new(2.0, pal.text)));
            }
            Kind::DiscreteDerivative => {
                let f = FontId::proportional(13.5 * z);
                painter.text(c - vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, "z − 1", f.clone(), pal.text);
                painter.line_segment([c + vec2(-r.width() * 0.3, 0.0), c + vec2(r.width() * 0.3, 0.0)], Stroke::new(1.2, pal.text));
                painter.text(c + vec2(0.0, 10.0 * z), Align2::CENTER_CENTER, "T·z", f, pal.text);
            }
            Kind::Lookup2D => {
                // A 2×2 grid: a surface read on two axes.
                let g = egui::Rect::from_center_size(c, egui::vec2(36.0 * z, 26.0 * z));
                painter.rect_stroke(g, 2.0, Stroke::new(1.6, pal.text), egui::StrokeKind::Inside);
                painter.line_segment([egui::pos2(g.left(), c.y), egui::pos2(g.right(), c.y)], Stroke::new(1.1, pal.text));
                painter.line_segment([egui::pos2(c.x, g.top()), egui::pos2(c.x, g.bottom())], Stroke::new(1.1, pal.text));
            }
            Kind::RandomPulses => {
                // A two-level square wave with uneven widths.
                let w = 22.0 * z;
                let hi = -8.0 * z;
                let lo = 8.0 * z;
                let segs = [(-1.0f32, hi), (-0.5, hi), (-0.5, lo), (0.0, lo), (0.0, hi), (0.4, hi), (0.4, lo), (1.0, lo)];
                let pts: Vec<_> = segs.iter().map(|(fx, yy)| c + vec2(fx * w, *yy)).collect();
                painter.add(Shape::line(pts, Stroke::new(1.8, pal.text)));
            }
            Kind::VarDelay => text("τ(t)", font),
            Kind::LimitedIntegrator => {
                text("1/s", &FontId::proportional(16.0 * z));
                let w = 16.0 * z;
                painter.line_segment([c + vec2(-w, -13.0 * z), c + vec2(w, -13.0 * z)], Stroke::new(1.4, pal.text_dim));
                painter.line_segment([c + vec2(-w, 13.0 * z), c + vec2(w, 13.0 * z)], Stroke::new(1.4, pal.text_dim));
            }
            Kind::Comparator => {
                let sym = match b.param("op").trim() {
                    ">=" | "≥" => "≥",
                    "<" => "<",
                    "<=" | "≤" => "≤",
                    "==" | "=" => "=",
                    "!=" | "≠" | "~=" => "≠",
                    _ => ">",
                };
                text(&format!("a {sym} b"), &FontId::proportional(14.0 * z));
            }
            Kind::LogicOp => text(&b.param("op").trim().to_uppercase(), &FontId::proportional(15.0 * z)),
            Kind::Chirp => {
                // A sine whose wavelength shrinks to the right.
                let w = 22.0 * z;
                let h = 10.0 * z;
                let pts: Vec<_> = (0..=40)
                    .map(|i| {
                        let fx = i as f32 / 40.0;
                        c + vec2(-w + fx * 2.0 * w, -h * (3.0 * fx + 20.0 * fx * fx).sin())
                    })
                    .collect();
                painter.add(Shape::line(pts, Stroke::new(1.6, pal.text)));
            }
            Kind::Ema => {
                // A smooth output over a faint jagged input.
                let w = 22.0 * z;
                let h = 10.0 * z;
                let jag = [0.2f32, -0.6, 0.5, -0.3, 0.7, -0.4, 0.3];
                let step = 2.0 * w / (jag.len() as f32 - 1.0);
                let jpts: Vec<_> = jag.iter().enumerate().map(|(i, yy)| c + vec2(-w + i as f32 * step, yy * h)).collect();
                painter.add(Shape::line(jpts, Stroke::new(1.0, pal.text_dim)));
                let spts: Vec<_> = (0..=30).map(|i| i as f32 / 30.0).map(|fx| c + vec2(-w + fx * 2.0 * w, -h * 0.4 * (fx * 6.0).sin())).collect();
                painter.add(Shape::line(spts, Stroke::new(2.0, pal.text)));
            }
            Kind::TrigHold => {
                // A held staircase with small trigger marks at the steps.
                let w = 22.0 * z;
                let h = 10.0 * z;
                let levels = [0.5f32, -0.2, 0.6, -0.5];
                let seg = 2.0 * w / levels.len() as f32;
                let mut pts = Vec::new();
                for (i, lv) in levels.iter().enumerate() {
                    pts.push(c + vec2(-w + i as f32 * seg, -lv * h));
                    pts.push(c + vec2(-w + (i + 1) as f32 * seg, -lv * h));
                }
                painter.add(Shape::line(pts, Stroke::new(1.8, pal.text)));
                for i in 1..levels.len() {
                    let x = -w + i as f32 * seg;
                    painter.line_segment([c + vec2(x, h * 0.95), c + vec2(x, h * 0.5)], Stroke::new(1.0, pal.accent));
                }
            }
            Kind::MovingAverage => {
                // Scattered samples with the mean line through them.
                let w = 20.0 * z;
                let h = 9.0 * z;
                let ys = [0.6f32, -0.3, 0.4, -0.5, 0.2, -0.1];
                let step = 2.0 * w / (ys.len() as f32 - 1.0);
                for (i, yy) in ys.iter().enumerate() {
                    painter.circle_filled(c + vec2(-w + i as f32 * step, yy * h), 1.6 * z, pal.text_dim);
                }
                painter.line_segment([c + vec2(-w, 0.0), c + vec2(w, 0.0)], Stroke::new(2.0, pal.text));
            }
            Kind::Rounding => {
                let sym = match b.param("mode").trim().to_lowercase().as_str() {
                    "piso" | "floor" | "suelo" => "⌊x⌋",
                    "techo" | "ceil" => "⌈x⌉",
                    "truncado" | "trunc" | "truncar" => "[x]",
                    _ => "⌊x⌉",
                };
                text(sym, &FontId::proportional(16.0 * z));
            }
            Kind::ZeroCross => {
                let w = 20.0 * z;
                let h = 9.0 * z;
                painter.line_segment([c + vec2(-w, 0.0), c + vec2(w, 0.0)], Stroke::new(1.0, pal.text_dim));
                let pts: Vec<_> =
                    (0..=30).map(|i| i as f32 / 30.0).map(|fx| c + vec2(-w + fx * 2.0 * w, -h * (fx * std::f32::consts::TAU).sin())).collect();
                painter.add(Shape::line(pts, Stroke::new(1.6, pal.text)));
                painter.line_segment([c + vec2(0.0, -h * 0.7), c + vec2(0.0, h * 0.7)], Stroke::new(1.2, pal.accent));
            }
        }
    }
}

/// A signal line with right angles: out of the source, across, and into the input.
/// A kind of block as it looks in a model, small: for the library.
pub fn kind_symbol(painter: &egui::Painter, kind: Kind, r: Rect) {
    let pal = theme::palette(false);
    let mut d = Diagram::default();
    let id = d.add(kind, [0.0, 0.0]);
    let Some(b) = d.block(id) else { return };
    let canvas = Canvas { zoom: (r.height() / 50.0).clamp(0.4, 1.0), ..Default::default() };
    if kind == Kind::Sum {
        // The library shows the sum round, as it is drawn in a model: + on the left, − below.
        let (c, rad) = (r.center(), r.height().min(r.width()) * 0.42);
        painter.circle(c, rad, pal.block, Stroke::new(1.0, pal.block_border));
        let (h, st) = (rad * 0.22, Stroke::new(1.3, pal.text));
        let plus = c - vec2(rad * 0.5, 0.0);
        painter.line_segment([plus - vec2(h, 0.0), plus + vec2(h, 0.0)], st);
        painter.line_segment([plus - vec2(0.0, h), plus + vec2(0.0, h)], st);
        let minus = c + vec2(0.0, rad * 0.5);
        painter.line_segment([minus - vec2(h, 0.0), minus + vec2(h, 0.0)], st);
        return;
    }
    if kind == Kind::Gain {
        // And the gain as its triangle.
        let tri = vec![r.left_top() + vec2(3.0, 2.0), pos2(r.right() - 3.0, r.center().y), r.left_bottom() + vec2(3.0, -2.0)];
        painter.add(Shape::convex_polygon(tri, pal.block, Stroke::new(1.0, pal.block_border)));
        let f = FontId::proportional(11.0 * canvas.zoom.max(0.8));
        painter.text(r.center() - vec2(r.width() * 0.12, 0.0), Align2::CENTER_CENTER, "K", f, pal.text);
        return;
    }
    painter.rect_filled(r, 0.0, pal.block);
    painter.rect_stroke(r, 0.0, Stroke::new(1.0, pal.block_border), StrokeKind::Inside);
    canvas.symbol(&painter.with_clip_rect(r.intersect(painter.clip_rect())), b, r, &FontId::proportional(13.0 * canvas.zoom), &pal);
}

fn wire(painter: &egui::Painter, a: Pos2, b: Pos2, color: Color32, zoom: f32) {
    // Between blocks of the same row the bend is halfway; down (or up) to another row it is
    // just before the block, so the wires leaving one source run together like a bus.
    let mid = if (a.y - b.y).abs() > 40.0 * zoom { (b.x - 22.0 * zoom).max(a.x + 12.0 * zoom) } else { a.x + ((b.x - a.x) * 0.5).max(12.0 * zoom) };
    let pts = if (a.y - b.y).abs() < 0.5 { vec![a, b] } else { vec![a, pos2(mid, a.y), pos2(mid, b.y), b] };
    painter.add(Shape::line(pts, Stroke::new(1.5, color)));
    arrow(painter, b, color, zoom);
}

/// What a scope recorded, drawn small on its screen.
fn scope_trace(painter: &egui::Painter, r: Rect, res: &SimResult, trace: &jeralab_engine::sim::ScopeTrace, pal: &theme::Palette, z: f32) {
    let screen = Rect::from_center_size(r.center(), vec2(r.width() * 0.62, r.height() * 0.5).min(vec2(80.0 * z, 40.0 * z))).shrink(2.0);
    painter.rect_filled(screen, 0.0, pal.plot_bg);
    let (t0, t1) = (res.t.first().copied().unwrap_or(0.0), res.t.last().copied().unwrap_or(1.0));
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for sig in &trace.signals {
        for v in sig {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
    }
    if !lo.is_finite() || t1 <= t0 {
        return;
    }
    if hi - lo < 1e-12 {
        lo -= 0.5;
        hi += 0.5;
    }
    for (k, sig) in trace.signals.iter().enumerate() {
        let stride = (sig.len() / 80).max(1);
        let pts: Vec<Pos2> = sig
            .iter()
            .zip(&res.t)
            .step_by(stride)
            .map(|(y, t)| {
                pos2(
                    screen.left() + ((t - t0) / (t1 - t0)) as f32 * screen.width(),
                    screen.bottom() - ((y - lo) / (hi - lo)) as f32 * screen.height(),
                )
            })
            .collect();
        painter.add(Shape::line(pts, Stroke::new(1.3, pal.series[k % pal.series.len()])));
    }
}

/// An arrowhead pointing right, its tip at the input port.
fn arrow(painter: &egui::Painter, tip: Pos2, color: Color32, zoom: f32) {
    arrow_to(painter, tip, vec2(1.0, 0.0), color, zoom);
}

/// An arrowhead travelling along `dir`, its tip at the input port.
fn arrow_to(painter: &egui::Painter, tip: Pos2, dir: Vec2, color: Color32, zoom: f32) {
    let s = 4.5 * zoom.max(0.7);
    let n = vec2(-dir.y, dir.x);
    painter.add(Shape::convex_polygon(vec![tip - dir * (s * 1.6) + n * s, tip, tip - dir * (s * 1.6) - n * s], color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_sums_take_inputs_from_the_left_below_and_above() {
        let mut d = Diagram::default();
        let id = d.add(Kind::Sum, [100.0, 100.0]);
        let sides = |d: &Diagram| round_sum_sides(d.block(id).unwrap());
        assert_eq!(sides(&d), Some(vec![Side::Left, Side::Bottom]));
        d.block_mut(id).unwrap().params = vec!["+|-".into()];
        assert_eq!(sides(&d), Some(vec![Side::Left, Side::Top]));
        d.block_mut(id).unwrap().params = vec!["++-".into()];
        let b = d.block(id).unwrap();
        assert_eq!(input_pos(b, 1), pos2(100.0, 100.0 + SUM_D / 2.0));
        assert_eq!(input_pos(b, 2), pos2(100.0, 100.0 - SUM_D / 2.0));
        // Four inputs no longer fit round: a box with them all on the left.
        d.block_mut(id).unwrap().params = vec!["++--".into()];
        assert_eq!(sides(&d), None);
        assert_eq!(input_side(d.block(id).unwrap(), 3), Side::Left);
    }

    #[test]
    fn no_wire_of_an_example_runs_through_a_block() {
        for d in jeralab_engine::diagram::examples() {
            for l in &d.links {
                let (a, b) = (d.block(l.from.block).unwrap(), d.block(l.to.block).unwrap());
                let pts = route(&d, l).unwrap_or_else(|| plain_path(output_pos(a), input_pos(b, l.to.port)));
                for w in pts.windows(2) {
                    let seg = Rect::from_two_pos(w[0], w[1]);
                    for o in d.blocks.iter().filter(|o| o.id != a.id && o.id != b.id) {
                        assert!(!seg.intersects(block_rect(o).shrink(2.0)), "{}: the wire {} → {} runs through {}", d.name, a.name, b.name, o.name);
                    }
                }
            }
        }
    }

    #[test]
    fn polynomials_read_in_powers_of_s() {
        assert_eq!(poly_text("[2 3 1]"), "2s² + 3s + 1");
        assert_eq!(poly_text("[1 0 -4]"), "s² − 4");
        assert_eq!(poly_text("K"), "K", "an expression that needs the workspace stays as written");
    }

    #[test]
    fn a_tap_near_a_port_finds_it_before_the_block() {
        let mut d = Diagram::default();
        let g = d.add(Kind::Gain, [100.0, 100.0]);
        let c = Canvas { offset: Vec2::ZERO, zoom: 1.0, ..Default::default() };
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let b = d.block(g).cloned().expect("the block just added");
        assert_eq!(c.hit(&d, rect, output_pos(&b) + vec2(-8.0, 3.0)), Hit::Output(Port { block: g, port: 0 }));
        assert_eq!(c.hit(&d, rect, pos2(100.0, 100.0)), Hit::Block(g));
        assert_eq!(c.hit(&d, rect, pos2(700.0, 500.0)), Hit::Nothing);
    }
}

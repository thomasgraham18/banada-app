//! The slab with the block world, Mr. Walrus and the ice. While Minecraft
//! downloads, the world stands as far as the download is: block after block
//! falls into its place. It can be turned, a block hops out when it is
//! clicked, and somebody in the ice looks after the pointer.
//!
//! Everything is in the drawing's own numbers (`layout` says where it goes in
//! the window).

use std::{f32::consts::PI, sync::Arc};

use banada_ui as kit;
use eframe::egui::{self, epaint::Mesh, pos2, vec2, Color32, CursorIcon, Painter, Pos2, Rect, Sense, Shape, Vec2};

use super::vox::{light, Block, Blocks, Camera, Cell, Face, Fit, Look, Pen, Rng, Seen, AMBER, BLUE, CYAN, LINE, MINT, VIOLET, WARM};

const NIGHT: Color32 = Color32::from_rgb(4, 7, 26);
const EYES: Color32 = Color32::from_rgb(0xe9, 0xfd, 0xff);

/// The world: so many blocks to a side, and the size of one.
const SIDE: i32 = 12;
const BLOCK: f32 = 0.46;
const HALF: f32 = SIDE as f32 * BLOCK / 2.0;
const AT: [f32; 3] = [-0.75, 0.0, -0.35];
const HOME: f32 = PI / 4.6;
/// The slab's middle, half its sides, and how thick it is.
const SLAB: f32 = 2.05;
const REACH: Vec2 = vec2(6.7, 4.35);
const THICK: f32 = 0.95;
const WALRUS: [f32; 3] = [7.25, 0.0, -1.0];
/// How tall Mr. Walrus is there, and how wide for that.
const TALL: f32 = 262.0;
/// A unit of his model, and how far his foot stands over his mark.
const UNIT: f32 = WALRUS_WIDE / 29.7;
const FOOT: f32 = WALRUS_WIDE * 0.07;
pub const WALRUS_WIDE: f32 = TALL / 0.74;
/// The block of ice.
const ICE: i32 = 6;
const ICE_SIZE: f32 = 2.12;
const ICE_AT: [f32; 3] = [4.95, ICE_SIZE / 2.0, 2.1];

/// More new blocks at once than this don't fall one by one.
const MANY: usize = 400;
const FALL: f32 = 0.3;
const HOP: f32 = 0.52;

fn camera() -> Camera {
    Camera::new([0.0, 12.2, 22.0], [0.0, 1.9, 0.0], 1690.0, pos2(1165.0, 590.0))
}

/// The places in the drawing the page is laid out by.
#[derive(Clone, Copy)]
pub struct Marks {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    /// The middle of Mr. Walrus's foot, and over his head at his highest.
    pub walrus: Pos2,
    pub walrus_top: f32,
    /// Under the ice.
    pub ice_x: f32,
}

pub fn marks() -> Marks {
    let c = camera();
    let walrus = c.at(WALRUS) + vec2(0.0, 10.0);
    Marks { left: 810.0, right: 1845.0, bottom: c.at([SLAB, -THICK, REACH.y]).y + 2.0, walrus, walrus_top: walrus.y - FOOT - kit::igloo_art::WALRUS_REACHES * UNIT, ice_x: c.at([ICE_AT[0], 0.0, ICE_AT[2]]).x }
}

/// The block of ice in the drawing: its outline's box.
pub fn ice_area() -> Rect {
    let c = camera();
    let seen = c.turned(ICE_AT, 0.5);
    let h = ICE_SIZE / 2.0;
    let up = h + ICE_SIZE / ICE as f32;
    let corner = |i: usize| seen.at([[-h, h][i & 1], [-h, up][i >> 1 & 1], [-h, h][i >> 2]]);
    Rect::from_points(&std::array::from_fn::<_, 8, _>(corner))
}

/// Every block of the world, in the order they come: from the bottom up and
/// from the back to the front, so a new one never lands behind another.
fn plan() -> Vec<Block> {
    let mut r = Rng(11);
    let high = |x: i32, z: i32| {
        let far = ((x - 2) as f32).hypot((z - 2) as f32);
        6 + i32::from(far < 4.9) + i32::from(far < 3.4) + i32::from(far < 1.9)
    };
    let pond = |x: i32, z: i32| (1..=4).contains(&x) && (8..=10).contains(&z) && (x, z) != (1, 8) && (x, z) != (4, 10);
    let mut world = Blocks::new(BLOCK, [0.0; 3]);
    let block = |x, y, z, color, fill| Block { cell: [x, y, z], color, fill, lit: 0.0 };
    for x in 0..SIDE {
        for z in 0..SIDE {
            let h = high(x, z);
            let grass = 1 + i32::from(r.next() < 0.45);
            for y in 0..h {
                let mut color = if y >= h - grass {
                    MINT
                } else if y >= 3 - i32::from(r.next() < 0.4) {
                    AMBER
                } else {
                    VIOLET
                };
                if pond(x, z) && y == h - 1 {
                    continue;
                }
                if pond(x, z) && y == h - 2 {
                    color = BLUE;
                }
                world.put(block(x, y, z, color, if color == MINT { 1.35 } else { 1.15 }));
            }
        }
    }
    for (x, z, trunk) in [(9, 1, 2), (2, 2, 1)] {
        let h = high(x, z);
        for y in 0..trunk {
            world.put(block(x, h + y, z, AMBER, 1.0));
        }
        for (a, b, y) in (-1..2).flat_map(|a| (-1..2).flat_map(move |b| (0..2).map(move |y| (a, b, y)))) {
            world.put(block(x + a, h + trunk + y, z + b, CYAN, 1.5));
        }
        world.put(block(x, h + trunk + 2, z, CYAN, 1.5));
    }
    // The igloo, its door lit.
    let (x, y, z) = (6, 6, 5);
    for (a, b, up) in (0..5).flat_map(|a| (0..5).flat_map(move |b| (0..4).map(move |up| (a, b, up)))) {
        let edges = i32::from(a % 4 == 0) + i32::from(b % 4 == 0);
        if up == 2 && edges == 2 || up == 3 && edges > 0 {
            continue;
        }
        world.put(block(x + a, y + up, z + b, WARM, 1.5));
    }
    for up in 0..2 {
        if let Some(door) = world.get_mut([x + 2, y + up, z + 4]) {
            (door.color, door.lit) = (AMBER, 0.9);
        }
    }
    let mut all: Vec<Block> = world.all().copied().collect();
    all.sort_by_key(|b| (b.cell[1], b.cell[0] + b.cell[2], b.cell[0]));
    all
}

fn standing(blocks: &[Block], up: f32) -> Blocks {
    let mut out = Blocks::new(BLOCK, [-HALF, up, -HALF]);
    blocks.iter().for_each(|b| out.put(*b));
    out
}

struct Grab {
    from: Pos2,
    turn: f32,
    face: Face,
    /// It went far enough to be a turn, not a click.
    turned: bool,
    speed: f32,
}

struct Hop {
    block: Block,
    way: Cell,
    age: f32,
}

/// A little square: dust of a block, or a chip of ice.
struct Bit {
    at: Pos2,
    speed: Vec2,
    color: Color32,
    age: f32,
    life: f32,
    size: f32,
}

/// What it is drawn for: when this changes, the world is drawn anew.
#[derive(PartialEq, Clone, Copy)]
struct Drawn {
    fit: Fit,
    pixels: f32,
    turn: f32,
}

/// What the page wants of the scene.
pub struct Wanted {
    /// How much of the world stands, 0 to 1.
    pub share: f32,
    /// Somebody is still in the ice.
    pub ice: bool,
    pub moves: bool,
}

pub struct World {
    plan: Vec<Block>,
    here: Blocks,
    /// So many of the plan are there or on their way, and so many should be.
    put: usize,
    started: bool,
    falling: Vec<(Block, f32)>,
    hops: Vec<Hop>,
    bits: Vec<Bit>,
    turn: f32,
    spin: f32,
    grab: Option<Grab>,
    faces: Vec<Face>,
    mesh: Arc<Mesh>,
    drawn: Option<Drawn>,
    ground: Arc<Mesh>,
    ground_for: Option<(Fit, f32)>,
    ice: (Blocks, Blocks),
    /// Where they look, and since when the ice shakes and how cracked it is.
    look: Vec2,
    knocked: Option<f64>,
    cracks: u32,
    /// Mr. Walrus's move, and since when.
    act: Option<(&'static str, f64)>,
    was_working: bool,
    dice: Rng,
}

impl Default for World {
    fn default() -> Self {
        let plan = plan();
        let here = standing(&plan, 0.0);
        let (h, unit) = (ICE_SIZE / 2.0, ICE_SIZE / ICE as f32);
        let mut ice = (Blocks::new(unit, [-h; 3]), Blocks::new(unit, [-h; 3]));
        let gone = [[0, 5, 5], [0, 4, 5], [1, 5, 5], [5, 5, 0], [5, 0, 5]];
        for (x, y, z) in (0..ICE).flat_map(|x| (0..ICE).flat_map(move |y| (0..ICE).map(move |z| (x, y, z)))) {
            if !gone.contains(&[x, y, z]) {
                ice.0.put(Block { cell: [x, y, z], color: CYAN, fill: 1.7, lit: 0.0 });
            }
        }
        // Snow on it: from the first to the last block of each row.
        for (x, from, to) in [(0, 1, 3), (1, 0, 4), (2, 0, 5), (3, 0, 5), (4, 1, 3), (5, 2, 2)] {
            for z in from..=to {
                ice.1.put(Block { cell: [x, ICE, z], color: WARM, fill: 4.3, lit: 0.0 });
            }
        }
        World {
            put: plan.len(),
            plan,
            here,
            started: false,
            falling: Vec::new(),
            hops: Vec::new(),
            bits: Vec::new(),
            turn: HOME,
            spin: 0.0,
            grab: None,
            faces: Vec::new(),
            mesh: Arc::default(),
            drawn: None,
            ground: Arc::default(),
            ground_for: None,
            ice,
            look: Vec2::ZERO,
            knocked: None,
            cracks: 0,
            act: None,
            was_working: false,
            dice: Rng(5),
        }
    }
}

impl World {
    /// Mr. Walrus's next move.
    pub fn act(&mut self, clip: &'static str, now: f64) {
        self.act = Some((clip, now));
    }

    /// Draws the scene in `painter`'s room and takes what is done to it.
    /// Buttons over it come after, and win.
    pub fn show(&mut self, ui: &egui::Ui, painter: &Painter, fit: Fit, wanted: &Wanted) {
        let (now, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.05)));
        let moves = wanted.moves && kit::smooth::watched(ui.ctx());
        self.touched(ui, fit, wanted, now, dt);
        let was = (self.put, self.falling.len(), self.hops.len());
        self.go_on(wanted, moves, dt);
        if was != (self.put, self.falling.len(), self.hops.len()) {
            self.drawn = None;
        }
        let working = wanted.share < 1.0;
        if self.was_working != working {
            self.act(if working { "nod" } else { "pleased" }, now);
            self.was_working = working;
        }

        let pixels = ui.ctx().pixels_per_point();
        // Thin, but never thinner than a clear line on the screen.
        let line = 2.1f32.max(1.35 / fit.scale);
        let c = camera();
        let look = Look { line, grid: 0.38, glow: 1.0, clear: None, faded: 0.0 };
        if self.ground_for != Some((fit, pixels)) {
            let mut pen = Pen::new(fit, pixels);
            ground(&mut pen, &c, line);
            (self.ground, self.ground_for) = (Arc::new(pen.mesh), Some((fit, pixels)));
        }
        painter.add(Shape::mesh(self.ground.clone()));

        let seen = c.turned(AT, self.turn);
        let drawn = Drawn { fit, pixels, turn: self.turn };
        if self.drawn != Some(drawn) {
            let mut pen = Pen::new(fit, pixels);
            self.shade(&mut pen, &seen);
            if self.put < self.plan.len() || !self.falling.is_empty() {
                let mut all = standing(&self.plan, 0.0);
                for block in &self.plan {
                    if let Some(b) = all.get_mut(block.cell) {
                        (b.color, b.fill, b.lit) = (LINE, 0.25, 0.0);
                    }
                }
                pen.blocks(&all.faces(&seen), Look { line: line * 0.75, grid: 0.22, glow: 0.0, clear: None, faded: 0.4 });
            }
            self.faces = self.here.faces(&seen);
            pen.blocks(&self.faces, look);
            // The light from the igloo's door.
            if self.faces.iter().any(|f| f.block.lit > 0.0 && f.side == [0, 0, 1]) {
                let door = seen.at([8.5 * BLOCK - HALF, 7.0 * BLOCK, 10.2 * BLOCK - HALF]);
                pen.blob(door, Vec2::splat(120.0), light(AMBER, 0.36), 0.3);
            }
            (self.mesh, self.drawn) = (Arc::new(pen.mesh), Some(drawn));
        }
        painter.add(Shape::mesh(self.mesh.clone()));

        let mut pen = Pen::new(fit, pixels);
        for (block, age) in self.falling.iter().filter(|(_, age)| *age > 0.0) {
            let left = 1.0 - age / FALL;
            let one = standing(&[*block], left * left * 2.4);
            pen.blocks(&one.faces(&seen), Look { glow: 0.6, ..look });
        }
        for hop in &self.hops {
            let out = (hop.age / HOP * PI).sin() * 1.15;
            let mut one = standing(&[hop.block], 0.0);
            one.origin = std::array::from_fn(|i| one.origin[i] + hop.way[i] as f32 * out);
            pen.blocks(&one.faces(&seen), Look { line: line * 1.15, ..look });
        }
        if moves && !working && self.falling.is_empty() {
            snow(&mut pen, now);
        }
        let foot = marks().walrus;
        pen.blob(foot - vec2(0.0, 14.0), vec2(150.0, 30.0), NIGHT.gamma_multiply(0.8), 0.4);
        painter.add(Shape::mesh(pen.mesh));

        self.walrus(painter, fit, moves, now);

        let mut pen = Pen::new(fit, pixels);
        if wanted.ice {
            self.paint_ice(&mut pen, &c, line, moves, now);
        }
        for bit in &self.bits {
            let r = Rect::from_center_size(bit.at, Vec2::splat(bit.size));
            pen.outline(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], 1.6, bit.color.gamma_multiply(1.0 - bit.age / bit.life));
        }
        painter.add(Shape::mesh(pen.mesh));
        if moves {
            kit::smooth::next(ui.ctx());
        }
    }

    /// The pointer: a block, the ice, or Mr. Walrus.
    fn touched(&mut self, ui: &egui::Ui, fit: Fit, wanted: &Wanted, now: f64, dt: f32) {
        let m = marks();
        let area = fit.area(Rect::from_min_max(pos2(m.left, 200.0), pos2(m.right, m.bottom))).intersect(ui.clip_rect());
        let response = ui.interact(area, ui.scope_id().with("simple-world"), Sense::drag());
        let ice = ice_area();
        if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
            let away = (fit.back(p) - ice.center()) / 260.0;
            let look = away.clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
            self.look += (look - self.look) * (dt * 14.0).min(1.0);
        }
        let him = Rect::from_min_max(m.walrus - vec2(115.0, TALL), m.walrus + vec2(115.0, 0.0));
        let block = |p: Pos2, faces: &[Face]| faces.iter().rev().find(|f| f.has(p)).cloned();
        if response.drag_started() || response.is_pointer_button_down_on() && self.grab.is_none() && ui.input(|i| i.pointer.any_pressed()) {
            if let Some(at) = response.interact_pointer_pos() {
                let p = fit.back(at);
                if wanted.ice && ice.contains(p) {
                    self.cracks = (self.cracks + 1).min(3);
                    self.knocked = Some(now);
                    self.burst(ice.center() - vec2(0.0, 40.0), CYAN, 5, 120.0, wanted.moves);
                } else if him.contains(p) {
                    self.act("surprised", now);
                } else if let Some(face) = block(p, &self.faces) {
                    self.spin = 0.0;
                    self.grab = Some(Grab { from: at, turn: self.turn, face, turned: false, speed: 0.0 });
                }
            }
        }
        if let (Some(grab), Some(at)) = (&mut self.grab, ui.input(|i| i.pointer.latest_pos())) {
            grab.turned |= (at.x - grab.from.x).abs() > 5.0;
            if grab.turned {
                let turn = grab.turn - (at.x - grab.from.x) / fit.scale / 230.0;
                grab.speed += ((turn - self.turn) / dt.max(0.001) - grab.speed) * 0.4;
                self.turn = turn;
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            if let Some(grab) = self.grab.take() {
                if grab.turned && wanted.moves {
                    self.spin = grab.speed.clamp(-9.0, 9.0);
                } else if !grab.turned && wanted.moves {
                    self.hop(&grab.face);
                }
            }
        }
        if self.grab.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if let Some(p) = response.hover_pos().map(|p| fit.back(p)) {
            if wanted.ice && ice.contains(p) || him.contains(p) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            } else if self.faces.iter().any(|f| f.has(p)) {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
    }

    fn hop(&mut self, face: &Face) {
        if let Some(block) = self.here.take(face.block.cell) {
            self.hops.push(Hop { block, way: face.side, age: 0.0 });
            self.burst(face.middle(), block.color, 7, 150.0, true);
            self.drawn = None;
        }
    }

    fn burst(&mut self, at: Pos2, color: Color32, count: usize, speed: f32, moves: bool) {
        for _ in 0..if moves { count } else { 0 } {
            let mut roll = || self.dice.next();
            let (sin, cos) = (roll() * 2.0 * PI).sin_cos();
            let v = speed * (0.4 + roll());
            let bit = Bit { at, speed: vec2(cos * v, sin * v - speed * 0.7), color, age: 0.0, life: 0.5 + roll() * 0.5, size: 3.0 + roll() * speed / 40.0 };
            self.bits.push(bit);
        }
    }

    /// Blocks come, hop and turn on.
    fn go_on(&mut self, wanted: &Wanted, moves: bool, dt: f32) {
        let want = (wanted.share.clamp(0.0, 1.0) * self.plan.len() as f32).round() as usize;
        if self.put > want {
            (self.put, self.here) = (want, standing(&self.plan[..want], 0.0));
            self.falling.clear();
            self.hops.clear();
        }
        let missing = want - self.put;
        if missing > 0 && (!moves || !self.started || missing > MANY) {
            for block in &self.plan[self.put..want] {
                self.here.put(*block);
            }
            self.put = want;
        } else if missing > 0 {
            // The further behind, the more at once.
            for _ in 0..missing.div_ceil(8) {
                let late = self.dice.next() * 0.12;
                self.falling.push((self.plan[self.put], -late));
                self.put += 1;
            }
        }
        self.started = true;
        for (_, age) in &mut self.falling {
            *age += dt;
        }
        let here = &mut self.here;
        self.falling.retain(|(block, age)| {
            let falls = moves && *age < FALL;
            if !falls {
                here.put(*block);
            }
            falls
        });
        self.hops.retain_mut(|hop| {
            hop.age += dt;
            let out = moves && hop.age < HOP;
            if !out {
                here.put(hop.block);
            }
            out
        });
        self.bits.retain_mut(|bit| {
            bit.age += dt;
            bit.speed.y += 900.0 * dt;
            bit.at += bit.speed * dt;
            bit.age < bit.life
        });
        if self.grab.is_none() && self.spin != 0.0 {
            self.turn += self.spin * dt;
            self.spin *= 0.12f32.powf(dt);
            if self.spin.abs() < 0.05 || !moves {
                self.spin = 0.0;
            }
        }
    }

    /// The soft shadow under the world.
    fn shade(&self, pen: &mut Pen, seen: &Seen) {
        let corners = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)].map(|(x, z)| seen.at([x, 0.0, z]));
        let middle = corners.iter().fold(Vec2::ZERO, |sum, p| sum + p.to_vec2() / 4.0).to_pos2();
        for (wide, dark) in [(1.13, 0.16), (1.09, 0.2), (1.05, 0.26)] {
            pen.shape(&corners.map(|p| middle + (p - middle) * wide + vec2(5.0, 9.0)), NIGHT.gamma_multiply(dark));
        }
    }

    fn walrus(&mut self, painter: &Painter, fit: Fit, moves: bool, now: f64) {
        let (clip, since) = self.act.unwrap_or(("idle", 0.0));
        let t = now - since;
        // Done: he stands again.
        let plays = kit::buddy3d::villager_plays(kit::model_files::Villager::Walrus, clip, t);
        if !plays || !moves {
            self.act = None;
        }
        let (clip, t) = if self.act.is_some() { (clip, t) } else { ("idle", if moves { now } else { 0.0 }) };
        let width = WALRUS_WIDE * fit.scale;
        let foot = fit.at(marks().walrus) - vec2(width * 0.009, FOOT * fit.scale);
        kit::igloo_art::paint_host(painter, clip, t, moves, foot, UNIT * fit.scale);
    }

    /// A rough block of ice with snow on it, and two eyes in the dark.
    fn paint_ice(&mut self, pen: &mut Pen, c: &Camera, line: f32, moves: bool, now: f64) {
        let since = self.knocked.map_or(f64::INFINITY, |at| now - at);
        if since > 2.6 {
            self.cracks = 0;
        }
        let shake = if moves { (1.0 - since as f32 / 0.4).max(0.0) } else { 0.0 };
        let wave = |every: f64| (now * 1000.0 / every).sin() as f32;
        let seen = c.turned(ICE_AT, 0.5 + wave(28.0) * 0.07 * shake);
        let middle = c.at(ICE_AT);
        let tall = (c.at([ICE_AT[0], ICE_SIZE, ICE_AT[2]]).y - c.at([ICE_AT[0], 0.0, ICE_AT[2]]).y).abs();
        pen.blob(middle, Vec2::splat(tall * 1.3), light(CYAN, 0.2), 0.3);
        let faces = self.ice.0.faces(&seen);
        pen.solid(&faces, Color32::from_rgb(0x08, 0x1a, 0x38));
        let look = Look { line: line * 0.95, grid: 0.22, glow: 0.8, clear: Some(0.5), faded: 0.0 };
        pen.blocks(&faces, look);
        // They blink now and then, and when somebody knocks.
        let shut = moves && (now % 4.3 < 0.13 || now % 7.1 < 0.13 || since < 0.2);
        let to = middle + vec2(self.look.x * tall * 0.05, tall * 0.06);
        for side in [-1.0, 1.0] {
            let at = to + vec2(side * tall * 0.15, 0.0);
            pen.blob(at, Vec2::splat(tall * 0.24), light(CYAN, 0.5), 0.3);
            let size = vec2(tall * 0.12, if shut { 2.0 } else { tall * 0.2 });
            pen.rect(at + vec2(wave(22.0) * 3.0 * shake, self.look.y * tall * 0.04), size, EYES);
        }
        pen.blocks(&self.ice.1.faces(&seen), Look { grid: 0.25, glow: 0.4, clear: None, ..look });
        let mut r = Rng(5);
        for crack in 0..self.cracks * 3 {
            let (mut a, mut b) = (r.next() * 2.0 - 1.0, r.next() * 1.2 - 0.4);
            let on = |a: f32, b: f32| seen.at(if crack % 2 == 1 { [1.0, b, a] } else { [a, b, 1.0] }.map(|v| v * ICE_SIZE / 2.0));
            for i in 0..5 {
                let from = on(a, b);
                let step = if r.next() < 0.5 { -0.33 } else { 0.33 };
                if i % 2 == 1 {
                    a = (a + step).clamp(-1.0, 1.0);
                } else {
                    b = (b + step).clamp(-1.0, 0.8);
                }
                pen.line(from, on(a, b), line * 0.8, EYES);
            }
        }
    }
}

/// A few flakes over the world, as squares.
fn snow(pen: &mut Pen, now: f64) {
    let mut r = Rng(3);
    for i in 0..22 {
        let (x, y, speed, sway) = (r.next(), r.next(), 0.05 + 0.06 * r.next(), r.next() * 7.0);
        let fallen = f64::from(y) + now * f64::from(speed);
        let y = fallen.fract() as f32;
        // Another way down each time.
        let x = (x + (fallen.floor() * 0.37).fract() as f32).fract();
        let at = pos2(905.0 + x * 430.0 + (now as f32 % 1000.0 / 1.4 + sway).sin() * 9.0, 255.0 + y * 250.0);
        pen.rect(at, Vec2::splat(if i % 3 == 0 { 3.8 } else { 2.6 }), Color32::from_rgb(233, 243, 255).gamma_multiply(0.75 * (PI * y).sin()));
    }
}

/// A rectangle with round corners lying at the height `y`.
fn ring(c: &Camera, reach: Vec2, round: f32, y: f32) -> Vec<Pos2> {
    let (w, d) = (reach.x - round, reach.y - round);
    [(w, d), (-w, d), (-w, -d), (w, -d)]
        .into_iter()
        .enumerate()
        .flat_map(|(quarter, (x, z))| {
            (0..=8).map(move |i| {
                let (sin, cos) = ((quarter as f32 + i as f32 / 8.0) * PI / 2.0).sin_cos();
                [SLAB + x + cos * round, y, z + sin * round]
            })
        })
        .map(|p| c.at(p))
        .collect()
}

/// What a rubber band round the points would touch.
fn hull(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = &Pos2>| {
        let mut out: Vec<Pos2> = Vec::new();
        for p in points {
            while let [.., a, b] = out[..] {
                if (b - a).x * (*p - a).y - (b - a).y * (*p - a).x > 0.0 {
                    break;
                }
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut points.iter());
    out.extend(half(&mut points.iter().rev()));
    out
}

/// The slab everything stands on.
fn ground(pen: &mut Pen, c: &Camera, line: f32) {
    let line = line * 0.95;
    pen.blob(pos2(1330.0, 730.0), Vec2::splat(620.0), light(Color32::from_rgb(0x2f, 0x5b, 0xd0), 0.15), 0.3);
    let top = ring(c, REACH, 1.1, 0.0);
    let mut both = top.clone();
    both.extend(ring(c, REACH, 1.1, -THICK));
    let side = hull(both);
    pen.shape(&side, Color32::from_rgb(0x10, 0x1b, 0x48));
    pen.outline(&side, line, LINE);
    for i in 1..14 {
        let x = SLAB - 5.6 + i as f32 * 11.2 / 14.0;
        pen.line(c.at([x, 0.0, REACH.y]), c.at([x, -THICK, REACH.y]), line * 0.65, Color32::from_rgb(0x4a, 0x55, 0x88));
    }
    pen.shape(&top, Color32::from_rgb(0x0d, 0x17, 0x40));
    pen.outline(&top, line, Color32::from_rgb(0x8a, 0x96, 0xc8));
    let inner = ring(c, vec2(6.35, 4.0), 0.85, 0.0);
    pen.pool(&inner, c.at([SLAB, 0.0, 0.0]), 620.0, Color32::from_rgb(0x16, 0x30, 0x7a), Color32::from_rgb(0x0b, 0x15, 0x38));
    pen.outline(&inner, line, Color32::from_rgb(0x4f, 0xb6, 0xc4));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_is_built_from_the_ground_up() {
        let plan = plan();
        assert!(plan.len() > 1000);
        assert!(plan.windows(2).all(|p| p[0].cell[1] <= p[1].cell[1]));
        assert_eq!(plan.iter().filter(|b| b.lit > 0.0).count(), 2, "the igloo's door");
    }

    fn after(world: &mut World, share: f32, moves: bool, frames: usize) {
        for _ in 0..frames {
            world.go_on(&Wanted { share, ice: true, moves }, moves, 1.0 / 60.0);
        }
    }

    #[test]
    fn it_stands_as_far_as_the_download_is() {
        let mut world = World::default();
        let all = world.plan.len();
        // First seen in the middle of one: no rain of blocks.
        after(&mut world, 0.5, true, 1);
        assert_eq!((world.here.all().count(), world.falling.len()), (all.div_ceil(2), 0));
        after(&mut world, 0.52, true, 2);
        assert!(!world.falling.is_empty());
        after(&mut world, 0.52, true, 200);
        assert_eq!((world.falling.len(), world.here.all().count()), (0, world.put));
        // A new download starts over; without animations it is there at once.
        after(&mut world, 0.0, true, 1);
        assert_eq!(world.here.all().count(), 0);
        after(&mut world, 1.0, false, 1);
        assert_eq!(world.here.all().count(), all);
    }

    #[test]
    fn a_block_that_hops_out_comes_back() {
        let mut world = World::default();
        after(&mut world, 1.0, true, 1);
        let c = camera();
        let face = world.here.faces(&c.turned(AT, HOME)).pop().expect("something is seen");
        let all = world.here.all().count();
        world.hop(&face);
        assert_eq!(world.here.all().count(), all - 1);
        after(&mut world, 1.0, true, 60);
        assert_eq!(world.here.all().count(), all);
    }
}

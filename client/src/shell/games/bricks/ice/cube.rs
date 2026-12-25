//! The pink cube: 27 bricks that are knocked out one by one, the springs it
//! wobbles on, and how it bursts and comes back.

use eframe::egui::{Color32, Pos2};
use rapier3d::prelude::{Rotation, Vector};

use super::{camera::{Camera, CZ}, ink, world::{STEP, YAW}, Ice};

pub(super) struct Cell {
    /// -1, 0 or 1 each way.
    pub at: [i32; 3],
    pub on: bool,
    /// 0 to 1 as it grows back.
    pub grow: f32,
    pub color: Color32,
}

pub(super) struct Cube {
    pub cells: Vec<Cell>,
    /// Which are out, the first knocked first.
    pub out: Vec<usize>,
    pub rx: f32,
    pub rz: f32,
    vx: f32,
    vz: f32,
    pub y: f32,
    vy: f32,
    /// How high the new one still is.
    pub fall: f32,
    fall_speed: f32,
    pub flash: f32,
}

impl Default for Cube {
    fn default() -> Self {
        let cells = (0..27).map(|i| Cell { at: [i % 3 - 1, i / 9 - 1, (i / 3) % 3 - 1], on: true, grow: 1.0, color: ink::pink() }).collect();
        Cube { cells, out: Vec::new(), rx: 0.0, rz: 0.0, vx: 0.0, vz: 0.0, y: 0.0, vy: 0.0, fall: 0.0, fall_speed: 0.0, flash: 0.0 }
    }
}

/// The cube as it was last painted, so that a click means the brick that was
/// seen: tilted by the last hit, shaken, falling or growing back.
#[derive(Clone, Copy, Default)]
pub(super) struct Shown {
    pub cam: Camera,
    pub turn: Rotation,
    pub lift: f32,
    /// How big each brick was painted, 0 for none.
    pub size: [f32; 27],
}

impl Shown {
    pub fn middle(&self, at: [i32; 3]) -> Vector {
        let up = Vector::new(0.0, 1.5, 0.0);
        self.turn * (Vector::from_array(at.map(|v| v as f32)) + up) + Vector::new(0.0, self.lift, CZ)
    }

    /// The brick seen at `at`: how far away, which, and where on the cube.
    pub fn brick(&self, cells: &[Cell], at: Pos2) -> Option<(f32, usize, Vector)> {
        let ray = self.cam.ray(at);
        let hit = |(i, c): (usize, &Cell)| {
            let size = self.size[i];
            let (far, p) = (c.on && size > 0.0).then(|| ray.hits(self.turn, self.middle(c.at), Vector::splat(size / 2.0)))??;
            Some((far, i, Vector::from_array(c.at.map(|v| v as f32)) + p))
        };
        cells.iter().enumerate().filter_map(hit).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The brick in sight nearest to `at`, and where on screen it is.
    fn nearest(&self, cells: &[Cell], at: Pos2) -> Option<(usize, Pos2)> {
        let sides = [Vector::X, -Vector::X, Vector::Y, -Vector::Y, Vector::Z, -Vector::Z];
        let faces = cells.iter().enumerate().flat_map(|(i, c)| {
            sides.map(|side| (i, self.cam.at(self.middle(c.at) + self.turn * side * (self.size[i] / 2.0)).at))
        });
        faces
            .filter(|&(i, face)| self.brick(cells, face).is_some_and(|(_, seen, _)| seen == i))
            .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
    }
}

pub(super) fn upright_yaw() -> Rotation {
    Rotation::from_rotation_y(YAW)
}

/// The cell at these places, if the cube has one.
fn index([a, b, c]: [i32; 3]) -> Option<usize> {
    let inside = a.abs() <= 1 && b.abs() <= 1 && c.abs() <= 1;
    inside.then(|| ((a + 1) + (c + 1) * 3 + (b + 1) * 9) as usize)
}

impl Cube {
    pub fn cell(&self, at: [i32; 3]) -> Option<&Cell> {
        index(at).map(|i| &self.cells[i])
    }

    /// Nothing stands on it.
    fn open(&self, i: usize) -> bool {
        let [x, y, z] = self.cells[i].at;
        self.cells[i].on && !self.cell([x, y + 1, z]).is_some_and(|c| c.on)
    }

    pub fn pose(&self) -> Rotation {
        Rotation::from_rotation_x(self.rx) * Rotation::from_rotation_z(self.rz) * upright_yaw()
    }

    /// Exactly `n` out, at once: from the top, the front first.
    pub fn set_meter(&mut self, n: usize) {
        self.whole(ink::pink());
        for _ in 0..n.min(26) {
            let high = |c: &Cell| c.at[1] * 3 + c.at[0] + c.at[2];
            let best = (0..27).filter(|&i| self.open(i)).max_by_key(|&i| high(&self.cells[i]));
            let Some(i) = best else { break };
            self.cells[i].on = false;
            self.out.push(i);
        }
    }

    pub fn whole(&mut self, color: Color32) {
        for c in &mut self.cells {
            (c.on, c.grow, c.color) = (true, 1.0, color);
        }
        self.out.clear();
    }

    /// The oldest one out grows back.
    pub fn give_back(&mut self) {
        // The last one out is the first back, so none ever hangs over a hole.
        let Some(last) = self.out.pop() else { return };
        let c = &mut self.cells[last];
        (c.on, c.grow, c.color) = (true, 0.0, ink::pink());
    }

    fn kick(&mut self, p: Vector) {
        let w = upright_yaw() * p;
        self.vx += (-w.z * 1.1 + 0.5).clamp(-2.0, 2.0) * 1.5;
        self.vz += w.x.clamp(-2.0, 2.0) * 1.5;
        self.vy -= 0.9;
        self.flash = (self.flash + 0.55).min(1.0);
    }

    fn spring(&mut self) {
        let h = STEP / 3.0;
        for _ in 0..3 {
            self.vx += (-300.0 * self.rx - 15.0 * self.vx) * h;
            self.vz += (-300.0 * self.rz - 15.0 * self.vz) * h;
            self.vy += (-420.0 * self.y - 20.0 * self.vy) * h;
            self.rx += self.vx * h;
            self.rz += self.vz * h;
            self.y += self.vy * h;
        }
        self.rx = self.rx.clamp(-0.17, 0.17);
        self.rz = self.rz.clamp(-0.17, 0.17);
        self.y = self.y.clamp(-0.12, 0.12);
        // Let it stop for good.
        if [self.rx, self.rz, self.y].iter().all(|v| v.abs() < 1e-3) && [self.vx, self.vz, self.vy].iter().all(|v| v.abs() < 1e-2) {
            (self.rx, self.rz, self.y, self.vx, self.vz, self.vy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        }
    }

    pub fn moving(&self) -> bool {
        self.fall > 0.0 || self.flash > 0.01 || [self.rx, self.rz, self.y].iter().any(|v| *v != 0.0) || self.cells.iter().any(|c| c.grow < 1.0)
    }
}

impl Ice {
    /// Whether a new cube landed this step.
    pub(super) fn pass_cube(&mut self) -> bool {
        let cube = &mut self.cube;
        cube.spring();
        cube.flash *= (-STEP * 7.0).exp();
        if cube.flash < 0.01 {
            cube.flash = 0.0;
        }
        for c in &mut cube.cells {
            c.grow = (c.grow + STEP * 6.5).min(1.0);
        }
        if cube.fall <= 0.0 {
            return false;
        }
        cube.fall_speed -= 60.0 * STEP;
        cube.fall += cube.fall_speed * STEP;
        if cube.fall > 0.0 {
            return false;
        }
        cube.fall = 0.0;
        cube.vy = -1.5;
        true
    }

    /// Where on the whole cube a press at `at` lands, in the cube's own
    /// measure, holes or not.
    pub(super) fn cube_hit(&self, at: Pos2) -> Option<(f32, Vector)> {
        self.cam.ray(at).hits(upright_yaw(), Vector::new(0.0, 1.5, CZ), Vector::splat(1.56))
    }

    /// Somewhere on the faces in sight, for a tap with a key.
    fn near_face(&mut self) -> Vector {
        let (a, b) = (self.dice.between(-1.4, 1.4), self.dice.between(-0.4, 1.4));
        let c = self.dice.between(-1.4, 1.4);
        match self.dice.below(3) {
            0 => Vector::new(a, 1.5, c),
            1 => Vector::new(a, b, 1.5),
            _ => Vector::new(-1.5, b, a),
        }
    }

    /// Knocks out one brick that nothing stands on, the nearest to `p`.
    pub(super) fn knock(&mut self, p: Vector, color: Option<Color32>) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for i in 0..27 {
            if !self.cube.open(i) {
                continue;
            }
            let [x, y, z] = self.cube.cells[i].at.map(|v| v as f32);
            let far = (x - p.x).powi(2) + 0.6 * (y - p.y).powi(2) + (z - p.z).powi(2) + self.dice.between(0.0, 0.15);
            if best.is_none_or(|(d, _)| far < d) {
                best = Some((far, i));
            }
        }
        let (_, i) = best?;
        self.take_out(i, color);
        Some(i)
    }

    fn take_out(&mut self, i: usize, color: Option<Color32>) {
        self.cube.cells[i].on = false;
        self.cube.out.push(i);
        self.fling(Vector::from_array(self.cube.cells[i].at.map(|v| v as f32)), color, 1.0);
    }

    /// A brick flies away from the cube, from the place `from` in it.
    fn fling(&mut self, from: Vector, color: Option<Color32>, power: f32) {
        let w = upright_yaw() * from;
        let (mut dx, mut dz) = (w.x + self.dice.between(-0.5, 0.5), w.z + self.dice.between(-0.2, 0.9));
        let l = dx.hypot(dz).max(1e-3);
        let s = self.dice.between(3.4, 6.2) * power;
        // Mostly sideways: the ice is wider than it is deep.
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        dx = dx / l * s + side * self.dice.between(0.4, 1.6);
        dz = dz / l * s * 0.7;
        // Out of the cube every brick shows its own colour, so the cube stays
        // the only big pink thing.
        let color = color.unwrap_or_else(|| self.next_color());
        let up = self.dice.between(6.5, 9.6) * if from.y < 0.0 { 0.75 } else { 1.0 };
        self.add_brick(color, Vector::new(w.x, w.y + 1.55, w.z + CZ), Vector::new(dx, up, dz), 7.0);
    }

    fn next_color(&mut self) -> Color32 {
        let mixed = ink::mixed();
        let mut color = self.dice.pick(&mixed);
        while Some(color) == self.last_color {
            color = self.dice.pick(&mixed);
        }
        self.last_color = Some(color);
        color
    }

    /// The tap at `at` has been counted.
    pub(super) fn struck(&mut self, at: Option<Pos2>, paid: Option<String>, burst: bool) {
        self.last_tap = self.clock;
        if self.cube.fall > 0.0 {
            self.cube.vy -= 0.5;
        }
        // As it was painted when the button went down.
        let view = if at.is_some() && !self.clicked.is_empty() { self.clicked.remove(0) } else { self.shown };
        let mut p = self.near_face();
        let mut shown = at.unwrap_or_else(|| view.cam.at(view.turn * (p + Vector::new(0.0, 1.5, 0.0)) + Vector::new(0.0, view.lift, CZ)).at);
        // The brick under the pointer goes. In a gap it is the nearest one in
        // sight, and the sparks are there: nothing breaks in thin air.
        let mut brick = None;
        if let Some((_, i, on)) = view.brick(&self.cube.cells, shown) {
            (brick, p) = (Some(i), on);
        } else if self.cube.fall <= 0.0 {
            if let Some((i, face)) = view.nearest(&self.cube.cells, shown) {
                (brick, p, shown) = (Some(i), Vector::from_array(self.cube.cells[i].at.map(|v| v as f32)), face);
            }
        }
        self.cube.kick(p);
        self.aim = p;
        let mixed = ink::mixed();
        let spark = if self.flurry.is_some() { self.dice.pick(&mixed) } else { ink::pink() };
        self.spray(shown, spark, 7);
        // Where the meter stands still, a rush or a tap too fast to pay, it
        // grows back at once.
        let rush = self.flurry.is_some();
        let back = rush || (!burst && (paid.is_none() || self.busy()));
        if let Some(i) = brick {
            let color = rush.then(|| self.dice.pick(&mixed));
            self.take_out(i, color);
            if back {
                self.cube.out.pop();
                let color = if rush { self.dice.pick(&mixed) } else { self.cube.cells[i].color };
                let c = &mut self.cube.cells[i];
                (c.on, c.grow, c.color) = (true, 0.0, color);
            }
        }
        if burst && !rush {
            while self.cube.out.len() < 20 && self.knock(p, None).is_some() {}
        }
        if let Some(paid) = paid {
            let words = if paid.starts_with('+') { paid } else { format!("+{paid}") };
            let (k, color) = (self.cam.k, banada_ui::pal::warm_white());
            self.fx.pop(&mut self.dice, words, shown - eframe::egui::vec2(0.0, 14.0 * k), color, 0.8, 1.1);
        }
        if burst {
            self.burst();
        }
    }

    fn burst(&mut self) {
        self.cube.flash = 1.0;
        if self.moves {
            // A breath held before it goes.
            self.freeze = 0.1;
        } else {
            self.blow_up();
        }
    }

    pub(super) fn blow_up(&mut self) {
        if self.moves {
            self.fx.shake = 1.0;
        }
        for i in 0..27 {
            if self.cube.cells[i].on {
                self.cube.cells[i].on = false;
                let at = self.cube.cells[i].at.map(|v| v as f32);
                self.fling(Vector::from_array(at), None, 1.4);
            }
        }
        let middle = self.cam.see(0.0, 1.5, CZ).at;
        let mixed = ink::mixed();
        for _ in 0..5 {
            let color = self.dice.pick(&mixed);
            self.spray(middle, color, 9);
        }
        self.jolt(9.0);
        self.cheer_all();
        self.cube.whole(ink::pink());
        for c in &mut self.cube.cells {
            c.color = self.dice.pick(&mixed);
        }
        if self.moves {
            (self.cube.fall, self.cube.fall_speed) = (self.cam.drop(), -4.0);
        }
        let c = &mut self.cube;
        (c.rx, c.rz, c.vx, c.vz) = (0.0, 0.0, 0.0, 0.0);
    }

    /// The cube follows what the page counts.
    pub(super) fn follow(&mut self, meter: u32, flurry: Option<f32>) {
        let ended = self.flurry.is_some() && flurry.is_none();
        self.flurry = flurry;
        if !self.started {
            self.cube.set_meter(meter as usize);
            return;
        }
        if self.freeze > 0.0 || self.thaw.is_some() {
            return;
        }
        if ended {
            self.cube.whole(ink::pink());
            self.cube.flash = 1.0;
        }
        let meter = (meter as usize).min(26);
        while self.cube.out.len() > meter {
            self.cube.give_back();
        }
        while self.cube.out.len() < meter && self.knock(self.aim, None).is_some() {}
    }

    /// Spring: the top goes first. `None`: it is over, and the cube is whole.
    pub(super) fn melted(&mut self, share: Option<f32>) {
        let Some(share) = share else {
            self.cube.whole(ink::pink());
            return;
        };
        let gone = (27.0 * share).round() as usize;
        let mut order: Vec<usize> = (0..27).collect();
        order.sort_by_key(|&i| {
            let [x, y, z] = self.cube.cells[i].at;
            (-y, -(x + z))
        });
        for (n, i) in order.into_iter().enumerate() {
            self.cube.cells[i].on = n >= gone;
        }
    }

    /// Where the cube is on screen, for the button laid over it.
    pub(super) fn cube_rect(&self, cam: &Camera) -> eframe::egui::Rect {
        let turn = upright_yaw();
        let mut rect = eframe::egui::Rect::NOTHING;
        for i in 0..8 {
            let corner = Vector::new(if i & 1 == 0 { -1.5 } else { 1.5 }, if i & 2 == 0 { -1.5 } else { 1.5 }, if i & 4 == 0 { -1.5 } else { 1.5 });
            rect.extend_with(cam.at(turn * corner + Vector::new(0.0, 1.5, CZ)).at);
        }
        rect
    }
}

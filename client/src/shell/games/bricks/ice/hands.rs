//! The pointer on the ice: what is under it, tapping the cube, hitting bricks
//! in the air, picking one up, stacking it and throwing it.

use eframe::egui::{self, vec2, Pos2};
use rapier3d::prelude::*;

use super::{
    camera::CZ,
    cube::upright_yaw,
    world::{may_sleep, B, BH, BRICK, FIXED, YAW},
    Did, Ice, Over,
};
use crate::services::brick_sounds::{self, Cue};

/// A brick under the finger that hasn't been dragged yet.
pub(super) struct Press {
    pub id: u64,
    pub at: Pos2,
    pub since: f64,
}

/// What the pointer is on.
#[derive(Debug, PartialEq)]
pub(super) enum What {
    Cube,
    Brick(u64),
    Bud(usize),
    Hunter,
    Block(usize),
    Nothing,
}

impl Ice {
    /// The nearest loose brick at `at`, and how far it is.
    fn brick_at(&self, at: Pos2) -> Option<(usize, f32)> {
        let ray = self.cam.ray(at);
        let mut best: Option<(usize, f32)> = None;
        for (i, toy) in self.toys.iter().enumerate().filter(|(_, t)| t.gone.is_none()) {
            let b = self.body(toy);
            if let Some((t, _)) = ray.hits(*b.rotation(), b.translation(), Vector::splat(BH + 0.05)) {
                if best.is_none_or(|(_, d)| t < d) {
                    best = Some((i, t));
                }
            }
        }
        if best.is_some() {
            return best;
        }
        // A flying one is easier to hit than it looks.
        let mut near = 1.05;
        for (i, toy) in self.toys.iter().enumerate().filter(|(_, t)| t.gone.is_none()) {
            let b = self.body(toy);
            if !(toy.air || b.linvel().length() > 2.0) {
                continue;
            }
            let seen = self.cam.at(b.translation());
            let d = seen.at.distance(at) / seen.q;
            if d < near {
                near = d;
                best = Some((i, seen.deep));
            }
        }
        best
    }

    pub(super) fn what(&self, at: Pos2) -> What {
        // The cube is there where a brick of it is seen; its gaps too, as far
        // as nothing else is seen in them.
        let seen = self.shown.brick(&self.cube.cells, at).map(|(far, ..)| far);
        let cube = seen.or_else(|| self.cube_hit(at).map(|_| f32::INFINITY));
        let brick = self.brick_at(at);
        if let Some((i, _)) = brick {
            // In the middle of a juggle.
            if self.toys[i].combo > 0 {
                return What::Brick(self.toys[i].id);
            }
        }
        if let Some(far) = cube {
            let tapping = self.clock - self.last_tap < 1.0 && at.distance(self.tap_at) < 0.55 * self.cam.u;
            if tapping || brick.is_none_or(|(i, t)| t > far || self.toys[i].air) {
                return What::Cube;
            }
        }
        if let Some((i, _)) = brick {
            return What::Brick(self.toys[i].id);
        }
        for (i, u) in self.buds.iter().enumerate() {
            let seen = self.cam.see(u.x, 0.95, u.z);
            if (seen.at.x - at.x).abs() < 0.7 * seen.q && (seen.at.y - at.y).abs() < 0.95 * seen.q {
                return What::Bud(i);
            }
        }
        if self.hunter_on_ice().is_some() && self.hunter_rect().contains(at) {
            return What::Hunter;
        }
        self.block_at(at).map_or(What::Nothing, What::Block)
    }

    /// The button went down at `at`.
    pub(super) fn down(&mut self, at: Pos2) {
        if self.held.is_some() {
            return;
        }
        self.mouse = Some(at);
        match self.what(at) {
            What::Cube => {
                (self.tap_at, self.last_tap) = (at, self.clock);
                self.clicked.push(self.shown);
                self.did.push(Did::Tapped(at));
            }
            What::Brick(id) => self.take(id, at),
            What::Bud(i) => {
                self.cheer_one(i, 5.0);
                self.did.push(Did::Bud(self.buds[i].key.clone()));
            }
            What::Hunter => self.hunter_blinks(),
            What::Block(i) => self.press_block(i),
            What::Nothing => self.tap_ice(at),
        }
    }

    fn take(&mut self, id: u64, at: Pos2) {
        let Some(i) = self.toy_index(id) else { return };
        self.box_for = self.clock + 2.2;
        self.toys[i].used += 1;
        let body = self.toys[i].body;
        if self.toys[i].air && self.body(&self.toys[i]).translation().y > 0.9 {
            self.bounce(i, at, 1.0);
            self.press = None;
            return;
        }
        self.press = Some(Press { id, at, since: self.clock });
        self.toys[i].flash = 0.7;
        if let Some(b) = self.world.phys.bodies.get_mut(body) {
            let v = b.linvel();
            b.set_linvel(Vector::new(v.x, v.y.min(0.0) + 1.2, v.z), true);
        }
        brick_sounds::play(Cue::Knock);
    }

    fn tap_ice(&mut self, at: Pos2) {
        let Some((x, z)) = self.cam.ray(at).level(0.0) else { return };
        if x.abs() < self.cam.hw && z > self.cam.d0 && z < self.cam.d1 {
            self.fx.ripple(x, z);
            self.thump(x, z);
            brick_sounds::play(Cue::Knock);
        }
    }

    pub(super) fn moved(&mut self, at: Pos2) {
        self.mouse = Some(at);
        let Some(press) = &self.press else { return };
        if self.held.is_some() || at.distance(press.at) <= 6.0 * self.cam.k {
            return;
        }
        let id = press.id;
        self.press = None;
        let Some(i) = self.toy_index(id) else { return };
        self.held = Some(id);
        self.trail.clear();
        let toy = &mut self.toys[i];
        toy.combo = 0;
        let (body, shape) = (toy.body, toy.shape);
        if let Some(b) = self.world.phys.bodies.get_mut(body) {
            b.set_angular_damping(0.9);
            may_sleep(b, false);
            b.wake_up(true);
        }
        self.world.against(shape, FIXED);
        brick_sounds::play(Cue::Lift);
    }

    pub(super) fn up(&mut self) {
        if let Some(press) = self.press.take() {
            // Held still and let go: the longer, the harder.
            let charge = ((self.clock - press.since) / 0.9).min(1.0) as f32;
            if let Some(i) = self.toy_index(press.id).filter(|&i| self.toys[i].gone.is_none()) {
                self.bounce(i, press.at, 0.9 + charge * 0.75);
            }
        } else if let Some(i) = self.held.take().and_then(|id| self.toy_index(id)) {
            self.release(i);
        }
    }

    fn release(&mut self, i: usize) {
        let toy = &mut self.toys[i];
        toy.air = true;
        toy.used += 2;
        let (body, shape, id, free) = (toy.body, toy.shape, toy.id, toy.free);
        if free {
            self.set_free(i);
        } else {
            self.world.against(shape, FIXED | BRICK);
        }
        let mut p = self.world.phys.bodies[body].translation();
        for other in self.toys.iter().filter(|o| o.id != id && o.gone.is_none()) {
            let a = self.body(other).translation();
            if (a.x - p.x).abs() < B && (a.z - p.z).abs() < B && (a.y - p.y).abs() < B {
                p.y = p.y.max(a.y + B);
            }
        }
        self.box_for = self.clock + 1.2;
        let (mut tx, mut tz) = (0.0, 0.0);
        if let (Some(&(old, t0)), Some(&(new, t1))) = (self.trail.first(), self.trail.last()) {
            let dt = (t1 - t0) as f32;
            if dt > 0.01 {
                (tx, tz) = ((new.x - old.x) / dt, (new.z - old.z) / dt);
            }
        }
        let fast = tx.hypot(tz);
        let spin = self.dice.between(-3.0, 3.0);
        let Some(b) = self.world.phys.bodies.get_mut(body) else { return };
        b.set_angular_damping(0.12);
        may_sleep(b, true);
        b.set_translation(p, true);
        if fast > 5.0 {
            let q = (15.0 / fast).min(1.0);
            b.set_linvel(Vector::new(tx * q, 3.0 + fast * q * 0.28, tz * q), true);
            b.set_angvel(Vector::new(tz * 0.5, spin, -tx * 0.5), true);
        } else {
            b.set_linvel(Vector::new(0.0, -0.5, 0.0), true);
            b.set_angvel(Vector::ZERO, true);
        }
    }

    /// Where a held brick is wanted: on whatever is under the pointer.
    fn aim_held(&self, id: u64, mouse: Pos2) -> Option<(Vector, f32)> {
        let ray = self.cam.ray(mouse);
        let mut near: Option<(f32, Vector)> = None;
        // First whatever is really under the pointer, then the room just above
        // a pile.
        for more in [0.1, 1.2] {
            if near.is_some() {
                break;
            }
            for o in self.toys.iter().filter(|o| o.id != id && o.gone.is_none()) {
                let b = self.body(o);
                if o.air && b.linvel().length() > 1.5 {
                    continue;
                }
                let p = b.translation();
                let half = Vector::new(BH + 0.06, BH + more / 2.0, BH + 0.06);
                if let Some((t, _)) = ray.hits(upright_yaw(), p + Vector::new(0.0, more / 2.0, 0.0), half) {
                    let d = if more < 1.0 { t } else { self.cam.at(p).at.distance(mouse) };
                    if near.is_none_or(|(best, _)| d < best) {
                        near = Some((d, p));
                    }
                }
            }
        }
        if let Some((_, p)) = near {
            return self.on_pile(id, p, mouse);
        }
        let on_cube = self.cube_hit(mouse).filter(|(_, p)| p.y > 1.4);
        let (level, y) = if on_cube.is_some() { (3.0 + BH, 3.0) } else { (BH, 0.0) };
        let (x, z) = ray.level(level)?;
        Some((Vector::new(x, y, z), y))
    }

    /// On top of what stands there, pulled a little to its middle.
    fn on_pile(&self, id: u64, p: Vector, mouse: Pos2) -> Option<(Vector, f32)> {
        let mut pile: Vec<Vector> = self.toys.iter().filter(|o| o.id != id && o.gone.is_none()).map(|o| self.body(o).translation()).collect();
        pile.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut top = p.y;
        for o in pile {
            if (o.x - p.x).hypot(o.z - p.z) < BH + 0.1 && o.y > top && o.y - top < B + 0.3 {
                top = o.y;
            }
        }
        let y = top + BH;
        // Aim is judged at the height you point at: a little off stays a
        // little off, never far enough to topple.
        let ray = self.cam.ray(mouse);
        let (x, z) = [p.y, top, y + BH]
            .into_iter()
            .filter_map(|level| ray.level(level))
            .min_by(|a, b| (a.0 - p.x).hypot(a.1 - p.z).total_cmp(&(b.0 - p.x).hypot(b.1 - p.z)))?;
        let (dx, dz) = (x - p.x, z - p.z);
        let d = dx.hypot(dz).max(1e-3);
        let off = ((d - 0.15).max(0.0) * 0.2).min(0.06);
        Some((Vector::new(p.x + dx / d * off, y, p.z + dz / d * off), y))
    }

    /// Moves the held brick after the pointer.
    pub(super) fn carry(&mut self) {
        let (Some(id), Some(mouse)) = (self.held, self.mouse) else { return };
        let Some((goal, y)) = self.aim_held(id, mouse) else { return };
        let (hw, d0, d1) = (self.cam.hw, self.cam.d0, self.cam.d1);
        let (mut x, mut z) = (goal.x.clamp(0.55 - hw, hw - 0.55), goal.z.clamp(d0 + 0.55, d1 - 0.55));
        if y < 3.0 {
            // Not into the cube: round it.
            let mut l = upright_yaw().inverse() * Vector::new(x, 0.0, z - CZ);
            let m = 1.5 + BH + 0.1;
            if l.x.abs() < m && l.z.abs() < m {
                if l.x.abs() > l.z.abs() {
                    l.x = m * l.x.signum();
                } else {
                    l.z = m * l.z.signum();
                }
                let w = upright_yaw() * l;
                (x, z) = (w.x, w.z + CZ);
            }
        }
        if y < 1.0 {
            x = self.past_hunter(x, z);
        }
        self.hand = Vector::new(x, y, z);
        self.trail.push((self.hand, self.clock));
        while self.trail.len() > 2 && self.clock - self.trail[0].1 > 0.09 {
            self.trail.remove(0);
        }
        let Some(toy) = self.toy(id) else { return };
        let body = toy.body;
        let Some(b) = self.world.phys.bodies.get_mut(body) else { return };
        let v = (Vector::new(x, y + BH + 0.2, z) - b.translation()) * 16.0;
        b.set_linvel(v.clamp_length_max(26.0), true);
        upright(b, 12.0);
        self.box_for = self.clock + 0.3;
    }

    /// What the pointer rests on, and the cursor for it.
    pub(super) fn hover(&mut self, at: Option<Pos2>) -> egui::CursorIcon {
        self.over = None;
        self.over_brick = None;
        let Some(at) = at else {
            if self.held.is_none() {
                self.mouse = None;
            }
            return egui::CursorIcon::Default;
        };
        self.mouse = Some(at);
        if self.held.is_some() {
            return egui::CursorIcon::Grabbing;
        }
        match self.what(at) {
            What::Cube => egui::CursorIcon::PointingHand,
            What::Bud(i) => {
                self.over = Some(Over::Bud(self.buds[i].key.clone()));
                egui::CursorIcon::PointingHand
            }
            What::Hunter => {
                self.over = Some(Over::Hunter);
                egui::CursorIcon::PointingHand
            }
            What::Block(i) => {
                self.over = Some(Over::Block(i));
                egui::CursorIcon::PointingHand
            }
            What::Brick(id) => {
                self.over_brick = Some(id);
                egui::CursorIcon::Grab
            }
            What::Nothing => egui::CursorIcon::Default,
        }
    }

    /// The box a buddy takes on screen.
    pub(super) fn bud_rect(&self, i: usize) -> egui::Rect {
        let u = &self.buds[i];
        let seen = self.cam.see(u.x, 0.95, u.z);
        egui::Rect::from_center_size(seen.at, vec2(1.4, 1.9) * seen.q)
    }
}

/// Turns a held brick back on its feet, the short way round.
fn upright(b: &mut RigidBody, strong: f32) {
    let turn = *b.rotation();
    let axes = [Vector::X, Vector::Y, Vector::Z, -Vector::X, -Vector::Y, -Vector::Z];
    let Some(top) = axes.into_iter().map(|a| turn * a).max_by(|a, b| a.y.total_cmp(&b.y)) else { return };
    let tip = top.cross(Vector::Y);
    let e = turn * Vector::X;
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut a = (-e.z).atan2(e.x) - YAW;
    a -= (a / quarter).round() * quarter;
    let spin = if top.y > 0.9 { -a * strong * 0.6 } else { 0.0 };
    b.set_angvel(Vector::new(tip.x * strong, spin, tip.z * strong), true);
}

//! The loose bricks: how they come on to the ice, what keeps them there, the
//! streaks of hitting one in the air.

use eframe::egui::{Color32, Pos2};
use rapier3d::prelude::*;

use super::{
    camera::CZ,
    tidy::Walk,
    cube::upright_yaw,
    ink,
    world::{Thing, BH, BRICK, CUBE, FIXED, STEP, YAW},
    Ice,
};
use crate::services::brick_sounds::{self, Cue};

pub(super) struct Toy {
    pub id: u64,
    pub body: RigidBodyHandle,
    pub shape: ColliderHandle,
    pub color: Color32,
    pub born: f64,
    /// How often it has been played with: the untouched melt away first.
    pub used: u32,
    /// Clear of the cube, which is in its way from now on.
    pub free: bool,
    pub flash: f32,
    pub air: bool,
    /// Melting away since.
    pub gone: Option<f64>,
    pub size: f32,
    /// Hits in the air in a row.
    pub combo: u32,
    pub hit_at: f64,
    pub go: Option<Walk>,
}

impl Ice {
    /// As many as the ice has room for.
    pub(super) fn cap(&self) -> usize {
        (self.cam.hw * 2.0 * (self.cam.d1 - self.cam.d0) * 0.32).clamp(14.0, 28.0).round() as usize
    }

    pub(super) fn toy(&self, id: u64) -> Option<&Toy> {
        self.toys.iter().find(|t| t.id == id)
    }

    pub(super) fn toy_index(&self, id: u64) -> Option<usize> {
        self.toys.iter().position(|t| t.id == id)
    }

    pub(super) fn body(&self, toy: &Toy) -> &RigidBody {
        &self.world.phys.bodies[toy.body]
    }

    pub(super) fn add_brick(&mut self, color: Color32, at: Vector, vel: Vector, spin: f32) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let turn = Vector::new(self.dice.between(-spin, spin), self.dice.between(-spin, spin), self.dice.between(-spin, spin));
        let (body, shape) = self.world.brick(id, at, vel, turn, YAW);
        // The oldest ones nobody has played with melt away first.
        let cap = self.cap();
        let mut live: Vec<(u32, f64, usize)> = self.toys.iter().enumerate().filter(|(_, t)| t.gone.is_none() && Some(t.id) != self.held).map(|(i, t)| (t.used, t.born, i)).collect();
        live.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for &(_, _, i) in live.iter().take((live.len() + 1).saturating_sub(cap)) {
            self.toys[i].gone = Some(self.clock);
        }
        self.toys.push(Toy { id, body, shape, color, born: self.clock, used: 0, free: false, flash: 0.5, air: true, gone: None, size: 1.0, combo: 0, hit_at: -9.0, go: None });
        id
    }

    /// It is clear of the cube: from now on the two are solid to each other.
    pub(super) fn set_free(&mut self, i: usize) {
        let toy = &mut self.toys[i];
        toy.free = true;
        let shape = toy.shape;
        self.world.against(shape, FIXED | BRICK | CUBE);
    }

    pub(super) fn drop_toy(&mut self, i: usize) {
        let toy = self.toys.remove(i);
        self.world.remove_body(toy.body);
        if self.held == Some(toy.id) {
            self.held = None;
        }
        if self.press.as_ref().is_some_and(|p| p.id == toy.id) {
            self.press = None;
        }
    }

    /// The point on screen a little above a place on the ice.
    fn above(&self, p: Vector, up: f32) -> Pos2 {
        self.cam.see(p.x, p.y + up, p.z).at
    }

    fn landed(&mut self, i: usize) {
        let toy = &mut self.toys[i];
        if self.clock - toy.hit_at < 0.15 {
            return;
        }
        let (combo, id) = (toy.combo, toy.id);
        toy.combo = 0;
        toy.air = false;
        if combo > 2 && self.combo_brick == Some(id) {
            let at = self.above(self.world.phys.bodies[self.toys[i].body].translation(), 1.1);
            self.fx.pop(&mut self.dice, format!("{combo} in a row"), at, banada_ui::pal::mint(), 1.5, 1.0);
        }
    }

    /// Hit a brick from below: always up, sideways by where you hit it,
    /// heavier as the streak grows.
    pub(super) fn bounce(&mut self, i: usize, at: Pos2, power: f32) {
        let body = self.toys[i].body;
        let p = self.world.phys.bodies[body].translation();
        let seen = self.cam.at(p);
        let dx = ((seen.at.x - at.x) / seen.q).clamp(-1.0, 1.0);
        let toy = &mut self.toys[i];
        toy.combo += 1;
        toy.hit_at = self.clock;
        toy.air = true;
        toy.flash = 1.0;
        let (combo, color) = (toy.combo, toy.color);
        self.combo_brick = Some(toy.id);
        self.combo_at = self.clock;
        let room = (self.cam.roof - p.y - 0.8).max(2.4);
        let up = (2.0 * 30.0 * room).sqrt().min(self.dice.between(10.8, 12.4) * power);
        let mut vx = (dx * 5.0 + self.dice.between(-3.4, 3.4) - p.x * 0.35).clamp(-7.0, 7.0);
        let vz = (self.dice.between(-1.2, 1.6) - (p.z - 1.0) * 0.5).clamp(-3.0, 3.0);
        // Next to a buddy it goes up and away from them, so they never swallow
        // a hit.
        for u in &self.buds {
            if p.y < 2.4 && (p.x - u.x).abs() < 1.7 && (p.z - u.z).abs() < 1.2 {
                vx = -u.x.signum() * self.dice.between(1.2, 3.4);
            }
        }
        let spin = Vector::new(self.dice.between(-9.0, 9.0), self.dice.between(-6.0, 6.0), self.dice.between(-9.0, 9.0));
        if let Some(b) = self.world.phys.bodies.get_mut(body) {
            b.set_linvel(Vector::new(vx, up, vz), true);
            b.set_angvel(spin, true);
        }
        self.spray(at, color, 5);
        brick_sounds::play(Cue::Toss(combo.min(255) as u8));
    }

    /// Everything loose jumps away from the cube.
    pub(super) fn jolt(&mut self, hard: f32) {
        for toy in &self.toys {
            let Some(b) = self.world.phys.bodies.get_mut(toy.body) else { continue };
            if toy.go.is_some() {
                continue;
            }
            let p = b.translation();
            let (dx, dz) = (p.x, p.z - CZ);
            let l = dx.hypot(dz).max(1e-3);
            let s = hard / (1.0 + l * 0.55);
            let spin = Vector::new(self.dice.between(-4.0, 4.0), self.dice.between(-4.0, 4.0), self.dice.between(-4.0, 4.0));
            b.set_linvel(b.linvel() + Vector::new(dx / l * s * 0.7, s * 1.1, dz / l * s * 0.5), true);
            b.set_angvel(spin, true);
        }
    }

    /// The ice was tapped: what stands near it hops.
    pub(super) fn thump(&mut self, x: f32, z: f32) {
        for toy in &self.toys {
            let Some(b) = self.world.phys.bodies.get_mut(toy.body) else { continue };
            let p = b.translation();
            let d = (p.x - x).hypot(p.z - z);
            if d < 2.0 && toy.go.is_none() {
                b.set_linvel(b.linvel() + Vector::new(0.0, (2.0 - d) * 1.5, 0.0), true);
            }
        }
    }

    /// Before the physics: what the rules of the ice add to it.
    pub(super) fn nudge_toys(&mut self) {
        let (hw, d0, d1, roof) = (self.cam.hw, self.cam.d0, self.cam.d1, self.cam.roof);
        for i in 0..self.toys.len() {
            let toy = &self.toys[i];
            let (id, combo, used, walking, free) = (toy.id, toy.combo, toy.used, toy.go.is_some(), toy.free);
            if walking {
                continue;
            }
            let body = toy.body;
            let p = self.world.phys.bodies[body].translation();
            if !free {
                let l = upright_yaw().inverse() * (p - Vector::new(0.0, 1.5, CZ));
                if l.abs().max_element() > 2.2 {
                    self.set_free(i);
                }
            }
            let Some(b) = self.world.phys.bodies.get_mut(body) else { continue };
            if p.y < -1.0 || p.x.abs() > hw + 1.5 || p.z > d1 + 1.5 || p.z < d0 - 1.5 || p.y > roof + 2.0 {
                b.set_translation(Vector::new(p.x.clamp(1.0 - hw, hw - 1.0), 1.5, p.z.clamp(d0 + 1.0, d1 - 1.0)), true);
                b.set_linvel(Vector::ZERO, true);
                continue;
            }
            if b.is_sleeping() {
                continue;
            }
            let mut v = b.linvel();
            if combo > 1 {
                v.y -= (combo as f32 * 0.9).min(16.0) * STEP;
            }
            if self.held != Some(id) {
                v = v.clamp_length_max(19.0);
            }
            if self.press.as_ref().is_some_and(|press| press.id == id) {
                v.x *= 0.8;
            }
            // Nothing stays lying on the cube unless you put it there.
            if used == 0 && p.y > 2.9 && p.y < 5.0 && v.y.abs() < 1.5 && p.x.hypot(p.z - CZ) < 2.4 {
                let side = if p.x < 0.0 { -1.0 } else { 1.0 };
                v.x += side * 26.0 * STEP;
                v.z += 7.0 * STEP;
                b.set_angvel(b.angvel() - Vector::new(0.0, 0.0, side * 20.0 * STEP), false);
            }
            if v != b.linvel() {
                b.set_linvel(v, false);
            }
        }
    }

    /// After the physics: what met, what landed, what walks and what melts.
    pub(super) fn settle_toys(&mut self, bumps: Vec<super::world::Bump>) {
        for bump in bumps {
            for (mine, other) in [(bump.a, bump.b), (bump.b, bump.a)] {
                let Thing::Brick(id) = mine else { continue };
                let Some(i) = self.toy_index(id) else { continue };
                // Two bricks are one sound.
                if bump.speed > 1.6 && !matches!(other, Thing::Brick(o) if o < id) {
                    brick_sounds::play(Cue::Clack(bump.speed * if self.toys[i].combo > 0 { 1.0 } else { 0.8 }));
                }
                if bump.speed > 5.0 {
                    self.toys[i].flash = self.toys[i].flash.max(0.4);
                }
                if let Thing::Bud(bud) = other {
                    let yours = self.toys[i].used > 0;
                    self.bumped(bud, bump.speed, yours);
                }
            }
        }
        for i in 0..self.toys.len() {
            let toy = &self.toys[i];
            if (toy.air || toy.combo > 0) && toy.go.is_none() && self.held != Some(toy.id) && self.world.rests(toy.shape, self.body(toy).translation().y) {
                self.landed(i);
            }
        }
        for i in (0..self.toys.len()).rev() {
            self.walk(i);
            let toy = &mut self.toys[i];
            toy.flash *= (-STEP * 5.0).exp();
            if toy.flash < 0.01 {
                toy.flash = 0.0;
            }
            if let Some(since) = toy.gone {
                toy.size = 1.0 - ((self.clock - since) / 0.35) as f32;
                if toy.size <= 0.0 {
                    self.drop_toy(i);
                }
            }
        }
    }

    /// Where a brick lies that is put down with nothing moving.
    fn lie(&mut self) -> Vector {
        let (hw, d0, d1) = (self.cam.hw, self.cam.d0, self.cam.d1);
        let x = self.dice.side() * self.dice.between(2.8, hw - 0.6);
        Vector::new(x, BH, self.dice.between(d0 + 1.0, d1 - 1.0))
    }

    /// One of the crew slides a brick on to the ice.
    pub(super) fn slide(&mut self, color: Option<Color32>) {
        let (hw, d0, d1) = (self.cam.hw, self.cam.d0, self.cam.d1);
        let color = color.unwrap_or_else(|| self.dice.pick(&ink::mixed()));
        let side = self.dice.side();
        let (at, vel) = if self.moves {
            let at = Vector::new(side * (hw - 0.7), 1.0, self.dice.between(d0 + 3.4, d1 - 1.0));
            let at = Vector::new(self.past_hunter(at.x, at.z), at.y, at.z);
            let vel = Vector::new(-side * self.dice.between(1.5, 4.0), self.dice.between(1.0, 3.0), self.dice.between(-1.5, 1.5));
            (at, vel)
        } else {
            (self.lie(), Vector::ZERO)
        };
        self.put_free(color, at, vel, if self.moves { 2.5 } else { 0.0 });
    }

    /// A brick from the sky.
    pub(super) fn rain(&mut self) {
        let (hw, d0, d1, roof) = (self.cam.hw, self.cam.d0, self.cam.d1, self.cam.roof);
        let color = self.dice.pick(&ink::mixed());
        let (at, vel) = if self.moves {
            let x = self.dice.between(1.8, hw - 0.8) * self.dice.side();
            let at = Vector::new(x, (roof - 0.8).min(7.0), self.dice.between(d0 + 1.0, d1 - 1.0));
            (at, Vector::new(self.dice.between(-1.0, 1.0), -3.0, self.dice.between(-1.0, 1.0)))
        } else {
            (self.lie(), Vector::ZERO)
        };
        self.put_free(color, at, vel, if self.moves { 5.0 } else { 0.0 });
    }

    fn put_free(&mut self, color: Color32, at: Vector, vel: Vector, spin: f32) {
        let id = self.add_brick(color, at, vel, spin);
        if let Some(i) = self.toy_index(id) {
            self.set_free(i);
        }
    }
}

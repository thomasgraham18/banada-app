//! Tidying up: every loose brick walks back into a pile.

use rapier3d::prelude::*;

use super::{
    camera::CZ,
    cube::upright_yaw,
    world::{may_sleep, B, BH, STEP, YAW},
    Ice,
};
use crate::services::brick_sounds::{self, Cue};

/// A brick on its way back into a pile.
pub(super) struct Walk {
    pub(super) t: f32,
    from: Vector,
    to: Vector,
    turn: (Rotation, Rotation),
    /// How high in the pile.
    level: usize,
}

impl Ice {
    /// Every loose brick walks back into tidy piles, colours mixed.
    pub(super) fn tidy(&mut self) -> bool {
        let mut pool: Vec<usize> = (0..self.toys.len()).filter(|&i| self.toys[i].gone.is_none() && Some(self.toys[i].id) != self.held).collect();
        for i in (1..pool.len()).rev() {
            let j = self.dice.below(i + 1);
            pool.swap(i, j);
        }
        let mut list: Vec<usize> = Vec::new();
        while !pool.is_empty() {
            let back = |n: usize| list.len().checked_sub(n).map(|i| self.toys[list[i]].color);
            let fresh = pool.iter().position(|&i| Some(self.toys[i].color) != back(1) && Some(self.toys[i].color) != back(4));
            list.push(pool.remove(fresh.unwrap_or(0)));
        }
        if list.is_empty() {
            return false;
        }
        let spots = self.pile_spots();
        // Low in front of a buddy, so nobody disappears behind a tower.
        let most: Vec<usize> = spots.iter().map(|&(a, c)| if self.buds.iter().any(|u| (u.x - a).abs() < 1.05 && c > u.z && c - u.z < 3.4) { 2 } else { 5 }).collect();
        let mut count = vec![0; spots.len()];
        let mut order = Vec::new();
        for pass in 0..2 {
            for level in 0..12 {
                for n in 0..spots.len() {
                    if order.len() < list.len() && count[n] == level && (pass > 0 || level < most[n]) {
                        count[n] += 1;
                        order.push((n, level));
                    }
                }
            }
        }
        for (i, (n, level)) in list.into_iter().zip(order) {
            let (a, c) = spots[n];
            let to = Vector::new(a + self.dice.between(-0.04, 0.04), BH + level as f32 * (B + 0.002), c + self.dice.between(-0.04, 0.04));
            let turn = Rotation::from_rotation_y(YAW + self.dice.between(-0.09, 0.09));
            let toy = &mut self.toys[i];
            (toy.combo, toy.used) = (0, toy.used.max(1));
            let shape = toy.shape;
            self.world.against(shape, Group::NONE);
            let Some(b) = self.world.phys.bodies.get_mut(toy.body) else { continue };
            b.set_body_type(RigidBodyType::KinematicPositionBased, true);
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
            toy.go = Some(Walk { t: -(level as f32 * 0.06 + n as f32 * 0.03), from: b.translation(), to, turn: (*b.rotation(), turn), level });
        }
        if !self.moves {
            for i in 0..self.toys.len() {
                if let Some(go) = &mut self.toys[i].go {
                    go.t = 1.0;
                }
                self.walk(i);
            }
        }
        true
    }

    /// Where piles go: along both sides, clear of the cube and the buddies.
    fn pile_spots(&self) -> Vec<(f32, f32)> {
        let (hw, d0, d1) = (self.cam.hw, self.cam.d0, self.cam.d1);
        let mut spots = Vec::new();
        let mut a = hw - 0.62;
        while a > 2.3 {
            let mut c = d1 - 0.7;
            let mut n = 0;
            while c > d0 + 0.5 {
                for side in [-1.0, 1.0] {
                    let x = side * (a - (n % 2) as f32 * 0.12);
                    let l = upright_yaw().inverse() * Vector::new(x, 0.0, c - CZ);
                    let in_cube = l.x.abs().max(l.z.abs()) < 2.15 || (c > CZ && x.abs() < 2.5);
                    if !in_cube && !self.by_hunter(x, c) && !self.buds.iter().any(|u| (u.x - x).hypot(u.z - c) < 1.12) {
                        spots.push((x, c));
                    }
                }
                c -= 1.02;
                n += 1;
            }
            a -= 1.02;
        }
        if spots.is_empty() {
            spots = vec![(0.7 - hw, 0.0), (hw - 0.7, 0.0)];
        }
        spots.truncate(10);
        spots
    }

    pub(super) fn walk(&mut self, i: usize) {
        let toy = &mut self.toys[i];
        let Some(go) = &mut toy.go else { return };
        go.t += STEP;
        let t = (go.t / 0.42).clamp(0.0, 1.0);
        let e = t * t * (3.0 - 2.0 * t);
        let at = go.from.lerp(go.to, e) + Vector::new(0.0, (e * std::f32::consts::PI).sin() * 1.6, 0.0);
        let turn = go.turn.0.slerp(go.turn.1, e);
        let level = go.level;
        let Some(b) = self.world.phys.bodies.get_mut(toy.body) else { return };
        b.set_translation(if t < 1.0 { at } else { go.to }, true);
        b.set_rotation(turn, true);
        if t < 1.0 {
            return;
        }
        toy.go = None;
        (toy.air, toy.flash) = (false, 0.5);
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_linvel(Vector::ZERO, true);
        b.set_angvel(Vector::ZERO, true);
        may_sleep(b, true);
        self.set_free(i);
        brick_sounds::play(Cue::Clack(3.0 + level as f32));
    }
}

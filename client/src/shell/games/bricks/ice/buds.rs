//! The buddies on the ice: where they stand, their hops and happy moves.

use banada_ui::{buddy as art, buddy::Dressed, buddy3d, sprite};
use eframe::egui::{self, vec2, Painter};
use rapier3d::prelude::{ColliderHandle, Vector};

use super::{world::STEP, Bud, Did, Ice};
use crate::shell::buddy;

pub(super) struct Friend {
    pub key: String,
    id: u64,
    pub dressed: Dressed,
    friend: bool,
    post: ColliderHandle,
    pub x: f32,
    pub z: f32,
    /// Its hop, and how fast it goes.
    pub y: f32,
    speed: f32,
    happy: Option<f64>,
    hit_at: f64,
}

impl Ice {
    pub(super) fn set_buds(&mut self, list: &[Bud]) {
        for i in (0..self.buds.len()).rev() {
            if !list.iter().any(|b| b.key == self.buds[i].key) {
                let gone = self.buds.remove(i);
                self.world.remove_post(gone.post);
            }
        }
        let mut now = Vec::with_capacity(list.len());
        for bud in list {
            let mut u = match self.buds.iter().position(|u| u.key == bud.key) {
                Some(i) => self.buds.remove(i),
                None => {
                    self.next_id += 1;
                    let post = self.world.bud(self.next_id);
                    Friend { key: bud.key.clone(), id: self.next_id, dressed: bud.dressed, friend: bud.friend, post, x: 0.0, z: 0.0, y: 0.0, speed: 0.0, happy: None, hit_at: -9.0 }
                }
            };
            (u.dressed, u.friend) = (bud.dressed, bud.friend);
            now.push(u);
        }
        self.buds = now;
        self.place();
    }

    /// Your buddy front right, friends in the other corners; Hunter has the
    /// front left one if he is on the ice.
    pub(super) fn place(&mut self) {
        let (hw, d0, d1) = (self.cam.hw, self.cam.d0, self.cam.d1);
        let mut spots = vec![(0.55 - hw, d0 + 0.7), (1.0 - hw, d1 - 0.85), (hw - 0.55, d0 + 0.7), (2.3 - hw, d0 + 0.6)];
        if self.hunter_on_ice().is_some() {
            spots.remove(1);
        }
        let mut n = 0;
        for u in &mut self.buds {
            let (x, z) = if u.friend {
                n += 1;
                spots[(n - 1) % spots.len()]
            } else {
                (hw - 1.0, d1 - 0.85)
            };
            if (u.x, u.z) != (x, z) {
                (u.x, u.z) = (x, z);
                self.world.put(u.post, Vector::new(x, 0.9, z));
            }
        }
    }

    pub(super) fn cheer_one(&mut self, i: usize, hop: f32) {
        let u = &mut self.buds[i];
        u.happy = Some(self.clock);
        if self.moves && u.y <= 0.01 {
            u.speed = hop;
        }
    }

    pub(super) fn cheer_all(&mut self) {
        for i in 0..self.buds.len() {
            self.cheer_one(i, 5.0);
        }
    }

    /// A brick flew into a buddy.
    pub(super) fn bumped(&mut self, id: u64, speed: f32, yours: bool) {
        if id == super::hunter::ID && speed > 2.5 {
            self.hunter_blinks();
        }
        let Some(i) = self.buds.iter().position(|u| u.id == id) else { return };
        if speed > 2.5 && self.clock - self.buds[i].hit_at > 0.5 {
            self.buds[i].hit_at = self.clock;
            self.cheer_one(i, 3.5);
            if yours {
                self.did.push(Did::Bumped(self.buds[i].key.clone()));
            }
        }
    }

    pub(super) fn pass_buds(&mut self) {
        for u in &mut self.buds {
            u.speed -= 26.0 * STEP;
            u.y = (u.y + u.speed * STEP).max(0.0);
            if u.y == 0.0 {
                u.speed = u.speed.max(0.0);
            }
            if u.happy.is_some_and(|since| self.clock - since > buddy3d::length(&u.dressed, sprite::Play::Happy)) {
                u.happy = None;
            }
        }
    }

    pub(super) fn buds_moving(&self) -> bool {
        self.buds.iter().any(|u| u.y > 0.0 || u.happy.is_some())
    }

    pub(super) fn paint_bud(&self, ui: &egui::Ui, painter: &Painter, cam: &super::camera::Camera, i: usize) {
        let u = &self.buds[i];
        let seen = cam.see(u.x, u.y, u.z);
        // A grown one is bigger than a baby, but nobody hides the cube.
        let rel = u.dressed.relative_size();
        let own = 2.15 * seen.q * rel.clamp(0.7, 1.0);
        let foot = seen.at + vec2(0.0, art::feet(own));
        let time = buddy::alive(ui, &u.dressed, self.moves);
        let play = u.happy.filter(|_| self.moves).map(|since| (sprite::Play::Happy, self.clock - since));
        let pose = sprite::Pose { play, up: u.y * seen.q, ..Default::default() };
        art::paint_stage(painter, &u.dressed, foot, own / rel, pose, time);
    }
}

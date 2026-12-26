//! Which loose brick melts when the ice has no room for another: one nobody
//! can see first, and never one you have just knocked out beside the pointer
//! while there is any other to take.

use eframe::egui::Rect;
use rapier3d::prelude::Vector;

use super::{world::BH, Ice};

/// A brick is new this long: still flying out, so it isn't counted as lost
/// from sight however it is covered.
const NEW: f64 = 1.5;
/// How near the pointer is "right where you are looking", in ice units.
const NEAR: f32 = 1.8;

impl Ice {
    /// Makes room for one more brick.
    pub(super) fn make_room(&mut self) {
        let free = |t: &&super::toys::Toy| t.gone.is_none() && Some(t.id) != self.held;
        let over = (self.toys.iter().filter(free).count() + 1).saturating_sub(self.cap());
        if over == 0 {
            return;
        }
        let pressed = self.press.as_ref().map(|p| p.id);
        // Played with last, then by how much you would miss it, then the oldest.
        let mut list: Vec<(u32, u8, f64, usize)> = self
            .toys
            .iter()
            .enumerate()
            .filter(|(_, t)| free(t) && Some(t.id) != pressed)
            .map(|(i, t)| (t.used, self.missed(i), t.born, i))
            .collect();
        list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.total_cmp(&b.2)));
        for &(.., i) in list.iter().take(over) {
            self.toys[i].gone = Some(self.clock);
        }
    }

    /// How much you would miss brick `i`: 0 out of sight, 1 lying in view, 2 new
    /// and in view, 3 right by the pointer.
    fn missed(&self, i: usize) -> u8 {
        let toy = &self.toys[i];
        let new = self.clock - toy.born < NEW || toy.combo > 0;
        if !new && self.hidden(i) {
            return 0;
        }
        let seen = self.cam.at(self.body(toy).translation());
        if self.mouse.is_some_and(|m| seen.at.distance(m) < NEAR * seen.q) {
            3
        } else if new {
            2
        } else {
            1
        }
    }

    /// Whether next to nothing of brick `i` can be seen: the cube, other bricks,
    /// a buddy or Hunter stand in front of it.
    pub(super) fn hidden(&self, i: usize) -> bool {
        let body = self.body(&self.toys[i]);
        let (middle, turn) = (body.translation(), *body.rotation());
        // The middle and a little in from each corner.
        let spots = (0..9).map(|n| {
            if n == 8 {
                return middle;
            }
            let side = |bit: usize| if n & bit == 0 { -BH } else { BH } * 0.75;
            middle + turn * Vector::new(side(1), side(2), side(4))
        });
        spots.filter(|&p| self.covered(i, self.cam.at(p).at)).count() >= 8
    }

    /// Whether something stands in front of brick `i` at this point of the screen.
    fn covered(&self, i: usize, at: eframe::egui::Pos2) -> bool {
        let ray = self.cam.ray(at);
        let hit = |j: usize| {
            let b = self.body(&self.toys[j]);
            ray.hits(*b.rotation(), b.translation(), Vector::splat(BH)).map(|(far, _)| far)
        };
        // A spot beside the brick's own outline counts from its middle.
        let own = hit(i).unwrap_or_else(|| (self.body(&self.toys[i]).translation() - ray.from).length() - BH);
        if self.shown.brick(&self.cube.cells, at).is_some_and(|(far, ..)| far < own) {
            return true;
        }
        if (0..self.toys.len()).any(|j| j != i && self.toys[j].gone.is_none() && hit(j).is_some_and(|far| far < own)) {
            return true;
        }
        let deep = self.cam.at(self.body(&self.toys[i]).translation()).deep;
        let buddy = (0..self.buds.len()).any(|n| {
            let u = &self.buds[n];
            let rect = self.bud_rect(n);
            self.cam.see(u.x, 0.95, u.z).deep < deep && Rect::from_center_size(rect.center(), rect.size() * 0.75).contains(at)
        });
        buddy || self.hunter_on_ice().is_some_and(|p| self.cam.at(p).deep < deep && self.hunter_rect().contains(at))
    }
}

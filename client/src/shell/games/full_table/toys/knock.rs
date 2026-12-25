//! A knock on the bare felt: a ripple, and a note of its own for each part of
//! the table.

use eframe::egui::{Painter, Pos2, Shape, Stroke};

use crate::{services::felt_knock, shell::games::full_table::{draw, Places}};

/// The table is tuned: nine parts from left to right, and the near half is
/// deeper than the far.
const PARTS: usize = 9;
const RIPPLE: f64 = 0.48;

#[derive(Default)]
pub struct Knocks {
    /// How fast you are knocking: bigger rings, a little louder.
    drum: f32,
    drummed: f64,
    /// When the last knock at full strength was.
    full: f64,
    rings: Vec<(Pos2, f64, f32)>,
}

/// The part of the table `p` (units) is on: which of the nine from the left,
/// and whether in the near half.
pub fn part_at(places: &Places, p: Pos2) -> (usize, bool) {
    let across = ((p.x - (places.cx - places.rx)) / (2.0 * places.rx)).clamp(0.0, 0.999);
    let near = p.y > (places.yb + places.cy + places.ry) / 2.0;
    ((across * PARTS as f32) as usize, near)
}

impl Knocks {
    /// A knock at `p`: how hard it is to sound.
    pub fn knock(&mut self, p: Pos2, now: f64) -> f32 {
        let gap = now - self.drummed;
        let slack = (gap / 0.18) as f32;
        self.drum = (self.drum - slack).clamp(0.0, 9.0) + 1.0;
        self.drummed = now;
        self.rings.push((p, now, self.drum));
        let soft = felt_knock::soft(gap, now - self.full);
        if soft >= 1.0 {
            self.full = now;
        }
        soft
    }

    pub fn moving(&self) -> bool {
        !self.rings.is_empty()
    }

    pub fn paint(&mut self, painter: &Painter, places: &Places, now: f64) {
        self.rings.retain(|r| now - r.1 < RIPPLE);
        for &(at, since, drum) in &self.rings {
            let t = ((now - since) / RIPPLE) as f32;
            let out = 1.0 - (1.0 - t).powi(2);
            let r = places.len(places.pick(34.0, 24.0)) * (0.15 + (0.85 + drum * 0.14) * out);
            let color = draw::ink::VIOLET.gamma_multiply(0.9 * (1.0 - t));
            painter.add(Shape::circle_stroke(places.at(at), r, Stroke::new(places.len(2.0).max(1.5), color)));
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2, Rect};

    use super::*;

    #[test]
    fn each_part_of_the_table_has_its_own_knock_and_a_fast_run_is_softer() {
        let places = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
        let part = |across: f32, y: f32| part_at(&places, pos2(places.cx + places.rx * across, y));
        let far: Vec<_> = (0..9).map(|i| part((i as f32 + 0.5) / 4.5 - 1.0, places.yb + 10.0)).collect();
        assert_eq!(far, (0..9).map(|i| (i, false)).collect::<Vec<_>>());
        assert_eq!(part(-0.9, places.cy + places.ry - 40.0), (0, true));
        let mut k = Knocks::default();
        let at = pos2(places.cx, places.cy);
        assert_eq!(k.knock(at, 10.0), 1.0);
        assert!(k.knock(at, 10.1) < 0.5);
        assert_eq!(k.knock(at, 12.0), 1.0);
    }
}

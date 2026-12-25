//! A knock on the bare felt: a ripple, and a note of its own for each part of
//! the table.

use eframe::egui::{Painter, Pos2, Shape, Stroke};

use crate::shell::games::full_table::{draw, Places};

/// The table is tuned: a five note scale runs left to right, so any mix of
/// spots sounds right together, and the near half is an octave under the far.
const SCALE: [i32; 9] = [0, 2, 4, 7, 9, 12, 14, 16, 19];
const RIPPLE: f64 = 0.48;

#[derive(Default)]
pub struct Knocks {
    /// How fast you are knocking: bigger rings, a little louder.
    drum: f32,
    drummed: f64,
    rings: Vec<(Pos2, f64, f32)>,
}

/// The note at `p` (units), in hertz.
pub fn note_at(places: &Places, p: Pos2) -> f32 {
    let across = ((p.x - (places.cx - places.rx)) / (2.0 * places.rx)).clamp(0.0, 0.999);
    let near = p.y > (places.yb + places.cy + places.ry) / 2.0;
    let step = SCALE[(across * SCALE.len() as f32) as usize];
    (if near { 110.0 } else { 220.0 }) * 2f32.powf(step as f32 / 12.0)
}

impl Knocks {
    /// A knock at `p`: how loud it is to be.
    pub fn knock(&mut self, p: Pos2, now: f64) -> f32 {
        let slack = ((now - self.drummed) / 0.18) as f32;
        self.drum = (self.drum - slack).clamp(0.0, 9.0) + 1.0;
        self.drummed = now;
        self.rings.push((p, now, self.drum));
        0.35 + self.drum * 0.025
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
    fn each_part_of_the_table_has_its_own_note() {
        let places = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
        let note = |across: f32, y: f32| note_at(&places, pos2(places.cx + places.rx * across, y));
        let far: Vec<f32> = (0..9).map(|i| note((i as f32 + 0.5) / 4.5 - 1.0, places.yb + 10.0)).collect();
        assert!(far.windows(2).all(|w| w[1] > w[0]), "{far:?}");
        assert!((note(-0.9, places.cy + places.ry - 40.0) * 2.0 - far[0]).abs() < 0.01, "near is an octave down");
        // Nothing higher than the owner finds pleasant.
        assert!(far.iter().all(|&n| n * 1.8 < 1800.0));
    }
}

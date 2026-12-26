//! A knock on the bare felt: a ripple, and a note of its own for each part of
//! the table.

use eframe::egui::{Painter, Pos2, Shape, Stroke};

use crate::{services::felt_knock, shell::games::full_table::{draw, Places}};

/// The table is tuned: nine parts from left to right, and the near half is
/// deeper than the far.
const PARTS: usize = 9;
const RIPPLE: f64 = 0.48;
/// Knocking hurries the table along: each knock adds a step of the way to
/// `FASTEST` times its own pace, which holds for `HOLDS` seconds after the last
/// one and then eases back over `EASES`.
const STEP: f64 = 0.2;
const FASTEST: f64 = 1.7;
const HOLDS: f64 = 2.0;
const EASES: f64 = 4.0;

#[derive(Default)]
pub struct Knocks {
    /// How fast you are knocking: bigger rings, a little louder.
    drum: f32,
    drummed: f64,
    rings: Vec<(Pos2, f64, f32)>,
    /// How hurried the table is, 0 to 1, as of the last knock; the pace it has
    /// got to, over its own (so 0 is its own), and when that was last asked.
    hurry: f64,
    pace: f64,
    paced: f64,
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
        self.hurry = (self.hurried(now) + STEP).min(1.0);
        let gap = now - self.drummed;
        let slack = (gap / 0.18) as f32;
        self.drum = (self.drum - slack).clamp(0.0, 9.0) + 1.0;
        self.drummed = now;
        self.rings.push((p, now, self.drum));
        felt_knock::soft(gap)
    }

    fn hurried(&self, now: f64) -> f64 {
        let since = now - self.drummed - HOLDS;
        (self.hurry - since.max(0.0) / EASES).max(0.0)
    }

    /// The seconds the table has got ahead of the clock since the last frame.
    /// The pace never jumps: it leans towards where the knocking has it.
    pub fn ahead(&mut self, now: f64) -> f64 {
        let passed = (now - self.paced).clamp(0.0, 0.1);
        self.paced = now;
        let want = self.hurried(now) * (FASTEST - 1.0);
        self.pace += (want - self.pace) * (passed * 4.0).min(1.0);
        if want == 0.0 && self.pace < 0.01 {
            self.pace = 0.0;
        }
        self.pace * passed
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

    #[test]
    fn knocking_ramps_the_pace_and_it_eases_back() {
        let run = |k: &mut Knocks, from: f64, secs: f64| (1..=(secs * 60.0) as u32).map(|i| k.ahead(from + f64::from(i) / 60.0)).sum::<f64>();
        let at = pos2(0.0, 0.0);
        let mut k = Knocks::default();
        assert_eq!(run(&mut k, 0.0, 1.0), 0.0);
        k.knock(at, 1.0);
        let one = run(&mut k, 1.0, 1.0);
        for i in 0..8 {
            k.knock(at, 2.0 + 0.1 * f64::from(i));
        }
        k.ahead(2.7);
        let many = run(&mut k, 2.7, 1.0);
        assert!(one > 0.05 && one < 0.15, "{one}");
        assert!(many > 0.5 && many <= FASTEST - 1.0, "{many}");
        run(&mut k, 3.7, 8.0);
        assert_eq!(run(&mut k, 11.7, 1.0), 0.0);
    }
}

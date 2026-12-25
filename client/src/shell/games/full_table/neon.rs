//! The blackjack moment: your two cards fan open, each gets a neon edge in the
//! table's electric purple, and they close again. Any table can use it: ask
//! `lean` how a card stands at a time, turn and move the card that way, and
//! draw its `edge` before the card. All of it follows from the time it started.

use eframe::egui::{pos2, vec2, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::shell::games::full_table::draw::{self, ink};
use crate::shell::games::full_table::Places;

/// All of it, in seconds.
pub(in crate::shell::games) const LONG: f64 = 2.3;

/// How one card of the two stands, and how its edge is lit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::shell::games) struct Lean {
    /// Radians, clockwise, about the middle of the card's foot.
    pub angle: f32,
    /// In the units of the card's rect; up is negative.
    pub shift: Vec2,
    /// How far round the edge the light has run, 0 to 1.
    pub light: f32,
    /// How strong it is, 0 to 1.
    pub strength: f32,
}

impl Lean {
    /// For two cards that already lie side by side with something close all
    /// round them (Hold'em): they turn, and draw in and down a little, where
    /// Igloo 21's step apart.
    pub fn snug(self) -> Self {
        Self { shift: self.shift * vec2(-0.5, -1.0), ..self }
    }
}

fn unit(t: f64) -> f32 {
    (t as f32).clamp(0.0, 1.0)
}

fn out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// Out past the end and back.
fn back(t: f32) -> f32 {
    let (c, t) = (1.9, t - 1.0);
    1.0 + (c + 1.0) * t * t * t + c * t * t
}

/// Card `card` (0 the left one, 1 the right) lying at `rest`, `since` seconds
/// in. Without movement the cards stay put and the whole edge fades in and out.
pub(in crate::shell::games) fn lean(since: f64, moves: bool, card: usize, rest: Rect) -> Lean {
    if !(0.0..LONG).contains(&since) {
        return Lean::default();
    }
    if !moves {
        return Lean { light: 1.0, strength: unit(since / 0.4).min(unit((LONG - since) / 0.5)), ..Lean::default() };
    }
    let open = back(unit(since / 0.35)) * (1.0 - out(unit((since - 1.8) / 0.35)));
    let side = if card == 0 { -1.0 } else { 1.0 };
    Lean {
        angle: side * 0.13 * open,
        shift: vec2(side * rest.width() * 16.0 / 104.0, -rest.height() * 8.0 / 147.0) * open,
        light: out(unit((since - 0.3 - 0.22 * card as f64) / 0.5)),
        strength: unit((LONG - since) / 0.45),
    }
}

/// Where `p` of the card at `rest` goes when it leans.
pub(in crate::shell::games) fn moved(p: Pos2, rest: Rect, lean: &Lean) -> Pos2 {
    let foot = rest.center_bottom();
    let (s, c) = lean.angle.sin_cos();
    let v = p - foot;
    foot + vec2(v.x * c - v.y * s, v.x * s + v.y * c) + lean.shift
}

/// Half the way round a rounded box, from the middle of its foot up to the
/// middle of its head: the right side for `side` 1, the left for -1.
fn half(area: Rect, r: f32, side: f32) -> Vec<Pos2> {
    let (m, w) = (area.center().x, area.width() / 2.0 - r);
    let mut points = vec![pos2(m, area.bottom())];
    let quarter = std::f32::consts::FRAC_PI_2;
    for (y, from) in [(area.bottom() - r, quarter), (area.top() + r, 0.0)] {
        for i in 0..=8 {
            let a = from - quarter * i as f32 / 8.0;
            points.push(pos2(m + side * (w + r * a.cos()), y + r * a.sin()));
        }
    }
    points.push(pos2(m, area.top()));
    points
}

/// The first `part` (0 to 1) of a line, by its length.
fn first(points: &[Pos2], part: f32) -> Vec<Pos2> {
    let mut left = points.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * part;
    let mut to = vec![points[0]];
    for w in points.windows(2) {
        let long = w[0].distance(w[1]);
        if long >= left {
            to.push(w[0].lerp(w[1], if long > 0.0 { left / long } else { 0.0 }));
            break;
        }
        left -= long;
        to.push(w[1]);
    }
    to
}

/// The neon edge of the card lying at `rest` (units): paint it before the card.
pub(in crate::shell::games) fn edge(painter: &Painter, places: &Places, rest: Rect, lean: &Lean) {
    if lean.light <= 0.0 || lean.strength <= 0.0 {
        return;
    }
    let w = rest.width();
    let (area, r) = (rest.expand(w * 3.0 / 104.0), w * 11.0 / 104.0);
    let wide = places.len(w * 5.0 / 104.0);
    let lit = |line: Vec<Pos2>, closed: bool| {
        let line: Vec<Pos2> = line.into_iter().map(|p| places.at(moved(p, rest, lean))).collect();
        // Soft light, the tube, its white-hot middle.
        for (times, color, a) in [(3.6, ink::NEON, 0.07), (2.4, ink::NEON, 0.14), (1.7, ink::NEON, 0.3), (1.0, ink::NEON, 1.0), (0.46, ink::NEON_CORE, 0.95)] {
            let stroke = Stroke::new(wide * times, color.gamma_multiply(a * lean.strength));
            painter.add(if closed { draw::closed(line.clone(), stroke.width, stroke.color) } else { Shape::line(line.clone(), stroke) });
        }
    };
    if lean.light >= 1.0 {
        let mut whole = half(area, r, 1.0);
        whole.extend(half(area, r, -1.0).into_iter().rev().skip(1));
        whole.pop();
        lit(whole, true);
    } else {
        for side in [1.0, -1.0] {
            lit(first(&half(area, r, side), lean.light), false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Rect {
        Rect::from_min_size(pos2(100.0, 200.0), vec2(104.0, 147.0))
    }

    #[test]
    fn the_two_cards_fan_apart_and_close_again() {
        let (a, k) = (lean(1.1, true, 0, card()), lean(1.1, true, 1, card()));
        assert!(a.angle < -0.12 && k.angle > 0.12 && a.shift.x < -15.0 && k.shift.x > 15.0);
        assert_eq!((a.light, k.light, a.strength), (1.0, 1.0, 1.0));
        let shut = lean(2.2, true, 1, card());
        assert!(shut.angle.abs() < 1e-4 && shut.shift.length() < 1e-2 && shut.strength < 0.3);
        assert_eq!(lean(LONG, true, 0, card()), Lean::default());
    }

    #[test]
    fn without_movement_only_the_light_fades() {
        let still = lean(1.0, false, 0, card());
        assert_eq!((still.angle, still.shift, still.light, still.strength), (0.0, Vec2::ZERO, 1.0, 1.0));
        assert!(lean(0.1, false, 0, card()).strength < 0.3);
    }

    #[test]
    fn a_part_of_a_line_is_measured_along_it() {
        let line = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)];
        assert_eq!(first(&line, 0.75), vec![pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 5.0)]);
    }
}

//! The rack's chips you can't afford yet. Of every set: an empty spot whose
//! ring fills as your shells get closer to the price, until the chip drops
//! into it. Of the Tactical set: a matte black chip with its number under a
//! black bar, until a scan declassifies it. The pointer shows the number.

use std::f32::consts::{FRAC_PI_2, TAU};

use banada_ui::chip_sets::{self, ChipSet};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use super::{
    chips,
    draw::{self, mix, rgb, rgba, Xf},
};
use crate::shell::games::tabletop::LEAST_LABEL;

/// Seconds a chip takes to become yours, and to be out of reach again.
const FREED: f32 = 0.8;
const SHUT: f32 = 0.3;

/// How far each chip of the rack is on its way: 0 out of reach, 1 yours.
#[derive(Default)]
pub(super) struct Locks {
    chips: Vec<Lock>,
}

#[derive(Clone, Copy)]
struct Lock {
    yours: bool,
    free: f32,
    seen: f64,
}

impl Locks {
    /// Chip `i`, `near` its price (1: it is afforded), at `now`. A rack that
    /// is new stands as it is; one that was away goes on from what it showed.
    pub fn step(&mut self, i: usize, near: f32, now: f64, moves: bool) -> f32 {
        let yours = near >= 1.0;
        let to = if yours { 1.0 } else { 0.0 };
        while self.chips.len() <= i {
            self.chips.push(Lock { yours, free: to, seen: now });
        }
        let lock = &mut self.chips[i];
        let since = (now - lock.seen).clamp(0.0, 0.05) as f32;
        let free = if yours { lock.free + since / FREED } else { lock.free - since / SHUT };
        *lock = Lock { yours, free: if moves { free.clamp(0.0, 1.0) } else { to }, seen: now };
        lock.free
    }

    /// Is chip `i` out of reach?
    pub fn shut(&self, i: usize) -> bool {
        self.chips.get(i).is_some_and(|l| !l.yours)
    }
}

/// How far `x` is from `a` to `b`, 0 to 1.
fn span(x: f32, a: f32, b: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

fn soft(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// A chip as it is shown while it isn't yours, or not quite.
pub(super) struct Shut<'a> {
    pub set: Option<ChipSet>,
    pub chip: usize,
    pub words: &'a str,
    pub c: Pos2,
    /// Points across.
    pub d: f32,
    /// How much of its price you have.
    pub near: f32,
    pub free: f32,
    /// The pointer is on it: 0 to 1.
    pub peek: f32,
    /// A time is written on it, where the inner dashes run.
    pub timed: bool,
}

impl Shut<'_> {
    pub fn paint(&self, painter: &Painter) {
        match self.set {
            Some(ChipSet::Tactical) => self.classified(painter),
            _ => self.spot(painter),
        }
        // It's yours: a ring of its colour runs outwards.
        let t = span(self.free, 0.45, 1.0);
        if t > 0.0 && t < 1.0 {
            let far = 1.0 - (1.0 - t).powi(3);
            let (r, wide) = (self.d * (0.49 + 0.17 * far), self.d * 0.035 * (1.0 - t));
            painter.add(draw::closed(draw::ellipse(self.c, r, r), wide, mix(self.color(), Color32::WHITE, 0.45).gamma_multiply(1.0 - t)));
        }
    }

    /// The value's own colour, as this set has it.
    fn color(&self) -> Color32 {
        match self.set {
            Some(ChipSet::Tactical) => chip_sets::number(self.set, self.chip, self.words, self.d).color,
            _ => chips::color(self.chip),
        }
    }

    fn number(&self, painter: &Painter, color: Color32) -> Shape {
        let size = (chip_sets::number(None, self.chip, self.words, self.d).size * self.d).max(LEAST_LABEL);
        chips::label(painter, self.c + vec2(0.0, 0.01 * self.d), self.words, size, color)
    }

    fn chip(&self, painter: &Painter) -> Vec<Shape> {
        chips::face(painter, self.set, self.c, self.d, self.chip, self.words)
    }

    fn spot(&self, painter: &Painter) {
        let Shut { c, d, free, peek, timed, .. } = *self;
        let (r, color) = (0.465 * d, self.color());
        if free < 0.5 {
            // A dark well, deepest at its edge.
            for (k, dark) in [(1.0, 0x0103_0ecc), (0.95, 0x0407_1a66), (0.8, 0x080e_2c55)] {
                painter.add(draw::filled(draw::ellipse(c, r * k, r * k), rgba(dark)));
            }
            painter.add(draw::closed(draw::ellipse(c, r, r), (0.02 * d).max(1.2), color.gamma_multiply(0.26 + 0.2 * peek)));
            if !timed {
                painter.extend(draw::dashed(&draw::ellipse(c, 0.78 * r, 0.78 * r), 0.035 * d, 0.042 * d, (0.012 * d).max(1.0), color.gamma_multiply(0.3)));
            }
            // As far round as you are.
            let near = self.near.clamp(0.0, 1.0);
            if near > 0.0 {
                let to = TAU * near;
                let round = draw::arc(c, r, r, -FRAC_PI_2, to - FRAC_PI_2, (64.0 * near).ceil().max(2.0) as usize);
                let wide = (0.034 * d).max(1.8);
                for (more, strong) in [(3.4, 0.1), (2.1, 0.16), (1.0, 1.0)] {
                    painter.add(Shape::line(round.clone(), Stroke::new(wide * more, mix(color, Color32::WHITE, 0.12).gamma_multiply(strong))));
                }
                for end in [round[0], round[round.len() - 1]] {
                    painter.circle_filled(end, wide / 2.0, mix(color, Color32::WHITE, 0.12));
                }
            }
            painter.add(self.number(painter, mix(color, rgb(0xcfd8ff), 0.25 + 0.4 * peek).gamma_multiply(0.82 + 0.18 * peek)));
        }
        // The chip falls into its place and bounces once.
        let t = span(free, 0.04, 0.62);
        if t > 0.0 {
            let up = if t < 0.6 { 1.0 - (t / 0.6).powi(2) } else { 0.1 * ((t - 0.6) / 0.4 * std::f32::consts::PI).sin() };
            let alpha = span(t, 0.0, 0.25);
            painter.add(draw::filled(draw::ellipse(c + vec2(0.0, (0.08 + 0.2 * up) * d), 0.45 * d, 0.42 * d), Color32::from_black_alpha((120.0 * up * alpha) as u8)));
            draw::paint(painter, self.chip(painter), Xf { scale: Vec2::splat(1.0 + 0.22 * up), shift: vec2(0.0, -0.55 * d * up), alpha, ..Xf::about(c) });
        }
    }

    fn classified(&self, painter: &Painter) {
        let Shut { c, d, free, peek, .. } = *self;
        let (r, color) = (0.486 * d, self.color());
        let all = Rect::from_center_size(c, Vec2::splat(1.3 * d));
        // Where the scan is, from the chip's left edge to its right.
        let went = soft(span(free, 0.04, 0.68));
        let cut = c.x - r + 2.0 * r * went;
        if went < 1.0 {
            let right = painter.with_clip_rect(painter.clip_rect().intersect(Rect::from_min_max(pos2(if free > 0.0 { cut } else { all.left() }, all.top()), all.max)));
            match chip_sets::classified(&right, c, r) {
                Some(face) => right.add(face),
                None => right.add(draw::filled(draw::ellipse(c, r, r), rgb(0x23262f))),
            };
            for (more, strong) in [(4.2, 0.1), (2.4, 0.18), (1.0, 0.9)] {
                right.add(draw::closed(draw::ellipse(c, 0.985 * r, 0.985 * r), (0.017 * d).max(1.2) * more, color.gamma_multiply(strong)));
            }
            // The bar, inside the middle: the pointer slides it off the number.
            let (half, high, well) = (0.25 * d, 0.1175 * d, 0.6 * r);
            let from = c.x - half + soft(peek) * 0.64 * d;
            if peek > 0.0 {
                let seen = right.with_clip_rect(right.clip_rect().intersect(Rect::from_min_max(all.min, pos2(from, all.bottom()))));
                seen.add(self.number(&seen, mix(color, Color32::WHITE, 0.3)));
            }
            let (from, to) = (from.max(c.x - well), (from + 2.0 * half).min(c.x + well));
            if from < to {
                let edge = |i: usize, side: f32| {
                    let x = from + (to - from) * i as f32 / 16.0;
                    pos2(x, c.y + side * high.min((well * well - (x - c.x).powi(2)).max(0.0).sqrt()))
                };
                let top: Vec<Pos2> = (0..=16).map(|i| edge(i, -1.0)).collect();
                right.add(draw::filled(top.iter().copied().chain((0..=16).rev().map(|i| edge(i, 1.0))).collect(), rgb(0x010203)));
                right.add(Shape::line(top, Stroke::new((0.009 * d).max(0.8), Color32::from_white_alpha(33))));
            }
        }
        if free > 0.0 {
            // The real chip, where the scan has been.
            let left = painter.with_clip_rect(painter.clip_rect().intersect(Rect::from_min_max(all.min, pos2(if went < 1.0 { cut } else { all.right() }, all.bottom()))));
            left.extend(self.chip(&left));
            if went > 0.0 && went < 1.0 {
                let high = (r * r - (cut - c.x).powi(2)).max(0.0).sqrt();
                for (wide, shade) in [(0.12, color.gamma_multiply(0.14)), (0.06, color.gamma_multiply(0.3)), (0.02, Color32::WHITE)] {
                    painter.line_segment([pos2(cut, c.y - high), pos2(cut, c.y + high)], Stroke::new((wide * d).max(1.2), shade));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_becomes_yours_in_time_and_only_when_it_wasn_t() {
        let mut locks = Locks::default();
        // A rack that is new shows what is so, without a show.
        assert_eq!((locks.step(0, 1.0, 5.0, true), locks.step(1, 0.4, 5.0, true)), (1.0, 0.0));
        assert!(!locks.shut(0) && locks.shut(1));
        // Away for a hand, and now it is afforded: it begins here, at once pickable.
        let first = locks.step(1, 1.2, 60.0, true);
        assert!(first > 0.0 && first < 0.1 && !locks.shut(1), "{first}");
        let mut now = 60.0;
        while now < 61.0 {
            now += 0.02;
            locks.step(1, 1.2, now, true);
        }
        assert_eq!(locks.step(1, 1.2, now, true), 1.0);
        // With the animations off it is there at once, both ways.
        assert_eq!((locks.step(1, 0.9, now, false), locks.step(1, 1.0, now, false)), (0.0, 1.0));
    }
}

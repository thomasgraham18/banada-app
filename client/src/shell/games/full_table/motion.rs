//! What moves by itself when a thing on the table appears, changes place or is
//! turned over, as the drawing's styles do it. Each thing has a name of its
//! own; one that wasn't drawn last frame is forgotten, and appears anew.
//!
//! Time is egui's (`input.time`), places are units.

use std::{
    collections::HashMap,
    hash::Hash,
};

use banada_ui as kit;
#[cfg(test)]
use eframe::egui::pos2;
use eframe::egui::{vec2, Id, Pos2};

use super::draw::{bezier, Xf, EASE, EASE_IN, EASE_IN_OUT, EASE_OUT, SOFT};

/// A card's slide from the shoe.
const SLIDE: f64 = 0.46;
/// The hidden card turning over.
const FLIP: f64 = 0.26;
/// Words that come up.
const POP: f64 = 0.32;
/// A shake: no more goes there.
const NUDGE: f64 = 0.26;

/// How much of a card's wind-up takes, of its whole way.
const WIND: f32 = 0.16;

/// How far the eye is from a card turned slowly (`perspective`), in units.
pub(super) const PERSPECTIVE: f32 = 620.0;

/// His card turned slowly: lifted off the table until it is edge on, or laid
/// down again, its face up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Slow {
    pub since: f64,
    pub long: f64,
    /// How large it grows at its highest.
    pub big: f32,
    pub down: bool,
}

/// How such a card is held: `up` units off its place, `scale` times its size,
/// turned `tilt` radians about its upright middle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Held {
    pub up: f32,
    pub scale: f32,
    pub tilt: f32,
}

impl Slow {
    pub fn pose(&self, now: f64) -> Held {
        let t = ((now - self.since) / self.long).clamp(0.0, 1.0) as f32;
        let big = self.big;
        // (up, scale, degrees) at a share of the way.
        let (keys, p): (&[(f32, f32, f32, f32)], f32) = if self.down {
            (&[(0.0, 8.0, big, 90.0), (0.72, 2.0, 1.04, -9.0), (1.0, 0.0, 1.0, 0.0)], bezier(EASE_OUT, t))
        } else {
            (&[(0.0, 0.0, 1.0, 0.0), (0.3, 5.0, 1.0 + (big - 1.0) * 0.5, -10.0), (0.78, 8.0, big, -32.0), (1.0, 8.0, big, -90.0)], bezier(EASE_IN_OUT, t))
        };
        let next = keys.iter().position(|k| k.0 >= p).unwrap_or(keys.len() - 1).max(1);
        let (a, b) = (keys[next - 1], keys[next]);
        let mut u = (p - a.0) / (b.0 - a.0);
        // It falls onto the table.
        if self.down && next == 2 {
            u = bezier(EASE_IN, u);
        }
        let mix = |x: f32, y: f32| x + (y - x) * u;
        Held { up: mix(a.1, b.1), scale: mix(a.2, b.2), tilt: mix(a.3, b.3).to_radians() }
    }
}

/// A thrown card's way at `t`: drawn back a little first, then out, a touch
/// past its place and back onto it. 0 to 1.
fn thrown(t: f32) -> f32 {
    if t < WIND {
        return -0.03 * (std::f32::consts::PI * t / WIND).sin();
    }
    let u = (t - WIND) / (1.0 - WIND) - 1.0;
    1.0 + 1.6 * u * u * u + 0.6 * u * u
}

#[derive(Clone, Copy)]
struct Thing {
    seen: u64,
    born: f64,
    from: Pos2,
    to: Pos2,
    since: f64,
    hidden: bool,
    turned: f64,
    nudged: f64,
}

#[derive(Default)]
pub(super) struct Motion {
    things: HashMap<Id, Thing>,
    frame: u64,
    now: f64,
    moves: bool,
    /// Something here moves until then.
    until: f64,
    /// What appears this frame lies there already.
    settled: bool,
    settle_next: bool,
}

/// Whose motion: a thing's name and what about it.
pub(super) fn key(kind: &'static str, of: impl Hash + std::fmt::Debug) -> Id {
    Id::unique(("full-table", kind, of))
}

impl Motion {
    /// A new frame begins.
    pub fn begin(&mut self, now: f64, moves: bool) {
        // A second pass at the same time is the same frame.
        if now != self.now || self.frame == 0 {
            let last = self.frame;
            self.things.retain(|_, t| t.seen >= last);
            self.frame += 1;
            self.settled = std::mem::take(&mut self.settle_next);
        }
        (self.now, self.moves) = (now, moves);
    }

    /// Everything under way is `by` seconds further on.
    pub fn hasten(&mut self, by: f64) {
        for t in self.things.values_mut() {
            (t.born, t.since, t.turned, t.nudged) = (t.born - by, t.since - by, t.turned - by, t.nudged - by);
        }
        self.until -= by;
    }

    /// What appears in the next frame lies there already: a hand found on disk.
    pub fn settle(&mut self) {
        self.settle_next = true;
    }

    pub fn moving(&self) -> bool {
        self.moves && self.now < self.until
    }

    /// Something a screen moves itself goes on until `until`.
    pub fn busy_until(&mut self, until: f64) {
        self.until = self.until.max(until);
    }

    /// Will the thing named `id` be seen to arrive, if it is drawn now?
    pub fn appears(&self, id: Id) -> bool {
        self.moves && !self.settled && !self.things.contains_key(&id)
    }

    fn thing(&mut self, id: Id, at: Pos2, hidden: bool) -> &mut Thing {
        let born = if self.settled || !self.moves { f64::NEG_INFINITY } else { self.now };
        let frame = self.frame;
        let thing = self.things.entry(id).or_insert(Thing { seen: frame, born, from: at, to: at, since: f64::NEG_INFINITY, hidden, turned: f64::NEG_INFINITY, nudged: f64::NEG_INFINITY });
        thing.seen = frame;
        thing
    }

    /// How far along a move of `long` seconds is that began at `since`.
    fn part(&mut self, since: f64, long: f64) -> Option<f32> {
        if !self.moves || self.now >= since + long {
            return None;
        }
        self.until = self.until.max(since + long);
        Some(((self.now - since).max(0.0) / long) as f32)
    }

    /// Where the thing is on its way to `to`, taking `long` seconds after
    /// `to` changes, along `curve`.
    pub fn glide(&mut self, id: Id, to: Pos2, long: f64, curve: [f32; 4]) -> Pos2 {
        let (now, moves) = (self.now, self.moves);
        let where_at = |t: &Thing| {
            if !moves {
                return t.to;
            }
            let p = bezier(curve, ((now - t.since) / long).clamp(0.0, 1.0) as f32);
            t.from + (t.to - t.from) * p
        };
        let thing = self.thing(id, to, false);
        if thing.to != to {
            (thing.from, thing.to, thing.since) = (where_at(thing), to, now);
        }
        let at = where_at(thing);
        let since = thing.since;
        let _ = self.part(since, long);
        at
    }

    /// A pile or a card sliding to its new place (`transition: left, top`).
    pub fn slide(&mut self, id: Id, to: Pos2, long: f64) -> Pos2 {
        self.glide(id, to, long, EASE)
    }

    /// A card's way out of the shoe: how it is moved (in units, about `centre`,
    /// where it lies), turned, grown and faded in. `shoe`: the shoe's mouth.
    pub fn deal(&mut self, id: Id, centre: Pos2, shoe: Pos2) -> Xf {
        self.deal_after(id, centre, shoe, 0.0)
    }

    /// The same, waiting `after` seconds in the shoe first.
    pub fn deal_after(&mut self, id: Id, centre: Pos2, shoe: Pos2, after: f64) -> Xf {
        let born = self.thing(id, centre, false).born + after;
        let Some(t) = self.part(born, SLIDE) else { return Xf::about(centre) };
        let p = if kit::smooth::lively() { thrown(t) } else { bezier(SOFT, t) };
        let away = shoe - centre;
        Xf { shift: away * (1.0 - p), angle: (-28.0_f32).to_radians() * (1.0 - p), scale: vec2(1.0, 1.0) * (0.45 + 0.55 * p), alpha: (t / 0.1).min(1.0), ..Xf::about(centre) }
    }

    /// Is the thing named `id` lying with its back up?
    pub fn hides(&self, id: Id) -> bool {
        self.things.get(&id).is_some_and(|t| t.hidden)
    }

    /// The hidden card's turn: how narrow it is, 1 when done. `hidden`: its
    /// back is up now.
    pub fn flip(&mut self, id: Id, centre: Pos2, hidden: bool) -> f32 {
        let (now, moves) = (self.now, self.moves);
        let thing = self.thing(id, centre, hidden);
        if thing.hidden && !hidden && moves {
            thing.turned = now;
        }
        thing.hidden = hidden;
        let turned = thing.turned;
        match self.part(turned, FLIP) {
            Some(t) => ((1.0 - bezier(SOFT, t)) * std::f32::consts::FRAC_PI_2).cos().max(0.0),
            None => 1.0,
        }
    }

    /// Words that pop up: their size and how much they show.
    pub fn pop(&mut self, id: Id) -> (f32, f32) {
        let born = self.thing(id, Pos2::ZERO, false).born;
        let Some(t) = self.part(born, POP) else { return (1.0, 1.0) };
        let p = bezier(SOFT, t);
        if p < 0.7 {
            (0.8 + 0.26 * p / 0.7, p / 0.7)
        } else {
            (1.06 - 0.06 * ((p - 0.7) / 0.3).min(1.0), 1.0)
        }
    }

    /// Shake it.
    pub fn nudge(&mut self, id: Id) {
        let now = self.now;
        self.thing(id, Pos2::ZERO, false).nudged = now;
        let _ = self.part(now, NUDGE);
    }

    /// How far a shaken thing is to the side, in units. The thing is named
    /// whether it is drawn or not.
    pub fn shake(&mut self, id: Id) -> f32 {
        let since = self.thing(id, Pos2::ZERO, false).nudged;
        let Some(t) = self.part(since, NUDGE) else { return 0.0 };
        let steps = [0.0, -5.0, 5.0, -3.0, 0.0];
        let at = bezier(SOFT, t) * 4.0;
        let i = (at as usize).min(3);
        steps[i] + (steps[i + 1] - steps[i]) * (at - i as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_thing_comes_out_of_the_shoe_and_arrives() {
        let mut motion = Motion::default();
        let (card, at, shoe) = (key("card", 1), pos2(100.0, 200.0), pos2(400.0, 50.0));
        motion.begin(10.0, true);
        let start = motion.deal(card, at, shoe);
        assert_eq!((start.alpha, start.point(at)), (0.0, shoe));
        motion.begin(10.2, true);
        assert!(motion.deal(card, at, shoe).alpha == 1.0 && motion.moving());
        motion.begin(10.5, true);
        assert_eq!(motion.deal(card, at, shoe), Xf::about(at));
        assert!(!motion.moving());
        // Moved: it slides there.
        motion.begin(10.6, true);
        assert_eq!(motion.slide(card, at + vec2(50.0, 0.0), 0.28), at);
        motion.begin(11.0, true);
        assert_eq!(motion.slide(card, at + vec2(50.0, 0.0), 0.28), at + vec2(50.0, 0.0));
        // Without movement, and found on disk: it lies there.
        motion.begin(12.0, false);
        assert_eq!(motion.deal(key("card", 2), at, shoe), Xf::about(at));
        motion.settle();
        motion.begin(13.0, true);
        assert_eq!(motion.deal(key("card", 3), at, shoe), Xf::about(at));
    }

    #[test]
    fn a_slow_turn_goes_edge_on_and_comes_back_flat() {
        let lift = Slow { since: 1.0, long: 1.55, big: 1.24, down: false };
        assert_eq!(lift.pose(1.0), Held { up: 0.0, scale: 1.0, tilt: 0.0 });
        let top = lift.pose(3.0);
        assert!((top.tilt.to_degrees() + 90.0).abs() < 0.01 && (top.scale - 1.24).abs() < 0.001 && top.up == 8.0);
        let lay = Slow { down: true, long: 0.3, ..lift };
        assert!((lay.pose(1.0).tilt.to_degrees() - 90.0).abs() < 0.01);
        let flat = lay.pose(2.0);
        assert!(flat.up == 0.0 && (flat.scale - 1.0).abs() < 0.001 && flat.tilt.abs() < 0.001);
    }

    #[test]
    fn the_hidden_card_flips_once_it_is_shown() {
        let mut motion = Motion::default();
        let card = key("card", 1);
        motion.begin(1.0, true);
        assert_eq!(motion.flip(card, Pos2::ZERO, true), 1.0);
        motion.begin(2.0, true);
        assert!(motion.flip(card, Pos2::ZERO, false) < 0.01);
        motion.begin(2.3, true);
        assert_eq!(motion.flip(card, Pos2::ZERO, false), 1.0);
    }
}

//! Chips in the air (`chipFly` and `land` in the drawing). A screen says that
//! an amount goes from here to there, when, and onto which pile; it asks how
//! much of a pile lies there now, and whether anything is moving.
//!
//! A screen counts an amount on its pile as soon as it is decided: what is
//! still in the air is taken off, so a pile shows only what has landed. Places
//! are names (`Spot`), so that a window may change size in mid flight. Time is
//! egui's (`input.time`). Everything here follows from the time alone.

use crate::services::card_sounds::{self, Cue};
use banada_ui as kit;
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Shape, Stroke};

use super::{
    chips,
    draw::{self, bezier, Xf, EASE_IN, EASE_OUT, SOFT},
    places::{Place, Places, Spot, Width},
};

/// How long a flight takes when not said otherwise, in milliseconds.
pub(in crate::shell::games) const FLY: f32 = 430.0;
/// A landing: the pile's squash and the ring over the ice.
const SQUASH: f64 = 0.3;
/// A bet put back lies this long before Space can deal it.
const SEEN: f64 = 0.12;
const BURST: f64 = 0.46;
/// How high a flight's middle lies over the higher of its ends.
const ARC: f32 = 46.0;
/// The share of a flight spent winding up, and how far back it goes (units).
const WIND: f32 = 0.16;
const PULL: f32 = 9.0;
/// Out of the hand there is no way to fly, only a moment to settle (ms).
const PUT_DOWN: f32 = 130.0;

/// A pile on the table: it stays itself while it moves about.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::shell::games) enum Pile {
    /// The bet in a place's ring.
    Bet(Place),
    /// At poker: chips in your ring that are not bet yet.
    Laid,
    /// A side bet: 0 Pairs, 1 21+3, 2 Bounty.
    Side(Place, u8),
    /// The bet of a hand, left to right.
    Hand(u8),
    /// A friend's bet.
    Seat(u8),
    /// Poker's pot.
    Pot,
    /// Poker's winnings, which go onto your own stack.
    Mine,
}

/// What a landing does to its pile, and the colour of the ring.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Knock {
    None,
    /// In the colour of the top chip of what flew.
    Chip,
    /// Winnings.
    Mint,
    /// The pile gives, with no ring: one chip of a count.
    Soft,
}

/// One flight. Start from `Flight::new`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Flight {
    pub amount: u64,
    /// What it says instead, where the whole chips of `amount` can't: a pile
    /// with a half chip in it.
    pub says: Option<banada_core::shells::Shells>,
    pub from: Spot,
    pub to: Spot,
    /// The chips' widths as they leave and as they arrive.
    pub from_width: Width,
    pub to_width: Width,
    /// The pile the amount is counted on, out of which it is held until here.
    pub onto: Option<Pile>,
    pub knock: Knock,
    /// When it leaves (egui's time).
    pub start: f64,
    /// Milliseconds.
    pub long: f32,
    /// The way it takes, instead of the arc.
    pub via: Option<Spot>,
    /// No number on the chips that fly.
    pub plain: bool,
    /// A count's chip: its note is the sound it makes.
    pub quiet: bool,
}

impl Flight {
    pub fn new(amount: u64, from: Spot, to: Spot, start: f64) -> Flight {
        Flight { amount, says: None, from, to, from_width: Width::BET, to_width: Width::BET, onto: None, knock: Knock::None, start, long: FLY, via: None, plain: false, quiet: false }
    }
    pub fn widths(mut self, from: Width, to: Width) -> Flight {
        (self.from_width, self.to_width) = (from, to);
        self
    }
    /// Counted on `pile`, which takes the knock when it lands.
    pub fn onto(mut self, pile: Pile) -> Flight {
        (self.onto, self.knock) = (Some(pile), Knock::Chip);
        self
    }
    pub fn knock(mut self, knock: Knock) -> Flight {
        self.knock = knock;
        self
    }
    pub fn quiet(mut self) -> Flight {
        self.quiet = true;
        self
    }
    pub fn ms(mut self, long: f32) -> Flight {
        self.long = long;
        self
    }
    pub fn via(mut self, spot: Spot) -> Flight {
        self.via = Some(spot);
        self
    }
    pub fn plain(mut self) -> Flight {
        self.plain = true;
        self
    }
    pub fn lands(&self) -> f64 {
        self.start + f64::from(self.long) / 1000.0
    }
}

/// A knock on a pile: by a flight, or said on its own.
#[derive(Clone, Copy)]
struct Hit {
    pile: Pile,
    at: Spot,
    width: Width,
    color: Color32,
    time: f64,
}

#[derive(Default)]
pub(in crate::shell::games) struct Flights {
    flying: Vec<Flight>,
    knocks: Vec<Hit>,
    /// What the rack's chips are worth, the least first.
    pub values: Vec<u64>,
    /// The player's chip set.
    pub set: Option<banada_ui::chip_sets::ChipSet>,
    /// Off: everything is where it goes at once.
    pub moves: bool,
    /// Above 1: chips swept to him go this many times slower.
    pub rake: f32,
}

impl Flights {
    /// Send it. Returns when it lands: at once when nothing moves.
    pub fn fly(&mut self, mut flight: Flight) -> f64 {
        if matches!(flight.from, Spot::Held(..)) {
            flight.long = flight.long.min(PUT_DOWN);
        }
        if self.rake > 1.0 && matches!(flight.to, Spot::Walrus | Spot::Pay) {
            flight.long *= self.rake;
        }
        if !self.moves {
            return flight.start;
        }
        // Heard as it lands.
        let cue = match (flight.knock, flight.to) {
            (Knock::Mint, _) => Cue::Win,
            (_, Spot::Purse) => Cue::Win,
            (_, Spot::Stack(..)) => Cue::Land,
            (_, Spot::Walrus | Spot::RackMiddle | Spot::Pay) => Cue::Sweep,
            _ => Cue::Bet,
        };
        if !flight.quiet {
            card_sounds::play(cue, flight.lands());
        }
        self.flying.push(flight);
        flight.lands()
    }

    /// A count is cut short: its chips still on the way are there now.
    pub fn hurry(&mut self, now: f64) {
        for f in self.flying.iter_mut().filter(|f| f.quiet && now < f.lands()) {
            f.start = now - f64::from(f.long) / 1000.0 - 1e-6;
        }
    }

    /// A press: whatever is still in the air lands within `within` seconds,
    /// flying on from where it is.
    pub fn compress(&mut self, now: f64, within: f64) {
        for f in self.flying.iter_mut().filter(|f| f.lands() > now + within) {
            let p = ((now - f.start) / (f.lands() - f.start)).max(0.0);
            let long = within / (1.0 - p);
            (f.start, f.long) = (now - p * long, (long * 1000.0) as f32);
        }
    }

    /// Everything under way, or still to leave, is `by` seconds further on.
    pub fn hasten(&mut self, by: f64) {
        self.flying.iter_mut().for_each(|f| f.start -= by);
        self.knocks.iter_mut().for_each(|k| k.time -= by);
    }

    /// Is a bet still on its way to its ring or arc, or only just there?
    pub fn betting(&self, now: f64) -> bool {
        self.flying.iter().any(|f| matches!(f.onto, Some(Pile::Bet(_) | Pile::Side(..))) && now < f.lands() + SEEN)
    }

    /// Knock a pile that lies at `at` (a side bet won).
    pub fn knock(&mut self, pile: Pile, at: Spot, width: Width, color: Color32, time: f64) {
        if self.moves {
            self.knocks.push(Hit { pile, at, width, color, time });
        }
    }

    /// What the flying piles are and say.
    #[cfg(test)]
    pub fn said(&self) -> Vec<(u64, Option<banada_core::shells::Shells>)> {
        self.flying.iter().map(|f| (f.amount, f.says)).collect()
    }

    /// How much of what is on `pile` hasn't landed yet.
    pub fn in_air(&self, pile: Pile, now: f64) -> u64 {
        self.flying.iter().filter(|f| f.onto == Some(pile) && now < f.lands()).fold(0, |a, f| a.saturating_add(f.amount))
    }

    /// How much of the pile's `total` lies there now.
    pub fn lying(&self, pile: Pile, total: u64, now: f64) -> u64 {
        total.saturating_sub(self.in_air(pile, now))
    }

    /// Chips still on their way to `pile` no longer count on it: they were
    /// taken back. They fly on, and nothing is knocked.
    pub fn take_back(&mut self, pile: Pile, now: f64) {
        for f in self.flying.iter_mut().filter(|f| f.onto == Some(pile) && now < f.lands()) {
            (f.onto, f.knock) = (None, Knock::None);
        }
    }

    /// When chips last came down on your stack, if a moment ago.
    pub fn came_home(&self, now: f64) -> Option<f64> {
        self.flying.iter().filter(|f| matches!(f.to, Spot::Stack(..))).map(Flight::lands).filter(|&t| now >= t && now < t + SQUASH).reduce(f64::max)
    }

    /// The table is cleared: nothing is in the air.
    pub fn clear(&mut self) {
        self.flying.clear();
        self.knocks.clear();
    }

    /// Is anything in the air, or still settling?
    pub fn moving(&self, now: f64) -> bool {
        self.flying.iter().any(|f| now < f.lands() + if f.knock == Knock::None { 0.0 } else { BURST })
            || self.knocks.iter().any(|k| now < k.time + BURST)
    }

    fn color(&self, amount: u64) -> Color32 {
        chips::color(chips::stack(amount, &self.values).last().copied().unwrap_or(0))
    }

    fn hits(&self) -> impl Iterator<Item = Hit> + '_ {
        let landed = self.flying.iter().filter_map(|f| {
            let color = match f.knock {
                Knock::None => return None,
                Knock::Chip => self.color(f.amount),
                Knock::Mint => draw::ink::MINT,
                Knock::Soft => Color32::TRANSPARENT,
            };
            Some(Hit { pile: f.onto?, at: f.to, width: f.to_width, color, time: f.lands() })
        });
        landed.chain(self.knocks.iter().copied())
    }

    /// How the pile takes the knock it got last: how wide and high it is, and
    /// how far down (units).
    pub fn squash(&self, pile: Pile, now: f64) -> (f32, f32, f32) {
        let last = self.hits().filter(|h| h.pile == pile && now >= h.time && now < h.time + SQUASH).map(|h| h.time).fold(f64::NEG_INFINITY, f64::max);
        if last == f64::NEG_INFINITY {
            return (1.0, 1.0, 0.0);
        }
        let p = bezier(SOFT, ((now - last) / SQUASH) as f32);
        let (a, b) = ((1.1, 0.86, 5.0), (0.96, 1.08, -5.0));
        let (from, to, t) = if p < 0.5 { (a, b, p * 2.0) } else { (b, (1.0, 1.0, 0.0), p * 2.0 - 1.0) };
        (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t, from.2 + (to.2 - from.2) * t)
    }

    /// Where a flight's chips are at `now`: their spot (units) and size, as a
    /// share of the size they arrive at. `None`: not in the air.
    pub fn whereabouts(places: &Places, f: &Flight, now: f64) -> Option<(Pos2, f32)> {
        if now < f.start || now >= f.lands() {
            return None;
        }
        let p = ((now - f.start) / (f.lands() - f.start)) as f32;
        let (from, to) = (places.spot_at(f.from), places.spot_at(f.to));
        let small = places.width(f.from_width) / places.width(f.to_width);
        let way = f.via.map(|spot| places.spot_at(spot));
        let top = way.unwrap_or(pos2((from.x + to.x) / 2.0, from.y.min(to.y) - ARC));
        let high = (small + 1.0) / 2.0 * 1.12;
        // Out of the hand it only settles: no wind-up and no arc.
        if matches!(f.from, Spot::Held(..)) {
            // Chips put down settle quickly.
            let t = bezier(EASE_OUT, p);
            return Some((from.lerp(to, t), small + (1.0 - small) * t));
        }
        // It draws back a little before it goes.
        let wind = if kit::smooth::lively() { WIND } else { 0.0 };
        if p < wind {
            let back = (std::f32::consts::PI * p / wind).sin();
            return Some((from - (way.unwrap_or(to) - from).normalized() * PULL * back, small * (1.0 - 0.08 * back)));
        }
        Some(if p < 0.45 {
            let t = bezier(EASE_OUT, (p - wind) / (0.45 - wind));
            (from.lerp(top, t), small + (high - small) * t)
        } else {
            let t = bezier(EASE_IN, (p - 0.45) / 0.55);
            (top.lerp(to, t), high + (1.0 - high) * t)
        })
    }

    /// Where the chips in the air are, in points, and how far across.
    pub(super) fn airborne(&self, places: &Places, now: f64) -> Vec<(Pos2, f32)> {
        self.flying.iter().filter_map(|f| Flights::whereabouts(places, f, now).map(|(at, size)| (places.at(at), places.len(places.width(f.to_width) * size)))).collect()
    }

    /// The rings on the ice and the chips in the air, over everything else.
    /// `say`: an amount in words. What is over and done is forgotten.
    pub fn paint(&mut self, painter: &Painter, places: &Places, now: f64, say: &dyn Fn(u64) -> String) {
        self.flying.retain(|f| now < f.lands() + BURST);
        self.knocks.retain(|k| now < k.time + BURST);
        for hit in self.hits().filter(|h| now >= h.time && now < h.time + BURST) {
            let p = bezier(EASE_OUT, ((now - hit.time) / BURST) as f32);
            let (w, scale) = (places.width(hit.width), 0.95 + 0.8 * p);
            let centre = places.at(places.spot_at(hit.at) + vec2(0.0, 0.06 * w));
            let points = draw::ellipse(centre, places.len((w / 2.0 - 1.0) * scale), places.len((0.36 * w - 1.0) * scale));
            let color = hit.color.gamma_multiply(0.8 * (1.0 - p));
            painter.add(Shape::closed_line(points, Stroke::new(places.len(2.0 * scale), color)));
        }
        for f in &self.flying {
            let Some((spot, size)) = Flights::whereabouts(places, f, now) else { continue };
            let d = places.width(f.to_width);
            let mut pile = chips::stack(f.amount, &self.values);
            pile.drain(..pile.len().saturating_sub(3));
            let at = places.at(spot);
            let shapes = chips::pile(painter, self.set, at, places.len(d), places.small, &pile, &if f.plain { String::new() } else { f.says.map_or_else(|| say(f.amount), |s| s.short()) });
            let about = at + vec2(0.0, places.len(0.03 * d));
            draw::paint(painter, shapes, Xf { scale: vec2(size, size), ..Xf::about(about) });
        }
    }
}

#[cfg(test)]
#[path = "flights_tests.rs"]
mod tests;

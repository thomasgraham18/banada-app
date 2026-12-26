//! The end of a round: the cards turn over, slide together and go to the
//! discard pile beside Mr. Walrus, on his other side from the card box.
//!
//! The scene remembers the cards it drew in the last frame, so a screen only
//! says when they leave (`Scene::sweep`) and stops drawing them. What is swept
//! is a picture: the round is settled and saved long before.

use banada_core::blackjack::Card;
use banada_ui::decks::Look;
use eframe::egui::{pos2, vec2, Painter, Pos2, Rect, Stroke, StrokeKind};

use super::{
    cards::{self, Cover},
    draw::{self, bezier, rgb, Xf, EASE_IN_OUT, EASE_OUT},
    places::Places,
};
use crate::services::card_sounds::{self, Cue};

/// How long a card takes from its place to the pile, in seconds.
const LONG: f64 = 0.48;
/// Each card starts this much after the one before, but never more than the
/// second figure after the first.
const STAGGER: (f64, f64) = (0.014, 0.07);
/// Shares of the way: turned edge on, then gathered with the others.
const TURNED: f32 = 0.18;
const GATHERED: f32 = 0.55;

/// A card as it was last drawn, where it lay (units).
#[derive(Clone, Copy)]
pub(super) struct Laid {
    pub rest: Rect,
    pub face: Option<Card>,
    pub cover: Cover,
}

#[derive(Default)]
pub(super) struct Sweep {
    cards: Vec<Laid>,
    start: f64,
    /// The whole of it, the last card's wait included.
    long: f64,
}

impl Sweep {
    pub fn new(cards: Vec<Laid>, now: f64) -> Sweep {
        card_sounds::play(Cue::Turn, now);
        let long = LONG + Sweep::wait(cards.len().saturating_sub(1));
        card_sounds::play(Cue::Deal, now + long - 0.08);
        Sweep { cards, start: now, long }
    }

    fn wait(i: usize) -> f64 {
        (i as f64 * STAGGER.0).min(STAGGER.1)
    }

    /// How many cards are still on their way.
    pub fn flying(&self, now: f64) -> usize {
        if now < self.start + self.long { self.cards.len() } else { 0 }
    }

    pub fn moving(&self, now: f64) -> bool {
        self.flying(now) > 0
    }

    /// It is `by` seconds further on.
    pub fn hasten(&mut self, by: f64) {
        self.start -= by;
    }

    /// What is left of it takes `within` seconds at most, from where it is.
    pub fn compress(&mut self, now: f64, within: f64) {
        if self.long > 0.0 && self.start + self.long > now + within {
            let p = ((now - self.start) / self.long).clamp(0.0, 0.99);
            self.long = within / (1.0 - p);
            self.start = now - p * self.long;
        }
    }

    pub fn paint(&self, painter: &Painter, places: &Places, look: &Look, now: f64) {
        if !self.moving(now) || self.cards.is_empty() {
            return;
        }
        // (Compressed or not, every card keeps its share of the time.)
        let whole = LONG + Sweep::wait(self.cards.len() - 1);
        let since = (now - self.start) / self.long * whole;
        let n = self.cards.len() as f32;
        let middle = self.cards.iter().fold(vec2(0.0, 0.0), |a, c| a + c.rest.center().to_vec2()) / n;
        let pile = spot(places);
        for (i, card) in self.cards.iter().enumerate() {
            let t = ((since - Sweep::wait(i)) / LONG).clamp(0.0, 1.0) as f32;
            let home = card.rest.center();
            let lean = (((i * 29) % 11) as f32 - 5.0).to_radians();
            let lifted = home - vec2(0.0, 5.0);
            let gathered = middle.to_pos2();
            let end = pile.center() + vec2((i % 3) as f32 - 1.0, 0.0);
            // Where its middle is, how wide its turn shows it, its lean and size.
            let (at, narrow, angle, size) = if t < TURNED {
                let p = t / TURNED;
                let narrow = if card.face.is_some() { 1.0 - 0.96 * p * p } else { 1.0 };
                (home.lerp(lifted, p), narrow, 0.0, 1.0)
            } else if t < GATHERED {
                let p = bezier(EASE_OUT, (t - TURNED) / (GATHERED - TURNED));
                let narrow = if card.face.is_some() { 0.04 + 0.96 * p } else { 1.0 };
                (lifted.lerp(gathered, p), narrow, lean * p, 1.0)
            } else {
                let p = bezier(EASE_IN_OUT, (t - GATHERED) / (1.0 - GATHERED));
                let small = pile.width() / card.rest.width().max(1.0);
                (gathered.lerp(end, p), 1.0, lean * (1.0 - 0.7 * p), 1.0 + (small - 1.0) * p)
            };
            let face = card.face.filter(|_| t < TURNED);
            let rect = places.area(card.rest);
            let xf = Xf { shift: (at - home) * places.s, angle, scale: vec2(size * narrow, size), ..Xf::about(rect.center()) };
            let cover = if t < TURNED { card.cover } else { Cover::No };
            if !cards::themed(painter, rect, xf, look, face, cover) {
                draw::paint(painter, cards::shapes(painter, rect, places.s, face, cover, look.camo), xf);
            }
        }
    }
}

/// The top card of the discard pile, when it is empty (units).
pub(super) fn spot(places: &Places) -> Rect {
    let w = places.dealer_card(2, 0).width() * 0.82;
    // On the narrow, high friends' table the rules stand on the left.
    let out = if places.crowd && places.narrow() && places.tall() { places.pick(230.0, 145.0) } else { places.pick(292.0, 205.0) };
    let centre = places.cx - out;
    Rect::from_min_size(pos2(centre - w / 2.0, places.yb + places.pick(18.0, 9.5)), vec2(w, w * 1.4))
}

/// All the tray and a full pile in it can cover (units).
#[cfg(test)]
pub(super) fn covered(places: &Places) -> Rect {
    let tray = spot(places);
    Rect::from_min_max(tray.min - vec2(0.0, 8.0), tray.max).expand(0.8)
}

/// The tray, and `count` cards lying in it.
pub(super) fn pile(painter: &Painter, places: &Places, look: &Look, count: usize) {
    let tray = spot(places);
    painter.rect_stroke(places.area(tray), places.len(8.0), Stroke::new(places.len(1.5), rgb(0x4b567f)), StrokeKind::Inside);
    for i in 0..count.div_ceil(4).min(9) {
        let off = vec2(((i % 3) as f32 - 1.0) * 0.7, -(i as f32));
        let rect = places.area(tray.translate(off));
        let lean = (((i * 37) % 7) as f32 - 3.0).to_radians() * 0.9;
        let xf = Xf { angle: lean, ..Xf::about(Pos2::new(rect.center().x, rect.center().y)) };
        if !cards::themed(painter, rect, xf, look, None, Cover::No) {
            draw::paint(painter, cards::shapes(painter, rect, places.s, None, Cover::No, look.camo), xf);
        }
    }
}

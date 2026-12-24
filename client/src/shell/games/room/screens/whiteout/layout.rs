//! Where everything on the Whiteout page stands: the approved drawing's
//! `draw()` number for number, on the card table's own measures
//! (`full_table::Places`), in the drawing's units.

use eframe::egui::{pos2, vec2, Pos2, Rect};

use crate::shell::games::full_table::Places;

/// The doorway is a little flatter than round.
pub const SQUASH: f32 = 0.81;

/// Where each of the others sits, going round from your left, as the drawing
/// seats them. `None`: in the doorway.
pub fn order(others: usize) -> &'static [Option<usize>] {
    match others {
        0 => &[],
        1 => &[None],
        2 => &[Some(0), Some(3)],
        3 => &[Some(0), None, Some(3)],
        4 => &[Some(0), Some(1), Some(2), Some(3)],
        _ => &[Some(0), Some(1), None, Some(2), Some(3)],
    }
}

/// One of the others.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    /// In the doorway behind the table.
    pub mid: bool,
    pub left: bool,
    /// Where the buddy's feet are, and how wide the drawing's box of it is.
    pub foot: Pos2,
    pub size: f32,
    /// The middle of its fan of face-down cards.
    pub cards: Pos2,
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub places: Places,
}

impl Layout {
    pub fn new(rect: Rect) -> Layout {
        Layout { places: Places::new(rect) }
    }

    /// `big` on the big table, `little` on the small one.
    pub fn p<T>(&self, big: T, little: T) -> T {
        self.places.pick(big, little)
    }

    /// The top of the buttons under the table.
    pub fn act(&self) -> f32 {
        self.p(812.0, 503.0) + self.places.e
    }

    /// The top of the doorway.
    pub fn arch_top(&self) -> f32 {
        self.places.yb - self.places.arch_h
    }

    /// The height the doorway's arch springs from.
    pub fn spring(&self) -> f32 {
        self.arch_top() + self.places.arch * 0.8
    }

    /// The outer radius of the storm's ten stones.
    pub fn stones(&self) -> f32 {
        self.places.arch + self.p(24.0, 15.0)
    }

    pub fn seat(&self, slot: Option<usize>) -> Seat {
        let places = &self.places;
        match slot {
            None => Seat { mid: true, left: false, foot: pos2(places.cx, places.yb + self.p(8.0, 5.0)), size: self.p(150.0, 92.0), cards: pos2(places.cx, places.yb + self.p(20.0, 10.0)) },
            Some(i) => {
                let (foot, mut cards) = rim_seat(places, i);
                // (Igloo 21 lowers its upper seats' cards a little; this drawing doesn't.)
                if i == 1 || i == 2 {
                    cards.y -= self.p(6.0, 0.0);
                }
                Seat { mid: false, left: i < 2, foot, size: self.p(118.0, 76.0), cards }
            }
        }
    }

    /// Your own buddy's feet and box, at the front left.
    pub fn me(&self) -> (Pos2, f32) {
        (pos2(self.places.cx - self.p(330.0, 250.0), self.act() + self.p(74.0, 60.0)), self.p(112.0, 74.0))
    }

    /// How wide the pile and the top card are.
    pub fn middle_wide(&self) -> f32 {
        self.p(112.0, 74.0)
    }

    /// A card `w` wide with its middle at `at`.
    pub fn card(at: Pos2, w: f32) -> Rect {
        Rect::from_center_size(at, vec2(w, w * 1.5))
    }

    /// The middle of the draw pile and of the top card. Over: a little down,
    /// clear of how it ended.
    pub fn pile_and_top(&self, over: bool) -> (Pos2, Pos2) {
        let y = self.p(424.0, 252.0) + self.places.e + if over { self.p(16.0, 20.0) } else { 0.0 };
        let x = self.p(78.0, 52.0);
        (pos2(self.places.cx - x, y), pos2(self.places.cx + x, y))
    }

    /// Card `i` of your `n`, lying (not raised): they overlap as much as they
    /// must to fit.
    pub fn hand(&self, n: usize, i: usize) -> Rect {
        let (cw, room): (f32, f32) = (self.p(108.0, 72.0), self.p(800.0, 540.0));
        let step = (cw + self.p(9.0, 6.0)).min((room - cw) / n.saturating_sub(1).max(1) as f32);
        let x0 = self.places.cx - (cw + step * n.saturating_sub(1) as f32) / 2.0;
        Rect::from_min_size(pos2(x0 + step * i as f32, self.p(600.0, 366.0) + self.places.e), vec2(cw, cw * 1.5))
    }

    /// How far a card that may be played, and the picked one, stand up.
    pub fn raise(&self) -> (f32, f32) {
        (self.p(8.0, 5.0), self.p(26.0, 17.0))
    }
}

/// A seat round the rim of this table: where a friend's buddy stands, and the
/// middle of their cards.
fn rim_seat(places: &Places, i: usize) -> (Pos2, Pos2) {
    let (side, deg) = [(-1.0_f32, 44.0_f32), (-1.0, 13.0), (1.0, 13.0), (1.0, 44.0)][i.min(3)];
    let a = deg.to_radians();
    let at = |k: f32| pos2(places.cx + side * k * places.rx * a.cos(), places.cy + k * places.ry * a.sin());
    let mut buddy = at(1.0 + places.pick(92.0, 58.0) / places.rx);
    buddy.y += places.pick(26.0, 16.0);
    let mut cards = at(places.pick(0.76, 0.77));
    if deg < 20.0 {
        cards.y += places.pick(6.0, 0.0);
    }
    (buddy, cards)
}

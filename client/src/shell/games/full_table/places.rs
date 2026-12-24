//! Where everything on the full table stands: the drawing's `layout()`, number
//! for number. All of it is in the drawing's units, `s` points each, from the
//! top left of the table's room; `at`, `area` and `len` turn units into points.
//!
//! Things that move are told where to by name (`Spot`), not by point, so that
//! a window that changes size in mid flight takes them along.

use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

use crate::shell::games::tabletop::{LEAST_LABEL, LEAST_WORDS};

/// Friends' seats round the table: side of the middle, and degrees round the
/// curve. Left to right.
const SEATS: [(f32, f32); 4] = [(-1.0, 44.0), (-1.0, 13.0), (1.0, 13.0), (1.0, 44.0)];
/// The squash of the bet ring and the tabs.
pub(in crate::shell::games) const FLAT: f32 = 0.78;

/// A place you can bet on alone. The first hand is always the middle one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::shell::games) enum Place {
    Left,
    Middle,
    Right,
}

impl Place {
    pub const ALL: [Place; 3] = [Place::Left, Place::Middle, Place::Right];

    /// -1, 0 or 1: left to right.
    fn side(self) -> f32 {
        match self {
            Place::Left => -1.0,
            Place::Middle => 0.0,
            Place::Right => 1.0,
        }
    }
}

/// A named place something can lie on or fly from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Spot {
    /// The shells at the top right (`Places::purse`).
    Purse,
    /// A chip of the rack.
    Rack(u8),
    /// Where the hand let go of chips it dragged, in units.
    Held(i32, i32),
    /// Where chips taken back go: the middle of the rack.
    RackMiddle,
    /// The ×2 button.
    Double,
    /// The Max button.
    Max,
    /// The bet ring of a place.
    Bet(Place),
    /// A side bet's tab: 0 Pairs, 1 21+3, 2 Bounty.
    Tab(Place, u8),
    /// The bet of hand `hand` of `of` hands on the pile line.
    Hand { hand: u8, of: u8 },
    /// The drawn row of side chips right of one hand alone.
    SideRight { slot: u8 },
    /// The small row under a place's piles: its hands are `from..from + hands`
    /// of `of`, and this is chip `slot` of `count`.
    SideUnder { from: u8, hands: u8, of: u8, slot: u8, count: u8 },
    /// Where Mr. Walrus takes lost chips.
    Walrus,
    /// Where he pays from.
    Pay,
    /// Your own buddy.
    Me,
    /// A friend's buddy, 0 to 3, left to right.
    Buddy(u8),
    /// A friend's bet.
    Seat(u8),
}

/// A width in units: on the big table and on the small one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Width {
    pub big: f32,
    pub small: f32,
}

impl Width {
    pub const fn new(big: f32, small: f32) -> Width {
        Width { big, small }
    }
    /// A bet's pile (`D()`).
    pub const BET: Width = Width::new(92.0, 62.0);
    /// A side bet's pile (`d()`).
    pub const SIDE: Width = Width::new(56.0, 40.0);
    /// A side bet in the small row under a place (more than one hand on).
    pub const UNDER: Width = Width::new(36.0, 26.0);
    /// A chip of the rack.
    pub const RACK: Width = Width::new(98.0, 66.0);
    /// A chip as it arrives back at the rack.
    pub const BACK: Width = Width::new(62.0, 44.0);
    /// A friend's bet.
    pub const SEAT: Width = Width::new(46.0, 31.0);
    /// The same on both tables.
    pub const fn both(w: f32) -> Width {
        Width::new(w, w)
    }
    pub fn times(self, k: f32) -> Width {
        Width::new(self.big * k, self.small * k)
    }
    /// A bet's pile when there are `of` hands.
    pub fn hand(of: usize) -> Width {
        Width::BET.times(match of {
            0 | 1 => 1.0,
            2 => 0.8,
            3 => 0.7,
            _ => 0.58,
        })
    }
}

/// The moves of a hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Move {
    Double,
    Hit,
    Stand,
    Split,
    Surrender,
}

impl Move {
    pub fn big(self) -> bool {
        matches!(self, Move::Hit | Move::Stand)
    }
}

/// The drawing's pictures of the buddies are boxes `b` wide with air in them:
/// `paint_buddy` of this size, on this foot, stands as large as they do.
fn buddy(at: Pos2, b: f32) -> (Pos2, f32) {
    (at + vec2(0.0, 0.05 * b), 0.76 * b)
}

/// The table's measures in one room.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Places {
    /// The table's room, in points.
    pub rect: Rect,
    /// Points a unit.
    pub s: f32,
    pub small: bool,
    /// The room in units.
    pub vw: f32,
    pub vh: f32,
    pub cx: f32,
    /// How far down a high room moves everything.
    pub e: f32,
    /// The table's far edge, its half width, the curve's middle and depth.
    pub yb: f32,
    pub rx: f32,
    pub cy: f32,
    pub ry: f32,
    /// The rim's width.
    pub rim: f32,
    /// The doorway's half width and height.
    pub arch: f32,
    pub arch_h: f32,
    pub title: f32,
    pub clock: f32,
    pub rack: f32,
    pub rack_d: f32,
    /// How many chips the rack holds.
    pub chips: usize,
    /// The printed words' line.
    pub print: f32,
    /// The middle bet ring's height and half width.
    pub spot: f32,
    pub r: f32,
    pub dealer_y: f32,
    pub dealer_w: f32,
    pub head: f32,
    /// The top of the "By the book" line, in the strip over your cards.
    pub book: f32,
    pub mine_y: f32,
    pub mine_w: f32,
    pub pile: f32,
    pub act: f32,
    /// Units to a pixel of the drawing's picture of Mr. Walrus.
    pub wal: f32,
    /// The shoe, in units.
    pub shoe: Pos2,
    /// Where chips to and from the purse go, in units. The drawing's place; a
    /// screen may put it where its own top row drew the shells.
    pub purse: Pos2,
    /// How far from the middle, in units, the lower seats' cards and bets
    /// keep, so that your split hands don't lie on them. 0 as drawn.
    pub keep: f32,
    /// No shoe stands on this table: nothing is dealt on it.
    pub shoeless: bool,
}

impl Places {
    pub fn new(rect: Rect) -> Places {
        let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let small = (w / 1240.0).min(h / 900.0) < 0.8;
        let (bw, bh) = if small { (780.0, 620.0) } else { (1240.0, 900.0) };
        let s = (w / bw).min(h / bh).min(if small { 9.0 } else { 1.4 });
        let (vw, vh) = (w / s, h / s);
        let e = (vh - bh) * 0.45;
        let cx = vw / 2.0;
        let pick = |big: f32, little: f32| if small { little } else { big };
        let yb = pick(262.0, 152.0) + e;
        let cy = yb + pick(40.0, 24.0);
        Places {
            rect,
            s,
            small,
            vw,
            vh,
            cx,
            e,
            yb,
            rx: (vw / 2.0 - pick(125.0, 82.0)).min(pick(660.0, 400.0)),
            cy,
            ry: pick(752.0, 466.0) + e - cy,
            rim: pick(36.0, 22.0),
            arch: pick(165.0, 100.0),
            arch_h: pick(192.0, 112.0),
            title: pick(300.0, 170.0) + e,
            clock: pick(336.0, 194.0) + e,
            rack: pick(418.0, 244.0) + e,
            rack_d: pick(98.0, 66.0),
            chips: super::RACK,
            print: pick(496.0, 299.0) + e,
            spot: pick(657.0, 410.0) + e,
            r: pick(62.0, 43.0),
            dealer_y: pick(288.0, 160.0) + e,
            dealer_w: pick(78.0, 48.0),
            head: pick(409.0, 234.0) + e,
            book: pick(438.0, 257.0) + e,
            mine_y: pick(478.0, 286.0) + e,
            mine_w: pick(104.0, 76.0),
            pile: pick(690.0, 432.0) + e,
            act: pick(808.0, 500.0) + e,
            wal: pick(0.62, 0.385),
            shoe: pos2(cx + pick(262.0, 158.0), pick(276.0, 160.0) + e),
            purse: pos2(vw - pick(160.0, 110.0), pick(60.0, 36.0)),
            keep: 0.0,
            shoeless: false,
        }
    }

    /// Leaning in over the table, for reading what lies on it: it fills the
    /// page from higher up, its sides run off the bottom, and Mr. Walrus
    /// stands smaller behind it. No wider than the drawing's on either side of
    /// the middle, `wide` when there are three columns to lay on it.
    pub fn leaning(rect: Rect) -> Places {
        let mut places = Places::new(rect);
        let small = places.small;
        let pick = |big: f32, little: f32| if small { little } else { big };
        places.yb = pick(196.0, 116.0);
        (places.arch, places.arch_h) = (pick(120.0, 76.0), pick(142.0, 84.0));
        places.wal = pick(0.45, 0.285);
        places.rim = pick(30.0, 18.0);
        places.rx = (places.vw / 2.0 - pick(48.0, 28.0)).min(if places.wide() { 940.0 } else { 640.0 });
        places.cy = places.yb + pick(46.0, 26.0);
        places.ry = 2200.0;
        places.shoeless = true;
        places
    }

    /// Room for a third column when leaning in.
    pub fn wide(&self) -> bool {
        !self.small && self.vw > 1860.0
    }

    /// `big` on the big table, `little` on the small one.
    pub fn pick<T>(&self, big: T, little: T) -> T {
        if self.small { little } else { big }
    }

    /// Units as points.
    pub fn len(&self, units: f32) -> f32 {
        units * self.s
    }

    /// A point in units as one on the screen.
    pub fn at(&self, p: Pos2) -> Pos2 {
        self.rect.min + p.to_vec2() * self.s
    }

    /// A rectangle in units as one on the screen.
    pub fn area(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.at(r.min), self.at(r.max))
    }

    /// The size in points of a mono label written `units` high, never under the
    /// least readable one.
    pub fn label(&self, units: f32) -> f32 {
        self.len(units).max(LEAST_LABEL)
    }

    /// The same for a sentence.
    pub fn font(&self, units: f32) -> f32 {
        self.len(units).max(LEAST_WORDS)
    }

    pub fn width(&self, w: Width) -> f32 {
        self.pick(w.big, w.small)
    }

    /// Where a named place is, in units.
    pub fn spot_at(&self, spot: Spot) -> Pos2 {
        match spot {
            Spot::Purse => self.purse,
            Spot::Rack(i) => self.rack_chip(usize::from(i)),
            Spot::Held(x, y) => pos2(x as f32, y as f32),
            Spot::RackMiddle => pos2(self.cx, self.rack),
            Spot::Double => pos2(self.rack_buttons()[2].center().x, self.rack - 20.0),
            Spot::Max => pos2(self.rack_buttons()[3].center().x, self.rack + 20.0),
            Spot::Bet(place) => self.ring(place),
            Spot::Tab(place, i) => self.tab(place, usize::from(i)),
            Spot::Hand { hand, of } => {
                let of = usize::from(of);
                // (On the small table split bets stay on the line, to leave
                // the side chips' row under them clear of the move clock.)
                pos2(self.hand_x(usize::from(hand), of), self.pile + if of > 1 { self.pick(18.0, 0.0) } else { 0.0 })
            }
            Spot::SideRight { slot } => pos2(self.cx + self.pick(100.0, 66.0) + f32::from(slot) * self.pick(70.0, 48.0), self.pile + self.pick(5.0, 3.0)),
            Spot::SideUnder { from, hands, of, slot, count } => {
                let (of, hands) = (usize::from(of), usize::from(hands.max(1)));
                let first = self.hand_x(usize::from(from), of);
                let last = self.hand_x(usize::from(from) + hands - 1, of);
                // As wide apart as drawn, closer when the columns are narrow.
                let room = self.column(of) * hands as f32;
                let count = f32::from(count.max(1));
                let step = self.pick(52.0_f32, 42.0).min(room / count);
                pos2((first + last) / 2.0 + step * (f32::from(slot) - (count - 1.0) / 2.0), self.pile + self.pick(68.0, 32.0))
            }
            Spot::Walrus => pos2(self.cx, self.yb),
            Spot::Pay => pos2(self.cx, self.yb + 10.0),
            Spot::Me => pos2(self.cx - self.pick(340.0, 208.0), self.spot + self.pick(134.0, 72.0)),
            Spot::Buddy(i) => self.seat(usize::from(i)).0,
            Spot::Seat(i) => self.seat(usize::from(i)).1 + vec2(0.0, self.pick(34.0, 22.0)),
        }
    }

    // ------------------------------------------------------------ Betting ---

    /// How far apart the rack's chips lie.
    fn rack_step(&self) -> f32 {
        if self.chips > 3 { self.pick(112.0, 74.0) } else { self.pick(118.0, 78.0) }
    }

    /// The middle of a chip of the rack.
    pub fn rack_chip(&self, i: usize) -> Pos2 {
        pos2(self.cx + (i as f32 - (self.chips as f32 - 1.0) / 2.0) * self.rack_step(), self.rack)
    }

    /// Undo, Clear, ×2, Max.
    pub fn rack_buttons(&self) -> [Rect; 4] {
        let (bw, bh) = (self.pick(88.0, 62.0), self.pick(44.0, 30.0));
        let bx = self.chips as f32 / 2.0 * self.rack_step() + self.pick(6.0, 0.0);
        let at = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(bw, bh));
        let (left, right) = (self.cx - bx - bw, self.cx + bx);
        [at(left, self.rack - bh - 2.0), at(left, self.rack + 3.0), at(right, self.rack - bh - 2.0), at(right, self.rack + 3.0)]
    }

    /// The coral button.
    pub fn coral(&self) -> Rect {
        let w = self.pick(300.0, 250.0);
        Rect::from_min_size(pos2(self.cx - w / 2.0, self.act + self.pick(4.0, 3.0)), vec2(w, self.pick(76.0, 58.0)))
    }

    /// The betting clock's bar.
    pub fn bet_clock(&self) -> Rect {
        let w = self.pick(330.0, 220.0);
        Rect::from_min_size(pos2(self.cx - w / 2.0, self.clock), vec2(w, self.pick(6.0, 5.0)))
    }

    /// The thin clock over the moves.
    pub fn move_clock(&self) -> Rect {
        Rect::from_min_size(pos2(self.cx - self.pick(252.0, 258.0), self.act - self.pick(14.0, 9.0)), vec2(self.pick(504.0, 516.0), 4.0))
    }

    /// The middle of a place's bet ring. The outer places stand higher along
    /// the curve.
    pub fn ring(&self, place: Place) -> Pos2 {
        if place == Place::Middle {
            return pos2(self.cx, self.spot);
        }
        let dx = if self.small { 190.0 } else { (0.6 * self.rx).clamp(300.0, 330.0) };
        // A few units under the drawing's 560 and 350, so that an outer place's
        // middle tab stays clear of Undo, Clear, ×2 and Max.
        let y = self.pick(572.0, 354.0) + self.e;
        pos2(self.cx + place.side() * dx, y)
    }

    /// The middle of a tab: where its chips lie (`tabAt`).
    pub fn tab(&self, place: Place, i: usize) -> Pos2 {
        let a = (-150.0 + 60.0 * i as f32).to_radians();
        let r = self.r * 1.72;
        self.ring(place) + vec2(r * a.cos(), r * FLAT * a.sin())
    }

    // ------------------------------------------------------------- A hand ---

    /// Moves the lower seats out past your hands, `counts` the cards of each,
    /// and past one hand's total. In a wide room they stand where drawn.
    pub fn clear_of(&mut self, counts: &[usize]) {
        let of = counts.len();
        self.keep = 0.0;
        if of == 0 {
            return;
        }
        let n = |h: usize| counts[h].max(1);
        // "You have 14" stands left of one hand.
        let total = if of == 1 { self.pick(128.0, 90.0) } else { 0.0 };
        let left = self.cx - self.card(0, of, n(0), 0).left() + total;
        let right = self.card(of - 1, of, n(of - 1), n(of - 1) - 1).right() - self.cx;
        // Half of a friend's row of cards, and a little air.
        self.keep = left.max(right) + self.pick(66.0, 44.0);
    }

    /// How wide each of `of` hands' columns is.
    pub fn column(&self, of: usize) -> f32 {
        match of {
            0 | 1 => self.pick(1.5 * self.rx, 1.55 * self.rx).min(self.pick(760.0, 480.0)),
            2 => 2.0 * self.pick(150.0, 104.0),
            n => self.pick((1.5 * self.rx).min(760.0), (1.55 * self.rx).min(480.0)) / n as f32,
        }
    }

    /// The middle of hand `hand` of `of`, left to right.
    pub fn hand_x(&self, hand: usize, of: usize) -> f32 {
        if of <= 1 {
            return self.cx;
        }
        self.cx + (hand as f32 - (of as f32 - 1.0) / 2.0) * self.column(of)
    }

    /// How wide the cards of each of `of` hands are.
    pub fn hand_card(&self, of: usize) -> f32 {
        match of {
            0 | 1 => self.mine_w,
            2 => self.mine_w * 0.92,
            // (Narrow pages: a little less, so that no rank covers the next.)
            n => (self.mine_w * 0.92).min(self.column(n) * self.pick(0.62, 0.55)),
        }
    }

    /// Card `i` of the `n` cards of hand `hand` of `of`.
    pub fn card(&self, hand: usize, of: usize, n: usize, i: usize) -> Rect {
        let mw = self.hand_card(of);
        let gaps = n.saturating_sub(1).max(1) as f32;
        let step = match of {
            0 | 1 => (mw * 1.08_f32).min(self.pick(270.0, 180.0) / gaps),
            2 => (mw * 0.52_f32).min(self.pick(150.0, 96.0) / gaps),
            of => (mw * 0.52_f32).min((self.column(of) * 0.94 - mw) / gaps),
        };
        let all = mw + step * n.saturating_sub(1) as f32;
        let x = self.hand_x(hand, of) - all / 2.0 + step * i as f32;
        Rect::from_min_size(pos2(x, self.mine_y), vec2(mw, mw * 1.4))
    }

    /// Card `i` of Mr. Walrus's `n`.
    pub fn dealer_card(&self, n: usize, i: usize) -> Rect {
        let n = n.max(2);
        let dw = self.dealer_w;
        let step = (dw * 1.08_f32).min(self.pick(230.0, 140.0) / (n - 1) as f32);
        let x0 = self.cx - (dw + step) / 2.0;
        Rect::from_min_size(pos2(x0 + step * i as f32, self.dealer_y), vec2(dw, dw * 1.4))
    }

    /// Where the moves stand, one rectangle for each of `can`, in the drawing's
    /// order: Double, Hit, Stand, Split, Surrender. Hit and Stand never move.
    pub fn moves(&self, can: &[Move]) -> Vec<Rect> {
        let small_others = can.iter().filter(|m| !m.big()).count();
        let mut other = 0;
        can.iter()
            .map(|&m| {
                let (x, y, w, h) = if self.small {
                    if m.big() {
                        (self.cx - 258.0 + if m == Move::Stand { 264.0 } else { 0.0 }, self.act, 252.0, 54.0)
                    } else {
                        let n = small_others as f32;
                        let w = ((516.0 - 10.0 * (n - 1.0)) / n).min(204.0);
                        let x = self.cx - (w * n + 10.0 * (n - 1.0)) / 2.0 + other as f32 * (w + 10.0);
                        other += 1;
                        (x, self.act + 63.0, w, 44.0)
                    }
                } else {
                    let x = match m {
                        Move::Double => self.cx - 456.0,
                        Move::Hit => self.cx - 252.0,
                        Move::Stand => self.cx + 6.0,
                        Move::Split => self.cx + 264.0,
                        // Beside Split it would pass the edge of the narrowest big
                        // table by 4 units: it comes in that much.
                        Move::Surrender => (self.cx + if can.contains(&Move::Split) { 448.0 } else { 264.0 }).min(self.vw - 178.0),
                    };
                    let w = match m {
                        Move::Hit | Move::Stand => 246.0,
                        Move::Double => 192.0,
                        _ => 176.0,
                    };
                    if m.big() { (x, self.act, w, 82.0) } else { (x, self.act + 9.0, w, 64.0) }
                };
                Rect::from_min_size(pos2(x, y), vec2(w, h))
            })
            .collect()
    }

    // ------------------------------------------------------------- Around ---

    /// A friend's buddy (its feet) and cards, seat 0 to 3 from the left.
    pub fn seat(&self, i: usize) -> (Pos2, Pos2) {
        let (side, deg) = SEATS[i.min(SEATS.len() - 1)];
        let a = deg.to_radians();
        let at = |k: f32| pos2(self.cx + side * k * self.rx * a.cos(), self.cy + k * self.ry * a.sin());
        let mut buddy = at(1.0 + self.pick(92.0, 58.0) / self.rx);
        buddy.y += self.pick(26.0, 16.0);
        let mut cards = at(self.pick(0.76, 0.77));
        if deg < 20.0 {
            cards.y += self.pick(6.0, 0.0);
        } else {
            // Out of the way of your split hands.
            cards.x = self.cx + side * (cards.x - self.cx).abs().max(self.keep);
        }
        (buddy, cards)
    }

    /// Where `paint_buddy` stands a friend's buddy, and its size.
    #[cfg(test)]
    pub fn seat_buddy(&self, i: usize) -> (Pos2, f32) {
        buddy(self.seat(i).0, self.pick(112.0, 74.0))
    }

    /// Card `i` of a friend's `n`, seat 0 to 3.
    #[cfg(test)]
    pub fn seat_card(&self, seat: usize, n: usize, i: usize) -> Rect {
        let at = self.seat(seat).1;
        let cw = self.pick(40.0_f32, 27.0);
        let step = (cw * 0.62).min(cw * 1.9 / n.saturating_sub(1).max(1) as f32);
        let x = at.x - (cw + step * n.saturating_sub(1) as f32) / 2.0 + step * i as f32;
        Rect::from_min_size(pos2(x, at.y - self.pick(42.0, 28.0)), vec2(cw, cw * 1.4))
    }

    /// Where `paint_buddy` stands your buddy and its size, with `hands` hands
    /// on the table. `None`: there is no room for it.
    pub fn me(&self, hands: usize) -> Option<(Pos2, f32)> {
        if hands >= if self.small { 2 } else { 4 } {
            return None;
        }
        let foot = pos2(self.cx - self.pick(340.0, 208.0), self.spot + self.pick(134.0, 72.0));
        Some(buddy(foot, self.pick(126.0, 78.0)))
    }

    /// Mr. Walrus: where his feet are, how many units a unit of his model is,
    /// and how many of his own units he stands under the table's edge. Measured
    /// on the drawing's picture of him.
    pub fn walrus(&self) -> (Pos2, f32, f32) {
        let k = self.wal;
        (pos2(self.cx + 4.7 * k, self.yb), 16.97 * k, 61.2 / 16.97)
    }

    /// The speech bubble's top left and the most it is wide.
    pub fn bubble(&self) -> (Pos2, f32) {
        (pos2(self.cx + self.pick(205.0, 122.0), self.yb - self.pick(176.0, 98.0)), self.pick(215.0, 190.0))
    }

    /// Everything a hand or a bet can cover, for tests.
    pub fn page(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(self.vw, self.vh))
    }
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;

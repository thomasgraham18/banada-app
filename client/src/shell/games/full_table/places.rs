//! Where everything on the full table stands: the drawing's `layout()`, number
//! for number. All of it is in the drawing's units, `s` points each, from the
//! top left of the table's room; `at`, `area` and `len` turn units into points.
//!
//! Things that move are told where to by name (`Spot`), not by point, so that
//! a window that changes size in mid flight takes them along.

use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

use crate::shell::games::tabletop::{LEAST_LABEL, LEAST_WORDS};

use super::poker::Poker;

/// The squash of the tabs round a ring.
pub(in crate::shell::games) const FLAT: f32 = 0.78;

/// A place you can bet on, any of them alone.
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

/// Where one hand stands among the hands on the table: hand `h` of the `k` at
/// its place, with `places` places in play and `count` hands in all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) struct HandAt {
    pub place: Place,
    pub h: u8,
    pub k: u8,
    pub places: u8,
    pub count: u8,
    /// Which of the `count` hands, left to right.
    pub i: u8,
}

impl HandAt {
    /// The first hand of this one's place.
    pub fn first(self) -> HandAt {
        HandAt { h: 0, i: self.i.saturating_sub(self.h), ..self }
    }

    /// One hand alone on the middle place.
    #[cfg(test)]
    pub const ALONE: HandAt = HandAt { place: Place::Middle, h: 0, k: 1, places: 1, count: 1, i: 0 };

    /// Hand `i` of hands standing on these places (0 left to 2 right), in the
    /// order given.
    pub fn of(spots: &[usize], i: usize) -> HandAt {
        let spot = spots.get(i).copied().unwrap_or(1).min(2);
        let mut places = [false; 3];
        spots.iter().for_each(|&s| places[s.min(2)] = true);
        HandAt {
            place: Place::ALL[spot],
            h: spots[..i.min(spots.len())].iter().filter(|&&s| s == spot).count() as u8,
            k: spots.iter().filter(|&&s| s == spot).count().max(1) as u8,
            places: places.iter().filter(|p| **p).count().max(1) as u8,
            count: spots.len().max(1) as u8,
            i: i.min(u8::MAX.into()) as u8,
        }
    }
}

/// A named place something can lie on or fly from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Spot {
    /// The shells at the top right (`Places::purse`).
    Purse,
    /// The top of your own stack, in units.
    Stack(i32, i32),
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
    /// A side bet's tab at a place.
    Tab(Place, u8),
    /// The bet of a hand.
    Hand(HandAt),
    /// A side bet in its arc round the first hand of a place.
    Side(HandAt, u8),
    /// Where Mr. Walrus takes lost chips.
    Walrus,
    /// Where he pays from.
    Pay,
    /// A friend's buddy, 0 to 3, left to right.
    Buddy(u8),
    /// A friend's bet.
    Seat(u8),
    /// Poker's pot.
    Pot,
    /// The ways round your cards at poker: chips from the rack pass below
    /// them, chips from your ring to the pot rise over them first.
    UnderCards,
    AboveCards,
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
    /// A bet's pile.
    pub const BET: Width = Width::new(66.0, 46.0);
    /// A side bet's pile.
    pub const SIDE: Width = Width::new(46.0, 36.0);
    /// A chip of the rack.
    pub const RACK: Width = Width::new(76.0, 52.0);
    /// A chip as it arrives back at the rack.
    pub const BACK: Width = Width::new(53.0, 36.0);
    /// A friend's bet.
    pub const SEAT: Width = Width::new(42.0, 32.0);
    /// A buddy's bet at poker, and poker's pot.
    pub const SEAT_BET: Width = Width::new(44.0, 32.0);
    pub const POT: Width = Width::new(64.0, 44.0);
    /// The same on both tables.
    pub const fn both(w: f32) -> Width {
        Width::new(w, w)
    }
    pub fn times(self, k: f32) -> Width {
        Width::new(self.big * k, self.small * k)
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

/// How far a buddy's sprite reaches to a side, tail and all, in its sizes.
pub(in crate::shell::games) const BUDDY_WIDE: f32 = 0.55;

/// The drawing's pictures of the buddies are boxes `b` wide with air in them:
/// `paint_buddy` of this size, on this foot, stands as large as they do.
fn buddy(at: Pos2, b: f32) -> (Pos2, f32) {
    (at + vec2(0.0, 0.05 * b), 0.76 * b)
}

/// A hand's cards, fanned round its middle so the row is always centred.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Fan {
    pub x0: f32,
    pub top: f32,
    /// A card's width; its height is 1.4 of it.
    pub w: f32,
    pub step: f32,
    pub n: usize,
}

impl Fan {
    pub fn rect(&self, i: usize) -> Rect {
        Rect::from_min_size(pos2(self.x0 + self.step * i as f32, self.top), vec2(self.w, self.w * 1.4))
    }

    /// The whole row's width.
    /// All its cards at once.
    pub fn rect_all(&self) -> Rect {
        self.rect(0).union(self.rect(self.n.saturating_sub(1)))
    }

    pub fn all(&self) -> f32 {
        self.w + self.step * self.n.saturating_sub(1) as f32
    }

    /// Does the next card lie over card `i`?
    pub fn under(&self, i: usize) -> bool {
        self.step < self.w && i + 1 < self.n
    }

    /// So far over it that a "10" must be squeezed.
    pub fn tight(&self, i: usize) -> bool {
        self.step < self.w * 0.52 && i + 1 < self.n
    }
}

/// A friend's seat: where their buddy has its feet, the top middle of their
/// cards, and their chips.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Seat {
    pub buddy: Pos2,
    pub cards: Pos2,
    pub chip: Pos2,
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
    /// The board of printed words' top on Igloo 21.
    pub print: f32,
    /// The middle bet ring's height and half width.
    pub spot: f32,
    pub r: f32,
    pub dealer_y: f32,
    pub dealer_w: f32,
    pub head: f32,
    pub mine_y: f32,
    pub mine_w: f32,
    /// Hit, Stand and the coral button.
    pub act: f32,
    /// Units to a pixel of the drawing's picture of Mr. Walrus.
    pub wal: f32,
    /// The middle of the shoe's foot, in units.
    pub shoe: Pos2,
    /// Where chips to and from the purse go, in units. The drawing's place; a
    /// screen may put it where its own top row drew the shells.
    pub purse: Pos2,
    /// No shoe stands on this table: nothing is dealt on it.
    pub shoeless: bool,
    /// Igloo 21's long table with straight sides.
    pub long: bool,
    /// Friends sit beside you: your split hands draw together so that they
    /// stay clear of the two near seats.
    pub crowd: bool,
    /// Poker's own measures; `None` on every other table.
    pub poker: Option<Poker>,
    /// The most cards any hand on the table holds: sets a packed row's size.
    pub longest: u8,
}

impl Places {
    /// The room and the round-footed table other card games sit at.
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
            title: pick(294.0, 166.0) + e,
            clock: pick(327.0, 188.0) + e,
            rack: pick(400.0, 236.0) + e,
            rack_d: pick(98.0, 66.0),
            chips: super::RACK,
            print: pick(496.0, 299.0) + e,
            spot: pick(662.0, 420.0) + e,
            r: pick(62.0, 43.0),
            dealer_y: pick(288.0, 160.0) + e,
            dealer_w: pick(78.0, 48.0),
            head: pick(409.0, 234.0) + e,
            mine_y: pick(478.0, 286.0) + e,
            mine_w: pick(104.0, 76.0),
            act: pick(808.0, 500.0) + e,
            wal: pick(0.62, 0.385),
            shoe: pos2(cx + pick(279.0, 170.0), yb + pick(18.0, 11.0)),
            purse: pos2(vw - pick(160.0, 110.0), pick(60.0, 36.0)),
            shoeless: false,
            long: false,
            crowd: false,
            poker: None,
            longest: 5,
        }
    }

    /// Igloo 21's table: the approved drawing's `layout()`.
    pub fn long(rect: Rect) -> Places {
        let mut p = Places::new(rect);
        let (small, e, cx) = (p.small, p.e, p.cx);
        let pick = |big: f32, little: f32| if small { little } else { big };
        p.long = true;
        p.yb = pick(228.0, 146.0) + e;
        p.rx = (p.vw / 2.0 - pick(52.0, 28.0)).min(pick(800.0, 500.0));
        p.cy = p.yb + pick(34.0, 24.0);
        p.ry = p.vh - pick(12.0, 8.0) - p.cy;
        p.rim = pick(24.0, 15.0);
        (p.arch, p.arch_h, p.wal) = (pick(150.0, 96.0), pick(170.0, 108.0), pick(0.56, 0.36));
        (p.title, p.clock, p.print) = (pick(268.0, 176.0) + e, pick(306.0, 202.0) + e, pick(360.0, 228.0) + e);
        p.head = pick(338.0, 214.0) + e;
        (p.dealer_y, p.dealer_w) = (pick(244.0, 154.0) + e, pick(60.0, 40.0));
        (p.mine_y, p.mine_w) = (pick(362.0, 229.0) + e, pick(92.0, 60.0));
        (p.spot, p.r) = (pick(612.0, 405.0) + e, pick(48.0, 34.0));
        (p.rack, p.rack_d) = (pick(718.0, 486.0) + e, pick(76.0, 52.0));
        p.act = pick(790.0, 542.0) + e;
        p.shoe = pos2(cx + pick(279.0, 170.0), p.yb + pick(31.0, 19.0));
        p.purse = pos2(p.vw - pick(170.0, 110.0), pick(60.0, 36.0));
        p
    }

    /// Igloo 21's table with friends at it.
    pub fn friends(rect: Rect) -> Places {
        Places { crowd: true, ..Places::long(rect) }
    }

    /// Friends at a table too narrow to seat two a side across it (a tall,
    /// thin window): their rows stack, one over the other, and your buddy and
    /// the printed rules get out of their way.
    pub fn narrow(&self) -> bool {
        self.crowd && self.small && self.rx - 116.0 - 208.0 < 90.0
    }

    /// Room under the near friends for your own buddy, and over them for
    /// "React".
    pub fn tall(&self) -> bool {
        self.vh > 760.0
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

    /// Where a point on the screen is, in units.
    pub fn unit(&self, p: Pos2) -> Pos2 {
        ((p - self.rect.min) / self.s).to_pos2()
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
            Spot::Stack(x, y) => pos2(x as f32, y as f32),
            Spot::Rack(i) => self.rack_chip(usize::from(i)),
            Spot::Held(x, y) => pos2(x as f32, y as f32),
            Spot::RackMiddle => pos2(self.cx, self.rack),
            Spot::Double if self.poker.is_some() => self.small_keys()[2].center(),
            Spot::Max if self.poker.is_some() => self.small_keys()[5].center(),
            Spot::Double => self.rack_buttons()[2].center(),
            Spot::Max => self.rack_buttons()[3].center(),
            Spot::Bet(place) => self.ring(place),
            Spot::Tab(place, i) => self.tab(place, usize::from(i)),
            Spot::Hand(at) => self.hand_ring(at),
            Spot::Side(at, i) => self.petal(self.hand_ring(at.first()), self.pick(1.84, 1.89), usize::from(i)),
            Spot::Walrus | Spot::Pay => pos2(self.cx, self.yb + 12.0),
            Spot::Buddy(i) if self.poker.is_some() => self.poker_home(usize::from(i)),
            Spot::Buddy(i) => self.seat(usize::from(i)).buddy,
            Spot::Seat(i) if self.poker.is_some() => self.poker_seat(usize::from(i)).bet,
            Spot::Seat(i) => self.seat(usize::from(i)).chip,
            Spot::Pot => pos2(self.cx, self.poker.map_or(self.yb, |p| p.pot)),
            Spot::UnderCards => self.poker.map_or(pos2(self.cx, self.rack), |p| pos2(p.ring.x + p.r * 0.5, self.rack - p.d * 0.75)),
            Spot::AboveCards => self.poker.map_or(pos2(self.cx, self.yb), |p| pos2(p.ring.x + (self.cx - p.ring.x) * 0.3, p.pot - p.pot_d * 0.4)),
        }
    }

    // ------------------------------------------------------------ Betting ---

    /// How far apart the rack's chips lie.
    fn rack_step(&self) -> f32 {
        self.poker.map_or(self.pick(96.0, 64.0), |p| p.gap)
    }

    /// The middle of a chip of the rack.
    pub fn rack_chip(&self, i: usize) -> Pos2 {
        pos2(self.cx + (i as f32 - (self.chips as f32 - 1.0) / 2.0) * self.rack_step(), self.rack)
    }

    /// Undo, Clear, ×2, Max.
    pub fn rack_buttons(&self) -> [Rect; 4] {
        let (bw, bh) = (self.pick(96.0, 62.0), self.pick(42.0, 36.0));
        let chips = (self.chips as f32 - 1.0) / 2.0 * self.rack_step() + self.rack_d / 2.0;
        let mut end = chips + self.pick(78.0, 30.0);
        // With friends beside you the keys close up to the chips, out of
        // reach of their tails.
        if self.long && self.crowd && !(self.narrow() && self.tall()) {
            let (foot, size) = buddy(self.seat(0).buddy, self.pick(96.0, 62.0));
            let clear = self.cx - foot.x - 0.65 * size - 4.0 - self.pick(10.0, 8.0) - bw;
            let (top, low) = (self.rack - bh - self.pick(9.0, 7.0), self.rack + self.pick(9.0, 7.0) + bh);
            if foot.y > top - 4.0 && foot.y - size < low + 4.0 {
                end = end.min(clear.max(chips + self.pick(18.0, 12.0)));
            }
        }
        let off = self.pick(9.0, 7.0);
        let at = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(bw, bh));
        let (left, right) = (self.cx - end - bw, self.cx + end);
        let (y1, y2) = (self.rack - bh - off, self.rack + off);
        [at(left, y1), at(left, y2), at(right, y1), at(right, y2)]
    }

    /// The coral button.
    pub fn coral(&self) -> Rect {
        let w = if self.poker.is_some() { self.pick(290.0, 226.0) } else { self.pick(240.0, 180.0) };
        let h = self.poker.map_or(self.pick(52.0, 40.0), |p| p.lo_h);
        Rect::from_min_size(pos2(self.cx - w / 2.0, self.act), vec2(w, h))
    }

    /// The betting clock's bar.
    pub fn bet_clock(&self) -> Rect {
        let w = self.pick(240.0, 180.0);
        Rect::from_min_size(pos2(self.cx - w / 2.0, self.clock), vec2(w, self.pick(5.0, 4.0)))
    }

    /// The top of Double, Split, Surrender and the insurance answers.
    fn up(&self) -> f32 {
        // High enough that the letters on Hit's and Stand's corners, and the
        // lower edge of the keys over them, never meet.
        (self.pick(740.0, 500.0) + self.e).min(self.act - self.pick(58.0, 49.0))
    }

    /// The thin clock over the moves: clear of the letters on their corners,
    /// also with the seconds beside it.
    pub fn move_clock(&self) -> Rect {
        let w = self.pick(388.0, 308.0);
        Rect::from_min_size(pos2(self.cx - w / 2.0, self.up() - self.pick(21.0, 19.0)), vec2(w, 4.0))
    }

    /// How far the outer places stand above the middle one.
    pub fn lift(&self, place: Place) -> f32 {
        if place == Place::Middle { 0.0 } else { self.pick(28.0, 16.0) }
    }

    /// The middle of a place.
    fn place_x(&self, place: Place) -> f32 {
        self.cx + place.side() * self.pick(325.0, 232.0)
    }

    /// The middle of a place's bet ring.
    pub fn ring(&self, place: Place) -> Pos2 {
        // Poker has one ring, yours, left of the middle.
        if let Some(p) = self.poker {
            return p.ring;
        }
        pos2(self.place_x(place), self.spot - self.lift(place))
    }

    /// A point round the circle at `c`, `r` of its size out, at the angle of
    /// side bet `i`'s arc.
    fn petal(&self, c: Pos2, r: f32, i: usize) -> Pos2 {
        let a = (-150.0 + 60.0 * i as f32).to_radians();
        c + vec2(self.r * r * a.cos(), self.r * r * FLAT * a.sin())
    }

    /// The middle of a tab: where its chips lie.
    pub fn tab(&self, place: Place, i: usize) -> Pos2 {
        self.petal(self.ring(place), self.pick(1.84, 1.89), i)
    }

    // ------------------------------------------------------------- A hand ---

    /// The middle of a hand: the hands of a split stand side by side within
    /// their place.
    pub fn hand_x(&self, at: HandAt) -> f32 {
        if self.packed(at) {
            return self.cx + (f32::from(at.i) - (f32::from(at.count) - 1.0) / 2.0) * self.slot(at.count);
        }
        if at.k < 2 {
            return self.place_x(at.place);
        }
        self.place_x(at.place) + (f32::from(at.h) - (f32::from(at.k) - 1.0) / 2.0) * 2.0 * self.apart(at)
    }

    /// A split with other places in play: the hands no longer fit by their
    /// places, so all of them share one row, in order, none over another and
    /// none out to where your stack lies.
    fn packed(&self, at: HandAt) -> bool {
        !self.crowd && self.poker.is_none() && at.places > 1 && at.count > at.places
    }

    /// The room each of `count` packed hands has across.
    fn slot(&self, count: u8) -> f32 {
        let half = self.pick(500.0_f32, 340.0).min(self.rx - self.pick(70.0, 50.0));
        (2.0 * half / f32::from(count.max(1))).min(self.pick(230.0, 160.0))
    }

    /// Half the way from one hand of a split to the next.
    fn apart(&self, at: HandAt) -> f32 {
        let apart = if at.places > 1 { self.pick(92.0, 62.0) } else { self.pick(140.0, 88.0) };
        let apart: f32 = apart * if at.k > 2 { 0.8 } else { 1.0 };
        // How far out your cards may reach before a near friend's.
        let reach = if self.narrow() { 125.0 } else { self.pick(252.0_f32, 160.0) };
        if self.crowd { apart.min((reach + 4.0) / f32::from(at.k)) } else { apart }
    }

    /// How far right the solo stack's tall column reaches: beside the keys, and
    /// over them. Two piles wide at the least, where the window leaves that.
    pub fn tall_stack(&self) -> (f32, f32) {
        let least = self.cx - self.rx + 8.0 + self.pick(130.0, 100.0);
        let wide = (self.cx - self.pick(422.0, 264.0)).max(least);
        (wide, (self.cx - self.pick(400.0, 308.0)).max(wide))
    }

    /// Do these hands, however long, stay right of that column, with felt
    /// between the two?
    pub fn leaves_the_column(&self, hands: &[HandAt]) -> bool {
        let edge = self.tall_stack().1 + 14.0;
        hands.iter().all(|&at| self.hand_fan(at, 6).x0 > edge && self.hand_x(at) - self.r > edge)
    }

    /// Where a row of split hands comes near that column: what its outermost
    /// bet takes, with a gap for the lit edge of a pile.
    pub fn row_by_the_column(&self, hands: &[HandAt]) -> Option<Rect> {
        let first = *hands.iter().filter(|&&at| self.packed(at)).min_by(|a, b| self.hand_x(**a).total_cmp(&self.hand_x(**b)))?;
        let taken = Rect::from_center_size(self.hand_ring(first), Vec2::splat(2.0 * self.r + self.pick(28.0, 20.0)));
        (taken.left() < self.tall_stack().0).then_some(taken)
    }

    /// The middle of a hand's bet ring.
    pub fn hand_ring(&self, at: HandAt) -> Pos2 {
        pos2(self.hand_x(at), self.spot - self.lift(at.place))
    }

    /// The width a hand's cards may take.
    fn hand_room(&self, at: HandAt) -> f32 {
        let cw = self.mine_w;
        if self.packed(at) {
            return self.slot(at.count) - self.pick(14.0, 10.0);
        }
        let room = match () {
            _ if at.k < 2 => cw * if at.count < 2 { 4.0 } else { 3.4 },
            _ if at.places > 1 => self.pick(132.0, 100.0),
            _ => {
                let gap = self.hand_x(HandAt { h: 1, ..at }) - self.hand_x(HandAt { h: 0, ..at });
                (cw * if at.k > 2 { 2.2 } else { 3.0 }).min(gap - 10.0)
            }
        };
        if self.crowd && at.k > 1 { room.min(2.0 * self.apart(at) - 8.0) } else { room }
    }

    /// The drawing's `fan`: `n` cards round `x`, at most `w` wide, in `room`;
    /// `open`: side by side where there is room.
    pub fn fan(&self, n: usize, x: f32, top: f32, w: f32, room: f32, open: bool) -> Fan {
        let gaps = n.saturating_sub(1);
        // Big while there is room, overlapping more before shrinking; a card
        // is never stretched (it is 1.4 as high as it is wide).
        let w = w.min((w * 0.7).max(room / (1.0 + 0.52 * gaps as f32))).min(room / (1.0 + 0.3 * gaps as f32));
        let step = (w * if open { 1.08 } else { 0.58 }).min((room - w) / gaps.max(1) as f32);
        Fan { x0: x - (w + step * gaps as f32) / 2.0, top, w, step, n }
    }

    /// The cards of a hand of yours.
    pub fn hand_fan(&self, at: HandAt, n: usize) -> Fan {
        let room = self.hand_room(at);
        // Packed, the whole row has one card size, as big as leaves every
        // number whole in its longest hand. Room for a third card is always
        // kept, so the first hit moves nothing.
        let gaps = f32::from(self.longest.clamp(3, 5) - 1);
        let w = if self.packed(at) { self.mine_w.min(room / (1.0 + 0.56 * gaps)) } else { self.mine_w };
        self.fan(n, self.hand_x(at), self.mine_y - self.lift(at.place), w, room, false)
    }

    /// Card `i` of the `n` cards of a hand.
    pub fn card(&self, at: HandAt, n: usize, i: usize) -> Rect {
        self.hand_fan(at, n).rect(i)
    }

    /// Mr. Walrus's cards.
    pub fn dealer_fan(&self, n: usize) -> Fan {
        self.fan(n, self.cx, self.dealer_y, self.dealer_w, self.pick(270.0, 180.0), true)
    }

    /// Card `i` of Mr. Walrus's `n`.
    pub fn dealer_card(&self, n: usize, i: usize) -> Rect {
        self.dealer_fan(n).rect(i)
    }

    /// Hit (0) or Stand (1).
    fn big_key(&self, i: usize) -> Rect {
        let w = self.pick(190.0, 150.0);
        let x = if i == 0 { self.cx - w - 4.0 } else { self.cx + 4.0 };
        Rect::from_min_size(pos2(x, self.act), vec2(w, self.pick(52.0, 40.0)))
    }

    /// Where the moves stand, one rectangle for each of `can`. Hit and Stand
    /// never move. Of Double, Split and Surrender those in `can` stand joined
    /// over them, in that order, in the middle: no hole for one that can't be
    /// used.
    pub fn moves(&self, can: &[Move]) -> Vec<Rect> {
        let (w, gap) = (self.pick(136.0, 112.0), self.pick(11.0, 9.0));
        let small: Vec<Move> = [Move::Double, Move::Split, Move::Surrender].into_iter().filter(|m| can.contains(m)).collect();
        let n = small.len() as f32;
        let from = self.cx - (n * w + (n - 1.0) * gap) / 2.0;
        can.iter()
            .map(|&m| {
                if let Some(slot) = small.iter().position(|&s| s == m) {
                    Rect::from_min_size(pos2(from + slot as f32 * (w + gap), self.up()), vec2(w, self.pick(42.0, 34.0)))
                } else {
                    self.big_key(usize::from(m == Move::Stand))
                }
            })
            .collect()
    }

    /// Where the insurance or even money question's answers stand, over Hit
    /// and Stand: No thanks on the right, the offer on the left.
    pub fn answers(&self) -> [Rect; 2] {
        let w = self.pick(190.0, 150.0);
        let at = |x: f32| Rect::from_min_size(pos2(x, self.up()), vec2(w, self.pick(42.0, 34.0)));
        [at(self.cx + 4.0), at(self.cx - w - 4.0)]
    }

    // ------------------------------------------------------------- Around ---

    /// A friend's seat, 0 to 3 from the left: two near ones where your other
    /// hands would be, two further out.
    pub fn seat(&self, i: usize) -> Seat {
        let i = i.min(3);
        let (side, far) = (if i < 2 { -1.0 } else { 1.0 }, i == 1 || i == 2);
        let cards_y = self.mine_y;
        let narrow = self.narrow();
        let out = match () {
            _ if narrow && far => self.rx - 84.0,
            _ if narrow => 175.0,
            _ if far => self.pick(545.0_f32, 352.0).min(self.rx - self.pick(180.0, 116.0)),
            _ => self.pick(320.0, 208.0),
        };
        let x = self.cx + side * out;
        let at = |dy: f32| pos2(x, cards_y + dy);
        // A window too tall for its width: the near friend's cards would lie
        // on the far one's ring, so they and their chip sit lower.
        let low = !narrow && (self.rx - self.pick(180.0, 116.0)).min(self.pick(545.0, 352.0)) - self.pick(320.0, 208.0) < self.pick(106.0, 82.0);
        let near = match () {
            _ if low => (self.pick(142.0, 98.0), self.pick(256.0, 180.0)),
            _ => (self.pick(70.0, if narrow { 56.0 } else { 32.0 }), self.pick(210.0, 126.0)),
        };
        Seat {
            cards: if far { at(-self.pick(18.0, if narrow { -6.0 } else { 0.0 })) } else { at(near.0) },
            chip: if far { at(self.pick(106.0, 72.0)) } else { at(near.1) },
            buddy: if far {
                // Clear of the ring beside it, tail and all, and its name under
                // that.
                let clear = if narrow { vec2(11.0, 22.0) } else { Vec2::ZERO };
                pos2(self.cx + side * (self.rx - self.pick(58.0, 38.0) + clear.x), cards_y + self.pick(106.0, 74.0) + clear.y)
            } else {
                pos2(self.cx + side * self.rx * self.pick(0.8, 0.86), self.pick(800.0, 546.0) + self.spot - self.pick(636.0, 425.0))
            },
        }
    }

    /// The oval a friend's bet lies on: half its width and height.
    pub fn friend_ring(&self) -> Vec2 {
        self.pick(vec2(29.4, 25.4), vec2(25.5, 18.6))
    }

    /// How far a name of this height may reach at the feet of friend `slot`:
    /// inside the rim, and short of the ring beside them.
    pub fn name_reach(&self, slot: Option<usize>, middle: f32, high: f32) -> (f32, f32) {
        let inside = self.rx - self.pick(20.0, 14.0);
        let (mut left, mut right) = (self.cx - inside, self.cx + inside);
        if let Some(seat) = slot.map(|i| self.seat(i)) {
            let ring = self.friend_ring();
            if (middle - seat.chip.y).abs() < high / 2.0 + ring.y {
                if seat.chip.x > seat.buddy.x {
                    right = seat.chip.x - ring.x - 3.0;
                } else {
                    left = seat.chip.x + ring.x + 3.0;
                }
            }
        }
        (left, right)
    }

    /// Where `paint_buddy` stands a friend's buddy, and its size.
    #[cfg(test)]
    pub fn seat_buddy(&self, i: usize) -> (Pos2, f32) {
        buddy(self.seat(i).buddy, self.pick(96.0, 62.0))
    }

    /// The friends' table's React button, clear of the near friend's tail.
    pub fn react(&self) -> Rect {
        let (dx, w, h) = self.pick((520.0, 84.0, 34.0), (322.0, 64.0, 28.0));
        let mut y = if self.narrow() && self.tall() { self.spot + 20.0 } else { self.rack - h / 2.0 };
        let (mut left, mut w) = (self.cx - dx, w);
        // Where the near friend's tail would reach it, just inside them,
        // short of the keys, and narrower if that is all the room.
        let (friend, half) = (self.seat(0).buddy.x, self.pick(50.0, 34.0));
        if !(self.narrow() && self.tall()) && left < friend + half && left + w > friend - half {
            // A key's letter sits out past its corner: short of that too.
            let keys = self.rack_buttons().iter().map(|k| k.left()).fold(f32::MAX, f32::min) - self.pick(10.0, 8.0);
            let room = keys - 4.0 - (friend + half + 1.0);
            if room >= 49.0 {
                (left, w) = (friend + half + 1.0, w.min(room));
            } else {
                // No room for its word between them: over the friend's head.
                let (foot, size) = buddy(self.seat(0).buddy, self.pick(96.0, 62.0));
                y = foot.y - size - h - 4.0;
            }
        }
        Rect::from_min_size(pos2(left, y), vec2(w, h))
    }

    /// Where `paint_buddy` stands your buddy and its size: bottom right.
    pub fn me(&self, friends: bool) -> (Pos2, f32) {
        if self.poker.is_some() {
            return self.poker_painted(self.my_picture());
        }
        let out = if friends {
            // Beside the near friend, where a narrow table brings them together.
            let drawn: f32 = self.pick(470.0, 300.0);
            let (near, room) = (self.rx * self.pick(0.8, 0.86), self.pick(100.0, 64.0));
            let out = if (near - drawn).abs() < room { near + room } else { drawn };
            out.min(self.vw / 2.0 - self.pick(56.0, 34.0))
        } else {
            (self.rx - self.pick(92.0, 60.0)).min(self.pick(560.0, 330.0))
        };
        let mut y = self.pick(860.0, 604.0) + (self.spot - self.pick(636.0, 425.0));
        let mut out = out;
        if friends && self.narrow() && self.tall() {
            // Under the near friend's name, not beside them: there's no room.
            (out, y) = (290.0, y + 36.0);
        }
        let size = self.pick(104.0, 66.0);
        // Nothing stands on the rim: in from the side, and up out of the
        // round corner.
        if self.long {
            out = out.min(self.rx - 0.4 * size - 8.0);
            // Outside the near friend is the round corner when the table
            // brings them close: then you stand on their other side.
            let near = self.rx * self.pick(0.8, 0.86);
            if friends && !(self.narrow() && self.tall()) && out > near {
                let edge = super::ice::long_outline(self, -4.0, 0.0);
                if !super::spot::inside(&edge, pos2(self.cx + out + BUDDY_WIDE * size, y + 0.07 * size)) {
                    out = near - 0.62 * (size + self.pick(96.0, 62.0));
                }
            }
            // Nor under the lower key on your side: you stand below it.
            let mut below = false;
            if friends {
                let max = self.rack_buttons()[3];
                if self.cx + out - 0.55 * size < max.right() && self.cx + out + 0.55 * size > max.left() - self.pick(10.0, 8.0) {
                    let under = max.bottom() + 4.0 + 0.72 * size;
                    (below, y) = (y < under, y.max(under));
                }
            }
            let edge = super::ice::long_outline(self, -4.0, 0.0);
            // Below a key, a step in rather than back up onto it.
            while below && out > self.rx / 2.0 && !super::spot::inside(&edge, pos2(self.cx + out + 0.5 * size, y + 0.07 * size)) {
                out -= 2.0;
            }
            while y > self.spot && !super::spot::inside(&edge, pos2(self.cx + out + 0.4 * size, y + 0.07 * size)) {
                y -= 2.0;
            }
            // The fox's tail counts too: a step in until it is on the felt.
            while out > self.rx / 2.0 && !super::spot::inside(&edge, pos2(self.cx + out + 0.5 * size, y + 0.07 * size)) {
                out -= 2.0;
            }
        }
        buddy(pos2(self.cx + out, y), size)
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
        (pos2(self.cx + self.pick(200.0, 112.0), self.line()), self.pick(215.0, 150.0))
    }

    /// The height of his words and of what stands level with them.
    fn line(&self) -> f32 {
        self.poker.map_or(self.pick(104.0, 66.0), |p| p.line)
    }

    /// "Ask Mr. Walrus", level with his speech bubble.
    pub fn ask(&self) -> Rect {
        // Its key's badge sits above it: on the small poker table that takes a
        // step down to clear the page's title.
        let down = self.poker.map_or(0.0, |_| self.pick(0.0, 5.0));
        Rect::from_min_size(pos2(self.cx - self.pick(384.0, 252.0), self.line() + down), vec2(self.pick(184.0, 140.0), self.pick(36.0, 27.0)))
    }

    /// The recent results' line, where that stands otherwise.
    pub fn log(&self) -> Rect {
        let tall = self.poker.is_some_and(|p| p.tall);
        let x = self.cx - if tall { 292.0 } else { self.pick(500.0, 412.0) };
        // It ends short of the tip button, which would lie over "last".
        let x = if self.poker.is_none() { x.min(self.tip().left() - 8.0 - 300.0) } else { x };
        Rect::from_min_size(pos2(x, self.line()), vec2(if tall { 180.0 } else { 300.0 }, self.pick(36.0, 27.0)))
    }

    /// The tip button.
    pub fn tip(&self) -> Rect {
        let off: f32 = if self.poker.is_some() { self.pick(212.0, 144.0) } else { self.pick(208.0, 134.0) };
        let size = self.pick(vec2(66.0, 36.0), vec2(54.0, 28.0));
        // Clear of the doorway's frame, wherever the arch is that wide.
        let off = off.max(self.arch + self.pick(24.0, 15.0) + size.x / 2.0 + self.pick(10.0, 8.0));
        Rect::from_center_size(pos2(self.cx - off, self.yb - self.pick(36.0, 27.0)), size)
    }

    /// Where a chip of the rack dragged onto the Walrus tips him.
    pub fn tip_zone(&self) -> Rect {
        let (w, h) = self.pick((200.0, 140.0), (130.0, 92.0));
        Rect::from_min_size(pos2(self.cx - w / 2.0, self.yb - h - 6.0), vec2(w, h))
    }

    /// How far inside the felt's edge `p` is, in units; below nothing: off it.
    pub fn on_felt(&self, p: Pos2) -> f32 {
        let across = (p.x - self.cx).abs();
        if !self.long {
            let far = vec2(across / self.rx, (p.y - self.cy).max(0.0) / self.ry).length();
            // `ice::outline`: its two far corners are round as well.
            let (high, r) = (self.cy - self.yb, (self.cy - self.yb).min(46.0));
            let corner = vec2((across - self.rx + r).max(0.0) / r, (self.cy - p.y).max(0.0) / high).length();
            let round = if across > self.rx - r { (1.0 - corner) * r } else { f32::INFINITY };
            return (p.y - self.yb).min((1.0 - far) * self.rx.min(self.ry)).min(round);
        }
        // `ice::long_outline`, whose corners are rounder at the bottom.
        let foot = self.vh - self.pick(12.0, 8.0) - self.rim;
        let r = if p.y < (self.yb + foot) / 2.0 { 40.0 } else { self.pick(150.0, 96.0) };
        let half = vec2(self.rx, (foot - self.yb) / 2.0);
        let out = vec2(across, (p.y - (self.yb + foot) / 2.0).abs()) - half + Vec2::splat(r);
        r - out.max(Vec2::ZERO).length() - out.max_elem().min(0.0)
    }

    /// Where a headline's top middle stands: left of him, over the felt's rim,
    /// where no card, total or chip ever lies. (With friends it stood in the
    /// middle, on top of your cards.) At poker, in the middle.
    pub fn headline(&self) -> Pos2 {
        if self.poker.is_some() {
            pos2(self.cx, self.head)
        } else {
            pos2(self.cx - (self.rx * 0.8).min(self.pick(660.0, 420.0)), self.pick(96.0, 56.0))
        }
    }

    /// The top middle of the card a round ends on: the open felt under your
    /// bet, where the keys were.
    pub fn end_card(&self) -> Pos2 {
        pos2(self.cx, self.spot + self.r + self.pick(26.0, 12.0))
    }

    /// And of the parts alone, under the big counted number.
    pub fn end_parts(&self) -> Pos2 {
        pos2(self.cx, self.yb + self.pick(768.0 - 228.0 + 52.0, 520.0 - 146.0 + 36.0))
    }

    /// The board of printed rules: its middle's x, its top and its width.
    pub fn board(&self, friends: bool) -> (f32, f32, f32) {
        let mut x = self.pick(600.0_f32, 360.0).min(self.rx - self.pick(156.0, 93.0));
        let top = self.yb + if friends { self.pick(10.0, 8.0) } else { self.pick(104.0, 16.0) };
        if friends && self.narrow() && self.tall() {
            // The card box stands on the right: the rules go left of him.
            x = -(self.rx - 105.0);
        }
        (self.cx + x, top, self.pick(270.0, 172.0))
    }

    /// The type of the rules board: its first line's and the others'.
    pub fn board_type(&self) -> (f32, f32) {
        (self.label(self.pick(16.0, 11.5)), self.label(self.pick(13.0, 9.5)))
    }

    /// Where the solo table's rules board stands clear of `hands`: its own
    /// place, narrower, lifted over them, or under the bets. `None`: there is
    /// no room.
    /// (`hands`: their cards and the number on each, `labels::badge_room`.)
    pub fn board_clear(&self, hands: &[Rect]) -> Option<Rect> {
        let own = self.board_rect(false);
        let met = |area: Rect| hands.iter().filter(|h| h.expand(7.5).intersects(area)).copied().collect::<Vec<_>>();
        let over = met(own);
        if over.is_empty() {
            return Some(own);
        }
        let mut beside = own;
        beside.min.x = over.iter().map(|h| h.right() + 8.0).fold(own.left(), f32::max);
        // Over them it stands beside the card box, not on it.
        let top = over.iter().map(|h| h.top() - 8.0).fold(f32::MAX, f32::min) - own.height();
        let mut lifted = own.translate(vec2(0.0, top - own.top()));
        let shoe = super::shoe::bounds(self);
        if !self.shoeless && lifted.intersects(shoe) {
            lifted.min.x = shoe.right() + 4.0;
        }
        // It keeps off the rim up there. A little short of room, it is a little
        // smaller all round.
        let short = self.yb + self.pick(10.0, 8.0) - lifted.top();
        if (0.0..own.height() * 0.18).contains(&short) {
            lifted.min.y += short;
            lifted.min.x = lifted.min.x.max(lifted.max.x - own.width() * lifted.height() / own.height());
        }
        // The wider of the two: its words shrink with it.
        let fits = |area: &Rect| area.width() >= 125.0 && area.top() >= self.yb + self.pick(9.9, 7.9) && met(*area).is_empty();
        let up = [beside, lifted].into_iter().filter(fits).reduce(|a, b| if b.width() > a.width() { b } else { a });
        up.or_else(|| Some(self.board_low(own.size())).filter(|area| area.width() >= 125.0 && met(*area).is_empty()))
    }

    /// The rules board under the bets, over your buddy: where many hands leave
    /// it no room beside the card box.
    fn board_low(&self, size: Vec2) -> Rect {
        let gap = self.pick(14.0, 9.0);
        let (foot, buddy) = self.me(false);
        let top = (self.spot + self.r + 2.0 * gap).min(foot.y - buddy - gap - size.y);
        // Split pushes the others outward: the widest they get.
        let keys = self.moves(&[Move::Double, Move::Split, Move::Surrender, Move::Hit, Move::Stand]).iter().map(|k| k.right()).fold(self.cx, f32::max);
        // In from the felt's round corner.
        let edge = super::ice::long_outline(self, -8.0, 0.0);
        let mut right = self.cx + self.rx - 18.0;
        while right - size.x > keys + gap && !super::spot::inside(&edge, pos2(right, top + size.y)) {
            right -= 4.0;
        }
        // Short of room beside them it is narrower: its words shrink with it.
        Rect::from_min_max(pos2((right - size.x).max(keys + gap), top), pos2(right, top + size.y))
    }

    /// What the rules board covers, in units. It keeps off the card box: with
    /// friends it stands beside it, narrower, and otherwise below it.
    pub fn board_rect(&self, friends: bool) -> Rect {
        let (x, top, wide) = self.board(friends);
        let (head, small) = self.board_type();
        let tall = 1.3 * (head + 2.0 * small) / self.s + 2.0 * self.pick(7.0, 4.0) + 2.0 * self.pick(11.0, 7.0);
        let mut area = Rect::from_min_size(pos2(x - wide / 2.0, top), vec2(wide, tall));
        let shoe = super::shoe::bounds(self);
        let meets = area.left() < shoe.right() && area.right() > shoe.left() && area.top() < shoe.bottom() && area.bottom() > shoe.top();
        if !self.shoeless && meets {
            let left = shoe.right() + 4.0;
            // Room left between it and the rim.
            let mut right = (left + wide).min(self.cx + self.rx - 18.0);
            if right - left < 140.0 {
                right = (left + wide).min(self.cx + self.rx - 4.0);
            }
            if friends && right - left >= 130.0 {
                area.min.x = left;
                area.max.x = right;
            } else {
                area = area.translate(vec2(0.0, shoe.bottom() + 4.0 - area.top()));
            }
        }
        area
    }

    /// Everything a hand or a bet can cover, for tests.
    pub fn page(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(self.vw, self.vh))
    }
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;

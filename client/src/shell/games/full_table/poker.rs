//! Poker's table: the drawing's `layout()` and `place()`, number for number,
//! and the few things only it keeps. Everything is in the drawing's units.
//!
//! For its drawer, in the order of use:
//! - `Places::poker(rect)`; its own measures are in `Places::poker`.
//! - `Scene::begin` with `values(big_blind)`.
//! - `Places::poker_seat(0..=5)`, and the rects of what stands round a seat.
//! - `spot::your_ring`, `spot::seat_ring`; `rack::poker_key`, `rack::small_keys`.
//! - `toys::poker_stack`: your chips, which may be dropped into your ring.
//! - Chips: `Pile::Pot`, `Pile::Seat(i)`, `Pile::Bet(Place::Middle)` (yours);
//!   `Spot::Pot`, `Spot::Buddy(i)`, `Spot::Seat(i)`, `Spot::Walrus`, and
//!   `Flight::via(Spot::UnderCards / Spot::AboveCards)`.
//! - A chip dragged from the rack to your ring and your raise dragged off it
//!   are `Scene::drag`, with `(Place::Middle, spot::At::Ring)` for the ring.

use std::collections::HashMap;

use banada_core::blackjack::Card;
use eframe::egui::{pos2, vec2, Painter, Pos2, Rect, Vec2};

use super::{
    cards::{self, Cover},
    chips,
    draw::{self, Xf},
    flights::Pile,
    places::{Places, Spot},
    Scene,
};

/// The sizes of the drawing's three tables.
const BIG: Vec2 = vec2(1320.0, 900.0);
const SMALL: Vec2 = vec2(860.0, 620.0);
const TALL: Vec2 = vec2(600.0, 860.0);
/// Chips you can see in a pile that has grown; the pot is the highest.
const HIGH: usize = 20;

/// How much more than at Igloo 21 poker's chips count for: ten times as much
/// once the big blind is 100, when a raise in fives would take forever.
pub(in crate::shell::games) fn times(big_blind: u32) -> u32 {
    if big_blind >= 100 { 10 } else { 1 }
}

/// What the rack's chips are worth.
pub(in crate::shell::games) fn values(big_blind: u32) -> [u64; 5] {
    super::CHIPS.map(|v| u64::from(v * times(big_blind)))
}

/// How far words stay off the line round the felt.
const EDGE: f32 = 6.0;

/// The table's measures that only poker has.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Poker {
    /// Higher than wide. `Places::small` is true then too.
    pub tall: bool,
    /// The shared cards: their top, a card's width and the gap.
    pub board: f32,
    pub bw: f32,
    pub bgap: f32,
    /// The pot's middle and how wide its chips are.
    pub pot: f32,
    pub pot_d: f32,
    /// The headline's top.
    pub head: f32,
    /// Your two cards.
    pub mine: f32,
    pub cw: f32,
    pub cgap: f32,
    /// Your bet ring and its half width.
    pub ring: Pos2,
    pub r: f32,
    /// A chip of the rack and the way to the next.
    pub d: f32,
    pub gap: f32,
    /// The big keys' top and height.
    pub lo: f32,
    pub lo_h: f32,
    /// The "Hands" key's middle.
    pub hands: Pos2,
    /// The printed blinds and prizes: their top middle.
    pub print: Pos2,
    /// Your buddy's feet.
    pub me: Pos2,
    /// How low the buddies at the rim sit, upper and lower.
    pub side: [f32; 2],
    /// Mr. Walrus's words and "Ask Mr. Walrus": their top.
    pub line: f32,
    /// Your part of the felt, for your chips, and how wide one is there.
    pub felt: [Option<Rect>; 3],
    pub felt_d: f32,
}

/// One of the places round the table.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Seat {
    /// The buddy's feet.
    pub buddy: Pos2,
    /// The name's top middle.
    pub name: Pos2,
    /// The cards' top middle.
    pub cards: Pos2,
    /// The middle of the bet ring.
    pub bet: Pos2,
    /// The dealer button.
    pub puck: Pos2,
    /// What the buddy says: its top middle, or its foot when `above`.
    pub chat: Pos2,
    pub above: bool,
    /// How far open cards rise over closed ones.
    pub lift: f32,
}

impl Places {
    /// Poker's table in `rect`.
    pub fn poker(rect: Rect) -> Places {
        let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let fit = |k: Vec2| (w / k.x).min(h / k.y);
        let tall = fit(TALL) > fit(SMALL) && h > w;
        // The big table's smaller words need nine tenths of its size.
        let small = tall || fit(BIG) < 0.9;
        let shape = if tall { TALL } else if small { SMALL } else { BIG };
        let s = fit(shape).min(if small { 9.0 } else { 1.55 });
        let p = |big: f32, little: f32| if small { little } else { big };
        // Large, small, tall.
        let q = |a: f32, b: f32, c: f32| if tall { c } else { p(a, b) };
        let (vw, vh) = (w / s, h / s);
        let over = vh - shape.y;
        let e = over * q(0.3, 0.3, 0.1);
        let cx = vw / 2.0;
        let rx = (vw / 2.0 - p(52.0, 28.0)).min(p(940.0, 560.0));
        // Extra height is shared out: some above the table, some between the rows.
        let row = |a: f32, b: f32, c: f32| over * q(a, b, c);
        let bottom = vh - p(12.0, 8.0);
        let foot = bottom - p(24.0, 15.0) - 8.0;
        let yb = q(228.0, 146.0, 150.0) + e;
        let cy = yb + p(34.0, 24.0);
        let ring = pos2(cx - q(196.0, 126.0, 142.0), q(536.0, 336.0, 492.0) + row(0.47, 0.47, 0.3));
        let (r, rack, d) = (p(48.0, 33.0), q(708.0, 456.0, 715.0) + row(0.59, 0.59, 0.62), p(72.0, 47.0));
        let print = if tall {
            pos2(cx + 50.0, 592.0 + row(0.0, 0.0, 0.45))
        } else {
            pos2(cx + (rx - p(112.0, 90.0)).min(p(540.0, 330.0)), p(675.0, 440.0) + row(0.42, 0.42, 0.0))
        };
        let pot = q(424.0, 273.0, 350.0) + row(0.38, 0.38, 0.22);
        let me = if tall { pos2(cx + 218.0, 660.0 + row(0.0, 0.0, 0.55)) } else { pos2(print.x, p(841.0, 574.0) + row(0.8, 0.8, 0.0)) };
        let left = cx - rx + 8.0;
        let top = q(522.0, 352.0, 516.0) + row(0.3, 0.3, 0.28);
        // A tall table's top row is full once Leave game is in it, so the key
        // for the list stands in your column, over "Restack".
        let hands = if tall { pos2(left + 4.0 + 36.0, top - 22.0) } else { pos2(cx + p(196.0, 126.0), p(554.0, 351.0) + row(0.47, 0.47, 0.0)) };
        let step = rack - p(74.0, 52.0);
        let part = |right: f32, from: f32, to: f32| Some(Rect::from_min_max(pos2(left, from), pos2(right, to)));
        let (felt, felt_d) = if tall {
            ([part(ring.x - 58.0, top, step - 82.0), part(cx - 100.0, step - 82.0, step - 42.0), part(cx - 36.0, step - 42.0, step)], 38.0)
        } else {
            // Clear of the dealer button and of your chips' number.
            let wide = [part(ring.x - p(97.0, 68.0), top, step), part(cx - p(378.0, 240.0), top, foot), None];
            (wide, (p(66.0, 46.0) * 0.86).min((foot - top) / 6.3).round())
        };
        let own = Poker {
            tall,
            board: q(256.0, 168.0, 180.0) + e,
            bw: q(80.0, 50.0, 56.0),
            bgap: p(11.0, 7.0),
            pot,
            pot_d: p(64.0, 44.0),
            head: q(388.0, 245.0, 290.0) + row(0.38, 0.38, 0.17),
            mine: q(480.0, 303.0, 440.0) + row(0.47, 0.47, 0.3),
            cw: q(100.0, 63.0, 72.0),
            cgap: p(10.0, 6.0),
            ring,
            r,
            d,
            gap: p(92.0, 60.0),
            lo: q(792.0, 524.0, 778.0) + row(0.68, 0.68, 0.72),
            lo_h: p(54.0, 40.0),
            hands,
            print,
            me,
            side: [q(568.0, 372.0, 392.0) + row(0.3, 0.3, 0.2), 535.0 + row(0.0, 0.0, 0.32)],
            // Clear of the top row, which is a big one in all but the smallest
            // windows.
            // In a tall window your chips stand over them, under the purse.
            line: q(84.0, if s > 1.1 { 55.0 } else { 48.0 }, 56.0) + e,
            felt,
            felt_d,
        };
        let title = own.pot - p(12.0, 9.0);
        Places {
            rect,
            s,
            small,
            vw,
            vh,
            cx,
            e,
            yb,
            rx,
            cy,
            ry: bottom - cy,
            rim: p(24.0, 15.0),
            arch: p(150.0, 96.0),
            arch_h: p(170.0, 108.0),
            title,
            clock: title + p(38.0, 26.0),
            rack,
            rack_d: d,
            chips: super::RACK,
            print: print.y,
            spot: ring.y,
            r,
            dealer_y: own.board,
            dealer_w: own.bw,
            head: own.head,
            mine_y: own.mine,
            mine_w: own.cw,
            act: own.lo,
            wal: p(0.56, 0.36),
            // Its foot. Higher than in the drawing, where a shared card that
            // rises touched it; a tall table has that room, and needs what is
            // over the box for Mr. Walrus's words.
            shoe: pos2(cx + q(261.0, 158.0, 152.0), yb - q(15.0, 7.0, -1.0)),
            purse: pos2(vw - p(170.0, 110.0), p(60.0, 36.0)),
            shoeless: false,
            long: true,
            crowd: false,
            poker: Some(own),
            longest: 5,
        }
    }

    /// Poker's measures. Only for a table made by `Places::poker`.
    fn own(&self) -> Poker {
        self.poker.expect("a poker table")
    }

    /// Places 0 to 4, clockwise from your left, and 5: where your own hand
    /// would be, for watching a full table.
    pub fn poker_seat(&self, at: usize) -> Seat {
        let own = self.own();
        let (tall, cx, rx, yb) = (own.tall, self.cx, self.rx, self.yb);
        let p = |big: f32, little: f32| self.pick(big, little);
        if at >= 5 {
            let buddy = pos2(own.ring.x - p(120.0, 84.0), own.ring.y + p(30.0, 20.0));
            return Seat {
                buddy,
                name: buddy + vec2(0.0, p(12.0, 8.0)),
                cards: pos2(cx, own.mine),
                bet: own.ring,
                puck: own.ring - vec2(p(76.0, 52.0), p(44.0, 30.0)),
                chat: buddy - vec2(0.0, p(104.0, 64.0)),
                above: true,
                lift: 0.0,
            };
        }
        let d = if at < 2 { -1.0 } else { 1.0 };
        let rim = match at {
            0 | 3 if tall => Some(0),
            4 => Some(usize::from(tall)),
            _ => None,
        };
        if let Some(rim) = rim {
            let (x, y) = (cx + d * (rx - p(58.0, 38.0)), own.side[rim]);
            let (x2, low) = (x - d * p(130.0, 70.0), y + p(66.0, 38.0));
            return Seat {
                buddy: pos2(x, y),
                name: pos2(x, y + p(6.0, 4.0)),
                cards: pos2(x2, y - p(70.0, 47.0)),
                bet: pos2(x2, low),
                puck: pos2(x2 - p(52.0, 37.0), low),
                // Words go where nothing else lies: beside the cards, as the
                // print is under the ring, or in a tall window under the name.
                chat: if tall { pos2(x, y + 36.0) } else { pos2(x2, y - p(54.0, 40.0)) },
                above: false,
                lift: p(12.0, 8.0),
            };
        }
        // Even gaps from the shared cards to the rim.
        let be = p(290.0, 185.0);
        let out = if tall { rx - 52.0 } else { be + (rx - be) * if at == 1 || at == 2 { 0.27 } else { 0.78 } };
        let (x, y) = (cx + d * out, yb + p(176.0, 122.0));
        Seat {
            buddy: pos2(x, yb - p(4.0, 2.0)),
            name: pos2(x, yb + p(106.0, 71.0)),
            cards: pos2(x, yb + p(18.0, 11.0)),
            bet: pos2(x, y),
            puck: pos2(x - p(52.0, 37.0), y),
            chat: pos2(x, y + p(38.0, 27.0)),
            above: false,
            lift: p(7.0, 3.0),
        }
    }

    /// Where a buddy's chips come from and its winnings go: its middle.
    pub(super) fn poker_home(&self, at: usize) -> Pos2 {
        self.poker_seat(at).buddy - vec2(0.0, self.pick(40.0, 24.0))
    }

    /// The box of a buddy's picture, its feet at `seat.buddy`; `paint_buddy`
    /// takes `poker_painted` of it.
    pub fn seat_picture(&self, at: usize) -> Rect {
        let (seat, wide) = (self.poker_seat(at), self.pick(114.0, 68.0));
        // Where the name comes at once under the feet, it stands higher, so
        // that no paw or tail lies on the name.
        let lift = if seat.name.y - seat.buddy.y < wide / 4.0 { self.pick(10.0, 7.0) } else { 0.0 };
        picture(seat.buddy - vec2(0.0, lift), wide)
    }

    /// How far left and right a buddy's words may go. On a wide table the last
    /// one along the top (and the one before, for it) stops short of the buddy at the side, and that one's
    /// end beside its cards.
    pub fn chat_sides(&self, at: usize) -> (f32, f32) {
        let right = match at {
            2 if !self.own().tall => self.seat_picture(4).left() - self.pick(118.0, 90.0),
            3 if !self.own().tall => self.seat_picture(4).left(),
            4 if !self.own().tall => self.seat_cards(4, false)[0].left() - self.pick(12.0, 8.0),
            _ => self.cx + self.rx - EDGE,
        };
        (self.cx - self.rx + EDGE, right)
    }

    /// Your own buddy's words: where they start and where they end at most.
    /// Beside it, or in a tall window under the print.
    pub fn my_words(&self) -> (Pos2, (f32, f32)) {
        let right = if self.own().tall { self.small_keys()[3].left() - 4.0 } else { self.my_picture().left() - 4.0 };
        // Off the Raise key: in a narrow window a long one starts there and
        // ends in the air round the picture.
        let left = if self.own().tall { self.cx - self.rx + EDGE } else { self.move_keys()[2].right() + 3.0 };
        let y = if self.own().tall { self.print_box().bottom() + 4.0 } else { self.my_picture().center().y - 16.0 };
        (pos2(right, y), (left, right))
    }

    /// What no buddy's words may lie on, whoever has the dealer button and
    /// whether hands are open or not.
    fn chat_shuns(&self) -> Vec<Rect> {
        let p = |big: f32, little: f32| self.pick(big, little);
        let mut all: Vec<Rect> = (0..5).flat_map(|i| {
            let tag = Rect::from_center_size(self.seat_tag(i, false, true), vec2(p(104.0, 72.0), p(24.0, 17.0)));
            let [a, b] = self.seat_cards(i, true);
            let [c, d] = self.seat_cards(i, false);
            [self.seat_picture(i).shrink(p(6.0, 4.0)), self.seat_name(i), self.seat_ring_box(i), tag, a, b, c, d]
        }).collect();
        all.extend((0..5).map(Some).chain([None]).map(|k| self.puck(k).expand(2.0)));
        all.extend((0..5).map(|k| self.board_card(k)));
        all.extend((0..2).map(|c| self.my_card(c)));
        all.extend(self.small_keys());
        all.extend(self.move_keys());
        let (chips, words) = self.pot_row(p(100.0, 70.0), true);
        all.push(Rect::from_min_max(chips - Vec2::splat(self.own().pot_d / 2.0), pos2(words + p(100.0, 70.0), chips.y + self.own().pot_d / 2.0)));
        all.extend([self.your_ring_box(), self.print_box(), self.hands_key(), self.my_picture().shrink2(vec2(self.my_picture().width() * 0.12, 0.0))]);
        all
    }

    /// Where the words of the buddy at `at` (`None`: yours) go, at their
    /// usual place, or where that is taken the nearest free one. `sizes`: how
    /// large they are as usual, and over more lines.
    /// `said`: what others are saying just now.
    pub fn chat_box(&self, at: Option<usize>, sizes: &[Vec2], said: &[Rect]) -> Rect {
        let (mid, above, (left, right)) = match at {
            Some(at) => (self.poker_seat(at).chat, self.poker_seat(at).above, self.chat_sides(at)),
            None => (self.my_words().0, false, self.my_words().1),
        };
        let size = sizes[0];
        let y = if above { mid.y - size.y } else { mid.y };
        let usual = Rect::from_min_size(pos2((mid.x - size.x / 2.0).min(right - size.x).max(left), y), size);
        let Some(at) = at.filter(|&at| at < 5) else { return usual };
        let mut taken = self.chat_shuns();
        taken.extend_from_slice(said);
        let free = |r: Rect, air: f32| {
            let r = r.expand(air);
            !taken.iter().any(|t| { let both = t.intersect(r); both.width() > 0.0 && both.height() > 0.0 })
        };
        if free(usual, -1.0) {
            return usual;
        }
        // The result stands here when most of them speak.
        let p = |big: f32, little: f32| self.pick(big, little);
        let head = Rect::from_center_size(self.headline() + vec2(0.0, p(36.0, 24.0)), 2.0 * vec2(p(230.0, 135.0), p(44.0, 30.0)));
        let far = |a: Rect, b: Rect| vec2((a.left() - b.right()).max(b.left() - a.right()).max(0.0), (a.top() - b.bottom()).max(b.top() - a.bottom()).max(0.0)).length();
        let mine = self.seat_picture(at).union(self.seat_name(at).with_min_x(self.seat_picture(at).left()).with_max_x(self.seat_picture(at).right()));
        let (step, air) = (4.0, self.pick(6.0, 4.0));
        let mut best = (f32::INFINITY, usual);
        for (more, &size) in sizes.iter().enumerate() {
            let sides = (self.cx - self.rx + EDGE, self.cx + self.rx - EDGE - size.x);
            let mut y = (mine.top() - 130.0).max(self.yb + EDGE);
            while y < mine.bottom() + 130.0 {
                let mut x = sides.0.max(mine.left() - size.x - 110.0);
                while x <= sides.1.min(mine.right() + 110.0) {
                    let r = Rect::from_min_size(pos2(x, y), size);
                    let away = far(r, mine);
                    // Nearer to somebody else, they would seem to say it.
                    let theirs = (0..5).any(|k| k != at && far(r, self.seat_picture(k)) < away + 4.0);
                    let cost = 25.0 * more as f32 + 3.0 * away + 0.5 * (r.center() - usual.center()).length() + if theirs { 200.0 } else { 0.0 };
                    if cost < best.0 && free(r, air) && !head.intersects(r) {
                        best = (cost, r);
                    }
                    x += step;
                }
                y += step;
            }
        }
        best.1
    }

    /// Your own buddy's picture (it looks to the left).
    pub fn my_picture(&self) -> Rect {
        picture(self.own().me, self.pick(96.0, 68.0))
    }

    /// Where `paint_buddy` stands the buddy of a picture's box, and its size.
    pub fn poker_painted(&self, picture: Rect) -> (Pos2, f32) {
        let b = picture.width();
        (pos2(picture.center().x, picture.top() + 0.96 * b), 0.76 * b)
    }

    /// The name and chips under a buddy.
    pub fn seat_name(&self, at: usize) -> Rect {
        // The drawing's box is 120 wide, but the small table's seats stand
        // closer than that.
        let (name, w) = (self.poker_seat(at).name, self.pick(120.0, 108.0));
        Rect::from_min_size(name - vec2(w / 2.0, 0.0), vec2(w, self.pick(39.0, 32.0)))
    }

    /// The box of the ring round a seat's bet.
    pub fn seat_ring_box(&self, at: usize) -> Rect {
        let r = self.pick(44.0, 32.0) * 0.72;
        Rect::from_center_size(self.poker_seat(at).bet, vec2(2.0 * r, 1.74 * r))
    }

    /// Your ring's box.
    pub fn your_ring_box(&self) -> Rect {
        let own = self.own();
        Rect::from_center_size(own.ring, vec2(2.0 * own.r, 1.74 * own.r))
    }

    /// How wide a seat's open card is: as large as fits between the paws at the
    /// far edge and the tag over the name.
    fn open_card(&self) -> f32 {
        self.pick(46.0, 30.0)
    }

    /// The middle of what leaving costs, over the key that leaves: under it is
    /// the table's edge.
    pub fn leave_note(&self) -> Pos2 {
        let key = self.move_keys()[2];
        pos2(key.center().x, key.top() - self.pick(16.0, 12.0))
    }

    /// A seat's two cards; `open`: face up, larger and side by side.
    pub fn seat_cards(&self, at: usize, open: bool) -> [Rect; 2] {
        let seat = self.poker_seat(at);
        let w = if open { self.open_card() } else { self.pick(44.0, 29.0) };
        let step = if open { w + self.pick(5.0, 3.0) } else { w * 0.62 };
        let left = seat.cards.x + if open { self.open_aside(at) } else { 0.0 } - (w + step) / 2.0;
        let top = seat.cards.y - if open { seat.lift } else { 0.0 };
        [0.0, 1.0].map(|c| Rect::from_min_size(pos2(left + c * step, top), vec2(w, w * 1.4)))
    }

    /// The middle of a seat's tag ("Fold", "Two pair"): under its cards.
    pub fn seat_tag(&self, at: usize, folded: bool, open: bool) -> Pos2 {
        let seat = self.poker_seat(at);
        let down = match () {
            _ if folded => self.pick(30.0, 20.0),
            _ if open => self.open_card() * 1.4 - seat.lift + self.pick(16.0, 11.0),
            _ => self.pick(62.0, 41.0),
        };
        seat.cards + vec2(if open { self.open_aside(at) } else { 0.0 }, down)
    }

    /// How far open cards move over from a buddy that stands beside them, so
    /// that no tail or wing touches the wider pair.
    fn open_aside(&self, at: usize) -> f32 {
        let seat = self.poker_seat(at);
        let across = seat.cards.x - seat.buddy.x;
        if at >= 5 || across.abs() < 1.0 {
            return 0.0;
        }
        let half = self.open_card() + self.pick(5.0, 3.0) / 2.0;
        let clear = self.seat_picture(at).width() / 2.0 + self.pick(8.0, 6.0) + half;
        across.signum() * (clear - across.abs()).max(0.0)
    }

    /// The widest that words centred over a seat's buddy may be: a buddy at
    /// the rim's side has little room on the felt.
    pub fn seat_note_wide(&self, at: usize) -> f32 {
        let (seat, picture) = (self.poker_seat(at), self.seat_picture(at));
        let wide = self.seat_name(at).width().max(picture.width() * 1.2);
        let beside = at < 5 && (seat.cards.x - seat.buddy.x).abs() >= 1.0;
        if beside { wide.min(2.0 * (self.rx - 6.0 - (seat.buddy.x - self.cx).abs())) } else { wide }
    }

    /// The dealer button at a seat; `None`: yours.
    pub fn puck(&self, seat: Option<usize>) -> Rect {
        let c = match seat {
            Some(at) => self.poker_seat(at).puck,
            // In a tall window the "Hands" key is beside your ring: then it
            // lies over the ring's right shoulder, clear of your seconds.
            None if self.own().tall => {
                let (own, out) = (self.own(), self.pick(13.0, 9.5) + 6.0);
                own.ring + vec2(0.7 * (own.r + out), -0.7 * (0.87 * own.r + out))
            }
            None => self.own().ring - vec2(self.pick(76.0, 52.0), 0.0),
        };
        Rect::from_center_size(c, Vec2::splat(self.pick(26.0, 19.0)))
    }

    /// Shared card `k`, 0 to 4, or its empty slot.
    pub fn board_card(&self, k: usize) -> Rect {
        let own = self.own();
        let left = self.cx - (5.0 * own.bw + 4.0 * own.bgap) / 2.0;
        Rect::from_min_size(pos2(left + k as f32 * (own.bw + own.bgap), own.board), vec2(own.bw, own.bw * 1.4))
    }

    /// How far a shared card that counts rises out of the row.
    pub fn board_rise(&self) -> f32 {
        self.pick(8.0, 5.0)
    }

    /// Your card 0 or 1.
    pub fn my_card(&self, c: usize) -> Rect {
        let own = self.own();
        let left = self.cx - own.cw - own.cgap / 2.0;
        Rect::from_min_size(pos2(left + c as f32 * (own.cw + own.cgap), own.mine), vec2(own.cw, own.cw * 1.4))
    }

    /// The middle of what your cards make ("Pair of kings").
    pub fn makes(&self) -> Pos2 {
        let own = self.own();
        pos2(self.cx, own.mine + own.cw * 1.4 + self.pick(20.0, 14.0))
    }

    /// The pot's chips and its number, centred as one: where the chips lie and
    /// where the words' left edge is. `words` units wide; `chips`: any lie there.
    pub fn pot_row(&self, words: f32, chips: bool) -> (Pos2, f32) {
        let own = self.own();
        let d = if chips { own.pot_d } else { 0.0 };
        let gap = if chips { self.pick(12.0, 8.0) } else { 0.0 };
        let left = self.cx - (d + gap + words) / 2.0;
        (pos2(left + d / 2.0, own.pot), left + d + gap)
    }

    /// "Your 40 chips", under your ring: its top middle.
    pub fn my_chips(&self) -> Pos2 {
        let own = self.own();
        own.ring + vec2(0.0, if own.tall { 33.0 } else { self.pick(52.0, 36.0) })
    }

    /// The seconds left to you, over your ring.
    pub fn my_seconds(&self) -> Rect {
        let own = self.own();
        Rect::from_min_size(own.ring - vec2(self.pick(15.0, 11.0), own.r + self.pick(26.0, 18.0)), vec2(30.0, 22.0))
    }

    /// The printed blinds and prizes.
    pub fn print_box(&self) -> Rect {
        let (own, w) = (self.own(), self.pick(198.0, 160.0));
        Rect::from_min_size(pos2(own.print.x - w / 2.0, own.print.y), vec2(w, self.pick(76.0, 66.0)))
    }

    /// The "Hands" key.
    pub fn hands_key(&self) -> Rect {
        // Narrower in a tall window, where your ring is right beside it.
        let own = self.own();
        let w = if own.tall { 72.0 } else { self.pick(108.0, 78.0) };
        Rect::from_min_size(own.hands - vec2(w / 2.0, self.pick(20.0, 15.0)), vec2(w, self.pick(38.0, 29.0)))
    }

    /// An empty chair's figure.
    pub fn open_seat(&self, at: usize) -> Rect {
        let w = self.pick(74.0, 48.0);
        Rect::from_min_size(self.poker_seat(at).buddy - vec2(w / 2.0, w), Vec2::splat(w))
    }

    /// Fold, Call, Raise.
    pub fn move_keys(&self) -> [Rect; 3] {
        let own = self.own();
        let (w, g) = (self.pick(188.0, 132.0), self.pick(10.0, 8.0));
        let x = self.cx - (3.0 * w + 2.0 * g) / 2.0;
        [0.0, 1.0, 2.0].map(|k| Rect::from_min_size(pos2(x + k * (w + g), own.lo), vec2(w, own.lo_h)))
    }

    /// Undo, Clear, ×2 left of the rack; Half, Pot, Max right of it.
    pub fn small_keys(&self) -> [Rect; 6] {
        let own = self.own();
        let end = 2.0 * own.gap + own.d / 2.0 + self.pick(34.0, 14.0);
        let (w, h) = (self.pick(96.0, 66.0), self.pick(34.0, 24.0));
        let step = h + self.pick(9.0, 6.0);
        [0, 1, 2, 3, 4, 5].map(|i| {
            let x = if i < 3 { self.cx - end - w } else { self.cx + end };
            Rect::from_min_size(pos2(x, self.rack - h / 2.0 + ((i % 3) as f32 - 1.0) * step), vec2(w, h))
        })
    }

    /// "Show my cards", in the big keys' row.
    pub fn show_key(&self) -> Rect {
        let w = self.pick(220.0, 160.0);
        Rect::from_min_size(pos2(self.cx - w / 2.0, self.act), vec2(w, self.own().lo_h))
    }

    /// A key that stands alone in the choices' place: "Leave seat".
    pub fn lone_key(&self) -> Rect {
        let all = self.choice_key(0, 1);
        all.expand2(vec2(self.pick(20.0, 17.0), 0.0))
    }

    /// How wide the words before a game may be: between the bet rings of the
    /// two nearest seats.
    pub fn lobby_wide(&self) -> f32 {
        self.pick(560.0, if self.own().tall { 330.0 } else { 440.0 })
    }

    /// "Skip ahead", once you have folded.
    pub fn skip_key(&self) -> Rect {
        let w = self.pick(200.0, 148.0);
        let min = pos2(self.cx - w / 2.0, self.act + self.pick(6.0, 5.0));
        Rect::from_min_size(min, vec2(w, self.pick(40.0, 30.0)))
    }

    /// Where the first chips of an empty stack come to lie: the near left corner
    /// of your felt.
    pub(super) fn first_chips(&self) -> Pos2 {
        let own = self.own();
        let felt = own.felt.into_iter().flatten().last().unwrap_or(self.print_box());
        felt.left_bottom() + vec2(own.felt_d, -own.felt_d)
    }

    /// Before a game: key `k` of the `all` side by side ("3 buddies").
    pub fn choice_key(&self, k: usize, all: usize) -> Rect {
        // Four have to pass between your chips and the print.
        let (w, g) = (self.pick(150.0, if all > 3 { 103.0 } else { 130.0 }), self.pick(12.0, 8.0));
        let n = all as f32;
        let x = self.cx - (n * w + (n - 1.0) * g) / 2.0 + k as f32 * (w + g);
        Rect::from_min_size(pos2(x, self.rack - self.pick(24.0, 18.0)), vec2(w, self.pick(48.0, 36.0)))
    }
}

/// Where the first-time lesson's own things are on the table: in the place of
/// the rack, its small keys and the print, which it leaves out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Teach {
    /// What your buddy says, beside it.
    pub talk: Rect,
    pub go: Rect,
    /// The row of dots, one a step.
    pub dots: Rect,
}

impl Places {
    /// Poker's table for the lesson: your buddy stands by its words.
    pub fn lesson(rect: Rect) -> (Places, Teach) {
        let mut places = Places::poker(rect);
        let own = places.own();
        let p = |big: f32, little: f32| places.pick(big, little);
        // Between the pill under your cards and the big keys, whose letters
        // stand a little above them.
        let low = own.lo - p(8.0, 7.0);
        let (from, high) = if own.tall { (places.rack - 52.0, 96.0) } else { (places.makes().y + p(14.0, 11.0), p(112.0, 86.0)) };
        // A little nearer to the keys: the pill has its own outline.
        let middle = from + high / 2.0 + (low - from - high) * if own.tall { 0.5 } else { 0.68 };
        let cx = places.cx + if own.tall { 186.0 } else { p(430.0, 312.0) };
        let me = picture(pos2(cx, 0.0), p(104.0, 68.0));
        let left = places.cx - if own.tall { places.rx - 12.0 } else { p(356.0, 236.0) };
        let talk = Rect::from_min_max(pos2(left, middle - high / 2.0), pos2(me.left() - p(10.0, 6.0), middle + high / 2.0));
        let (wide, dots) = (p(180.0, 136.0), vec2(p(120.0, 105.0), p(24.0, 21.0)));
        // In a tall window the big keys leave no room beside them.
        let go = if own.tall { Rect::from_min_size(pos2(cx - wide / 2.0, talk.top() - 96.0), vec2(wide, own.lo_h)) } else { Rect::from_min_size(pos2(cx - wide / 2.0, own.lo), vec2(wide, own.lo_h)) };
        // Under the button; where that would be the rim, in the corner of the
        // talk, whose last line is never that long.
        let dots = if own.tall { Rect::from_center_size(pos2(cx, go.bottom() + 18.0), dots) } else { Rect::from_min_size(talk.max - dots - vec2(p(12.0, 8.0), p(3.0, 0.5)), dots) };
        let me = pos2(cx, talk.bottom() - p(4.0, 6.0));
        places.poker = Some(Poker { me, ..own });
        (places, Teach { talk, go, dots })
    }
}

fn picture(feet: Pos2, b: f32) -> Rect {
    Rect::from_min_size(feet - vec2(b / 2.0, 0.91 * b), Vec2::splat(b))
}

impl Scene {
    /// Cards thrown in: a back on its way from `from` (units) to Mr. Walrus,
    /// `t` of the way (0 to 1), turning `turn` radians.
    pub fn muck(&self, painter: &Painter, places: &Places, from: Rect, t: f32, turn: f32) {
        let to = places.spot_at(Spot::Walrus);
        let rect = places.area(from);
        let shift = (to - from.center()) * (t * t) * places.s;
        let xf = Xf { shift, angle: turn * t, scale: Vec2::splat(1.0 - 0.3 * t), alpha: (2.5 * (1.0 - t)).min(1.0), ..Xf::about(rect.center()) };
        draw::paint(painter, cards::shapes(painter, rect, places.s, None, Cover::No, self.look.camo), xf);
    }
}

/// A card as a picture, in `rect` (points): the list of hands. `faint`: it
/// does not count.
pub(in crate::shell::games) fn small_card(painter: &Painter, places: &Places, rect: Rect, card: Card, faint: bool) {
    let mut painter = painter.clone();
    if faint {
        painter.multiply_opacity(0.34);
    }
    let s = rect.width() / 80.0;
    draw::paint(&painter, cards::shapes(&painter, rect, s.max(places.s * 0.3), Some(card), Cover::No, None), Xf::about(rect.center()));
}

/// The very chips that were put on a pile: more go on top, and what is taken
/// back comes off the top. Never changed into fewer, larger ones, so nothing
/// you laid disappears.
#[derive(Default)]
pub(super) struct Laid(HashMap<Pile, (u64, u64, Vec<usize>)>);

impl Laid {
    pub fn forget(&mut self, pile: Pile) {
        self.0.remove(&pile);
    }

    /// The chips of one pile go on top of another.
    pub fn join(&mut self, from: Pile, to: Pile) {
        let Some((of, n, list)) = self.0.remove(&from) else { return };
        let on = self.0.entry(to).or_default();
        if on.0 != of {
            *on = (of, 0, Vec::new());
        }
        on.1 += n;
        on.2.extend(list);
    }

    /// The chips of `pile`, which holds `amount`, from the bottom up.
    pub fn of(&mut self, pile: Pile, amount: u64, values: &[u64]) -> Vec<usize> {
        let least = values.first().copied().unwrap_or(1);
        let (of, had, list) = self.0.entry(pile).or_default();
        // Chips worth ten times as much: laid anew.
        if *of != least {
            (*of, *had) = (least, 0);
            list.clear();
        }
        if amount > *had {
            list.extend(chips::stack(amount - *had, values));
        } else if amount < *had {
            let mut left = *had;
            while left > amount {
                let Some(chip) = list.pop() else { break };
                left = left.saturating_sub(values[chip]);
            }
            if left < amount {
                list.extend(chips::stack(amount - left, values));
            }
        }
        *had = amount;
        list.drain(..list.len().saturating_sub(HIGH));
        list.clone()
    }
}

#[cfg(test)]
#[path = "poker_tests.rs"]
mod tests;

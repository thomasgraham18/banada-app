//! What moves on the friends' table: the chips that fly, what lies on each
//! pile at this moment, and the times of the drawing. Money is settled by
//! `poll`; this only shows it.

use banada_core::blackjack::SideKind;

use super::*;
use crate::shell::games::full_table::{
    Flight, Flights, Knock, Pile, Place as Ring, Places, Scene, Spot, Width,
};

/// From the result to Mr. Walrus paying, to his chips landing, and from a
/// chip leaving for the purse to its number counting up.
const PAY: f64 = 0.35;
const LANDED: f64 = 0.97;
const ARRIVES: f64 = 0.52;
/// How long a side bet's win is called out.
const CALLED: f64 = 1.7;

/// The colour of the ring where chips land: the top chip's.
const RINGS: [Color32; 3] = [
    Color32::from_rgb(0x5e, 0xf2, 0xc2),
    Color32::from_rgb(0xff, 0xb3, 0x6b),
    Color32::from_rgb(0xb4, 0x9c, 0xff),
];

fn ring_color(amount: u32) -> Color32 {
    let top = CHIPS
        .iter()
        .rposition(|c| amount.is_multiple_of(*c))
        .unwrap_or(0);
    RINGS[top]
}

/// Where a friend's chips and cards are: a seat of the four, or the middle
/// (the fifth, seen only when looking on).
pub(super) fn chip_spot(slot: Option<usize>) -> Spot {
    slot.map_or(Spot::Bet(Ring::Middle), |i| Spot::Seat(i as u8))
}

/// The round's end as it was first shown.
#[derive(Clone, Copy)]
struct End {
    round: u64,
    at: f64,
    /// Winnings stay a little longer before they go home.
    won: bool,
}

impl End {
    fn home(self) -> f64 {
        self.at + LANDED + if self.won { 0.9 } else { 0.5 }
    }
}

/// Your chips as they lie at this moment.
#[derive(Default, PartialEq, Debug)]
pub(super) struct Lying {
    /// The bet of each of your hands.
    pub hands: Vec<u32>,
    pub sides: [u32; 3],
    /// What each side bet won, once it is known that it did.
    pub won: [Option<u32>; 3],
    /// Where the side chips that are still there lie.
    pub row: [u32; 3],
    /// Draw again after so many seconds: something is about to move.
    pub wake: Option<f64>,
}

#[derive(Default)]
pub(super) struct Show {
    pub scene: Scene,
    /// Each seat's chips fly on their own, with their own village's words.
    theirs: [Flights; SEATS],
    /// The table has been seen once: what changes from now on flies.
    looked: bool,
    bare: bool,
    theirs_bet: [u32; SEATS],
    /// The round your hands' chips are of, and what lay on them.
    dealt: u64,
    hands: Vec<u32>,
    /// The round whose lost side bets have gone, and the call of a won one.
    sides_gone: u64,
    pub called: Option<(f64, String, String)>,
    end: Option<End>,
    walrus: (u64, usize, usize),
    /// The round each seat's lost chips have gone in, and since when its
    /// winners are happy.
    lost: [u64; SEATS],
    happy: Option<(u64, f64)>,
}

impl Show {
    pub fn begin(&mut self, now: f64, moves: bool) {
        self.scene.begin(now, moves, CHIPS.map(u64::from));
        for f in &mut self.theirs {
            (f.moves, f.values) = (moves, CHIPS.map(u64::from));
        }
    }

    pub fn now(&self) -> f64 {
        self.scene.now()
    }

    /// Since the page was opened on something that lay there already.
    pub fn watched(&self) -> bool {
        self.looked
    }

    /// The frame is drawn: from now on, changes move.
    pub fn done(&mut self, bare: bool) {
        (self.looked, self.bare) = (true, bare);
    }

    /// Have the winnings of this round reached the purse?
    pub fn home(&self, round: u64, now: f64) -> bool {
        self.end
            .is_some_and(|e| e.round == round && now >= e.home() + ARRIVES)
    }

    /// Mr. Walrus's arm goes out when he deals or draws.
    pub fn walrus_deals(&mut self, cloth: &Cloth, answer: &Answer) {
        let mine = answer
            .me
            .map_or(0, |i| cloth.hands[i].iter().map(Vec::len).sum());
        let now = (cloth.round, cloth.walrus, mine);
        let was = std::mem::replace(&mut self.walrus, now);
        if !self.looked || was == now {
            return;
        }
        let dealing = was.0 != now.0
            || answer.over && now.1 > was.1.max(2)
            || !answer.over && was.2 >= 2 && now.2 > was.2;
        if dealing {
            self.scene.play(Clip::Deal);
        }
    }

    /// Since when the winners of this round are happy.
    pub fn won_since(&mut self, round: u64) -> Option<f64> {
        let now = self.now();
        if self.happy.is_none_or(|h| h.0 != round) {
            // Seen only after the page was opened: nothing to be happy about.
            self.happy = Some((round, if self.looked { now } else { f64::NEG_INFINITY }));
        }
        self.happy.map(|h| h.1)
    }

    // ------------------------------------------------------------ Friends ---

    /// True the first time it is asked for this seat and round.
    pub fn lost_once(&mut self, seat: usize, round: u64) -> bool {
        std::mem::replace(&mut self.lost[seat], round) != round
    }

    /// What lies before a friend. `staked`: what they have down; `lost`: the
    /// round is over and it went to the Walrus.
    pub fn friend(
        &mut self,
        seat: usize,
        slot: Option<usize>,
        staked: u32,
        betting: bool,
        lost: bool,
    ) -> u32 {
        let was = std::mem::replace(&mut self.theirs_bet[seat], staked);
        let now = self.now();
        if betting && was == 0 && staked > 0 && self.looked {
            let from = slot.map_or(Spot::Me, |i| Spot::Buddy(i as u8));
            let flight = Flight::new(staked.into(), from, chip_spot(slot), now)
                .widths(Width::both(24.0), Width::SEAT)
                .onto(Pile::Seat(seat as u8));
            let lands = self.theirs[seat].fly(flight);
            self.scene.flights.knock(
                Pile::Seat(seat as u8),
                chip_spot(slot),
                Width::SEAT,
                ring_color(staked),
                lands,
            );
        }
        if lost {
            return 0;
        }
        self.theirs[seat].lying(Pile::Seat(seat as u8), staked.into(), now) as u32
    }

    /// A friend's lost chips go to the Walrus.
    pub fn friend_lost(&mut self, seat: usize, slot: Option<usize>, staked: u32) {
        let now = self.now();
        let flight = Flight::new(staked.into(), chip_spot(slot), Spot::Walrus, now)
            .widths(Width::SEAT, Width::both(26.0))
            .ms(520.0);
        self.theirs[seat].fly(flight);
    }

    /// The friends' chips in the air, each with their own words.
    pub fn paint_theirs(
        &mut self,
        ui: &egui::Ui,
        places: &Places,
        say: &dyn Fn(usize, u64) -> String,
    ) {
        let now = self.now();
        for (seat, f) in self.theirs.iter_mut().enumerate() {
            f.paint(ui.painter(), places, now, &|n| say(seat, n));
            if f.moving(now) {
                ui.ctx().request_repaint();
            }
        }
    }

    // --------------------------------------------------------------- Yours ---

    /// The bets changed by a click: what was added flies from `from`, what was
    /// taken off goes back to the rack.
    pub fn pressed(&mut self, before: (u32, [u32; 3]), after: (u32, [u32; 3]), from: Spot) {
        let now = self.now();
        let pairs = [(
            Pile::Bet(Ring::Middle),
            Spot::Bet(Ring::Middle),
            Width::BET,
            before.0,
            after.0,
        )]
        .into_iter()
        .chain((0..3).map(|i| {
            (
                Pile::Side(Ring::Middle, i as u8),
                Spot::Tab(Ring::Middle, i as u8),
                Width::SIDE,
                before.1[i],
                after.1[i],
            )
        }));
        for (pile, to, width, was, is) in pairs {
            if is > was {
                let leaves = match from {
                    Spot::Rack(_) => Width::RACK,
                    Spot::RackMiddle => Width::BACK,
                    _ => Width::both(40.0),
                };
                self.scene.flights.fly(
                    Flight::new((is - was).into(), from, to, now)
                        .widths(leaves, width)
                        .onto(pile),
                );
            } else if is < was {
                self.scene.flights.take_back(pile, now);
                self.scene.flights.fly(
                    Flight::new((was - is).into(), to, Spot::RackMiddle, now)
                        .widths(width, Width::BACK)
                        .ms(300.0),
                );
            }
        }
    }

    /// A new round's bets are open: the last bet is put back.
    pub fn put_back(&mut self, main: u32) {
        if self.looked && !self.bare && main > 0 {
            let flight = Flight::new(
                main.into(),
                Spot::Purse,
                Spot::Bet(Ring::Middle),
                self.now(),
            )
            .widths(Width::both(30.0), Width::BET)
            .onto(Pile::Bet(Ring::Middle));
            self.scene.flights.fly(flight);
        }
        self.hands.clear();
    }

    /// Where side bet `i` lies while `of` hands are played.
    pub fn side_spot(sides: &[u32; 3], i: usize, of: usize) -> (Spot, Width) {
        let slot = sides[..i].iter().filter(|n| **n > 0).count() as u8;
        let count = sides.iter().filter(|n| **n > 0).count() as u8;
        if of <= 1 {
            (Spot::SideRight { slot }, Width::SIDE)
        } else {
            (
                Spot::SideUnder {
                    from: 0,
                    hands: of as u8,
                    of: of as u8,
                    slot,
                    count,
                },
                Width::UNDER,
            )
        }
    }

    /// Your chips in a hand: they move to the pile line with the deal, more
    /// comes from the purse, lost side bets go with the first cards, and at the
    /// end the Walrus takes or pays and all of it goes home.
    pub fn yours(
        &mut self,
        answer: &Answer,
        chair: &Chair,
        cloth: &Cloth,
        ended: bool,
        amount: &dyn Fn(u32) -> String,
    ) -> Lying {
        let now = self.now();
        let bet = if chair.bet > 0 {
            chair.bet
        } else {
            chair.past_bet
        };
        let of = chair.hands.len();
        let chosen = words::side_chips(&chair.sides);
        let full: Vec<u32> = chair
            .hands
            .iter()
            .map(|h| bet * if h.doubled { 2 } else { 1 })
            .collect();
        let lies = answer.me.is_some_and(|seat| cloth.lies(answer, seat));

        // The deal, and what was added since.
        let new = self.dealt != answer.round;
        if new {
            (self.dealt, self.hands, self.called) = (answer.round, Vec::new(), None);
        }
        if self.looked && !answer.over {
            for (h, &n) in full.iter().enumerate() {
                let was = self.hands.get(h).copied().unwrap_or(0);
                let onto = Pile::Hand(h as u8);
                let spot = Spot::Hand {
                    hand: h as u8,
                    of: of as u8,
                };
                if new && h == 0 && self.bare {
                    self.scene.flights.fly(
                        Flight::new(n.into(), Spot::Bet(Ring::Middle), spot, now)
                            .onto(onto)
                            .knock(Knock::None)
                            .ms(260.0),
                    );
                } else if !new && n > was {
                    let flight = Flight::new((n - was).into(), Spot::Purse, spot, now)
                        .widths(Width::both(30.0), Width::hand(of))
                        .onto(onto)
                        .ms(520.0);
                    self.scene.flights.fly(flight);
                }
            }
            if new && self.bare {
                for i in (0..3).filter(|&i| chosen[i] > 0) {
                    let (to, width) = Show::side_spot(&chosen, i, of);
                    let flight = Flight::new(
                        chosen[i].into(),
                        Spot::Tab(Ring::Middle, i as u8),
                        to,
                        now + 0.06 * i as f64,
                    )
                    .widths(Width::SIDE, width)
                    .onto(Pile::Side(Ring::Middle, i as u8))
                    .knock(Knock::None)
                    .ms(320.0);
                    self.scene.flights.fly(flight);
                }
            }
        }
        self.hands = full.clone();

        // Side bets are settled by the first cards.
        let settled = lies && cloth.walrus >= 1 && !chair.hands.is_empty();
        if settled && self.sides_gone != answer.round {
            self.sides_gone = answer.round;
            if self.looked {
                for (i, side) in SideKind::ALL.iter().enumerate() {
                    let Some(side) = chair.sides.iter().find(|s| s.kind == *side && s.chips > 0)
                    else {
                        continue;
                    };
                    let (at, width) = Show::side_spot(&chosen, i, of);
                    if side.pays == 0 {
                        self.scene.flights.fly(
                            Flight::new(side.chips.into(), at, Spot::Walrus, now + 0.07 * i as f64)
                                .widths(width, width.times(0.6))
                                .ms(520.0),
                        );
                    } else {
                        let kept: [u32; 3] = std::array::from_fn(|j| {
                            if chair
                                .sides
                                .iter()
                                .any(|s| s.kind == SideKind::ALL[j] && s.pays == 0)
                            {
                                0
                            } else {
                                chosen[j]
                            }
                        });
                        let (at, width) = Show::side_spot(&kept, i, of);
                        self.scene.flights.knock(
                            Pile::Side(Ring::Middle, i as u8),
                            at,
                            width,
                            RINGS[0],
                            now,
                        );
                    }
                }
                self.called = words::side_head(&chair.sides, ended, amount)
                    .map(|(title, line)| (now + CALLED, title, line));
            }
        }

        // Those that lost leave their places to the rest.
        let alive: [u32; 3] = std::array::from_fn(|i| {
            if settled
                && chair
                    .sides
                    .iter()
                    .any(|s| s.kind == SideKind::ALL[i] && s.pays == 0)
            {
                0
            } else {
                chosen[i]
            }
        });
        let back: Vec<u32> = chair
            .hands
            .iter()
            .map(|h| words::comes_back(bet, h))
            .collect();
        let wins: [u32; 3] = SideKind::ALL.map(|k| {
            chair
                .sides
                .iter()
                .find(|s| s.kind == k)
                .map_or(0, |s| s.chips * words::pays_said(s, ended))
        });
        if ended && self.end.is_none_or(|e| e.round != answer.round) {
            let won = back.iter().zip(&full).any(|(b, f)| b > f) || wins.iter().any(|w| *w > 0);
            let end = End {
                round: answer.round,
                at: now,
                won,
            };
            self.end = Some(end);
            self.called = None;
            let count = back.len();
            for (h, (&b, &f)) in back.iter().zip(&full).enumerate() {
                let spot = Spot::Hand {
                    hand: h as u8,
                    of: count as u8,
                };
                let width = Width::hand(count);
                if b < f {
                    self.scene.flights.fly(
                        Flight::new((f - b).into(), spot, Spot::Pay, now + PAY)
                            .widths(width, width.times(0.5))
                            .ms(560.0),
                    );
                } else if b > f {
                    self.scene.flights.fly(
                        Flight::new((b - f).into(), Spot::Pay, spot, now + PAY)
                            .widths(width.times(0.5), width)
                            .onto(Pile::Hand(h as u8))
                            .knock(Knock::Mint)
                            .ms(620.0),
                    );
                }
                if b > 0 {
                    self.scene.flights.fly(
                        Flight::new(b.into(), spot, Spot::Purse, end.home())
                            .widths(width, Width::both(26.0))
                            .ms(620.0),
                    );
                }
            }
            for i in (0..3).filter(|&i| wins[i] > 0) {
                let (at, width) = Show::side_spot(&alive, i, count);
                let paid = Flight::new(
                    wins[i].into(),
                    Spot::Pay,
                    at,
                    now + PAY + 0.14 + 0.12 * i as f64,
                )
                .widths(Width::both(24.0), width)
                .onto(Pile::Side(Ring::Middle, i as u8))
                .knock(Knock::Mint)
                .ms(620.0);
                self.scene.flights.fly(paid);
                let home = Flight::new(
                    (chosen[i] + wins[i]).into(),
                    at,
                    Spot::Purse,
                    end.home() + 0.08 * i as f64,
                )
                .widths(width, Width::both(22.0))
                .ms(620.0);
                self.scene.flights.fly(home);
            }
        }
        let end = self.end.filter(|e| e.round == answer.round && ended);
        let paying = end.is_some_and(|e| now >= e.at + PAY);
        let gone = end.is_some_and(|e| now >= e.home());

        let mut lying = Lying {
            hands: if paying { back } else { full },
            row: alive,
            ..Lying::default()
        };
        for i in 0..3 {
            lying.sides[i] = if alive[i] == 0 {
                0
            } else {
                alive[i] + if paying { wins[i] } else { 0 }
            };
            // What it won is told under the chips until they are paid.
            lying.won[i] = (settled && wins[i] > 0 && !paying).then_some(wins[i]);
        }
        if gone {
            lying = Lying::default();
            lying.hands.resize(of, 0);
        }
        if let Some(end) = end.filter(|e| now < e.home() + ARRIVES) {
            // Wakes for the next step even when nothing flies.
            let next = [end.at + PAY, end.home(), end.home() + ARRIVES]
                .into_iter()
                .find(|t| *t > now);
            lying.wake = next.map(|next| next - now);
        }
        lying
    }
}

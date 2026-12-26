//! What moves on the friends' table: the chips that fly, what lies on each
//! pile at this moment, and the times of the drawing. Money is settled by
//! `poll`; this only shows it.

use crate::shell::games::full_table::habit;
use banada_core::blackjack::{Side, SideKind, MAX_BET};
use banada_ui::feel::Blow;

use super::*;
use crate::services::igloo_sound;
use crate::shell::games::{
    cards::{solo::HUGE_STANDS, SIDE_LINGERS, STANDS as COUNT_STANDS},
    full_table::{count, Flight, Flights, HandAt, Knock, Paid, Pile, Place as Ring, Places, Scene, Spot, Tally, Width},
};

/// From the result to Mr. Walrus paying, to his chips landing, and from a
/// chip leaving for the purse to its number counting up.
const PAY: f64 = 0.35;
const LANDED: f64 = 0.97;
const ARRIVES: f64 = 0.52;
/// How long a side bet's win is called out.
const CALLED: f64 = 1.7 + SIDE_LINGERS;
/// A side bet's counted number stays for its hit, and no longer: your move may
/// be next.
const HIT: f64 = 0.42;

/// The colour of the ring where chips land: the top chip's.
const RINGS: [Color32; 5] = [Color32::from_rgb(0x5e, 0xf2, 0xc2), Color32::from_rgb(0x6f, 0xc3, 0xff), Color32::from_rgb(0xff, 0xb3, 0x6b), Color32::from_rgb(0xff, 0x7f, 0xc0), Color32::from_rgb(0xb4, 0x9c, 0xff)];

fn ring_color(amount: u32) -> Color32 {
    let top = CHIPS.iter().rposition(|c| amount.is_multiple_of(*c)).unwrap_or(0);
    RINGS[top]
}

/// Where a friend's chips and cards are: a seat of the four, or the middle
/// (the fifth, seen only when looking on).
pub(super) fn chip_spot(slot: Option<usize>) -> Spot {
    slot.map_or(Spot::Bet(Ring::Middle), |i| Spot::Seat(i as u8))
}

/// Where hand `h` of your `of` stands: you have the middle place.
pub(super) fn my_hand(h: usize, of: usize) -> HandAt {
    let of = of.max(1) as u8;
    HandAt { place: Ring::Middle, h: h as u8, k: of, places: 1, count: of, i: h as u8 }
}

/// The round's end as it was first shown.
struct End {
    round: u64,
    at: f64,
    /// When the chips leave for home: for a counted win not known until its
    /// last hit.
    home: f64,
    /// Your win is counted up, and whether its number is the big one.
    counted: bool,
    numbered: bool,
    /// The count's last hit.
    landed: Option<f64>,
    /// The chips still to leave for home (`None`: they have), and where the blackjacks lie that
    /// burst with the last hit.
    goes: Option<Vec<Goes>>,
    bursts: Vec<Spot>,
}

/// Chips that lie on the table until they go home.
struct Goes {
    chips: u32,
    says: Option<banada_core::shells::Shells>,
    at: Spot,
    width: Width,
    to: Width,
    after: f64,
}

/// The side bets counted up after the first cards, of `Cloth::round`.
struct Sides {
    round: u64,
    chips: [u32; 3],
    /// Its number is up.
    standing: bool,
    /// When that goes, once it has landed.
    until: Option<f64>,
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
    sides: Option<Sides>,
    walrus: (u64, usize, usize),
    /// The round he looked under his card in, and since when.
    peek: Option<(u64, Option<(f64, f64)>)>,
    /// The round each seat's lost chips have gone in, and since when its
    /// winners are happy.
    lost: [u64; SEATS],
    happy: Option<(u64, f64)>,
}

/// Is there a move you have yet to make?
pub(super) fn to_pick(answer: &Answer, chair: &Chair) -> bool {
    !chair.ready && !chair.hands.is_empty() && (chair.asks || answer.phase == Phase::Picking && chair.active().is_some())
}

/// Is this side bet gone? Bust is only known once the round has `ended`.
fn lost(side: &Side, ended: bool) -> bool {
    side.pays == 0 && (side.kind != SideKind::Bust || ended)
}

impl Show {
    pub fn begin(&mut self, now: f64, moves: bool) {
        self.scene.begin(now, moves, &CHIPS.map(u64::from));
        for f in &mut self.theirs {
            (f.moves, f.values) = (moves, CHIPS.map(u64::from).to_vec());
        }
    }

    pub fn now(&self) -> f64 {
        self.scene.now()
    }

    /// Since the page was opened on something that lay there already.
    pub fn watched(&self) -> bool {
        self.looked
    }

    /// The clock has ended the round: the cards leave as the table goes bare.
    pub fn clearing(&mut self, bare: bool) {
        if bare && self.looked && !self.bare {
            self.scene.sweep();
        }
    }

    /// The frame is drawn: from now on, changes move.
    pub fn done(&mut self, bare: bool) {
        (self.looked, self.bare) = (true, bare);
    }

    /// Have the winnings of this round reached the purse?
    pub fn home(&self, round: u64, now: f64) -> bool {
        self.end.as_ref().is_some_and(|e| e.round == round && now >= e.home + ARRIVES)
    }

    /// The round whose end was counted up, with the big number or without.
    pub fn counted(&self, round: u64) -> Option<bool> {
        self.end.as_ref().filter(|e| e.round == round && e.counted).map(|e| e.numbered)
    }

    /// Have round `round`'s side bets been settled by the first cards?
    pub fn sides_said(&self, round: u64) -> bool {
        self.sides_gone == round
    }

    /// A side bet's count is going: any key ends it.
    pub fn counting_sides(&self) -> bool {
        self.sides.as_ref().is_some_and(|s| s.standing) && self.scene.counting()
    }

    /// May this round's end be told? A counted win not before its last hit.
    pub fn told(&self, round: u64) -> bool {
        self.end.as_ref().is_some_and(|e| e.round == round && (!e.counted || e.landed.is_some()))
    }

    /// Since when your own buddy is happy: a counted win's last hit.
    pub fn mine_happy(&mut self, round: u64) -> Option<f64> {
        let (counted, landed) = self.end.as_ref().filter(|e| e.round == round).map(|e| (e.counted, e.landed))?;
        if counted { landed } else { self.won_since(round) }
    }

    /// The table moves on: a count still going ends at once, unheard, and the
    /// chips are on their way home.
    pub fn finish_count(&mut self) {
        let now = self.now();
        let side = self.sides.as_mut().is_some_and(|s| std::mem::take(&mut s.standing));
        let owed = self.end.as_ref().is_some_and(|e| e.counted && e.goes.is_some());
        if !side && !owed {
            return;
        }
        if self.scene.counting() {
            igloo_sound::cancel();
            igloo_sound::bed(1.0, 1.6);
        }
        self.scene.flights.hurry(now);
        self.scene.drop_count();
        if side {
            self.words_stay(now);
        }
        if owed {
            self.send_home(now);
        }
    }

    /// A counted side bet's number has gone: its words stay a while.
    pub(super) fn words_stay(&mut self, now: f64) {
        if let Some(called) = &mut self.called {
            called.0 = now + SIDE_LINGERS;
        }
    }

    fn send_home(&mut self, at: f64) {
        let to = self.scene.home();
        let Some(end) = &mut self.end else { return };
        end.home = end.home.min(at);
        for g in end.goes.take().unwrap_or_default() {
            let mut home = Flight::new(g.chips.into(), g.at, to, at + g.after);
            home.says = g.says;
            self.scene.flights.fly(home.widths(g.width, g.to).ms(620.0));
        }
    }

    /// A counted win's last hit, and later the way home.
    fn count_on(&mut self, chair: &Chair) {
        let now = self.now();
        if let Some(sides) = self.sides.as_mut().filter(|s| s.standing) {
            if !self.scene.counting() {
                let until = *sides.until.get_or_insert(now + HIT);
                if now >= until {
                    sides.standing = false;
                    self.scene.drop_count();
                    self.words_stay(now);
                }
            }
        }
        let Some(end) = self.end.as_mut().filter(|e| e.counted && e.goes.is_some()) else { return };
        if end.landed.is_none() && !self.scene.counting() {
            let huge = self.scene.count_reads().is_some_and(|c| c.1 == 3);
            (end.landed, end.home) = (Some(now), now + COUNT_STANDS + if huge { HUGE_STANDS } else { 0.0 });
            for at in std::mem::take(&mut end.bursts) {
                self.scene.celebrate(at);
            }
            if chair.came().is_some_and(|g| g.shells * 2 + g.halves > 0) && self.looked {
                self.scene.play(Clip::Groan);
            }
        }
        if now >= end.home {
            let to = self.scene.home();
            self.send_home(now);
            self.scene.home_count(to);
        }
    }

    /// Mr. Walrus's arm goes out when he deals or draws.
    pub fn walrus_deals(&mut self, cloth: &Cloth, answer: &Answer) {
        // Showing an ace or a ten, he sometimes looks under his hidden card:
        // at random, so it gives nothing away.
        let looks = answer.walrus.first().is_some_and(|&up| matches!(rules::total(&[up]).0, 10 | 11));
        if self.looked && looks && cloth.walrus >= 2 && answer.phase == Phase::Picking && !answer.over && self.peek.is_none_or(|p| p.0 != cloth.round) {
            let look = habit(rules::fresh_seed());
            self.peek = Some((cloth.round, look.map(|(after, long)| (self.now() + after, long))));
            if let Some((after, _)) = look {
                self.scene.play_in(Clip::Peek, after);
            }
        }
        let mine = answer.me.map_or(0, |i| cloth.hands[i].iter().map(Vec::len).sum());
        let now = (cloth.round, cloth.walrus + usize::from(cloth.down), mine);
        let was = std::mem::replace(&mut self.walrus, now);
        if !self.looked || was == now {
            return;
        }
        let dealing = was.0 != now.0 || answer.over && now.1 > was.1.max(2) || !answer.over && was.2 >= 2 && now.2 > was.2;
        if dealing {
            self.scene.play(Clip::Deal);
        } else if was.0 != now.0 && !cfg!(test) && rules::fresh_seed().is_multiple_of(30) {
            // Now and then he takes a long look at you first.
            self.scene.play(Clip::Look);
        }
    }

    /// How high his hidden card's corner is lifted now.
    pub fn peek_lift(&self, round: u64, now: f64) -> f32 {
        self.peek.filter(|p| p.0 == round).and_then(|p| p.1).map_or(0.0, |(since, long)| crate::shell::games::full_table::lifted(now - since, long))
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
    pub fn friend(&mut self, seat: usize, slot: Option<usize>, staked: u32, betting: bool, lost: bool) -> u32 {
        let was = std::mem::replace(&mut self.theirs_bet[seat], staked);
        let now = self.now();
        if betting && was == 0 && staked > 0 && self.looked {
            let from = slot.map_or(Spot::RackMiddle, |i| Spot::Buddy(i as u8));
            let flight = Flight::new(staked.into(), from, chip_spot(slot), now).widths(Width::both(24.0), Width::SEAT).onto(Pile::Seat(seat as u8));
            let lands = self.theirs[seat].fly(flight);
            self.scene.flights.knock(Pile::Seat(seat as u8), chip_spot(slot), Width::SEAT, ring_color(staked), lands);
        }
        if lost {
            return 0;
        }
        self.theirs[seat].lying(Pile::Seat(seat as u8), staked.into(), now) as u32
    }

    /// A friend's lost chips go to the Walrus.
    pub fn friend_lost(&mut self, seat: usize, slot: Option<usize>, staked: u32) {
        let now = self.now();
        let flight = Flight::new(staked.into(), chip_spot(slot), Spot::Walrus, now).widths(Width::SEAT, Width::both(26.0)).ms(520.0);
        self.theirs[seat].fly(flight);
    }

    /// The friends' chips in the air, each with their own words.
    pub fn paint_theirs(&mut self, ui: &egui::Ui, places: &Places, say: &dyn Fn(usize, u64) -> String) {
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
        let pairs = [(Pile::Bet(Ring::Middle), Spot::Bet(Ring::Middle), Width::BET, before.0, after.0)]
            .into_iter()
            .chain((0..3).map(|i| (Pile::Side(Ring::Middle, i as u8), Spot::Tab(Ring::Middle, i as u8), Width::SIDE, before.1[i], after.1[i])));
        for (pile, to, width, was, is) in pairs {
            if is > was {
                let leaves = match from {
                    Spot::Rack(_) | Spot::Held(..) => Width::RACK,
                    Spot::RackMiddle => Width::BACK,
                    _ => Width::both(40.0),
                };
                self.scene.flights.fly(Flight::new((is - was).into(), from, to, now).widths(leaves, width).onto(pile));
            } else if is < was {
                self.scene.flights.take_back(pile, now);
                self.scene.flights.fly(Flight::new((was - is).into(), to, Spot::RackMiddle, now).widths(width, Width::BACK).ms(300.0));
            }
        }
    }

    /// A new round's bets are open: the last bet is put back.
    pub fn put_back(&mut self, main: u32) {
        if self.looked && !self.bare && main > 0 {
            let flight = Flight::new(main.into(), Spot::Purse, Spot::Bet(Ring::Middle), self.now()).widths(Width::both(30.0), Width::BET).onto(Pile::Bet(Ring::Middle));
            self.scene.flights.fly(flight);
        }
        self.hands.clear();
    }

    /// Where side bet `i` lies while `of` hands are played: in its arc.
    pub fn side_spot(i: usize, of: usize) -> (Spot, Width) {
        (Spot::Side(my_hand(0, of), i as u8), Width::SIDE)
    }

    /// Your chips in a hand: they move to the pile line with the deal, more
    /// comes from the purse, lost side bets go with the first cards, and at the
    /// end the Walrus takes or pays and all of it goes home.
    ///
    /// Your own win is counted up (`call`: the rare hand to call out over it),
    /// and so are side bets that won, if there is time before your move.
    pub fn yours(&mut self, answer: &Answer, chair: &Chair, cloth: &Cloth, ended: bool, call: Option<(&'static str, String)>, amount: &dyn Fn(u32) -> String) -> Lying {
        let now = self.now();
        let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
        let of = chair.hands.len();
        let chosen = words::side_chips(&chair.sides);
        let full: Vec<u32> = chair.hands.iter().map(|h| bet * if h.doubled { 2 } else { 1 }).collect();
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
                let spot = Spot::Hand(my_hand(h, of));
                if new && h == 0 && self.bare {
                    self.scene.flights.fly(Flight::new(n.into(), Spot::Bet(Ring::Middle), spot, now).onto(onto).knock(Knock::None).ms(260.0));
                } else if !new && n > was {
                    let flight = Flight::new((n - was).into(), Spot::Purse, spot, now).widths(Width::both(30.0), Width::BET).onto(onto).ms(520.0);
                    self.scene.flights.fly(flight);
                }
            }
            if new && self.bare {
                for i in (0..3).filter(|&i| chosen[i] > 0) {
                    let (to, width) = Show::side_spot(i, of);
                    let flight = Flight::new(chosen[i].into(), Spot::Tab(Ring::Middle, i as u8), to, now + 0.06 * i as f64).widths(Width::SIDE, width).onto(Pile::Side(Ring::Middle, i as u8)).knock(Knock::None).ms(320.0);
                    self.scene.flights.fly(flight);
                }
            }
        }
        self.hands = full.clone();

        // Side bets are settled by the first cards.
        let settled = lies && cloth.walrus >= 1 && !chair.hands.is_empty();
        if settled && self.sides_gone != cloth.round {
            self.sides_gone = cloth.round;
            if self.looked {
                for i in 0..3 {
                    let Some(side) = chair.sides.iter().find(|s| s.kind.slot() == i && s.chips > 0) else { continue };
                    let (at, width) = Show::side_spot(i, of);
                    if lost(side, false) {
                        self.scene.flights.fly(Flight::new(side.chips.into(), at, Spot::Walrus, now + 0.07 * i as f64).widths(width, width.times(0.6)).ms(520.0));
                    } else {
                        let (at, width) = Show::side_spot(i, of);
                        self.scene.flights.knock(Pile::Side(Ring::Middle, i as u8), at, width, RINGS[0], now);
                    }
                }
                self.called = words::side_head(&chair.sides, ended, amount).map(|(title, line)| (now + CALLED, title, line));
                if !answer.over && !chair.fun && !to_pick(answer, chair) && self.count_sides(chair, cloth.round) {
                    // Its number says it first; the words follow it.
                    if let Some(called) = &mut self.called {
                        called.0 = f64::INFINITY;
                    }
                }
            }
        }
        let counted = self.sides.as_ref().filter(|s| s.round == cloth.round).map_or([0; 3], |s| s.chips);

        // Those that lost leave their places to the rest.
        let alive: [u32; 3] = std::array::from_fn(|i| if settled && chair.sides.iter().any(|s| s.kind.slot() == i && lost(s, ended)) { 0 } else { chosen[i] });
        let back: Vec<u32> = chair.hands.iter().map(|h| words::comes_back(bet, h)).collect();
        let wins: [u32; 3] = std::array::from_fn(|i| chair.sides.iter().find(|s| s.kind.slot() == i).map_or(0, |s| s.chips * words::pays_said(s, ended)));
        if ended && self.end.as_ref().is_none_or(|e| e.round != answer.round) {
            self.finish_count();
            let count = back.len();
            // The whole chips of it: a half chip isn't counted up.
            let gain = chair.came().map_or(0, |g| if g.shells * 2 + g.halves > 0 { i64::try_from(crate::shell::games::cards::solo::show::whole_chips(g)).unwrap_or(0) } else { g.shells.min(0) });
            let tally = self.looked && gain > 0 && !chair.fun && count > 0;
            self.called = None;
            let ahead = back.iter().zip(&full).map(|(&b, &f)| i64::from(b) - i64::from(f)).sum::<i64>();
            let naturals: Vec<Spot> = back.iter().zip(&full).enumerate().filter(|(_, (&b, &f))| u64::from(b) * 2 >= u64::from(f) * 5).map(|(h, _)| Spot::Hand(my_hand(h, count))).collect();
            let side = chair.sides.iter().any(|s| s.chips > 0 && words::pays_said(s, ended) >= 10);
            // A counted win is one moment of its own: no jolt before it.
            if !tally {
                if self.looked && (!naturals.is_empty() || side || bet > 0 && ahead >= 2 * i64::from(bet)) {
                    self.scene.blow(PAY + 0.62, Blow::BigWin);
                }
                naturals.iter().for_each(|&at| self.scene.celebrate(at));
            }
            // A lost Bust bet has lain there until now.
            for side in chair.sides.iter().filter(|s| s.kind == SideKind::Bust && s.pays == 0) {
                let (at, width) = Show::side_spot(side.kind.slot(), count);
                self.scene.flights.fly(Flight::new(side.chips.into(), at, Spot::Walrus, now + PAY).widths(width, width.times(0.6)).ms(520.0));
            }
            let (mut goes, mut piles) = (Vec::new(), Vec::new());
            for (h, (&b, &f)) in back.iter().zip(&full).enumerate() {
                let spot = Spot::Hand(my_hand(h, count));
                let width = Width::BET;
                if b < f {
                    self.scene.flights.fly(Flight::new((f - b).into(), spot, Spot::Pay, now + PAY).widths(width, width.times(0.5)).ms(560.0));
                } else if b > f && tally {
                    piles.push(Paid { pile: Pile::Hand(h as u8), at: spot, width, chips: (b - f).into() });
                } else if b > f {
                    self.scene.flights.fly(Flight::new((b - f).into(), Spot::Pay, spot, now + PAY).widths(width.times(0.5), width).onto(Pile::Hand(h as u8)).knock(Knock::Mint).ms(620.0));
                }
                if b > 0 {
                    let exact = crate::shell::games::cards::solo::show::exact_pile(&words::round_of(chair, answer), h, b, super::says::round_unit(answer, chair));
                    goes.push(Goes { chips: b, says: exact.filter(|_| !chair.fun), at: spot, width, to: Width::both(26.0), after: 0.0 });
                }
            }
            for i in (0..3).filter(|&i| wins[i] > 0) {
                let (at, width) = Show::side_spot(i, count);
                let pile = Pile::Side(Ring::Middle, i as u8);
                // What was counted at the first cards lies there already.
                let more = wins[i].saturating_sub(counted[i]);
                if more > 0 && tally {
                    piles.push(Paid { pile, at, width, chips: more.into() });
                } else if more > 0 {
                    let paid = Flight::new(more.into(), Spot::Pay, at, now + PAY + 0.14 + 0.12 * i as f64).widths(Width::both(24.0), width).onto(pile).knock(Knock::Mint).ms(620.0);
                    self.scene.flights.fly(paid);
                }
                goes.push(Goes { chips: chosen[i] + wins[i], says: None, at, width, to: Width::both(22.0), after: 0.08 * i as f64 });
            }
            let mut end = End { round: answer.round, at: now, home: f64::INFINITY, counted: tally, numbered: false, landed: None, goes: Some(goes), bursts: Vec::new() };
            if tally {
                let natural = chair.hands.iter().any(|h| h.outcome == Some(Outcome::Blackjack));
                let title = if natural { "Blackjack" } else { "You win" };
                let why = says::head_of(answer, chair).under;
                let name = if why.is_empty() { title.to_owned() } else { format!("{title} · {why}") };
                let from = counted.iter().map(|&n| u64::from(n)).sum();
                self.scene.start_count(Tally { from, to: gain.unsigned_abs(), top: MAX_BET, name, piles });
                if let Some((name, under)) = call {
                    self.scene.call(name, under);
                }
                (end.numbered, end.bursts) = (self.scene.number_up(), naturals);
                self.end = Some(end);
            } else {
                let won = back.iter().zip(&full).any(|(b, f)| b > f) || wins.iter().any(|w| *w > 0);
                // Winnings stay a little longer before they go home.
                let home = now + LANDED + if won { 0.9 } else { 0.5 };
                self.end = Some(end);
                self.send_home(home);
            }
        }
        self.count_on(chair);
        let end = self.end.as_ref().filter(|e| e.round == answer.round && ended);
        let paying = end.is_some_and(|e| now >= e.at + PAY);
        let gone = end.is_some_and(|e| now >= e.home);
        let tallied = end.is_some_and(|e| e.counted);

        // A counted win is on its pile from the start, less what is still on
        // its way there.
        let hands = back.iter().zip(&full).map(|(&b, &f)| if paying || tallied && b > f { b } else { f }).collect();
        let mut lying = Lying { hands, row: alive, ..Lying::default() };
        for i in 0..3 {
            lying.sides[i] = if alive[i] == 0 { 0 } else { alive[i] + if paying || tallied { wins[i] } else { counted[i] } };
            // What it won is told under the chips until they are paid.
            lying.won[i] = (settled && wins[i] > 0 && !paying && !self.scene.counting()).then_some(wins[i]);
        }
        if gone {
            lying = Lying::default();
            lying.hands.resize(of, 0);
        }
        let side_done = self.sides.as_ref().filter(|s| s.standing).and_then(|s| s.until);
        // Wakes for the next step even when nothing flies.
        let next = end.filter(|e| now < e.home + ARRIVES).map(|e| [e.at + PAY, e.home, e.home + ARRIVES]).into_iter().flatten().chain(side_done);
        lying.wake = next.filter(|t| *t > now && t.is_finite()).reduce(f64::min).map(|next| next - now);
        lying
    }

    /// Count up what the first cards' side bets won, if it is enough for the
    /// big number; less is told by its headline, as ever.
    fn count_sides(&mut self, chair: &Chair, round: u64) -> bool {
        let chips: [u32; 3] = std::array::from_fn(|i| chair.sides.iter().find(|s| s.kind.slot() == i).map_or(0, |s| s.chips * words::pays_said(s, false)));
        let to: u64 = chips.iter().map(|&n| u64::from(n)).sum();
        if count::tier(to, MAX_BET) == 0 {
            return false;
        }
        let piles = (0..3)
            .filter(|&i| chips[i] > 0)
            .map(|i| {
                let (at, width) = Show::side_spot(i, chair.hands.len());
                Paid { pile: Pile::Side(Ring::Middle, i as u8), at, width, chips: chips[i].into() }
            })
            .collect();
        let best = chair.sides.iter().max_by_key(|s| u64::from(s.chips) * u64::from(words::pays_said(s, false)));
        let name = best.map_or_else(String::new, |s| format!("{} wins · {}", s.kind.name(), s.kind.called(words::pays_said(s, false))));
        self.scene.start_count(Tally { from: 0, to, top: MAX_BET, name, piles });
        self.sides = Some(Sides { round, chips, standing: true, until: None });
        true
    }
}

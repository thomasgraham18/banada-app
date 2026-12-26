//! What moves: `Show`'s events as chips in the air and cards thrown in, the
//! sounds that go with them, and your chips going into the ring and back.

use banada_core::holdem::{Legal, BLINDS, SEATS, START};
use banada_ui::feel::Blow;
use eframe::egui;

use super::{
    super::{raise::Refusal, says, show::{Tag, What}, Raise},
    place_of, Input, Table, MY_CARDS,
};
use crate::{
    services::{
        card_sounds::{self, Cue},
        voices,
    },
    shell::games::full_table::{places::Places, Clip, Flight, Knock, Nudge, Paid, Pile, Place, Spot, Tally, Width},
};

/// The bet ring that is yours, and its chips.
pub(super) const MINE: (Pile, Spot) = (Pile::Bet(Place::Middle), Spot::Bet(Place::Middle));
/// A chip as it leaves a buddy or your stack.
const SMALL: Width = Width::new(24.0, 24.0);
const FROM_STACK: Width = Width::new(26.0, 26.0);
/// How long a thrown card takes to reach him.
const MUCK: f64 = 0.38;

/// The pot's chips are this wide as they arrive.
fn arriving(places: &Places) -> Width {
    let d = places.width(Width::POT) * 0.8;
    Width::new(d, d)
}

impl Table {
    /// Turn what `Show` says happened into things in the air.
    pub(super) fn events(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        let me = self.seat_of_mine(input);
        let now = self.scene.now();
        for event in std::mem::take(&mut self.pending) {
            let ms = (event.secs * 1000.0) as f32;
            let flight = |amount: u32, from: Spot, to: Spot| Flight::new(u64::from(amount), from, to, event.at).ms(ms);
            let home = |table: &Table, seat: usize| match place_of(me, seat) {
                Some(at) => Spot::Buddy(at as u8),
                None => table.scene.poker_home(places),
            };
            let lies = |seat: usize| match place_of(me, seat) {
                Some(at) => (Pile::Seat(at as u8), Spot::Seat(at as u8), Width::SEAT_BET),
                None => (MINE.0, MINE.1, Width::BET),
            };
            match event.what {
                What::NewHand => {
                    self.scene.flights.clear();
                    self.scene.skip_count();
                    self.number_home(places);
                    self.ghosts.clear();
                    self.scene.play(Clip::Deal);
                }
                What::Fly { seat, amount, to_ring } => {
                    let (pile, spot, width) = lies(seat);
                    let out = if me == Some(seat) { FROM_STACK } else { SMALL };
                    let from = home(self, seat);
                    if to_ring {
                        self.scene.flights.fly(flight(amount, from, spot).widths(out, width).onto(pile));
                    } else {
                        self.scene.flights.fly(flight(amount, spot, from).widths(width, out));
                    }
                    if to_ring && self.show.tag(seat) == Some(&Tag::AllIn) {
                        voices::walrus(voices::Line::AllIn, 2, now);
                        self.scene.blow(event.secs, Blow::Heavy);
                    }
                }
                What::Gather { amounts } => {
                    let sum: u32 = amounts.iter().sum();
                    let (to, _) = self.pot_spot(places, self.show.number() + sum);
                    for (seat, &amount) in amounts.iter().enumerate().take(SEATS) {
                        if amount == 0 {
                            continue;
                        }
                        let (_, from, width) = lies(seat);
                        let mut f = flight(amount, from, to).widths(width, arriving(places)).onto(Pile::Pot);
                        // Yours rise over your cards first.
                        if me == Some(seat) {
                            f = f.via(Spot::AboveCards);
                        }
                        self.scene.flights.fly(f);
                    }
                }
                What::Return { seat, amount, from_pot } => {
                    let (_, spot, width) = lies(seat);
                    let from = if from_pot { Spot::Pot } else { spot };
                    let to = home(self, seat);
                    self.scene.flights.fly(flight(amount, from, to).widths(width, SMALL).plain());
                }
                What::Pay { seat, amount, .. } => {
                    let to = home(self, seat);
                    let to_width = if me == Some(seat) { Width::new(38.0, 28.0) } else { SMALL };
                    let knock = if me == Some(seat) { Knock::Mint } else { Knock::None };
                    self.scene.flights.fly(flight(amount, Spot::Pot, to).widths(Width::POT, to_width).knock(knock).plain());
                }
                What::Win(win) => {
                    let to = self.scene.poker_home(places);
                    // Over the headline's words nothing more is needed.
                    let piles = vec![Paid { pile: Pile::Mine, at: to, width: Width::new(42.0, 31.0), chips: win.amount.into() }];
                    let tally = Tally { from: 0, to: win.net.into(), top: win.top, name: String::new(), piles };
                    let lands = self.scene.count_from(tally, Spot::Pot, 0.9, event.secs);
                    self.show.win_lands(lands);
                    if self.proud(input, me, win.net.into()) {
                        self.scene.neon_count();
                    }
                }
                What::Fold(seat) => {
                    if let Some(at) = place_of(me, seat) {
                        let [a, b] = places.seat_cards(at, false);
                        if self.scene.moves() {
                            self.ghosts.extend([(a, event.at, -0.5), (b, event.at, 0.7)]);
                        }
                    }
                    // His words are to you: only your own fold is remarked on.
                    if me == Some(seat) {
                        voices::walrus(voices::Line::Folded, 8, now);
                    }
                }
                What::Knock(_) => card_sounds::play(Cue::Land, now),
                What::Headline => self.cheer(ui, input, me),
                What::Card { .. } | What::Turn { .. } | What::Beat => {}
            }
        }
    }

    /// Is it a big win: `net` with a full house or better, or half a starting stack in one
    /// go? Your two cards light up then.
    fn proud(&self, input: &Input, me: Option<usize>, net: i64) -> bool {
        let end = input.view.and_then(|v| v.end.as_ref()).filter(|_| net > 0);
        let strong = || {
            let words = me.zip(end).and_then(|(m, e)| e.words.get(m));
            !self.show.lit().is_empty() && words.and_then(|w| crate::shell::games::holdem::words::category(w)).is_some_and(|k| k <= 2)
        };
        end.is_some() && (net >= i64::from(START / 2) || strong())
    }

    /// The end of a hand is said: once, he and the table answer it.
    fn cheer(&mut self, ui: &egui::Ui, input: &Input, me: Option<usize>) {
        let Some(view) = input.view else { return };
        if std::mem::replace(&mut self.cheered, view.hand) == view.hand {
            return;
        }
        let Some(end) = &view.end else { return };
        let now = self.scene.now();
        let showdown = !self.show.lit().is_empty();
        let pot: u32 = end.pots.iter().map(|p| p.amount).sum();
        let chips: u32 = view.seats.iter().map(|s| s.stack).sum();
        if showdown && pot.saturating_mul(2) >= chips && chips >= START {
            voices::walrus(voices::Line::BigPot, 2, now);
        }
        let net = me.and(self.show.net()).unwrap_or(0);
        if net > 0 {
            self.scene.play(Clip::Pleased);
            // A big count's last hit is its blow.
            if net >= i64::from(view.blinds.1.max(BLINDS[0].1)) * 30 && !self.scene.number_up() {
                self.scene.blow(0.0, Blow::BigWin);
            }
            if self.proud(input, me, net) {
                self.scene.celebrate(MY_CARDS);
            }
        } else if showdown {
            self.scene.play(Clip::Nod);
        }
        ui.ctx().request_repaint();
    }

    /// Your stack as it lies: a win's chips are there one by one.
    pub(super) fn owns(&self, me: usize) -> u32 {
        let there = if self.show.winning() { self.scene.count_pays().1 } else { 0 };
        self.show.stack(me).saturating_add(u32::try_from(there).unwrap_or(0))
    }

    /// Of a win being counted, what hasn't left the pot.
    pub(super) fn unpaid(&self) -> u32 {
        if self.show.winning() { u32::try_from(self.scene.count_pays().0).unwrap_or(0) } else { 0 }
    }

    /// End the count: the whole win is there.
    pub(super) fn count_now(&mut self) {
        self.scene.skip_count();
        self.show.win_lands(self.scene.now());
    }

    /// Your chair, also while watching it is not.
    pub(super) fn seat_of_mine(&self, input: &Input) -> Option<usize> {
        input.mine.map(|m| m.seat).or(input.me)
    }

    /// The cards thrown in, over everything on the table.
    pub(super) fn muck(&mut self, ui: &egui::Ui, places: &Places) {
        let now = self.scene.now();
        self.ghosts.retain(|g| now < g.1 + MUCK);
        for &(from, since, turn) in &self.ghosts {
            let t = ((now - since) / MUCK).clamp(0.0, 1.0) as f32;
            self.scene.muck(ui.painter(), places, from, t, turn);
        }
        if !self.ghosts.is_empty() {
            ui.ctx().request_repaint();
        }
    }

    /// Change what is laid in your ring, and send the chips where it says.
    /// `from`: where the new ones leave; none: your stack.
    pub(super) fn size(&mut self, places: &Places, input: &Input, legal: &Legal, from: Option<Spot>, change: impl FnOnce(&mut Raise, &Legal) -> Option<Refusal>) {
        let Some(me) = self.seat_of_mine(input) else { return };
        let before = self.raise.laid();
        let why = change(&mut self.raise, legal);
        let after = self.raise.laid();
        if let Some(why) = why {
            self.scene.refuse(MINE.1, says::refusal(why));
            if before == after {
                self.scene.nudge(Nudge::Ring(Place::Middle));
            }
        }
        let now = self.scene.now();
        if after > before {
            let by = u64::from(after - before);
            let (from, width) = match from {
                Some(spot @ Spot::Rack(_)) => (spot, Width::new(60.0, 40.0)),
                Some(spot) => (spot, Width::new(60.0, 40.0)),
                None => (self.scene.poker_home(places), FROM_STACK),
            };
            let (_, (spot, lies)) = self.piles(places, me, after);
            let mut f = Flight::new(by, from, spot, now).widths(width, lies).onto(Pile::Laid);
            if matches!(from, Spot::Rack(_)) {
                f = f.via(Spot::UnderCards);
            }
            self.scene.flights.fly(f);
        } else if after < before {
            self.scene.flights.take_back(Pile::Laid, now);
            let home = self.scene.poker_home(places);
            let back = Flight::new(u64::from(before - after), MINE.1, home, now);
            self.scene.flights.fly(back.widths(Width::BET, FROM_STACK).ms(300.0));
        }
    }

    /// Where your bet lies in the ring, and where what you lay beside it does.
    pub(super) fn piles(&self, places: &Places, me: usize, laid: u32) -> ((Spot, Width), (Spot, Width)) {
        if self.show.bet(me) == 0 || laid == 0 {
            return ((MINE.1, Width::BET), (MINE.1, Width::BET));
        }
        let (c, off) = (places.ring(Place::Middle), places.r * 0.4);
        let at = |x: f32| (Spot::Held((c.x + x).round() as i32, c.y.round() as i32), Width::BET.times(0.66));
        (at(-off), at(off))
    }
}

//! Igloo 21 alone, on the full table as the approved drawing has it: up to
//! three places while betting, then the deal, the moves and the chips flying
//! to where they end.
//!
//! The rules (`games::blackjack`) decide a whole action at once and save it.
//! `show` says, step by step, what of the saved table lies on the screen; this
//! file takes the steps in their time and sends the chips (`full_table`), and
//! hears what is pressed. Nothing moves on before the save is on disk, and the
//! purse shows shells only as their chips reach the table or come home.

use banada_core::blackjack::{SideKind, Table};

use super::{
    bets::{Bets, Full, PlaceBet, Press, CHIPS, MIDDLE},
    *,
};
use crate::shell::games::full_table::{self as ft, Clip, Flight, Knock, Nudge, Pile, Place, Places, Spot, Width};

mod draw;
#[cfg(debug_assertions)]
mod preview;
mod show;
mod words;
#[cfg(test)]
mod tests;

use show::{Show, Step};
use words::{move_words, result_of, worth};

/// Winnings, on the night's table.
const MINT: Color32 = Color32::from_rgb(0x5e, 0xf2, 0xc2);

/// Solo's table between frames. The bets stay for the next visit; the rest is
/// found again from the save.
pub(super) struct Solo {
    pub bets: Bets,
    /// A bet was dealt and not yet put back for the next hand.
    owes: bool,
    scene: ft::Scene,
    /// What of the saved table is on screen; `None` until the page has looked.
    show: Option<Show>,
    /// When the next step may be taken.
    ready_at: f64,
    /// Since when the result has stood.
    result_at: Option<f64>,
    /// When the table last became clear for a bet.
    cleared_at: f64,
    /// When the player last answered about insurance.
    pub answered: f64,
    /// "On the house", just now.
    pub helped: bool,
    pub problem: Option<&'static str>,
    /// Something was played since the page opened.
    pub played: bool,
    /// The last move isn't on disk yet: nothing of it shows. Other saves (the
    /// village earns all the time) don't touch the table.
    pub unsaved: bool,
    /// Which hand this is, so that its cards are its own.
    hand: u64,
    /// Tests: the chips stay where he paid them.
    #[cfg(test)]
    pub hold: bool,
}

impl Default for Solo {
    fn default() -> Self {
        Solo {
            bets: Bets::default(),
            owes: false,
            scene: Default::default(),
            show: None,
            ready_at: 0.0,
            result_at: None,
            cleared_at: f64::MIN,
            answered: -REST,
            helped: false,
            problem: None,
            played: false,
            unsaved: false,
            hand: 0,
            #[cfg(test)]
            hold: false,
        }
    }
}

/// The place on `spot` (0 left, 1 middle, 2 right).
fn place_at(spot: usize) -> Place {
    Place::ALL[spot.min(2)]
}

fn kind_at(kind: SideKind) -> u8 {
    SideKind::ALL.iter().position(|k| *k == kind).unwrap_or(0) as u8
}

fn hand_spot(hand: usize, of: usize) -> Spot {
    Spot::Hand { hand: hand as u8, of: of as u8 }
}

/// Where side chip `i` of `show` lies, and how wide: right of one hand alone,
/// else in a small row under its place's piles.
fn side_spot(show: &Show, i: usize) -> (Spot, Width) {
    let of = show.hands.len();
    if of <= 1 {
        return (Spot::SideRight { slot: i as u8 }, Width::SIDE);
    }
    let spot = show.sides[i].spot;
    let at = show.hands_at(spot);
    let slot = show.sides[..i].iter().filter(|s| s.spot == spot).count();
    let count = show.sides.iter().filter(|s| s.spot == spot).count();
    (Spot::SideUnder { from: at.start as u8, hands: at.len() as u8, of: of as u8, slot: slot as u8, count: count as u8 }, Width::UNDER)
}

fn side_pile(spot: usize, kind: SideKind) -> Pile {
    Pile::Side(place_at(spot), kind_at(kind))
}

impl Solo {
    /// What stays when the page is left.
    pub fn kept(&mut self) -> Solo {
        Solo { bets: std::mem::take(&mut self.bets), owes: self.owes, hand: self.hand, ..Solo::default() }
    }

    /// Another way to play is chosen: what is found on the table when this one
    /// is opened again lies there at once.
    pub fn leave(&mut self) {
        *self = self.kept();
    }

    /// Is what lies on the table still on its way to what the save says?
    pub fn busy(&self, table: &Table) -> bool {
        self.unsaved || self.show.as_ref().is_some_and(|s| s.stage < show::Stage::Result && s.next(table).is_some())
    }

    /// No hand is shown: the bet, the chips and Deal.
    fn betting(&self) -> bool {
        self.show.as_ref().is_none_or(|s| !s.started || s.stage == show::Stage::Cleared)
    }

    /// The result, once it is said.
    fn resulting(&self) -> bool {
        self.show.as_ref().is_some_and(|s| s.stage >= show::Stage::Result && s.stage < show::Stage::Cleared)
    }

    /// What was just done at the table: a new deal begins its own show.
    pub fn changed(&mut self, was_playing: bool) {
        (self.helped, self.played, self.unsaved) = (false, true, true);
        if !was_playing {
            self.hand += 1;
            self.show = Some(Show::default());
            (self.ready_at, self.result_at, self.owes) = (0.0, None, true);
            self.scene.flights.clear();
        }
    }

    /// The purse as it is to be seen: less what lies on the table while the
    /// bets go down, and without what comes back until it has flown home.
    pub fn purse(&self, save: &IglooSave) -> IglooSave {
        let mut shown = save.clone();
        let (mut more, mut less) = (0u64, 0u64);
        if let Some(s) = self.show.as_ref().filter(|s| s.started) {
            more = show::chips_taken(&save.table).saturating_sub(s.taken);
            if s.stage < show::Stage::Counted {
                less = show::chips_back(&save.table);
            }
        }
        let unit = save.table_unit;
        if more > 0 {
            shown.shells += rules::in_shells(more, unit);
        }
        if less > 0 {
            shown.shells = shown.shells.saturating_sub(rules::in_shells(less, unit));
        }
        // What is put down for the next bet (not while a deal is being saved:
        // the purse has paid it then).
        let dealing = self.unsaved && self.show.as_ref().is_some_and(|s| !s.started);
        if self.betting() && !dealing && self.bets.treat.is_none() && self.bets.total() > 0 {
            let down = rules::in_shells(self.bets.total().into(), economy::bet_unit(save));
            shown.shells = shown.shells.saturating_sub(down);
        }
        shown
    }

    /// The last hand's `(spot, chips)` bets for shells.
    fn last_bets(table: &Table) -> Vec<(usize, u32)> {
        table
            .rounds()
            .enumerate()
            .filter_map(|(i, r)| match r.stake {
                Stake::Shells(n) => Some((table.spot(i), n)),
                _ => None,
            })
            .collect()
    }

    /// Keep the bets in today's chips and within the purse.
    fn mind_the_bets(&mut self, save: &IglooSave) {
        let unit = economy::bet_unit(save);
        self.bets.remember(&Solo::last_bets(&save.table), save.table_unit);
        self.bets.at(unit, rules::chips_in(save.shells, unit));
        self.bets.treat = self.bets.treat.filter(|t| t.count(save) > 0);
    }

    /// The table is clear: put each place's bet back.
    fn put_back(&mut self, save: &IglooSave, fly: bool) {
        self.owes = false;
        self.mind_the_bets(save);
        let unit = economy::bet_unit(save);
        self.bets.put_back(unit, rules::chips_in(save.shells, unit));
        if !fly || self.bets.treat.is_some() {
            return;
        }
        let now = self.scene.now();
        for spot in 0..3 {
            let n = self.bets.on[spot].main;
            if n > 0 {
                let place = place_at(spot);
                self.scene.flights.fly(Flight::new(n.into(), Spot::Purse, Spot::Bet(place), now).widths(Width::both(30.0), Width::BET).onto(Pile::Bet(place)));
            }
        }
    }

    /// Look at the table for the first time: what is there lies there.
    fn look(&mut self, save: &IglooSave, time: f64) {
        let table = &save.table;
        let mut show = Show::default();
        (self.result_at, self.ready_at) = (None, time);
        if table.over() && !self.played {
            // A hand that was over when the page opened has had its moment.
            show = Show::cleared(table);
        } else if table.round.is_some() {
            show.forward(table, Some(Step::Home));
            if table.over() {
                self.result_at = Some(time);
                self.ready_at = time + if show.hands.len() > 1 { SPLIT_STANDS } else { STANDS };
            }
        }
        let cleared = show.stage == show::Stage::Cleared;
        self.show = Some(show);
        if cleared && self.owes {
            self.put_back(save, false);
        }
        self.scene.settle();
    }

    /// Take the steps whose time has come.
    fn advance(&mut self, ui: &egui::Ui, desk: &mut Desk, time: f64) {
        self.unsaved &= !desk.igloo.settled();
        if self.unsaved {
            ui.ctx().request_repaint_after(Duration::from_millis(10));
            return;
        }
        let save = desk.igloo.get();
        let table = &save.table;
        if self.show.as_ref().is_none_or(|s| !s.fits(table)) {
            self.look(save, time);
        }
        // (More steps than any table asks for.)
        for _ in 0..200 {
            let Some(step) = self.show.as_ref().and_then(|s| s.next(table)) else { return };
            // Without movement everything is where it goes at once; what was
            // paid still stands for its moment.
            let holds = matches!(step, Step::Home | Step::Count | Step::Clear);
            if time < self.ready_at && (desk.moves || holds) {
                break;
            }
            #[cfg(test)]
            if self.hold && step == Step::Home {
                return;
            }
            let wait = self.take(step, save, time);
            if desk.moves {
                self.ready_at = time + wait;
            } else if step == Step::Pay {
                let long = self.show.as_ref().is_some_and(|s| s.hands.len() > 1);
                self.ready_at = time + if long { SPLIT_STANDS } else { STANDS };
            }
        }
        ui.ctx().request_repaint_after(Duration::from_secs_f64((self.ready_at - time).max(0.0)));
    }

    /// Take one step, and send what it moves. Returns how long to look at it.
    fn take(&mut self, step: Step, save: &IglooSave, time: f64) -> f64 {
        let table = &save.table;
        let Some(mut show) = self.show.take() else { return 0.0 };
        let before = show.clone();
        show.apply(step, table);
        let wait = show.wait(step, table);
        let now = self.scene.now();
        let of = show.hands.len();
        let flights = &mut self.scene.flights;
        match step {
            Step::Start => {
                for (h, hand) in show.hands.iter().enumerate() {
                    if hand.bet > 0 {
                        let f = Flight::new(hand.bet.into(), Spot::Bet(place_at(hand.spot)), hand_spot(h, of), now);
                        flights.fly(f.widths(Width::BET, Width::hand(of)).onto(Pile::Hand(hand.key)).ms(260.0));
                    }
                }
                for (i, side) in show.sides.iter().enumerate() {
                    let (spot, width) = side_spot(&show, i);
                    let from = Spot::Tab(place_at(side.spot), kind_at(side.kind));
                    let f = Flight::new(side.pile.into(), from, spot, now + 0.06 * i as f64);
                    flights.fly(f.widths(Width::SIDE, width).onto(side_pile(side.spot, side.kind)).ms(320.0));
                }
                self.scene.play(Clip::Deal);
            }
            Step::Card(h) => {
                if show.hands[h].cards.len() > 2 {
                    self.scene.play(Clip::Deal);
                }
            }
            Step::Dealer => {
                if show.open() {
                    self.scene.play(Clip::Deal);
                }
            }
            Step::Sides => {
                for (i, side) in before.sides.iter().enumerate() {
                    let (spot, width) = side_spot(&before, i);
                    if show.sides.iter().any(|s| s.spot == side.spot && s.kind == side.kind) {
                        flights.knock(side_pile(side.spot, side.kind), spot, width, MINT, now);
                    } else {
                        let f = Flight::new(side.pile.into(), spot, Spot::Walrus, now + 0.07 * i as f64);
                        flights.fly(f.widths(width, width.times(0.6)).ms(520.0));
                    }
                }
            }
            Step::Split(h) => {
                if let Some(hand) = show.hands.get(h + 1) {
                    let f = Flight::new(hand.bet.into(), Spot::Purse, hand_spot(h + 1, of), now);
                    flights.fly(f.widths(Width::both(30.0), Width::hand(of)).onto(Pile::Hand(hand.key)).ms(520.0));
                }
                self.scene.play(Clip::Deal);
            }
            Step::Double(h) => {
                let hand = &show.hands[h];
                let more = hand.bet.saturating_sub(before.hands[h].bet);
                if more > 0 {
                    let f = Flight::new(more.into(), Spot::Purse, hand_spot(h, of), now);
                    flights.fly(f.widths(Width::both(30.0), Width::hand(of)).onto(Pile::Hand(hand.key)).ms(520.0));
                }
            }
            Step::Insure(spot) => {
                let f = Flight::new(show.insured[spot].into(), Spot::Purse, Spot::Walrus, now);
                flights.fly(f.widths(Width::both(30.0), Width::SIDE).ms(520.0));
            }
            Step::Result => {
                self.result_at = Some(time);
                let gain = table.gain();
                let net = gain.shells + gain.sardines + gain.salmon;
                self.scene.play(match () {
                    _ if net > 0 => Clip::Groan,
                    _ if net < 0 => Clip::Pleased,
                    _ => Clip::Nod,
                });
            }
            Step::Pay => {
                for (h, (hand, was)) in show.hands.iter().zip(&before.hands).enumerate() {
                    let width = Width::hand(of);
                    if hand.bet < was.bet {
                        let f = Flight::new((was.bet - hand.bet).into(), hand_spot(h, of), Spot::Pay, now);
                        flights.fly(f.widths(width, width.times(0.5)).ms(560.0));
                    } else if hand.bet > was.bet {
                        let f = Flight::new((hand.bet - was.bet).into(), Spot::Pay, hand_spot(h, of), now);
                        flights.fly(f.widths(width.times(0.5), width).onto(Pile::Hand(hand.key)).knock(Knock::Mint).ms(620.0));
                    }
                }
                for (i, side) in show.sides.iter().enumerate() {
                    let (spot, width) = side_spot(&show, i);
                    let f = Flight::new(side.pile.saturating_sub(side.bet).into(), Spot::Pay, spot, now + 0.14 + 0.12 * i as f64);
                    flights.fly(f.widths(Width::both(24.0), width).onto(side_pile(side.spot, side.kind)).knock(Knock::Mint).ms(620.0));
                }
            }
            Step::Home => {
                for (h, was) in before.hands.iter().enumerate() {
                    if was.bet > 0 {
                        let f = Flight::new(was.bet.into(), hand_spot(h, of), Spot::Purse, now);
                        flights.fly(f.widths(Width::BET, Width::both(26.0)).ms(620.0));
                    }
                }
                for (i, side) in before.sides.iter().enumerate() {
                    let (spot, width) = side_spot(&before, i);
                    if side.pile > 0 {
                        let f = Flight::new(side.pile.into(), spot, Spot::Purse, now + 0.08 * i as f64);
                        flights.fly(f.widths(width, Width::both(22.0)).ms(620.0));
                    }
                }
                let insurance: u32 = table.rounds().map(show::insurance_home).sum();
                if insurance > 0 {
                    flights.fly(Flight::new(insurance.into(), Spot::Pay, Spot::Purse, now).widths(Width::SIDE, Width::both(22.0)).ms(620.0));
                }
            }
            Step::SidesSaid | Step::Walrus | Step::Open | Step::Count => {}
            Step::Clear => {
                self.result_at = None;
                self.cleared_at = time;
            }
        }
        self.show = Some(show);
        if step == Step::Clear {
            self.put_back(save, true);
        }
        wait
    }

    /// What the top row says beside the purse once the result is up.
    pub fn note(&self, shown: &IglooSave, small: bool) -> Option<(String, Color32)> {
        if !self.resulting() {
            return None;
        }
        let gain = shown.table.gain();
        let net = gain.shells + gain.sardines + gain.salmon;
        let money = Money { unit: shown.table_unit, play: false };
        let words = match gain.shells {
            0 => change(gain, shown.table_unit),
            _ => signed(gain, money),
        };
        // Small: the note takes "Your shells"'s place, so it says whose.
        let words = match small {
            true if gain.shells < 0 => format!("You lost {}", money.named(gain.shells.unsigned_abs() as u32)),
            true if !words.is_empty() => format!("You got {words}"),
            _ => words,
        };
        let color = match () {
            _ if net > 0 => kit::pal::mint(),
            _ if net < 0 => kit::pal::amber(),
            _ => kit::pal::warm_white(),
        };
        (!words.is_empty()).then_some((words, color))
    }

    /// A press while the result is up: on to the next bet.
    fn hurry(&mut self, save: &IglooSave, time: f64) {
        let Some(show) = &mut self.show else { return };
        show.forward(&save.table, Some(Step::Clear));
        self.scene.flights.clear();
        self.take(Step::Clear, save, time);
    }

    /// A press while betting: change the bets and send the chips that moved.
    fn bet(&mut self, press: Press, save: &IglooSave) {
        let purse = rules::chips_in(save.shells, economy::bet_unit(save));
        let (was, had_treat) = (self.bets.on, self.bets.treat.is_some());
        let full = self.bets.press(press, purse);
        self.problem = None;
        match full {
            Some(Full::Pile(spot)) => {
                let place = place_at(spot);
                let has = self.bets.on[spot].main > 0;
                self.scene.nudge(if has { Nudge::Pile(Pile::Bet(place)) } else { Nudge::Ring(place) });
            }
            Some(Full::Ring(spot)) => self.scene.nudge(Nudge::Ring(place_at(spot))),
            Some(Full::Side(spot, side)) => {
                self.scene.nudge(Nudge::Pile(Pile::Side(place_at(spot), side as u8)));
                if spot == MIDDLE && !self.bets.outer() {
                    self.scene.nudge(Nudge::Label(side as u8));
                }
            }
            None => {}
        }
        // Nothing flies for a treat: it takes the chips' place.
        if self.bets.treat.is_some() {
            return;
        }
        let now = self.scene.now();
        let (from, width) = match press {
            Press::Double => (Spot::Double, Width::both(40.0)),
            Press::Max => (Spot::Max, Width::both(40.0)),
            Press::Undo => (Spot::RackMiddle, Width::both(60.0)),
            _ => (Spot::Rack(self.bets.picked as u8), Width::RACK),
        };
        // With a treat there were no chips on the table to take back.
        let was: [PlaceBet; 3] = if had_treat { Default::default() } else { was };
        for (spot, (is, was)) in self.bets.on.iter().zip(was).enumerate() {
            let place = place_at(spot);
            let mut piles = vec![(Pile::Bet(place), Spot::Bet(place), Width::BET, is.main, was.main)];
            piles.extend((0..3u8).map(|i| (Pile::Side(place, i), Spot::Tab(place, i), Width::SIDE, is.sides[usize::from(i)], was.sides[usize::from(i)])));
            for (pile, at, wide, is, was) in piles {
                if is > was {
                    self.scene.flights.fly(Flight::new((is - was).into(), from, at, now).widths(width, wide).onto(pile));
                } else if was > is {
                    self.scene.flights.take_back(pile, now);
                    self.scene.flights.fly(Flight::new((was - is).into(), at, Spot::RackMiddle, now).widths(wide, Width::BACK).ms(300.0));
                }
            }
        }
    }
}

impl Cards {
    /// Solo's page: the table over all of it, then the top row over that.
    pub(super) fn solo_page(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, offered: bool, time: f64) -> Option<Nav> {
        let page = ui.max_rect();
        let places = Places::new(page);
        self.solo.scene.begin(time, desk.moves, CHIPS.map(u64::from));
        self.solo.advance(ui, desk, time);
        let busy = self.solo.busy(&desk.igloo.get().table);
        let aside = self.aside(ui, desk, busy, time);
        let pressed = draw::table(ui, &places, &mut self.solo, desk, aside.as_deref(), time);
        let shown = self.solo.purse(desk.igloo.get());
        let nav = self.top(ui, stage, desk, Mode::Solo, offered, shown);
        // Chips come from and go to where the row drew the shells.
        let mut places = places;
        if let Some(purse) = tabletop::purse_place(ui) {
            places.purse = ((purse.center() - page.min) / places.s).to_pos2();
        }
        let money = Money { unit: desk.igloo.get().table_unit, play: false };
        let money = if self.solo.betting() { Money { unit: economy::bet_unit(desk.igloo.get()), play: false } } else { money };
        self.solo.scene.finish(ui, &places, &|n| worth(money, n));
        let up = self.solo.resulting() && !self.rules && self.solo.result_at.is_some_and(|since| time - since >= SKIP_AFTER);
        if up && hurried(ui, under_row(page, stage)) {
            self.solo.hurry(desk.igloo.get(), time);
            ui.ctx().request_repaint();
        }
        if let Some(pressed) = pressed.filter(|_| nav.is_none() && self.mode == Mode::Solo) {
            self.pressed(desk, pressed, time);
            ui.ctx().request_repaint();
        }
        nav
    }

    fn pressed(&mut self, desk: &mut Desk, pressed: draw::Pressed, time: f64) {
        use draw::Pressed;
        match pressed {
            Pressed::Bet(press) => {
                self.solo.helped = false;
                self.solo.bet(press, desk.igloo.get());
            }
            Pressed::Deal => self.deal_bets(desk, rules::fresh_seed),
            Pressed::Gift => {
                self.solo.helped = desk.igloo.update(walrus);
                self.solo.problem = None;
            }
            Pressed::Move(turn) => self.act(
                desk,
                match turn {
                    Turn::Double => rules::double,
                    Turn::Hit => rules::hit,
                    Turn::Stand => rules::stand,
                    Turn::Split => rules::split,
                    Turn::Surrender => rules::surrender,
                },
            ),
            Pressed::Reply(reply) => {
                self.act(
                    desk,
                    match reply {
                        Reply::Decline => rules::decline,
                        Reply::EvenMoney => rules::even_money,
                        Reply::Insure => rules::insure,
                    },
                );
                self.solo.answered = time;
            }
        }
    }

    /// Do something at the table.
    pub(super) fn act(&mut self, desk: &mut Desk, change: impl FnOnce(&mut IglooSave)) {
        let was_playing = desk.igloo.get().table.playing();
        let table = desk.igloo.get().table.clone();
        desk.igloo.update(|s| {
            change(s);
            stats::solo21(s, &table);
        });
        if desk.igloo.get().table != table {
            self.solo.changed(was_playing);
        }
    }

    /// Deal what lies on the table: a treat on the middle place, or every
    /// place's chips from the Walrus's left.
    pub(super) fn deal_bets(&mut self, desk: &mut Desk, seed: impl FnOnce() -> u64) {
        let mut problem = None;
        if let Some(treat) = self.solo.bets.treat {
            let stake = if treat == Treat::Salmon { Stake::Salmon } else { Stake::Sardine };
            self.act(desk, |s| problem = rules::deal_at_home(s, stake, [0; 3], seed).err());
        } else {
            let Ok(places) = self.solo.bets.places() else { return };
            let spots: Vec<u8> = places.iter().map(|p| p.0 as u8).collect();
            let bets: Vec<(u32, [u32; 3])> = places.iter().map(|p| (p.1.main, p.1.sides)).collect();
            if bets.is_empty() {
                return;
            }
            self.act(desk, |s| problem = rules::deal_at_home_places(s, &bets, &spots, seed).err());
        }
        self.solo.problem = problem;
    }
}

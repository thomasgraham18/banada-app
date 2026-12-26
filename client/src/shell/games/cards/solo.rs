//! Igloo 21 alone, on the full table as the approved drawing has it: up to
//! three places while betting, then the deal, the moves and the chips flying
//! to where they end.
//!
//! The rules (`games::blackjack`) decide a whole action at once and save it.
//! `show` says, step by step, what of the saved table lies on the screen; this
//! file takes the steps in their time and sends the chips (`full_table`), and
//! hears what is pressed. Nothing moves on before the save is on disk, and the
//! purse shows shells only as their chips reach the table or come home.

use banada_core::{
    blackjack::{Outcome, SideKind, Table},
    odds::{by_the_book, Move},
};

use super::{
    bets::{Bets, Full, PlaceBet, Press, CHIPS, MIDDLE},
    tonight::{self, Did, Judged},
    *,
};
use crate::games::by_book;
use crate::services::{
    igloo_sound::{self, Hit},
    voices,
};
use crate::shell::games::full_table::{self as ft, count, Dropped, Nudge, Paid, Pile, Place, Places, Spot, Tally, Width};

mod draw;
/// The flights and the pace, which the hands of the day use too.
pub(in crate::shell::games) mod fly;
#[cfg(debug_assertions)]
mod preview;
pub(in crate::shell::games) mod show;
pub(in crate::shell::games) mod words;
#[cfg(test)]
mod tests;

use show::{Show, Stage as At, Step};
use words::worth;

/// Winnings, on the night's table.
const MINT: Color32 = Color32::from_rgb(0x5e, 0xf2, 0xc2);

/// The slow turn of his hidden card.
pub(in crate::shell::games) const LIFT: f64 = 1.55;
/// A card he draws in the hush is turned this long, and his cards come down
/// this long.
pub(in crate::shell::games) const LIFT_DRAWN: f64 = 0.52;
pub(in crate::shell::games) const LAY: f64 = 0.3;
pub(in crate::shell::games) const LAY_DRAWN: f64 = 0.2;
/// How large a card grows as it is lifted.
pub(in crate::shell::games) const BIG: f32 = 1.24;
pub(in crate::shell::games) const BIG_DRAWN: f32 = 1.12;
/// A side bet's counted win stands this long, and the biggest result this much
/// longer than others.
const SIDES_STAND: f64 = 1.2;
pub(in crate::shell::games) const HUGE_STANDS: f64 = 0.9;
/// Between the steps a press hurries through, and the longest any flight or
/// sweep still takes then.
const SKIP_BEAT: f64 = 0.13;

/// Solo's table between frames. The bets stay for the next visit; the rest is
/// found again from the save.
pub(super) struct Solo {
    /// The tour's practice hand (`practice`): a throwaway save, rigged.
    pub practice: bool,
    /// Deal was pressed on the practice table.
    pub deal_pressed: bool,
    /// He has owned up to it: no result stands any more.
    pub owned_up: bool,
    pub bets: Bets,
    /// The third side bet the bet screen last showed: what is dealt, even if
    /// Monday has come since.
    third: SideKind,
    /// A bet was dealt and not yet put back for the next hand.
    owes: bool,
    pub(super) scene: ft::Scene,
    /// The emote wheel, and what your buddy does when asked.
    pub emotes: ft::emotes::Emotes,
    /// The table as last laid out: where a tip flies.
    places: Option<Places>,
    /// The shoe's last swap, or the one going on.
    swap: ft::shoe::Swap,
    /// What of the saved table is on screen; `None` until the page has looked.
    show: Option<Show>,
    /// When the next step may be taken.
    ready_at: f64,
    /// A press asked for the next bet: what is left of this hand goes by in
    /// fast-forward.
    skipping: bool,
    /// Since when the result has stood.
    result_at: Option<f64>,
    /// When the table last became clear for a bet.
    cleared_at: f64,
    /// What Mr. Walrus answered when asked, until the choice is made.
    pub asked: Option<&'static str>,
    /// His thanks for a tip, and until when he says them.
    pub thanks: Option<(&'static str, f64)>,
    /// Since when he has been looking at his hidden card.
    pub peek_since: Option<(f64, f64)>,
    /// The last results, the latest last: above, under or at nothing, and how
    /// each is written.
    history: Vec<(i8, String)>,
    /// The last round's choices against the book.
    pub(super) review: super::review::Review,
    /// Is this the cleaned-out moment (`full_table::cleaned`)?
    pub(super) cleaned: Option<crate::shell::games::full_table::cleaned::Cleaned>,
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
    reveal: count::Reveal,
    /// The chips of this hand's side bet wins that were counted up already.
    sides_shown: u64,
    /// A side bet's win stays up until then, after the hand has moved on.
    side_stays: f64,
    /// This hand's result is the big number: there is no headline.
    numbered: bool,
    /// The page was left while he counted or turned slowly: the result is
    /// still to be written down.
    untold: bool,
    /// Tests: the chips stay where he paid them.
    #[cfg(test)]
    pub hold: bool,
}

impl Default for Solo {
    fn default() -> Self {
        Solo {
            practice: false,
            deal_pressed: false,
            owned_up: false,
            bets: Bets::default(),
            third: super::third_now(),
            owes: false,
            scene: Default::default(),
            emotes: Default::default(),
            places: None,
            swap: Default::default(),
            show: None,
            ready_at: 0.0,
            skipping: false,
            result_at: None,
            cleared_at: f64::MIN,
            answered: -REST,
            asked: None,
            thanks: None,
            peek_since: None,
            history: Vec::new(),
            review: Default::default(),
            helped: false,
            problem: None,
            played: false,
            unsaved: false,
            hand: 0,
            reveal: Default::default(),
            sides_shown: 0,
            side_stays: f64::MIN,
            numbered: false,
            untold: false,
            cleaned: None,
            #[cfg(test)]
            hold: false,
        }
    }
}

/// The press a chip dropped on a spot makes.
fn press_at(place: Place, part: ft::spot::At) -> Press {
    match part {
        ft::spot::At::Ring => Press::Ring(place as usize),
        ft::spot::At::Tab(i) => Press::Tab(place as usize, usize::from(i)),
    }
}

/// The place on `spot` (0 left, 1 middle, 2 right).
fn place_at(spot: usize) -> Place {
    Place::ALL[spot.min(2)]
}

fn kind_at(kind: SideKind) -> u8 {
    kind.slot() as u8
}

/// The third side bet the table shows: the one on the cards while a hand is
/// on, else the week's.
fn third_of(table: &Table) -> SideKind {
    let on = table.playing().then(|| table.rounds().flat_map(|r| &r.sides).find(|s| s.kind.slot() == 2)).flatten();
    on.map_or_else(super::third_now, |s| s.kind)
}

fn hand_spot(show: &Show, hand: usize) -> Spot {
    Spot::Hand(show.at(hand))
}

/// Where side chip `i` of `show` lies, and how wide: in its arc round the
/// first hand of its place.
fn side_spot(show: &Show, i: usize) -> (Spot, Width) {
    let side = show.sides[i];
    let first = show.at(show.hands_at(side.spot).start);
    (Spot::Side(first, kind_at(side.kind)), Width::SIDE)
}

fn side_pile(spot: usize, kind: SideKind) -> Pile {
    Pile::Side(place_at(spot), kind_at(kind))
}

impl Solo {
    /// What stays when the page is left.
    pub fn kept(&mut self) -> Solo {
        // What was being counted or turned lies there finished when the page is
        // opened again, and is heard no more.
        let show = self.show.as_ref();
        let waiting = self.scene.counting() || show.is_some_and(Show::hushed);
        let untold = self.untold || show.is_some_and(|s| !s.told && (s.stage == At::Paid || s.slow && s.stage >= At::Walrus && s.stage < At::Cleared));
        if waiting {
            igloo_sound::cancel();
        }
        if waiting || show.is_some_and(|s| s.slow) {
            igloo_sound::bed(1.0, 1.6);
        }
        self.scene.drop_count();
        Solo {
            bets: std::mem::take(&mut self.bets),
            owes: self.owes,
            hand: self.hand,
            history: std::mem::take(&mut self.history),
            review: std::mem::take(&mut self.review),
            swap: self.swap,
            reveal: self.reveal.clone(),
            sides_shown: self.sides_shown,
            played: untold,
            untold,
            ..Solo::default()
        }
    }

    /// Another way to play is chosen: what is found on the table when this one
    /// is opened again lies there at once.
    pub fn leave(&mut self) {
        *self = self.kept();
    }

    /// `places` for the hands lying there now.
    fn sized(&self, places: Places) -> Places {
        let longest = self.show.iter().flat_map(|show| &show.hands).map(|hand| hand.cards.len()).max();
        Places { longest: longest.unwrap_or(0).min(u8::MAX.into()) as u8, ..places }
    }

    /// Is what lies on the table still on its way to what the save says?
    pub fn busy(&self, table: &Table) -> bool {
        self.unsaved || self.show.as_ref().is_some_and(|s| s.stage < show::Stage::Result && s.next(table).is_some())
    }

    /// The shells are back: the headline and the loss go.
    pub(super) fn own_up(&mut self) {
        self.owned_up = true;
        self.history.clear();
    }

    /// The hand is told: its result is up, or was.
    pub(super) fn told(&self) -> bool {
        self.show.as_ref().is_some_and(|s| s.started && s.told)
    }

    /// Tests: the result has been said.
    #[cfg(test)]
    pub(super) fn show_told_for_test(&mut self) {
        let mut show = Show::default();
        (show.started, show.told) = (true, true);
        self.show = Some(show);
    }

    /// The first cards lie there.
    pub(super) fn cards_down(&self) -> bool {
        self.show.as_ref().is_some_and(|s| s.started && s.stage >= At::Play)
    }

    /// No hand is shown: the bet, the chips and Deal.
    fn betting(&self) -> bool {
        self.show.as_ref().is_none_or(|s| !s.started || s.stage == show::Stage::Cleared)
    }

    /// The result, once it is said.
    fn resulting(&self) -> bool {
        self.show.as_ref().is_some_and(|s| s.stage >= show::Stage::Result && s.stage < show::Stage::Cleared)
    }

    /// What the fire on the chips goes by: only what the table shows.
    fn read(&self, save: &IglooSave) -> ft::Read {
        let show = self.show.as_ref().filter(|_| !self.betting());
        let phase = match show.map(|s| (s.stage, s.told)) {
            None => ft::Phase::Bet,
            Some((At::Play, _)) => ft::Phase::Play,
            Some((At::Walrus | At::Lift | At::Open, _)) => ft::Phase::Walrus,
            // While a win is counted the round is not over for the fire.
            Some((At::Paid, false)) => ft::Phase::Play,
            Some(_) => ft::Phase::Result,
        };
        let on_treats = show.is_some() && save.table.rounds().all(|r| !matches!(r.stake, Stake::Shells(_)));
        ft::Read {
            phase,
            round: self.hand,
            riding: show.map_or(self.bets.total().into(), |s| if on_treats { 0 } else { s.taken }),
            top: rules::MAX_BET,
            drawn: show.map_or(0, |s| s.dealer),
            net: self.history.last().map_or(0, |h| h.0.into()),
            wins: Some(self.history.iter().rev().take_while(|h| h.0 > 0).count() as u32),
        }
    }

    /// A deal is being saved: the purse has paid it, nothing shows it yet.
    pub(super) fn dealing(&self) -> bool {
        self.unsaved && self.show.as_ref().is_some_and(|s| !s.started)
    }

    /// Shells a chip as the screen counts them: the coming bet's while betting,
    /// else the table's (also while a deal is being saved).
    pub(super) fn unit(&self, save: &IglooSave) -> Shells {
        if self.betting() && !self.dealing() { economy::bet_unit(save) } else { save.table_unit }
    }

    /// The recent results' line.
    pub(super) fn log(&self, ui: &egui::Ui, places: &Places) {
        let nets: Vec<i8> = self.history.iter().map(|h| h.0).collect();
        if let Some((_, last)) = self.history.last() {
            ft::labels::log(ui, places, &nets, last);
        }
    }

    /// What was just done at the table: a new deal begins its own show.
    pub fn changed(&mut self, was_playing: bool) {
        (self.helped, self.played, self.unsaved) = (false, true, true);
        if !was_playing {
            self.hand += 1;
            self.show = Some(Show::counting());
            (self.ready_at, self.result_at, self.owes) = (0.0, None, true);
            (self.sides_shown, self.numbered, self.untold) = (0, false, false);
            self.side_stays = f64::MIN;
            self.skipping = false;
            self.scene.flights.clear();
            self.scene.drop_count();
        }
    }

    /// The purse as it is to be seen: less what lies on the table while the
    /// bets go down, and without what comes back until it has flown home.
    pub fn purse(&self, save: &IglooSave) -> IglooSave {
        let mut shown = save.clone();
        if self.show.as_ref().is_some_and(|s| !s.told && s.stage < show::Stage::Landed) {
            rare::unsaid(&mut shown, &save.table);
        }
        let (mut more, mut less) = (0u64, 0u64);
        if let Some(s) = self.show.as_ref().filter(|s| s.started) {
            more = show::chips_taken(&save.table).saturating_sub(s.taken);
            if s.stage < show::Stage::Counted {
                less = show::chips_back(&save.table);
                // Its little pay comes home with the chips.
                shown.shells = shown.shells.saturating_sub(save.by_book.paid);
            }
        }
        let unit = save.table_unit;
        // And the half chips of an odd bet, the same way.
        let (mut add, mut take) = (rules::in_shells(more, unit), rules::in_shells(less, unit));
        if let Some(s) = self.show.as_ref().filter(|s| s.started) {
            let half = rules::half_chip(unit);
            let now = show::halves_taken(&save.table);
            add += half.times(now.saturating_sub(s.taken_halves).into());
            if s.stage < show::Stage::Counted && save.table.over() {
                let back = i64::from(now) + save.table.gain().halves;
                // Won half chips round up, as the purse was paid them.
                let spare = rules::halves_paid(1, unit).saturating_sub(half);
                let by = half.times(back.unsigned_abs()) + spare.times(save.table.gain().rounded_up.max(0).unsigned_abs());
                if back > 0 {
                    take += by;
                } else {
                    add += by;
                }
            }
        }
        // All at once: a purse near empty must not stop at nothing half way.
        shown.shells = (shown.shells + add).saturating_sub(take);
        // What is put down for the next bet (not while a deal is being saved:
        // the purse has paid it then).
        if self.betting() && !self.dealing() && self.bets.total() > 0 {
            let down = rules::in_shells(self.bets.total().into(), economy::bet_unit(save));
            shown.shells = shown.shells.saturating_sub(down);
        }
        shown
    }

    /// The last hand's bets for shells, side bets and all.
    fn last_round(table: &Table) -> Vec<(usize, PlaceBet)> {
        table
            .rounds()
            .enumerate()
            .filter_map(|(i, r)| match r.stake {
                Stake::Shells(n) => {
                    let mut bet = PlaceBet { main: n, sides: [0; 3] };
                    r.sides.iter().for_each(|s| bet.sides[usize::from(kind_at(s.kind))] = s.chips);
                    Some((table.spot(i), bet))
                }
                _ => None,
            })
            .collect()
    }

    /// Keep the bets in today's chips and within the purse.
    fn mind_the_bets(&mut self, save: &IglooSave) {
        let unit = economy::bet_unit(save);
        self.bets.at(unit, rules::chips_in(save.shells, unit));
    }

    /// The table is clear: nothing is on it until a chip or Repeat.
    fn clear_table(&mut self, save: &IglooSave) {
        self.owes = false;
        self.mind_the_bets(save);
        self.bets.clear_for_next(economy::bet_unit(save));
    }

    /// Look at the table for the first time: what is there lies there.
    fn look(&mut self, save: &IglooSave, time: f64) {
        let table = &save.table;
        let mut show = Show::default();
        (self.result_at, self.ready_at) = (None, time);
        self.scene.drop_count();
        self.numbered = false;
        if std::mem::take(&mut self.untold) && table.over() && table.round.is_some() {
            self.record(save);
        }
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
        let cleared = show.stage == At::Cleared;
        show.counted = true;
        self.show = Some(show);
        if cleared && self.owes {
            self.clear_table(save);
        }
        self.scene.settle();
    }

    /// Take the steps whose time has come.
    fn advance(&mut self, ctx: &egui::Context, desk: &mut Desk, time: f64) {
        self.unsaved &= !desk.igloo.settled();
        if self.unsaved {
            ctx.request_repaint_after(Duration::from_millis(10));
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
            if self.practice && step == Step::Clear {
                return;
            }
            if !fly::due(step, time, self.ready_at, desk.moves) {
                break;
            }
            #[cfg(test)]
            if self.hold && step == Step::Home {
                return;
            }
            let wait = self.take(step, save, time);
            let long = self.show.as_ref().is_some_and(|s| s.hands.len() > 1);
            fly::after(&mut self.ready_at, step, wait, time, desk.moves, long);
            if self.skipping {
                self.ready_at = time + SKIP_BEAT;
                self.scene.compress(SKIP_BEAT);
                if step == Step::Clear {
                    self.skipping = false;
                }
            }
        }
        ctx.request_repaint_after(Duration::from_secs_f64((self.ready_at - time).max(0.0)));
    }

    /// Knocking on the felt: the steps still to come and everything on its
    /// way are brought forward a little each frame, so nothing is cut and no
    /// card changes. His slow hidden card and a win being counted keep their
    /// own pace.
    fn knocked_on(&mut self, ctx: &egui::Context) {
        let by = self.scene.ahead();
        if by <= 0.0 {
            return;
        }
        ctx.request_repaint();
        if self.rushing() {
            return;
        }
        self.ready_at -= by;
        self.side_stays -= by;
        if let Some((from, _)) = &mut self.peek_since {
            *from -= by;
        }
        self.scene.hasten(by);
        crate::services::card_sounds::hasten(by);
    }

    /// Take one step, and send what it moves. Returns how long to look at it.
    fn take(&mut self, step: Step, save: &IglooSave, time: f64) -> f64 {
        let table = &save.table;
        let Some(mut show) = self.show.take() else { return 0.0 };
        let before = show.clone();
        show.apply(step, table);
        if step == Step::Walrus {
            self.decide_slow(&mut show, table);
        }
        let wait = show.wait(step, table);
        fly::send(&mut self.scene, step, &before, &show, table, save.table_unit);
        let mut wait = wait;
        match step {
            // Now and then he takes a long look at you first.
            Step::Start if self.scene.moves() && !cfg!(test) && rules::fresh_seed().is_multiple_of(30) => {
                self.scene.play(ft::Clip::Look);
                wait += 2.2;
            }
            // The rules' own check is silent; the look under the card is his
            // habit, now and then.
            Step::Peek => {
                let roll = if cfg!(test) { 0 } else { rules::fresh_seed() };
                let look = ft::habit(roll).filter(|_| self.scene.moves());
                self.peek_since = look.map(|(after, long)| (time + after, long));
                if let Some((after, _)) = look {
                    self.scene.play_in(ft::Clip::Peek, after);
                }
                wait = look.map_or(0.1, |(after, long)| after + long + 0.1);
            }
            Step::Lift => wait = self.lift(&show, time),
            Step::Open => self.lay(&show, 1, time),
            Step::Turned => self.lay(&show, show.dealer.saturating_sub(1), time),
            Step::Sides if fly::counted_sides(&show) && table.rounds().any(|r| matches!(r.stake, Stake::Shells(_))) => {
                wait = self.count_sides(&before, &show, table) - time + SIDES_STAND;
            }
            Step::SidesSaid => {
                self.scene.drop_count();
                self.side_stays = time + SIDE_LINGERS;
            }
            // Told at once, unless a count tells it.
            Step::Result if show.told => {
                self.result_at = Some(time);
                self.record(save);
                if show.slow {
                    igloo_sound::bed(1.0, 1.6);
                }
            }
            Step::Pay if !show.told => wait = self.count_win(&before, &show, save) - time,
            Step::Landed => {
                self.result_at = Some(time);
                self.record(save);
                if self.scene.count_reads().is_some_and(|c| c.1 == 3) {
                    wait += HUGE_STANDS;
                }
            }
            Step::Home => {
                // His cards and yours go to the discard pile with the chips.
                // The practice hand stays up while he talks about it.
                if !self.practice {
                    self.scene.sweep();
                }
                let home = self.scene.home();
                self.scene.home_count(home);
            }
            Step::Clear => {
                self.result_at = None;
                self.cleared_at = time;
                self.scene.drop_count();
            }
            _ => {}
        }
        self.show = Some(show);
        if step == Step::Clear {
            self.clear_table(save);
        }
        wait
    }

    /// Is a side bet's win to be said? While it holds the hand, and a while
    /// on under your keys, until the result takes its place.
    fn side_up(&self, show: &Show, time: f64) -> bool {
        show.side_head || show.stage == At::Play && time < self.side_stays
    }

    /// Write the result down among the recent ones.
    fn record(&mut self, save: &IglooSave) {
        let table = &save.table;
        let net = words::net_of(table, save.table_unit);
        let sign = match net {
            1.. => "+",
            0 => "",
            _ => "−",
        };
        let gain = table.gain();
        let money = Money { unit: save.table_unit, play: false };
        let amount = if (gain.shells, gain.halves) == (0, 0) { amount_of(gain, money) } else { money.change(gain) };
        // A push says so in figures, not with a blank.
        let amount = if amount.is_empty() { "0".to_owned() } else { amount };
        self.history.push((net.signum() as i8, format!("{sign}{amount}")));
        if self.history.len() > 5 {
            self.history.remove(0);
        }
    }

    /// His turn begins: is it a slow one? Asked of your stakes and the cards
    /// everyone can see alone.
    fn decide_slow(&mut self, show: &mut Show, table: &Table) {
        let Some(&up) = table.rounds().next().and_then(|r| r.dealer.first()) else { return };
        let mine: Vec<count::Mine> = table
            .rounds()
            .flat_map(|r| r.hands.iter().map(|h| (h.cards.as_slice(), u64::from(show::stake_of(r)) * (1 + u64::from(h.doubled)), h.outcome == Some(Outcome::Surrender))))
            .collect();
        if !self.scene.moves() || !self.reveal.slow(self.hand, up, &mine, count::Reveal::roll()) {
            return;
        }
        (show.slow, show.hush) = (true, true);
        igloo_sound::bed(0.1, 0.5);
    }

    /// The name of his card `i` on the table.
    fn his(&self, i: usize) -> (u64, u32, usize) {
        (self.hand, 0, i)
    }

    /// Lift his hidden card, or one dealt face down, and say how long it takes.
    fn lift(&mut self, show: &Show, time: f64) -> f64 {
        if show.stage != At::Lift {
            self.scene.lift_card(self.his(show.dealer.saturating_sub(1)), LIFT_DRAWN, BIG_DRAWN);
            return LIFT_DRAWN;
        }
        let long = LIFT;
        self.scene.lift_card(self.his(1), long, BIG);
        igloo_sound::hit(Hit::Lift, time + 0.45 * long);
        long
    }

    /// His card `i` shows its face: laid down in the hush, else turned as ever.
    fn lay(&mut self, show: &Show, i: usize, time: f64) {
        let card = self.his(i);
        if !show.hush {
            self.scene.quiet_turn(card);
            if !show.slow && self.scene.moves() {
                igloo_sound::hit(Hit::Turn, time);
            }
            return;
        }
        let (long, big, snap) = if i == 1 { (LAY, BIG, Hit::Snap) } else { (LAY_DRAWN, BIG_DRAWN, Hit::QuickSnap) };
        self.scene.lay_card(card, long, big);
        igloo_sound::hit(snap, time + 0.62 * long);
    }

    /// Count up what the first cards' side bets won.
    fn count_sides(&mut self, before: &Show, show: &Show, table: &Table) -> f64 {
        let mut piles = Vec::new();
        for (i, side) in show.sides.iter().enumerate() {
            let had = before.sides.iter().find(|s| s.spot == side.spot && s.kind == side.kind).map_or(0, |s| s.pile);
            if side.pile > had {
                let (at, width) = side_spot(show, i);
                piles.push(Paid { pile: side_pile(side.spot, side.kind), at, width, chips: u64::from(side.pile - had) });
            }
        }
        let to = piles.iter().map(|p| p.chips).sum();
        self.sides_shown = to;
        let pays = |s: &&show::SideChips| show::side_pays(table, s.spot, s.kind, false);
        let name = show.sides.iter().max_by_key(|s| u64::from(s.bet) * u64::from(pays(s))).map_or_else(String::new, |best| format!("{} wins · {}", best.kind.name(), best.kind.called(pays(&best))));
        self.scene.start_count(Tally { from: 0, to, top: rules::MAX_BET, name, piles })
    }

    /// The round is won: count it up to the net of the whole table, the won
    /// chips landing on their piles. Returns when the last hit comes.
    fn count_win(&mut self, before: &Show, show: &Show, save: &IglooSave) -> f64 {
        let table = &save.table;
        let mut piles = Vec::new();
        for (h, (hand, was)) in show.hands.iter().zip(&before.hands).enumerate() {
            if hand.bet > was.bet {
                piles.push(Paid { pile: Pile::Hand(hand.key), at: hand_spot(show, h), width: Width::BET, chips: u64::from(hand.bet - was.bet) });
            }
        }
        for (i, side) in show.sides.iter().enumerate() {
            let had = before.sides.iter().find(|s| s.spot == side.spot && s.kind == side.kind).map_or(0, |s| s.pile);
            if side.pile > had {
                let (at, width) = side_spot(show, i);
                piles.push(Paid { pile: side_pile(side.spot, side.kind), at, width, chips: u64::from(side.pile - had) });
            }
        }
        let to = show::whole_chips(table.gain());
        let natural = table.rounds().flat_map(|r| &r.hands).any(|h| h.outcome == Some(Outcome::Blackjack));
        let title = if natural { "Blackjack" } else { "You win" };
        let why = words::head_of(table, Money { unit: save.table_unit, play: false }).under;
        let name = if why.is_empty() { title.to_owned() } else { format!("{title} · {why}") };
        let lands = self.scene.start_count(Tally { from: self.sides_shown, to, top: rules::MAX_BET, name, piles });
        self.numbered = self.scene.number_up();
        if let Some((name, under)) = self.called(save) {
            self.scene.call(name, under);
        }
        lands
    }

    /// The rare hand to call out over this round's win.
    fn called(&self, save: &IglooSave) -> Option<(&'static str, String)> {
        rare::called(save, &rare::on(&save.table)).map(|c| (c.name, c.under))
    }

    /// Is there a count or a hush a press would end?
    fn rushing(&self) -> bool {
        self.scene.counting() || self.show.as_ref().is_some_and(Show::hushed)
    }

    /// End it, and do nothing else.
    fn rush(&mut self, time: f64) {
        self.ready_at = time;
        if self.scene.counting() {
            self.scene.skip_count();
            return;
        }
        let Some(show) = &mut self.show else { return };
        show.hush = false;
        let turning = show.stage < At::Open || show.down.is_some();
        let last = if show.stage < At::Open { 1 } else { show.dealer.saturating_sub(1) };
        igloo_sound::cancel();
        if turning {
            igloo_sound::hit(Hit::Snap, time);
        }
        self.scene.quiet_turn(self.his(last));
    }

    /// A press while the result is up: on to the next bet, fast-forwarded and
    /// not cut. The same steps are taken, only closer together.
    fn hurry(&mut self, save: &IglooSave, time: f64) {
        // Without movement it is all there at once.
        if !self.scene.moves() {
            let Some(show) = &mut self.show else { return };
            show.forward(&save.table, Some(Step::Clear));
            self.scene.flights.clear();
            self.take(Step::Clear, save, time);
        } else if !std::mem::replace(&mut self.skipping, true) {
            self.ready_at = time;
            self.scene.compress(SKIP_BEAT);
        }
    }

    /// Chips dragged and let go: the same bet as a click, or a bet taken off.
    fn dropped(&mut self, dropped: Dropped, save: &IglooSave) {
        match dropped {
            // (A tip spends shells: the page takes it.)
            Dropped::Tip { .. } => {}
            Dropped::Put { chip, place, at, from } => {
                (self.bets.picked, self.bets.up) = (chip, true);
                self.bet_from(press_at(place, at), save, Some(from));
            }
            Dropped::Refused { chip, place, at } => {
                (self.bets.picked, self.bets.up) = (chip, true);
                let (_, to, _) = ft::pile_at(place, at);
                self.refuse(press_at(place, at), to, save);
            }
            Dropped::Peel { place, at, chip } => {
                let (spot, side) = match at {
                    ft::spot::At::Ring => (place as usize, None),
                    ft::spot::At::Tab(i) => (place as usize, Some(usize::from(i))),
                };
                let was = self.bets.on[spot];
                self.problem = None;
                self.bets.peel(spot, side, chip);
                // What is less now slides back to the rack.
                let (is, now) = (self.bets.on[spot], self.scene.now());
                let (pile, to, width) = ft::pile_at(place, ft::spot::At::Ring);
                fly::moved(&mut self.scene, now, pile, (to, width), (to, width), is.main, was.main);
                for i in 0..3u8 {
                    let (pile, to, width) = ft::pile_at(place, ft::spot::At::Tab(i));
                    fly::moved(&mut self.scene, now, pile, (to, width), (to, width), is.sides[usize::from(i)], was.sides[usize::from(i)]);
                }
            }
            Dropped::Off { place, at, from } => {
                let (spot, side) = match at {
                    ft::spot::At::Ring => (place as usize, None),
                    ft::spot::At::Tab(i) => (place as usize, Some(usize::from(i))),
                };
                let was = self.bets.on[spot];
                let held = side.map_or(was.main, |i| was.sides[i]);
                let (pile, _, width) = ft::pile_at(place, at);
                self.problem = None;
                self.bets.take_off(spot, side);
                self.scene.taken_from(pile, from, width, held.into());
                // A hand's side bets go with it.
                if side.is_none() {
                    let now = self.scene.now();
                    for i in 0..3u8 {
                        let (pile, to, width) = ft::pile_at(place, ft::spot::At::Tab(i));
                        fly::moved(&mut self.scene, now, pile, (to, width), (to, width), 0, was.sides[usize::from(i)]);
                    }
                }
            }
        }
    }

    /// Say on the spot why `press` put nothing there.
    fn refuse(&mut self, press: Press, at: Spot, save: &IglooSave) {
        let money = Money { unit: economy::bet_unit(save), play: false };
        let purse = rules::chips_in(save.shells, economy::bet_unit(save));
        let words = self.bets.why(press, purse).words(&money.short(rules::MAX_BET), &money.short(rules::SIDE_MAX));
        self.scene.refuse(at, words);
    }

    /// A press while betting: change the bets and send the chips that moved.
    fn bet(&mut self, press: Press, save: &IglooSave) {
        self.bet_from(press, save, None);
    }

    /// The same; `hand`: where the chips were let go, when they were dragged.
    fn bet_from(&mut self, press: Press, save: &IglooSave, hand: Option<Spot>) {
        let purse = rules::chips_in(save.shells, economy::bet_unit(save));
        let was = self.bets.on;
        let full = self.bets.press(press, purse);
        self.problem = None;
        if let Some(full) = full {
            let at = match full {
                Full::Pile(spot) | Full::Ring(spot) => Spot::Bet(place_at(spot)),
                Full::Side(spot, side) => Spot::Tab(place_at(spot), side as u8),
            };
            self.refuse(press, at, save);
        }
        match full {
            Some(Full::Pile(spot)) => {
                let place = place_at(spot);
                let has = self.bets.on[spot].main > 0;
                self.scene.nudge(if has { Nudge::Pile(Pile::Bet(place)) } else { Nudge::Ring(place) });
            }
            Some(Full::Ring(spot)) => self.scene.nudge(Nudge::Ring(place_at(spot))),
            Some(Full::Side(spot, side)) => {
                self.scene.nudge(Nudge::Pile(Pile::Side(place_at(spot), side as u8)));
                self.scene.nudge(Nudge::Label(side as u8));
            }
            None => {}
        }
        let now = self.scene.now();
        let (from, width) = match press {
            Press::Double => (Spot::Double, Width::both(40.0)),
            Press::Max => (Spot::Max, Width::both(40.0)),
            Press::Undo => (Spot::RackMiddle, Width::both(60.0)),
            Press::Repeat(_) => (Spot::Purse, Width::both(30.0)),
            _ => (Spot::Rack(self.bets.picked as u8), Width::RACK),
        };
        let from = hand.unwrap_or(from);
        for (spot, (is, was)) in self.bets.on.iter().zip(was).enumerate() {
            let place = place_at(spot);
            let mut piles = vec![(Pile::Bet(place), Spot::Bet(place), Width::BET, is.main, was.main)];
            piles.extend((0..3u8).map(|i| (Pile::Side(place, i), Spot::Tab(place, i), Width::SIDE, is.sides[usize::from(i)], was.sides[usize::from(i)])));
            for (pile, at, wide, is, was) in piles {
                fly::moved(&mut self.scene, now, pile, (from, width), (at, wide), is, was);
            }
        }
    }
}

impl Cards {
    /// Solo's page: the table over all of it, then the top row over that.
    pub(super) fn solo_page(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, offered: bool, time: f64) -> Option<Nav> {
        let page = ui.max_rect();
        let places = Places::long(page);
        self.solo.scene.begin(time, desk.moves, &CHIPS.map(u64::from));
        self.solo.scene.look = desk.card_look();
        self.solo.places = Some(self.solo.sized(places));
        self.solo.knocked_on(ui.ctx());
        self.solo.advance(ui.ctx(), desk, time);
        let places = self.solo.sized(places);
        self.solo.places = Some(places);
        let busy = self.solo.busy(&desk.igloo.get().table);
        let aside = if self.solo.practice { None } else { self.aside(ui, desk, busy, time) };
        // R while the hand still lies there: on to the next, and the same bet.
        // While a count runs it only ends the count.
        if !self.solo.practice && (self.solo.resulting() || self.solo.scene.counting()) && !self.rules && ft::rack::repeat_typed(ui) {
            self.solo.bets.again = true;
            if self.solo.scene.counting() {
                self.solo.rush(time);
            } else if self.solo.result_at.is_some_and(|since| time - since >= SKIP_AFTER) {
                self.solo.hurry(desk.igloo.get(), time);
            }
            ui.ctx().request_repaint();
        }
        let pressed = draw::table(ui, &places, &mut self.solo, desk, aside.as_deref(), time);
        let shown = self.solo.purse(desk.igloo.get());
        let nav = self.top(ui, stage, desk, Mode::Solo, offered, shown);
        // Chips come from and go to where the row drew the shells.
        let mut places = places;
        if let Some(purse) = tabletop::purse_place(ui) {
            places.purse = ((purse.center() - page.min) / places.s).to_pos2();
        }
        // The book's little pay, once the purse shows it.
        let save = desk.igloo.get();
        if save.table.over() && self.solo.purse(save).shells == save.shells {
            ft::labels::by_book(ui, &places, save.by_book.paid);
        }
        let money = Money { unit: self.solo.unit(desk.igloo.get()), play: false };
        // The count goes up in whole chips; where it stops, the half shows too.
        let won = desk.igloo.get().table.gain();
        self.solo.scene.finish(ui, &places, &|n| {
            if won.halves != 0 && i64::try_from(n) == Ok(won.shells) { money.change(won) } else { worth(money, n) }
        });
        // The first press while he counts or turns slowly only ends that.
        let rushing = !self.rules && self.solo.rushing();
        let up = !self.solo.practice && self.solo.resulting() && !self.rules && self.solo.result_at.is_some_and(|since| time - since >= SKIP_AFTER);
        // (A tip is not a press on the table.)
        let space = ui.input(|i| i.key_pressed(egui::Key::Space));
        if (rushing || up) && !matches!(pressed, Some(draw::Pressed::Tip(..))) && hurried(ui, under_row(page, stage)) {
            if rushing {
                self.solo.rush(time);
            } else {
                // Space brings the same bet back; a click only moves on.
                self.solo.bets.again |= space;
                self.solo.hurry(desk.igloo.get(), time);
            }
            ui.ctx().request_repaint();
        }
        if pressed == Some(draw::Pressed::Bricks) && nav.is_none() {
            return Some(Nav::Go(Page::Bricks));
        }
        if let Some(pressed) = pressed.filter(|_| nav.is_none() && self.mode == Mode::Solo) {
            self.pressed(desk, pressed, time);
            ui.ctx().request_repaint();
        }
        nav
    }

    fn pressed(&mut self, desk: &mut Desk, pressed: draw::Pressed, time: f64) {
        use draw::Pressed;
        // The practice hand is laid for them: Deal, then Stand.
        if self.solo.practice {
            match pressed {
                Pressed::Deal => {
                    self.solo.emotes.stop();
                    self.solo.deal_pressed = true;
                    return;
                }
                Pressed::Move(Turn::Stand) | Pressed::Ask => {}
                _ => return,
            }
        }
        match pressed {
            Pressed::Bet(press) => {
                self.solo.helped = false;
                self.solo.bet(press, desk.igloo.get());
            }
            Pressed::Drop(dropped) => {
                self.solo.helped = false;
                self.solo.dropped(dropped, desk.igloo.get());
            }
            Pressed::Deal => {
                // Cards are coming: your buddy stands for them.
                self.solo.emotes.stop();
                self.deal_bets(desk, rules::fresh_seed);
            }
            // Taken by the page, which turns to Brick by Brick.
            Pressed::Bricks => {}
            Pressed::Ask => self.ask(desk),
            Pressed::Tip(chips, from) => self.tip(desk, chips, from, time),
            Pressed::Gift => {
                self.solo.helped = desk.igloo.update(walrus);
                self.solo.problem = None;
            }
            Pressed::Move(turn) => {
                // Judged on the hand as it stood.
                let save = desk.igloo.get();
                let judged = save.table.current().and_then(|round| {
                    let hand = round.hands.get(round.active()?)?;
                    let did = match turn {
                        Turn::Double => Move::Double,
                        Turn::Hit => Move::Hit,
                        Turn::Stand => Move::Stand,
                        Turn::Split => Move::Split,
                        Turn::Surrender => Move::Surrender,
                    };
                    let (double, split, surrender) = (rules::can_double(save), rules::can_split(save), rules::can_surrender(save));
                    Some(Judged::turn(&hand.cards, *round.dealer.first()?, double, split, surrender, did))
                });
                self.choose(
                    desk,
                    judged,
                    match turn {
                        Turn::Double => rules::double,
                        Turn::Hit => rules::hit,
                        Turn::Stand => rules::stand,
                        Turn::Split => rules::split,
                        Turn::Surrender => rules::surrender,
                    },
                );
            }
            Pressed::Reply(reply) => {
                let did = match reply {
                    Reply::Decline => Did::Refused,
                    Reply::EvenMoney => Did::EvenMoney,
                    Reply::Insure => Did::Insurance,
                };
                self.choose(
                    desk,
                    Some(Judged::ace(did)),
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

    /// Mr. Walrus answers by the book. The hand counts as before, but the
    /// little pay for playing by the book isn't for one he was asked about.
    fn ask(&mut self, desk: &mut Desk) {
        let save = desk.igloo.get();
        let Some(round) = save.table.current() else { return };
        let words = if round.asks {
            "No thanks, if it were me."
        } else {
            let (Some(hand), Some(&open)) = (round.active().and_then(|h| round.hands.get(h)), round.dealer.first()) else { return };
            match by_the_book(&hand.cards, open, rules::can_double(save), rules::can_split(save), rules::can_surrender(save)) {
                Move::Hit => "I’d take a card.",
                Move::Stand => "I’d stand.",
                Move::Double => "I’d double.",
                Move::Split => "Split those.",
                Move::Surrender => "I’d surrender.",
            }
        };
        let place = save.table.at();
        self.solo.asked = Some(words);
        self.solo.scene.play(ft::Clip::Nod);
        desk.igloo.update(|i| by_book::asked(i, place));
    }

    /// Tip Mr. Walrus `chips`: shells spent, never more than are to be seen.
    /// No card, bet or odds is touched.
    fn tip(&mut self, desk: &mut Desk, chips: u32, from: Option<Spot>, time: f64) {
        let save = desk.igloo.get();
        let shells = rules::in_shells(chips.into(), self.solo.unit(save));
        let seen = self.solo.purse(save).shells;
        if shells > seen || !desk.igloo.update(|s| economy::tip(s, shells)) {
            self.solo.scene.refuse(Spot::Walrus, "Not enough shells for that tip".to_owned());
            return;
        }
        let places = self.solo.places;
        if let Some(places) = places {
            let at = from.unwrap_or_else(|| {
                let c = places.tip().center();
                Spot::Held(c.x.round() as i32, c.y.round() as i32)
            });
            let to = Spot::Held(places.cx.round() as i32, (places.yb - places.pick(40.0, 26.0)).round() as i32);
            let d = places.rack_d;
            let width = |k: f32| Width::both(d * k);
            let now = self.solo.scene.now();
            self.solo.scene.flights.fly(ft::Flight::new(chips.into(), at, to, now).widths(width(0.7), width(0.55)).ms(520.0));
        }
        self.solo.scene.play(ft::Clip::Pleased);
        // A chuckle, a bigger one for a big tip.
        self.solo.thanks = Some(if let Some(words) = voices::tipped(time) {
            (words, time + 2.7)
        } else if chips >= 50 {
            ("Ho ho ho! Too kind.", time + 2.7)
        } else {
            ("Heh heh.", time + 1.9)
        });
    }

    /// A choice of yours: counted for tonight if the table took it.
    fn choose(&mut self, desk: &mut Desk, judged: Option<Judged>, change: impl FnOnce(&mut IglooSave)) {
        self.solo.asked = None;
        let judged = judged.filter(|_| !self.solo.practice);
        let before = desk.igloo.get().table.clone();
        self.act(desk, |s| {
            change(s);
            if let Some(judged) = judged.filter(|_| s.table != before) {
                by_book::chose(s, before.at(), judged.right(), judged.moved());
            }
        });
        if let Some(judged) = judged.filter(|_| desk.igloo.get().table != before) {
            self.tonight.choice(judged);
            self.solo.review.note(None, judged);
        }
    }

    /// Do something at the table.
    pub(super) fn act(&mut self, desk: &mut Desk, change: impl FnOnce(&mut IglooSave)) {
        let was_playing = desk.igloo.get().table.playing();
        let table = desk.igloo.get().table.clone();
        let money = tonight::money_of(desk.igloo.get());
        desk.igloo.update(|s| {
            change(s);
            stats::solo21(s, &table);
            rare::solo(s, &table);
        });
        let now = &desk.igloo.get().table;
        if *now != table {
            if !self.solo.practice && now.over() && !table.rounds().eq(now.rounds()) {
                now.rounds().filter(|r| !r.asks).for_each(|r| self.tonight.hands(&r.hands));
                self.tonight.money(money, tonight::money_of(desk.igloo.get()));
            }
            self.solo.changed(was_playing);
        }
    }

    /// Deal what lies on the table: every place's chips from the Walrus's left.
    pub(super) fn deal_bets(&mut self, desk: &mut Desk, seed: impl FnOnce() -> u64) {
        let mut problem = None;
        let Ok(places) = self.solo.bets.places() else { return };
        let spots: Vec<u8> = places.iter().map(|p| p.0 as u8).collect();
        let bets: Vec<(u32, [u32; 3])> = places.iter().map(|p| (p.1.main, p.1.sides)).collect();
        if bets.is_empty() {
            return;
        }
        let third = self.solo.third;
        self.act(desk, |s| problem = rules::deal_at_home_places(s, &bets, &spots, third, seed).err());
        if problem.is_none() {
            self.solo.review.clear();
        }
        self.solo.problem = problem;
    }
}

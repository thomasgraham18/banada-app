//! How a guest played (`playtest::Stats`), from real play: the counters the
//! igloo keeps anyway, and time. What was never used is what stays at zero.

use banada_core::{
    playtest::{Game, Happened, Last, Place},
    shells::Shells,
};

use super::Kept;
use crate::games::{plinko::CHIPS, save::IglooSave};

/// No input for this long and nobody is playing.
const IDLE: f64 = 120.0;
/// Frames further apart than this were a sleeping PC, not play.
const MOST_GAP: f64 = 5.0;

fn game(place: Place) -> Option<Game> {
    match place {
        Place::Room => None,
        Place::Igloo21 => Some(Game::Igloo21),
        Place::Holdem => Some(Game::Holdem),
        Place::Plinko => Some(Game::Plinko),
    }
}

fn up_to_u64(shells: Shells) -> u64 {
    u64::from(shells.up_to_u32())
}

/// The igloo's counters as last looked at.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Seen {
    hands: u64,
    hands_won: u64,
    paid_more: u64,
    poker: u64,
    poker_won: u64,
    dropped: u64,
    shells: Shells,
}

impl Seen {
    fn of(save: &IglooSave) -> Seen {
        let poker = &save.stats.holdem.solo;
        Seen {
            hands: save.stats.twentyone.solo.hands,
            hands_won: save.stats.twentyone.solo.won,
            paid_more: save.plinko.paid_more,
            poker: poker.hands,
            poker_won: poker.showdowns_won.saturating_add(poker.quiet_won),
            dropped: save.plinko.dropped,
            shells: save.shells,
        }
    }
}

#[derive(Default)]
pub struct Tracker {
    seen: Option<Seen>,
    place: Option<Place>,
    ticked: Option<f64>,
    input_at: Option<f64>,
    /// Seconds not yet a whole one.
    over: f64,
}

impl Tracker {
    /// Banada was opened.
    pub fn opened(kept: &mut Kept) {
        kept.stats.opened = kept.stats.opened.saturating_add(1);
    }

    /// The shells ran out.
    pub fn broke(&mut self, kept: &mut Kept, place: Place, save: &IglooSave) {
        kept.stats.broke = kept.stats.broke.saturating_add(1);
        kept.stats.last = Some(Last { at: place, what: Happened::Broke });
        // The refill is no win.
        self.seen = Some(Seen::of(save));
    }

    /// Every frame: `now` in seconds, whether this frame had input, and
    /// whether the window is in front.
    pub fn tick(&mut self, kept: &mut Kept, place: Place, now: f64, input: bool, focused: bool) {
        if input {
            self.input_at = Some(now);
        }
        let gap = self.ticked.replace(now).map_or(0.0, |then| (now - then).clamp(0.0, MOST_GAP));
        if self.place != Some(place) {
            self.place = Some(place);
            kept.stats.last = Some(Last { at: place, what: Happened::Looked });
        }
        let playing = focused && self.input_at.is_some_and(|at| now - at <= IDLE);
        let Some(game) = game(place).filter(|_| playing) else { return };
        self.over += gap;
        let whole = self.over.floor();
        self.over -= whole;
        let played = kept.stats.games.entry(game).or_default();
        played.seconds = played.seconds.saturating_add(whole as u64);
    }

    /// What happened at the tables since the last look. `unit`: what a chip
    /// is worth.
    pub fn watch(&mut self, kept: &mut Kept, save: &IglooSave, unit: Shells) {
        let now = Seen::of(save);
        let Some(was) = self.seen.replace(now) else {
            self.totals(kept, save);
            return;
        };
        if was == now {
            return;
        }
        let mut last = None;
        if now.hands > was.hands && save.table.over() {
            for round in save.table.rounds() {
                if let banada_core::blackjack::Stake::Shells(chips) = round.stake {
                    bet(kept, up_to_u64(unit.times(chips.into())));
                }
            }
            let gain = save.table.gain().at(unit);
            let (won, by) = gain;
            if won && by > Shells::ZERO {
                kept.stats.biggest_win = kept.stats.biggest_win.max(up_to_u64(by));
            }
            let what = match () {
                _ if by == Shells::ZERO => Happened::Pushed,
                _ if won => Happened::Won,
                _ => Happened::Lost,
            };
            last = Some((Place::Igloo21, what));
        }
        if now.poker > was.poker {
            let what = if now.poker_won > was.poker_won { Happened::Won } else { Happened::Lost };
            last = Some((Place::Holdem, what));
        }
        if now.dropped > was.dropped {
            let chip = unit.times(CHIPS[usize::from(save.plinko.chip).min(CHIPS.len() - 1)].into());
            bet(kept, up_to_u64(chip));
            let what = match now.shells.cmp(&was.shells) {
                std::cmp::Ordering::Greater => Happened::Won,
                std::cmp::Ordering::Less => Happened::Lost,
                std::cmp::Ordering::Equal => Happened::Pushed,
            };
            last = Some((Place::Plinko, what));
        }
        if let Some((at, what)) = last {
            kept.stats.last = Some(Last { at, what });
        }
        self.totals(kept, save);
    }

    /// The counts that only go up, from the igloo's.
    fn totals(&self, kept: &mut Kept, save: &IglooSave) {
        let twentyone = &save.stats.twentyone.solo;
        let stats = &mut kept.stats;
        stats.doubled = stats.doubled.max(twentyone.doubles_won.saturating_add(twentyone.doubles_lost));
        stats.split = stats.split.max(twentyone.splits);
        stats.biggest_win = stats.biggest_win.max(up_to_u64(save.plinko.best));
        let poker = &save.stats.holdem.solo;
        for (game, rounds, won) in [
            (Game::Igloo21, twentyone.hands, twentyone.won),
            (Game::Holdem, poker.hands, poker.showdowns_won.saturating_add(poker.quiet_won)),
            (Game::Plinko, save.plinko.dropped, save.plinko.paid_more),
        ] {
            if rounds > 0 {
                let played = stats.games.entry(game).or_default();
                played.rounds = played.rounds.max(rounds);
                played.won = played.won.max(won);
            }
        }
        stats.usual_bet = usual(&kept.bets);
    }
}

/// How many different bets are remembered.
const BETS: usize = 64;

fn bet(kept: &mut Kept, shells: u64) {
    if shells > 0 && (kept.bets.len() < BETS || kept.bets.contains_key(&shells)) {
        let times = kept.bets.entry(shells).or_default();
        *times = times.saturating_add(1);
        kept.stats.usual_bet = usual(&kept.bets);
    }
}

/// The bet made most often.
fn usual(bets: &std::collections::BTreeMap<u64, u64>) -> u64 {
    bets.iter().max_by_key(|(_, times)| **times).map_or(0, |(shells, _)| *shells)
}

#[cfg(test)]
mod tests;

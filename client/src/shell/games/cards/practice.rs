//! Mr. Walrus's rigged practice hand, the tour's first Igloo 21 hand: the real
//! table with its real cards and chips, over a save that is kept nowhere. You
//! get a 20, he has a blackjack, then he owns up and pushes the shells back.
//!
//! The cards are laid here and nowhere else. No real hand comes through this
//! file, and nothing of the player's is read or written: no shells, results,
//! streaks, rare hands or achievements.

use banada_core::{blackjack::in_shells, shells::Shells};

use super::{bets::Press, solo::Solo};
use crate::games::{blackjack as rules, economy, save::Igloo};
use crate::shell::games::full_table::{Flight, Spot, Width};

/// Yours: a king and a queen.
const RIGGED_HAND: [u8; 2] = [12, 24];
/// His: a king showing, an ace under it.
const RIGGED_DEALER: [u8; 2] = [38, 39];
/// What lies on the table, in chips of his.
const RIGGED_BET: u32 = 25;
/// How long "I'll have my shells back" stands before he owns up.
const OWNS_UP: f64 = 6.5;
/// The losing chips go this much slower than usual: he enjoys it.
const RAKE: f32 = 4.0;

/// Where the practice hand stands, for the tour's words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Practice {
    /// The bet lies ready.
    Bet,
    /// Your 20 is down.
    Twenty,
    /// His blackjack, and the rake.
    Taken,
    /// He admits it.
    Rigged,
}

pub(super) struct Hand {
    pub(super) igloo: Igloo,
    pub(super) solo: Solo,
    taken_at: Option<f64>,
    rigged: bool,
}

impl Hand {
    pub(super) fn new() -> Hand {
        // No folder: this save is never written.
        let mut igloo = Igloo::open(None, "");
        let unit = economy::bet_unit(igloo.get());
        igloo.update(|s| s.shells = in_shells(1000, unit));
        let mut solo = Solo::default();
        solo.practice = true;
        solo.bets.at(unit, 1000);
        (solo.bets.picked, solo.bets.up) = (2, true);
        solo.bets.press(Press::Ring(1), 1000);
        solo.scene.flights.rake = RAKE;
        solo.scene.hushed = true;
        Hand { igloo, solo, taken_at: None, rigged: false }
    }

    /// Deal: the rigged cards, and nothing from a shuffle.
    pub(super) fn deal(&mut self) {
        if self.igloo.get().table.round.is_some() {
            return;
        }
        let unit = economy::bet_unit(self.igloo.get());
        self.igloo.update(|s| {
            s.table_unit = unit;
            s.shells = s.shells.saturating_sub(in_shells(RIGGED_BET.into(), unit));
            rules::set_up(s, rules::Stake::Shells(RIGGED_BET), &RIGGED_DEALER, &[&RIGGED_HAND]);
        });
        self.solo.changed(false);
    }

    /// Time passes: after the rake, he owns up and the shells come back.
    pub(super) fn update(&mut self, time: f64, moves: bool) {
        if !self.solo.told() {
            return;
        }
        let at = *self.taken_at.get_or_insert(time);
        if self.rigged || time - at < OWNS_UP {
            return;
        }
        self.rigged = true;
        self.solo.own_up();
        let unit = self.igloo.get().table_unit;
        let back: Shells = in_shells(RIGGED_BET.into(), unit);
        self.igloo.update(|s| s.shells += back);
        if moves {
            let flight = Flight::new(RIGGED_BET.into(), Spot::Pay, Spot::Purse, self.solo.scene.now());
            self.solo.scene.flights.fly(flight.widths(Width::BET, Width::both(26.0)).ms(900.0));
        }
    }

    pub(super) fn phase(&self) -> Practice {
        match () {
            _ if self.rigged => Practice::Rigged,
            _ if self.taken_at.is_some() => Practice::Taken,
            _ if self.solo.cards_down() => Practice::Twenty,
            _ => Practice::Bet,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::blackjack::{total, Card, Outcome};

    #[test]
    fn he_takes_a_twenty_with_a_blackjack_and_gives_it_back() {
        let mut hand = Hand::new();
        let before = hand.igloo.get().shells;
        assert_eq!(hand.phase(), Practice::Bet);
        assert_eq!(hand.solo.bets.total(), RIGGED_BET, "the bet lies ready");
        hand.deal();
        let round = hand.igloo.get().table.round.clone().expect("dealt");
        assert_eq!(total(&round.hands[0].cards).0, 20);
        assert_eq!(total(&[Card(RIGGED_DEALER[0]), Card(RIGGED_DEALER[1])]).0, 21);
        hand.igloo.update(rules::stand);
        let table = &hand.igloo.get().table;
        assert!(table.over());
        assert_eq!(table.round.as_ref().and_then(|r| r.hands[0].outcome), Some(Outcome::Lose));
        assert!(hand.igloo.get().shells < before);
        hand.solo.show_told_for_test();
        hand.update(0.0, false);
        hand.update(OWNS_UP, false);
        assert_eq!(hand.phase(), Practice::Rigged);
        assert_eq!(hand.igloo.get().shells, before, "every shell comes back, and not one more");
    }
}

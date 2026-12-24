//! The chips put down for the coming round, as the drawing's `press` moves
//! them: pick a chip, click a spot. Pure: it knows chips, not shells, but for
//! remembering the last bet, which is kept in shells (what a chip is worth
//! grows with the village, and the bet must not grow with it).

use banada_core::{
    blackjack::{self as rules, MAX_BET, MIN_BET, SIDE_MAX},
    shells::Shells,
};

use crate::shell::games::full_table::Why;

/// The chips of the rack.
pub(super) const CHIPS: [u32; 5] = [5, 10, 25, 50, 100];

/// What was clicked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Press {
    /// A chip of the rack.
    Chip(usize),
    /// Your bet's ring.
    Spot,
    /// A side bet's tab.
    Side(usize),
    Double,
    Max,
    Undo,
    Clear,
    /// The last round's bet again, side bets and all, in today's chips.
    Repeat(u32, [u32; 3]),
}

/// No more goes there: what shakes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum No {
    Bet,
    /// A side bet was clicked with no bet down.
    Spot,
    Side(usize),
}

#[derive(Clone, Default, Debug)]
pub(super) struct Bets {
    /// The chip a click on a spot puts down.
    pub picked: usize,
    /// It is picked up, and lit in the rack.
    pub up: bool,
    /// What was last sent to the site, in shells.
    sent: Option<(Shells, [Shells; 3])>,
    pub main: u32,
    pub sides: [u32; 3],
    history: Vec<(u32, [u32; 3])>,
    /// The coming round these chips are for, and shells a chip then.
    round: u64,
    unit: Shells,
}

/// The bet that comes nearest to `meant` shells without going over, within the
/// table's limits and `most`.
pub(super) fn nearest_bet(meant: Shells, unit: Shells, most: u32) -> u32 {
    let chips = rules::chips_in(meant, unit);
    chips.clamp(MIN_BET, MAX_BET).min(most)
}

impl Bets {
    pub fn new() -> Bets {
        Bets { picked: 2, ..Bets::default() }
    }

    pub fn total(&self) -> u32 {
        self.main + self.sides.iter().sum::<u32>()
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// The last hand's bet, from the save, unless one was sent since.
    pub fn remember(&mut self, n: u32, unit: Shells) {
        if self.sent.is_none() {
            self.sent = Some((rules::in_shells(n.into(), unit), Default::default()));
        }
    }

    /// A bet went to the site.
    pub fn placed(&mut self, n: u32) {
        let worth = |n: u32| if n == 0 { Shells::ZERO } else { rules::in_shells(n.into(), self.unit) };
        self.sent = Some((worth(n), self.sides.map(worth)));
    }

    /// The last round sent, in today's chips.
    pub fn again(&self) -> Option<(u32, [u32; 3])> {
        let (main, sides) = self.sent?;
        let side = |s: Shells| if s == Shells::ZERO { 0 } else { nearest_bet(s, self.unit, SIDE_MAX) };
        Some((nearest_bet(main, self.unit, MAX_BET), sides.map(side)))
    }

    /// The chip lit in the rack; none when it was put down.
    pub fn lit(&self) -> usize {
        if self.up { self.picked } else { usize::MAX }
    }

    /// The bets of `round` are open, a chip is worth `unit` and `purse` chips
    /// can be afforded. A new round starts with nothing down.
    pub fn open(&mut self, round: u64, unit: Shells, purse: u32) {
        if self.round != round || self.unit != unit {
            let new = self.round != round;
            let meant = rules::in_shells(self.main.into(), self.unit);
            (self.round, self.unit) = (round, unit);
            self.history.clear();
            if new {
                (self.main, self.sides) = (0, [0; 3]);
            } else if self.main > 0 {
                // A chip is worth something else now: the same shells.
                (self.main, self.sides) = (nearest_bet(meant, unit, MAX_BET.min(purse)), [0; 3]);
            }
        }
        // More than there is now.
        self.main = self.main.min(purse);
        for i in (0..3).rev() {
            if self.total() > purse {
                self.sides[i] = 0;
            }
        }
    }

    /// The most the bet itself can be.
    pub fn most(&self, purse: u32) -> u32 {
        MAX_BET.min(purse.saturating_sub(self.sides.iter().sum()))
    }

    /// Why nothing went where `what` puts it.
    pub fn why(&self, what: Press, purse: u32) -> Why {
        let chip = CHIPS[self.picked.min(CHIPS.len() - 1)];
        match what {
            Press::Side(_) if self.main == 0 => Why::NoHand,
            Press::Side(_) if chip > SIDE_MAX => Why::TooBig,
            Press::Side(i) if self.sides[i] >= SIDE_MAX => Why::SideFull,
            Press::Side(_) => Why::Shells,
            _ if self.main >= MAX_BET || (what == Press::Double && self.main * 2 > MAX_BET) => Why::Table,
            _ if purse <= self.total() => Why::Shells,
            _ => Why::Shells,
        }
    }

    /// The bet is chosen.
    fn add(&mut self, to: Option<usize>, n: u32) {
        self.history.push((self.main, self.sides));
        match to {
            None => self.main += n,
            Some(i) => self.sides[i] += n,
        }
    }

    /// Do what was clicked. `purse`: the chips that can be afforded. A chip
    /// too large puts down what fits.
    pub fn press(&mut self, what: Press, purse: u32) -> Result<(), No> {
        let chip = CHIPS[self.picked.min(CHIPS.len() - 1)];
        let free = purse.saturating_sub(self.total());
        let room = MAX_BET.saturating_sub(self.main).min(free);
        // A spot takes a chip in hand again: the one used last.
        if matches!(what, Press::Spot | Press::Side(_)) {
            self.up = true;
        }
        match what {
            Press::Chip(i) => {
                // A click picks a chip; a click on the picked one puts it on
                // the bet.
                let again = self.up && i == self.picked;
                (self.picked, self.up) = (i.min(CHIPS.len() - 1), true);
                if again {
                    return self.press(Press::Spot, purse);
                }
            }
            Press::Repeat(main, sides) => {
                // All of it or nothing.
                if main + sides.iter().sum::<u32>() <= purse {
                    self.history.push((self.main, self.sides));
                    (self.main, self.sides) = (main, sides);
                }
            }
            Press::Spot => match chip.min(room) {
                0 => return Err(No::Bet),
                n => self.add(None, n),
            },
            Press::Side(i) => {
                if self.main == 0 {
                    return Err(No::Spot);
                }
                // A chip larger than a side bet may ever be is not for it.
                if chip > SIDE_MAX {
                    return Err(No::Side(i));
                }
                let n = chip.min(SIDE_MAX.saturating_sub(self.sides[i])).min(free);
                // A side bet is never under the least.
                if n == 0 || self.sides[i] + n < MIN_BET {
                    return Err(No::Side(i));
                }
                self.add(Some(i), n);
            }
            Press::Double => {
                if self.main == 0 || self.main > room {
                    return Err(No::Bet);
                }
                self.add(None, self.main);
            }
            Press::Max => match room {
                0 => return Err(No::Bet),
                n => self.add(None, n),
            },
            Press::Undo => {
                if let Some((main, sides)) = self.history.pop() {
                    (self.main, self.sides) = (main, sides);
                }
            }
            Press::Clear => {
                if self.total() > 0 {
                    self.history.push((self.main, self.sides));
                    (self.main, self.sides) = (0, [0; 3]);
                }
            }
        }
        Ok(())
    }

    /// Take a bet off the table: a side bet, or the bet with its side bets.
    pub fn take_off(&mut self, side: Option<usize>) {
        self.history.push((self.main, self.sides));
        match side {
            Some(i) => self.sides[i] = 0,
            None => (self.main, self.sides) = (0, [0; 3]),
        }
    }

    /// Take `chip` chips off a bet: the chip on top.
    pub fn peel(&mut self, side: Option<usize>, chip: u32) {
        let left = side.map_or(self.main, |i| self.sides[i]).saturating_sub(chip);
        if left < MIN_BET {
            return self.take_off(side);
        }
        self.history.push((self.main, self.sides));
        match side {
            Some(i) => self.sides[i] = left,
            None => self.main = left,
        }
    }

    /// The bets as they were before the page was looked at (pictures).
    #[cfg(any(test, debug_assertions, feature = "ui-testing"))]
    pub fn set(&mut self, round: u64, unit: Shells, main: u32, sides: [u32; 3]) {
        (self.round, self.unit, self.main, self.sides) = (round, unit, main, sides);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bets() -> Bets {
        let mut b = Bets::new();
        b.open(1, Shells::from(1u32), 10_000);
        b
    }

    #[test]
    fn a_click_picks_a_chip_and_the_next_puts_it_down() {
        let mut b = bets();
        // A click only picks, bet or no bet.
        b.press(Press::Chip(0), 1000).unwrap();
        assert_eq!((b.picked, b.main), (0, 0));
        // On the picked one it goes down.
        b.press(Press::Chip(0), 1000).unwrap();
        assert_eq!((b.picked, b.main), (0, 5));
        b.press(Press::Chip(4), 1000).unwrap();
        assert_eq!((b.picked, b.main), (4, 5));
        b.press(Press::Chip(4), 1000).unwrap();
        b.press(Press::Spot, 1000).unwrap();
        // 5 + 100 + what fits of the next 100.
        assert_eq!(b.main, 200);
        assert_eq!(b.press(Press::Spot, 1000), Err(No::Bet));
    }

    #[test]
    fn side_bets_need_a_bet_and_stop_at_25() {
        let mut b = bets();
        assert_eq!(b.press(Press::Side(0), 1000), Err(No::Spot));
        b.press(Press::Spot, 1000).unwrap();
        b.press(Press::Side(1), 1000).unwrap();
        assert_eq!(b.sides, [0, 25, 0]);
        assert_eq!(b.press(Press::Side(1), 1000), Err(No::Side(1)));
        // The 100 is not for a side bet, even an empty one.
        b.press(Press::Chip(4), 1000).unwrap();
        assert_eq!(b.press(Press::Side(0), 1000), Err(No::Side(0)));
    }

    #[test]
    fn the_purse_is_never_passed_and_a_chip_too_large_puts_down_what_fits() {
        let mut b = bets();
        b.press(Press::Spot, 37).unwrap();
        b.press(Press::Spot, 37).unwrap();
        assert_eq!((b.main, b.press(Press::Double, 37)), (37, Err(No::Bet)));
        assert_eq!(b.press(Press::Side(0), 37), Err(No::Side(0)));
        // Three chips left are under the least side bet.
        let mut b = bets();
        b.press(Press::Spot, 28).unwrap();
        assert_eq!(b.press(Press::Side(0), 28), Err(No::Side(0)));
        assert_eq!(b.total(), 25);
        b.press(Press::Max, 28).unwrap();
        assert_eq!(b.total(), 28);
    }

    #[test]
    fn double_max_undo_and_clear_are_one_step_each() {
        let mut b = bets();
        b.press(Press::Spot, 1000).unwrap();
        b.press(Press::Side(2), 1000).unwrap();
        b.press(Press::Double, 1000).unwrap();
        b.press(Press::Max, 1000).unwrap();
        assert_eq!((b.main, b.sides), (200, [0, 0, 25]));
        b.press(Press::Clear, 1000).unwrap();
        assert_eq!(b.total(), 0);
        for want in [(200, 25), (50, 25), (25, 25), (25, 0), (0, 0)] {
            b.press(Press::Undo, 1000).unwrap();
            assert_eq!((b.main, b.sides[2]), want);
        }
        assert!(!b.can_undo());
    }

    #[test]
    fn a_new_round_is_empty_and_repeat_is_the_last_one_side_bets_and_all() {
        let mut b = bets();
        b.press(Press::Spot, 1000).unwrap();
        b.press(Press::Spot, 1000).unwrap();
        b.press(Press::Side(0), 1000).unwrap();
        b.placed(50);
        b.open(2, Shells::from(1u32), 1000);
        assert_eq!((b.main, b.sides), (0, [0; 3]));
        assert_eq!(b.again(), Some((50, [25, 0, 0])));
        b.press(Press::Repeat(50, [25, 0, 0]), 1000).unwrap();
        assert_eq!((b.main, b.sides), (50, [25, 0, 0]));
        // A chip worth twice as much: half the chips.
        b.open(3, Shells::from(2u32), 1000);
        assert_eq!(b.again().map(|a| a.0), Some(25));
        // All of it or nothing.
        b.press(Press::Repeat(25, [15, 0, 0]), 30).unwrap();
        assert_eq!(b.total(), 0);
    }

    #[test]
    fn the_saves_last_bet_is_what_repeat_offers_until_one_is_sent() {
        let mut b = bets();
        b.remember(30, Shells::from(1u32));
        assert_eq!(b.again(), Some((30, [0; 3])));
        b.press(Press::Spot, 1000).unwrap();
        b.placed(25);
        b.remember(100, Shells::from(1u32));
        assert_eq!(b.again(), Some((25, [0; 3])));
    }
}

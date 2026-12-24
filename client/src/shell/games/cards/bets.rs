//! What lies on the table before a deal: the picked chip, up to three places
//! with their bet and side bets, the steps Undo takes back, and the bet as it
//! is remembered from hand to hand (in shells, never in chips: what a chip is
//! worth grows with the village, and the bet must not grow with it).
//!
//! `press` follows the approved drawing's `press`. It knows no screen: the
//! table draws what changed.

use banada_core::{
    blackjack::{self as rules, MAX_BET, MIN_BET, SIDE_MAX},
    shells::Shells,
};

use crate::{games::economy::Treat, shell::games::full_table::Why};

/// What the chips of the rack are worth, in chips.
pub(super) const CHIPS: [u32; 5] = [5, 10, 25, 50, 100];
/// The places, by where they are on the table: left, middle, right. The first
/// hand is always the middle one.
pub(super) const MIDDLE: usize = 1;

/// One place's bet and its side bets (Pairs, 21+3, Bounty), in chips.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct PlaceBet {
    pub main: u32,
    pub sides: [u32; 3],
}

impl PlaceBet {
    pub fn total(&self) -> u32 {
        self.main + self.sides.iter().sum::<u32>()
    }
}

/// What is pressed while betting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Press {
    /// A chip of the rack.
    Chip(usize),
    /// A place's ring (or its "+ hand").
    Ring(usize),
    /// A side bet's tab at a place.
    Tab(usize, usize),
    Undo,
    Clear,
    Double,
    Max,
    /// The last round again: every hand and side bet, in today's chips.
    Repeat([PlaceBet; 3]),
    Treat(Treat),
}

/// What shakes because no more goes there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Full {
    Pile(usize),
    Ring(usize),
    Side(usize, usize),
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Meant {
    main: Shells,
    sides: [Shells; 3],
}

#[derive(Clone, Debug)]
pub(super) struct Bets {
    pub on: [PlaceBet; 3],
    /// The chip a press on a place puts down: it stays picked.
    pub picked: usize,
    /// It is picked up, and lit in the rack.
    pub up: bool,
    /// A treat is bet instead: the chips wait, out of sight.
    pub treat: Option<Treat>,
    history: Vec<[PlaceBet; 3]>,
    /// Where a chip was last put: what ×2 and Max go on.
    last: usize,
    /// The shells the player chose.
    meant: Option<[Meant; 3]>,
    /// Shells a chip when the bets were last looked at.
    unit: Option<Shells>,
}

impl Default for Bets {
    fn default() -> Self {
        Bets { on: Default::default(), picked: 0, up: false, treat: None, history: Vec::new(), last: MIDDLE, meant: None, unit: None }
    }
}

/// The multiple of 5 chips nearest to `meant` shells, at least 5 and at most
/// `most`; 0 when nothing was meant or nothing fits.
fn nearest(meant: Shells, unit: Shells, most: u32) -> u32 {
    super::nearest_bet(meant, unit, most)
}

impl Bets {
    /// Everything on the table, in chips.
    pub fn total(&self) -> u32 {
        self.on.iter().map(PlaceBet::total).sum()
    }

    /// The bets of the hands alone.
    pub fn mains(&self) -> u32 {
        self.on.iter().map(|p| p.main).sum()
    }

    pub fn side_total(&self) -> u32 {
        self.total() - self.mains()
    }

    /// Does an outer place have a bet?
    pub fn outer(&self) -> bool {
        self.treat.is_none() && (self.on[0].main > 0 || self.on[2].main > 0)
    }

    /// What may still go on the bet at `spot` with `purse` chips in all: each
    /// hand has its own top bet.
    pub fn room(&self, spot: usize, purse: u32) -> u32 {
        MAX_BET.saturating_sub(self.on[spot].main).min(purse.saturating_sub(self.total()))
    }

    /// The place ×2 and Max go on: where a chip was last put, else one with a
    /// bet, the middle first.
    fn target(&self) -> usize {
        match () {
            _ if self.on[self.last].main > 0 => self.last,
            _ => [MIDDLE, 0, 2].into_iter().find(|i| self.on[*i].main > 0).unwrap_or(MIDDLE),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty() || self.treat.is_some()
    }

    pub fn can_clear(&self) -> bool {
        self.total() > 0 || self.treat.is_some()
    }

    pub fn can_double(&self, purse: u32) -> bool {
        let n = self.on[self.target()].main;
        self.treat.is_none() && n > 0 && n <= self.room(self.target(), purse)
    }

    pub fn can_max(&self, purse: u32) -> bool {
        // After a treat the table is taken to be empty again.
        if self.treat.is_some() {
            return purse >= MIN_BET;
        }
        self.room(self.target(), purse) > 0
    }

    /// What Max would bring the bet it goes on to.
    pub fn most(&self, purse: u32) -> u32 {
        match self.treat {
            Some(_) => MAX_BET.min(purse),
            None => self.on[self.target()].main + self.room(self.target(), purse),
        }
    }

    /// One press. `purse`: the chips there are in all, those on the table
    /// included. Returns what should shake, if nothing more goes there.
    pub fn press(&mut self, press: Press, purse: u32) -> Option<Full> {
        match press {
            Press::Treat(treat) => {
                self.treat = (self.treat != Some(treat)).then_some(treat);
                None
            }
            Press::Undo if self.treat.is_some() => {
                self.treat = None;
                None
            }
            Press::Undo => {
                if let Some(before) = self.history.pop() {
                    self.on = before;
                    self.keep_within(purse);
                    self.chose();
                }
                None
            }
            Press::Clear => {
                self.treat = None;
                if self.total() > 0 {
                    self.history.push(self.on);
                    self.on = Default::default();
                    self.chose();
                }
                None
            }
            Press::Chip(chip) => {
                // A click picks a chip; a click on the picked one puts it on
                // the middle place.
                if self.up && chip == self.picked {
                    self.press(Press::Ring(MIDDLE), purse)
                } else {
                    self.after_a_treat();
                    (self.picked, self.up) = (chip.min(CHIPS.len() - 1), true);
                    None
                }
            }
            Press::Ring(spot) => {
                // The first hand is the middle one.
                let middle_first = spot != MIDDLE && self.on[spot].main == 0 && (self.mains() == 0 || self.treat.is_some());
                if middle_first {
                    return Some(Full::Ring(MIDDLE));
                }
                self.after_a_treat();
                // With no chip in hand, the one used last.
                self.up = true;
                let n = CHIPS[self.picked].min(self.room(spot, purse));
                if n == 0 {
                    return Some(Full::Pile(spot));
                }
                self.put(|on| on[spot].main += n, spot);
                None
            }
            Press::Tab(spot, side) => {
                self.after_a_treat();
                self.up = true;
                if self.on[spot].main == 0 {
                    return Some(Full::Ring(spot));
                }
                // A chip larger than a side bet may ever be is not for it.
                if CHIPS[self.picked] > SIDE_MAX {
                    return Some(Full::Side(spot, side));
                }
                let now = self.on[spot].sides[side];
                let n = CHIPS[self.picked].min(SIDE_MAX - now.min(SIDE_MAX)).min(purse.saturating_sub(self.total()));
                // Under the least a side bet may be it would be refused.
                if n == 0 || now + n < MIN_BET {
                    return Some(Full::Side(spot, side));
                }
                self.put(|on| on[spot].sides[side] += n, spot);
                None
            }
            Press::Double => {
                if self.can_double(purse) {
                    let spot = self.target();
                    let n = self.on[spot].main;
                    self.put(|on| on[spot].main += n, spot);
                }
                None
            }
            Press::Repeat(bets) => {
                // All of it or nothing.
                if bets.iter().map(PlaceBet::total).sum::<u32>() <= purse {
                    self.after_a_treat();
                    self.put(|on| *on = bets, MIDDLE);
                    self.keep_within(purse);
                }
                None
            }
            Press::Max => {
                self.after_a_treat();
                let (spot, n) = (self.target(), self.room(self.target(), purse));
                if n > 0 {
                    self.put(|on| on[spot].main += n, spot);
                }
                None
            }
        }
    }

    /// The chip lit in the rack; none when it was put down.
    pub fn lit(&self) -> usize {
        if self.up { self.picked } else { usize::MAX }
    }

    /// `last` round's bets, `(spot, bet)` in chips of `then` shells, in today's.
    pub fn again(&self, last: &[(usize, PlaceBet)], then: Shells) -> Option<[PlaceBet; 3]> {
        let unit = self.unit?;
        let now = |n: u32, most: u32| nearest(if n == 0 { Shells::ZERO } else { rules::in_shells(n.into(), then) }, unit, most);
        let mut bets: [PlaceBet; 3] = Default::default();
        for &(spot, bet) in last {
            bets[spot.min(2)] = PlaceBet { main: now(bet.main, MAX_BET), sides: bet.sides.map(|s| now(s, SIDE_MAX)) };
        }
        (!last.is_empty()).then_some(bets)
    }

    /// Take a bet off the table: a side bet, or a hand's bet with its side
    /// bets. False: the middle hand stays while another has a bet.
    pub fn take_off(&mut self, spot: usize, side: Option<usize>) -> bool {
        match side {
            Some(side) => self.put(|on| on[spot].sides[side] = 0, spot),
            None => {
                if spot == MIDDLE && self.outer() {
                    return false;
                }
                self.put(|on| on[spot] = PlaceBet::default(), spot);
            }
        }
        true
    }

    /// Take `chip` chips off a bet: the chip on top. A hand's bet that would
    /// be under the least goes altogether. False: it stays (see `take_off`).
    pub fn peel(&mut self, spot: usize, side: Option<usize>, chip: u32) -> bool {
        match side {
            Some(side) => {
                let left = self.on[spot].sides[side].saturating_sub(chip);
                self.put(|on| on[spot].sides[side] = if left < MIN_BET { 0 } else { left }, spot);
            }
            None => {
                let left = self.on[spot].main.saturating_sub(chip);
                if left < MIN_BET {
                    return self.take_off(spot, None);
                }
                self.put(|on| on[spot].main = left, spot);
            }
        }
        true
    }

    /// A chip after a treat starts the bet anew.
    fn after_a_treat(&mut self) {
        if self.treat.take().is_some() {
            self.history.push(self.on);
            self.on = Default::default();
        }
    }

    fn put(&mut self, change: impl FnOnce(&mut [PlaceBet; 3]), spot: usize) {
        self.history.push(self.on);
        change(&mut self.on);
        self.last = spot;
        self.chose();
    }

    /// The player has chosen what lies there now.
    fn chose(&mut self) {
        let unit = self.unit.unwrap_or(Shells::ZERO);
        let worth = |n: u32| if n == 0 { Shells::ZERO } else { rules::in_shells(n.into(), unit) };
        self.meant = Some(self.on.map(|p| Meant { main: worth(p.main), sides: p.sides.map(worth) }));
    }

    /// Never more than there is: the purse may have shrunk since.
    pub fn keep_within(&mut self, purse: u32) {
        for spot in [0, 2, MIDDLE] {
            for side in (0..3).rev() {
                if self.total() > purse {
                    self.on[spot].sides[side] = 0;
                }
            }
        }
        for spot in [0, 2, MIDDLE] {
            let over = self.total().saturating_sub(purse).max(self.on[spot].main.saturating_sub(MAX_BET));
            if over > 0 {
                let main = self.on[spot].main.saturating_sub(over);
                self.on[spot].main = if main < MIN_BET { 0 } else { main };
            }
            if self.on[spot].main == 0 {
                self.on[spot].sides = [0; 3];
            }
        }
    }

    /// A chip is worth `unit` now: keep as near as can be to the same shells,
    /// and never more than there is.
    pub fn at(&mut self, unit: Shells, purse: u32) {
        if self.unit.replace(unit) != Some(unit) {
            if let Some(meant) = self.meant {
                for (bet, meant) in self.on.iter_mut().zip(meant) {
                    bet.main = nearest(meant.main, unit, MAX_BET);
                    bet.sides = meant.sides.map(|s| nearest(s, unit, SIDE_MAX));
                }
                self.history.clear();
            }
        }
        self.keep_within(purse);
    }

    /// The next hand: the table starts empty. `again` puts the last one back.
    pub fn clear_for_next(&mut self, unit: Shells) {
        self.history.clear();
        self.on = Default::default();
        self.unit = Some(unit);
        self.last = MIDDLE;
        self.meant = None;
    }

    /// Why nothing more goes where `press` puts it.
    pub fn why(&self, press: Press, _purse: u32) -> Why {
        let hand = |spot: usize, want: u32| if MAX_BET.saturating_sub(self.on[spot].main) < want { Why::Table } else { Why::Shells };
        match press {
            Press::Ring(spot) if spot != MIDDLE && self.on[spot].main == 0 && self.mains() == 0 => Why::Middle,
            Press::Tab(spot, _) if self.on[spot].main == 0 => Why::NoHand,
            Press::Tab(..) if CHIPS[self.picked] > SIDE_MAX => Why::TooBig,
            Press::Tab(spot, side) if self.on[spot].sides[side] >= SIDE_MAX => Why::SideFull,
            Press::Tab(..) => Why::Shells,
            Press::Ring(spot) => hand(spot, 1),
            Press::Double => hand(self.target(), self.on[self.target()].main),
            _ => hand(self.target(), 1),
        }
    }

    /// The places to deal to, from the Walrus's left (our right), with where
    /// each is. `Err`: a bet is under the table's least.
    pub fn places(&self) -> Result<Vec<(usize, PlaceBet)>, ()> {
        let all: Vec<_> = [2, MIDDLE, 0].into_iter().filter(|i| self.on[*i].main > 0).map(|i| (i, self.on[i])).collect();
        if all.iter().any(|(_, p)| p.main < MIN_BET) { Err(()) } else { Ok(all) }
    }
}

#[cfg(debug_assertions)]
impl Bets {
    /// What was just set up is what was chosen, at chips of `unit`.
    pub fn keep(&mut self, unit: Shells) {
        self.unit = Some(unit);
        self.chose();
    }
}

#[cfg(test)]
#[path = "bets_tests.rs"]
mod tests;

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

use crate::shell::games::full_table::Why;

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
    /// A chip by its number with a side bet's key: (place, side, chip). The
    /// picked chip stays.
    Quick(usize, usize, usize),
    Undo,
    Clear,
    Double,
    Max,
    /// The last round again: every hand and side bet, in today's chips.
    Repeat([PlaceBet; 3]),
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
    history: Vec<[PlaceBet; 3]>,
    /// Repeat was pressed too early: do it once the table is clear.
    pub again: bool,
    /// Where a chip was last put: what ×2 and Max go on.
    last: usize,
    /// The hand the number keys feed: it glows. The arrows move it.
    pub cursor: usize,
    /// The shells the player chose.
    meant: Option<[Meant; 3]>,
    /// Shells a chip when the bets were last looked at.
    unit: Option<Shells>,
}

impl Default for Bets {
    fn default() -> Self {
        Bets { on: Default::default(), picked: 0, up: false, history: Vec::new(), again: false, last: MIDDLE, cursor: MIDDLE, meant: None, unit: None }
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

    /// Does an outer place have a bet?
    pub fn outer(&self) -> bool {
        self.on[0].main > 0 || self.on[2].main > 0
    }

    /// What may still go on the bet at `spot` with `purse` chips in all: each
    /// hand has its own top bet.
    pub fn room(&self, spot: usize, purse: u32) -> u32 {
        MAX_BET.saturating_sub(self.on[spot].main).min(purse.saturating_sub(self.total()))
    }

    /// The place ×2 and Max go on: where a chip was last put, else one with a
    /// bet, the middle first.
    pub fn target(&self) -> usize {
        match () {
            _ if self.on[self.last].main > 0 => self.last,
            _ => [MIDDLE, 0, 2].into_iter().find(|i| self.on[*i].main > 0).unwrap_or(MIDDLE),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn can_clear(&self) -> bool {
        self.total() > 0
    }

    pub fn can_double(&self, purse: u32) -> bool {
        let n = self.on[self.target()].main;
        n > 0 && n <= self.room(self.target(), purse)
    }

    pub fn can_max(&self, purse: u32) -> bool {
        self.max_step(purse).is_some()
    }

    /// What Max would bring the bet it goes on to.
    pub fn most(&self, purse: u32) -> u32 {
        self.on[self.target()].main + self.room(self.target(), purse)
    }

    /// What one more press of Max makes of the table: the first of these that
    /// puts anything down. The bet of the hand a chip last went on; its side
    /// bets; the other hands' bets; their side bets. `None`: all is filled.
    fn max_step(&self, purse: u32) -> Option<[PlaceBet; 3]> {
        let at = self.target();
        let others: Vec<usize> = [2, MIDDLE, 0].into_iter().filter(|p| *p != at).collect();
        let mut on = self.on;
        // In fives, as the chips are.
        let mut left = purse.saturating_sub(self.total()) / MIN_BET * MIN_BET;
        let mut fill = |n: &mut u32, most: u32| {
            let put = most.saturating_sub(*n).min(left);
            (*n, left) = (*n + put, left - put);
            put > 0
        };
        for (spots, sides) in [(&[at][..], false), (&[at][..], true), (&others[..], false), (&others[..], true)] {
            let mut any = false;
            for &p in spots {
                match sides {
                    false => any |= fill(&mut on[p].main, MAX_BET),
                    true if on[p].main > 0 => on[p].sides.iter_mut().for_each(|n| any |= fill(n, SIDE_MAX)),
                    true => {}
                }
            }
            if any {
                return Some(on);
            }
        }
        None
    }

    /// An arrow: to the next hand, and past the last one to a new one (on the
    /// right while that is free).
    pub fn step(&mut self, right: bool) {
        let mut row: Vec<usize> = (0..3).filter(|&i| self.on[i].main > 0).collect();
        match () {
            _ if row.is_empty() => row.push(MIDDLE),
            _ => row.extend([MIDDLE, 2, 0].into_iter().find(|&i| self.on[i].main == 0)),
        }
        let at = row.iter().position(|&i| i == self.cursor).or_else(|| row.iter().position(|&i| i == MIDDLE)).unwrap_or(0);
        let next = if right { (at + 1).min(row.len() - 1) } else { at.saturating_sub(1) };
        self.cursor = row[next];
    }

    /// One press. `purse`: the chips there are in all, those on the table
    /// included. Returns what should shake, if nothing goes there.
    pub fn press(&mut self, press: Press, purse: u32) -> Option<Full> {
        let free = purse.saturating_sub(self.total());
        let chip = CHIPS[self.picked];
        match press {
            Press::Undo => {
                if let Some(before) = self.history.pop() {
                    self.on = before;
                    self.keep_within(purse);
                    self.chose();
                }
                None
            }
            Press::Clear => {
                if self.total() > 0 {
                    self.history.push(self.on);
                    self.on = Default::default();
                    self.cursor = MIDDLE;
                    self.chose();
                }
                None
            }
            // A click on a chip only picks it up.
            Press::Chip(chip) => {
                (self.picked, self.up) = (chip.min(CHIPS.len() - 1), true);
                None
            }
            Press::Ring(spot) => {
                // The first hand is the middle one.
                if spot != MIDDLE && self.on[spot].main == 0 && self.mains() == 0 {
                    return Some(Full::Ring(MIDDLE));
                }
                if !self.up {
                    return Some(Full::Ring(spot));
                }
                // A chip too large for the hand puts down what fits.
                let n = chip.min(MAX_BET.saturating_sub(self.on[spot].main));
                if n == 0 || n > free {
                    return Some(Full::Pile(spot));
                }
                self.put(|on| on[spot].main += n, spot);
                None
            }
            Press::Tab(spot, side) => {
                // A side bet with no hand under it brings the smallest chip to
                // the ring, in the same step (one Undo takes both).
                let bare = self.on[spot].main == 0;
                if bare && !self.up {
                    return Some(Full::Ring(spot));
                }
                if bare && spot != MIDDLE && self.mains() == 0 {
                    return Some(Full::Ring(MIDDLE));
                }
                let along = if bare { CHIPS[0] } else { 0 };
                let now = self.on[spot].sides[side];
                let n = chip.min(SIDE_MAX.saturating_sub(now));
                // Under the least a side bet may be it would be refused.
                if !self.up || n == 0 || n + along > free || now + n < MIN_BET {
                    return Some(Full::Side(spot, side));
                }
                self.put(
                    |on| {
                        on[spot].main += along;
                        on[spot].sides[side] += n;
                    },
                    spot,
                );
                None
            }
            Press::Quick(spot, side, chip) => {
                let kept = (self.picked, self.up);
                (self.picked, self.up) = (chip.min(CHIPS.len() - 1), true);
                let full = self.press(Press::Tab(spot, side), purse);
                (self.picked, self.up) = kept;
                full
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
                    self.up = false;
                    self.put(|on| *on = bets, MIDDLE);
                    self.keep_within(purse);
                }
                None
            }
            Press::Max => {
                let at = self.target();
                if let Some(next) = self.max_step(purse) {
                    self.put(|on| *on = next, at);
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

    fn put(&mut self, change: impl FnOnce(&mut [PlaceBet; 3]), spot: usize) {
        self.cursor = spot;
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
            Press::Tab(spot, _) if spot != MIDDLE && self.on[spot].main == 0 && self.mains() == 0 => Why::Middle,
            Press::Ring(_) | Press::Tab(..) if !self.up => Why::NoChip,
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

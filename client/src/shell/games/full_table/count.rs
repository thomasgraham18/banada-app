//! A big win's count, as times only: when each chip lands, what the number
//! shows by then, and when the last hit comes (`Big.count` on the approved
//! page). It paints nothing and plays nothing, so a table can be asked about
//! any moment. Amounts are chips, times egui's seconds.

use banada_core::blackjack::{self as rules, Card};

/// A step's chip flies this long and lands on the step.
pub(in crate::shell::games) const FLIGHT: f64 = 0.3;
/// A small win's one flight a pile, and how far apart they leave.
pub(in crate::shell::games) const SMALL_FLIGHT: f64 = 0.42;
const APART: f64 = 0.06;
/// The most the last of them may leave after the first, so that a small win is
/// never slow however many piles it pays.
const APART_ALL: f64 = 0.18;
/// The wait before a big number's first step.
const LEAD: f64 = 0.3;
/// The number burns from this many top bets.
const BURNS: f64 = 2.5;

/// By tier: steps, seconds, and the breath before the last hit.
const TIERS: [(usize, f64, f64); 4] = [(5, 0.6, 0.0), (10, 1.1, 0.09), (15, 1.9, 0.17), (20, 2.9, 0.26)];

/// How big a win of `gain` is: from half a top bet, one, and two and a half.
pub(in crate::shell::games) fn tier(gain: u64, top: u32) -> u8 {
    let tops = gain as f64 / f64::from(top.max(1));
    match () {
        _ if tops >= BURNS => 3,
        _ if tops >= 1.0 => 2,
        _ if tops >= 0.5 => 1,
        _ => 0,
    }
}

/// One of your hands at his turn: its cards, what rides on it, and whether it
/// was given up.
pub(in crate::shell::games) type Mine<'a> = (&'a [Card], u64, bool);

/// Where his hand ends from `hard` (aces as one), by the table's rules: he
/// draws to 17 and stands on every one. 17 to 21, then bust. Any card is as
/// likely as in a full shoe.
fn ends(hard: u32, ace: bool, share: f64, out: &mut [f64; 6]) {
    let total = if ace && hard + 10 <= 21 { hard + 10 } else { hard };
    if total >= 17 {
        out[(total.min(22) - 17) as usize] += share;
        return;
    }
    for card in 1..=13u32 {
        ends(hard + card.min(10), ace || card == 1, share / 13.0, out);
    }
}

/// Is the round still open: could what you have standing go either way? Judged
/// from what everyone can see, his open card `up` and your own cards, and the
/// fact that he has no blackjack. His hidden card is never asked.
fn open_round(up: Card, mine: &[Mine]) -> bool {
    let mut end = [0.0; 6];
    let ace = up.rank() == 1;
    // (Under an ace no ten, under a ten no ace: he has looked.)
    let under: Vec<u32> = (1..=13).filter(|c: &u32| !(ace && *c >= 10) && !(up.value() == 10 && *c == 1)).collect();
    for card in &under {
        ends(up.value() + (*card).min(10), ace || *card == 1, 1.0 / under.len() as f64, &mut end);
    }
    let (mut won, mut staked, mut dead) = (0.0, 0u64, 0u64);
    for &(cards, stake, given_up) in mine {
        let total = rules::total(cards).0;
        if given_up || total > 21 {
            dead += stake;
            continue;
        }
        let chance: f64 = end.iter().enumerate().map(|(i, share)| {
            let his = 17 + i as u32;
            share * if his > 21 || total > his { 1.0 } else if total == his { 0.5 } else { 0.0 }
        }).sum();
        won += chance * stake as f64;
        staked += stake;
    }
    // What still stands is most of what you put down, and near even.
    staked > 0 && staked >= dead && (0.2..=0.75).contains(&(won / staked as f64))
}

/// How many rounds "lately" is.
const LATELY: usize = 12;

/// When his hidden card is turned slowly: it stays something special.
#[derive(Clone, Default, PartialEq, Debug)]
pub(in crate::shell::games) struct Reveal {
    /// What rode on each of your last rounds.
    lately: std::collections::VecDeque<u64>,
    /// No slow turn before this round.
    from: u64,
    /// Every round, whatever it holds: the test tools' scene of it.
    pub sure: bool,
}

impl Reveal {
    /// His turn begins in round `n`: is it a slow one? Only when the round is
    /// still open, for at least what you usually put down lately, then only
    /// now and then (`roll`, any random number), and never soon after the last.
    pub fn slow(&mut self, n: u64, up: Card, mine: &[Mine], roll: u64) -> bool {
        let riding: u64 = mine.iter().map(|m| m.1).sum();
        let mut lately: Vec<u64> = self.lately.iter().copied().collect();
        lately.sort_unstable();
        let usual = lately.get(lately.len() / 2).copied().unwrap_or(0);
        self.lately.push_back(riding);
        if self.lately.len() > LATELY {
            self.lately.pop_front();
        }
        if !self.sure && (n < self.from || riding == 0 || riding < usual || !roll.is_multiple_of(2) || !open_round(up, mine)) {
            return false;
        }
        self.from = n + 9 + (roll >> 8) % 8;
        true
    }

    /// The number to draw with: a real one, and in tests one that never lands.
    pub fn roll() -> u64 {
        if cfg!(test) { 1 } else { rules::fresh_seed() }
    }
}

/// One note of the count.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Step {
    pub at: f64,
    /// Which pile gets a chip now, and how much it is. `None`: nothing is paid
    /// anywhere (a side bet's win already lies there).
    pub pile: Option<(usize, u64)>,
    /// The number from here on.
    pub shown: u64,
}

#[derive(Clone, PartialEq, Debug)]
pub(in crate::shell::games) struct Count {
    pub from: u64,
    pub to: u64,
    pub top: u32,
    pub tier: u8,
    pub start: f64,
    pub steps: Vec<Step>,
    /// When the last hit comes.
    pub lands: f64,
}

impl Count {
    /// From `from` (what was counted already) to `to`, `piles` being what each
    /// paid pile gets. `moves` false: it is all there at once.
    pub fn new(from: u64, to: u64, piles: &[u64], top: u32, start: f64, moves: bool) -> Count {
        let from = from.min(to);
        let gain = to - from;
        let tier = tier(gain, top);
        let (n, secs, breath) = TIERS[usize::from(tier)];
        let n = n.max(piles.len());
        // Each gap is shorter than the one before.
        let weight = |i: usize| 1.0 - 0.62 * (i as f64 / (n - 1) as f64).powf(0.8);
        let sum: f64 = (0..n).map(weight).sum();
        let first = start + if tier > 0 { LEAD } else { 0.0 };
        let m = piles.len();
        let share = |k: usize| (n / m + usize::from(k < n % m)) as u128;
        let part = |k: usize, paid: u128| ((u128::from(piles[k]) * paid * 2 + share(k)) / (share(k) * 2)) as u64;
        let mut at = first;
        let steps = (0..n)
            .map(|i| {
                if i > 0 {
                    at += weight(i - 1) / sum * secs;
                }
                let pile = (m > 0).then(|| {
                    let (k, paid) = (i % m, (i / m) as u128);
                    (k, part(k, paid + 1) - part(k, paid))
                });
                let shown = from + ((u128::from(gain) * (i as u128 + 1) * 2 + n as u128) / (n as u128 * 2)) as u64;
                Step { at: if moves { at } else { start }, pile, shown }
            })
            .collect();
        let mut count = Count { from, to, top, tier, start, steps, lands: start };
        if moves {
            // A small win's chips may still be in the air at the last note.
            let flying = if tier == 0 && m > 0 { start + count.leaves(m - 1) + SMALL_FLIGHT } else { start };
            count.lands = (at + breath).max(flying);
        }
        count
    }

    /// The same in at most `secs`, for a table whose clock runs on.
    pub fn within(mut self, secs: f64) -> Count {
        let k = (secs / (self.lands - self.start)).min(1.0);
        if k < 1.0 {
            for at in self.steps.iter_mut().map(|s| &mut s.at).chain([&mut self.lands]) {
                *at = self.start + (*at - self.start) * k;
            }
        }
        self
    }

    /// How much of what is paid hasn't left yet. (A small win leaves at once.)
    pub fn to_leave(&self, now: f64) -> u64 {
        let waits = |s: &&Step| self.tier > 0 && now < s.at - FLIGHT;
        self.steps.iter().filter(waits).filter_map(|s| s.pile).map(|p| p.1).sum()
    }

    /// How much of what is paid is there, a chip a note.
    pub fn arrived(&self, now: f64) -> u64 {
        self.steps.iter().take(self.done(now)).filter_map(|s| s.pile).map(|p| p.1).sum()
    }

    /// How long after the start a small win's flight to pile `k` leaves.
    pub fn leaves(&self, k: usize) -> f64 {
        let piles = self.steps.iter().filter_map(|s| s.pile).map(|p| p.0 + 1).max().unwrap_or(0);
        k as f64 * APART.min(APART_ALL / piles.saturating_sub(1).max(1) as f64)
    }

    pub fn landed(&self, now: f64) -> bool {
        now >= self.lands
    }

    /// How many notes have sounded.
    pub fn done(&self, now: f64) -> usize {
        if self.landed(now) { self.steps.len() } else { self.steps.iter().take_while(|s| s.at <= now).count() }
    }

    /// What the number reads at `now`.
    pub fn shown(&self, now: f64) -> u64 {
        if self.landed(now) {
            return self.to;
        }
        self.done(now).checked_sub(1).map_or(self.from, |i| self.steps[i].shown)
    }

    /// From this many chips the number burns.
    pub fn burning(&self, shown: u64) -> bool {
        shown as f64 >= BURNS * f64::from(self.top)
    }

    /// When it first burns, if it ever does.
    pub fn burns_at(&self) -> Option<f64> {
        if self.tier == 0 {
            return None;
        }
        if self.burning(self.from) {
            return Some(self.start);
        }
        self.steps.iter().find(|s| self.burning(s.shown)).map(|s| s.at)
    }

    /// How hot the number is, 0 to 1.
    pub fn heat(&self, now: f64) -> f32 {
        (self.shown(now) as f64 / (BURNS * f64::from(self.top))).min(1.0) as f32
    }

    /// End it at `now`: everything is there and the hit comes. False if it had.
    pub fn skip(&mut self, now: f64) -> bool {
        if self.landed(now) {
            return false;
        }
        self.lands = now;
        self.steps.iter_mut().for_each(|s| s.at = s.at.min(now));
        true
    }
}

#[cfg(test)]
#[path = "count_tests.rs"]
mod tests;

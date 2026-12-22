//! Igloo 21's rules, for fun only, as at an online casino's table: eight
//! decks, the dealer stands on every 17 and looks for a blackjack first,
//! blackjack pays 3 to 2, double on any two cards (after a split too), split
//! two cards of the same value up to four hands (split aces get one card
//! each), insurance pays 2 to 1, even money, late surrender. The last three
//! are for shells only: half a treat is no treat.
//!
//! The table is part of its owner's save: the shoe is a seed and how many
//! cards are gone, so a hand goes on exactly as it was after a restart. The
//! stake leaves the purse when the cards are dealt.
//!
//! Whose table and purse it is, is a `Bank`: the app's igloo (solo), and the
//! site's seat in the hands of the day (`hands`).

use serde::{Deserialize, Serialize};

use crate::shells::Shells;

pub const DECKS: usize = 8;
const CARDS: usize = 52 * DECKS;
/// Shuffle once this many cards are gone (between hands).
const CUT: usize = CARDS * 3 / 4;
pub const MIN_BET: u32 = 5;
pub const MAX_BET: u32 = 200;
pub const MAX_HANDS: usize = 4;

/// At a table for real shells a bet is counted in chips (`MIN_BET` to
/// `MAX_BET`, what the rules, the site and the proofs see), and a chip is
/// `unit` shells, set by the app from its own village. 0 reads as 1.
pub fn in_shells(chips: u64, unit: Shells) -> Shells {
    unit.max(Shells::from(1u32)).times(chips)
}

/// How many such chips a purse holds.
pub fn chips_in(purse: Shells, unit: Shells) -> u32 {
    let (mut fits, mut over) = (0u64, u64::from(u32::MAX) + 1);
    while over - fits > 1 {
        let mid = fits + (over - fits) / 2;
        if in_shells(mid, unit) <= purse {
            fits = mid;
        } else {
            over = mid;
        }
    }
    fits as u32
}

/// 0 to 51: thirteen of each suit, ace first.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Card(pub u8);

impl Card {
    /// 1 (ace) to 13 (king).
    pub fn rank(self) -> u8 {
        self.0 % 13 + 1
    }

    /// Snowflake, fish, moon, star.
    pub fn suit(self) -> u8 {
        self.0 / 13
    }

    pub fn face(self) -> &'static str {
        ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"][usize::from(self.0 % 13)]
    }

    pub fn value(self) -> u32 {
        u32::from(self.rank().min(10))
    }
}

/// The best total, and whether an ace counts as 11 in it.
pub fn total(cards: &[Card]) -> (u32, bool) {
    let hard: u32 = cards.iter().map(|c| c.value()).sum();
    let soft = hard + 10 <= 21 && cards.iter().any(|c| c.rank() == 1);
    (if soft { hard + 10 } else { hard }, soft)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stake {
    Shells(u32),
    Sardine,
    Salmon,
}

impl Stake {
    pub fn affordable<B: Bank + ?Sized>(self, bank: &B) -> bool {
        bank.affords(self)
    }

    /// Take one stake from the purse. Only after `affordable`.
    pub fn take<B: Bank + ?Sized>(self, bank: &mut B) {
        bank.take(self);
    }
}

/// A table and the purse beside it.
pub trait Bank {
    fn table(&self) -> &Table;
    fn table_mut(&mut self) -> &mut Table;
    /// Is one such stake there?
    fn affords(&self, stake: Stake) -> bool;
    /// Take one. Only after `affords`.
    fn take(&mut self, stake: Stake);
    /// Put `times` such stakes (shells or treats) in the purse.
    fn give(&mut self, stake: Stake, times: u32);

    fn add_shells(&mut self, n: u32) {
        self.give(Stake::Shells(n), 1);
    }

    /// The smallest and largest bet in shells.
    fn limits(&self) -> (u32, u32) {
        (MIN_BET, MAX_BET)
    }

    /// The Walrus's next card: by default from the same shoe as the player's.
    fn dealer_card(&mut self) -> Card {
        self.table_mut().draw()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Blackjack,
    Win,
    Push,
    Lose,
    Bust,
    /// A blackjack against an ace, paid 1 to 1 before the dealer looked.
    EvenMoney,
    /// Given up for half the bet.
    Surrender,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Hand {
    pub cards: Vec<Card>,
    pub doubled: bool,
    pub done: bool,
    /// How it ended.
    pub outcome: Option<Outcome>,
}

impl Hand {
    fn new(cards: Vec<Card>) -> Self {
        Hand { cards, doubled: false, done: false, outcome: None }
    }

    pub fn total(&self) -> u32 {
        total(&self.cards).0
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Round {
    pub stake: Stake,
    /// The first one lies open.
    pub dealer: Vec<Card>,
    /// One, or up to four after splits.
    pub hands: Vec<Hand>,
    /// The dealer shows an ace, and hasn't looked under it: insurance (or even
    /// money) or not?
    #[serde(default)]
    pub asks: bool,
    /// Shells paid for insurance.
    #[serde(default)]
    pub insured: u32,
}

impl Round {
    /// The hand being played, if any still is.
    pub fn active(&self) -> Option<usize> {
        self.hands.iter().position(|h| !h.done)
    }

    pub fn over(&self) -> bool {
        self.active().is_none()
    }

    /// What insurance costs: half the bet, in whole shells. Not for treats.
    pub fn insurance(&self) -> Option<u32> {
        match self.stake {
            Stake::Shells(n) => Some((n / 2).max(1)),
            _ => None,
        }
    }

    /// The question is even money instead of insurance.
    pub fn even_money(&self) -> bool {
        self.asks && natural(&self.hands[0].cards)
    }

    /// What the whole round brought or cost, once it is over.
    pub fn gain(&self) -> Gain {
        let mut gain = Gain::default();
        let insured = i64::from(self.insured);
        gain.shells += if natural(&self.dealer) { 2 * insured } else { -insured };
        for hand in &self.hands {
            let Some(outcome) = hand.outcome else { continue };
            let stakes = 1 + i64::from(hand.doubled);
            let times = match outcome {
                Outcome::Win => stakes,
                Outcome::Lose | Outcome::Bust => -stakes,
                Outcome::Push => 0,
                Outcome::EvenMoney => 1,
                Outcome::Surrender => {
                    if let Stake::Shells(n) = self.stake {
                        gain.shells -= i64::from(n / 2);
                    }
                    continue;
                }
                Outcome::Blackjack => {
                    match self.stake {
                        Stake::Shells(n) => gain.shells += i64::from(n * 3 / 2),
                        Stake::Sardine => (gain.sardines, gain.salmon) = (gain.sardines - 1, gain.salmon + 1),
                        Stake::Salmon => gain.salmon += 1,
                    }
                    continue;
                }
            };
            match self.stake {
                Stake::Shells(n) => gain.shells += times * i64::from(n),
                Stake::Sardine => gain.sardines += times,
                Stake::Salmon => gain.salmon += times,
            }
        }
        gain
    }
}

/// How much more (or less) there is in the purse after a round.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Gain {
    pub shells: i64,
    pub sardines: i64,
    pub salmon: i64,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Table {
    /// Which shuffle (0 = none yet), and how many cards of it are gone.
    seed: u64,
    gone: usize,
    pub round: Option<Round>,
}

impl Table {
    /// A table with a fresh shoe of this seed.
    pub fn shuffled(seed: u64) -> Table {
        Table { seed: seed.max(1), gone: 0, round: None }
    }

    /// No hand has ever been dealt here.
    pub fn untouched(&self) -> bool {
        self.seed == 0
    }

    pub fn playing(&self) -> bool {
        self.round.as_ref().is_some_and(|r| !r.over())
    }

    /// Could this have come from a real game? (A file can say anything.)
    pub fn is_sound(&self) -> bool {
        let fine = |c: &Card| c.0 < 52;
        self.gone <= CARDS
            && self.round.as_ref().is_none_or(|r| {
                r.dealer.len() >= 2
                    && r.dealer.iter().all(fine)
                    && (1..=MAX_HANDS).contains(&r.hands.len())
                    && (!r.asks || r.hands.len() == 1 && r.insurance().is_some() && r.insured == 0)
                    && (r.insured == 0 || r.insurance() == Some(r.insured))
                    && r.hands.iter().all(|h| h.cards.len() >= 2 && h.cards.iter().all(fine))
                    && !matches!(r.stake, Stake::Shells(n) if !(MIN_BET..=MAX_BET).contains(&n))
            })
    }

    /// Go on with the shoe where `from` has got to: how seats that share one
    /// hand it to each other.
    pub fn take_shoe(&mut self, from: &Table) {
        (self.seed, self.gone) = (from.seed, from.gone);
    }

    /// The shoe's next card.
    pub fn draw(&mut self) -> Card {
        let card = shoe(self.seed)[self.gone % CARDS];
        self.gone += 1;
        card
    }
}

/// The whole shoe in its order for this seed.
fn shoe(seed: u64) -> Vec<Card> {
    let mut cards: Vec<Card> = (0..CARDS).map(|i| Card((i % 52) as u8)).collect();
    // splitmix64: small, and the same everywhere.
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    for i in (1..cards.len()).rev() {
        // The lean of `%` is far too small to matter here.
        cards.swap(i, (next() % (i as u64 + 1)) as usize);
    }
    cards
}

/// A seed nobody chose.
pub fn fresh_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    // Windows' own random numbers seed this.
    std::hash::RandomState::new().build_hasher().finish()
}

/// Put the stake down and deal. `seed` is asked for when it is time to shuffle.
pub fn deal<B: Bank + ?Sized>(bank: &mut B, stake: Stake, seed: impl FnOnce() -> u64) -> Result<(), &'static str> {
    if bank.table().playing() {
        return Err("There's a hand on the table already.");
    }
    let (min, max) = bank.limits();
    if matches!(stake, Stake::Shells(n) if !(min..=max).contains(&n)) {
        return Err(if (min, max) == (MIN_BET, MAX_BET) { "Bets are 5 to 200 shells." } else { "That bet is outside the table's limits." });
    }
    if !bank.affords(stake) {
        return Err("You don't have that to bet.");
    }
    bank.take(stake);
    let table = bank.table_mut();
    if table.seed == 0 || table.gone >= CUT {
        (table.seed, table.gone) = (seed().max(1), 0);
    }
    // Player, dealer, player, dealer.
    let a = bank.table_mut().draw();
    let up = bank.dealer_card();
    let b = bank.table_mut().draw();
    let hole = bank.dealer_card();
    let mut hand = Hand::new(vec![a, b]);
    let dealer = vec![up, hole];
    // An ace: insurance first. Otherwise the dealer looks at once: nobody
    // doubles into a blackjack.
    let asks = up.rank() == 1 && matches!(stake, Stake::Shells(_));
    hand.done = !asks && (hand.total() == 21 || natural(&dealer));
    bank.table_mut().round = Some(Round { stake, dealer, hands: vec![hand], asks, insured: 0 });
    finish(bank);
    Ok(())
}

/// The question is answered: the dealer looks under the ace.
fn look<B: Bank + ?Sized>(bank: &mut B, insured: u32) {
    let Some(round) = bank.table_mut().round.as_mut().filter(|r| r.asks) else { return };
    (round.asks, round.insured) = (false, insured);
    round.hands[0].done = round.hands[0].total() == 21 || natural(&round.dealer);
    finish(bank);
}

/// No insurance (or no even money), thanks.
pub fn decline<B: Bank + ?Sized>(bank: &mut B) {
    look(bank, 0);
}

pub fn can_insure<B: Bank + ?Sized>(bank: &B) -> bool {
    let round = bank.table().round.as_ref().filter(|r| r.asks && !r.even_money());
    round.and_then(Round::insurance).is_some_and(|cost| bank.affords(Stake::Shells(cost)))
}

pub fn insure<B: Bank + ?Sized>(bank: &mut B) {
    if !can_insure(bank) {
        return;
    }
    let Some(cost) = bank.table().round.as_ref().and_then(Round::insurance) else { return };
    bank.take(Stake::Shells(cost));
    look(bank, cost);
}

/// Take 1 to 1 for a blackjack now, whatever the dealer has.
pub fn even_money<B: Bank + ?Sized>(bank: &mut B) {
    let Some(round) = bank.table_mut().round.as_mut().filter(|r| r.even_money()) else { return };
    round.asks = false;
    settle_early(round, Outcome::EvenMoney);
    finish(bank);
}

fn settle_early(round: &mut Round, outcome: Outcome) {
    (round.hands[0].done, round.hands[0].outcome) = (true, Some(outcome));
}

/// Only instead of the first move, once the dealer has looked, and for shells.
pub fn can_surrender<B: Bank + ?Sized>(bank: &B) -> bool {
    let round = bank.table().round.as_ref().filter(|r| !r.asks && !r.over());
    round.is_some_and(|r| r.hands.len() == 1 && r.hands[0].cards.len() == 2 && matches!(r.stake, Stake::Shells(_)))
}

/// Give the hand up for half the bet.
pub fn surrender<B: Bank + ?Sized>(bank: &mut B) {
    if can_surrender(bank) {
        if let Some(round) = &mut bank.table_mut().round {
            settle_early(round, Outcome::Surrender);
        }
        finish(bank);
    }
}

/// Change the hand being played, then see what that means.
fn play<B: Bank + ?Sized>(bank: &mut B, change: impl FnOnce(&mut Table, usize)) {
    let Some(i) = bank.table().round.as_ref().filter(|r| !r.asks).and_then(Round::active) else { return };
    change(bank.table_mut(), i);
    if let Some(hand) = bank.table_mut().round.as_mut().and_then(|r| r.hands.get_mut(i)) {
        // Nothing is left to decide at 21 or above.
        hand.done |= hand.total() >= 21;
    }
    finish(bank);
}

fn add_card(table: &mut Table, i: usize) {
    let card = table.draw();
    if let Some(r) = &mut table.round {
        r.hands[i].cards.push(card);
    }
}

pub fn hit<B: Bank + ?Sized>(bank: &mut B) {
    play(bank, add_card);
}

pub fn stand<B: Bank + ?Sized>(bank: &mut B) {
    play(bank, |t, i| {
        if let Some(r) = &mut t.round {
            r.hands[i].done = true;
        }
    });
}

/// The hand being played, if it has two cards and its stake is there once more.
fn first_two<B: Bank + ?Sized>(bank: &B) -> Option<(&Round, &Hand)> {
    let round = bank.table().round.as_ref().filter(|r| !r.asks)?;
    let hand = &round.hands[round.active()?];
    (hand.cards.len() == 2 && bank.affords(round.stake)).then_some((round, hand))
}

pub fn can_double<B: Bank + ?Sized>(bank: &B) -> bool {
    first_two(bank).is_some()
}

pub fn can_split<B: Bank + ?Sized>(bank: &B) -> bool {
    first_two(bank).is_some_and(|(r, h)| r.hands.len() < MAX_HANDS && h.cards[0].value() == h.cards[1].value())
}

/// Twice the stake for exactly one more card.
pub fn double<B: Bank + ?Sized>(bank: &mut B) {
    let Some(stake) = first_two(bank).map(|(r, _)| r.stake) else { return };
    bank.take(stake);
    play(bank, |t, i| {
        add_card(t, i);
        if let Some(r) = &mut t.round {
            r.hands[i].doubled = true;
            r.hands[i].done = true;
        }
    });
}

/// Two hands from the one being played, each with its own stake and a new second card.
pub fn split<B: Bank + ?Sized>(bank: &mut B) {
    if !can_split(bank) {
        return;
    }
    let Some(stake) = first_two(bank).map(|(r, _)| r.stake) else { return };
    bank.take(stake);
    let table = bank.table_mut();
    let (one, two) = (table.draw(), table.draw());
    if let Some((r, i)) = table.round.as_mut().and_then(|r| r.active().map(|i| (r, i))) {
        let pair = r.hands[i].cards.clone();
        let new = [(pair[0], one), (pair[1], two)].map(|(old, new)| {
            let mut hand = Hand::new(vec![old, new]);
            hand.done = old.rank() == 1 || hand.total() == 21;
            hand
        });
        r.hands.splice(i..=i, new);
    }
    finish(bank);
}

/// A blackjack: 21 with the first two cards.
pub fn natural(cards: &[Card]) -> bool {
    cards.len() == 2 && total(cards).0 == 21
}

/// Once every hand is done: the dealer draws, and everyone is paid.
fn finish<B: Bank + ?Sized>(bank: &mut B) {
    let Some(mut round) = bank.table().round.clone().filter(Round::over) else { return };
    let player_natural = round.hands.len() == 1 && natural(&round.hands[0].cards);
    // Nobody left to play against: over, paid already, or a blackjack.
    if !player_natural && round.hands.iter().any(|h| h.total() <= 21 && h.outcome.is_none()) {
        while total(&round.dealer).0 < 17 {
            round.dealer.push(bank.dealer_card());
        }
    }
    if natural(&round.dealer) {
        // Insurance pays 2 to 1.
        bank.add_shells(3 * round.insured);
    }
    let dealer = total(&round.dealer).0;
    for hand in &mut round.hands {
        let mine = hand.total();
        let outcome = match () {
            _ if hand.outcome.is_some() => hand.outcome.unwrap_or(Outcome::Push),
            _ if mine > 21 => Outcome::Bust,
            _ if player_natural && natural(&round.dealer) => Outcome::Push,
            _ if player_natural => Outcome::Blackjack,
            _ if natural(&round.dealer) => Outcome::Lose,
            _ if dealer > 21 || mine > dealer => Outcome::Win,
            _ if mine == dealer => Outcome::Push,
            _ => Outcome::Lose,
        };
        hand.outcome = Some(outcome);
        let stakes = 1 + u32::from(hand.doubled);
        match outcome {
            Outcome::Win => bank.give(round.stake, 2 * stakes),
            Outcome::Push => bank.give(round.stake, stakes),
            Outcome::EvenMoney => bank.give(round.stake, 2),
            Outcome::Surrender => {
                if let Stake::Shells(n) = round.stake {
                    // The odd shell goes back to the player.
                    bank.add_shells(n - n / 2);
                }
            }
            Outcome::Blackjack => match round.stake {
                // 3 to 2, rounded down to whole shells.
                Stake::Shells(n) => bank.add_shells(n + n * 3 / 2),
                // The sardine comes back as a salmon.
                Stake::Sardine => bank.give(Stake::Salmon, 1),
                Stake::Salmon => bank.give(Stake::Salmon, 2),
            },
            Outcome::Lose | Outcome::Bust => {}
        }
    }
    bank.table_mut().round = Some(round);
}

/// Put a hand on the table as it would look in the middle of a game (tests
/// and debug pictures).
#[cfg(any(test, debug_assertions))]
pub fn set_up<B: Bank + ?Sized>(bank: &mut B, stake: Stake, dealer: &[u8], hands: &[&[u8]]) {
    let cards = |c: &[u8]| c.iter().map(|c| Card(*c)).collect::<Vec<_>>();
    let table = bank.table_mut();
    if table.seed == 0 {
        table.seed = 1;
    }
    table.round = Some(Round { stake, dealer: cards(dealer), hands: hands.iter().map(|h| Hand::new(cards(h))).collect(), asks: false, insured: 0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    // Cards by rank: `c(1)` is an ace, `c(13)` a king.
    fn c(rank: u8) -> u8 {
        rank - 1
    }

    /// A purse like the igloo's, to play the rules with.
    #[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
    #[serde(default)]
    struct Purse {
        shells: u32,
        sardines: u32,
        salmon: u32,
        jellies: u32,
        table: Table,
    }

    impl Bank for Purse {
        fn table(&self) -> &Table {
            &self.table
        }
        fn table_mut(&mut self) -> &mut Table {
            &mut self.table
        }
        fn affords(&self, stake: Stake) -> bool {
            match stake {
                Stake::Shells(n) => self.shells >= n,
                Stake::Sardine => self.sardines > 0,
                Stake::Salmon => self.salmon > 0,
            }
        }
        fn take(&mut self, stake: Stake) {
            match stake {
                Stake::Shells(n) => self.shells -= n,
                Stake::Sardine => self.sardines -= 1,
                Stake::Salmon => self.salmon -= 1,
            }
        }
        fn give(&mut self, stake: Stake, times: u32) {
            match stake {
                Stake::Shells(n) => self.shells += n * times,
                Stake::Sardine => self.sardines += times,
                Stake::Salmon => self.salmon += times,
            }
        }
    }

    fn rich() -> Purse {
        Purse { shells: 1000, sardines: 5, salmon: 5, jellies: 5, ..Default::default() }
    }

    /// A shoe whose next cards have these values.
    fn rig(save: &mut Purse, next: &[u32]) {
        for seed in 1.. {
            if next.iter().zip(&shoe(seed)).all(|(want, card)| card.value() == *want) {
                (save.table.seed, save.table.gone) = (seed, 0);
                return;
            }
        }
    }

    fn outcomes(s: &Purse) -> Vec<Outcome> {
        s.table.round.as_ref().unwrap().hands.iter().filter_map(|h| h.outcome).collect()
    }

    fn dealer(s: &Purse) -> &[Card] {
        &s.table.round.as_ref().unwrap().dealer
    }

    #[test]
    fn hands_add_up() {
        let t = |ranks: &[u8]| total(&ranks.iter().map(|r| Card(c(*r))).collect::<Vec<_>>());
        assert_eq!(t(&[1, 13]), (21, true));
        assert_eq!(t(&[1, 1]), (12, true));
        assert_eq!(t(&[1, 6, 10]), (17, false));
        assert_eq!(t(&[1, 6]), (17, true));
        assert_eq!(t(&[12, 11, 2]), (22, false));
        assert_eq!(t(&[1, 1, 1, 8]), (21, true));
    }

    #[test]
    fn a_shoe_is_eight_whole_decks_and_the_same_every_time() {
        let first = shoe(42);
        let mut counts = [0; 52];
        first.iter().for_each(|c| counts[usize::from(c.0)] += 1);
        assert!(counts.iter().all(|n| *n == DECKS));
        assert_eq!(first, shoe(42));
        assert_ne!(first, shoe(43));
    }

    #[test]
    fn shells_are_paid_as_the_rules_say() {
        // (dealer, player, outcome, what the purse gains on a bet of 25)
        for (dealer, player, outcome, gain) in [
            ([10, 7], [10, 8], Outcome::Win, 25),
            ([10, 8], [10, 8], Outcome::Push, 0),
            ([10, 9], [10, 8], Outcome::Lose, -25),
        ] {
            let mut s = rich();
            s.shells -= 25;
            set_up(&mut s, Stake::Shells(25), &dealer.map(c), &[&player.map(c)]);
            stand(&mut s);
            assert_eq!((outcomes(&s), i64::from(s.shells) - 1000), (vec![outcome], gain));
            assert!(!s.table.playing());
            // Pressing on afterwards does nothing.
            let after = s.clone();
            for action in [stand, hit, double, split] {
                action(&mut s);
            }
            assert_eq!(s, after);
        }
    }

    #[test]
    fn blackjack_pays_three_to_two() {
        for (bet, gain) in [(5, 7), (25, 37), (100, 150), (200, 300)] {
            let mut s = rich();
            // Player ace and ten, dealer nine and seven.
            rig(&mut s, &[1, 9, 10, 7]);
            deal(&mut s, Stake::Shells(bet), || unreachable!()).unwrap();
            assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Blackjack], 1000 + gain));
            assert_eq!(dealer(&s).len(), 2, "the dealer needn't draw");
        }
        // The dealer has one too.
        let mut s = rich();
        rig(&mut s, &[1, 1, 10, 10]);
        deal(&mut s, Stake::Shells(100), || unreachable!()).unwrap();
        decline(&mut s);
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Push], 1000));
        // Only the dealer: over at once.
        let mut s = rich();
        rig(&mut s, &[9, 1, 10, 10]);
        deal(&mut s, Stake::Shells(100), || unreachable!()).unwrap();
        decline(&mut s);
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Lose], 900));
    }

    #[test]
    fn treats_come_back_with_one_more_and_blackjack_makes_a_salmon() {
        let mut s = rich();
        s.sardines -= 1;
        set_up(&mut s, Stake::Sardine, &[c(10), c(7)], &[&[c(10), c(9)]]);
        stand(&mut s);
        assert_eq!((s.sardines, s.salmon), (6, 5));
        let mut s = rich();
        rig(&mut s, &[1, 9, 10, 7]);
        deal(&mut s, Stake::Sardine, || unreachable!()).unwrap();
        assert_eq!((s.sardines, s.salmon, s.shells), (4, 6, 1000));
        rig(&mut s, &[1, 9, 10, 7]);
        deal(&mut s, Stake::Salmon, || unreachable!()).unwrap();
        assert_eq!((s.sardines, s.salmon, s.jellies), (4, 7, 5));
    }

    #[test]
    fn the_dealer_draws_to_17_and_stands_on_a_soft_one() {
        for seed in 1..400 {
            let mut s = rich();
            deal(&mut s, Stake::Shells(5), || seed).unwrap();
            decline(&mut s);
            stand(&mut s);
            if outcomes(&s) == [Outcome::Blackjack] {
                continue;
            }
            let dealer = dealer(&s);
            assert!(total(dealer).0 >= 17);
            assert!(dealer.len() == 2 || total(&dealer[..dealer.len() - 1]).0 < 17, "{dealer:?}");
        }
        let mut s = rich();
        set_up(&mut s, Stake::Shells(5), &[c(1), c(6)], &[&[c(10), c(8)]]);
        stand(&mut s);
        assert_eq!((dealer(&s).len(), outcomes(&s)), (2, vec![Outcome::Win]));
    }

    #[test]
    fn doubling_takes_one_card_and_twice_the_stake() {
        let mut s = rich();
        set_up(&mut s, Stake::Shells(100), &[c(10), c(7)], &[&[c(5), c(6)]]);
        s.shells = 900;
        rig(&mut s, &[10]);
        assert!(can_double(&s));
        double(&mut s);
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Win], 1200));
        // Not without the shells for it.
        set_up(&mut s, Stake::Shells(100), &[c(10), c(7)], &[&[c(5), c(6)]]);
        s.shells = 99;
        assert!(!can_double(&s));
        double(&mut s);
        assert!(s.table.playing() && s.shells == 99);
        // Nor after a third card.
        s.shells = 500;
        rig(&mut s, &[2]);
        hit(&mut s);
        assert!(s.table.playing() && !can_double(&s));
    }

    /// Every way a round can end, played from the deal: the outcome, the
    /// purse, and that the table is free for the next one.
    #[test]
    fn every_ending_settles() {
        type Moves = &'static [fn(&mut Purse)];
        use Outcome::*;
        // Cards by value in the order they leave the shoe: player, dealer,
        // player, the dealer's hidden one, then the rest.
        let endings: [(&str, &[u32], Moves, Outcome, i64); 25] = [
            ("insured, and it was a blackjack", &[10, 1, 9, 10], &[insure], Lose, 0),
            ("insured for nothing, then won", &[10, 1, 9, 7], &[insure, stand], Win, 10),
            ("insured for nothing, then lost", &[10, 1, 8, 8], &[insure, stand], Lose, -30),
            ("insured, then given up", &[10, 1, 6, 8], &[insure, surrender], Surrender, -20),
            ("not insured, then won", &[10, 1, 9, 7], &[decline, stand], Win, 20),
            ("even money, and it was one", &[1, 1, 10, 10], &[even_money], EvenMoney, 20),
            ("even money, and it was none", &[1, 1, 10, 5], &[even_money], EvenMoney, 20),
            ("no even money, and it was one", &[1, 1, 10, 10], &[decline], Push, 0),
            ("no even money, and it was none", &[1, 1, 10, 5], &[decline], Blackjack, 30),
            ("given up", &[10, 10, 6, 7], &[surrender], Surrender, -10),
            ("player over", &[10, 10, 6, 7, 10], &[hit], Bust, -20),
            ("dealer over", &[10, 10, 3, 6, 10], &[stand], Win, 20),
            ("dealer higher", &[10, 10, 8, 10], &[stand], Lose, -20),
            ("dealer draws and wins", &[10, 10, 8, 5, 5], &[stand], Lose, -20),
            ("player higher", &[10, 10, 9, 8], &[stand], Win, 20),
            ("the same", &[10, 10, 8, 8], &[stand], Push, 0),
            ("player blackjack", &[1, 9, 10, 9], &[], Blackjack, 30),
            ("dealer blackjack, ace up", &[10, 1, 9, 10], &[decline], Lose, -20),
            ("dealer blackjack, ten up", &[10, 10, 9, 1], &[], Lose, -20),
            ("both blackjack", &[1, 10, 10, 1], &[], Push, 0),
            ("21 from three is no blackjack", &[5, 10, 6, 7, 10], &[hit], Win, 20),
            ("double won", &[5, 10, 6, 7, 10], &[double], Win, 40),
            ("double lost", &[5, 10, 6, 10, 2], &[double], Lose, -40),
            ("double over", &[10, 10, 5, 7, 10], &[double], Bust, -40),
            ("double the same", &[5, 10, 6, 7, 6], &[double], Push, 0),
        ];
        for (name, cards, moves, outcome, gain) in endings {
            let mut s = rich();
            rig(&mut s, cards);
            deal(&mut s, Stake::Shells(20), || unreachable!()).unwrap();
            for action in moves {
                let before = s.clone();
                action(&mut s);
                assert_ne!(s, before, "{name}: every move counts");
            }
            assert_eq!((outcomes(&s), i64::from(s.shells) - 1000), (vec![outcome], gain), "{name}");
            assert_eq!(s.table.round.as_ref().unwrap().gain().shells, gain, "{name}");
            assert!(!s.table.playing(), "{name}");
            deal(&mut s, Stake::Shells(20), || 1).expect(name);
        }
    }

    #[test]
    fn split_hands_are_settled_one_by_one() {
        use Outcome::*;
        // Against a dealer's 17: what the two eights get, and what comes of it.
        for (next, actions, outcome, gain) in [
            // Both over: the dealer draws nothing.
            (vec![7, 7, 10, 10], vec![hit as fn(&mut Purse), hit], [Bust, Bust], -40),
            (vec![10, 10], vec![stand, stand], [Win, Win], 40),
            (vec![9, 10], vec![stand, stand], [Push, Win], 20),
            (vec![7, 10, 10], vec![hit, stand], [Bust, Win], 0),
            // Doubled after the split.
            (vec![3, 10, 10], vec![double, stand], [Win, Win], 60),
        ] {
            let mut s = rich();
            s.shells -= 20;
            set_up(&mut s, Stake::Shells(20), &[c(10), c(7)], &[&[c(8), c(8) + 13]]);
            rig(&mut s, &next);
            split(&mut s);
            for action in actions {
                action(&mut s);
            }
            assert_eq!((outcomes(&s), i64::from(s.shells) - 1000), (outcome.to_vec(), gain));
            assert_eq!(s.table.round.as_ref().unwrap().gain().shells, gain);
            assert_eq!(dealer(&s).len(), 2);
        }
    }

    #[test]
    fn the_gain_is_what_the_purse_gained() {
        for stake in [Stake::Shells(25), Stake::Sardine, Stake::Salmon] {
            for seed in 1..400 {
                let mut s = rich();
                deal(&mut s, stake, || seed).unwrap();
                match seed % 4 {
                    0 => insure(&mut s),
                    1 => even_money(&mut s),
                    _ => {}
                }
                decline(&mut s);
                if seed % 5 == 0 {
                    surrender(&mut s);
                }
                (0..3).for_each(|_| split(&mut s));
                if seed % 3 == 0 {
                    double(&mut s);
                }
                while s.table.playing() {
                    if seed % 2 == 0 {
                        hit(&mut s);
                    } else {
                        stand(&mut s);
                    }
                }
                let gain = s.table.round.as_ref().unwrap().gain();
                let of = |now: u32, before: i64| i64::from(now) - before;
                let purse = (of(s.shells, 1000), of(s.sardines, 5), of(s.salmon, 5));
                assert_eq!((gain.shells, gain.sardines, gain.salmon), purse, "{stake:?} {seed}");
            }
        }
    }

    #[test]
    fn the_same_value_splits() {
        let mut s = rich();
        for (a, b, fine) in [(10, 13, true), (12, 12, true), (1, 1, true), (5, 6, false)] {
            set_up(&mut s, Stake::Shells(5), &[c(10), c(7)], &[&[c(a), c(b) + 13]]);
            assert_eq!(can_split(&s), fine, "{a} {b}");
        }
    }

    #[test]
    fn the_shoe_is_shuffled_at_the_cut_card_and_never_during_a_hand() {
        let mut s = rich();
        (s.table.seed, s.table.gone) = (5, CUT - 1);
        deal(&mut s, Stake::Shells(5), || unreachable!()).unwrap();
        decline(&mut s);
        while s.table.playing() {
            hit(&mut s);
        }
        assert_eq!(s.table.seed, 5);
        deal(&mut s, Stake::Shells(5), || 77).unwrap();
        assert!(s.table.seed == 77 && (4..20).contains(&s.table.gone));
    }

    #[test]
    fn a_pair_splits_into_four_hands_at_most() {
        let mut s = rich();
        s.shells = 900;
        set_up(&mut s, Stake::Shells(100), &[c(10), c(7)], &[&[c(8), c(8) + 13]]);
        // Another eight each time, on the hand being played.
        for hands in 2..=4 {
            assert!(can_split(&s), "{hands}");
            rig(&mut s, &[8, 10]);
            split(&mut s);
            assert_eq!(s.table.round.as_ref().unwrap().hands.len(), hands);
        }
        assert!(!can_split(&s), "a pair again, but there are four");
        assert!(s.table.is_sound() && !can_surrender(&s));
        assert_eq!(s.shells, 600);
        // The first is doubled, though it was split: 16 and a five.
        rig(&mut s, &[5]);
        double(&mut s);
        assert_eq!(s.shells, 500);
        while s.table.playing() {
            stand(&mut s);
        }
        // 21 and three times 18 beat 17.
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Win; 4], 1500));
        assert_eq!(s.table.round.as_ref().unwrap().gain().shells, 500);

        // A later hand splits in its own place.
        s.shells = 1000;
        set_up(&mut s, Stake::Shells(5), &[c(10), c(7)], &[&[c(8), c(2)], &[c(8), c(8)]]);
        stand(&mut s);
        rig(&mut s, &[3, 4]);
        split(&mut s);
        let totals: Vec<_> = s.table.round.as_ref().unwrap().hands.iter().map(Hand::total).collect();
        assert_eq!((totals, s.table.round.as_ref().unwrap().active()), (vec![10, 11, 12], Some(1)));
    }

    #[test]
    fn split_aces_get_one_card_and_no_second_split() {
        let mut s = rich();
        s.shells = 900;
        set_up(&mut s, Stake::Shells(100), &[c(10), c(7)], &[&[c(1), c(1)]]);
        rig(&mut s, &[1, 10]);
        split(&mut s);
        // Two aces are 12 and stay it; the 21 pays 1 to 1.
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Lose, Outcome::Win], 1000));
    }

    #[test]
    fn insurance_is_for_an_ace_and_shells() {
        // A ten up: no question.
        let mut s = rich();
        rig(&mut s, &[10, 10, 6, 7]);
        deal(&mut s, Stake::Shells(25), || 1).unwrap();
        assert!(!s.table.round.as_ref().unwrap().asks && !can_insure(&s));
        // A treat: the walrus looks at once.
        let mut s = rich();
        rig(&mut s, &[10, 1, 9, 10]);
        deal(&mut s, Stake::Salmon, || 1).unwrap();
        assert_eq!((outcomes(&s), s.salmon), (vec![Outcome::Lose], 4));
        rig(&mut s, &[10, 10, 6, 7]);
        deal(&mut s, Stake::Salmon, || 1).unwrap();
        assert!(!can_surrender(&s));
        surrender(&mut s);
        assert!(s.table.playing());
        // Nothing else happens before the answer.
        let mut s = rich();
        rig(&mut s, &[10, 1, 6, 7]);
        deal(&mut s, Stake::Shells(25), || 1).unwrap();
        let asked = s.clone();
        for action in [hit, stand, double, split, surrender, even_money] {
            action(&mut s);
        }
        assert_eq!(s, asked);
        // Half of 25 in whole shells, and only once.
        insure(&mut s);
        insure(&mut s);
        assert_eq!((s.shells, s.table.round.as_ref().unwrap().insured), (1000 - 25 - 12, 12));
        assert!(s.table.is_sound() && s.table.playing() && can_surrender(&s));
        hit(&mut s);
        assert!(!can_surrender(&s), "only as the first move");
        // Not without the shells for it.
        let mut s = asked;
        s.shells = 11;
        assert!(!can_insure(&s));
        insure(&mut s);
        assert!(s.table.round.as_ref().unwrap().asks && s.shells == 11);
    }

    #[test]
    fn half_a_shell_goes_to_the_player() {
        for (bet, back) in [(5, 3), (6, 3), (25, 13), (200, 100)] {
            let mut s = rich();
            rig(&mut s, &[10, 10, 6, 7]);
            deal(&mut s, Stake::Shells(bet), || 1).unwrap();
            surrender(&mut s);
            assert_eq!((s.shells, dealer(&s).len()), (1000 - bet + back, 2));
        }
    }

    #[test]
    fn questions_and_splits_go_on_after_a_restart() {
        let again = |s: &Purse| -> Purse { serde_json::from_str(&serde_json::to_string(s).unwrap()).unwrap() };
        let mut s = rich();
        rig(&mut s, &[8, 1, 8, 7]);
        deal(&mut s, Stake::Shells(50), || 1).unwrap();
        for action in [insure, split, hit, stand, stand] {
            let mut other = again(&s);
            assert!(other == s && other.table.is_sound());
            action(&mut s);
            action(&mut other);
            assert_eq!(other, s);
        }
        // A hand saved by 0.19 knows no insurance.
        let old = r#"{"stake":{"shells":25},"dealer":[8,24],"hands":[{"cards":[9,29],"doubled":false,"done":false,"outcome":null}]}"#;
        let old: Round = serde_json::from_str(old).unwrap();
        assert_eq!((old.asks, old.insured), (false, 0));
    }

    #[test]
    fn a_pair_splits_into_two_bets() {
        let mut s = rich();
        s.shells = 900;
        set_up(&mut s, Stake::Shells(100), &[c(10), c(7)], &[&[c(8), c(8) + 13]]);
        rig(&mut s, &[8, 10]);
        assert!(can_split(&s));
        split(&mut s);
        assert_eq!(s.shells, 800);
        assert_eq!(s.table.round.as_ref().unwrap().active(), Some(0));
        stand(&mut s);
        assert_eq!(s.table.round.as_ref().unwrap().active(), Some(1));
        stand(&mut s);
        // 16 loses to 17, 18 beats it.
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Lose, Outcome::Win], 1000));
        // Split aces get one card each, and 21 there is no blackjack.
        s.shells = 900;
        set_up(&mut s, Stake::Shells(100), &[c(10), c(7)], &[&[c(1), c(1)]]);
        rig(&mut s, &[10, 5]);
        split(&mut s);
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Win, Outcome::Lose], 1000));
    }

    #[test]
    fn going_over_loses_at_once() {
        let mut s = rich();
        s.shells = 975;
        set_up(&mut s, Stake::Shells(25), &[c(10), c(6)], &[&[c(10), c(6)]]);
        rig(&mut s, &[10]);
        hit(&mut s);
        assert_eq!((outcomes(&s), s.shells), (vec![Outcome::Bust], 975));
        assert_eq!(dealer(&s).len(), 2, "the dealer needn't draw");
    }

    #[test]
    fn bets_have_limits() {
        let mut s = rich();
        for bad in [0, 4, 201] {
            assert!(deal(&mut s, Stake::Shells(bad), || 1).is_err());
        }
        s.sardines = 0;
        assert!(deal(&mut s, Stake::Sardine, || 1).is_err());
        s.shells = 150;
        assert!(deal(&mut s, Stake::Shells(200), || 1).is_err());
        assert_eq!((s.shells, s.table.round.is_none()), (150, true));
        rig(&mut s, &[10, 9, 5, 7]);
        deal(&mut s, Stake::Shells(100), || 1).unwrap();
        assert!(deal(&mut s, Stake::Shells(5), || 1).is_err(), "one hand at a time");
    }

    #[test]
    fn a_hand_goes_on_after_a_restart() {
        let mut s = rich();
        rig(&mut s, &[10, 9, 2, 7]);
        deal(&mut s, Stake::Shells(50), || 1).unwrap();
        let mut again: Purse = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(again, s);
        assert!(again.table.is_sound() && again.table.playing());
        hit(&mut s);
        hit(&mut again);
        assert_eq!(again, s, "the same next card");
    }

    #[test]
    fn a_made_up_table_is_noticed() {
        let mut s = rich();
        set_up(&mut s, Stake::Shells(5), &[c(10), 60], &[&[c(10), c(6)]]);
        assert!(!s.table.is_sound());
        set_up(&mut s, Stake::Shells(9999), &[c(10), c(2)], &[&[c(10), c(6)]]);
        assert!(!s.table.is_sound());
        set_up(&mut s, Stake::Shells(5), &[c(10), c(2)], &[&[c(10), c(6)]]);
        assert!(s.table.is_sound());
    }

    /// A long evening with simple play: the walrus keeps a little, not a lot.
    #[test]
    fn the_house_has_a_small_edge() {
        let mut s = Purse { shells: 100_000_000, ..Default::default() };
        let mut seeds = 1..;
        const HANDS: u32 = 60_000;
        let before = i64::from(s.shells);
        for _ in 0..HANDS {
            deal(&mut s, Stake::Shells(100), || seeds.next().unwrap()).unwrap();
            decline(&mut s);
            while let Some(i) = s.table.round.as_ref().and_then(Round::active) {
                let round = s.table.round.as_ref().unwrap();
                let up = round.dealer[0].value();
                let (mine, soft) = total(&round.hands[i].cards);
                let weak = (2..=6).contains(&up);
                match () {
                    _ if can_split(&s) && [1, 8].contains(&round.hands[i].cards[0].value()) => split(&mut s),
                    _ if !soft && can_double(&s) && (mine == 11 || mine == 10 && up < 10 && up > 1) => double(&mut s),
                    _ if soft && mine < 18 => hit(&mut s),
                    _ if !soft && (mine < 12 || mine < 17 && !weak) => hit(&mut s),
                    _ => stand(&mut s),
                }
            }
        }
        let edge = (before - i64::from(s.shells)) as f64 / f64::from(HANDS) / 100.0;
        assert!((0.0..0.03).contains(&edge), "{edge}");
    }
}

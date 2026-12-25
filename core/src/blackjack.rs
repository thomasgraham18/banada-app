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
/// What `Table::left` reads when the cut card comes out.
pub const CUT_LEFT: f32 = 1.0 - CUT as f32 / CARDS as f32;
pub const MIN_BET: u32 = 5;
pub const MAX_BET: u32 = 200;
pub const MAX_HANDS: usize = 4;
/// The most places one player takes at the table (alone only).
pub const MAX_PLACES: usize = 3;
/// The most hands on the whole table when more than one place is played. A
/// place never has more than `MAX_HANDS`.
pub const MAX_ON_TABLE: usize = 6;
/// The most on one side bet, in chips; the least is `MIN_BET`.
pub const SIDE_MAX: u32 = 25;

/// At a table for real shells a bet is counted in chips (`MIN_BET` to
/// `MAX_BET`, what the rules, the site and the proofs see), and a chip is
/// `unit` shells, set by the app from its own village. 0 reads as 1.
pub fn in_shells(chips: u64, unit: Shells) -> Shells {
    unit.max(Shells::from(1u32)).times(chips)
}

/// The shells in half a chip, rounded down: what a player pays for one.
pub fn half_chip(unit: Shells) -> Shells {
    unit.max(Shells::from(1u32)).div_rem(2).0
}

/// The shell that rounding in the player's favour adds: 1 where a chip is an
/// odd number of shells.
fn spare_shell(unit: Shells) -> Shells {
    Shells::from(u32::from(unit.max(Shells::from(1u32)).div_rem(2).1 != 0))
}

/// What a player is paid for `halves` half chips of one hand: there is no half
/// a shell, so it rounds up. Paying for them rounds down (`half_chip`).
pub fn halves_paid(halves: u32, unit: Shells) -> Shells {
    let whole = half_chip(unit).times(halves.into());
    if halves == 0 { whole } else { whole + spare_shell(unit) }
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

    /// Can this purse be paid half chips? One that counts whole chips can't,
    /// and its rounds round as before.
    fn pays_halves(&self) -> bool {
        false
    }

    /// `n` half chips in, or out. Only where `pays_halves`.
    fn give_halves(&mut self, _n: u32) {}
    fn take_halves(&mut self, _n: u32) {}

    /// Are `chips` and `halves` half chips there for insurance?
    fn affords_insurance(&self, chips: u32, _halves: u32) -> bool {
        self.affords(Stake::Shells(chips))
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

/// An optional bet beside the hand, for shells only. All but one are decided by
/// the cards as dealt (the player's first two and the dealer's); `Bust` by
/// the dealer's finished hand. A place has three: Pairs, 21+3 and the week's
/// third (`SideKind::slots`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideKind {
    /// Perfect Pairs: your two cards are a pair.
    Pairs,
    /// 21+3: your two cards and the Walrus's open one make a poker hand.
    Poker,
    /// King's Bounty: your two cards are a 20.
    Bounty,
    /// The dealer goes over 21; more cards pay more.
    Bust,
    /// Lucky Three: your two cards and the dealer's open one, 19 to 21.
    Lucky,
    /// Match the Walrus: your cards of the same rank as his open one.
    Match,
    /// Your two cards are of one suit.
    Suited,
}

impl SideKind {
    /// The third bet's turns, a week each, in this order and round again.
    pub const WEEKLY: [SideKind; 5] = [SideKind::Bounty, SideKind::Bust, SideKind::Lucky, SideKind::Match, SideKind::Suited];

    /// Every side bet there is.
    pub const EVERY: [SideKind; 7] = [SideKind::Pairs, SideKind::Poker, SideKind::Bounty, SideKind::Bust, SideKind::Lucky, SideKind::Match, SideKind::Suited];

    /// The third bet of the week `secs` (since 1970) falls in. The week turns
    /// on Monday at `WEEK_TURNS` for everyone, whatever their time zone.
    pub fn third_at(secs: u64) -> SideKind {
        let week = secs.saturating_sub(FIRST_WEEK) / WEEK_SECS;
        SideKind::WEEKLY[(week % SideKind::WEEKLY.len() as u64) as usize]
    }

    /// The three on the felt in a week of `third`: what the chips of a deal
    /// (`[u32; 3]`) go on.
    pub fn slots(third: SideKind) -> [SideKind; 3] {
        [SideKind::Pairs, SideKind::Poker, third]
    }

    /// Which of the three spots it lies on.
    pub fn slot(self) -> usize {
        match self {
            SideKind::Pairs => 0,
            SideKind::Poker => 1,
            _ => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SideKind::Pairs => "Pairs",
            SideKind::Poker => "21+3",
            SideKind::Bounty => "Bounty",
            SideKind::Bust => "Bust",
            SideKind::Lucky => "Lucky 3",
            SideKind::Match => "Match",
            SideKind::Suited => "Suited",
        }
    }

    /// What wins, and how many times the bet it pays, best first.
    pub fn table(self) -> &'static [(&'static str, u32)] {
        match self {
            SideKind::Pairs => &[("Perfect pair (same suit)", 25), ("Any other pair", 8)],
            SideKind::Poker => &[("Suited three of a kind", 100), ("Straight flush", 40), ("Three of a kind", 30), ("Straight", 10), ("Flush", 5)],
            SideKind::Bounty => &[
                ("Two star kings and his blackjack", 500),
                ("Two star kings", 100),
                ("Two kings of one suit", 50),
                ("A suited pair of them", 30),
                ("Two of one suit", 12),
                ("Two kings", 10),
                ("Any other two", 6),
            ],
            SideKind::Bust => &[("Bust with 8 or more cards", 250), ("Bust with 7 cards", 100), ("Bust with 6 cards", 50), ("Bust with 5 cards", 10), ("Bust with 4 cards", 2), ("Bust with 3 cards", 1)],
            SideKind::Lucky => &[("Three 7s of one suit", 500), ("Three 7s", 100), ("21 of one suit", 20), ("21", 4), ("20", 2), ("19", 1)],
            SideKind::Match => &[
                ("Both match, rank and suit", 28),
                ("Both match, one in suit", 17),
                ("One match, rank and suit", 14),
                ("Both match", 6),
                ("One match", 3),
            ],
            SideKind::Suited => &[("Suited king and queen", 25), ("Suited blackjack", 10), ("Suited pair", 5), ("Suited", 2)],
        }
    }

    /// Times the bet this pays (0: lost). `mine` as dealt; `dealer`: at least
    /// the two dealt, the open one first. Only `Bust` looks further.
    pub fn pays(self, mine: [Card; 2], dealer: &[Card]) -> u32 {
        let [a, b] = mine;
        let suited = a.suit() == b.suit();
        match self {
            SideKind::Pairs => match () {
                _ if a.rank() != b.rank() => 0,
                _ if suited => 25,
                _ => 8,
            },
            SideKind::Poker => {
                let up = dealer[0];
                let mut ranks = [a.rank(), b.rank(), up.rank()];
                ranks.sort_unstable();
                let flush = suited && up.suit() == a.suit();
                let three = ranks[0] == ranks[2];
                // An ace goes below a two or above a king.
                let straight = ranks == [1, 12, 13] || (ranks[1] == ranks[0] + 1 && ranks[2] == ranks[1] + 1);
                match () {
                    _ if three && flush => 100,
                    _ if straight && flush => 40,
                    _ if three => 30,
                    _ if straight => 10,
                    _ if flush => 5,
                    _ => 0,
                }
            }
            SideKind::Bounty => {
                // Two cards of 20 without an ace are two tens.
                let twenty = a.value() == 10 && b.value() == 10;
                let kings = a.rank() == 13 && b.rank() == 13;
                match () {
                    _ if !twenty => 0,
                    _ if kings && suited && a.suit() == STARS => if natural(&dealer[..2]) { 500 } else { STAR_KINGS },
                    _ if kings && suited => 50,
                    _ if suited && a.rank() == b.rank() => 30,
                    _ if suited => 12,
                    _ if kings => 10,
                    _ => 6,
                }
            }
            SideKind::Bust if total(dealer).0 <= 21 => 0,
            SideKind::Bust => match dealer.len() {
                0..=2 => 0,
                3 => 1,
                4 => 2,
                5 => 10,
                6 => 50,
                7 => 100,
                _ => 250,
            },
            SideKind::Lucky => {
                let up = dealer[0];
                let three = [a, b, up];
                let flush = suited && up.suit() == a.suit();
                match total(&three).0 {
                    _ if three.iter().all(|c| c.rank() == 7) => if flush { 500 } else { 100 },
                    21 => if flush { 20 } else { 4 },
                    20 => 2,
                    19 => 1,
                    _ => 0,
                }
            }
            // Each card on its own, and two add up.
            SideKind::Match => {
                let up = dealer[0];
                [a, b]
                    .iter()
                    .filter(|c| c.rank() == up.rank())
                    .map(|c| if c.suit() == up.suit() { 14 } else { 3 })
                    .sum()
            }
            SideKind::Suited => {
                let (low, high) = (a.rank().min(b.rank()), a.rank().max(b.rank()));
                match () {
                    _ if !suited => 0,
                    _ if (low, high) == (12, 13) => 25,
                    _ if natural(&mine) => 10,
                    _ if low == high => 5,
                    _ => 2,
                }
            }
        }
    }

    /// What a win of `pays` to 1 is called.
    pub fn called(self, pays: u32) -> &'static str {
        // Up to 0.70.0 three bounties paid less. A round dealt then may still
        // be on the table when Banada updates, and is played on as it was.
        let pays = match (self, pays) {
            (SideKind::Bounty, 5) => 6,
            (SideKind::Bounty, 25) => 30,
            (SideKind::Bounty, 250) => 500,
            _ => pays,
        };
        self.table().iter().find(|t| t.1 == pays).map_or("", |t| t.0)
    }
}

/// Monday 2026-12-21 05:00 UTC, the start of the first King's Bounty week:
/// midnight in Toronto and New York in winter.
pub const FIRST_WEEK: u64 = 1_797_829_200;
const WEEK_SECS: u64 = 7 * 86_400;

/// What King's Bounty pays two star kings when the dealer has no blackjack.
pub const STAR_KINGS: u32 = 100;

/// The star suit, the top one.
const STARS: u8 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Side {
    pub kind: SideKind,
    pub chips: u32,
    /// Times the bet it pays; 0: lost.
    pub pays: u32,
}

impl Side {
    /// What it brings or costs, in chips.
    pub fn gain(self) -> i64 {
        i64::from(self.chips) * if self.pays > 0 { i64::from(self.pays) } else { -1 }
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
    /// The side bets of this deal, paid when the round is over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sides: Vec<Side>,
    /// Paid to the half chip: exact 3 to 2, and exact halves for surrender and
    /// insurance. Rounds dealt before this, and at a table whose purse counts
    /// whole chips, round as they always did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub half: bool,
}

impl Round {
    /// The hand being played, if any still is.
    pub fn active(&self) -> Option<usize> {
        self.hands.iter().position(|h| !h.done)
    }

    pub fn over(&self) -> bool {
        self.active().is_none()
    }

    /// 1 where halving this bet leaves half a chip to settle.
    fn odd_half(&self) -> u32 {
        match self.stake {
            Stake::Shells(n) if self.half => n % 2,
            _ => 0,
        }
    }

    /// The half chips that go on top of `insurance`'s whole ones.
    pub fn insurance_halves(&self) -> u32 {
        self.odd_half()
    }

    /// What insurance costs: half the bet, in whole chips. Not for treats.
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

    /// Chips on the side bets.
    pub fn side_chips(&self) -> u32 {
        self.sides.iter().map(|s| s.chips).sum()
    }

    /// What the whole round brought or cost, once it is over.
    pub fn gain(&self) -> Gain {
        let mut gain = self.hand_gain();
        gain.shells += self.sides.iter().map(|s| s.gain()).sum::<i64>();
        gain
    }

    /// The same without the side bets: the hands and the insurance.
    pub fn hand_gain(&self) -> Gain {
        let mut gain = Gain::default();
        let insured = i64::from(self.insured);
        gain.shells += if natural(&self.dealer) { 2 * insured } else { -insured };
        let odd = i64::from(self.odd_half());
        if self.insured > 0 {
            gain.halves += if natural(&self.dealer) { 2 * odd } else { -odd };
            // Back comes what was paid and twice the exact half.
            gain.rounded_up += if natural(&self.dealer) { odd } else { 0 };
        }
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
                        gain.halves -= odd;
                    }
                    continue;
                }
                Outcome::Blackjack => {
                    match self.stake {
                        Stake::Shells(n) => {
                            gain.shells += i64::from(n * 3 / 2);
                            gain.halves += odd;
                            gain.rounded_up += odd;
                        }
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
    /// Whole chips.
    pub shells: i64,
    /// Half chips on top of them (see `Round::half`).
    pub halves: i64,
    /// Hands whose half chip is paid to the player: each rounds up to a whole
    /// shell (see `halves_paid`).
    pub rounded_up: i64,
    pub sardines: i64,
    pub salmon: i64,
}

impl Gain {
    /// What it comes to in shells at chips of `unit`: up or down, and by how
    /// much.
    pub fn at(self, unit: Shells) -> (bool, Shells) {
        let half = half_chip(unit);
        let side = |chips: i64, halves: i64| in_shells(chips.max(0).unsigned_abs(), unit) + half.times(halves.max(0).unsigned_abs());
        let (won, lost) = (side(self.shells, self.halves), side(-self.shells, -self.halves));
        let won = won + spare_shell(unit).times(self.rounded_up.max(0).unsigned_abs());
        if won >= lost { (true, won.saturating_sub(lost)) } else { (false, lost.saturating_sub(won)) }
    }
}

impl std::iter::Sum for Gain {
    fn sum<I: Iterator<Item = Gain>>(all: I) -> Gain {
        all.fold(Gain::default(), |a, b| Gain { shells: a.shells + b.shells, halves: a.halves + b.halves, rounded_up: a.rounded_up + b.rounded_up, sardines: a.sardines + b.sardines, salmon: a.salmon + b.salmon })
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Table {
    /// Which shuffle (0 = none yet), and how many cards of it are gone.
    seed: u64,
    gone: usize,
    /// The first place's hand.
    pub round: Option<Round>,
    /// The second and third places', when one player takes more than one (the
    /// solo table only). Empty when `round` is `None`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<Round>,
    /// Where on the table each round's place is, for the screen: 0 left, 1 the
    /// middle, 2 right, in the order of `rounds`. Empty: the middle one alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spots: Vec<u8>,
}

impl Table {
    /// A table with a fresh shoe of this seed.
    pub fn shuffled(seed: u64) -> Table {
        Table { seed: seed.max(1), gone: 0, round: None, beside: Vec::new(), spots: Vec::new() }
    }

    /// No hand has ever been dealt here.
    pub fn untouched(&self) -> bool {
        self.seed == 0
    }

    /// How much of the shoe is still in the box, 0 to 1.
    pub fn left(&self) -> f32 {
        1.0 - self.gone.min(CARDS) as f32 / CARDS as f32
    }

    /// The cut card is out: the next deal shuffles a fresh shoe first.
    pub fn due(&self) -> bool {
        self.seed != 0 && self.gone >= CUT
    }

    /// How many cards of this shoe are gone: tells one shoe's end from another's.
    pub fn dealt(&self) -> usize {
        self.gone
    }

    /// Every place's round, in the order they are dealt to and played.
    pub fn rounds(&self) -> impl Iterator<Item = &Round> + Clone {
        self.round.iter().chain(&self.beside)
    }

    fn rounds_mut(&mut self) -> impl Iterator<Item = &mut Round> {
        self.round.iter_mut().chain(&mut self.beside)
    }

    /// The place whose turn it is, as an index into `rounds`: the first still
    /// asked about insurance, else the first with a hand to play, else 0.
    pub fn at(&self) -> usize {
        self.rounds().position(|r| r.asks).or_else(|| self.rounds().position(|r| !r.over())).unwrap_or(0)
    }

    /// The round of the place whose turn it is.
    pub fn current(&self) -> Option<&Round> {
        self.rounds().nth(self.at())
    }

    pub fn current_mut(&mut self) -> Option<&mut Round> {
        let at = self.at();
        self.round_mut(at)
    }

    fn round_mut(&mut self, place: usize) -> Option<&mut Round> {
        self.rounds_mut().nth(place)
    }

    /// Some place hasn't answered the insurance question. Until none has to,
    /// the Walrus hasn't looked: a place that answered waits, its hand not done.
    pub fn asking(&self) -> bool {
        self.rounds().any(|r| r.asks)
    }

    pub fn playing(&self) -> bool {
        self.rounds().any(|r| !r.over())
    }

    /// Where on the table the place of round `i` is (`spots`).
    pub fn spot(&self, i: usize) -> usize {
        self.spots.get(i).map_or(1, |s| usize::from(*s))
    }

    /// There are cards on the table and every place is finished: the Walrus has
    /// drawn and everything is paid. With more than one place, `Round::over`
    /// says only that this place has nothing left to do.
    pub fn over(&self) -> bool {
        self.round.is_some() && !self.playing()
    }

    /// What all places brought or cost, once the table is over (not to be asked
    /// before: insurance would tell the hidden card).
    pub fn gain(&self) -> Gain {
        self.rounds().map(Round::gain).sum()
    }

    /// The same without the side bets: how the hands themselves went.
    pub fn hand_gain(&self) -> Gain {
        self.rounds().map(Round::hand_gain).sum()
    }

    /// Could this have come from a real game? (A file can say anything.)
    pub fn is_sound(&self) -> bool {
        let shells = |r: &Round| matches!(r.stake, Stake::Shells(_));
        let spots = self.spots.len() == self.rounds().count() && self.spots.iter().enumerate().all(|(i, s)| usize::from(*s) < MAX_PLACES && !self.spots[..i].contains(s));
        let beside = match &self.round {
            _ if self.beside.is_empty() => true,
            Some(first) => {
                self.beside.len() < MAX_PLACES
                    && shells(first)
                    && self.beside.iter().all(|r| shells(r) && r.dealer == first.dealer)
                    && self.rounds().map(|r| r.hands.len()).sum::<usize>() <= MAX_ON_TABLE
                    // Nobody has split while the question is open.
                    && (!self.asking() || self.rounds().all(|r| r.hands.len() == 1))
            }
            None => false,
        };
        let fine = |c: &Card| c.0 < 52;
        self.gone <= CARDS
            && beside
            && (self.spots.is_empty() && self.beside.is_empty() || spots)
            && self.rounds().all(|r| {
                r.dealer.len() >= 2
                    && r.dealer.iter().all(fine)
                    && (1..=MAX_HANDS).contains(&r.hands.len())
                    && (!r.asks || r.hands.len() == 1 && r.insurance().is_some() && r.insured == 0)
                    && (r.insured == 0 || r.insurance() == Some(r.insured))
                    && r.hands.iter().all(|h| h.cards.len() >= 2 && h.cards.iter().all(fine))
                    && !matches!(r.stake, Stake::Shells(n) if !(MIN_BET..=MAX_BET).contains(&n))
                    && (r.sides.is_empty() || matches!(r.stake, Stake::Shells(_)))
                    && r.sides.len() <= 3
                    && r.sides.iter().enumerate().all(|(i, s)| r.sides[..i].iter().all(|o| o.kind.slot() != s.kind.slot()))
                    && r.sides.iter().all(|s| (MIN_BET..=SIDE_MAX).contains(&s.chips) && (s.pays == 0 || !s.kind.called(s.pays).is_empty()))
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
    deal_with(bank, stake, [0; 3], SideKind::Bounty, seed)
}

/// `deal` with side bets: chips on each of `SideKind::slots(third)`, 0 for none.
pub fn deal_with<B: Bank + ?Sized>(bank: &mut B, stake: Stake, sides: [u32; 3], third: SideKind, seed: impl FnOnce() -> u64) -> Result<(), &'static str> {
    lay(bank, &[(stake, sides)], &[], third, seed)
}

/// Deal to one to `MAX_PLACES` places at once, for shells: each place's bet and
/// side bets. All of it must be in the purse before any of it is taken. The
/// places are dealt to and played in this order. `spots`: where each is on the
/// table (`Table::spots`). Each place has its own top bet, as at a real table.
pub fn deal_places<B: Bank + ?Sized>(bank: &mut B, places: &[(u32, [u32; 3])], spots: &[u8], third: SideKind, seed: impl FnOnce() -> u64) -> Result<(), &'static str> {
    if !(1..=MAX_PLACES).contains(&places.len()) {
        return Err("One to three hands.");
    }
    if spots.len() != places.len() || spots.iter().enumerate().any(|(i, s)| usize::from(*s) >= MAX_PLACES || spots[..i].contains(s)) {
        return Err("Each hand needs its own place.");
    }
    let places: Vec<_> = places.iter().map(|&(bet, sides)| (Stake::Shells(bet), sides)).collect();
    lay(bank, &places, if places.len() == 1 && spots == [1] { &[] } else { spots }, third, seed)
}

/// Check every place, take everything, and deal. Treats come one place at a time.
fn lay<B: Bank + ?Sized>(bank: &mut B, places: &[(Stake, [u32; 3])], spots: &[u8], third: SideKind, seed: impl FnOnce() -> u64) -> Result<(), &'static str> {
    if bank.table().playing() {
        return Err("There's a hand on the table already.");
    }
    let (min, max) = bank.limits();
    let mut shells = Some(0u32);
    for &(stake, sides) in places {
        if matches!(stake, Stake::Shells(n) if !(min..=max).contains(&n)) {
            return Err(if (min, max) == (MIN_BET, MAX_BET) { "Bets are 5 to 200 shells." } else { "That bet is outside the table's limits." });
        }
        if sides.iter().any(|n| *n != 0 && !(MIN_BET..=SIDE_MAX).contains(n)) {
            return Err("Side bets are 5 to 25 chips.");
        }
        let beside: u32 = sides.iter().sum();
        let bet = match stake {
            Stake::Shells(n) => n,
            _ if beside > 0 => return Err("Side bets are for shells."),
            _ => 0,
        };
        shells = shells.and_then(|all| all.checked_add(bet)?.checked_add(beside));
    }
    let all = match places {
        [(treat @ (Stake::Sardine | Stake::Salmon), _)] => Some(*treat),
        _ => shells.map(Stake::Shells),
    };
    if !all.is_some_and(|all| bank.affords(all)) {
        return Err("You don't have that to bet.");
    }
    for &(stake, sides) in places {
        bank.take(stake);
        let beside: u32 = sides.iter().sum();
        if beside > 0 {
            bank.take(Stake::Shells(beside));
        }
    }
    let table = bank.table_mut();
    if table.seed == 0 || table.gone >= CUT {
        (table.seed, table.gone) = (seed().max(1), 0);
    }
    // As at a real table: one card to each place, the dealer's open one, a
    // second to each place, the hidden one.
    let firsts: Vec<Card> = places.iter().map(|_| bank.table_mut().draw()).collect();
    let up = bank.dealer_card();
    let seconds: Vec<Card> = places.iter().map(|_| bank.table_mut().draw()).collect();
    let hole = bank.dealer_card();
    let dealer = vec![up, hole];
    let half = bank.pays_halves();
    let mut rounds = places.iter().zip(firsts.into_iter().zip(seconds)).map(|(&(stake, sides), (a, b))| {
        let mut hand = Hand::new(vec![a, b]);
        // An ace: insurance first. Otherwise the dealer looks at once: nobody
        // doubles into a blackjack.
        let asks = up.rank() == 1 && matches!(stake, Stake::Shells(_));
        hand.done = !asks && (hand.total() == 21 || natural(&dealer));
        let sides = SideKind::slots(third)
            .into_iter()
            .zip(sides)
            .filter(|(_, chips)| *chips > 0)
            .map(|(kind, chips)| Side { kind, chips, pays: kind.pays([a, b], &[up, hole]) })
            .collect();
        Round { stake, dealer: dealer.clone(), hands: vec![hand], asks, insured: 0, sides, half }
    });
    let first = rounds.next();
    let rest = rounds.collect();
    let table = bank.table_mut();
    (table.round, table.beside, table.spots) = (first, rest, spots.to_vec());
    finish(bank);
    Ok(())
}

/// A place has answered the insurance question. Once no place is still asked,
/// the dealer looks under the ace.
fn look<B: Bank + ?Sized>(bank: &mut B) {
    let table = bank.table_mut();
    if table.asking() {
        return;
    }
    for round in table.rounds_mut() {
        let walrus = natural(&round.dealer);
        // Even money is settled already.
        if let Some(hand) = round.hands.first_mut().filter(|h| h.outcome.is_none()) {
            hand.done = hand.total() == 21 || walrus;
        }
    }
    finish(bank);
}

/// No insurance (or no even money), thanks.
pub fn decline<B: Bank + ?Sized>(bank: &mut B) {
    let Some(round) = bank.table_mut().current_mut().filter(|r| r.asks) else { return };
    round.asks = false;
    look(bank);
}

pub fn can_insure<B: Bank + ?Sized>(bank: &B) -> bool {
    let round = bank.table().current().filter(|r| r.asks && !r.even_money());
    round.is_some_and(|r| r.insurance().is_some_and(|cost| bank.affords_insurance(cost, r.insurance_halves())))
}

pub fn insure<B: Bank + ?Sized>(bank: &mut B) {
    if !can_insure(bank) {
        return;
    }
    let Some((cost, odd)) = bank.table().current().and_then(|r| Some((r.insurance()?, r.insurance_halves()))) else { return };
    bank.take(Stake::Shells(cost));
    if odd > 0 {
        bank.take_halves(odd);
    }
    if let Some(round) = bank.table_mut().current_mut() {
        (round.asks, round.insured) = (false, cost);
    }
    look(bank);
}

/// Take 1 to 1 for a blackjack now, whatever the dealer has.
pub fn even_money<B: Bank + ?Sized>(bank: &mut B) {
    let Some(round) = bank.table_mut().current_mut().filter(|r| r.even_money()) else { return };
    round.asks = false;
    settle_early(round, Outcome::EvenMoney);
    look(bank);
}

fn settle_early(round: &mut Round, outcome: Outcome) {
    (round.hands[0].done, round.hands[0].outcome) = (true, Some(outcome));
}

/// Only instead of the first move, once the dealer has looked, and for shells.
pub fn can_surrender<B: Bank + ?Sized>(bank: &B) -> bool {
    let round = bank.table().current().filter(|r| !r.asks && !r.over());
    round.is_some_and(|r| r.hands.len() == 1 && r.hands[0].cards.len() == 2 && matches!(r.stake, Stake::Shells(_)))
}

/// Give the hand up for half the bet.
pub fn surrender<B: Bank + ?Sized>(bank: &mut B) {
    if can_surrender(bank) {
        if let Some(round) = bank.table_mut().current_mut() {
            settle_early(round, Outcome::Surrender);
        }
        finish(bank);
    }
}

/// Change the hand being played, then see what that means. `change` gets the
/// place and the hand.
fn play<B: Bank + ?Sized>(bank: &mut B, change: impl FnOnce(&mut Table, usize, usize)) {
    let place = bank.table().at();
    let Some(i) = bank.table().current().filter(|r| !r.asks).and_then(Round::active) else { return };
    change(bank.table_mut(), place, i);
    if let Some(hand) = bank.table_mut().round_mut(place).and_then(|r| r.hands.get_mut(i)) {
        // Nothing is left to decide at 21 or above.
        hand.done |= hand.total() >= 21;
    }
    finish(bank);
}

fn add_card(table: &mut Table, place: usize, i: usize) {
    let card = table.draw();
    if let Some(r) = table.round_mut(place) {
        r.hands[i].cards.push(card);
    }
}

pub fn hit<B: Bank + ?Sized>(bank: &mut B) {
    play(bank, add_card);
}

pub fn stand<B: Bank + ?Sized>(bank: &mut B) {
    play(bank, |t, place, i| {
        if let Some(r) = t.round_mut(place) {
            r.hands[i].done = true;
        }
    });
}

/// The hand being played, if it has two cards and its stake is there once more.
fn first_two<B: Bank + ?Sized>(bank: &B) -> Option<(&Round, &Hand)> {
    let round = bank.table().current().filter(|r| !r.asks)?;
    let hand = &round.hands[round.active()?];
    (hand.cards.len() == 2 && bank.affords(round.stake)).then_some((round, hand))
}

pub fn can_double<B: Bank + ?Sized>(bank: &B) -> bool {
    first_two(bank).is_some()
}

pub fn can_split<B: Bank + ?Sized>(bank: &B) -> bool {
    let table = bank.table();
    let room = table.beside.is_empty() || table.rounds().map(|r| r.hands.len()).sum::<usize>() < MAX_ON_TABLE;
    room && first_two(bank).is_some_and(|(r, h)| r.hands.len() < MAX_HANDS && h.cards[0].value() == h.cards[1].value())
}

/// Twice the stake for exactly one more card.
pub fn double<B: Bank + ?Sized>(bank: &mut B) {
    let Some(stake) = first_two(bank).map(|(r, _)| r.stake) else { return };
    bank.take(stake);
    play(bank, |t, place, i| {
        add_card(t, place, i);
        if let Some(r) = t.round_mut(place) {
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
    if let Some((r, i)) = table.current_mut().and_then(|r| r.active().map(|i| (r, i))) {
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

/// Once every hand of every place is done: the dealer draws, and everyone is
/// paid. Called only by the move that ends the table: nothing moves after that,
/// so nothing is paid again.
fn finish<B: Bank + ?Sized>(bank: &mut B) {
    if !bank.table().over() {
        return;
    }
    let mut rounds: Vec<Round> = bank.table().rounds().cloned().collect();
    // Is there a hand to draw against? Not one that is over, paid already, or a
    // blackjack.
    let against = |r: &Round| {
        let player_natural = r.hands.len() == 1 && natural(&r.hands[0].cards);
        !player_natural && r.hands.iter().any(|h| h.total() <= 21 && h.outcome.is_none())
    };
    // A Bust bet is on his whole hand, so he draws it out even with nothing
    // left to beat.
    let bust = rounds.iter().any(|r| r.sides.iter().any(|s| s.kind == SideKind::Bust));
    if bust || rounds.iter().any(against) {
        // One dealer for all of them.
        let mut dealer = rounds[0].dealer.clone();
        while total(&dealer).0 < 17 {
            dealer.push(bank.dealer_card());
        }
        rounds.iter_mut().for_each(|r| r.dealer.clone_from(&dealer));
    }
    for round in &mut rounds {
        settle(bank, round);
    }
    let table = bank.table_mut();
    let mut rounds = rounds.into_iter();
    table.round = rounds.next();
    table.beside = rounds.collect();
}

/// Pay one place's round, the dealer's cards being all there.
fn settle<B: Bank + ?Sized>(bank: &mut B, round: &mut Round) {
    let player_natural = round.hands.len() == 1 && natural(&round.hands[0].cards);
    if natural(&round.dealer) {
        // Insurance pays 2 to 1.
        bank.add_shells(3 * round.insured);
        if round.insured > 0 && round.odd_half() > 0 {
            bank.give_halves(3);
        }
    }
    for side in round.sides.iter_mut().filter(|s| s.kind == SideKind::Bust) {
        // Only now is his hand there. (It never looks at the player's cards.)
        let mine = [round.hands[0].cards[0]; 2];
        side.pays = side.kind.pays(mine, &round.dealer);
    }
    for side in round.sides.iter().filter(|s| s.pays > 0) {
        bank.add_shells(side.chips * (side.pays + 1));
    }
    let dealer = total(&round.dealer).0;
    let odd = round.odd_half();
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
                    if odd > 0 {
                        bank.take_halves(odd);
                    }
                }
            }
            Outcome::Blackjack => match round.stake {
                // 3 to 2: the half chip too, where the purse takes one.
                Stake::Shells(n) => {
                    bank.add_shells(n + n * 3 / 2);
                    if odd > 0 {
                        bank.give_halves(odd);
                    }
                }
                // The sardine comes back as a salmon.
                Stake::Sardine => bank.give(Stake::Salmon, 1),
                Stake::Salmon => bank.give(Stake::Salmon, 2),
            },
            Outcome::Lose | Outcome::Bust => {}
        }
    }
}

/// Put a hand on the table as it would look in the middle of a game (tests
/// and debug pictures).
/// In a release only Mr. Walrus's tour uses it, for his rigged practice hand
/// on a throwaway table (`client/.../cards/practice.rs`): never a real hand.
pub fn set_up<B: Bank + ?Sized>(bank: &mut B, stake: Stake, dealer: &[u8], hands: &[&[u8]]) {
    let cards = |c: &[u8]| c.iter().map(|c| Card(*c)).collect::<Vec<_>>();
    let table = bank.table_mut();
    if table.seed == 0 {
        table.seed = 1;
    }
    table.round = Some(Round { stake, dealer: cards(dealer), hands: hands.iter().map(|h| Hand::new(cards(h))).collect(), asks: false, insured: 0, sides: Vec::new(), half: false });
    table.beside.clear();
    table.spots.clear();
}

/// Side bets on the hand `set_up` laid (their stakes are taken to be paid).
#[cfg(any(test, debug_assertions))]
pub fn set_sides<B: Bank + ?Sized>(bank: &mut B, chips: [u32; 3], third: SideKind) {
    let Some(round) = bank.table_mut().round.as_mut() else { return };
    let mine = [round.hands[0].cards[0], round.hands[0].cards[1]];
    let dealer = &round.dealer;
    round.sides = SideKind::slots(third).into_iter().zip(chips).filter(|(_, n)| *n > 0).map(|(kind, n)| Side { kind, chips: n, pays: kind.pays(mine, dealer) }).collect();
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
    fn side_bets_pay_as_their_tables_say() {
        // Suits: thirteen cards each, the stars last.
        let card = |rank: u8, suit: u8| Card(c(rank) + 13 * suit);
        let dealer = [card(9, 0), card(7, 0)];
        let pays = |kind: SideKind, a: Card, b: Card, up: Card| kind.pays([a, b], &[up, dealer[1]]);
        use SideKind::*;
        for (a, b, want) in [(card(8, 1), card(8, 1), 25), (card(8, 1), card(8, 2), 8), (card(13, 0), card(12, 0), 0)] {
            assert_eq!(pays(Pairs, a, b, dealer[0]), want, "{a:?} {b:?}");
        }
        for (a, b, up, want) in [
            (card(4, 1), card(4, 1), card(4, 1), 100),
            (card(4, 1), card(5, 1), card(6, 1), 40),
            (card(4, 1), card(4, 2), card(4, 3), 30),
            (card(1, 1), card(13, 2), card(12, 3), 10),
            (card(1, 1), card(2, 2), card(3, 3), 10),
            (card(2, 1), card(7, 1), card(11, 1), 5),
            (card(13, 1), card(1, 2), card(2, 3), 0),
        ] {
            assert_eq!(pays(Poker, a, b, up), want, "{a:?} {b:?} {up:?}");
        }
        for (a, b, want) in [
            (card(13, 3), card(13, 3), 100),
            (card(13, 1), card(13, 1), 50),
            (card(11, 1), card(11, 1), 30),
            (card(13, 1), card(13, 3), 10),
            (card(13, 1), card(10, 1), 12),
            (card(12, 1), card(10, 2), 6),
            (card(1, 1), card(9, 1), 0),
        ] {
            assert_eq!(pays(Bounty, a, b, dealer[0]), want, "{a:?} {b:?}");
        }
        let kings = [card(13, 3); 2];
        assert_eq!(Bounty.pays(kings, &[card(1, 0), card(12, 0)]), 500);
        // A round dealt before the payouts went up keeps its place.
        assert_eq!([5, 25, 250].map(|old| Bounty.called(old)), [6, 30, 500].map(|new| Bounty.called(new)));
        // Every win has a name.
        for kind in SideKind::EVERY {
            assert!(kind.table().iter().all(|t| kind.called(t.1) == t.0));
        }
    }

    #[test]
    fn side_bets_are_taken_at_the_deal_and_paid_at_the_end() {
        let mut s = rich();
        // A pair of eights against a dealer's 17; the 21+3 loses.
        rig(&mut s, &[8, 10, 8, 7]);
        deal_with(&mut s, Stake::Shells(20), [10, 5, 0], SideKind::Bounty, || unreachable!()).unwrap();
        assert_eq!(s.shells, 1000 - 35, "nothing is paid while the hand is on");
        let round = s.table.round.as_ref().unwrap();
        assert_eq!((round.sides.len(), round.side_chips()), (2, 15));
        stand(&mut s);
        let round = s.table.round.as_ref().unwrap();
        let sides: i64 = round.sides.iter().map(|b| b.gain()).sum();
        assert!(round.sides[0].pays >= 8);
        assert_eq!(round.hand_gain().shells, -20);
        assert_eq!((round.gain().shells, i64::from(s.shells) - 1000), (sides - 20, sides - 20));
        assert_eq!((s.table.gain().shells, s.table.hand_gain().shells), (sides - 20, -20));
        assert!(s.table.is_sound());
        // Not for treats, not over the limit, not without the shells.
        assert!(deal_with(&mut s, Stake::Sardine, [5, 0, 0], SideKind::Bounty, || 1).is_err());
        assert!(deal_with(&mut s, Stake::Shells(5), [30, 0, 0], SideKind::Bounty, || 1).is_err());
        s.shells = 24;
        assert!(deal_with(&mut s, Stake::Shells(20), [5, 0, 0], SideKind::Bounty, || 1).is_err());
        assert_eq!(s.shells, 24);
    }

    #[test]
    fn a_ten_and_a_king_split_and_the_side_bets_are_paid_once() {
        let mut s = rich();
        // Two ten-value cards against a 17, then a nine and an eight.
        rig(&mut s, &[10, 10, 10, 7, 9, 8]);
        deal_with(&mut s, Stake::Shells(20), [0, 0, 5], SideKind::Bounty, || unreachable!()).unwrap();
        assert!(can_split(&s));
        split(&mut s);
        stand(&mut s);
        stand(&mut s);
        let round = s.table.round.as_ref().unwrap();
        assert_eq!(round.hands.len(), 2);
        assert!(round.sides[0].pays >= 5);
        let hands = round.hand_gain().shells;
        assert_eq!(hands, 20 + 20);
        assert_eq!(i64::from(s.shells) - 1000, hands + round.sides[0].gain());
    }

    /// The whole shoe, counted: what each side bet gives back.
    #[test]
    fn every_side_bet_favours_the_house_a_little() {
        let copies = |used: &[u8], c: u8| (DECKS - used.iter().filter(|u| **u == c).count()) as f64;
        // The design's edges, to a hundredth of a percent.
        for (kind, edge_is) in [(SideKind::Pairs, 0.041), (SideKind::Poker, 0.037), (SideKind::Bounty, 0.043), (SideKind::Lucky, 0.0465), (SideKind::Match, 0.0367), (SideKind::Suited, 0.0417)] {
            let mut back = 0.0;
            for a in 0..52u8 {
                for b in 0..52u8 {
                    let p = copies(&[], a) / CARDS as f64 * copies(&[a], b) / (CARDS - 1) as f64;
                    let pays = |up: u8, hole: u8| kind.pays([Card(a), Card(b)], &[Card(up), Card(hole)]);
                    if matches!(kind, SideKind::Poker | SideKind::Lucky | SideKind::Match) {
                        for up in 0..52u8 {
                            let n = pays(up, 0);
                            if n > 0 {
                                back += p * copies(&[a, b], up) / (CARDS - 2) as f64 * f64::from(n + 1);
                            }
                        }
                        continue;
                    }
                    let n = pays(0, 1);
                    // The top bounty also wants the dealer's blackjack.
                    if kind == SideKind::Bounty && n == 100 {
                        for up in 0..52u8 {
                            for hole in 0..52u8 {
                                let q = p * copies(&[a, b], up) / (CARDS - 2) as f64 * copies(&[a, b, up], hole) / (CARDS - 3) as f64;
                                back += q * f64::from(pays(up, hole) + 1);
                            }
                        }
                    } else if n > 0 {
                        back += p * f64::from(n + 1);
                    }
                }
            }
            let edge = 1.0 - back;
            assert!((edge - edge_is).abs() < 0.0006, "{kind:?}: {edge}");
        }
    }

    /// The Walrus's hand from a full shoe, every way it can go, paid by the
    /// real table: what Bust gives back.
    #[test]
    fn bust_favours_the_house_a_little() {
        fn walk(hand: &mut Vec<Card>, left: &mut [u32; 10], chance: f64, back: &mut f64, hits: &mut f64) {
            let now = total(hand).0;
            if now >= 17 {
                let pays = SideKind::Bust.pays([Card(0); 2], hand);
                if pays > 0 {
                    *back += chance * f64::from(pays + 1);
                    *hits += chance;
                }
                return;
            }
            let all: u32 = left.iter().sum();
            for v in 0..10 {
                if left[v] == 0 {
                    continue;
                }
                let p = chance * f64::from(left[v]) / f64::from(all);
                left[v] -= 1;
                hand.push(Card(v as u8));
                walk(hand, left, p, back, hits);
                hand.pop();
                left[v] += 1;
            }
        }
        let mut left = [4 * DECKS as u32; 10];
        left[9] *= 4;
        let (mut back, mut hits) = (0.0, 0.0);
        walk(&mut Vec::new(), &mut left, 1.0, &mut back, &mut hits);
        assert!((1.0 - back - 0.0427).abs() < 0.0006, "{}", 1.0 - back);
        assert!((hits - 0.282).abs() < 0.001, "{hits}");
    }

    #[test]
    fn the_new_side_bets_pay_as_their_tables_say() {
        let card = |rank: u8, suit: u8| Card(c(rank) + 13 * suit);
        let up = |u: Card| [u, card(2, 0)];
        use SideKind::*;
        for (a, b, u, want) in [
            (card(7, 1), card(7, 1), card(7, 1), 500),
            (card(7, 1), card(7, 2), card(7, 1), 100),
            (card(9, 1), card(4, 1), card(8, 1), 20),
            (card(13, 0), card(5, 2), card(6, 3), 4),
            (card(1, 0), card(5, 2), card(4, 3), 2),
            (card(10, 0), card(5, 2), card(4, 3), 1),
            (card(10, 0), card(5, 2), card(3, 3), 0),
        ] {
            assert_eq!(Lucky.pays([a, b], &up(u)), want, "{a:?} {b:?} {u:?}");
        }
        let nine = card(9, 1);
        for (a, b, want) in [(nine, nine, 28), (nine, card(9, 2), 17), (card(9, 0), card(9, 2), 6), (nine, card(4, 1), 14), (card(9, 2), card(4, 1), 3), (card(4, 1), card(5, 1), 0)] {
            assert_eq!(Match.pays([a, b], &up(nine)), want, "{a:?} {b:?}");
        }
        for (a, b, want) in [(card(13, 1), card(12, 1), 25), (card(1, 1), card(11, 1), 10), (card(6, 1), card(6, 1), 5), (card(3, 1), card(9, 1), 2), (card(13, 1), card(12, 2), 0)] {
            assert_eq!(Suited.pays([a, b], &up(nine)), want, "{a:?} {b:?}");
        }
        // Two tens in the dealer's three: over with three cards.
        for (dealer, want) in [(&[10u8, 6, 10][..], 1), (&[2, 3, 4, 3, 10], 10), (&[1, 1, 1, 2, 2, 2, 3, 10], 250), (&[10, 7], 0), (&[10, 6, 5], 0)] {
            let dealer: Vec<Card> = dealer.iter().map(|r| card(*r, 0)).collect();
            assert_eq!(Bust.pays([nine; 2], &dealer), want, "{dealer:?}");
        }
    }

    #[test]
    fn the_third_side_bet_turns_on_monday_for_everyone() {
        use SideKind::*;
        let week = 7 * 86_400;
        for (at, want) in [(0, Bounty), (FIRST_WEEK, Bounty), (FIRST_WEEK + week - 1, Bounty), (FIRST_WEEK + week, Bust), (FIRST_WEEK + 2 * week, Lucky), (FIRST_WEEK + 3 * week, Match), (FIRST_WEEK + 4 * week, Suited), (FIRST_WEEK + 5 * week, Bounty)] {
            assert_eq!(SideKind::third_at(at), want, "{at}");
        }
        assert_eq!(SideKind::slots(Bust).map(SideKind::slot), [0, 1, 2]);
    }

    #[test]
    fn the_walrus_draws_his_hand_out_for_a_bust_bet() {
        // A 16 to the Walrus against a player who busts, and one who has
        // blackjack: without the bet he would not draw at all.
        for (next, hit_first) in [(&[10, 10, 6, 6, 10][..], true), (&[1, 10, 10, 6, 10], false)] {
            let mut s = rich();
            rig(&mut s, next);
            deal_with(&mut s, Stake::Shells(20), [0, 0, 10], SideKind::Bust, || unreachable!()).unwrap();
            if hit_first {
                assert_eq!(s.table.round.as_ref().unwrap().sides[0].pays, 0, "not decided at the deal");
                hit(&mut s);
            }
            let round = s.table.round.as_ref().unwrap();
            assert_eq!((dealer(&s).len(), round.sides[0].pays), (3, 1));
            assert_eq!(i64::from(s.shells) - 1000, round.gain().shells);
            assert!(s.table.is_sound());
        }
    }

    /// A round saved by the version before the weeks, its Bounty still open.
    #[test]
    fn a_round_saved_before_the_weeks_still_settles() {
        let saved = r#"{"seed":1,"gone":4,"round":{"stake":{"shells":20},"dealer":[9,6],"hands":[{"cards":[12,25],"doubled":false,"done":false,"outcome":null}],"asks":false,"insured":0,"sides":[{"kind":"bounty","chips":5,"pays":10}]}}"#;
        let mut s = rich();
        s.table = serde_json::from_str(saved).unwrap();
        assert!(s.table.is_sound());
        stand(&mut s);
        // 20 against his 17: the hand wins, and two kings pay 10 to 1.
        assert_eq!(s.shells, 1000 + 40 + 55);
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

    /// Cards by rank, each place's two, and the dealer's: `set_up` for more
    /// than one place, the stakes taken as paid.
    fn places(s: &mut Purse, dealer: [u8; 2], places: &[(u32, [u8; 2])]) {
        let lay = |s: &mut Purse, bet: u32, mine: [u8; 2]| {
            s.shells -= bet;
            set_up(s, Stake::Shells(bet), &dealer.map(c), &[&mine.map(c)]);
            s.table.round.take().unwrap()
        };
        let mut rounds: Vec<Round> = places.iter().map(|&(bet, mine)| lay(s, bet, mine)).collect();
        s.table.round = Some(rounds.remove(0));
        s.table.beside = rounds;
        s.table.spots = (0..places.len() as u8).collect();
    }

    fn all_outcomes(s: &Purse) -> Vec<Outcome> {
        s.table.rounds().flat_map(|r| &r.hands).filter_map(|h| h.outcome).collect()
    }

    fn reloaded(s: &Purse) -> Purse {
        serde_json::from_str(&serde_json::to_string(s).unwrap()).unwrap()
    }

    const MOVES: [fn(&mut Purse); 8] = [hit, stand, double, split, surrender, insure, decline, even_money];

    /// After the table is over no press moves or pays anything.
    fn settled(s: &Purse) {
        let mut again = s.clone();
        MOVES.iter().for_each(|action| action(&mut again));
        assert_eq!(&again, s);
    }

    #[test]
    fn places_are_dealt_round_the_table() {
        for seed in 1..200u64 {
            let mut s = rich();
            deal_places(&mut s, &[(5, [0; 3]), (10, [0; 3]), (20, [0; 3])], &[2, 1, 0], SideKind::Bounty, || seed).unwrap();
            let shoe = shoe(seed);
            let got: Vec<&[Card]> = s.table.rounds().map(|r| &r.hands[0].cards[..]).collect();
            assert_eq!(got, [[shoe[0], shoe[4]], [shoe[1], shoe[5]], [shoe[2], shoe[6]]]);
            assert!(s.table.rounds().all(|r| r.dealer[..2] == [shoe[3], shoe[7]]));
        }
        // One place is dealt as it always was, and saved without a trace.
        for seed in 1..200u64 {
            let (mut one, mut other) = (rich(), rich());
            deal_with(&mut one, Stake::Shells(20), [5, 0, 10], SideKind::Bounty, || seed).unwrap();
            deal_places(&mut other, &[(20, [5, 0, 10])], &[1], SideKind::Bounty, || seed).unwrap();
            assert_eq!(one, other);
            let shoe = shoe(seed);
            assert_eq!(one.table.round.as_ref().unwrap().hands[0].cards, [shoe[0], shoe[2]]);
            assert!(!serde_json::to_string(&one).unwrap().contains("beside"));
        }
    }

    #[test]
    fn places_are_paid_for_together_or_not_at_all() {
        let mut s = rich();
        s.shells = 44;
        let three = [(20, [0; 3]), (10, [5, 0, 0]), (10, [0; 3])];
        let before = s.clone();
        for bad in [&three[..], &[], &[(5, [0; 3]); 4], &[(5, [0; 3]), (201, [0; 3])], &[(5, [0; 3]), (5, [30, 0, 0])]] {
            assert!(deal_places(&mut s, bad, &[2, 1, 0, 3][..bad.len()], SideKind::Bounty, || 1).is_err(), "{bad:?}");
            assert_eq!(s, before);
        }
        s.shells = 45;
        deal_places(&mut s, &three, &[2, 1, 0], SideKind::Bounty, || 3).unwrap();
        assert_eq!(s.table.rounds().count(), 3);
        if s.table.playing() {
            assert_eq!(s.shells, 0);
            assert!(deal_places(&mut s, &three, &[2, 1, 0], SideKind::Bounty, || 3).is_err());
        }
        // A treat takes one place, and takes the others' rounds off the table.
        s.table = Table::shuffled(1);
        places(&mut s, [10, 7], &[(0, [10, 9]), (0, [10, 8])]);
        stand(&mut s);
        stand(&mut s);
        deal(&mut s, Stake::Sardine, || 1).unwrap();
        assert!(s.table.beside.is_empty());
    }

    /// Each place has its own top bet, and knows where on the table it is.
    #[test]
    fn places_share_the_top_bet_and_keep_their_spots() {
        let mut s = rich();
        s.shells = 10_000;
        // Each hand has its own top bet, and no more than that.
        assert!(deal_places(&mut s, &[(201, [0; 3]), (55, [0; 3])], &[1, 0], SideKind::Bounty, || 5).is_err());
        assert!(deal_places(&mut s, &[(5, [0; 3]), (5, [0; 3])], &[1, 1], SideKind::Bounty, || 5).is_err());
        assert!(deal_places(&mut s, &[(5, [0; 3])], &[3], SideKind::Bounty, || 5).is_err());
        assert_eq!(s.shells, 10_000);
        deal_places(&mut s, &[(150, [25; 3]), (50, [0; 3])], &[2, 0], SideKind::Bounty, || 5).unwrap();
        assert_eq!([s.table.spot(0), s.table.spot(1)], [2, 0]);
        assert!(s.table.is_sound());
        assert_eq!(reloaded(&s).table, s.table);
        s.table.spots = vec![1, 1];
        assert!(!s.table.is_sound());
        s.table.spots.clear();
        assert!(!s.table.is_sound());
    }

    #[test]
    fn insurance_is_answered_by_every_place_before_the_walrus_looks() {
        // Places: a blackjack, sixteen, a blackjack. Cards by value: a card
        // each, the ace, a card each, the hidden one.
        for hole in [10, 7] {
            let walrus = hole == 10;
            let mut s = rich();
            // As the deal leaves them under an ace.
            places(&mut s, [1, hole], &[(20, [1, 10]), (40, [10, 6]), (60, [1, 13])]);
            s.table.rounds_mut().for_each(|r| r.asks = true);
            assert!(s.table.asking() && s.table.at() == 0 && s.table.current().unwrap().even_money());
            // What a waiting table shows is the same whatever he has.
            let shown = |s: &Purse| s.table.rounds().map(|r| (r.asks, r.insured, r.hands.clone())).collect::<Vec<_>>();
            even_money(&mut s);
            assert_eq!((s.table.at(), s.shells), (1, 880));
            assert!(s.table.round.as_ref().unwrap().over() && !s.table.over() && !can_surrender(&s));
            insure(&mut s);
            assert_eq!((s.table.at(), s.shells), (2, 860));
            let waiting = shown(&s);
            assert_eq!(waiting[1].2[0], Hand::new(waiting[1].2[0].cards.clone()), "neither done nor settled");
            assert!(s.table.is_sound() && !can_insure(&s));
            // The one who waits can't be played.
            let held = s.clone();
            [hit, stand, double, split, surrender, insure].iter().for_each(|action| action(&mut s));
            assert_eq!(s, held);
            assert_eq!(reloaded(&s), s);
            decline(&mut s);
            if walrus {
                assert!(s.table.over());
                assert_eq!(all_outcomes(&s), [Outcome::EvenMoney, Outcome::Lose, Outcome::Push]);
                // 40 even money, 60 insurance, 60 back.
                assert_eq!(s.shells, 860 + 40 + 60 + 60);
            } else {
                // Only the sixteen is left to play.
                assert_eq!((s.table.at(), s.shells), (1, 860));
                stand(&mut s);
                assert!(s.table.over());
                let dealer = &s.table.round.as_ref().unwrap().dealer;
                assert!(total(dealer).0 >= 17 && s.table.rounds().all(|r| &r.dealer == dealer));
                assert_eq!(all_outcomes(&s)[0], Outcome::EvenMoney);
                assert_eq!(all_outcomes(&s)[2], Outcome::Blackjack);
            }
            assert_eq!(i64::from(s.shells) - 1000, s.table.gain().shells);
            settled(&s);
        }
        // Declining leaves a blackjack as undone as any hand while others are asked.
        let mut s = rich();
        rig(&mut s, &[1, 9, 1, 10, 7, 10]);
        deal_places(&mut s, &[(20, [0; 3]), (20, [0; 3])], &[1, 0], SideKind::Bounty, || unreachable!()).unwrap();
        decline(&mut s);
        let first = s.table.round.as_ref().unwrap();
        assert!(!first.asks && !first.over() && first.hands[0].outcome.is_none());
        assert_eq!(s.table.at(), 1);
    }

    #[test]
    fn a_place_done_early_waits_and_the_dealer_draws_once() {
        // The first has a blackjack from the deal, the second gives up.
        let mut s = rich();
        places(&mut s, [9, 7], &[(20, [1, 10]), (20, [10, 6]), (20, [10, 6])]);
        // A blackjack is done at the deal.
        s.table.round.as_mut().unwrap().hands[0].done = true;
        rig(&mut s, &[2]);
        assert_eq!((s.table.at(), s.shells), (1, 940));
        surrender(&mut s);
        assert_eq!((s.table.at(), s.shells), (2, 940));
        assert!(!s.table.over() && can_surrender(&s));
        stand(&mut s);
        // Nine and seven draws the two: eighteen.
        assert_eq!(all_outcomes(&s), [Outcome::Blackjack, Outcome::Surrender, Outcome::Lose]);
        assert_eq!(s.shells, 940 + 50 + 10);
        assert_eq!(i64::from(s.shells) - 1000, s.table.gain().shells);
        settled(&s);
        // Even money on one and nothing left for the other: no card is drawn.
        let mut s = rich();
        places(&mut s, [1, 6], &[(10, [1, 13]), (10, [10, 6])]);
        s.table.rounds_mut().for_each(|r| r.asks = true);
        even_money(&mut s);
        decline(&mut s);
        rig(&mut s, &[10]);
        hit(&mut s);
        assert_eq!(all_outcomes(&s), [Outcome::EvenMoney, Outcome::Bust]);
        assert_eq!((s.table.round.as_ref().unwrap().dealer.len(), s.shells), (2, 1000));
        settled(&s);
    }

    #[test]
    fn six_hands_at_most_on_the_whole_table() {
        let mut s = rich();
        places(&mut s, [10, 7], &[(5, [8, 8]), (5, [8, 8]), (5, [8, 8])]);
        for hands in 4..=6 {
            rig(&mut s, &[8, 8]);
            assert!(can_split(&s), "{hands}");
            split(&mut s);
            assert_eq!(s.table.rounds().map(|r| r.hands.len()).sum::<usize>(), hands);
        }
        assert_eq!(s.table.round.as_ref().unwrap().hands.len(), MAX_HANDS);
        assert!(!can_split(&s) && s.table.is_sound());
        let full = s.clone();
        split(&mut s);
        assert_eq!(s, full);
        // The second place has room of its own, the table has none.
        (0..4).for_each(|_| stand(&mut s));
        assert_eq!(s.table.at(), 1);
        assert!(!can_split(&s) && can_double(&s));
        // Each needs its stake at the press.
        s.shells = 4;
        assert!(!can_double(&s));
        // Two places, two and four: full as well.
        let mut s = rich();
        places(&mut s, [10, 7], &[(5, [8, 8]), (5, [8, 8])]);
        for _ in 0..4 {
            rig(&mut s, &[8, 8]);
            split(&mut s);
        }
        assert_eq!(s.table.rounds().map(|r| r.hands.len()).collect::<Vec<_>>(), [4, 1]);
        assert!(!can_split(&s), "four in the first place");
    }

    #[test]
    fn a_broken_table_of_places_is_refused() {
        let mut s = rich();
        places(&mut s, [10, 7], &[(5, [8, 9]), (5, [8, 9]), (5, [8, 9])]);
        assert!(s.table.is_sound());
        let broken = |change: fn(&mut Table)| {
            let mut t = s.table.clone();
            change(&mut t);
            !t.is_sound()
        };
        assert!(broken(|t| t.round = None));
        assert!(broken(|t| t.beside.push(t.beside[0].clone())));
        assert!(broken(|t| t.beside[1].dealer[1] = Card(0)));
        assert!(broken(|t| t.beside[1].stake = Stake::Sardine));
        assert!(broken(|t| t.round.as_mut().unwrap().stake = Stake::Salmon));
        assert!(broken(|t| t.beside[0].hands[0].cards.truncate(1)));
        assert!(broken(|t| {
            let hand = t.beside[0].hands[0].clone();
            t.beside[0].hands = vec![hand.clone(); 4];
            t.beside[1].hands = vec![hand; 2];
        }));
    }

    /// Thousands of shoes, one to three places, any press at any time: the
    /// purse is what it was, less every stake, plus everything returned.
    #[test]
    fn every_shell_is_paid_exactly_once() {
        for seed in 1..6000u64 {
            let n = 1 + (seed % 3) as usize;
            let mut dice = seed;
            let mut roll = |m: u64| {
                dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                (dice >> 33) % m
            };
            let bets: Vec<(u32, [u32; 3])> = (0..n).map(|_| (5 + roll(40) as u32, [0; 3].map(|_| roll(2) as u32 * 5))).collect();
            let mut s = Purse { shells: 10_000, table: Table::shuffled(seed), ..Default::default() };
            deal_places(&mut s, &bets, &[2, 1, 0][..bets.len()], SideKind::Bounty, || unreachable!()).unwrap();
            let staked: u32 = bets.iter().map(|(b, sides)| b + sides.iter().sum::<u32>()).sum();
            if s.table.playing() {
                assert_eq!(s.shells, 10_000 - staked);
            }
            let mut presses = 0;
            while s.table.playing() {
                // The same after a restart in the middle of it.
                let mut other = reloaded(&s);
                assert!(other == s && s.table.is_sound(), "{seed}");
                let action = MOVES[roll(MOVES.len() as u64) as usize];
                let had = s.shells;
                action(&mut s);
                action(&mut other);
                assert_eq!(other, s, "{seed}");
                // Only stakes leave while the table is on.
                assert!(!s.table.playing() || s.shells <= had, "{seed}");
                assert!(s.table.rounds().map(|r| r.hands.len()).sum::<usize>() <= if n == 1 { MAX_HANDS } else { MAX_ON_TABLE });
                presses += 1;
                assert!(presses < 500, "{seed}");
            }
            assert_eq!(i64::from(s.shells) - 10_000, s.table.gain().shells, "{seed}");
            assert!(s.table.is_sound() && s.table.over(), "{seed}");
            settled(&s);
        }
    }
}

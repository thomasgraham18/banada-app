//! Igloo 21 for the pot: ten rounds against one Old Walrus, the same play
//! chips on every seat, all picking at once. Whoever is furthest ahead of the
//! Walrus after the tenth wins (`crate::pot` shares the shells; none are
//! handled here). A round is dealt and settled as at the friends' table
//! (`admin/src/table.rs`): each seat against its own copy of the Walrus's shoe,
//! so all see the same cards, and the seats' shoe is one, handed from seat to
//! seat, the last seat first.
//!
//! Scores are in half bets, so that a blackjack (3 to 2), a surrender and
//! insurance come out whole: a win is +2.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{BotStyle, Dice, Rules};
use crate::{
    blackjack::{self as rules, Bank, Card, Hand, Outcome, Stake, Table},
    gamenight_result::NightGame,
    hands::{self, Play},
    pot::Pot,
};

pub const ROUNDS: u32 = 10;
/// Play chips on every seat, every round. Even, so half of it is whole.
pub const BET: u32 = 10;
/// A finished round lies there this long.
const LOOK_MS: u64 = 5000;
/// A pick.
pub const PICK_SECS: u32 = 30;

/// One seat's cards in a round, and what was put down and came back.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Spot {
    table: Table,
    walrus: Table,
    staked: u32,
    back: u32,
}

impl Spot {
    fn playing(&self) -> bool {
        self.table.playing()
    }

    fn asks(&self) -> bool {
        self.table.round.as_ref().is_some_and(|r| r.asks)
    }

    fn may(&self, play: Play) -> bool {
        let seat = hands::Seat { table: self.table.clone(), chips: u32::MAX, walrus: Table::default() };
        !matches!(play, Play::Deal(_)) && hands::allowed(&seat, play)
    }

    fn make(&mut self, play: Play) {
        match play {
            Play::Deal(_) => {}
            Play::Hit => rules::hit(self),
            Play::Stand => rules::stand(self),
            Play::Double => rules::double(self),
            Play::Split => rules::split(self),
            Play::Insure => rules::insure(self),
            Play::Decline => rules::decline(self),
            Play::EvenMoney => rules::even_money(self),
            Play::Surrender => rules::surrender(self),
        }
    }

    /// What the finished round brought, in half bets.
    fn halves(&self) -> i32 {
        (i64::from(self.back) - i64::from(self.staked)).saturating_mul(2) as i32 / BET as i32
    }
}

impl Bank for Spot {
    fn table(&self) -> &Table {
        &self.table
    }

    fn table_mut(&mut self) -> &mut Table {
        &mut self.table
    }

    fn affords(&self, _: Stake) -> bool {
        true
    }

    fn take(&mut self, stake: Stake) {
        if let Stake::Shells(n) = stake {
            self.staked = self.staked.saturating_add(n);
        }
    }

    fn give(&mut self, stake: Stake, times: u32) {
        if let Stake::Shells(n) = stake {
            self.back = self.back.saturating_add(n.saturating_mul(times));
        }
    }

    fn dealer_card(&mut self) -> Card {
        self.walrus.draw()
    }
}

/// The whole game. Holds the shoes, so it is never `Debug`.
#[derive(Serialize, Deserialize)]
pub struct Igloo21 {
    spots: Vec<Spot>,
    /// Half bets ahead of the Walrus, by seat.
    score: Vec<i32>,
    /// 1 to `ROUNDS`.
    round: u32,
    /// Goes up with every pick everyone is asked for.
    beat: u32,
    /// The seats' shoe.
    shoe: Table,
    /// What each seat has picked this beat.
    picks: Vec<Option<Play>>,
    /// When the next round is dealt.
    next: Option<u64>,
}

/// Where the round stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The Walrus shows an ace.
    Asking,
    Picking,
    /// The round is over, the next one on its way.
    Looking,
    /// The tenth is over.
    Over,
}

/// One seat, as everyone sees it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct SeatCards {
    pub hands: Vec<Hand>,
    /// Still to answer the ace.
    pub asks: bool,
    pub insured: u32,
    /// Has picked (what, nobody hears).
    pub picked: bool,
    /// Half bets so far.
    pub score: i32,
    /// What this round brought, once it is over.
    pub last: Option<i32>,
}

/// The same for every seat: all cards lie open but the Walrus's.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct View {
    pub round: u32,
    pub beat: u32,
    pub phase: Phase,
    /// Only the open card until every seat is done.
    pub walrus: Vec<Card>,
    pub seats: Vec<SeatCards>,
}

impl Igloo21 {
    fn playing(&self) -> bool {
        self.spots.iter().any(Spot::playing)
    }

    fn over(&self) -> bool {
        self.round >= ROUNDS && !self.playing()
    }

    fn deal(&mut self, now: u64, dice: &mut Dice) {
        let mut seed = || u64::from(dice(u32::MAX)) << 32 | u64::from(dice(u32::MAX));
        self.shoe = Table::shuffled(seed());
        let walrus = Table::shuffled(seed());
        (self.round, self.beat, self.next) = (self.round + 1, 1, None);
        for spot in self.spots.iter_mut().rev() {
            *spot = Spot { walrus: walrus.clone(), ..Spot::default() };
            spot.table.take_shoe(&self.shoe);
            // The shoe is shuffled already, so no seed is asked for; and the
            // bet is within the limits.
            if rules::deal(spot, Stake::Shells(BET), || 1).is_ok() {
                self.shoe.take_shoe(&spot.table);
            }
        }
        self.picks.iter_mut().for_each(|p| *p = None);
        if !self.playing() {
            self.end(now);
        }
    }

    /// Everyone has picked: all at once, the last seat first.
    fn apply(&mut self, now: u64) {
        for (spot, pick) in self.spots.iter_mut().zip(&mut self.picks).rev() {
            let Some(play) = pick.take() else { continue };
            spot.table.take_shoe(&self.shoe);
            spot.make(play);
            self.shoe.take_shoe(&spot.table);
        }
        self.beat += 1;
        if !self.playing() {
            self.end(now);
        }
    }

    fn end(&mut self, now: u64) {
        for (score, spot) in self.score.iter_mut().zip(&self.spots) {
            *score += spot.halves();
        }
        self.next = (self.round < ROUNDS).then_some(now + LOOK_MS);
    }
}

impl Rules for Igloo21 {
    const GAME: NightGame = NightGame::Igloo21;
    const NAME: &'static str = "Igloo 21 for the pot";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 5;
    const TURN_SECS: Option<u32> = Some(PICK_SECS);
    const POT: Pot = Pot::Only;
    type Move = Play;
    type View = View;

    fn new(seats: usize, _: &Value, now: u64, dice: &mut Dice) -> Self {
        let mut game = Igloo21 { spots: vec![Spot::default(); seats], score: vec![0; seats], round: 0, beat: 0, shoe: Table::default(), picks: vec![None; seats], next: None };
        game.deal(now, dice);
        game
    }

    fn turn(&self) -> Vec<usize> {
        self.spots.iter().zip(&self.picks).enumerate().filter(|(_, (s, p))| s.playing() && p.is_none()).map(|(i, _)| i).collect()
    }

    fn play(&mut self, seat: usize, m: Play, now: u64, _: &mut Dice) -> bool {
        let may = self.spots.get(seat).is_some_and(|s| s.playing() && s.may(m));
        if !may || self.picks[seat].is_some() {
            return false;
        }
        self.picks[seat] = Some(m);
        if self.turn().is_empty() {
            self.apply(now);
        }
        true
    }

    fn view(&self, _: Option<usize>) -> View {
        let done = !self.playing();
        // The Walrus drew only for those it mattered to: all the same cards.
        let longest = self.spots.iter().filter_map(|s| Some(&s.table.round.as_ref()?.dealer)).max_by_key(|d| d.len());
        let mut walrus = longest.cloned().unwrap_or_default();
        if !done {
            walrus.truncate(1);
        }
        let seats = self
            .spots
            .iter()
            .enumerate()
            .map(|(i, spot)| {
                let round = spot.table.round.as_ref();
                let mut hands = round.map(|r| r.hands.clone()).unwrap_or_default();
                // What says something about the Walrus waits for everyone.
                if !done {
                    for hand in &mut hands {
                        hand.outcome = hand.outcome.filter(|o| matches!(o, Outcome::Bust | Outcome::Surrender | Outcome::EvenMoney));
                    }
                }
                SeatCards { hands, asks: spot.asks(), insured: round.map_or(0, |r| r.insured), picked: self.picks[i].is_some(), score: self.score[i], last: done.then(|| spot.halves()) }
            })
            .collect();
        let phase = match () {
            _ if self.over() => Phase::Over,
            _ if done => Phase::Looking,
            _ if self.spots.iter().any(|s| s.playing() && s.asks()) => Phase::Asking,
            _ => Phase::Picking,
        };
        View { round: self.round, beat: self.beat, phase, walrus, seats }
    }

    fn winners(&self) -> Option<Vec<usize>> {
        self.over().then(|| self.places(self.spots.len()).into_iter().next().unwrap_or_default())
    }

    fn places(&self, seats: usize) -> Vec<Vec<usize>> {
        let mut order: Vec<usize> = (0..seats.min(self.score.len())).collect();
        order.sort_by_key(|&s| Reverse(self.score[s]));
        order.chunk_by(|&a, &b| self.score[a] == self.score[b]).map(<[usize]>::to_vec).collect()
    }

    /// The plain play, for a turn that ran out and for a seat that was left.
    fn bot(&self, seat: usize, _: BotStyle, _: &mut Dice) -> Play {
        let round = self.spots.get(seat).and_then(|s| s.table.round.as_ref());
        match round {
            Some(r) if r.asks => Play::Decline,
            Some(r) if r.active().is_some_and(|i| r.hands[i].total() < 12) => Play::Hit,
            _ => Play::Stand,
        }
    }

    fn next_due(&self) -> Option<u64> {
        self.next
    }

    fn tick(&mut self, now: u64, dice: &mut Dice) {
        if self.next.is_some_and(|t| t <= now) {
            self.deal(now, dice);
        }
    }
}

#[cfg(test)]
mod tests;

//! Play counters: what one PC has seen of its player's games. Plain data and
//! pure counting; the app keeps them in `igloo.json` and nothing sends them
//! anywhere. Each count is made once by whoever calls (`client`'s
//! `games::stats` keeps the markers).

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::{
    blackjack::{natural, total, Outcome, Round, Stake},
    holdem::{best, known_equity, Card, Mine, TableView},
    shells::Shells,
};

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    /// When the first thing was counted, in seconds since 1970; 0: nothing yet.
    pub since: u64,
    pub twentyone: Tables,
    pub holdem: Poker,
    /// Cold Bluff: my own dice by face, one to six.
    pub dice: [u64; 6],
    /// Finished games by `talk::game_id`.
    pub games: BTreeMap<String, Record>,
    /// Rounds at the friends' table checked against their seal (`fair`). One
    /// that can't be read starts over, and nothing else with it.
    #[serde(deserialize_with = "lenient")]
    pub proven: Proven,
    /// Hands of Igloo 21 lost in a row, alone and at the friends' table.
    pub losing: u32,
    /// Hands won in a row, likewise.
    pub winning: u32,
}

/// The "By the book" line's help: it shows for this many first hands, and
/// after this many lost in a row until the next win.
pub const BOOK_FIRST: u64 = 10;
pub const BOOK_AFTER: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Proven {
    pub rounds: u32,
    /// Of those, the ones that didn't hold.
    pub broken: u32,
    /// Rounds played that couldn't be checked, and so aren't in `rounds`.
    pub unchecked: u32,
}

fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Proven, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// Igloo 21, by where it was played.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tables {
    pub solo: Twentyone,
    pub daily: Twentyone,
    pub friends: Twentyone,
    pub pot: Twentyone,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Poker {
    pub solo: Holdem,
    pub friends: Holdem,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub solo: Results,
    pub friends: Results,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Results {
    pub won: u64,
    pub drawn: u64,
    pub lost: u64,
}

impl Tables {
    /// Hands won at all of them.
    pub fn won(&self) -> u64 {
        [&self.solo, &self.daily, &self.friends, &self.pot].iter().fold(0, |n, t| t.won.saturating_add(n))
    }
}

/// `won + pushed + lost + surrendered == hands`; each hand of a split is one.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Twentyone {
    pub rounds: u64,
    pub hands: u64,
    /// Blackjacks and even money among them.
    pub won: u64,
    pub pushed: u64,
    /// Busts among them.
    pub lost: u64,
    pub surrendered: u64,
    pub blackjacks: u64,
    pub walrus_blackjacks: u64,
    pub busts: u64,
    pub walrus_busts: u64,
    pub doubles_won: u64,
    pub doubles_lost: u64,
    pub splits: u64,
    pub insured: u64,
    pub insured_won: u64,
    /// Real shells staked in all, and returned in all.
    pub put: Shells,
    pub back: Shells,
    /// Every card in my hands at the end, ace to king.
    pub dealt: [u64; 13],
    /// The Walrus's open card, ace to king.
    pub up: [u64; 13],
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Holdem {
    /// Dealt in.
    pub hands: u64,
    pub showdowns_won: u64,
    /// Won because everyone else folded.
    pub quiet_won: u64,
    pub pairs: u64,
    pub suited: u64,
    /// My best hand when the board was complete and I hadn't folded, by
    /// `Category`, high card first.
    pub made: [u64; 9],
    /// Betting stopped before the river with me in and every hand open.
    pub all_ins: u64,
    /// Over those: my equity of the main pot then, and what I got of it, both
    /// in thousandths.
    pub expected: u64,
    pub got: u64,
}

fn bump(n: &mut u64, by: u64) {
    *n = n.saturating_add(by);
}

fn bump_all<const N: usize>(into: &mut [u64; N], from: &[u64; N]) {
    into.iter_mut().zip(from).for_each(|(a, b)| bump(a, *b));
}

fn shells(n: i64) -> Shells {
    Shells::from(n.max(0) as u64)
}

impl Stats {
    /// Sum another PC's in.
    pub fn add(&mut self, other: &Stats) {
        self.since = match (self.since, other.since) {
            (0, b) => b,
            (a, 0) => a,
            (a, b) => a.min(b),
        };
        self.twentyone.solo.add(&other.twentyone.solo);
        self.twentyone.daily.add(&other.twentyone.daily);
        self.twentyone.friends.add(&other.twentyone.friends);
        self.twentyone.pot.add(&other.twentyone.pot);
        self.holdem.solo.add(&other.holdem.solo);
        self.holdem.friends.add(&other.holdem.friends);
        bump_all(&mut self.dice, &other.dice);
        self.proven.rounds = self.proven.rounds.saturating_add(other.proven.rounds);
        self.proven.broken = self.proven.broken.saturating_add(other.proven.broken);
        self.proven.unchecked = self.proven.unchecked.saturating_add(other.proven.unchecked);
        for (game, theirs) in &other.games {
            let mine = self.games.entry(game.clone()).or_default();
            mine.solo.add(&theirs.solo);
            mine.friends.add(&theirs.friends);
        }
    }

    /// Follow the run of losses through a finished round, alone or at the
    /// friends' table: a lost hand counts, a win ends the run, a push does
    /// neither.
    pub fn run(&mut self, round: &Round) {
        for outcome in round.hands.iter().filter_map(|h| h.outcome) {
            match outcome {
                Outcome::Win | Outcome::Blackjack | Outcome::EvenMoney => (self.winning, self.losing) = (self.winning.saturating_add(1), 0),
                Outcome::Lose | Outcome::Bust | Outcome::Surrender => (self.winning, self.losing) = (0, self.losing.saturating_add(1)),
                Outcome::Push => {}
            }
        }
    }

    /// Does a player who asks for the book only when losing get it now?
    pub fn book_wanted(&self) -> bool {
        self.twentyone.solo.hands.saturating_add(self.twentyone.friends.hands) < BOOK_FIRST || self.losing >= BOOK_AFTER
    }

    /// A finished game. `won`: `None` for a draw.
    pub fn result(&mut self, game: &str, solo: bool, won: Option<bool>) {
        let record = self.games.entry(game.to_owned()).or_default();
        let results = if solo { &mut record.solo } else { &mut record.friends };
        match won {
            Some(true) => bump(&mut results.won, 1),
            Some(false) => bump(&mut results.lost, 1),
            None => bump(&mut results.drawn, 1),
        }
    }

    /// Everything won so far: finished games, hands of Igloo 21 and Hold'em pots.
    /// Only good for seeing that it went up.
    pub fn wins(&self) -> u64 {
        let games = self.games.values().flat_map(|r| [r.solo.won, r.friends.won]);
        let tables = [&self.twentyone.solo, &self.twentyone.daily, &self.twentyone.friends, &self.twentyone.pot].map(|t| t.won);
        let poker = [&self.holdem.solo, &self.holdem.friends].map(|h| h.showdowns_won.saturating_add(h.quiet_won));
        games.chain(tables).chain(poker).fold(0, u64::saturating_add)
    }

    /// My own dice of one new roll.
    pub fn roll(&mut self, mine: &[u8]) {
        for &face in mine.iter().filter(|f| (1..=6).contains(*f)) {
            bump(&mut self.dice[usize::from(face - 1)], 1);
        }
    }
}

impl Results {
    pub fn add(&mut self, other: &Results) {
        bump(&mut self.won, other.won);
        bump(&mut self.drawn, other.drawn);
        bump(&mut self.lost, other.lost);
    }
}

impl Twentyone {
    pub fn add(&mut self, o: &Twentyone) {
        for (mine, theirs) in [
            (&mut self.rounds, o.rounds),
            (&mut self.hands, o.hands),
            (&mut self.won, o.won),
            (&mut self.pushed, o.pushed),
            (&mut self.lost, o.lost),
            (&mut self.surrendered, o.surrendered),
            (&mut self.blackjacks, o.blackjacks),
            (&mut self.walrus_blackjacks, o.walrus_blackjacks),
            (&mut self.busts, o.busts),
            (&mut self.walrus_busts, o.walrus_busts),
            (&mut self.doubles_won, o.doubles_won),
            (&mut self.doubles_lost, o.doubles_lost),
            (&mut self.splits, o.splits),
            (&mut self.insured, o.insured),
            (&mut self.insured_won, o.insured_won),
        ] {
            bump(mine, theirs);
        }
        self.pay(o.put, o.back);
        bump_all(&mut self.dealt, &o.dealt);
        bump_all(&mut self.up, &o.up);
    }

    /// Real shells put down and returned.
    pub fn pay(&mut self, put: Shells, back: Shells) {
        self.put += put;
        self.back += back;
    }

    /// One round that is over (another is ignored). `real`: its shells are
    /// real ones, so they go into `put` and `back`; treats never do.
    pub fn count(&mut self, round: &Round, real: bool) {
        let ended = !round.asks && round.over() && !round.hands.is_empty() && round.hands.iter().all(|h| h.outcome.is_some());
        let Some(up) = round.dealer.first().filter(|_| ended) else { return };
        bump(&mut self.rounds, 1);
        bump(&mut self.up[usize::from(up.rank() - 1)], 1);
        bump(&mut self.splits, round.hands.len() as u64 - 1);
        let walrus = natural(&round.dealer);
        bump(&mut self.walrus_blackjacks, u64::from(walrus));
        bump(&mut self.walrus_busts, u64::from(total(&round.dealer).0 > 21));
        if round.insured > 0 {
            bump(&mut self.insured, 1);
            bump(&mut self.insured_won, u64::from(walrus));
        }
        let mut stakes = 0;
        for hand in &round.hands {
            let Some(outcome) = hand.outcome else { continue };
            bump(&mut self.hands, 1);
            stakes += 1 + i64::from(hand.doubled);
            hand.cards.iter().for_each(|c| bump(&mut self.dealt[usize::from(c.rank() - 1)], 1));
            let won = match outcome {
                Outcome::Win | Outcome::Blackjack | Outcome::EvenMoney => {
                    bump(&mut self.won, 1);
                    bump(&mut self.blackjacks, u64::from(outcome != Outcome::Win));
                    Some(true)
                }
                Outcome::Push => {
                    bump(&mut self.pushed, 1);
                    None
                }
                Outcome::Lose | Outcome::Bust => {
                    bump(&mut self.lost, 1);
                    bump(&mut self.busts, u64::from(outcome == Outcome::Bust));
                    Some(false)
                }
                Outcome::Surrender => {
                    bump(&mut self.surrendered, 1);
                    None
                }
            };
            if let (true, Some(won)) = (hand.doubled, won) {
                bump(if won { &mut self.doubles_won } else { &mut self.doubles_lost }, 1);
            }
        }
        if let (true, Stake::Shells(n)) = (real, round.stake) {
            let put = i64::from(n) * stakes + i64::from(round.insured) + i64::from(round.side_chips());
            self.pay(shells(put), shells(put + round.gain().shells));
        }
    }
}

impl Holdem {
    pub fn add(&mut self, o: &Holdem) {
        for (mine, theirs) in [
            (&mut self.hands, o.hands),
            (&mut self.showdowns_won, o.showdowns_won),
            (&mut self.quiet_won, o.quiet_won),
            (&mut self.pairs, o.pairs),
            (&mut self.suited, o.suited),
            (&mut self.all_ins, o.all_ins),
            (&mut self.expected, o.expected),
            (&mut self.got, o.got),
        ] {
            bump(mine, theirs);
        }
        bump_all(&mut self.made, &o.made);
    }

    /// One hand that has ended, from what the player may see of it: the table
    /// and their own cards. `closed`: the board's size when betting stopped
    /// for good (`Hand::closed_at`), if it did and that is known.
    pub fn count(&mut self, view: &TableView, mine: &Mine, closed: Option<usize>) {
        let (Some(end), Some(spot)) = (&view.end, view.seats.get(mine.seat)) else { return };
        let &[a, b] = mine.cards.as_slice() else { return };
        if spot.out {
            return;
        }
        bump(&mut self.hands, 1);
        bump(&mut self.pairs, u64::from(a.rank() == b.rank()));
        bump(&mut self.suited, u64::from(a.suit() == b.suit()));
        let others: Vec<_> = view.seats.iter().enumerate().filter(|(i, s)| *i != mine.seat && !s.out && !s.folded).map(|(_, s)| s).collect();
        if end.won.get(mine.seat).is_some_and(|&n| n > 0) {
            bump(if others.is_empty() { &mut self.quiet_won } else { &mut self.showdowns_won }, 1);
        }
        if spot.folded {
            return;
        }
        if view.board.len() == 5 {
            let cards: Vec<Card> = [a, b].into_iter().chain(view.board.iter().copied()).collect();
            bump(&mut self.made[best(&cards).rank.category() as usize], 1);
        }
        let Some(closed) = closed.filter(|&n| n < 5 && n <= view.board.len() && !others.is_empty()) else { return };
        let mut hands = vec![[a, b]];
        hands.extend(others.iter().filter_map(|s| <[Card; 2]>::try_from(s.cards.as_slice()).ok()));
        let Some(main) = end.pots.first().filter(|_| hands.len() == others.len() + 1) else { return };
        bump(&mut self.all_ins, 1);
        bump(&mut self.expected, u64::from(known_equity(&hands, &view.board[..closed])));
        if main.winners.contains(&mine.seat) {
            bump(&mut self.got, 1000 / main.winners.len() as u64);
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod book_tests {
    use super::*;

    fn round(outcomes: &[Outcome]) -> Round {
        let hands = outcomes.iter().map(|&o| crate::blackjack::Hand { cards: Vec::new(), doubled: false, done: true, outcome: Some(o) }).collect();
        Round { stake: Stake::Shells(5), dealer: Vec::new(), hands, asks: false, insured: 0, sides: Vec::new(), half: false }
    }

    #[test]
    fn the_book_is_for_new_players_and_after_three_lost_until_a_win() {
        let mut stats = Stats::default();
        assert!(stats.book_wanted());
        stats.twentyone.solo.hands = 6;
        stats.twentyone.friends.hands = 4;
        assert!(!stats.book_wanted());
        stats.run(&round(&[Outcome::Lose, Outcome::Bust]));
        stats.run(&round(&[Outcome::Push]));
        assert!(!stats.book_wanted());
        stats.run(&round(&[Outcome::Surrender]));
        assert!(stats.book_wanted());
        stats.run(&round(&[Outcome::Push, Outcome::Lose]));
        assert!(stats.book_wanted());
        stats.run(&round(&[Outcome::Blackjack]));
        assert!(!stats.book_wanted());
    }
}

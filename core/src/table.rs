//! Igloo 21's friends' table, shared by the site and the app (`POST /table`,
//! `GET /table`).
//!
//! One table, five seats, everyone against Mr. Walrus. The **site** deals
//! and keeps the clock: the app says what the player wants (`Ask`) and draws
//! the `Answer`. No answer holds a seed, a card not yet drawn, the Walrus's
//! hidden card before every seat is done, or what someone else picked before
//! the picks are all in. Shells never move between friends, and the site
//! doesn't know how many anyone has: it only says what a round took and gave
//! back (`Settled`).

use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};

use crate::{
    blackjack::{half_chip, halves_paid, in_shells, Card, Gain, Hand, Round, Side, SideKind, Stake, Table, MAX_HANDS},
    fair::{Proof, Seal},
    hands::{self, Play, Word},
    shells::Shells,
};

pub use crate::blackjack::{MAX_BET, MIN_BET};

pub const SEATS: usize = 5;
/// From the first bet until the cards are dealt.
pub const BET_SECS: u64 = 15;
/// For insurance or even money.
pub const ASK_SECS: u64 = 12;
/// For one beat.
pub const PICK_SECS: u64 = 20;
/// The clocks wait this long for each card to be laid...
pub const CARD_MS: u64 = 450;
/// ...and this long for each of the Walrus's at the end.
pub const WALRUS_MS: u64 = 700;
/// ...and the next betting clock for the apps to show how the last round came
/// out and sweep its cards away, so a quick friend takes nobody's time.
pub const RESULT_MS: u64 = 9500;
/// Rounds in a row without a bet, and the seat is free.
pub const SIT_OUT: u8 = 3;
/// Nothing heard from someone for this long: they are away.
pub const AWAY_SECS: u64 = 45;
/// A `GET /table` is held this long at most.
pub const HOLD_SECS: u64 = 20;
/// How long the app waits for that answer.
pub const ASK_TIMEOUT_SECS: u64 = HOLD_SECS + 20;
/// Held questions at once; more are answered at once.
pub const MAX_HELD: usize = 12;
/// Shells each when everyone who bet ends ahead, this many times a day (the
/// app counts).
pub const BONUS_SHELLS: u32 = 5;
pub const BONUS_A_DAY: u32 = 3;
pub const REACT_EVERY_MS: u64 = 2000;
pub const REACT_SHOW_MS: u64 = 4000;
/// Settled rounds the site keeps for one friend, and for how long.
pub const OWED_KEPT: usize = 20;
pub const OWED_DAYS: u64 = 7;
/// The longest `POST /table` body taken.
pub const MAX_ASK_BYTES: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Emote {
    Cheer,
    Gasp,
    Laugh,
    Facepalm,
}

/// The `POST /table` body. Every one is safe to send twice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// Just looking (`{}` does too).
    #[default]
    Look,
    /// Take a seat: that one, or any.
    Sit {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seat: Option<usize>,
    },
    Leave,
    /// `round` as last heard. A bet can't be changed. `fun`: play chips,
    /// nothing paid. `salt`: the app's share of the shuffle (`fair`), 0 from
    /// an app from before it.
    Bet {
        round: u64,
        amount: u32,
        fun: bool,
        #[serde(default, skip_serializing_if = "is_zero")]
        salt: u64,
        /// Shells a chip, only so the others can be shown the bet in shells.
        #[serde(default, skip_serializing_if = "no_shells")]
        unit: Shells,
        /// Chips on the side bets (`blackjack::SideKind::slots`), beside `amount`.
        #[serde(default, skip_serializing_if = "no_sides")]
        sides: [u32; 3],
        /// The third side bet the app showed (none: an app from before the
        /// weeks, which showed King's Bounty). With chips on it and another
        /// one this week, the whole bet is not taken.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        third: Option<SideKind>,
        /// This app can be paid half chips (none: an app from before, whose
        /// round rounds as it did).
        // Short on the wire: the longest ask has little room left.
        #[serde(rename = "h", default, skip_serializing_if = "std::ops::Not::not")]
        halves: bool,
    },
    /// `round` and `beat` as last heard. Never `Play::Deal`.
    Pick { round: u64, beat: u32, play: Play },
    React { what: Emote },
    /// The shells of that round are in the igloo.
    Got { round: u64 },
}

fn no_sides(sides: &[u32; 3]) -> bool {
    *sides == [0; 3]
}

fn no_shells(n: &Shells) -> bool {
    n.is_zero()
}

fn is_no_halves(n: &i32) -> bool {
    *n == 0
}

fn is_none_of(n: &u32) -> bool {
    *n == 0
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

pub fn parse_ask(body: &[u8]) -> Option<Ask> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    if value.as_object().is_some_and(serde_json::Map::is_empty) {
        return Some(Ask::Look);
    }
    serde_json::from_value(value).ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Also between rounds: the last one is still there to look at.
    #[default]
    Betting,
    /// The Walrus shows an ace.
    Asking,
    Picking,
    /// From a newer site.
    Unknown,
}

impl<'de> Deserialize<'de> for Phase {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match serde_json::Value::deserialize(d)?.as_str() {
            Some("betting") => Phase::Betting,
            Some("asking") => Phase::Asking,
            Some("picking") => Phase::Picking,
            _ => Phase::Unknown,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Reaction {
    pub what: Emote,
    /// Goes up with every reaction, so a new one is told from one seen.
    pub n: u32,
}

/// One of the five seats. Empty: no `key`.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chair {
    /// `Friend::key`.
    pub key: String,
    /// The asker's own buddy, seated or there for show.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub you: bool,
    /// A buddy there for show: no bet, and it makes way.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub show: bool,
    /// Has left: the cards stay to look at, the seat is free.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fun: bool,
    /// The bet on the round `Answer::round`; 0: none.
    pub bet: u32,
    /// While betting, the bet under the last round's cards.
    pub past_bet: u32,
    /// Shells a chip of the bet shown, as their app said; 0 reads as 1.
    #[serde(skip_serializing_if = "no_shells")]
    pub unit: Shells,
    /// The same for `past_bet`, and for `gain` while betting.
    #[serde(skip_serializing_if = "no_shells")]
    pub past_unit: Shells,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hands: Vec<Hand>,
    /// The asker's own side bets only. While betting, the chips put down;
    /// then those of the round's cards.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sides: Vec<Side>,
    /// Still to answer the Walrus's ace.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub asks: bool,
    pub insured: u32,
    /// Has picked (what, nobody hears).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ready: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub away: bool,
    /// Won or lost, once the round is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<i64>,
    /// Where half chips are paid: the whole chips and the half chips of it,
    /// apart. Each half is rounded on its own for an odd chip, so `gain`
    /// (kept for apps from before) can't say it to the shell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain_chips: Option<i64>,
    #[serde(skip_serializing_if = "is_no_halves")]
    pub gain_halves: i32,
    /// The round on the felt is paid to the half chip.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub half: bool,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub reaction: Option<Reaction>,
}

impl Chair {
    /// The hand being played, if any still is.
    pub fn active(&self) -> Option<usize> {
        self.hands.iter().position(|h| !h.done)
    }

    /// `gain` with its half chips.
    pub fn came(&self) -> Option<Gain> {
        // One hand at one place: half chips it won round up.
        let rounded_up = i64::from(self.gain_halves > 0);
        Some(Gain { shells: self.gain_chips.or(self.gain)?, halves: self.gain_halves.into(), rounded_up, ..Gain::default() })
    }

    /// Up (1), down (-1) or even (0), as the purse moves with chips of `unit`.
    pub fn way(&self, unit: Shells) -> Option<i64> {
        Some(match self.came()?.at(unit) {
            (_, by) if by.is_zero() => 0,
            (true, _) => 1,
            (false, _) => -1,
        })
    }

    /// `gain` without the side bets: how the hands themselves went.
    pub fn hand_gain(&self) -> Option<i64> {
        Some(self.gain? - self.sides.iter().map(|s| s.gain()).sum::<i64>())
    }
}

/// A round that is over and not yet confirmed with `Ask::Got`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Settled {
    pub round: u64,
    /// Everything put down: bet, double, splits, insurance.
    pub staked: u32,
    /// What comes back in all.
    pub back: u32,
    /// Half chips on top of `staked` and `back`.
    #[serde(default, skip_serializing_if = "is_none_of")]
    pub staked_halves: u32,
    #[serde(default, skip_serializing_if = "is_none_of")]
    pub back_halves: u32,
    #[serde(default)]
    pub bonus: bool,
    /// Seconds since 1970.
    #[serde(default)]
    pub at: u64,
}

impl Settled {
    /// Everything put down, in shells of chips worth `unit`.
    pub fn staked_in(&self, unit: Shells) -> Shells {
        in_shells(self.staked.into(), unit) + half_chip(unit).times(self.staked_halves.into())
    }

    /// Everything that comes back.
    pub fn back_in(&self, unit: Shells) -> Shells {
        in_shells(self.back.into(), unit) + halves_paid(self.back_halves, unit)
    }
}

/// The site's answer: the table as this friend may see it.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub word: Word,
    /// Goes up with every change.
    pub rev: u64,
    /// Too many questions are held: ask again later.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub later: bool,
    pub phase: Phase,
    /// Left on the clock; 0 while there is none.
    pub left_ms: u64,
    /// The round being played, or the coming one.
    pub round: u64,
    pub beat: u32,
    /// My seat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub me: Option<usize>,
    /// Seat 0 first; cards come out from seat 4.
    #[serde(deserialize_with = "seats")]
    pub seats: Vec<Chair>,
    /// Only the open card until every seat is done.
    #[serde(deserialize_with = "cards")]
    pub walrus: Vec<Card>,
    /// This site takes side bets: an older one would hold them and play none.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub side_bets: bool,
    /// The third side bet of `round` (none: a site from before the weeks,
    /// which takes King's Bounty).
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub third: Option<SideKind>,
    /// The cards on the table are a finished round's.
    pub over: bool,
    /// Everyone who bet on it ended ahead.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bonus: bool,
    /// Mine only.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub owed: Vec<Settled>,
    /// The promise about `round`'s shuffle (`fair`).
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub seal: Option<Seal>,
    /// The last finished round, opened: never the one being played.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "proof")]
    pub proof: Option<Proof>,
    /// `proof` when a Bust bet was in the round (see `opened`).
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "proof")]
    pub bust_proof: Option<Proof>,
}

impl Answer {
    /// The last finished round, opened, under whichever name.
    pub fn opened(&self) -> Option<&Proof> {
        self.proof.as_ref().or(self.bust_proof.as_ref())
    }

    pub fn mine(&self) -> Option<&Chair> {
        self.seats.get(self.me?)
    }

    /// Would the site take this pick now? (For the buttons.) `shells`: what
    /// can still be put down; play chips are always there.
    pub fn can(&self, play: Play, shells: u32) -> bool {
        let Some(chair) = self.mine() else { return false };
        if self.word != Word::Ok || !matches!(self.phase, Phase::Asking | Phase::Picking) || chair.ready || chair.bet == 0 || chair.active().is_none() {
            return false;
        }
        let round = Round { stake: Stake::Shells(chair.bet), dealer: self.walrus.clone(), hands: chair.hands.clone(), asks: chair.asks, insured: chair.insured, sides: Vec::new(), half: chair.half };
        let mut table = Table::default();
        table.round = Some(round);
        let seat = hands::Seat { table, chips: if chair.fun { u32::MAX } else { shells }, walrus: Table::default() };
        !matches!(play, Play::Deal(_)) && hands::allowed(&seat, play)
    }
}

/// Always five: a seat this version can't read looks empty.
fn seats<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Chair>, D::Error> {
    let fine = |c: &Chair| c.hands.len() <= MAX_HANDS && c.hands.iter().all(|h| !h.cards.is_empty() && h.cards.iter().all(|c| c.0 < 52));
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    let mut seats: Vec<Chair> = all.into_iter().map(|v| serde_json::from_value::<Chair>(v).ok().filter(fine).unwrap_or_default()).collect();
    seats.resize_with(SEATS, Chair::default);
    Ok(seats)
}

fn cards<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Card>, D::Error> {
    let all: Vec<Card> = known(d)?;
    Ok(all.into_iter().filter(|c| c.0 < 52).collect())
}

/// A list without the entries this version can't read.
fn known<'de, T: DeserializeOwned, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

fn maybe<'de, T: DeserializeOwned, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

fn proof<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Proof>, D::Error> {
    Ok(maybe(d)?.filter(Proof::fits))
}

/// The site's answer to either question.
pub fn parse_answer(bytes: &[u8]) -> Option<Answer> {
    serde_json::from_slice(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_asks_that_travel() {
        for (ask, text) in [
            (Ask::Look, r#""look""#),
            (Ask::Sit { seat: None }, r#"{"sit":{}}"#),
            (Ask::Sit { seat: Some(4) }, r#"{"sit":{"seat":4}}"#),
            (Ask::Leave, r#""leave""#),
            (Ask::Bet { round: 7, amount: 25, fun: true, salt: 0, unit: Shells::ZERO, sides: [0; 3], third: None, halves: false }, r#"{"bet":{"round":7,"amount":25,"fun":true}}"#),
            (Ask::Bet { round: 7, amount: 25, fun: false, salt: u64::MAX, unit: Shells::ZERO, sides: [0; 3], third: None, halves: false }, r#"{"bet":{"round":7,"amount":25,"fun":false,"salt":18446744073709551615}}"#),
            (Ask::Pick { round: 7, beat: 2, play: Play::EvenMoney }, r#"{"pick":{"round":7,"beat":2,"play":"even_money"}}"#),
            (Ask::Bet { round: 7, amount: 25, fun: false, salt: 0, unit: Shells::ZERO, sides: [0; 3], third: None, halves: true }, r#"{"bet":{"round":7,"amount":25,"fun":false,"h":true}}"#),
            (Ask::React { what: Emote::Facepalm }, r#"{"react":{"what":"facepalm"}}"#),
            (Ask::Got { round: 7 }, r#"{"got":{"round":7}}"#),
        ] {
            assert_eq!(serde_json::to_string(&ask).unwrap(), text);
            assert_eq!(parse_ask(text.as_bytes()), Some(ask));
        }
        assert_eq!(parse_ask(b"{}"), Some(Ask::Look));
        assert_eq!(parse_ask(br#"{"peek":{}}"#), None);
        assert_eq!(parse_ask(b"nonsense"), None);
        for longest in [Ask::Pick { round: u64::MAX, beat: u32::MAX, play: Play::EvenMoney }, Ask::Bet { round: u64::MAX, amount: u32::MAX, fun: false, salt: u64::MAX, unit: Shells::PURSE, sides: [u32::MAX; 3], third: Some(SideKind::Suited), halves: true }] {
            assert!(serde_json::to_string(&longest).unwrap().len() <= MAX_ASK_BYTES);
        }
    }

    #[test]
    fn one_unknown_entry_does_not_lose_the_rest() {
        let hand = r#"{"cards":[9,29],"doubled":false,"done":true,"outcome":"win"}"#;
        let odd = hand.replace("\"win\"", "\"tie_break\"");
        let text = format!(
            r#"{{"word":"ok","rev":3,"phase":"picking","seats":[{{"key":"a","hands":[{hand}],"reaction":{{"what":"yawn","n":1}}}},{{"key":"b","hands":[{odd}]}},7,{{"key":"d","new":1}}],"walrus":[3,"x",60],"owed":[{{"round":1,"staked":5,"back":10}},{{}}],"new":true}}"#
        );
        let answer = parse_answer(text.as_bytes()).unwrap();
        let keys: Vec<&str> = answer.seats.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["a", "", "", "d", ""]);
        assert_eq!((answer.seats[0].hands.len(), answer.seats[0].reaction, answer.walrus, answer.owed.len()), (1, None, vec![Card(3)], 1));
        assert_eq!(parse_answer(br#"{"word":"closed","phase":"raffle"}"#).map(|a| (a.word, a.phase)), Some((Word::Unknown, Phase::Unknown)));
        assert_eq!(parse_answer(b"not found"), None);
    }

    #[test]
    fn a_seal_or_proof_it_cant_read_is_none_and_nothing_else_is_lost() {
        let seal = "ab".repeat(32);
        let read = |text: String| parse_answer(text.as_bytes()).unwrap();
        let old = read(r#"{"word":"ok","rev":3}"#.to_owned());
        assert_eq!((old.seal, old.proof), (None, None));
        let good = read(format!(r#"{{"rev":3,"seal":"{seal}","proof":{{"round":1,"seal":"{seal}","secret":"{seal}","seats":[],"plays":[]}}}}"#));
        assert_eq!(good.seal.map(|s| s.to_string()), Some(seal.clone()));
        assert!(good.proof.is_some());
        for bad in [r#""xyz""#, "7", "null", "{}", r#"[1]"#] {
            let answer = read(format!(r#"{{"rev":3,"seal":{bad},"proof":{bad}}}"#));
            assert_eq!((answer.rev, answer.seal, answer.proof), (3, None, None), "{bad}");
        }
        let long = format!(r#"{{"round":1,"seal":"{seal}","secret":"{}","seats":[],"plays":[]}}"#, "0".repeat(100_000));
        assert_eq!(read(format!(r#"{{"rev":3,"proof":{long}}}"#)).proof, None);
        let odd = format!(r#"{{"round":1,"seal":"{seal}","secret":"00","seats":[],"plays":[{{"beat":1,"seat":0,"play":"peek"}}]}}"#);
        assert_eq!(read(format!(r#"{{"rev":3,"proof":{odd}}}"#)).proof, None);
    }

    #[test]
    fn the_buttons_follow_the_rules() {
        // A pair of eights against a ten.
        let hand: Hand = serde_json::from_str(r#"{"cards":[7,20],"doubled":false,"done":false,"outcome":null}"#).unwrap();
        let chair = Chair { key: "a".into(), bet: 20, hands: vec![hand], ..Chair::default() };
        let mut answer = Answer { phase: Phase::Picking, me: Some(1), seats: vec![Chair::default(), chair], walrus: vec![Card(9)], ..Answer::default() };
        for fine in [Play::Hit, Play::Stand, Play::Double, Play::Split, Play::Surrender] {
            assert!(answer.can(fine, 20), "{fine:?}");
        }
        for bad in [Play::Deal(20), Play::Insure, Play::Decline, Play::EvenMoney] {
            assert!(!answer.can(bad, 20), "{bad:?}");
        }
        assert!(!answer.can(Play::Double, 19) && !answer.can(Play::Split, 19) && answer.can(Play::Hit, 0));
        // Play chips are always there.
        answer.seats[1].fun = true;
        assert!(answer.can(Play::Double, 0));
        answer.seats[1].asks = true;
        answer.phase = Phase::Asking;
        assert!(answer.can(Play::Insure, 0) && answer.can(Play::Decline, 0) && !answer.can(Play::Hit, 0));
        answer.seats[1].ready = true;
        assert!(!answer.can(Play::Decline, 0));
    }
}

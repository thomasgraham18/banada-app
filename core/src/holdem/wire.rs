//! The friends' table on the wire (`POST /holdem`, `GET /holdem?had=<rev>`),
//! shared by the site and the app, read as leniently as `table`'s: one entry
//! this version can't read never loses the rest.
//!
//! **Never in an answer:** a deck or seed; an undealt card; a folded card (but
//! the asker's own, in `mine`); a hole card before a showdown or an all-in
//! runout; anyone's `ticket`, `owed` or `marks` but the asker's; a buddy's
//! equity or style.

use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};

use super::{Card, Gesture, Kind, Mine, Move, TableView, SEATS};
use crate::hands::Word;

/// The longest `POST /holdem` body taken.
pub const MAX_ASK_BYTES: usize = 256;
/// A `GET /holdem` is held this long at most.
pub const HOLD_SECS: u64 = 20;
/// How long the app waits for that answer.
pub const ASK_TIMEOUT_SECS: u64 = HOLD_SECS + 20;
/// Held questions at once; more are answered at once.
pub const MAX_HELD: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Emote {
    Cheer,
    Gasp,
    Laugh,
    Facepalm,
    SlowClap,
    Sweat,
}

/// The `POST /holdem` body. Every one is safe to send twice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// Just looking (`{}` does too).
    #[default]
    Look,
    /// Buy into the game `game` (as last heard). `ticket`: the app's own
    /// random number for this sit, never 0.
    Sit {
        game: u64,
        ticket: u64,
        kind: Kind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seat: Option<usize>,
    },
    /// No longer away.
    Back,
    Leave,
    /// Keep me a seat in the next game.
    Queue { on: bool },
    Deal { game: u64 },
    /// `game`, `hand` and `step` as last heard.
    Move { game: u64, hand: u32, step: u32, play: Move },
    /// `cards`: bit 1 the first card, bit 2 the second (`Shown`).
    Show { game: u64, hand: u32, cards: u8 },
    React { what: Emote },
    /// That due is in the igloo.
    Got { ticket: u64 },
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
    #[default]
    Lobby,
    /// Somebody's turn.
    Acting,
    /// Between streets.
    Dealing,
    /// The winner of a hand everyone else folded may show.
    Choosing,
    /// The hand is over, to be looked at.
    Shown,
    /// From a newer site: draw nothing, settle nothing.
    Unknown,
}

impl<'de> Deserialize<'de> for Phase {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match serde_json::Value::deserialize(d)?.as_str() {
            Some("lobby") => Phase::Lobby,
            Some("acting") => Phase::Acting,
            Some("dealing") => Phase::Dealing,
            Some("choosing") => Phase::Choosing,
            Some("shown") => Phase::Shown,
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

/// One of the six seats. Empty: no `key`.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chair {
    /// `Friend::key`, or a regular's.
    pub key: String,
    /// The asker's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub you: bool,
    /// A friend playing, not a buddy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub real: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub away: bool,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub reaction: Option<Reaction>,
    /// A buddy's little movement; what it means is never said.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub tell: Option<Gesture>,
    /// Kept for somebody who queued.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reserved: bool,
}

/// Something done in a game that a feat is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    StoneFace,
    NorthernLights,
}

/// What one game owes the asker, until `Ask::Got`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Due {
    pub ticket: u64,
    pub game: u64,
    pub kind: Kind,
    /// Shells paid to sit (0 in a chips game).
    pub stake: u32,
    /// Shells that come back.
    pub pay: u32,
    pub place: u8,
    /// Entrants.
    pub of: u8,
    /// Real friends among them.
    pub real: u8,
    /// Real friends this one knocked out.
    #[serde(default)]
    pub knockouts: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub marks: Vec<Mark>,
    /// Seconds since 1970.
    #[serde(default)]
    pub at: u64,
}

/// One seat's end of the last game.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Placed {
    pub key: String,
    pub place: u8,
    pub real: bool,
    /// Shells the game paid it.
    pub pay: u32,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameEnd {
    pub game: u64,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub kind: Option<Kind>,
    /// The winner first.
    #[serde(deserialize_with = "known")]
    pub places: Vec<Placed>,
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
    /// The game being played, or the coming one.
    pub game: u64,
    /// What it is for, once somebody sat.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub kind: Option<Kind>,
    /// A late seat can still be taken.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub late: bool,
    /// Seat 0 first.
    #[serde(deserialize_with = "chairs")]
    pub chairs: Vec<Chair>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub table: Option<TableView>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub mine: Option<Mine>,
    /// The asker's own, while seated.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub ticket: Option<u64>,
    /// The game is over but not yet written down.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub settling: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub queued: bool,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub last: Option<GameEnd>,
    /// This month's wins: friend's key and games won.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub board: Vec<(String, u32)>,
    /// Who holds the Lucky Tusk.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe")]
    pub tusk: Option<String>,
    /// Mine only.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub owed: Vec<Due>,
}

/// Always `SEATS`: a chair this version can't read looks empty.
fn chairs<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Chair>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    let mut chairs: Vec<Chair> =
        all.into_iter().map(|v| serde_json::from_value(v).unwrap_or_default()).collect();
    chairs.resize_with(SEATS, Chair::default);
    Ok(chairs)
}

pub(super) fn cards<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Card>, D::Error> {
    let all: Vec<Card> = known(d)?;
    Ok(all.into_iter().filter(|c| c.0 < 52).collect())
}

/// A list without the entries this version can't read.
fn known<'de, T: DeserializeOwned, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

pub(super) fn maybe<'de, T: DeserializeOwned, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

/// The site's answer to either question.
pub fn parse_answer(bytes: &[u8]) -> Option<Answer> {
    serde_json::from_slice(bytes).ok()
}

//! `POST /room` and the held `GET /room?had=<rev>`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    gamenight::{NightAsk, NightState},
    gamenight_result::NightGame,
    hands::Word,
};

/// A post is small; a drawing goes in pieces.
pub const MAX_ASK_BYTES: usize = 8 * 1024;
/// Held `GET`s at once.
pub const MAX_HELD: usize = 12;
pub const HOLD_SECS: u64 = 25;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Ask {
    /// `invite`: the friends asked (empty: everyone). `options`: the game's own.
    Open {
        game: NightGame,
        #[serde(default)]
        invite: Vec<String>,
        #[serde(default)]
        options: Value,
    },
    Sit { room: u64 },
    Leave { room: u64 },
    /// `buddies`: how many to seat beside the friends.
    Start { room: u64, buddies: u8 },
    Play { room: u64, m: Value },
    Night { ask: NightAsk },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeatView {
    pub key: String,
    #[serde(default)]
    pub buddy: bool,
    #[serde(default)]
    pub away: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomView {
    pub id: u64,
    pub game: NightGame,
    pub seats: Vec<SeatView>,
    pub host: Option<String>,
    /// Who was asked; empty for everyone.
    #[serde(default)]
    pub invited: Vec<String>,
    /// Played over days.
    #[serde(default)]
    pub slow: bool,
    /// The asker's seat.
    pub your: Option<usize>,
    pub started: bool,
    pub over: bool,
    #[serde(default)]
    pub winners: Vec<usize>,
    /// Seats waited on.
    #[serde(default)]
    pub turn: Vec<usize>,
    /// Until the asker is moved for.
    pub left_ms: Option<u64>,
    /// The game's `View`, once it has begun: for the asker's seat, or for one
    /// looking on if the game may be watched.
    pub view: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub word: Word,
    pub rev: u64,
    /// Every room there is. A game this app doesn't know is left out.
    #[serde(default, deserialize_with = "known")]
    pub rooms: Vec<RoomView>,
    #[serde(default)]
    pub later: bool,
    #[serde(default)]
    pub night: NightState,
}

/// The rooms that can be read.
fn known<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<RoomView>, D::Error> {
    let all = Vec::<Value>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

pub fn parse_ask(bytes: &[u8]) -> Option<Ask> {
    (bytes.len() <= MAX_ASK_BYTES).then(|| serde_json::from_slice(bytes).ok()).flatten()
}

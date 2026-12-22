//! Game Night on the wire: what an app asks of the night and what it is shown.
//! It travels with the shared table (`rooms::Ask::Night`, `rooms::Answer`).
//! Friends are named by their public keys.

use serde::{Deserialize, Serialize};

use crate::gamenight_result::NightGame;

/// The doors stay open this long after the hour.
pub const DOORS_SECS: u64 = 15 * 60;
/// The vote closes this long after the hour, with two or more seated.
pub const VOTE_SECS: u64 = 5 * 60;
/// A night is over this long after the hour, whatever happened.
pub const NIGHT_SECS: u64 = 3 * 3600;
/// A night is called at least this far ahead, and at most `AHEAD_DAYS`.
pub const NOTICE_SECS: u64 = 10 * 60;
pub const AHEAD_DAYS: u64 = 14;
/// Igloo 21 on a night: ten rounds, up to three more on a tie, five played to win.
pub const ROUNDS: u32 = 10;
pub const TIE_ROUNDS: u32 = 3;
pub const ROUNDS_TO_WIN: u32 = 5;

/// What the Walrus pays: coming to a night, winning it.
pub const PAY_CAME: u32 = 10;
pub const PAY_WON: u32 = 25;
/// A counted friends' game at the shared table: playing, and winning on top;
/// the first `PAID_GAMES` a day.
pub const PAY_PLAYED: u32 = 5;
pub const PAY_GAME_WON: u32 = 10;
/// Nights one friend may call or move in a day.
pub const CALLS_A_DAY: u8 = 4;
pub const PAID_GAMES: u8 = 2;
/// More than this in one due is refused by the app.
pub const MOST_GAME_DUE: u32 = PAY_PLAYED + PAY_GAME_WON;
pub const MOST_NIGHT_DUE: u32 = PAY_CAME + PAY_WON;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rsvp {
    In,
    Maybe,
    Cant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum NightAsk {
    /// `at`: seconds since 1970.
    Call { at: u64 },
    Move { at: u64 },
    CallOff,
    Rsvp { answer: Rsvp },
    Vote { games: Vec<NightGame> },
    /// "Take your seat", once the doors are open.
    Seat,
    /// The app has paid these out and saved.
    Got { dues: Vec<u64> },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Planned,
    /// Taking seats and voting.
    Doors,
    /// The vote is closed; the game is on.
    Playing,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guest {
    pub key: String,
    #[serde(default)]
    pub rsvp: Option<Rsvp>,
    #[serde(default, deserialize_with = "games")]
    pub votes: Vec<NightGame>,
    #[serde(default)]
    pub seated: bool,
    /// Igloo 21: the score in half bets, and rounds played.
    #[serde(default)]
    pub score: i32,
    #[serde(default)]
    pub rounds: u32,
}

/// The night being planned or played.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightView {
    /// The hour it was called for, seconds since 1970.
    pub at: u64,
    pub caller: String,
    pub phase: Phase,
    #[serde(default)]
    pub guests: Vec<Guest>,
    /// Once the vote is closed (a word, so that a new game is left out).
    #[serde(default)]
    pub game: Option<String>,
    /// Igloo 21: rounds counted so far.
    #[serde(default)]
    pub round: u32,
}

impl NightView {
    pub fn guest(&self, key: &str) -> Option<&Guest> {
        self.guests.iter().find(|g| g.key == key)
    }

    pub fn chosen(&self) -> Option<NightGame> {
        serde_json::from_value(self.game.clone()?.into()).ok()
    }
}

/// Something to pay the asker, once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Due {
    pub id: u64,
    /// A game night's, rather than one game's.
    #[serde(default)]
    pub night: bool,
    #[serde(default)]
    pub won: bool,
    /// Shells.
    pub pay: u32,
}

/// What every answer says about Game Night.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NightState {
    pub night: Option<NightView>,
    /// Who wears the Night Crown.
    pub crown: Vec<String>,
    /// Game nights the asker has won.
    pub won: u32,
    pub dues: Vec<Due>,
    /// The asker's own key.
    pub you: String,
    /// The site's time, seconds since 1970.
    pub now: u64,
}

/// The votes this build knows.
fn games<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<NightGame>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

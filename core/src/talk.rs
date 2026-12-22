//! Trophies, the board and table talk on the wire: what the lineup adds
//! (`moments`, `away`, `Friend::holds`) and `POST /talk`. Friends are named by
//! their public keys, games by their ids ("chess"), so that a game or a word
//! this build doesn't know is just left out.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

use crate::{buddy::or_default, gamenight_result::NightGame};

/// Longest `/talk` body accepted.
pub const MAX_ASK_BYTES: usize = 1024;

/// A moving trophy's word is its game's id; these are the others.
pub const TUSK: &str = "tusk";
pub const NIGHT_CROWN: &str = "night_crown";
pub const EVERY_FRIEND: &str = "every_friend";
pub const EVERY_GAME: &str = "every_game";
pub const THREE_NIGHTS: &str = "three_nights";
/// Wins at one game that keep a trophy for good, best first.
pub const KEPT: [(u32, &str); 3] = [(50, "gold"), (10, "silver"), (1, "bronze")];

/// The moments the results book finds itself.
pub const STREAK: &str = "streak";
pub const DETHRONED: &str = "dethroned";
pub const FIRST_WIN: &str = "first_win";

/// A game's id on the wire ("fourinarow").
pub fn game_id(game: NightGame) -> String {
    serde_json::to_value(game).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

pub fn night_game(id: &str) -> Option<NightGame> {
    serde_json::from_value(Value::from(id)).ok()
}

/// How many friends a game takes before its trophy moves. `None`: it has no
/// trophy of its own (Hold'em has the Lucky Tusk).
pub fn trophy_players(game: NightGame) -> Option<usize> {
    match game {
        NightGame::Chess | NightGame::FourInARow | NightGame::Fleet => Some(2),
        NightGame::Board | NightGame::Dice | NightGame::Cards | NightGame::Draw => Some(3),
        NightGame::Igloo21 | NightGame::Holdem => None,
    }
}

/// The kept words `wins` at `game` have earned, best first.
pub fn kept_words(game: NightGame, wins: u32) -> impl Iterator<Item = String> {
    let id = game_id(game);
    KEPT.iter().filter(move |(least, _)| wins >= *least).map(move |(_, metal)| format!("{id}_{metal}"))
}

/// Does the buddy carry this one (it moves), or does it only sit on the shelf?
/// The Night Crown is worn on the head, not carried.
pub fn is_hand(word: &str) -> bool {
    word == TUSK || night_game(word).is_some_and(|g| trophy_players(g).is_some())
}

/// One line of table talk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub id: u64,
    pub game: String,
    pub word: String,
    /// The friend it happened to.
    pub about: String,
    /// The friend who did it, if anyone did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default)]
    pub n: u32,
    /// Seconds since 1970.
    pub at: u64,
}

/// A friend played the asker's buddy while the asker was out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Away {
    /// "away-12": apart from the gifts' ids.
    pub id: String,
    pub game: String,
    /// The friend who played.
    pub by: String,
    /// The friend won (`false`: the buddy did, or nobody).
    pub won: bool,
    pub at: u64,
}

fn entries<T: DeserializeOwned>(value: Option<&Value>) -> Vec<T> {
    let list = value.and_then(Value::as_array);
    list.into_iter().flatten().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect()
}

fn list<T: DeserializeOwned>(bytes: &[u8], name: &str) -> Vec<T> {
    let answer: Value = serde_json::from_slice(bytes).unwrap_or_default();
    entries(answer.get(name))
}

/// The table talk in a `/buddies` answer, oldest first.
pub fn parse_moments(bytes: &[u8]) -> Vec<Line> {
    list(bytes, "moments")
}

/// "While you were away" in a `/buddies` answer, oldest first.
pub fn parse_away(bytes: &[u8]) -> Vec<Away> {
    list(bytes, "away")
}

/// Told by the app of a friend who played someone's buddy alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayPost {
    pub game: String,
    /// Whose buddy it was, by public key.
    pub buddy_of: String,
    /// The sender won.
    pub won: bool,
}

/// `POST /talk`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum TalkAsk {
    /// One game's board, or all games together without `game`.
    Board {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        game: Option<String>,
    },
    Away(AwayPost),
}

pub fn parse_ask(body: &[u8]) -> Option<TalkAsk> {
    serde_json::from_slice(body).ok()
}

/// A friend's place on a board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub key: String,
    pub wins: u32,
}

fn rows<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Tally>, D::Error> {
    Ok(entries(Some(&Value::deserialize(d)?)))
}

/// One game's board, most wins first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameBoard {
    pub game: String,
    #[serde(default, deserialize_with = "rows")]
    pub month: Vec<Tally>,
    #[serde(default, deserialize_with = "rows")]
    pub all: Vec<Tally>,
    /// Who holds the game's moving trophy.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
}

/// The board over all games.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllBoard {
    /// Wins this month.
    #[serde(default, deserialize_with = "rows")]
    pub month: Vec<Tally>,
    /// Game nights won, ever.
    #[serde(default, deserialize_with = "rows")]
    pub nights: Vec<Tally>,
}

/// The answer to `POST /talk`: the board asked for, or whether the away news
/// was taken.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TalkAnswer {
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub board: Option<GameBoard>,
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub all: Option<AllBoard>,
    #[serde(deserialize_with = "or_default")]
    pub took: bool,
}

pub fn parse_answer(bytes: &[u8]) -> Option<TalkAnswer> {
    serde_json::from_slice(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trophy_words() {
        let kept = |wins| kept_words(NightGame::FourInARow, wins).collect::<Vec<_>>();
        assert!(kept(0).is_empty());
        assert_eq!(kept(1), ["fourinarow_bronze"]);
        assert_eq!(kept(9), ["fourinarow_bronze"]);
        assert_eq!(kept(10), ["fourinarow_silver", "fourinarow_bronze"]);
        assert_eq!(kept(50), ["fourinarow_gold", "fourinarow_silver", "fourinarow_bronze"]);
        assert!(is_hand("chess") && is_hand(TUSK));
        assert!(!is_hand("holdem") && !is_hand("chess_gold") && !is_hand(NIGHT_CROWN) && !is_hand(EVERY_GAME));
    }

    #[test]
    fn lists_are_read_entry_by_entry() {
        let answer = br#"{"moments":[{"id":1,"game":"chess","word":"quick_mate","about":"a","by":"b","n":7,"at":5},{"id":"x"}],"away":7}"#;
        assert_eq!(parse_moments(answer).len(), 1);
        assert!(parse_away(answer).is_empty());
        let board = parse_answer(br#"{"board":{"game":"chess","month":[{"key":"a","wins":1},5]}}"#).unwrap();
        assert_eq!(board.board.unwrap().month.len(), 1);
        let ask = TalkAsk::Away(AwayPost { game: "chess".into(), buddy_of: "k".into(), won: true });
        let text = serde_json::to_string(&ask).unwrap();
        assert_eq!(text, r#"{"do":"away","game":"chess","buddy_of":"k","won":true}"#);
        assert_eq!(parse_ask(text.as_bytes()), Some(ask));
        assert_eq!(parse_ask(br#"{"do":"board"}"#), Some(TalkAsk::Board { game: None }));
    }
}

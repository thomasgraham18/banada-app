//! The playtest link: what a guest's app and the site say to each other
//! (`POST /playtest/...`, `GET /playtest/setup?code=`). A guest is somebody
//! with the owner's link who is not a friend.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{buddy::NAME_CHARS, identity, naming, remote_help};

/// The link's code: ten letters and digits, without the look-alikes 0 O 1 I.
/// Only ever a code, never a path, an address or a command.
#[derive(Clone, PartialEq, Eq)]
pub struct Code(String);

pub const CODE_CHARS: usize = 10;
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

impl Code {
    /// Ten characters of the alphabet, in either case, and nothing else.
    pub fn parse(text: &str) -> Option<Code> {
        let fits = text.len() == CODE_CHARS && text.bytes().all(|b| ALPHABET.contains(&b.to_ascii_uppercase()));
        fits.then(|| Code(text.to_ascii_uppercase()))
    }

    /// `None`: the system has no randomness to give.
    pub fn random() -> Option<Code> {
        let mut bytes = [0u8; CODE_CHARS];
        getrandom::fill(&mut bytes).ok()?;
        // 256 is a whole number of 32s, so each character is as likely.
        Some(Code(bytes.iter().map(|b| ALPHABET[usize::from(*b) % ALPHABET.len()] as char).collect()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Compared without stopping at the first difference.
    pub fn same(&self, other: &Code) -> bool {
        self.0.len() == other.0.len() && self.0.bytes().zip(other.0.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
    }
}

/// A code is never printed by accident.
impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Code")
    }
}

pub const NAME_LEAST: usize = 2;
/// Guests there can be.
pub const GUESTS_MOST: usize = 100;
pub const NOTE_CHARS: usize = 600;
pub const NOTES_A_DAY: u32 = 20;
pub const CHECKS_A_MINUTE: usize = 4;
pub const PICTURE_BYTES: usize = 1024 * 1024;
pub const PICTURE_WIDE: u32 = 2560;
pub const PICTURE_HIGH: u32 = 1600;
pub const JOIN_BYTES: usize = 256;
pub const CHECK_BYTES: usize = 64;
pub const STATS_BYTES: usize = 8 * 1024;
/// The picture travels as base64, four letters for three bytes.
pub const NOTE_BYTES: usize = PICTURE_BYTES / 3 * 4 + 16 * 1024;

/// Is this a name a guest may go by? `Err`: one plain sentence.
pub fn name(text: &str) -> Result<String, &'static str> {
    let text = text.trim().replace('\u{2019}', "'");
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    if letters < NAME_LEAST || text.chars().count() > NAME_CHARS || naming::typed(&text) != text {
        return Err("A name is 2 to 14 letters.");
    }
    if naming::refused(&text) {
        return Err("Please pick another name.");
    }
    Ok(text)
}

/// A note as it is kept: no control characters but line breaks, and neither
/// the marks that turn writing around. `None`: nothing left, or too long.
pub fn note_text(text: &str) -> Option<String> {
    let clean: String = text
        .chars()
        .filter(|c| (!c.is_control() || *c == '\n') && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .collect();
    let clean = clean.trim();
    (!clean.is_empty() && clean.chars().count() <= NOTE_CHARS).then(|| clean.to_owned())
}

/// "Get help": requests a day for one guest, requests waiting in all, and how
/// long one lasts at most.
pub const HELPS_A_DAY: u32 = 5;
pub const HELPS_WAITING: usize = 10;
pub const HELP_LASTS_SECS: u64 = 60 * 60;
pub const HELP_BYTES: usize = 256;

/// The body of `POST /playtest/help`, a guest's "Get help". Nothing about the
/// PC goes with it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase", deny_unknown_fields)]
pub enum HelpAsk {
    /// How to reach this PC, for this session only, and their yes or no to
    /// mouse and keyboard.
    Ask { session: String, remote_id: String, password: String, mouse: bool, place: Place },
    /// The session is still open.
    Alive { session: String },
    /// Stopped or over: forget it.
    End { session: String },
}

impl HelpAsk {
    /// These come off the internet and end up on the owner's command line.
    pub fn is_valid(&self) -> bool {
        let (HelpAsk::Ask { session, .. } | HelpAsk::Alive { session } | HelpAsk::End { session }) = self;
        identity::is_valid_install_id(session)
            && match self {
                HelpAsk::Ask { remote_id, password, .. } => remote_help::is_remote_id(remote_id) && remote_help::is_password(password),
                _ => true,
            }
    }
}

/// Never shows the password.
impl std::fmt::Debug for HelpAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            HelpAsk::Ask { .. } => "Ask",
            HelpAsk::Alive { .. } => "Alive",
            HelpAsk::End { .. } => "End",
        })
    }
}

/// What a guest can play.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Igloo21,
    Holdem,
    Plinko,
}

impl Game {
    pub const ALL: [Game; 3] = [Game::Igloo21, Game::Holdem, Game::Plinko];

    pub fn words(self) -> &'static str {
        match self {
            Game::Igloo21 => "Igloo 21",
            Game::Holdem => "Hold'em",
            Game::Plinko => "Plinko",
        }
    }
}

/// Where somebody was: in the game room or at a game.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Room,
    Igloo21,
    Holdem,
    Plinko,
}

impl Place {
    pub fn words(self) -> &'static str {
        match self {
            Place::Room => "The game room",
            Place::Igloo21 => Game::Igloo21.words(),
            Place::Holdem => Game::Holdem.words(),
            Place::Plinko => Game::Plinko.words(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinAsk {
    pub code: String,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct JoinAnswer {
    /// Said once; the app keeps it.
    pub token: String,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct CheckAnswer {
    pub open: bool,
    /// As it is now: the owner may have changed it.
    pub name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteAsk {
    pub text: String,
    pub place: Place,
    /// A PNG or JPEG of Banada's own window, in base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

/// What happened last.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Happened {
    Looked,
    Won,
    Lost,
    Pushed,
    Broke,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Last {
    pub at: Place,
    pub what: Happened,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Played {
    pub seconds: u64,
    pub rounds: u64,
    /// Hands won; for Plinko, drops that paid more than the bet.
    pub won: u64,
}

/// The body of `POST /playtest/stats`: totals since the guest began.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Stats {
    /// Times Banada was opened.
    pub opened: u64,
    /// Times the shells ran out.
    pub broke: u64,
    pub usual_bet: u64,
    pub biggest_win: u64,
    pub doubled: u64,
    pub split: u64,
    pub games: BTreeMap<Game, Played>,
    pub last: Option<Last>,
}

const MOST_COUNT: u64 = 1_000_000;
const MOST_SHELLS: u64 = 1_000_000_000;
const MOST_SECONDS: u64 = 100 * 24 * 60 * 60;

impl Stats {
    /// Cut down to what is possible.
    pub fn clamped(mut self) -> Stats {
        for n in [&mut self.opened, &mut self.broke, &mut self.doubled, &mut self.split] {
            *n = (*n).min(MOST_COUNT);
        }
        for n in [&mut self.usual_bet, &mut self.biggest_win] {
            *n = (*n).min(MOST_SHELLS);
        }
        for played in self.games.values_mut() {
            played.seconds = played.seconds.min(MOST_SECONDS);
            played.rounds = played.rounds.min(MOST_COUNT);
            played.won = played.won.min(played.rounds);
        }
        self
    }

    /// A later post replaces this one, but what counts up never goes down.
    pub fn replaced_by(&self, mut later: Stats) -> Stats {
        later.opened = later.opened.max(self.opened);
        later.broke = later.broke.max(self.broke);
        later.biggest_win = later.biggest_win.max(self.biggest_win);
        later.doubled = later.doubled.max(self.doubled);
        later.split = later.split.max(self.split);
        for (game, had) in &self.games {
            let now = later.games.entry(*game).or_default();
            now.seconds = now.seconds.max(had.seconds);
            now.rounds = now.rounds.max(had.rounds);
            now.won = now.won.max(had.won);
        }
        later.last = later.last.or(self.last);
        later
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_ten_of_the_alphabet_and_nothing_else() {
        let code = Code::random().unwrap();
        assert_eq!(code.as_str().len(), CODE_CHARS);
        assert!(Code::parse(&code.as_str().to_lowercase()).unwrap().same(&code));
        for bad in ["", "ABCDEFGHJ", "ABCDEFGHJKL", "ABCDEFGHJ0", "ABCDEFGHJO", "ABCDEFGHJ1", "ABCDEFGHJI", "ABCDE-GHJK", " ABCDEFGHJ", "ABCDEFGHJ/", "ABCDEFGHé"] {
            assert!(Code::parse(bad).is_none(), "{bad:?}");
        }
        assert!(!Code::parse("abcdefghjk").unwrap().same(&Code::parse("abcdefghjm").unwrap()));
    }

    #[test]
    fn names_are_checked_like_a_buddys() {
        assert_eq!(name(" Dex ").unwrap(), "Dex");
        assert_eq!(name("Zoë O\u{2019}Fig").unwrap(), "Zoë O'Fig");
        for bad in ["", "A", "--", "A.", "Dex7", "Marshmallow Man Junior", "Two  spaces", "Idiot", "x\u{202e}y"] {
            assert!(name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_note_is_plain_text_of_a_bounded_length() {
        assert_eq!(note_text(" Hi\u{0}\r\nthere\u{202e} ").unwrap(), "Hi\nthere");
        assert!(note_text("\u{1}\u{2}  ").is_none());
        assert!(note_text(&"a".repeat(NOTE_CHARS)).is_some());
        assert!(note_text(&"a".repeat(NOTE_CHARS + 1)).is_none());
    }

    #[test]
    fn stats_take_only_their_own_fields() {
        for bad in [r#"{"more":1}"#, r#"{"games":{"chess":{}}}"#, r#"{"games":{"plinko":{"x":1}}}"#, r#"{"opened":-1}"#, r#"{"last":{"at":"room","what":"said hi"}}"#] {
            assert!(serde_json::from_str::<Stats>(bad).is_err(), "{bad}");
        }
    }
}

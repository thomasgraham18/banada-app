//! A restart asked for from outside: the site server writes [`ASK`] into the
//! server folder, and whoever runs the server answers in [`ANSWER`]. An ask
//! is only ever an id and a time, and an answer only an id and a few fixed
//! words: nothing in either file is run as a command.

use std::{
    fs::{self, File},
    io::Read,
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::{mcprocess::write_replacing, Error, Result};

/// The ask, written by another program.
pub const ASK: &str = "banada-ask.json";
/// What became of it.
pub const ANSWER: &str = "banada-answer.json";

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 1024;
/// An ask older than this is nobody's any more.
const MAX_AGE: u64 = 120;
/// Clocks may differ by this much.
const MAX_AHEAD: u64 = 10;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub version: u32,
    pub id: String,
    /// Unix seconds.
    pub at: u64,
}

/// How far a restart got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    Restarting,
    Up,
    Refused,
}

/// Why it was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Off,
    Stopped,
    Busy,
    TooOften,
    NoServer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub version: u32,
    pub id: String,
    pub state: Progress,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
}

/// 16 to 64 hex digits.
pub fn valid_id(id: &str) -> bool {
    (16..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Asked at `at`, is it still wanted at `now`?
pub fn fresh(at: u64, now: u64) -> bool {
    at.saturating_add(MAX_AGE) >= now && at <= now.saturating_add(MAX_AHEAD)
}

/// A small file of ours; anything bigger, odd or missing is nothing.
fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    // A regular file only: opening something like a pipe would hang.
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path).ok()?.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn write(path: &Path, value: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec(value).map_err(|e| Error::io(path, std::io::Error::other(e)))?;
    write_replacing(path, &bytes)
}

/// The ask in a server folder, if it makes sense (however old it is).
pub fn read_ask(folder: &Path) -> Option<Ask> {
    read::<Ask>(&folder.join(ASK)).filter(|a| a.version == VERSION && valid_id(&a.id))
}

pub fn write_ask(folder: &Path, id: &str, at: u64) -> Result<()> {
    write(&folder.join(ASK), &Ask { version: VERSION, id: id.to_owned(), at })
}

/// Take the ask out of the folder. The file goes whatever it holds; it is
/// only returned if it is good, still wanted, and really gone.
pub fn take_ask(folder: &Path, now: u64) -> Option<Ask> {
    let ask = read_ask(folder);
    fs::remove_file(folder.join(ASK)).ok()?;
    ask.filter(|a| fresh(a.at, now))
}

pub fn read_answer(folder: &Path) -> Option<Answer> {
    read::<Answer>(&folder.join(ANSWER)).filter(|a| a.version == VERSION && valid_id(&a.id))
}

pub fn write_answer(folder: &Path, id: &str, state: Progress, why: Option<Why>) -> Result<()> {
    write(&folder.join(ANSWER), &Answer { version: VERSION, id: id.to_owned(), state, why })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef";

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mccp-helper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ids_and_times_are_checked() {
        assert!(valid_id(ID) && valid_id(&"A".repeat(64)));
        for bad in ["", "0123456789abcde", &"a".repeat(65), "0123456789abcdeg", "../../0123456789abcdef"] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert!(fresh(1000, 1000) && fresh(1000, 1120) && fresh(1010, 1000));
        assert!(!fresh(1000, 1121) && !fresh(1011, 1000));
    }

    #[test]
    fn an_ask_is_taken_once_and_junk_is_thrown_away() {
        let dir = folder("ask");
        assert_eq!(take_ask(&dir, 1000), None);
        write_ask(&dir, ID, 1000).unwrap();
        assert_eq!(take_ask(&dir, 1000), Some(Ask { version: 1, id: ID.into(), at: 1000 }));
        assert_eq!(take_ask(&dir, 1000), None, "gone");
        let long = format!(r#"{{"version":1,"id":"{ID}","at":1000,"x":"{}"}}"#, "x".repeat(1024));
        for junk in [
            "stop",
            &long,
            r#"{"version":2,"id":"0123456789abcdef","at":1000}"#,
            r#"{"version":1,"id":"say hello","at":1000}"#,
            r#"{"version":1,"id":"0123456789abcdef","at":1}"#,
        ] {
            fs::write(dir.join(ASK), junk).unwrap();
            assert_eq!(take_ask(&dir, 1000), None, "{junk}");
            assert!(!dir.join(ASK).exists(), "{junk}");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn answers_hold_only_the_known_words() {
        let dir = folder("answer");
        write_answer(&dir, ID, Progress::Refused, Some(Why::TooOften)).unwrap();
        let text = fs::read_to_string(dir.join(ANSWER)).unwrap();
        assert_eq!(text, format!(r#"{{"version":1,"id":"{ID}","state":"refused","why":"too_often"}}"#));
        assert_eq!(read_answer(&dir).unwrap().why, Some(Why::TooOften));
        write_answer(&dir, ID, Progress::Up, None).unwrap();
        assert_eq!(read_answer(&dir).unwrap().state, Progress::Up);
        fs::write(dir.join(ANSWER), format!(r#"{{"version":1,"id":"{ID}","state":"refused","why":"because"}}"#)).unwrap();
        assert_eq!(read_answer(&dir), None);
        let _ = fs::remove_dir_all(dir);
    }
}

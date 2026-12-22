//! What friends' apps send back: install outcomes and "Send to Thomas"
//! reports. The site server accepts exactly two small `POST`s for this
//! (`/event` and `/report`, see `server`), and only when it was given an
//! inbox folder (the usage folder, beside `site\`, never served).
//!
//! * An outcome becomes one line in `outcomes-YYYY-MM.jsonl`, in the same
//!   shape as the usage log (`usage::Event` with `kind: outcome`), so the
//!   Usage page reads it with everything else.
//! * A report becomes one line in `reports\reports-YYYY-MM.jsonl`.
//!
//! The server is on the internet, so nothing here is trusted: bodies are
//! size-capped, every field is checked and cleaned, and files stop growing
//! past a limit. Nothing a friend sends is ever run or served.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

use banada_core::{manifest::is_safe_id, pc::PcInfo};
use serde::{Deserialize, Serialize};

use crate::{
    server::ClientInfo,
    usage::{self, Event, Kind},
};

/// Longest `/event` body accepted.
pub const MAX_EVENT_BYTES: usize = 4 * 1024;
/// Longest `/report` body accepted (the diagnostics text is a few KB).
pub const MAX_REPORT_BYTES: usize = 32 * 1024;
/// A monthly file stops taking lines past this size.
const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
/// Longest error text kept with an outcome, and longest note with a report.
const MAX_ERROR_CHARS: usize = 300;
const MAX_NOTE_CHARS: usize = 500;
const MAX_TEXT_CHARS: usize = 24 * 1024;

/// Which of the two posts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Post {
    Event,
    Report,
    /// "Request help": handled by `help`.
    Help,
    /// The friends' lineup: handled by `buddies`.
    Buddies,
    /// A buddy sent to visit a friend: handled by `buddies`.
    Visit,
    /// Igloo 21's hands of the day, the same way.
    Hands,
    /// Igloo 21's friends' table: handled by `table`.
    Table,
    /// `POST /holdem`: Igloo Hold'em's friends' table.
    Holdem,
    /// `POST /room`: the shared table of the other games.
    Room,
    /// `POST /talk`: the board and away news, handled by `talk`.
    Talk,
    /// The activity log: handled by `diag`.
    Diag,
}

impl Post {
    pub fn max_bytes(self) -> usize {
        match self {
            Post::Event => MAX_EVENT_BYTES,
            Post::Report => MAX_REPORT_BYTES,
            Post::Help => crate::help::MAX_BYTES,
            Post::Buddies => crate::buddies::MAX_BYTES,
            Post::Visit => banada_core::visit::MAX_ASK_BYTES,
            Post::Hands => banada_core::hands::MAX_ASK_BYTES,
            Post::Table => banada_core::table::MAX_ASK_BYTES,
            Post::Holdem => banada_core::holdem::MAX_ASK_BYTES,
            Post::Room => banada_core::rooms::MAX_ASK_BYTES,
            Post::Talk => banada_core::talk::MAX_ASK_BYTES,
            Post::Diag => crate::diag::MAX_BYTES,
        }
    }
}

/// What an app did with a pack, and how it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    /// "install", "update", "repair", "remove", "download" or "help".
    pub action: String,
    /// The pack's version (after an install or update).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pack_version: String,
    pub ok: bool,
    /// What went wrong, in the app's plain words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// With a failure: the friend's PC (apps after 0.12.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pc: Option<Box<PcInfo>>,
}

/// The `/event` body as the app sends it.
#[derive(Debug, Deserialize)]
struct EventBody {
    action: String,
    pack: String,
    #[serde(default)]
    version: String,
    ok: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    pc: Option<PcInfo>,
}

/// The `/report` body as the app sends it.
#[derive(Debug, Deserialize)]
struct ReportBody {
    text: String,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    pc: Option<PcInfo>,
}

/// One stored report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Seconds since 1970 (UTC).
    pub t: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The friend's own words, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The app's diagnostics (already redacted by the app).
    pub text: String,
    /// The friend's PC (apps after 0.12.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pc: Option<PcInfo>,
}

/// Why a post was refused (the HTTP status to answer with).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Not the expected shape (400).
    Bad,
    /// A post without an install id (403): only identified apps count, and
    /// a report the owner can't tie to an install is just noise.
    NoId,
    /// The owner ended that help session (410).
    Gone,
    /// The site doesn't know that help session, any more or yet (409).
    Unknown,
    /// The inbox is full or couldn't be written (503).
    Full,
}

impl Refused {
    pub fn status(self) -> u16 {
        match self {
            Refused::Bad => 400,
            Refused::NoId => 403,
            Refused::Gone => 410,
            Refused::Unknown => 409,
            Refused::Full => 503,
        }
    }
}

/// "help" is a Request help that did or didn't get through.
const ACTIONS: [&str; 6] = ["install", "update", "repair", "remove", "download", "help"];

/// Check and store one post. `client` is who sent it (from the headers).
pub fn accept(dir: &Path, post: Post, client: Option<&ClientInfo>, body: &[u8], now: u64) -> Result<(), Refused> {
    if body.len() > post.max_bytes() {
        return Err(Refused::Bad);
    }
    match post {
        Post::Event => {
            let client = client.ok_or(Refused::NoId)?;
            let b: EventBody = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
            if !ACTIONS.contains(&b.action.as_str()) || !is_safe_id(&b.pack) || !is_version_text(&b.version) {
                return Err(Refused::Bad);
            }
            let event = Event {
                t: now,
                id: Some(client.id.clone()),
                version: client.version.clone(),
                kind: Kind::Outcome,
                what: b.pack,
                bytes: 0,
                outcome: Some(Outcome {
                    action: b.action,
                    pack_version: b.version,
                    ok: b.ok,
                    error: if b.ok { None } else { clean(b.error.as_deref().unwrap_or(""), MAX_ERROR_CHARS, false) },
                    pc: b.pc.filter(|_| !b.ok).map(|pc| Box::new(pc.cleaned())),
                }),
                // The app's other requests carry the address; no need here.
                ip: None,
                country: None,
            };
            append(&monthly(dir, "outcomes", now), &event)
        }
        Post::Report => {
            let client = client.ok_or(Refused::NoId)?;
            let b: ReportBody = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
            let text = clean(&b.text, MAX_TEXT_CHARS, true).ok_or(Refused::Bad)?;
            let report = Report {
                t: now,
                id: Some(client.id.clone()),
                version: client.version.clone(),
                note: clean(b.note.as_deref().unwrap_or(""), MAX_NOTE_CHARS, true),
                text,
                pc: b.pc.map(PcInfo::cleaned),
            };
            append(&monthly(&dir.join("reports"), "reports", now), &report)
        }
        Post::Help => crate::help::accept(dir, client, body, now),
        // The server answers these itself, with the lineup.
        Post::Buddies | Post::Visit | Post::Hands | Post::Table | Post::Holdem | Post::Room | Post::Talk | Post::Diag => Err(Refused::Bad),
    }
}

/// A pack version as the admin tool writes them: short, digits, letters,
/// dots and dashes (or empty, for a removal).
fn is_version_text(v: &str) -> bool {
    v.len() <= 32 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// Trimmed, capped, control characters removed (line breaks kept when
/// `lines`); `None` if nothing is left.
fn clean(text: &str, limit: usize, lines: bool) -> Option<String> {
    let text: String = text
        .chars()
        .filter(|c| (lines && (*c == '\n' || *c == '\t')) || !c.is_control())
        .take(limit)
        .collect();
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn monthly(dir: &Path, stem: &str, now: u64) -> PathBuf {
    let (year, month, _) = usage::civil_date(now);
    dir.join(format!("{stem}-{year:04}-{month:02}.jsonl"))
}

fn append<T: Serialize>(path: &Path, value: &T) -> Result<(), Refused> {
    if fs::metadata(path).is_ok_and(|m| m.len() > MAX_FILE_BYTES) {
        return Err(Refused::Full);
    }
    let mut line = serde_json::to_string(value).map_err(|_| Refused::Full)?;
    line.push('\n');
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| Refused::Full)?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(line.as_bytes()))
        .map_err(|_| Refused::Full)
}

/// Every stored report, newest first. Unreadable lines are skipped.
pub fn reports(dir: &Path) -> Vec<Report> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir.join("reports"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    files.sort();
    let mut all: Vec<Report> = files
        .iter()
        .filter_map(|f| fs::read_to_string(f).ok())
        .flat_map(|text| text.lines().filter_map(|l| serde_json::from_str::<Report>(l).ok()).collect::<Vec<_>>())
        .collect();
    all.sort_by_key(|r| std::cmp::Reverse(r.t));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn who() -> ClientInfo {
        ClientInfo { id: A.into(), version: Some("0.7.0".into()), usage: true }
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-inbox-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn outcomes_land_in_the_usage_summary() {
        let dir = tmp("outcomes");
        let ok = br#"{"action":"install","pack":"smp","version":"1.0.3","ok":true}"#;
        accept(&dir, Post::Event, Some(&who()), ok, 1_766_210_160).unwrap();
        let bad = br#"{"action":"update","pack":"smp","version":"1.0.4","ok":false,"error":"Disk\u0007 full"}"#;
        accept(&dir, Post::Event, Some(&who()), bad, 1_766_210_200).unwrap();
        let friends = usage::summarize(&dir);
        let f = friends.iter().find(|f| f.id.as_deref() == Some(A)).unwrap();
        assert_eq!(f.outcomes.len(), 2);
        let last = &f.outcomes[0];
        assert_eq!((last.1.as_str(), last.2.action.as_str(), last.2.ok), ("smp", "update", false));
        assert_eq!(last.2.error.as_deref(), Some("Disk full"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_posts_are_refused() {
        let dir = tmp("refused");
        let ok = br#"{"action":"install","pack":"smp","version":"1.0.3","ok":true}"#;
        assert_eq!(accept(&dir, Post::Event, None, ok, 1), Err(Refused::NoId));
        let cases: [&[u8]; 5] = [
            b"not json",
            br#"{"action":"format-disk","pack":"smp","ok":true}"#,
            br#"{"action":"install","pack":"../x","ok":true}"#,
            br#"{"action":"install","pack":"smp","version":"1 2","ok":true}"#,
            br#"{"action":"install"}"#,
        ];
        for body in cases {
            assert_eq!(accept(&dir, Post::Event, Some(&who()), body, 1), Err(Refused::Bad), "{}", String::from_utf8_lossy(body));
        }
        let big = vec![b' '; MAX_EVENT_BYTES + 1];
        assert_eq!(accept(&dir, Post::Event, Some(&who()), &big, 1), Err(Refused::Bad));
        assert_eq!(accept(&dir, Post::Report, Some(&who()), br#"{"text":"   "}"#, 1), Err(Refused::Bad));
        assert_eq!(accept(&dir, Post::Report, None, br#"{"text":"hi"}"#, 1), Err(Refused::NoId));
        assert!(!dir.exists());
    }

    #[test]
    fn reports_are_kept_newest_first() {
        let dir = tmp("reports");
        accept(&dir, Post::Report, Some(&who()), br#"{"text":"Banada 0.7.0\nWindows 11","note":"won't start"}"#, 10).unwrap();
        accept(&dir, Post::Report, Some(&who()), br#"{"text":"second"}"#, 20).unwrap();
        let all = reports(&dir);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].text.as_str(), all[0].id.as_deref()), ("second", Some(A)));
        assert_eq!(all[1].note.as_deref(), Some("won't start"));
        assert!(all[1].text.contains('\n'));
        // Reports are not usage lines.
        assert!(usage::summarize(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}

//! "Request help": what the friend's app, the site and Banada Admin share.
//!
//! Banada doesn't do remote control itself. It downloads the **unmodified**
//! RustDesk program and runs it as a separate program (RustDesk is AGPL-3.0:
//! none of its code may be linked or copied into Banada, which is closed). Its
//! licence and a link to the exact source are saved next to it.
//!
//! The version is pinned here with its size and SHA-256, so a friend only
//! ever runs the file this build was tested with. Moving to a newer RustDesk
//! means changing `VERSION`, `SIZE` and `SHA256`, then checking that
//! `client/src/services/help/rustdesk.rs` still reads its settings and log.

use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    identity,
    manifest::Sha256,
    pc::PcInfo,
    prism_setup::{self, SetupAsset},
};

pub const VERSION: &str = "1.5.5";
const FILE: &str = "rustdesk-1.5.5-x86_64.exe";
const URL: &str = "https://github.com/rustdesk/rustdesk/releases/download/1.5.5/rustdesk-1.5.5-x86_64.exe";
pub const SIZE: u64 = 26_389_016;
const SHA256: &str = "24102101febd3cecd44a31b015c36221bb21bd5369a580435252b43353888cd9";
/// The source of exactly this version (AGPL-3.0 asks for it).
pub const SOURCE_URL: &str = "https://github.com/rustdesk/rustdesk/tree/1.5.5";
const LICENCE: &str = include_str!("../../assets/rustdesk/LICENCE.txt");

/// A RustDesk server of the owner's own (hbbs/hbbr): its address and public key.
pub struct Relay {
    pub host: &'static str,
    pub key: &'static str,
}

/// Which servers connect the two PCs. `None`: RustDesk's free public ones.
/// This is the only place to change to move to the owner's own.
pub const RELAY: Option<Relay> = None;

/// The network settings for the friend's RustDesk (empty = the public servers).
pub fn network_options() -> [(&'static str, &'static str); 4] {
    let (host, key) = RELAY.map_or(("", ""), |r| (r.host, r.key));
    [("custom-rendezvous-server", host), ("relay-server", ""), ("api-server", ""), ("key", key)]
}

/// What the owner's RustDesk connects to. The public servers only let in an
/// owner who is logged in (free, in RustDesk's Settings > Account), and
/// RustDesk doesn't send the login when a server is named, not even
/// `@public`: so the id alone, which goes to the server that RustDesk is set
/// to. The owner's own server is always named.
pub fn connect_target(remote_id: &str) -> String {
    match RELAY {
        None => remote_id.to_owned(),
        Some(r) => format!("{remote_id}@{}?key={}", r.host, r.key),
    }
}

/// How often the friend's app says "still here", and how long after the last
/// one a request is dropped (the app or its PC is gone).
pub const ALIVE_EVERY_SECS: u64 = 15;
pub const EXPIRES_AFTER_SECS: u64 = 130;

/// The body of `POST /help`.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum HelpPost {
    /// "Please help": how to reach this PC, for this session only.
    /// `pc` helps the owner see the likely trouble before connecting.
    Ask {
        session: String,
        remote_id: String,
        password: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pc: Option<Box<PcInfo>>,
    },
    /// The session is still open.
    Alive { session: String },
    /// Stopped or over: forget it.
    End { session: String },
}

impl HelpPost {
    /// Every field has the expected shape. They come off the internet and
    /// end up on the owner's command line, so nothing else may get through.
    pub fn is_valid(&self) -> bool {
        match self {
            HelpPost::Ask { session, remote_id, password, pc: _ } => is_session(session) && is_remote_id(remote_id) && is_password(password),
            HelpPost::Alive { session } | HelpPost::End { session } => is_session(session),
        }
    }
}

/// Never shows the password, so it can't end up in a log by accident.
impl std::fmt::Debug for HelpPost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            HelpPost::Ask { .. } => "Ask",
            HelpPost::Alive { .. } => "Alive",
            HelpPost::End { .. } => "End",
        })
    }
}

fn is_session(text: &str) -> bool {
    identity::is_valid_install_id(text)
}

/// A RustDesk ID: digits only.
pub fn is_remote_id(text: &str) -> bool {
    (6..=16).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_password(text: &str) -> bool {
    text.len() == PASSWORD_LEN && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

const PASSWORD_LEN: usize = 20;

/// A random label for one help session.
pub fn new_session() -> String {
    identity::new_install_id()
}

/// A fresh password for one help session. Fails rather than guess one if
/// Windows can't give random bytes: it opens the friend's PC.
pub fn new_password() -> Result<String> {
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut bytes = [0u8; PASSWORD_LEN];
    getrandom::fill(&mut bytes).map_err(|e| Error::io(Path::new("random"), std::io::Error::other(e.to_string())))?;
    // 32 letters, so the remainder is even: 100 random bits.
    Ok(bytes.iter().map(|b| char::from(LETTERS[usize::from(b % 32)])).collect())
}

/// Is the program in `dir` already, so that `ensure` won't have to fetch it?
/// (`ensure` still checks its hash.)
pub fn downloaded(dir: &Path) -> bool {
    std::fs::metadata(dir.join(FILE)).is_ok_and(|m| m.len() == SIZE)
}

/// RustDesk's program in `dir`, downloaded the first time. The file is
/// checked against the pinned SHA-256 every time, before anything runs it.
pub fn ensure(dir: &Path, cancel: &AtomicBool, on_bytes: &mut dyn FnMut(u64)) -> Result<PathBuf> {
    let sha256 = Sha256::from_hex(SHA256).map_err(Error::InvalidManifest)?;
    let exe = dir.join(FILE);
    let ready = std::fs::read(&exe).is_ok_and(|bytes| Sha256::of_bytes(&bytes) == sha256);
    if !ready {
        let asset = SetupAsset { name: FILE.into(), version: VERSION.into(), url: URL.into(), size: SIZE, sha256 };
        prism_setup::download(&asset, dir, cancel, on_bytes)?;
    }
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|e| Error::io(&path, e))
    };
    write("RustDesk LICENCE.txt", LICENCE)?;
    write(
        "RustDesk source.txt",
        &format!(
            "{FILE} is RustDesk {VERSION}, unmodified, made by Purslane and the RustDesk contributors.\r\n\
             It is a separate program under the GNU AGPL v3 (see RustDesk LICENCE.txt).\r\n\
             Its source code: {SOURCE_URL}\r\n"
        ),
    )?;
    Ok(exe)
}

/// Longest note the owner can put on a past session, in characters.
pub const NOTE_CHARS: usize = 300;
/// The most past sessions the site hands a friend (`POST /help/history`).
pub const HISTORY_SHOWN: usize = 50;
/// Later than any real time (the year 2100), so a damaged one can't overflow a date.
const LAST_TIME: u64 = 4_102_444_800;

/// One finished help session, as it is kept and shown. It has no field for
/// the password or the way to reach the PC, so neither can end up here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpSession {
    /// The session's random label.
    pub id: String,
    /// Seconds since 1970 (UTC), like the two below.
    pub asked: u64,
    /// When the owner pressed Connect. `None`: he never did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected: Option<u64>,
    pub ended: u64,
    /// The owner's first name.
    pub helper: String,
    /// What the owner wrote about it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl HelpSession {
    /// Made fit to show, for anything read from disk or the site. `None` if
    /// it isn't a session at all.
    pub fn cleaned(mut self) -> Option<HelpSession> {
        if !is_session(&self.id) || self.ended > LAST_TIME {
            return None;
        }
        self.asked = self.asked.min(self.ended);
        self.connected = self.connected.map(|t| t.clamp(self.asked, self.ended));
        self.helper = identity::clean_name(&self.helper).unwrap_or_else(|| "the owner".into());
        self.note = clean_note(&self.note);
        Some(self)
    }

    /// Seconds from Connect to the end; 0 if nobody connected.
    pub fn seconds(&self) -> u64 {
        self.connected.map_or(0, |t| self.ended.saturating_sub(t))
    }

    /// "didn't connect", "under a minute", "25 minutes", "1 hour 5 minutes".
    pub fn length_words(&self) -> String {
        if self.connected.is_none() {
            return "didn't connect".into();
        }
        let many = |n: u64, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let minutes = self.seconds() / 60;
        match (minutes / 60, minutes % 60) {
            (0, 0) => "under a minute".into(),
            (0, m) => many(m, "minute"),
            (h, 0) => many(h, "hour"),
            (h, m) => format!("{} {}", many(h, "hour"), many(m, "minute")),
        }
    }
}

/// A note as it is kept: one line, trimmed, at most `NOTE_CHARS` characters.
pub fn clean_note(note: &str) -> String {
    let line: String = note.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control()).collect();
    line.trim().chars().take(NOTE_CHARS).collect::<String>().trim_end().to_owned()
}

/// The answer to `POST /help/history`: the friend's own sessions, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpHistory {
    pub sessions: Vec<HelpSession>,
}

/// Read that answer. It isn't signed: only ever shown. Entries that make no
/// sense are left out; `None` if it isn't a history at all.
pub fn parse_history(bytes: &[u8]) -> Option<Vec<HelpSession>> {
    #[derive(Deserialize)]
    struct Answer {
        sessions: Vec<serde_json::Value>,
    }
    let answer: Answer = serde_json::from_slice(bytes).ok()?;
    let mut all: Vec<HelpSession> = answer
        .sessions
        .into_iter()
        .filter_map(|v| serde_json::from_value::<HelpSession>(v).ok()?.cleaned())
        .collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.ended));
    all.truncate(HISTORY_SHOWN);
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_version_is_consistent() {
        assert!(FILE.contains(VERSION) && URL.ends_with(FILE) && URL.contains(&format!("/{VERSION}/")));
        assert!(SOURCE_URL.ends_with(VERSION));
        assert!(Sha256::from_hex(SHA256).is_ok());
        assert!(LICENCE.contains("GNU AFFERO GENERAL PUBLIC LICENSE"));
    }

    #[test]
    fn passwords_are_fresh_and_valid() {
        let (a, b) = (new_password().unwrap(), new_password().unwrap());
        assert!(is_password(&a) && is_password(&b));
        assert_ne!(a, b);
    }

    #[test]
    fn only_plain_fields_get_through() {
        let ask = |session: &str, id: &str, pw: &str| {
            HelpPost::Ask { session: session.into(), remote_id: id.into(), password: pw.into(), pc: None }.is_valid()
        };
        let (s, pw) = (new_session(), new_password().unwrap());
        assert!(ask(&s, "123456789", &pw));
        assert!(!ask("x", "123456789", &pw));
        for id in ["", "12345", "123456789 --x", "12345678@evil", "１２３４５６７"] {
            assert!(!ask(&s, id, &pw), "{id}");
        }
        for pw in ["", "short", "\"aaaaaaaaaaaaaaaaaaa", "aaaaaaaaaaaaaaaaaaaa&"] {
            assert!(!ask(&s, "123456789", pw), "{pw}");
        }
    }

    #[test]
    fn the_password_never_shows_in_debug_text() {
        let password = new_password().unwrap();
        let post = HelpPost::Ask { session: new_session(), remote_id: "123456789".into(), password: password.clone(), pc: None };
        assert!(!format!("{post:?}").contains(&password));
        let json = serde_json::to_string(&post).unwrap();
        assert!(json.contains(r#""do":"ask""#) && json.contains(&password));
    }

    #[test]
    fn connects_through_the_public_servers_for_now() {
        assert_eq!(connect_target("123456789"), "123456789");
        assert!(network_options().iter().all(|(_, v)| v.is_empty()));
    }

    fn past(connected: Option<u64>, ended: u64) -> HelpSession {
        HelpSession { id: new_session(), asked: 100, connected, ended, helper: "Thomas".into(), note: String::new() }
    }

    #[test]
    fn a_session_says_how_long_it_took() {
        assert_eq!((past(None, 900).seconds(), past(None, 900).length_words().as_str()), (0, "didn't connect"));
        for (secs, words) in [(20, "under a minute"), (60, "1 minute"), (1500, "25 minutes"), (3600, "1 hour"), (7500, "2 hours 5 minutes")] {
            assert_eq!(past(Some(200), 200 + secs).length_words(), words);
        }
        assert_eq!(past(Some(900), 200).cleaned().unwrap().seconds(), 0);
    }

    #[test]
    fn a_history_from_the_site_is_cleaned() {
        let good = past(Some(150), 500);
        let odd = HelpSession { note: format!(" a\nb\u{7}{}", "x".repeat(900)), helper: String::new(), asked: 9000, ..past(Some(1), 600) };
        let json = serde_json::json!({ "sessions": [good, odd, { "id": "../x", "asked": 1, "ended": 2, "helper": "T" }, 7, past(None, u64::MAX)] });
        let all = parse_history(json.to_string().as_bytes()).unwrap();
        assert_eq!(all.len(), 2, "newest first, without the nonsense");
        assert_eq!((all[0].ended, all[0].asked, all[0].connected, all[0].helper.as_str()), (600, 600, Some(600), "the owner"));
        assert!(all[0].note.starts_with("a bxx") && all[0].note.len() == NOTE_CHARS);
        assert_eq!(all[1], good);
        assert_eq!(parse_history(b"<html>"), None);
        let many: Vec<_> = (0..80).map(|n| past(None, 200 + n)).collect();
        assert_eq!(parse_history(&serde_json::to_vec(&HelpHistory { sessions: many }).unwrap()).unwrap().len(), HISTORY_SHOWN);
    }
}

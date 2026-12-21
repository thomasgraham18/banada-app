//! "Send files": a friend sends files to the owner, through the site.
//! Shared by both sides: the shapes and limits, and the sending itself.
//!
//! A file goes in pieces of `PIECE_BYTES` (Cloudflare refuses any request
//! over 100 MB), each a `POST` to the site, only from an approved install:
//!
//! 1. `/upload/start` with a `Start`; the answer (`At`) says how much the
//!    site already has, so the same call also carries on an old upload.
//! 2. `/upload/<id>/<offset>` with the next bytes, until all are there.
//! 3. `/upload/<id>/done` with a `Done`: the site checks the whole file's
//!    SHA-256 before it counts as received.
//!
//! `/upload/<id>/cancel` throws an unfinished one away. The app picks the id
//! (random), so a repeated request never makes a second copy. A refusal's
//! body is one of `Refusal`'s words.

use std::{
    fs::File,
    io::{self, Read},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256 as Hasher};

use crate::{error::Error, net::Server};

const GB: u64 = 1024 * 1024 * 1024;
/// The biggest file a friend can send.
pub const MAX_FILE_BYTES: u64 = 2 * GB;
/// How much of a file goes in one request.
pub const PIECE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_NOTE_CHARS: usize = 500;
const MAX_NAME_CHARS: usize = 120;

/// The `/upload/start` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// This file's id: 32 hex digits, made by the app (`new_id`).
    pub upload: String,
    /// The same for every file sent with one press of Send.
    pub batch: String,
    pub name: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// The answer to a start or a piece: how many bytes the site has now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct At {
    pub offset: u64,
    /// The file has already arrived completely (a repeated request).
    #[serde(default)]
    pub done: bool,
}

/// The `/upload/<id>/done` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    /// The whole file's SHA-256, 64 lowercase hex digits.
    pub sha256: String,
}

pub fn new_id() -> String {
    crate::identity::new_install_id()
}

pub fn is_valid_id(id: &str) -> bool {
    crate::identity::is_valid_install_id(id)
}

/// Why the site won't take a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Over `MAX_FILE_BYTES`.
    TooBig,
    /// This friend already has a lot waiting.
    FriendFull,
    /// The owner has a lot waiting, or little disk space.
    Full,
    /// A kind of file that isn't taken (`is_refused_kind`).
    Kind,
    /// The site doesn't know this upload (any more).
    Unknown,
    /// What arrived isn't the file the app says it sent.
    Damaged,
}

impl Refusal {
    const ALL: [Refusal; 6] =
        [Refusal::TooBig, Refusal::FriendFull, Refusal::Full, Refusal::Kind, Refusal::Unknown, Refusal::Damaged];

    /// The HTTP status to answer with.
    pub fn status(self) -> u16 {
        match self {
            Refusal::TooBig => 413,
            Refusal::FriendFull | Refusal::Damaged => 409,
            Refusal::Full => 503,
            Refusal::Kind => 400,
            Refusal::Unknown => 410,
        }
    }

    /// The answer's body, which is what the app goes by.
    pub fn word(self) -> &'static str {
        match self {
            Refusal::TooBig => "too-big",
            Refusal::FriendFull => "friend-full",
            Refusal::Full => "no-room",
            Refusal::Kind => "kind",
            Refusal::Unknown => "unknown",
            Refusal::Damaged => "damaged",
        }
    }

    fn from_word(text: &str) -> Option<Refusal> {
        Self::ALL.into_iter().find(|r| r.word() == text.trim())
    }
}

/// A file name that is safe to create on Windows: the last part of a path,
/// without characters Windows refuses, control characters, or the invisible
/// ones that can make a program look like a picture. `None` if nothing is left.
pub fn clean_file_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let name: String = last
        .chars()
        .filter(|c| !c.is_control() && !is_invisible(*c))
        .map(|c| if "<>:\"|?*".contains(c) { '_' } else { c })
        .collect();
    // Windows drops dots and spaces at the end by itself.
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return None;
    }
    // Too long: shorten the front part, so it stays the same kind of file.
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && e.chars().count() <= 16 => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    let room = MAX_NAME_CHARS - ext.chars().count();
    let stem: String = stem.chars().take(room).collect();
    let device = stem.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let numbered = |p: &str| {
        device.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| "0123456789¹²³".contains(c)))
    };
    let reserved = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&device.as_str()) || numbered("COM") || numbered("LPT");
    let name = format!("{}{stem}{ext}", if reserved { "_" } else { "" });
    // Cutting may have left a dot or space at the end.
    Some(name.trim_end_matches(['.', ' ']).to_owned()).filter(|n| !n.is_empty())
}

fn is_invisible(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{061C}')
}

/// Shortcuts and the like: Explorer reads these as soon as their folder is
/// opened, and they can point anywhere. No use to the owner either.
pub fn is_refused_kind(name: &str) -> bool {
    const ENDINGS: [&str; 11] = [
        ".lnk", ".url", ".pif", ".scf", ".website", ".library-ms", ".search-ms", ".searchconnector-ms", ".appref-ms", ".theme",
        ".themepack",
    ];
    let name = name.to_lowercase();
    name == "desktop.ini" || name == "autorun.inf" || ENDINGS.iter().any(|e| name.ends_with(e))
}

// ------------------------------------------------------------- Sending ---

/// Why a file wasn't sent.
#[derive(Debug)]
pub enum SendError {
    Cancelled,
    NotApproved,
    /// The site wants to know who it is first (`account`).
    SignInFirst,
    Refused(Refusal),
    /// The site is from before "Send files".
    TooOld,
    /// It couldn't be read.
    File(io::Error),
    /// It changed while it was being sent.
    Changed,
    /// The site stayed out of reach, or kept failing.
    Offline(String),
}

impl SendError {
    /// For the player, with the owner's name.
    pub fn message(&self, owner: &str) -> String {
        match self {
            SendError::Cancelled => "Stopped.".into(),
            SendError::NotApproved => {
                format!("You aren't let in yet. Sign in with Discord in Settings; if you already did, {owner} still has to approve you.")
            }
            SendError::SignInFirst => "Sign in with Discord first, in Settings.".into(),
            SendError::Refused(Refusal::TooBig) => "It's too big. A file can be up to 2 GB.".into(),
            SendError::Refused(Refusal::FriendFull) => {
                format!("You already have a lot waiting for {owner}. Try again once some of it has been picked up.")
            }
            SendError::Refused(Refusal::Full) => "There's no room for it on the other side right now. Try again later.".into(),
            SendError::Refused(Refusal::Kind) => "This kind of file can't be sent. If it's a shortcut, send the real file.".into(),
            SendError::Refused(Refusal::Unknown) => "It was interrupted for too long. Send it again.".into(),
            SendError::Refused(Refusal::Damaged) | SendError::Changed => "The file changed while it was being sent. Send it again.".into(),
            SendError::TooOld => "The server can't take files yet. Try again after its next update.".into(),
            SendError::File(e) if e.kind() == io::ErrorKind::NotFound => "The file isn't there any more.".into(),
            SendError::File(_) => "The file couldn't be read. Is another program using it?".into(),
            SendError::Offline(_) => "Couldn't reach the server. Try again later; it carries on where it stopped.".into(),
        }
    }

    /// Sending it again must start from nothing, with a new id.
    pub fn starts_over(&self) -> bool {
        matches!(
            self,
            SendError::Cancelled | SendError::Changed | SendError::Refused(Refusal::Unknown) | SendError::Refused(Refusal::Damaged)
        )
    }

    /// The next file would fail the same way.
    pub fn stops_all(&self) -> bool {
        matches!(self, SendError::Cancelled | SendError::NotApproved | SendError::SignInFirst | SendError::TooOld | SendError::Offline(_))
    }
}

/// Reads a piece for the request, counting what went out; stops on Cancel.
struct Piece {
    data: Arc<Vec<u8>>,
    at: usize,
    sent: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
}

impl Read for Piece {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("cancelled"));
        }
        // Small steps, so progress moves and Cancel is quick on a slow line.
        let n = buf.len().min(64 * 1024).min(self.data.len() - self.at);
        buf[..n].copy_from_slice(&self.data[self.at..self.at + n]);
        self.at += n;
        self.sent.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// Sends files to one site.
pub struct Sender<'a> {
    pub server: &'a Server,
    pub cancel: Arc<AtomicBool>,
    /// Bytes of the current file that are sent, for a progress bar.
    pub sent: Arc<AtomicU64>,
    /// Keep trying a request this long while the site is out of reach.
    pub patience: Duration,
}

impl Sender<'_> {
    /// Send the file at `path`, carrying on where an earlier try with the
    /// same `start` stopped.
    pub fn send(&self, path: &Path, start: &Start) -> Result<(), SendError> {
        self.sent.store(0, Ordering::Relaxed);
        let mut file = File::open(path).map_err(SendError::File)?;
        if file.metadata().map_err(SendError::File)?.len() != start.size {
            return Err(SendError::Changed);
        }
        let result = self.send_open(&mut file, start);
        if matches!(result, Err(SendError::Cancelled)) {
            // Best effort: the site clears old leftovers by itself too.
            let _ = self.server.post_raw(&format!("/upload/{}/cancel", start.upload), Vec::new().into(), Duration::from_secs(5));
        }
        result
    }

    fn send_open(&self, file: &mut File, start: &Start) -> Result<(), SendError> {
        let body = serde_json::to_vec(start).unwrap_or_default();
        let at = self.ask("/upload/start", Duration::from_secs(30), || body.clone().into())?;
        if at.done {
            self.sent.store(start.size, Ordering::Relaxed);
            return Ok(());
        }
        if at.offset > start.size {
            return Err(SendError::Refused(Refusal::Unknown));
        }
        // The part the site already has still counts for the hash.
        let mut hash = Hasher::new();
        let mut buf = vec![0u8; 1024 * 1024];
        let mut offset = 0;
        while offset < at.offset {
            self.check_cancel()?;
            let n = buf.len().min((at.offset - offset) as usize);
            read_full(file, &mut buf[..n])?;
            hash.update(&buf[..n]);
            offset += n as u64;
        }
        while offset < start.size {
            let mut piece = vec![0u8; (PIECE_BYTES as u64).min(start.size - offset) as usize];
            read_full(file, &mut piece)?;
            hash.update(&piece);
            let next = offset + piece.len() as u64;
            let piece = Arc::new(piece);
            let at = self.ask(&format!("/upload/{}/{offset}", start.upload), Duration::from_secs(10 * 60), || {
                self.sent.store(offset, Ordering::Relaxed);
                let len = piece.len() as u64;
                let reader = Piece { data: piece.clone(), at: 0, sent: self.sent.clone(), cancel: self.cancel.clone() };
                reqwest::blocking::Body::sized(reader, len)
            })?;
            if at.offset != next {
                return Err(SendError::Refused(Refusal::Unknown));
            }
            offset = next;
        }
        self.sent.store(start.size, Ordering::Relaxed);
        let sha256: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let body = serde_json::to_vec(&Done { sha256 }).unwrap_or_default();
        self.ask(&format!("/upload/{}/done", start.upload), Duration::from_secs(5 * 60), || body.clone().into())?;
        Ok(())
    }

    fn check_cancel(&self) -> Result<(), SendError> {
        if self.cancel.load(Ordering::Relaxed) {
            Err(SendError::Cancelled)
        } else {
            Ok(())
        }
    }

    /// One request, tried again while the site is out of reach or busy.
    /// Safe to repeat: the site answers a piece it already has with "have it".
    fn ask(&self, path: &str, timeout: Duration, body: impl Fn() -> reqwest::blocking::Body) -> Result<At, SendError> {
        let started = Instant::now();
        let mut wait = Duration::from_secs(1);
        loop {
            self.check_cancel()?;
            let why = match self.server.post_raw(path, body(), timeout) {
                Ok((200, text)) => match serde_json::from_str(&text) {
                    Ok(answer) => return Ok(answer),
                    Err(_) => "an answer that makes no sense".to_owned(),
                },
                Ok((401, _)) => return Err(SendError::SignInFirst),
                Ok((403, _)) => return Err(SendError::NotApproved),
                Ok((404 | 405, _)) => return Err(SendError::TooOld),
                Ok((status, text)) => match Refusal::from_word(&text) {
                    Some(refusal) => return Err(SendError::Refused(refusal)),
                    None => format!("the site answered {status}"),
                },
                Err(Error::Network { message, .. }) => message,
                Err(e) => e.to_string(),
            };
            self.check_cancel()?;
            if started.elapsed() + wait > self.patience {
                return Err(SendError::Offline(why));
            }
            let until = Instant::now() + wait;
            while Instant::now() < until {
                self.check_cancel()?;
                thread::sleep(Duration::from_millis(100));
            }
            wait = (wait * 2).min(Duration::from_secs(30));
        }
    }
}

/// Fill `buf`. A file that ends early got shorter since it was picked.
fn read_full(file: &mut File, buf: &mut [u8]) -> Result<(), SendError> {
    file.read_exact(buf).map_err(|e| match e.kind() {
        io::ErrorKind::UnexpectedEof => SendError::Changed,
        _ => SendError::File(e),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_safe() {
        let ok = |a: &str, b: &str| assert_eq!(clean_file_name(a).as_deref(), Some(b), "{a}");
        ok("clip.mp4", "clip.mp4");
        ok("C:\\Users\\x\\my clip.mp4", "my clip.mp4");
        ok("../../evil.exe", "evil.exe");
        ok("a:b?.txt", "a_b_.txt");
        ok("file.txt:Zone.Identifier", "file.txt_Zone.Identifier");
        ok("name.exe. . ", "name.exe");
        ok("CON", "_CON");
        ok("nul.txt", "_nul.txt");
        ok("com1.tar.gz", "_com1.tar.gz");
        ok("COM¹.txt", "_COM¹.txt");
        ok("console.log", "console.log");
        ok("photo\u{202E}gpj.exe", "photogpj.exe");
        ok("été.png", "été.png");
        for bad in ["", "..", " . ", "a/", "\u{200B}"] {
            assert_eq!(clean_file_name(bad), None, "{bad:?}");
        }
        let long = clean_file_name(&format!("{}.mp4", "é".repeat(500))).unwrap();
        assert!(long.ends_with(".mp4") && long.chars().count() == MAX_NAME_CHARS);
    }

    #[test]
    fn shortcuts_are_refused() {
        for bad in ["x.lnk", "X.URL", "desktop.ini", "a.library-ms", "a.txt.scf"] {
            assert!(is_refused_kind(bad), "{bad}");
        }
        for good in ["x.exe", "mod.jar", "world.zip", "lnk", "options.txt", "settings.ini"] {
            assert!(!is_refused_kind(good), "{good}");
        }
    }

    #[test]
    fn refusals_survive_the_trip() {
        for r in Refusal::ALL {
            assert_eq!(Refusal::from_word(&format!("{}\n", r.word())), Some(r));
        }
        assert_eq!(Refusal::from_word("busy, try again in a moment\n"), None);
    }
}

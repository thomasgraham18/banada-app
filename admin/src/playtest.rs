//! The playtest: the owner's one link, who came through it, what they wrote
//! and how they played. No HTTP here (`server::playtest_route`, `local_page`).
//!
//! **A guest is never a friend.** A `Guest` is made only by `Store::guest`;
//! nothing here reads or writes who is approved.
//!
//! Kept in `usage\playtest.json` (never served), pictures in `usage\playtest\`.
//! A missing file means the playtest was never opened. A damaged or unreadable
//! one is left as it is and nobody gets in. Writes are whole (temp file, then
//! rename) under one lock, which the site and the owner's page share.
//!
//! Nothing here is logged: not the code, tokens, names or notes.

use std::{
    collections::{BTreeSet, HashSet},
    fs,
    io::{self, Cursor, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use banada_core::playtest::{self as wire, Code, Place, Stats};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{accounts, community::Community, site_settings::SiteSettings, usage};

pub mod help;

const FILE: &str = "playtest.json";
const PICTURES: &str = "playtest";
const DAY: u64 = 24 * 60 * 60;
/// An open Banada is heard from every two minutes at least.
pub const ONLINE_SECS: u64 = 3 * 60;
/// Somebody not heard from this long is forgotten, but for their numbers.
const FORGET_AFTER: u64 = 90 * DAY;
const PICTURES_MOST: usize = 200;
const NOTES_MOST: usize = 2000;
const NUMBERS_MOST: usize = 1000;
/// Closing sends the last numbers right after others may have gone.
const STATS_EVERY: u64 = 10;
/// What decoding one picture may set aside.
const DECODER_ROOM: u64 = 48 * 1024 * 1024;

static LOCK: Mutex<()> = Mutex::new(());
/// One picture is decoded at a time.
static DECODING: Mutex<()> = Mutex::new(());

fn lock(m: &Mutex<()>) -> MutexGuard<'_, ()> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    /// A wrong code, somebody removed, a full list, never opened: all the same.
    Refused,
    /// The playtest is closed. Only said to a right code or token.
    Closed,
    /// The file can't be read or written.
    Broken,
    TooMany,
    Bad,
    /// The name isn't taken: one plain sentence.
    Name(&'static str),
}

#[derive(Serialize, Deserialize)]
struct Data {
    code: String,
    open: bool,
    guests: Vec<Kept>,
    /// Hashes of the install ids of those the owner removed.
    #[serde(default)]
    removed: BTreeSet<String>,
    #[serde(default)]
    notes: Vec<Note>,
    /// The numbers of people who are gone, under no name.
    #[serde(default)]
    gone: Vec<Stats>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    /// Random, for the owner's page.
    id: String,
    install: String,
    /// The token's SHA-256.
    token: String,
    name: String,
    joined: u64,
    heard: u64,
    /// Since when they have been where they are.
    #[serde(default)]
    since: u64,
    #[serde(default)]
    stats: Stats,
    #[serde(default)]
    stats_at: u64,
    /// When the latest checks were.
    #[serde(default)]
    checks: Vec<u64>,
    /// (the day, notes sent in it)
    #[serde(default)]
    sent: (u64, u32),
    /// (the day, "Get help" asked in it)
    #[serde(default)]
    asked: (u64, u32),
}

impl Kept {
    /// Heard from now. After a silence their stay begins anew.
    fn hear(&mut self, now: u64) {
        if now.saturating_sub(self.heard) >= ONLINE_SECS {
            self.since = now;
        }
        self.heard = now;
    }
}

#[derive(Serialize, Deserialize)]
struct Note {
    id: String,
    /// The guest's page id, and their name then or as renamed since.
    guest: String,
    from: String,
    at: u64,
    place: Place,
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<String>,
    unread: bool,
}

/// Somebody with a guest's token, on the PC it was given to. Never a `Friend`.
pub struct Guest {
    id: String,
    token: String,
}

/// What the owner's page shows.
pub struct View {
    pub open: bool,
    /// `None`: never opened.
    pub code: Option<Code>,
    pub full: bool,
    pub people: Vec<Person>,
    /// Newest first.
    pub notes: Vec<NoteView>,
}

pub struct Person {
    pub id: String,
    pub name: String,
    /// The name looks like a friend's or the owner's.
    pub looks_like: bool,
    pub joined: u64,
    pub heard: u64,
    /// Since when they have been where they are.
    pub since: u64,
    pub stats: Stats,
}

pub struct NoteView {
    pub id: String,
    pub from: String,
    pub at: u64,
    pub place: Place,
    pub text: String,
    pub picture: bool,
    pub unread: bool,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hashed(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

fn random<const N: usize>() -> Result<String, No> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| No::Broken)?;
    Ok(hex(&bytes))
}

/// Compared without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// A file name of ours, and nothing that could leave the folder.
fn is_picture_name(name: &str) -> bool {
    name.strip_suffix(".jpg").is_some_and(|n| n.len() == 32 && n.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The picture decoded and written again as a JPEG: nothing of the sender's
/// file is kept. Its size is read from the header before anything is decoded.
fn jpeg_of(bytes: &[u8]) -> Option<Vec<u8>> {
    use image::{ImageFormat, ImageReader, Limits};
    if bytes.len() > wire::PICTURE_BYTES {
        return None;
    }
    let format = match bytes {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xff, 0xd8, 0xff, ..] => ImageFormat::Jpeg,
        _ => return None,
    };
    let limits = || {
        let mut limits = Limits::default();
        limits.max_image_width = Some(wire::PICTURE_WIDE);
        limits.max_image_height = Some(wire::PICTURE_HIGH);
        limits.max_alloc = Some(DECODER_ROOM);
        limits
    };
    let reader = || {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(limits());
        reader
    };
    let (wide, high) = reader().into_dimensions().ok()?;
    if wide == 0 || high == 0 || wide > wire::PICTURE_WIDE || high > wire::PICTURE_HIGH {
        return None;
    }
    let _one = lock(&DECODING);
    let picture = reader().decode().ok()?.into_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(Cursor::new(&mut jpeg), 82).encode_image(&picture).ok()?;
    Some(jpeg)
}

/// The playtest of the usage folder `usage`.
#[derive(Clone)]
pub struct Store {
    usage: PathBuf,
}

impl Store {
    pub fn new(usage: impl Into<PathBuf>) -> Store {
        Store { usage: usage.into() }
    }

    fn pictures(&self) -> PathBuf {
        self.usage.join(PICTURES)
    }

    /// `None`: never opened.
    fn read(&self) -> Result<Option<Data>, No> {
        match fs::read(self.usage.join(FILE)) {
            Ok(bytes) => {
                let data: Data = serde_json::from_slice(&bytes).map_err(|_| No::Broken)?;
                Code::parse(&data.code).ok_or(No::Broken)?;
                Ok(Some(data))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(No::Broken),
        }
    }

    fn write(&self, data: &Data) -> Result<(), No> {
        let save = || -> io::Result<()> {
            fs::create_dir_all(&self.usage)?;
            let temp = self.usage.join(format!("{FILE}.tmp"));
            let mut file = fs::File::create(&temp)?;
            file.write_all(&serde_json::to_vec(data).map_err(io::Error::other)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, self.usage.join(FILE))
        };
        save().map_err(|_| No::Broken)
    }

    fn drop_picture(&self, name: Option<&str>) {
        if let Some(name) = name.filter(|n| is_picture_name(n)) {
            let _ = fs::remove_file(self.pictures().join(name));
        }
    }

    /// Forget who hasn't been heard from: name, install id, token, notes and
    /// pictures go, their numbers stay. `true`: something changed.
    fn forget(&self, data: &mut Data, now: u64) -> bool {
        let old = |at: u64| now.saturating_sub(at) >= FORGET_AFTER;
        let gone: HashSet<String> = data.guests.iter().filter(|g| old(g.heard)).map(|g| g.id.clone()).collect();
        let here: HashSet<&str> = data.guests.iter().map(|g| g.id.as_str()).collect();
        // Notes of somebody removed go once they are that old themselves.
        let goes = |n: &Note| gone.contains(&n.guest) || (!here.contains(n.guest.as_str()) && old(n.at));
        let drop: Vec<Option<String>> = data.notes.iter().filter(|n| goes(n)).map(|n| n.picture.clone()).collect();
        let ids: HashSet<String> = data.notes.iter().filter(|n| goes(n)).map(|n| n.id.clone()).collect();
        if gone.is_empty() && ids.is_empty() {
            return false;
        }
        for picture in drop {
            self.drop_picture(picture.as_deref());
        }
        data.notes.retain(|n| !ids.contains(&n.id));
        let (left, kept): (Vec<Kept>, Vec<Kept>) = std::mem::take(&mut data.guests).into_iter().partition(|g| gone.contains(&g.id));
        data.guests = kept;
        data.gone.extend(left.into_iter().map(|g| g.stats));
        let over = data.gone.len().saturating_sub(NUMBERS_MOST);
        data.gone.drain(..over);
        true
    }

    /// Read, forget the old, and let `f` change it. Written back when `f`
    /// succeeds or somebody was forgotten. Never opened: refused.
    fn change<T>(&self, now: u64, f: impl FnOnce(&mut Data) -> Result<T, No>) -> Result<T, No> {
        let _lock = lock(&LOCK);
        let mut data = self.read()?.ok_or(No::Refused)?;
        let forgot = self.forget(&mut data, now);
        let done = f(&mut data);
        if done.is_ok() || forgot {
            self.write(&data)?;
        }
        done
    }

    pub fn tidy(&self, now: u64) {
        let _ = self.change(now, |_| Err::<(), _>(No::Refused));
    }

    /// Can the file be read (or is there none)?
    pub fn readable(&self) -> Result<(), No> {
        let _lock = lock(&LOCK);
        self.read().map(|_| ())
    }

    /// The owner opens it. The first time makes the code, which stays.
    pub fn open(&self) -> Result<(), No> {
        let _lock = lock(&LOCK);
        let mut data = match self.read()? {
            Some(data) => data,
            None => {
                let code = Code::random().ok_or(No::Broken)?;
                Data { code: code.as_str().to_owned(), open: false, guests: Vec::new(), removed: BTreeSet::new(), notes: Vec::new(), gone: Vec::new() }
            }
        };
        data.open = true;
        self.write(&data)
    }

    /// Closing keeps everything.
    pub fn close(&self) -> Result<(), No> {
        let held = lock(&LOCK);
        let Some(mut data) = self.read()? else { return Ok(()) };
        data.open = false;
        self.write(&data)?;
        // Closing ends every help session, also if it opens again at once.
        // (Not under the lock: `help` takes it while holding its own.)
        drop(held);
        help::end_all(&self.usage);
        Ok(())
    }

    fn right(data: &Data, code: &str) -> bool {
        let kept = Code::parse(&data.code);
        Code::parse(code).zip(kept).is_some_and(|(said, kept)| said.same(&kept))
    }

    /// Is this the code of an open playtest? For the download.
    pub fn code_is_open(&self, code: &str) -> Result<(), No> {
        let _lock = lock(&LOCK);
        let data = self.read()?.ok_or(No::Refused)?;
        if !Self::right(&data, code) {
            return Err(No::Refused);
        }
        if data.open {
            Ok(())
        } else {
            Err(No::Closed)
        }
    }

    /// A new token for this install: a new guest, or the same one again (the
    /// old token stops working). Returns (token, name).
    pub fn join(&self, code: &str, name: &str, install: &str, now: u64) -> Result<(String, String), No> {
        self.change(now, |data| {
            if !Self::right(data, code) || data.removed.contains(&hashed(install)) {
                return Err(No::Refused);
            }
            if !data.open {
                return Err(No::Closed);
            }
            let name = wire::name(name).map_err(No::Name)?;
            let token = random::<32>()?;
            if let Some(guest) = data.guests.iter_mut().find(|g| g.install == install) {
                // Their name stays: the owner may have changed it.
                guest.token = hashed(&token);
                guest.hear(now);
                return Ok((token, guest.name.clone()));
            }
            if data.guests.len() >= wire::GUESTS_MOST {
                return Err(No::Refused);
            }
            data.guests.push(Kept {
                id: random::<8>()?,
                install: install.to_owned(),
                token: hashed(&token),
                name: name.clone(),
                joined: now,
                heard: now,
                since: now,
                stats: Stats::default(),
                stats_at: 0,
                checks: Vec::new(),
                sent: (0, 0),
                asked: (0, 0),
            });
            Ok((token, name))
        })
    }

    /// The guest holding `token` on the PC `install`. Says nothing of whether
    /// the playtest is open: what is done with a guest checks that again.
    pub fn guest(&self, install: &str, token: &str) -> Result<Guest, No> {
        let _lock = lock(&LOCK);
        let data = self.read()?.ok_or(No::Refused)?;
        let token = hashed(token);
        // Every one is compared, so the time says nothing about which.
        let mut found = None;
        for kept in &data.guests {
            if same(&kept.token, &token) & (kept.install == install) {
                found = Some(Guest { id: kept.id.clone(), token: kept.token.clone() });
            }
        }
        found.ok_or(No::Refused)
    }

    /// The record behind a guest, if their token still counts.
    fn kept<'a>(data: &'a mut Data, guest: &Guest) -> Result<&'a mut Kept, No> {
        data.guests.iter_mut().find(|g| g.id == guest.id && same(&g.token, &guest.token)).ok_or(No::Refused)
    }

    /// (is it open, their name now)
    pub fn check(&self, guest: &Guest, now: u64) -> Result<(bool, String), No> {
        self.change(now, |data| {
            let open = data.open;
            let kept = Self::kept(data, guest)?;
            kept.checks.retain(|at| now.saturating_sub(*at) < 60);
            if kept.checks.len() >= wire::CHECKS_A_MINUTE {
                return Err(No::TooMany);
            }
            kept.checks.push(now);
            kept.hear(now);
            Ok((open, kept.name.clone()))
        })
    }

    pub fn stats(&self, guest: &Guest, stats: Stats, now: u64) -> Result<(), No> {
        self.change(now, |data| {
            let open = data.open;
            let kept = Self::kept(data, guest)?;
            if !open {
                return Err(No::Closed);
            }
            if now.saturating_sub(kept.stats_at) < STATS_EVERY {
                return Err(No::TooMany);
            }
            kept.stats_at = now;
            kept.hear(now);
            let was = kept.stats.last.map(|l| l.at);
            kept.stats = kept.stats.replaced_by(stats.clamped());
            if kept.stats.last.map(|l| l.at) != was {
                kept.since = now;
            }
            Ok(())
        })
    }

    /// Keep a note, and its picture as a JPEG of our own making. Returns
    /// (their name, the text as kept).
    pub fn note(&self, guest: &Guest, place: Place, text: &str, picture: Option<&[u8]>, now: u64) -> Result<(String, String), No> {
        let text = wire::note_text(text).ok_or(No::Bad)?;
        // Counted before the picture is worked on, so that is bounded too.
        self.change(now, |data| {
            let open = data.open;
            let kept = Self::kept(data, guest)?;
            if !open {
                return Err(No::Closed);
            }
            if kept.sent.0 != now / DAY {
                kept.sent = (now / DAY, 0);
            }
            if kept.sent.1 >= wire::NOTES_A_DAY {
                return Err(No::TooMany);
            }
            kept.sent.1 += 1;
            kept.hear(now);
            Ok(())
        })?;
        let jpeg = picture.map(|p| jpeg_of(p).ok_or(No::Bad)).transpose()?;
        self.change(now, |data| {
            if !data.open {
                Self::kept(data, guest)?;
                return Err(No::Closed);
            }
            let from = Self::kept(data, guest)?.name.clone();
            let picture = match jpeg {
                Some(jpeg) => {
                    let name = format!("{}.jpg", random::<16>()?);
                    fs::create_dir_all(self.pictures()).and_then(|()| fs::write(self.pictures().join(&name), jpeg)).map_err(|_| No::Broken)?;
                    Some(name)
                }
                None => None,
            };
            data.notes.push(Note { id: random::<8>()?, guest: guest.id.clone(), from: from.clone(), at: now, place, text: text.clone(), picture, unread: true });
            // The oldest go first: notes, and pictures among those kept.
            while data.notes.len() > NOTES_MOST {
                let old = data.notes.remove(0);
                self.drop_picture(old.picture.as_deref());
            }
            let mut over = data.notes.iter().filter(|n| n.picture.is_some()).count().saturating_sub(PICTURES_MOST);
            for note in data.notes.iter_mut().filter(|n| n.picture.is_some()) {
                if over == 0 {
                    break;
                }
                self.drop_picture(note.picture.take().as_deref());
                over -= 1;
            }
            Ok((from, text))
        })
    }

    pub fn view(&self, now: u64) -> Result<View, No> {
        match self.change(now, |_| Err::<(), _>(No::Bad)) {
            Err(No::Refused) => return Ok(View { open: false, code: None, full: false, people: Vec::new(), notes: Vec::new() }),
            Err(No::Broken) => return Err(No::Broken),
            _ => {}
        }
        let data = {
            let _lock = lock(&LOCK);
            self.read()?.ok_or(No::Broken)?
        };
        let taken = self.taken_names();
        Ok(View {
            open: data.open,
            code: Code::parse(&data.code),
            full: data.guests.len() >= wire::GUESTS_MOST,
            people: data
                .guests
                .into_iter()
                .map(|g| Person { looks_like: taken.contains(&accounts::plain(&g.name)), id: g.id, name: g.name, joined: g.joined, heard: g.heard, since: g.since, stats: g.stats })
                .collect(),
            notes: data
                .notes
                .into_iter()
                .rev()
                .map(|n| NoteView { id: n.id, from: n.from, at: n.at, place: n.place, text: n.text, picture: n.picture.is_some(), unread: n.unread })
                .collect(),
        })
    }

    /// The friends' and the owner's names, as the eye takes them.
    fn taken_names(&self) -> HashSet<String> {
        let mut names: Vec<String> = usage::load_labels(&self.usage).into_values().collect();
        if let Ok(all) = accounts::Accounts::read(&self.usage) {
            for account in all.accounts.into_values() {
                names.push(account.discord_name);
                names.push(account.username);
                names.extend(account.label);
            }
        }
        if let Some(workspace) = self.usage.parent() {
            names.extend(SiteSettings::load(&workspace.join("mock")).ok().and_then(|s| s.owner));
        }
        for member in Community::load(&self.usage).members {
            names.push(member.name);
            names.push(member.username);
        }
        names.push("Thomas".to_owned());
        names.iter().map(|n| accounts::plain(n)).filter(|n| !n.is_empty()).collect()
    }

    /// `false`: nobody by that id.
    pub fn rename(&self, id: &str, name: &str, now: u64) -> Result<bool, No> {
        let name = wire::name(name).map_err(No::Name)?;
        self.change(now, |data| {
            let Some(guest) = data.guests.iter_mut().find(|g| g.id == id) else { return Ok(false) };
            guest.name = name.clone();
            for note in data.notes.iter_mut().filter(|n| n.guest == id) {
                note.from = name.clone();
            }
            Ok(true)
        })
    }

    /// Out for good: their seat is free and their PC can't come back. Their
    /// numbers stay under no name; their notes stay until they are old.
    pub fn remove(&self, id: &str, now: u64) -> Result<bool, No> {
        self.change(now, |data| {
            let Some(at) = data.guests.iter().position(|g| g.id == id) else { return Ok(false) };
            let guest = data.guests.remove(at);
            data.removed.insert(hashed(&guest.install));
            data.gone.push(guest.stats);
            Ok(true)
        })
    }

    pub fn notes_read(&self, now: u64) -> Result<(), No> {
        self.change(now, |data| {
            data.notes.iter_mut().for_each(|n| n.unread = false);
            Ok(())
        })
    }

    /// The picture of note `id`.
    pub fn picture(&self, id: &str) -> Option<Vec<u8>> {
        let _lock = lock(&LOCK);
        let data = self.read().ok()??;
        let name = data.notes.into_iter().find(|n| n.id == id)?.picture.filter(|n| is_picture_name(n))?;
        fs::read(Path::new(&self.pictures()).join(name)).ok()
    }
}

#[cfg(test)]
mod tests;

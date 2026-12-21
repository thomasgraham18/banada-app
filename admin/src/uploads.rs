//! "Send files" on the owner's side: files friends send through the site
//! (the requests are described in `banada_core::upload`).
//!
//! Each file has a small record, `<usage>\uploads\<upload id>.json`. The
//! files themselves go in the owner's uploads folder (`Settings`, by default
//! `<workspace>\uploads`): unfinished ones in `unfinished\`, finished ones in
//! a folder per friend. Nothing here is ever served, opened or run, and a
//! finished file carries Windows' "from the internet" mark.
//!
//! The site server and Banada Admin are usually two programs, so records are
//! only changed under `lock`, and a file's bytes under a lock on that file.

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime},
};

use banada_core::upload::{
    clean_file_name, is_refused_kind, is_valid_id, At, Done, Refusal, Start, MAX_FILE_BYTES, MAX_NOTE_CHARS, PIECE_BYTES,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::usage;

const SETTINGS: &str = "uploads.json";
const UNFINISHED: &str = "unfinished";
/// An unfinished upload nobody carried on with is deleted after this.
const UNFINISHED_FOR: Duration = Duration::from_secs(3 * 86_400);
/// Longest `start` and `done` bodies.
const MAX_JSON_BYTES: usize = 8 * 1024;

const GB: u64 = 1024 * 1024 * 1024;

/// How much is taken. Unfinished files count with their full size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub file: u64,
    /// Waiting per friend, in bytes and in files.
    pub friend: u64,
    pub friend_files: usize,
    /// Waiting in total.
    pub all: u64,
    /// What must stay free on the drive.
    pub keep_free: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { file: MAX_FILE_BYTES, friend: 5 * GB, friend_files: 500, all: 20 * GB, keep_free: 20 * GB }
    }
}

/// `<workspace>\uploads.json`: read by the admin tool and the site server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Settings {
    /// Where files go; `None`: `<workspace>\uploads`.
    #[serde(default)]
    folder: Option<PathBuf>,
}

/// The uploads folder. `dir` is the usage folder, as everywhere here.
/// Settings that can't be read are an error: files must not quietly land
/// somewhere else.
pub fn folder(dir: &Path) -> io::Result<PathBuf> {
    let workspace = dir.parent().unwrap_or(dir);
    let settings: Settings = match fs::read(workspace.join(SETTINGS)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
        Err(e) => return Err(e),
    };
    Ok(settings.folder.unwrap_or_else(|| workspace.join("uploads")))
}

/// Put new files in `to` from now on. Files already received stay where they
/// are, and stay in the list.
pub fn set_folder(dir: &Path, to: &Path) -> Result<(), String> {
    let workspace = dir.parent().unwrap_or(dir);
    let chosen = to.canonicalize().map_err(|e| format!("That folder can't be used: {e}"))?;
    // Never where the site, the packs or the logs live.
    for name in ["site", "mock", "usage"] {
        if workspace.join(name).canonicalize().is_ok_and(|own| chosen.starts_with(own)) {
            return Err(format!("Choose another folder: Banada keeps its own files in \"{name}\"."));
        }
    }
    let json = serde_json::to_vec_pretty(&Settings { folder: Some(to.to_owned()) }).map_err(|e| e.to_string())?;
    write_replacing(&workspace.join(SETTINGS), &json).map_err(|e| format!("Couldn't save that: {e}"))
}

/// One file, arriving or received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub upload: String,
    pub batch: String,
    /// The friend's install id.
    pub id: String,
    /// When it was started, then when it had arrived (seconds since 1970).
    pub t: u64,
    pub name: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Where it is now.
    pub path: PathBuf,
    /// It arrived completely and its hash was right.
    #[serde(default)]
    pub done: bool,
    /// The owner has seen it in the Inbox.
    #[serde(default)]
    pub seen: bool,
}

fn records_dir(dir: &Path) -> PathBuf {
    dir.join("uploads")
}

fn record_file(dir: &Path, upload: &str) -> PathBuf {
    records_dir(dir).join(format!("{upload}.json"))
}

fn write_replacing(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// Held while records are read and changed, in either program. The system
/// lets go if a program dies.
fn lock(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(records_dir(dir))?;
    let file = File::create(records_dir(dir).join("lock"))?;
    file.lock()?;
    Ok(file)
}

fn read(dir: &Path, upload: &str) -> Option<Record> {
    if !is_valid_id(upload) {
        return None;
    }
    let r: Record = serde_json::from_slice(&fs::read(record_file(dir, upload)).ok()?).ok()?;
    (r.upload == upload).then_some(r)
}

fn write(dir: &Path, record: &Record) -> io::Result<()> {
    let json = serde_json::to_vec(record).map_err(io::Error::other)?;
    write_replacing(&record_file(dir, &record.upload), &json)
}

fn all(dir: &Path) -> Vec<Record> {
    fs::read_dir(records_dir(dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            read(dir, name.strip_suffix(".json")?)
        })
        .collect()
}

/// Received files that are still where they were put, oldest first.
pub fn received(dir: &Path) -> Vec<Record> {
    let mut list: Vec<Record> = all(dir).into_iter().filter(|r| r.done && r.path.is_file()).collect();
    list.sort_by(|a, b| (a.t, &a.name).cmp(&(b.t, &b.name)));
    list
}

/// What one friend sent with one press of Send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    /// The friend's install id.
    pub id: String,
    /// The friend's name, or "unnamed friend (1a2b3c4d)".
    pub who: String,
    pub note: String,
    /// When the last file arrived.
    pub t: u64,
    pub files: Vec<Record>,
}

/// `received`, grouped, newest first.
pub fn batches(dir: &Path) -> Vec<Batch> {
    let labels = usage::load_labels(dir);
    let mut groups: BTreeMap<(String, String), Batch> = BTreeMap::new();
    for r in received(dir) {
        let group = groups.entry((r.id.clone(), r.batch.clone())).or_insert_with(|| Batch {
            id: r.id.clone(),
            who: labels.get(&r.id).cloned().unwrap_or_else(|| usage::unnamed(&r.id)),
            note: r.note.clone(),
            t: 0,
            files: Vec::new(),
        });
        group.t = group.t.max(r.t);
        group.files.push(r);
    }
    let mut list: Vec<Batch> = groups.into_values().collect();
    list.sort_by_key(|b| std::cmp::Reverse(b.t));
    list
}

/// The owner looked at these.
pub fn mark_seen(dir: &Path, uploads: &[String]) -> io::Result<()> {
    let _lock = lock(dir)?;
    for upload in uploads {
        if let Some(r) = read(dir, upload).filter(|r| !r.seen) {
            write(dir, &Record { seen: true, ..r })?;
        }
    }
    Ok(())
}

/// Delete a received file for good.
pub fn delete(dir: &Path, upload: &str) -> io::Result<()> {
    let _lock = lock(dir)?;
    let Some(record) = read(dir, upload).filter(|r| r.done) else { return Ok(()) };
    match fs::remove_file(&record.path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    forget(dir, &record);
    Ok(())
}

/// Move a received file to the folder `to`, never over another file. It
/// then no longer counts as waiting. Returns where it went.
pub fn save_to(dir: &Path, upload: &str, to: &Path) -> io::Result<PathBuf> {
    let record = read(dir, upload).filter(|r| r.done).ok_or_else(|| io::Error::other("it isn't in the list any more"))?;
    let target = claim(to, &record.name)?;
    // `rename` can't cross drives; a copy can, and keeps the internet mark.
    let moved = fs::rename(&record.path, &target).or_else(|_| fs::copy(&record.path, &target).map(drop));
    if let Err(e) = moved {
        let _ = fs::remove_file(&target);
        return Err(e);
    }
    let _ = fs::remove_file(&record.path);
    let _lock = lock(dir)?;
    forget(dir, &record);
    Ok(target)
}

/// Drop the record, and the friend's folder once it is empty.
fn forget(dir: &Path, record: &Record) {
    let _ = fs::remove_file(record_file(dir, &record.upload));
    if let Some(parent) = record.path.parent() {
        let _ = fs::remove_dir(parent);
    }
}

/// Take the first free name of "a.txt", "a (1).txt"… in `folder`, by making
/// an empty file there.
fn claim(folder: &Path, name: &str) -> io::Result<PathBuf> {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    for n in 0..10_000 {
        let path = folder.join(if n == 0 { name.to_owned() } else { format!("{stem} ({n}){ext}") });
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            // A folder with that name reads as "denied".
            Err(_) if path.is_dir() => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many files with that name"))
}

/// Windows then warns before the owner opens a program (NTFS only; other
/// drives can't keep the mark).
fn mark_from_internet(path: &Path) {
    if cfg!(windows) {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = fs::write(PathBuf::from(stream), "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
}

// ------------------------------------------------------- The site server ---

/// One of the four requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    Start,
    Piece(String, u64),
    Done(String),
    Cancel(String),
}

impl Ask {
    /// `path` as received; anything unexpected is `None` (a 404).
    pub fn from_path(path: &str) -> Option<Ask> {
        let rest = path.strip_prefix("/upload/")?;
        if rest == "start" {
            return Some(Ask::Start);
        }
        let (upload, what) = rest.split_once('/')?;
        if !is_valid_id(upload) {
            return None;
        }
        let upload = upload.to_owned();
        match what {
            "done" => Some(Ask::Done(upload)),
            "cancel" => Some(Ask::Cancel(upload)),
            n if n.len() <= 12 && n.bytes().all(|b| b.is_ascii_digit()) => Some(Ask::Piece(upload, n.parse().ok()?)),
            _ => None,
        }
    }

    pub fn max_bytes(&self) -> usize {
        match self {
            Ask::Piece(..) => PIECE_BYTES,
            _ => MAX_JSON_BYTES,
        }
    }
}

/// Takes the uploads for a running site server. The server has already
/// checked that the friend is approved; every call only ever touches that
/// friend's own uploads.
pub struct Receiver {
    dir: PathBuf,
    limits: Limits,
    /// When the owner was last told about each friend.
    told: Mutex<HashMap<String, u64>>,
}

/// One message to the owner covers what a friend sends within this time.
const TELL_AGAIN_AFTER_SECS: u64 = 10 * 60;

impl Receiver {
    pub fn new(dir: PathBuf, limits: Limits) -> Receiver {
        Receiver { dir, limits, told: Mutex::default() }
    }

    pub fn accept(&self, ask: &Ask, id: &str, body: &[u8], now: u64) -> Result<At, Refusal> {
        match ask {
            Ask::Start => self.start(id, serde_json::from_slice(body).map_err(|_| Refusal::Unknown)?, now),
            Ask::Piece(upload, offset) => self.piece(id, upload, *offset, body),
            Ask::Done(upload) => self.done(id, upload, serde_json::from_slice(body).map_err(|_| Refusal::Unknown)?, now),
            Ask::Cancel(upload) => self.cancel(id, upload),
        }
    }

    fn start(&self, id: &str, start: Start, now: u64) -> Result<At, Refusal> {
        if !is_valid_id(&start.upload) || !is_valid_id(&start.batch) || !is_valid_id(id) {
            return Err(Refusal::Unknown);
        }
        let name = clean_file_name(&start.name).ok_or(Refusal::Kind)?;
        if is_refused_kind(&name) {
            return Err(Refusal::Kind);
        }
        if start.size > self.limits.file {
            return Err(Refusal::TooBig);
        }
        let _lock = lock(&self.dir).map_err(|_| Refusal::Full)?;
        if let Some(old) = read(&self.dir, &start.upload) {
            // Carry on, if it is the same friend's same file.
            if old.id != id || old.size != start.size || old.name != name {
                return Err(Refusal::Unknown);
            }
            if old.done {
                return Ok(At { offset: old.size, done: true });
            }
            let have = fs::metadata(&old.path).map_err(|_| Refusal::Unknown)?.len();
            return Ok(At { offset: have, done: false });
        }

        // What is waiting, after clearing away what's no longer there.
        let (mut mine, mut my_files, mut everyone, mut to_come) = (0u64, 0usize, 0u64, 0u64);
        for r in all(&self.dir) {
            let have = fs::metadata(&r.path).ok();
            let old = |m: &fs::Metadata| {
                m.modified().is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age > UNFINISHED_FOR))
            };
            let stale = !r.done && have.as_ref().is_none_or(old);
            // A received file the owner moved away himself. If the whole
            // uploads folder is out of reach (a drive that's off), keep it.
            let taken = r.done && have.is_none() && r.path.ancestors().nth(2).is_some_and(Path::is_dir);
            if stale {
                let _ = fs::remove_file(&r.path);
            }
            if stale || taken {
                let _ = fs::remove_file(record_file(&self.dir, &r.upload));
                continue;
            }
            let Some(have) = have else { continue };
            everyone = everyone.saturating_add(r.size);
            if !r.done {
                to_come = to_come.saturating_add(r.size.saturating_sub(have.len()));
            }
            if r.id == id {
                mine = mine.saturating_add(r.size);
                my_files += 1;
            }
        }
        if mine.saturating_add(start.size) > self.limits.friend || my_files >= self.limits.friend_files {
            return Err(Refusal::FriendFull);
        }
        if everyone.saturating_add(start.size) > self.limits.all {
            return Err(Refusal::Full);
        }
        let unfinished = folder(&self.dir).map_err(|_| Refusal::Full)?.join(UNFINISHED);
        fs::create_dir_all(&unfinished).map_err(|_| Refusal::Full)?;
        let needed = self.limits.keep_free.saturating_add(to_come).saturating_add(start.size);
        if free_bytes(&unfinished).is_none_or(|free| free < needed) {
            return Err(Refusal::Full);
        }
        let note: String = start.note.chars().filter(|c| !c.is_control() || *c == '\n').take(MAX_NOTE_CHARS).collect();
        let record = Record {
            path: unfinished.join(format!("{}.part", start.upload)),
            upload: start.upload,
            batch: start.batch,
            id: id.to_owned(),
            t: now,
            name,
            size: start.size,
            note: note.trim().to_owned(),
            done: false,
            seen: false,
        };
        File::create(&record.path).map_err(|_| Refusal::Full)?;
        write(&self.dir, &record).map_err(|_| {
            let _ = fs::remove_file(&record.path);
            Refusal::Full
        })?;
        Ok(At { offset: 0, done: false })
    }

    fn mine(&self, id: &str, upload: &str) -> Result<Record, Refusal> {
        read(&self.dir, upload).filter(|r| r.id == id).ok_or(Refusal::Unknown)
    }

    fn piece(&self, id: &str, upload: &str, offset: u64, bytes: &[u8]) -> Result<At, Refusal> {
        let record = self.mine(id, upload)?;
        if record.done {
            return Ok(At { offset: record.size, done: true });
        }
        let mut file = OpenOptions::new().read(true).write(true).open(&record.path).map_err(|_| Refusal::Unknown)?;
        file.lock().map_err(|_| Refusal::Full)?;
        let have = file.metadata().map_err(|_| Refusal::Full)?.len();
        let end = offset.saturating_add(bytes.len() as u64);
        // Sent again because our answer got lost: it's already here.
        if have == end {
            return Ok(At { offset: have, done: false });
        }
        if have != offset || end > record.size {
            return Err(Refusal::Unknown);
        }
        if free_bytes(&record.path).is_none_or(|free| free < self.limits.keep_free) {
            return Err(Refusal::Full);
        }
        let written = file.seek(SeekFrom::Start(offset)).and_then(|_| file.write_all(bytes));
        if written.is_err() {
            // Never leave half a piece: the next try starts from `offset`.
            let _ = file.set_len(offset);
            return Err(Refusal::Full);
        }
        Ok(At { offset: end, done: false })
    }

    fn done(&self, id: &str, upload: &str, done: Done, now: u64) -> Result<At, Refusal> {
        let record = self.mine(id, upload)?;
        let finished = At { offset: record.size, done: true };
        if record.done {
            return Ok(finished);
        }
        {
            let mut file = OpenOptions::new().read(true).write(true).open(&record.path).map_err(|_| Refusal::Unknown)?;
            file.lock().map_err(|_| Refusal::Full)?;
            let arrived = hash(&mut file).map_err(|_| Refusal::Full)?;
            drop(file);
            if arrived != (record.size, done.sha256) {
                let _ = self.cancel(id, upload);
                return Err(Refusal::Damaged);
            }
        }
        let _lock = lock(&self.dir).map_err(|_| Refusal::Full)?;
        // Another request may have finished or cancelled it meanwhile.
        let record = self.mine(id, upload)?;
        if record.done {
            return Ok(finished);
        }
        let friend = usage::load_labels(&self.dir)
            .get(id)
            .and_then(|n| clean_file_name(n))
            .filter(|n| !n.eq_ignore_ascii_case(UNFINISHED))
            .unwrap_or_else(|| format!("Friend {}", id.get(..8).unwrap_or("")));
        let place = || -> io::Result<PathBuf> {
            let uploads = record.path.parent().and_then(Path::parent).ok_or_else(|| io::Error::other("no folder"))?;
            let to = uploads.join(friend);
            fs::create_dir_all(&to)?;
            mark_from_internet(&record.path);
            let target = claim(&to, &record.name)?;
            // Over the empty file just claimed.
            fs::rename(&record.path, &target).inspect_err(|_| drop(fs::remove_file(&target)))?;
            Ok(target)
        };
        let target = place().map_err(|_| Refusal::Full)?;
        let part = record.path.clone();
        let record = Record { path: target.clone(), done: true, t: now, ..record };
        write(&self.dir, &record).map_err(|_| {
            // Back to how it was, so the app can ask again.
            let _ = fs::rename(&target, &part);
            Refusal::Full
        })?;
        Ok(finished)
    }

    fn cancel(&self, id: &str, upload: &str) -> Result<At, Refusal> {
        let _lock = lock(&self.dir).map_err(|_| Refusal::Full)?;
        let record = self.mine(id, upload)?;
        // Once it has arrived it is the owner's.
        if !record.done {
            let _ = fs::remove_file(&record.path);
            let _ = fs::remove_file(record_file(&self.dir, upload));
        }
        Ok(At { offset: 0, done: record.done })
    }

    /// After a file arrived: should the owner get a message? Once per friend
    /// per ten minutes, so thirty screenshots aren't thirty messages.
    pub fn worth_telling(&self, id: &str, now: u64) -> bool {
        let mut told = self.told.lock().unwrap_or_else(|e| e.into_inner());
        let due = told.get(id).is_none_or(|t| now.saturating_sub(*t) >= TELL_AGAIN_AFTER_SECS);
        if due {
            told.insert(id.to_owned(), now);
        }
        due
    }
}

/// The file's length and SHA-256.
fn hash(file: &mut File) -> io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    let mut len = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        len += n as u64;
    }
    Ok((len, hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

/// Free space on the drive `path` (a file or folder) is on.
#[cfg(windows)]
fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let dir = if path.is_dir() { path } else { path.parent()? };
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: a zero-terminated path and one valid out pointer; the rest may be null.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
fn free_bytes(_: &Path) -> Option<u64> {
    Some(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::upload::new_id;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const SMALL: Limits = Limits { file: 100, friend: 150, friend_files: 4, all: 220, keep_free: 0 };

    /// (workspace, its usage folder)
    fn tmp(name: &str) -> (PathBuf, PathBuf) {
        let ws = std::env::temp_dir().join(format!("banada-uploads-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ws);
        fs::create_dir_all(ws.join("usage")).unwrap();
        (ws.clone(), ws.join("usage"))
    }

    fn start(name: &str, size: u64) -> Start {
        Start { upload: new_id(), batch: new_id(), name: name.into(), size, note: "hi".into() }
    }

    fn sha(bytes: &[u8]) -> Done {
        Done { sha256: Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect() }
    }

    fn send(r: &Receiver, id: &str, name: &str, bytes: &[u8]) -> Result<String, Refusal> {
        let s = start(name, bytes.len() as u64);
        let upload = s.upload.clone();
        r.start(id, s, 1)?;
        r.piece(id, &upload, 0, bytes)?;
        r.done(id, &upload, sha(bytes), 2)?;
        Ok(upload)
    }

    #[test]
    fn a_file_arrives_in_pieces_and_is_kept_under_the_friends_name() {
        let (ws, dir) = tmp("arrives");
        usage::set_label(&dir, A, "Josh").unwrap();
        let r = Receiver::new(dir.clone(), SMALL);
        let s = start("..\\clip.mp4", 10);
        let up = s.upload.clone();
        assert_eq!(r.start(A, s.clone(), 1), Ok(At { offset: 0, done: false }));
        assert_eq!(r.piece(A, &up, 0, b"01234"), Ok(At { offset: 5, done: false }));
        // The answer got lost: the same piece again, and a restart of the app.
        assert_eq!(r.piece(A, &up, 0, b"01234"), Ok(At { offset: 5, done: false }));
        assert_eq!(r.start(A, s.clone(), 1), Ok(At { offset: 5, done: false }));
        // A gap, too much, and someone else's hands are all refused.
        assert_eq!(r.piece(A, &up, 7, b"789"), Err(Refusal::Unknown));
        assert_eq!(r.piece(A, &up, 5, b"567890"), Err(Refusal::Unknown));
        assert_eq!(r.piece(B, &up, 5, b"56789"), Err(Refusal::Unknown));
        assert_eq!(r.start(B, s, 1), Err(Refusal::Unknown));
        assert_eq!(r.cancel(B, &up), Err(Refusal::Unknown));
        assert!(received(&dir).is_empty());
        assert_eq!(r.piece(A, &up, 5, b"56789"), Ok(At { offset: 10, done: false }));
        assert_eq!(r.done(A, &up, sha(b"0123456789"), 9), Ok(At { offset: 10, done: true }));
        assert_eq!(r.done(A, &up, sha(b"0123456789"), 9), Ok(At { offset: 10, done: true }));
        // Too late to cancel.
        assert_eq!(r.cancel(A, &up), Ok(At { offset: 0, done: true }));

        let list = batches(&dir);
        assert_eq!((list[0].who.as_str(), list[0].note.as_str(), list[0].files.len()), ("Josh", "hi", 1));
        let path = &list[0].files[0].path;
        assert_eq!(path, &ws.join("uploads").join("Josh").join("clip.mp4"));
        assert_eq!(fs::read(path).unwrap(), b"0123456789");
        #[cfg(windows)]
        assert!(fs::read_to_string(format!("{}:Zone.Identifier", path.display())).unwrap().contains("ZoneId=3"));
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn a_damaged_file_is_thrown_away() {
        let (ws, dir) = tmp("damaged");
        let r = Receiver::new(dir.clone(), SMALL);
        let s = start("a.txt", 3);
        let up = s.upload.clone();
        r.start(A, s, 1).unwrap();
        r.piece(A, &up, 0, b"abc").unwrap();
        assert_eq!(r.done(A, &up, sha(b"abd"), 2), Err(Refusal::Damaged));
        assert!(all(&dir).is_empty());
        assert_eq!(fs::read_dir(ws.join("uploads/unfinished")).unwrap().count(), 0);
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn limits_hold_and_free_up_again() {
        let (ws, dir) = tmp("limits");
        let r = Receiver::new(dir.clone(), SMALL);
        assert_eq!(r.start(A, start("big", 101), 1), Err(Refusal::TooBig));
        assert_eq!(r.start(A, start("x.lnk", 1), 1), Err(Refusal::Kind));
        let first = send(&r, A, "a", &[1; 100]).unwrap();
        // Unfinished files count in full.
        let half = start("b", 50);
        r.start(A, half.clone(), 1).unwrap();
        assert_eq!(r.start(A, start("c", 1), 1), Err(Refusal::FriendFull));
        assert_eq!(r.start(B, start("c", 71), 1), Err(Refusal::Full));
        r.cancel(A, &half.upload).unwrap();
        r.start(B, start("c", 71), 1).unwrap();
        delete(&dir, &first).unwrap();
        for n in 0..4 {
            send(&r, A, &n.to_string(), b"").unwrap();
        }
        assert_eq!(r.start(A, start("fifth", 0), 1), Err(Refusal::FriendFull));
        // The owner moved one away in Explorer: it no longer counts.
        fs::remove_file(&received(&dir)[0].path).unwrap();
        assert!(r.start(A, start("fifth", 0), 1).is_ok());
        let full = Receiver::new(dir, Limits { keep_free: u64::MAX, ..SMALL });
        assert_eq!(full.start(B, start("d", 1), 1), Err(Refusal::Full));
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn saving_never_replaces_and_takes_it_off_the_list() {
        let (ws, dir) = tmp("save");
        let r = Receiver::new(dir.clone(), SMALL);
        let one = send(&r, A, "a.txt", b"one").unwrap();
        let two = send(&r, A, "a.txt", b"two").unwrap();
        assert!(received(&dir).iter().any(|r| r.path.ends_with("a (1).txt")));
        let to = ws.join("mine");
        fs::create_dir_all(&to).unwrap();
        fs::write(to.join("a.txt"), b"old").unwrap();
        assert_eq!(save_to(&dir, &one, &to).unwrap(), to.join("a (1).txt"));
        assert_eq!(fs::read(to.join("a.txt")).unwrap(), b"old");
        assert_eq!(fs::read(to.join("a (1).txt")).unwrap(), b"one");
        mark_seen(&dir, std::slice::from_ref(&two)).unwrap();
        let left = received(&dir);
        assert!(left.len() == 1 && left[0].seen);
        delete(&dir, &two).unwrap();
        assert!(received(&dir).is_empty() && !ws.join("uploads").join("Friend aaaaaaaa").exists());
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn the_folder_can_be_changed_but_not_into_the_site() {
        let (ws, dir) = tmp("folder");
        fs::create_dir_all(ws.join("site/app")).unwrap();
        fs::create_dir_all(ws.join("other")).unwrap();
        let r = Receiver::new(dir.clone(), SMALL);
        send(&r, A, "a", b"1").unwrap();
        assert!(set_folder(&dir, &ws.join("site/app")).is_err());
        set_folder(&dir, &ws.join("other")).unwrap();
        send(&r, A, "b", b"2").unwrap();
        assert!(ws.join("other/Friend aaaaaaaa/b").is_file());
        assert_eq!(received(&dir).len(), 2);
        // Damaged settings: nothing is taken, rather than put elsewhere.
        fs::write(ws.join(SETTINGS), b"{").unwrap();
        assert_eq!(r.start(A, start("c", 1), 1), Err(Refusal::Full));
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn only_the_four_requests_are_understood() {
        assert_eq!(Ask::from_path("/upload/start"), Some(Ask::Start));
        assert_eq!(Ask::from_path(&format!("/upload/{A}/8388608")), Some(Ask::Piece(A.into(), 8_388_608)));
        assert_eq!(Ask::from_path(&format!("/upload/{A}/done")), Some(Ask::Done(A.into())));
        assert_eq!(Ask::from_path(&format!("/upload/{A}/cancel")), Some(Ask::Cancel(A.into())));
        let bad = ["/upload", "/upload/", "/upload/../start", "/upload/x/done"].map(str::to_owned);
        let worse = ["", "-1", "../x", "done/"].map(|end| format!("/upload/{A}/{end}"));
        for path in bad.iter().chain(&worse) {
            assert_eq!(Ask::from_path(path), None, "{path}");
        }
    }

    #[test]
    fn the_owner_hears_once_per_friend_for_a_while() {
        let r = Receiver::new(PathBuf::new(), SMALL);
        assert!(r.worth_telling(A, 1000) && !r.worth_telling(A, 1300) && r.worth_telling(B, 1300));
        assert!(r.worth_telling(A, 1600));
    }
}

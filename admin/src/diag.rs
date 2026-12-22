//! The activity logs friends' apps send by themselves (`POST /diag`, see the
//! client's `services::telemetry`): one text file per PC in `<usage>\diag\`,
//! never served. The owner can switch collecting off for everyone.
//!
//! The server is on the internet, so nothing here is trusted: ids and sizes
//! are checked, control characters removed, and both the files and their
//! number are capped. PCs that aren't let in yet (the ones whose sign-in may
//! be the problem) are kept apart, so they can't push out the friends'.

use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use banada_core::identity::is_valid_install_id;
use serde::Deserialize;

use crate::{inbox::Refused, server::ClientInfo};

/// Longest `/diag` body accepted.
pub const MAX_BYTES: usize = 128 * 1024;
const MAX_LINES: usize = 2000;
const MAX_LINE: usize = 500;
/// Past this a PC's file becomes `.log.1` (replacing the older one).
const MAX_FILE: u64 = 1024 * 1024;
/// PCs kept: those let in, and the others.
const MAX_PCS: usize = 100;
const MAX_STRANGERS: usize = 20;
/// A file nothing was added to for this long is deleted.
const KEEP: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// While this file is there, nothing is collected.
const OFF: &str = "off";

/// The folder, in the usage folder.
fn folder(usage: &Path) -> PathBuf {
    usage.join("diag")
}

pub fn collecting(usage: &Path) -> bool {
    !folder(usage).join(OFF).exists()
}

pub fn set_collecting(usage: &Path, yes: bool) -> std::io::Result<()> {
    let flag = folder(usage).join(OFF);
    if yes {
        match fs::remove_file(flag) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        fs::create_dir_all(folder(usage))?;
        fs::write(flag, "")
    }
}

#[derive(Deserialize)]
struct Body {
    lines: Vec<String>,
}

/// Store one batch. The answer tells the app whether to go on collecting.
pub fn accept(usage: &Path, client: Option<&ClientInfo>, let_in: bool, body: &[u8], now: u64) -> Result<String, Refused> {
    let client = client.ok_or(Refused::NoId)?;
    if !is_valid_install_id(&client.id) || body.len() > MAX_BYTES {
        return Err(Refused::Bad);
    }
    let body: Body = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
    let answer = |collect: bool| serde_json::json!({ "collect": collect }).to_string();
    if !collecting(usage) {
        return Ok(answer(false));
    }
    // An app with usage off sends nothing; one that does anyway isn't kept.
    if !client.usage || body.lines.is_empty() {
        return Ok(answer(true));
    }
    let (dir, most) = if let_in { (folder(usage), MAX_PCS) } else { (folder(usage).join("unknown"), MAX_STRANGERS) };
    fs::create_dir_all(&dir).map_err(|_| Refused::Full)?;
    let path = dir.join(format!("{}.log", client.id));
    if !path.exists() {
        make_room(&dir, most);
    }
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_FILE) {
        let _ = fs::rename(&path, path.with_extension("log.1"));
    }
    let version: String = client.version.as_deref().unwrap_or("?").chars().filter(|c| c.is_ascii_graphic()).take(32).collect();
    let mut text = format!("--- received {now} from Banada {version}\n");
    for line in body.lines.iter().take(MAX_LINES) {
        text.extend(line.chars().filter(|c| !c.is_control()).take(MAX_LINE));
        text.push('\n');
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&path).map_err(|_| Refused::Full)?;
    file.write_all(text.as_bytes()).map_err(|_| Refused::Full)?;
    Ok(answer(true))
}

/// The PCs' files in `dir` with when each was last added to, newest first.
fn files(dir: &Path) -> Vec<(String, PathBuf, SystemTime)> {
    let mut all: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let id = e.file_name().to_str()?.strip_suffix(".log")?.to_owned();
            is_valid_install_id(&id).then_some(())?;
            Some((id, path, e.metadata().ok()?.modified().ok()?))
        })
        .collect();
    all.sort_by_key(|f| std::cmp::Reverse(f.2));
    all
}

/// Before a new PC's first file: drop old ones and keep under `most`.
fn make_room(dir: &Path, most: usize) {
    for (n, (_, path, at)) in files(dir).into_iter().enumerate() {
        if n + 1 >= most || at.elapsed().is_ok_and(|age| age > KEEP) {
            let _ = fs::remove_file(path.with_extension("log.1"));
            let _ = fs::remove_file(path);
        }
    }
}

/// One PC's log, for the owner's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub id: String,
    /// Not let in (yet).
    pub unknown: bool,
    /// Seconds since 1970 (UTC).
    pub last: u64,
}

/// Every PC that has sent a log, newest first.
pub fn list(usage: &Path) -> Vec<Sent> {
    let of = |dir: PathBuf, unknown: bool| {
        files(&dir).into_iter().map(move |(id, _, at)| Sent {
            id,
            unknown,
            last: at.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
        })
    };
    let mut all: Vec<Sent> = of(folder(usage), false).chain(of(folder(usage).join("unknown"), true)).collect();
    all.sort_by_key(|p| std::cmp::Reverse(p.last));
    all
}

/// The last `most` bytes (whole lines) of a PC's log.
pub fn tail(usage: &Path, pc: &Sent, most: u64) -> String {
    if !is_valid_install_id(&pc.id) {
        return String::new();
    }
    let mut dir = folder(usage);
    if pc.unknown {
        dir = dir.join("unknown");
    }
    let Ok(mut file) = fs::File::open(dir.join(format!("{}.log", pc.id))) else { return String::new() };
    let len = file.metadata().map_or(0, |m| m.len());
    let _ = file.seek(SeekFrom::Start(len.saturating_sub(most)));
    let mut bytes = Vec::new();
    let _ = file.take(most).read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes);
    match text.split_once('\n') {
        Some((_, rest)) if len > most => rest.to_owned(),
        _ => text.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-diag-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn client(n: usize) -> ClientInfo {
        ClientInfo { id: format!("{n:032x}"), version: Some("0.31.0".into()), usage: true }
    }

    #[test]
    fn a_batch_is_stored_cleaned_and_read_back() {
        let dir = scratch("store");
        let body = br#"{"lines":["10:00 INFO hello\u0007 there","10:01 ERROR no"]}"#;
        assert_eq!(accept(&dir, Some(&client(1)), true, body, 7).unwrap(), r#"{"collect":true}"#);
        let all = list(&dir);
        assert_eq!((all.len(), all[0].unknown), (1, false));
        assert_eq!(tail(&dir, &all[0], 1000), "--- received 7 from Banada 0.31.0\n10:00 INFO hello there\n10:01 ERROR no\n");
        assert_eq!(tail(&dir, &all[0], 20), "10:01 ERROR no\n");
        assert_eq!(accept(&dir, Some(&client(1)), true, b"nonsense", 8), Err(Refused::Bad));
        assert_eq!(accept(&dir, None, true, body, 8), Err(Refused::NoId));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn switched_off_nothing_is_kept() {
        let dir = scratch("off");
        set_collecting(&dir, false).unwrap();
        assert!(!collecting(&dir));
        assert_eq!(accept(&dir, Some(&client(1)), true, br#"{"lines":["a"]}"#, 1).unwrap(), r#"{"collect":false}"#);
        assert!(list(&dir).is_empty());
        set_collecting(&dir, true).unwrap();
        set_collecting(&dir, true).unwrap();
        assert!(collecting(&dir));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn strangers_cant_push_out_friends() {
        let dir = scratch("full");
        accept(&dir, Some(&client(0)), true, br#"{"lines":["friend"]}"#, 1).unwrap();
        for n in 1..MAX_STRANGERS + 5 {
            accept(&dir, Some(&client(n)), false, br#"{"lines":["x"]}"#, 1).unwrap();
        }
        let all = list(&dir);
        assert_eq!(all.iter().filter(|p| p.unknown).count(), MAX_STRANGERS);
        assert_eq!(all.iter().filter(|p| !p.unknown).count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}

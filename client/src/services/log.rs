//! A small log file, `<data>\logs\banada.log`, so a friend can send it when
//! something goes wrong. One line per event; when the file passes
//! `MAX_BYTES` it becomes `banada.log.1` (replacing the older one) and a new
//! file starts, so the logs never take more than about 2 MB.
//!
//! Log what happened, not people's files: no full paths of the player's
//! game or documents folders beyond what a message already shows them.
//! Logging never fails loudly: if the file can't be written, the line is
//! dropped (the app must work on a read-only portable stick too).

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

const MAX_BYTES: u64 = 1024 * 1024;
const FILE_NAME: &str = "banada.log";

struct Log {
    dir: PathBuf,
    file: Option<File>,
    written: u64,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);
/// The last few errors, for "Copy diagnostics".
static RECENT: Mutex<Vec<String>> = Mutex::new(Vec::new());
const RECENT_MAX: usize = 5;

/// The last few errors logged, oldest first, with their time.
pub fn recent_errors() -> Vec<String> {
    RECENT.lock().map(|r| r.clone()).unwrap_or_default()
}

/// Start logging into `dir`. Called once at startup.
pub fn init(dir: &Path) {
    let mut log = Log {
        dir: dir.to_path_buf(),
        file: None,
        written: 0,
    };
    log.open();
    if let Ok(mut slot) = LOG.lock() {
        *slot = Some(log);
    }
}

pub fn info(message: impl AsRef<str>) {
    write("INFO", message.as_ref());
}

pub fn error(message: impl AsRef<str>) {
    remember(message.as_ref());
    write("ERROR", message.as_ref());
}

/// An error that names the player's own files: kept in this PC's log (and in
/// diagnostics they send themselves), never in what is sent by itself.
pub fn error_local(message: impl AsRef<str>) {
    remember(message.as_ref());
    write_file("ERROR", message.as_ref());
}

/// The same for a line that isn't a problem.
#[cfg_attr(not(windows), allow(dead_code))] // the desktop buddy is Windows only
pub fn info_local(message: impl AsRef<str>) {
    write_file("INFO", message.as_ref());
}

fn remember(message: &str) {
    if let Ok(mut recent) = RECENT.lock() {
        if recent.len() == RECENT_MAX {
            recent.remove(0);
        }
        recent.push(format!(
            "{} {}",
            super::local_timestamp(),
            message.replace(['\r', '\n'], " ")
        ));
    }
}

fn write(level: &str, message: &str) {
    super::telemetry::record(level, message);
    write_file(level, message);
}

fn write_file(level: &str, message: &str) {
    // In debug builds, also show it in the console.
    #[cfg(debug_assertions)]
    eprintln!("[{level}] {message}");
    let Ok(mut slot) = LOG.lock() else { return };
    let Some(log) = slot.as_mut() else { return };
    // One event per line, whatever the message holds.
    let line = format!(
        "{} {level} {}\r\n",
        super::local_timestamp(),
        message.replace(['\r', '\n'], " ")
    );
    if log.written + line.len() as u64 > MAX_BYTES {
        log.rotate();
    }
    if let Some(file) = log.file.as_mut() {
        if file.write_all(line.as_bytes()).is_ok() {
            log.written += line.len() as u64;
        }
    }
}

impl Log {
    fn path(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    fn open(&mut self) {
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path())
            .ok();
        self.written = self
            .file
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .map_or(0, |m| m.len());
        if self.written > MAX_BYTES {
            self.rotate();
        }
    }

    /// banada.log -> banada.log.1, then start a fresh banada.log.
    fn rotate(&mut self) {
        self.file = None; // close it first: Windows won't rename an open file
        let old = self.dir.join(format!("{FILE_NAME}.1"));
        let _ = fs::remove_file(&old);
        let _ = fs::rename(self.path(), &old);
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path())
            .ok();
        self.written = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_past_the_cap() {
        let dir = std::env::temp_dir().join(format!("banada-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut log = Log {
            dir: dir.clone(),
            file: None,
            written: 0,
        };
        log.open();
        log.file.as_mut().unwrap().write_all(b"old\r\n").unwrap();
        log.rotate();
        assert_eq!(
            fs::read_to_string(dir.join("banada.log.1")).unwrap(),
            "old\r\n"
        );
        assert_eq!(fs::metadata(dir.join("banada.log")).unwrap().len(), 0);
        log.file = None;
        fs::remove_dir_all(&dir).unwrap();
    }
}

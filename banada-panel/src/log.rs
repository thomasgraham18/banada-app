//! The app's log file: `<settings folder>\logs\banada-panel.log`
//! (`%APPDATA%\banada-panel\logs`). One line per event: the server starting and
//! stopping, what the owner changed, what failed and why. Past 1 MB it
//! becomes `banada-panel.log.1` and a new file starts. Logging never fails loudly.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 1024 * 1024;
const FILE_NAME: &str = "banada-panel.log";

static LOG: Mutex<Option<(PathBuf, Option<File>, u64)>> = Mutex::new(None);

/// The folder the log is kept in.
pub fn dir() -> Option<PathBuf> {
    crate::config::dir().map(|d| d.join("logs"))
}

/// Start logging. Called once at startup.
pub fn init() {
    let Some(dir) = dir() else { return };
    let (file, written) = open(&dir);
    if let Ok(mut slot) = LOG.lock() {
        *slot = Some((dir, file, written));
    }
}

pub fn info(message: impl AsRef<str>) {
    write("INFO", message.as_ref());
}

pub fn error(message: impl AsRef<str>) {
    write("ERROR", message.as_ref());
}

fn open(dir: &Path) -> (Option<File>, u64) {
    if fs::create_dir_all(dir).is_err() {
        return (None, 0);
    }
    let file = OpenOptions::new().create(true).append(true).open(dir.join(FILE_NAME)).ok();
    let written = file.as_ref().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len());
    (file, written)
}

fn write(level: &str, message: &str) {
    #[cfg(debug_assertions)]
    eprintln!("[{level}] {message}");
    let Ok(mut slot) = LOG.lock() else { return };
    let Some((dir, file, written)) = slot.as_mut() else { return };
    let line = format!("{} {level} {}\r\n", timestamp(), message.replace(['\r', '\n'], " "));
    if *written + line.len() as u64 > MAX_BYTES {
        *file = None; // Windows won't rename an open file
        let old = dir.join(format!("{FILE_NAME}.1"));
        let _ = fs::remove_file(&old);
        let _ = fs::rename(dir.join(FILE_NAME), &old);
        (*file, *written) = open(dir);
    }
    if let Some(f) = file.as_mut() {
        if f.write_all(line.as_bytes()).is_ok() {
            *written += line.len() as u64;
        }
    }
}

/// UTC "YYYY-MM-DD HH:MM:SS".
fn timestamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn timestamps_look_like_dates() {
        let t = super::timestamp();
        assert_eq!(t.len(), 19, "{t}");
        assert!(t.starts_with("20"), "{t}");
    }
}

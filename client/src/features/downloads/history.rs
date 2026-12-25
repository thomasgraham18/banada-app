//! Finished downloads, kept between launches in `downloads.json` in the
//! app's data folder, so the player can find them again ("Show in folder").
//!
//! Only a short list (the newest `KEEP`). A file that can't be read just
//! means an empty list; it's rewritten on the next finished download. One
//! written by a newer Banada is left alone (shown empty, never saved over).
//! Saving happens on a background thread so the UI never waits on the disk.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    thread,
};

use serde::{Deserialize, Serialize};

const FILE: &str = "downloads.json";
const SCHEMA_VERSION: u32 = 1;
/// How many entries are kept.
pub const KEEP: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The pack's id in the catalog (empty in entries from before it was
    /// kept; those are matched by name).
    #[serde(default)]
    pub pack_id: String,
    /// The pack's name, e.g. "Example Toolkit".
    pub pack: String,
    pub version: String,
    /// What was downloaded: "Whole pack", a file or folder name, "3 items".
    pub what: String,
    /// Where it went (one path per pick).
    pub paths: Vec<PathBuf>,
    pub bytes: u64,
    /// Local time, "YYYY-MM-DD HH:MM:SS".
    pub when: String,
    /// "key@stamp" of each thing fetched, in the order of `paths` (see
    /// `thing`; empty in entries from before it was kept).
    #[serde(default)]
    pub got: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct FileFormat {
    schema_version: u32,
    /// Newest first.
    entries: Vec<Entry>,
}

pub struct History {
    /// Newest first.
    entries: Vec<Entry>,
    saver: Option<Sender<Vec<Entry>>>,
}

impl History {
    /// Load from `dir` (no folder: an in-memory list only).
    pub fn open(dir: Option<PathBuf>) -> History {
        let loaded = dir.as_deref().map(load);
        let newer = matches!(loaded, Some(Loaded::Newer));
        let entries = match loaded {
            Some(Loaded::Entries(entries)) => entries,
            _ => Vec::new(),
        };
        let saver = dir.filter(|_| !newer).map(|dir| {
            let (tx, rx) = mpsc::channel::<Vec<Entry>>();
            thread::spawn(move || {
                while let Ok(mut entries) = rx.recv() {
                    // Only the newest snapshot matters.
                    while let Ok(newer) = rx.try_recv() {
                        entries = newer;
                    }
                    if let Err(e) = save(&dir, &entries) {
                        crate::services::log::error(format!("downloads: couldn't save the history: {e}"));
                    }
                }
            });
            tx
        });
        History { entries, saver }
    }

    #[cfg(test)]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The newest version of a pack the player downloaded (any part of),
    /// if it's in the history.
    pub fn newest_version(&self, pack_id: &str, pack_name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.pack_id == pack_id || (e.pack_id.is_empty() && e.pack == pack_name))
            .map(|e| e.version.as_str())
    }

    /// Where the newest copy of a thing with these contents went, if it is
    /// still there.
    pub fn saved(&self, key: &str, stamp: &str) -> Option<&Path> {
        let said = format!("{key}@{stamp}");
        self.entries
            .iter()
            .flat_map(|e| e.got.iter().zip(&e.paths))
            .find(|(got, path)| **got == said && path.exists())
            .map(|(_, path)| path.as_path())
    }

    /// The stamp the thing had when it was last fetched.
    pub fn last_stamp(&self, key: &str) -> Option<&str> {
        self.entries.iter().flat_map(|e| &e.got).find_map(|got| {
            let (of, stamp) = got.rsplit_once('@')?;
            (of == key).then_some(stamp)
        })
    }

    /// An entry from before things were kept one by one, that fetched
    /// something called `name` from this pack.
    pub fn old_copy(&self, pack_id: &str, pack_name: &str, name: &str) -> Option<(&str, &Path)> {
        self.entries
            .iter()
            .filter(|e| e.got.is_empty() && (e.pack_id == pack_id || (e.pack_id.is_empty() && e.pack == pack_name)))
            .flat_map(|e| e.paths.iter().map(move |p| (e.version.as_str(), p.as_path())))
            .find(|(_, path)| path.file_name().is_some_and(|f| f.to_string_lossy() == name))
    }

    pub fn add(&mut self, entry: Entry) {
        self.entries.insert(0, entry);
        self.entries.truncate(KEEP);
        self.save();
    }

    fn save(&self) {
        if let Some(tx) = &self.saver {
            let _ = tx.send(self.entries.clone());
        }
    }
}

enum Loaded {
    Entries(Vec<Entry>),
    /// Written by a newer version: don't touch it.
    Newer,
}

fn load(dir: &Path) -> Loaded {
    let Ok(bytes) = fs::read(dir.join(FILE)) else { return Loaded::Entries(Vec::new()) };
    #[derive(Deserialize)]
    struct Version {
        schema_version: u32,
    }
    if serde_json::from_slice::<Version>(&bytes).is_ok_and(|v| v.schema_version > SCHEMA_VERSION) {
        return Loaded::Newer;
    }
    match serde_json::from_slice::<FileFormat>(&bytes) {
        Ok(f) => {
            let mut entries = f.entries;
            entries.truncate(KEEP);
            Loaded::Entries(entries)
        }
        Err(_) => Loaded::Entries(Vec::new()),
    }
}

#[cfg(test)]
fn load_entries(dir: &Path) -> Vec<Entry> {
    match load(dir) {
        Loaded::Entries(e) => e,
        Loaded::Newer => Vec::new(),
    }
}

fn save(dir: &Path, entries: &[Entry]) -> std::io::Result<()> {
    let body = FileFormat {
        schema_version: SCHEMA_VERSION,
        entries: entries.to_vec(),
    };
    let json = serde_json::to_vec_pretty(&body).map_err(std::io::Error::other)?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    fs::write(&tmp, json)?;
    fs::rename(&tmp, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn entry(n: usize) -> Entry {
        Entry {
            pack_id: format!("pack-{n}"),
            pack: format!("Pack {n}"),
            version: "1.0.0".into(),
            what: "Whole pack".into(),
            paths: vec![PathBuf::from(format!(r"C:\Downloads\Pack {n}"))],
            bytes: 10,
            when: "2026-12-17 22:00:00".into(),
            got: Vec::new(),
        }
    }

    #[test]
    fn keeps_the_newest_and_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("banada-history-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut h = History::open(Some(dir.clone()));
        assert!(h.entries().is_empty());
        for n in 0..(KEEP + 3) {
            h.add(entry(n));
        }
        assert_eq!(h.entries().len(), KEEP);
        assert_eq!(h.entries()[0].pack, format!("Pack {}", KEEP + 2));
        drop(h);
        // The saver thread writes shortly after.
        let start = Instant::now();
        loop {
            let again = load_entries(&dir);
            if again.len() == KEEP && again[0].pack == format!("Pack {}", KEEP + 2) {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "history wasn't saved");
            thread::sleep(Duration::from_millis(10));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_newest_downloaded_version_counts_and_old_entries_match_by_name() {
        let mut h = History::open(None);
        let mut old = entry(1);
        old.pack_id.clear(); // written before ids were kept
        old.version = "1.0.0".into();
        h.add(old);
        assert_eq!(h.newest_version("pack-1", "Pack 1"), Some("1.0.0"));
        let mut newer = entry(1);
        newer.version = "1.2.0".into();
        h.add(newer);
        h.add(entry(2));
        assert_eq!(h.newest_version("pack-1", "Pack 1"), Some("1.2.0"));
        assert_eq!(h.newest_version("pack-3", "Pack 3"), None);
    }

    #[test]
    fn a_damaged_file_reads_as_empty_and_a_newer_one_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("banada-history-bad-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), b"not json").unwrap();
        assert!(load_entries(&dir).is_empty());
        let newer = br#"{"schema_version": 9, "entries": [], "more": 1}"#;
        fs::write(dir.join(FILE), newer).unwrap();
        assert!(matches!(load(&dir), Loaded::Newer));
        let mut h = History::open(Some(dir.clone()));
        assert!(h.entries().is_empty());
        h.add(entry(1));
        thread::sleep(Duration::from_millis(50));
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), newer, "left alone");
        let _ = fs::remove_dir_all(&dir);
    }
}

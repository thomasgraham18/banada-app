//! The files on the Send files page: picked and not sent yet, then the last
//! ones sent. Kept in `sent.json` in the app's data folder, so a file that
//! was cut off carries on after a restart (its `upload` id is what the site
//! knows it by).

use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use banada_core::upload::{clean_file_name, is_refused_kind, new_id, MAX_FILE_BYTES};
use serde::{Deserialize, Serialize};

const FILE: &str = "sent.json";
/// How many sent files are listed.
const KEEP_SENT: usize = 30;
/// How many files a folder can hold: more is a drive dropped by mistake, and
/// counting it would hold the window still.
const MAX_IN_FOLDER: usize = 5_000;
/// How many can wait to be sent (the site takes no more than this either).
const MAX_WAITING: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub upload: String,
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    /// When the file was last changed, to notice that it isn't the same any more.
    changed: u64,
    /// Local time it had arrived; `None` while it still has to be sent.
    #[serde(default)]
    pub sent: Option<String>,
    /// Why the last try failed.
    #[serde(default)]
    pub problem: Option<String>,
    /// A folder: it goes as one ZIP, packed as it is sent.
    #[serde(default)]
    pub folder: bool,
}

#[derive(Default)]
pub struct Outbox {
    items: Vec<Item>,
    dir: Option<PathBuf>,
}

fn changed_at(m: &fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// Size and time of a plain file, or of all a folder sends and the newest
/// change in it.
fn look(path: &Path) -> Option<(u64, u64)> {
    let m = fs::metadata(path).ok()?;
    if m.is_file() {
        return Some((m.len(), changed_at(&m)));
    }
    let files = inside(path)?;
    Some(files.iter().fold((0, changed_at(&m)), |(size, newest), f| (size + f.size, newest.max(f.changed))))
}

pub struct Inside {
    /// Its path below the folder, with `/` between the parts.
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    changed: u64,
}

/// What a folder sends, in a fixed order, so that packing it again gives the
/// same ZIP and a cut off send carries on. Links are not followed, and the
/// kinds that can't be sent alone are left out. `None`: it can't be read, or
/// holds more than `MAX_IN_FOLDER`.
pub fn inside(folder: &Path) -> Option<Vec<Inside>> {
    let mut found = Vec::new();
    let mut open = vec![(folder.to_path_buf(), String::new())];
    while let Some((dir, below)) = open.pop() {
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let kind = entry.file_type().ok()?;
            let own = entry.file_name().to_string_lossy().into_owned();
            let name = format!("{below}{own}");
            if kind.is_dir() {
                open.push((entry.path(), format!("{name}/")));
            } else if kind.is_file() && !is_refused_kind(&own) {
                let m = entry.metadata().ok()?;
                found.push(Inside { name, path: entry.path(), size: m.len(), changed: changed_at(&m) });
            }
            if found.len() + open.len() > MAX_IN_FOLDER {
                return None;
            }
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Some(found)
}

impl Outbox {
    /// Load from `dir` (no folder: only in memory). A file that can't be
    /// read just means an empty list.
    pub fn open(dir: Option<PathBuf>) -> Outbox {
        let items = dir
            .as_ref()
            .and_then(|d| fs::read(d.join(FILE)).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Outbox { items, dir }
    }

    fn save(&self) {
        let Some(dir) = &self.dir else { return };
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(dir)?;
            let tmp = dir.join(format!("{FILE}.tmp"));
            fs::write(&tmp, serde_json::to_vec(&self.items).map_err(std::io::Error::other)?)?;
            fs::rename(&tmp, dir.join(FILE))
        };
        if let Err(e) = write() {
            crate::services::log::error(format!("send files: couldn't save the list: {e}"));
        }
    }

    /// Oldest first.
    pub fn waiting(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| i.sent.is_none())
    }

    /// Newest first.
    pub fn sent(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().rev().filter(|i| i.sent.is_some())
    }

    /// Add picked or dropped files. Returns why one wasn't added.
    pub fn add(&mut self, paths: Vec<PathBuf>) -> Option<String> {
        let mut problem = None;
        for path in paths {
            let shown = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if self.waiting().any(|i| i.path == path) {
                continue;
            }
            let folder = path.is_dir();
            let why = match (look(&path), clean_file_name(&shown)) {
                (None, _) if folder => "couldn't be read, or has more than 5,000 things in it.",
                (None, _) | (_, None) => "couldn't be read.",
                (Some((0, _)), _) if folder => "has nothing in it to send.",
                (Some((size, _)), _) if size > MAX_FILE_BYTES && folder => "is too big. A folder can be up to 2 GB.",
                (Some((size, _)), _) if size > MAX_FILE_BYTES => "is too big. A file can be up to 2 GB.",
                (_, Some(name)) if !folder && is_refused_kind(&name) => "is a shortcut or a Windows settings file, and those can't be sent.",
                _ if self.waiting().count() >= MAX_WAITING => "wasn't added: send these first.",
                (Some((size, changed)), Some(name)) => {
                    self.items.push(Item { upload: new_id(), path, name, size, changed, sent: None, problem: None, folder });
                    continue;
                }
            };
            problem = Some(format!("{shown} {why}"));
        }
        self.save();
        problem
    }

    pub fn remove(&mut self, upload: &str) {
        self.items.retain(|i| i.upload != upload);
        self.save();
    }

    pub fn clear_sent(&mut self) {
        self.items.retain(|i| i.sent.is_none());
        self.save();
    }

    /// What to send now. A file that was changed since it was picked starts
    /// over as a new upload.
    pub fn take_stock(&mut self) -> Vec<Item> {
        for item in self.items.iter_mut().filter(|i| i.sent.is_none()) {
            item.problem = None;
            if let Some((size, changed)) = look(&item.path).filter(|now| *now != (item.size, item.changed)) {
                (item.size, item.changed, item.upload) = (size, changed, new_id());
            }
        }
        self.save();
        self.waiting().cloned().collect()
    }

    pub fn arrived(&mut self, upload: &str, when: String) {
        if let Some(i) = self.items.iter().position(|i| i.upload == upload) {
            // To the end: the newest sent.
            let mut item = self.items.remove(i);
            item.sent = Some(when);
            item.problem = None;
            self.items.push(item);
        }
        let mut extra = self.sent().count().saturating_sub(KEEP_SENT);
        self.items.retain(|i| {
            let drop = i.sent.is_some() && extra > 0;
            extra -= usize::from(drop);
            !drop
        });
        self.save();
    }

    /// `over`: the next try starts from nothing.
    pub fn failed(&mut self, upload: &str, problem: Option<String>, over: bool) {
        if let Some(item) = self.items.iter_mut().find(|i| i.upload == upload) {
            item.problem = problem;
            if over {
                item.upload = new_id();
            }
        }
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_off_file_keeps_its_id_over_a_restart_until_it_changes() {
        let dir = std::env::temp_dir().join(format!("banada-outbox-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("folder")).unwrap();
        let (a, b) = (dir.join("a.txt"), dir.join("b.txt"));
        fs::write(&a, b"one").unwrap();
        fs::write(&b, b"two").unwrap();
        fs::write(dir.join("x.lnk"), b"").unwrap();
        let mut o = Outbox::open(Some(dir.clone()));
        assert_eq!(o.add(vec![a.clone(), b, a.clone()]), None);
        assert!(o.add(vec![dir.join("folder")]).unwrap().contains("nothing in it"));
        assert!(o.add(vec![dir.join("x.lnk")]).unwrap().contains("shortcut"));
        assert!(o.add(vec![dir.join("gone")]).is_some());
        let ids: Vec<String> = o.take_stock().into_iter().map(|i| i.upload).collect();
        assert_eq!(ids.len(), 2);
        o.failed(&ids[0], Some("no luck".into()), false);
        o.arrived(&ids[1], "now".into());

        let mut o = Outbox::open(Some(dir.clone()));
        assert_eq!(o.sent().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["b.txt"]);
        assert_eq!(o.waiting().next().unwrap().problem.as_deref(), Some("no luck"));
        assert_eq!(o.take_stock()[0].upload, ids[0], "carries on");
        fs::write(&a, b"longer now").unwrap();
        let again = o.take_stock();
        assert!(again[0].upload != ids[0] && again[0].size == 10);
        o.failed(&again[0].upload, None, true);
        assert_ne!(o.waiting().next().unwrap().upload, again[0].upload);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_waits_as_one_thing_with_the_size_of_what_it_sends() {
        let dir = std::env::temp_dir().join(format!("banada-outbox-folder-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let shots = dir.join("screenshots");
        fs::create_dir_all(shots.join("old")).unwrap();
        fs::write(shots.join("b.png"), b"four").unwrap();
        fs::write(shots.join("old").join("a.png"), b"three").unwrap();
        fs::write(shots.join("away.lnk"), b"a shortcut").unwrap();
        let mut o = Outbox::open(None);
        assert_eq!(o.add(vec![shots.clone()]), None);
        let item = o.waiting().next().unwrap().clone();
        assert_eq!((item.name.as_str(), item.size, item.folder), ("screenshots", 9, true));
        assert_eq!(inside(&shots).unwrap().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["b.png", "old/a.png"]);
        fs::write(shots.join("c.png"), b"more").unwrap();
        let again = o.take_stock();
        assert!(again[0].upload != item.upload && again[0].size == 13, "a changed folder starts over");
        let _ = fs::remove_dir_all(dir);
    }
}

//! Who may get packs: the owner's list of approved install ids.
//!
//! The site is on the internet and its address is public, so without this
//! anyone could list and download every pack. With access control on, the
//! server hands the pack list, manifests, their signatures and pack files
//! only to requests whose `X-Banada-Id` is on the list. The app-update feed,
//! the installers and the old `games.json` stub stay open, so a new friend
//! can install Banada, and an app with an unapproved id can still update.
//!
//! Why an id is enough: each install makes 128 random bits on the friend's
//! PC and sends them only over HTTPS to Banada's own site, so reading the
//! (public) code tells nobody an id. A friend could still hand theirs on,
//! like any password; the Usage page shows where each id is used from.
//!
//! Stored as `approved.json` in the usage folder (beside `site\`, never
//! served). No file, or `"on": false`: everyone gets packs, as before.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use banada_core::identity::is_valid_install_id;
use serde::{Deserialize, Serialize};

const FILE: &str = "approved.json";

/// The owner's settings: whether access control is on, and the approved ids.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    /// Only approved ids get packs.
    #[serde(default)]
    pub on: bool,
    /// Approved install ids (32 hex digits each).
    #[serde(default)]
    pub ids: BTreeSet<String>,
}

impl Access {
    /// Read `approved.json` from the usage folder `dir`. Missing = off.
    /// Unreadable while it exists = on with nobody approved: a damaged file
    /// must not quietly open the site to everyone.
    pub fn load(dir: &Path) -> Access {
        match fs::read(dir.join(FILE)) {
            Ok(bytes) => serde_json::from_slice::<Access>(&bytes)
                .map(|mut a| {
                    a.ids.retain(|id| is_valid_install_id(id));
                    a
                })
                .unwrap_or(Access { on: true, ids: BTreeSet::new() }),
            Err(_) => Access::default(),
        }
    }

    /// Write it (temp file, then rename, so a crash can't leave half a file).
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        fs::rename(&tmp, dir.join(FILE))
    }

    /// May a request with this id (from its headers) get packs?
    pub fn allows(&self, id: Option<&str>) -> bool {
        !self.on || id.is_some_and(|id| self.ids.contains(id))
    }

    pub fn is_approved(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    /// Approve or un-approve `id`. Refuses anything that isn't an install id.
    pub fn set_approved(&mut self, id: &str, approved: bool) -> std::io::Result<()> {
        if !is_valid_install_id(id) {
            return Err(std::io::Error::other("not an install id"));
        }
        if approved {
            self.ids.insert(id.to_owned());
        } else {
            self.ids.remove(id);
        }
        Ok(())
    }
}

/// The server's copy of `approved.json`, read again whenever the file
/// changes, so the admin tool's changes apply at once without a restart.
pub struct Cached {
    path: PathBuf,
    dir: PathBuf,
    /// (the file's modified time when read, what it said).
    state: Mutex<(Option<SystemTime>, Access)>,
}

impl Cached {
    pub fn new(dir: impl Into<PathBuf>) -> Cached {
        let dir = dir.into();
        let access = Access::load(&dir);
        let stamp = modified(&dir.join(FILE));
        Cached { path: dir.join(FILE), dir, state: Mutex::new((stamp, access)) }
    }

    /// The current settings (one `stat` per call; a re-read only on change).
    pub fn get(&self) -> Access {
        let stamp = modified(&self.path);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.0 != stamp {
            *state = (stamp, Access::load(&self.dir));
        }
        state.1.clone()
    }

    /// Shortcut for `get().allows(id)` without cloning the list.
    pub fn allows(&self, id: Option<&str>) -> bool {
        let stamp = modified(&self.path);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.0 != stamp {
            *state = (stamp, Access::load(&self.dir));
        }
        state.1.allows(id)
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-access-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn off_lets_everyone_in_and_on_only_the_approved() {
        let dir = tmp("rules");
        let mut access = Access::load(&dir);
        assert!(!access.on && access.allows(None));
        access.on = true;
        access.set_approved(A, true).unwrap();
        assert!(access.set_approved("not-an-id", true).is_err());
        access.save(&dir).unwrap();
        let access = Access::load(&dir);
        assert!(access.allows(Some(A)));
        assert!(!access.allows(Some(B)));
        assert!(!access.allows(None));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_file_keeps_the_site_closed() {
        let dir = tmp("damaged");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), b"{ not json").unwrap();
        let access = Access::load(&dir);
        assert!(access.on && !access.allows(Some(A)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_server_copy_follows_the_file() {
        let dir = tmp("cached");
        let cached = Cached::new(&dir);
        assert!(cached.allows(Some(A)));
        let mut access = Access { on: true, ..Access::default() };
        access.save(&dir).unwrap();
        assert!(!cached.allows(Some(A)));
        // A new modified time even on file systems with coarse clocks.
        std::thread::sleep(std::time::Duration::from_millis(20));
        access.set_approved(A, true).unwrap();
        access.save(&dir).unwrap();
        let file = fs::File::options().write(true).open(dir.join(FILE)).unwrap();
        file.set_modified(SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        assert!(cached.allows(Some(A)));
        let _ = fs::remove_dir_all(&dir);
    }
}

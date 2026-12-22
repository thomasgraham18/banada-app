//! The owner's choice of which games are open (`banada_core::open_games`), and
//! who may play the closed ones ahead: the owner's PCs (`private`) and the
//! testers named here.
//!
//! Stored as `open_games.json` in the usage folder (never served), written by
//! Banada Admin and read again by the site when it changes, so that opening a
//! game needs no release. A missing file means the first choice; a damaged one
//! keeps what was last read.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use banada_core::{
    gamenight_result::NightGame,
    open_games::{held, open_at_first, Closed},
};
use serde::{Deserialize, Serialize};

use crate::private;

const FILE: &str = "open_games.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// The games open to every friend.
    #[serde(default = "open_at_first")]
    pub open: BTreeSet<NightGame>,
    /// Friends who play the closed ones too, by their key on this site.
    #[serde(default)]
    pub testers: BTreeSet<String>,
}

impl Default for Choice {
    fn default() -> Self {
        Choice { open: open_at_first(), testers: BTreeSet::new() }
    }
}

impl Choice {
    /// A damaged file is an error, so that Admin never writes over it blindly.
    pub fn read(dir: &Path) -> Result<Choice, String> {
        match fs::read(dir.join(FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{FILE} is damaged ({e})")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Choice::default()),
            Err(e) => Err(format!("{FILE} couldn't be read ({e})")),
        }
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        fs::rename(&tmp, dir.join(FILE))
    }
}

/// Every game open, for tests about something else.
#[cfg(test)]
pub(crate) fn open_all(dir: &Path) {
    Choice { open: banada_core::open_games::HOLDABLE.into(), testers: BTreeSet::new() }.save(dir).unwrap();
}

/// The site's copy.
pub struct Gate {
    dir: PathBuf,
    stamp: Option<SystemTime>,
    choice: Choice,
    owner: private::Cached,
}

impl Gate {
    pub fn open(dir: &Path) -> Gate {
        let mut gate = Gate { dir: dir.to_owned(), stamp: None, choice: Choice::default(), owner: private::Cached::new(dir) };
        gate.changed();
        gate
    }

    /// Read the file again if it changed. `true`: the choice is different.
    pub fn changed(&mut self) -> bool {
        let stamp = fs::metadata(self.dir.join(FILE)).and_then(|m| m.modified()).ok();
        if stamp.is_some() && stamp == self.stamp {
            return false;
        }
        let Ok(choice) = Choice::read(&self.dir) else { return false };
        self.stamp = stamp;
        let changed = choice != self.choice;
        self.choice = choice;
        changed
    }

    /// Closed to every friend who isn't the owner or a tester.
    pub fn held(&self) -> BTreeSet<NightGame> {
        held(&self.choice.open)
    }

    pub fn is_held(&self, game: NightGame) -> bool {
        self.held().contains(&game)
    }

    /// What `key`, on the PC `pc`, is told.
    pub fn closed_to(&self, key: &str, pc: &str) -> Closed {
        let held = self.held();
        let ahead = self.owner.get().is_owner(Some(pc)) || self.choice.testers.contains(key) || self.choice.testers.contains(pc);
        if ahead {
            Closed { held: BTreeSet::new(), early: held }
        } else {
            Closed { held, early: BTreeSet::new() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owner_and_testers_get_ahead_and_a_change_is_noticed() {
        let dir = std::env::temp_dir().join(format!("banada-open-games-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (me, them) = ("a".repeat(32), "b".repeat(32));
        private::Owner { pcs: [me.clone()].into(), ..Default::default() }.save(&dir).unwrap();
        let mut gate = Gate::open(&dir);
        assert!(gate.closed_to("them", &them).held.contains(&NightGame::Dice));
        assert!(gate.closed_to("me", &me).held.is_empty());
        let mut choice = Choice::default();
        choice.open.insert(NightGame::Dice);
        choice.testers.insert("josh".into());
        choice.save(&dir).unwrap();
        assert!(gate.changed());
        assert!(!gate.is_held(NightGame::Dice));
        assert!(gate.closed_to("josh", &them).early.contains(&NightGame::Cards));
        // A damaged file keeps the last choice.
        fs::write(dir.join(FILE), b"{ no").unwrap();
        gate.stamp = None;
        assert!(!gate.changed() && !gate.is_held(NightGame::Dice));
        let _ = fs::remove_dir_all(&dir);
    }
}

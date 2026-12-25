//! The owner's choice of which games are open (`banada_core::open_games`), and
//! who may play a closed one ahead: the owner's PCs (`private`), the testers
//! named here (every game), and the people and Discord roles let into one.
//!
//! Stored as `open_games.json` in the usage folder (never served), written by
//! Banada Admin and read again by the site when it changes, so that opening a
//! game needs no release. A missing file means the first choice; a damaged one
//! keeps what was last read.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use banada_core::{
    gamenight_result::NightGame,
    open_games::{held, open_at_first, shelved_tables, Closed},
};
use serde::{Deserialize, Serialize};

use crate::private;

const FILE: &str = "open_games.json";
/// The roles the site last heard each account has, for the roles let in.
const ROLES_FILE: &str = "member_roles.json";
/// How long what the bot said about someone's roles is taken as current.
pub const ROLES_FRESH: u64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// The games open to every friend.
    #[serde(default = "open_at_first")]
    pub open: BTreeSet<NightGame>,
    /// Plinko, which is no table game, open to every friend. A file from before
    /// it doesn't say: open.
    #[serde(default = "yes")]
    pub plinko: bool,
    /// Friends who play the closed ones too, by their key on this site.
    #[serde(default)]
    pub testers: BTreeSet<String>,
    /// Friends let into one closed game.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub people: BTreeMap<NightGame, BTreeSet<String>>,
    /// Discord roles let into one closed game, id and name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<NightGame, BTreeMap<String, String>>,
}

fn yes() -> bool {
    true
}

impl Default for Choice {
    fn default() -> Self {
        Choice { open: open_at_first(), plinko: true, testers: BTreeSet::new(), people: BTreeMap::new(), roles: BTreeMap::new() }
    }
}

impl Choice {
    /// Does anyone have more than what is open to all?
    pub fn has_extras(&self) -> bool {
        !self.testers.is_empty() || self.people.values().any(|p| !p.is_empty()) || self.roles.values().any(|r| !r.is_empty())
    }

    /// Everyone back to the games that are open to all.
    pub fn end_extras(&mut self) {
        self.testers.clear();
        self.people.clear();
        self.roles.clear();
    }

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

/// What the bot said of an account's roles, and when.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    #[serde(default)]
    pub roles: BTreeSet<String>,
    #[serde(default)]
    pub at: u64,
}

pub type MemberRoles = BTreeMap<String, Seen>;

/// Empty for a missing or damaged file: it is only a copy of Discord.
pub fn member_roles(dir: &Path) -> MemberRoles {
    fs::read(dir.join(ROLES_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Note what the bot said about `account`.
pub fn saw_roles(dir: &Path, account: &str, roles: BTreeSet<String>, now: u64) -> std::io::Result<()> {
    let mut all = member_roles(dir);
    all.insert(account.to_owned(), Seen { roles, at: now });
    let tmp = dir.join(format!("{ROLES_FILE}.tmp"));
    fs::write(&tmp, serde_json::to_vec(&all).map_err(std::io::Error::other)?)?;
    fs::rename(&tmp, dir.join(ROLES_FILE))
}

/// Every game open, for tests about something else.
#[cfg(test)]
pub(crate) fn open_all(dir: &Path) {
    Choice { open: banada_core::open_games::HOLDABLE.into(), ..Choice::default() }.save(dir).unwrap();
}

/// The site's copy.
pub struct Gate {
    dir: PathBuf,
    stamp: Option<SystemTime>,
    choice: Choice,
    roles_stamp: Option<SystemTime>,
    roles: MemberRoles,
    owner: private::Cached,
    /// `open_games::SHELVED`, whatever is ticked. None in this crate's tests,
    /// which play those games for other things' sake.
    away: BTreeSet<NightGame>,
}

impl Gate {
    pub fn open(dir: &Path) -> Gate {
        let mut gate = Gate {
            dir: dir.to_owned(),
            stamp: None,
            choice: Choice::default(),
            roles_stamp: None,
            roles: MemberRoles::new(),
            owner: private::Cached::new(dir),
            away: if cfg!(test) { BTreeSet::new() } else { shelved_tables().collect() },
        };
        gate.changed();
        gate
    }

    /// Read the files again if they changed. `true`: someone may see other
    /// games than before.
    pub fn changed(&mut self) -> bool {
        let mut changed = false;
        let stamp = fs::metadata(self.dir.join(ROLES_FILE)).and_then(|m| m.modified()).ok();
        if stamp != self.roles_stamp {
            self.roles_stamp = stamp;
            let roles = member_roles(&self.dir);
            let same = roles.len() == self.roles.len() && roles.iter().all(|(k, v)| self.roles.get(k).is_some_and(|o| o.roles == v.roles));
            self.roles = roles;
            changed = !same;
        }
        self.choice_changed() || changed
    }

    fn choice_changed(&mut self) -> bool {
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
        held(&self.choice.open).union(&self.away).copied().collect()
    }

    pub fn is_held(&self, game: NightGame) -> bool {
        self.held().contains(&game)
    }

    /// What `key`, on the PC `pc`, is told.
    pub fn closed_to(&self, key: &str, pc: &str) -> Closed {
        let held = self.held();
        let ahead = self.owner.get().is_owner(Some(pc)) || self.choice.testers.contains(key) || self.choice.testers.contains(pc);
        let theirs = self.roles.get(key);
        let let_in = |game: &NightGame| {
            ahead
                || self.choice.people.get(game).is_some_and(|p| p.contains(key))
                || self.choice.roles.get(game).zip(theirs).is_some_and(|(roles, seen)| seen.roles.iter().any(|r| roles.contains_key(r)))
        };
        let (early, held): (BTreeSet<NightGame>, BTreeSet<NightGame>) = held.into_iter().partition(let_in);
        let early = early.difference(&self.away).copied().collect();
        Closed { held: held.union(&self.away).copied().collect(), early, plinko: self.choice.plinko || ahead }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_shelved_game_is_closed_to_the_owner_too_however_it_is_ticked() {
        let dir = std::env::temp_dir().join(format!("banada-shelved-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        super::open_all(&dir);
        let mut gate = super::Gate::open(&dir);
        gate.away = banada_core::open_games::shelved_tables().collect();
        gate.choice.testers.insert("josh".into());
        let told = gate.closed_to("josh", "pc");
        assert!(told.early.is_empty());
        assert_eq!(told.held, gate.away);
        assert!(gate.away.iter().all(|g| gate.is_held(*g)) && !gate.away.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    use super::*;

    #[test]
    fn plinko_is_open_until_unticked_and_that_loses_nothing() {
        let dir = std::env::temp_dir().join(format!("banada-plinko-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // A file from before Plinko keeps its ticks.
        fs::write(dir.join(FILE), r#"{"open":["dice"],"testers":["josh"]}"#).unwrap();
        let mut choice = Choice::read(&dir).unwrap();
        assert!(choice.plinko && choice.open == [NightGame::Dice].into() && choice.testers.contains("josh"));
        let mut gate = Gate::open(&dir);
        assert!(gate.closed_to("bo", "pc").plinko);
        choice.plinko = false;
        choice.save(&dir).unwrap();
        gate.stamp = None;
        assert!(gate.changed() && !gate.closed_to("bo", "pc").plinko);
        assert!(gate.closed_to("josh", "pc").plinko, "a tester plays it all the same");
        assert_eq!(Choice::read(&dir).unwrap(), choice);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_owner_and_testers_get_ahead_and_a_change_is_noticed() {
        let dir = std::env::temp_dir().join(format!("banada-open-games-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (me, them) = ("a".repeat(32), "b".repeat(32));
        private::Owner { pcs: [me.clone()].into(), ..Default::default() }.save(&dir).unwrap();
        let mut gate = Gate::open(&dir);
        assert!(gate.closed_to("them", &them).held.contains(&NightGame::Dice));
        assert!(gate.closed_to("me", &me).held.is_empty());
        assert!(gate.closed_to("them", &them).plinko, "nobody has ever chosen");
        let mut choice = Choice::default();
        choice.open.insert(NightGame::Dice);
        choice.testers.insert("josh".into());
        choice.save(&dir).unwrap();
        assert!(gate.changed());
        assert!(!gate.is_held(NightGame::Dice));
        assert!(gate.closed_to("josh", &them).early.contains(&NightGame::Cards));
        // One game, for one person or one role.
        let mut choice = Choice::default();
        choice.people.entry(NightGame::Dice).or_default().insert("ann".into());
        choice.roles.entry(NightGame::Cards).or_default().insert("900".into(), "testers".into());
        choice.save(&dir).unwrap();
        saw_roles(&dir, "bo", ["900".to_owned()].into(), 1).unwrap();
        gate.stamp = None;
        assert!(gate.changed());
        assert_eq!(gate.closed_to("ann", &them).early, [NightGame::Dice].into());
        assert_eq!(gate.closed_to("bo", &them).early, [NightGame::Cards].into());
        assert!(gate.closed_to("cy", &them).early.is_empty());
        choice.end_extras();
        assert!(!choice.has_extras());
        choice.open.insert(NightGame::Dice);
        choice.save(&dir).unwrap();
        gate.stamp = None;
        assert!(gate.changed() && gate.closed_to("bo", &them).early.is_empty());
        // A damaged file keeps the last choice.
        fs::write(dir.join(FILE), b"{ no").unwrap();
        gate.stamp = None;
        assert!(!gate.changed() && !gate.is_held(NightGame::Dice));
        let _ = fs::remove_dir_all(&dir);
    }
}

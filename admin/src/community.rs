//! Everyone in the owner's Discord server, so he can see who isn't on Banada.
//!
//! The bot hands over the list (`BotLink::members`) and it is kept in
//! `usage\discord-members.json` (never served), with what only the owner
//! decides: which PC is whose, who he has written to and who to leave out.
//! Only Banada Admin writes it. Nothing here sends anything to anyone.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use serde::{Deserialize, Serialize};

const FILE: &str = "discord-members.json";

/// Unseen this long, somebody has gone quiet.
pub const QUIET_AFTER_SECS: u64 = 14 * 86_400;

/// A person in the server, bots left out.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub username: String,
    /// What the server shows for them.
    #[serde(default)]
    pub name: String,
    /// When they joined the server, in seconds (0: unknown).
    #[serde(default)]
    pub joined: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Community {
    pub members: Vec<Member>,
    /// When the list was last heard from the bot.
    pub fetched: u64,
    /// Discord id -> when the owner last copied a message for them.
    pub messaged: BTreeMap<String, u64>,
    /// People he doesn't want to see here.
    pub left_out: BTreeSet<String>,
    /// PCs he says are theirs, for friends who never signed in on them.
    pub pcs: BTreeMap<String, BTreeSet<String>>,
}

impl Community {
    /// Missing or unreadable: nothing yet.
    pub fn load(usage: &Path) -> Community {
        fs::read(usage.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, usage: &Path) -> std::io::Result<()> {
        fs::create_dir_all(usage)?;
        let file = usage.join(FILE);
        let temp = file.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        fs::rename(&temp, &file)
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.id == id)
    }

    /// A new list from the bot. What the owner decided stays.
    pub fn heard(&mut self, members: Vec<Member>, now: u64) {
        self.members = members;
        self.fetched = now;
    }

    /// Say that PC is theirs (and nobody else's).
    pub fn link(&mut self, id: &str, pc: &str) {
        for pcs in self.pcs.values_mut() {
            pcs.remove(pc);
        }
        self.pcs.entry(id.to_owned()).or_default().insert(pc.to_owned());
    }

    pub fn unlink(&mut self, id: &str) {
        self.pcs.remove(id);
    }
}

/// Does the owner's name for a PC look like it is about this person? Only ever
/// a suggestion: he presses the button.
pub fn looks_like(label: &str, m: &Member) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    // The words of a name, so "Sam" fits "Sam K" but not "Samantha".
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 3).map(str::to_lowercase).collect::<Vec<_>>();
    let label_plain = plain(label);
    if label_plain.len() < 3 {
        return false;
    }
    [&m.name, &m.username].into_iter().any(|theirs| plain(theirs) == label_plain || words(theirs).iter().any(|w| words(label).contains(w)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sam() -> Member {
        Member { id: "100001".into(), username: "sam_k".into(), name: "Sam K".into(), joined: 5 }
    }

    #[test]
    fn what_the_owner_decided_outlives_a_new_list() {
        let dir = std::env::temp_dir().join(format!("banada-community-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut c = Community::load(&dir);
        assert_eq!(c, Community::default());
        c.link("100002", "pc1");
        c.link("100001", "pc1");
        assert!(c.pcs["100002"].is_empty() && c.pcs["100001"].contains("pc1"));
        c.left_out.insert("100002".into());
        c.heard(vec![sam()], 50);
        c.save(&dir).unwrap();
        let back = Community::load(&dir);
        assert_eq!((back.member("100001"), back.fetched, back.left_out.len()), (Some(&sam()), 50, 1));
        assert_eq!(back, c);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_are_suggested_only_when_they_fit() {
        assert!(looks_like("Sam", &sam()));
        assert!(looks_like("sam k", &sam()));
        assert!(looks_like("Sam's laptop", &sam()));
        assert!(!looks_like("Samantha", &sam()));
        assert!(!looks_like("Al", &Member { name: "Al".into(), ..sam() }));
    }
}

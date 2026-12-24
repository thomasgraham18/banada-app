//! The friends as Today shows them: one person each, however many PCs they
//! have, with their buddy as the Buddies page draws it.
//!
//! "In Banada" is what the files can say: the site keeps who is here this
//! minute in its own memory only, so it is whoever's Banada wrote or asked for
//! something in the last few minutes.

use std::collections::BTreeMap;

use banada_admin::{access::Access, accounts::People, buddies, private::Owner, usage};
use banada_ui::buddy::Dressed;

use crate::app::App;

/// Heard from this lately: still in Banada.
pub const HERE_SECS: u64 = 10 * 60;

#[derive(Default)]
pub struct Person {
    /// Discord id, or the install id of a PC nobody signed in on.
    pub key: String,
    pub name: String,
    /// `None`: they don't share their buddy.
    pub buddy: Option<Dressed>,
    /// When their Banada was last heard from.
    pub seen: u64,
    /// Their PCs, the one heard from last first (for opening them on Friends).
    pub pcs: Vec<String>,
    /// The newest Banada on any of their PCs.
    pub version: Option<String>,
    pub minecraft: Option<String>,
    /// The owner himself.
    pub own: bool,
}

impl Person {
    pub fn here(&self, now: u64) -> bool {
        now.saturating_sub(self.seen) < HERE_SECS
    }
}

/// Everybody the owner knows, himself first, then whoever was here last.
pub fn read(app: &App) -> Vec<Person> {
    let Some(ws) = &app.ws else { return Vec::new() };
    let dir = usage::dir_for_site(&ws.site());
    let who = People::load(&dir, Access::read(&dir).unwrap_or_default());
    let owners = Owner::read(&dir).map(|o| o.pcs).unwrap_or_default();
    let rows = buddies::rows(&dir);
    let own = buddies::own_row(rows.iter().map(|r| r.key.as_str()), &owners, &who.accounts).map(str::to_owned);
    let key_of = |install: &str| who.accounts.of_device(install).cloned().unwrap_or_else(|| install.to_owned());

    let mut all: BTreeMap<String, Person> = BTreeMap::new();
    for friend in app.usage.iter().flatten() {
        let Some(id) = friend.id.as_deref().filter(|id| app.known_pcs.contains(*id)) else { continue };
        let key = key_of(id);
        let person = all.entry(key.clone()).or_default();
        person.own |= owners.contains(id);
        if friend.last_seen >= person.seen {
            person.seen = friend.last_seen;
            person.pcs.insert(0, id.to_owned());
        } else {
            person.pcs.push(id.to_owned());
        }
        if let Some(version) = &friend.version {
            if person.version.as_deref().is_none_or(|had| banada_admin::health::is_behind(had, version)) {
                person.version = Some(version.clone());
            }
        }
        if person.name.is_empty() {
            person.name = friend.label();
        }
        person.key = key;
    }
    for row in &rows {
        // A buddy alone (usage turned off, or approved without a log line).
        if !all.contains_key(&row.key) && !who.is_friend(&row.key) {
            continue;
        }
        let person = all.entry(row.key.clone()).or_default();
        person.key = row.key.clone();
        person.seen = person.seen.max(row.last);
        person.own |= own.as_deref() == Some(row.key.as_str());
        person.buddy = crate::buddies::dressed(row, person.own);
    }
    let mut list: Vec<Person> = all.into_values().collect();
    for person in &mut list {
        let named = who.name(&person.key);
        if !named.is_empty() {
            person.name = named;
        }
        if person.own {
            person.name = "You".to_owned();
        } else if person.name.is_empty() {
            person.name = "Unnamed PC".to_owned();
        }
        person.minecraft = who.accounts.accounts.get(&person.key).and_then(|a| a.minecraft.as_ref()).and_then(|m| m.name.clone());
    }
    list.sort_by(|a, b| (!a.own, std::cmp::Reverse(a.seen), &a.name).cmp(&(!b.own, std::cmp::Reverse(b.seen), &b.name)));
    list
}

/// Somebody who signed in and waits to be let in.
pub struct Asker {
    pub key: String,
    pub name: String,
    pub line: String,
    pub pcs: Vec<String>,
}

/// Accounts with a PC that nobody has approved, removed or blocked. Empty
/// while everyone may get packs.
pub fn askers(app: &App) -> Vec<Asker> {
    let (Some(ws), Ok(access)) = (&app.ws, &app.access) else { return Vec::new() };
    if !access.on {
        return Vec::new();
    }
    let who = People::load(&usage::dir_for_site(&ws.site()), access.clone());
    who.accounts
        .accounts
        .iter()
        .filter(|(_, a)| !a.approved && !a.blocked && !a.denied && !a.devices.is_empty())
        .map(|(key, a)| {
            let handle = if a.username.is_empty() { String::new() } else { format!("@{}", a.username) };
            let line = match a.member {
                Some(true) if !handle.is_empty() => format!("{handle}, in your Discord server"),
                Some(false) if !handle.is_empty() => format!("{handle}, not in your Discord server"),
                _ => handle,
            };
            Asker { key: key.clone(), name: who.name(key), line, pcs: a.devices.clone() }
        })
        .collect()
}

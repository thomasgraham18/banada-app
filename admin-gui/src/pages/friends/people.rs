//! Everyone, as one list: who signed in, who is in the Discord server and never
//! did, and PCs that are somebody the owner knows (or waiting) without a
//! sign-in. Pure, so it can be tested without a window.

use std::collections::{BTreeMap, BTreeSet};

use banada_admin::{
    access::Access,
    accounts::Accounts,
    block::Blocked,
    community::{Community, QUIET_AFTER_SECS},
    usage::{self, Friend},
};
use banada_core::buddy::{pick_key, Buddy, Card, Picks};
use banada_ui::buddy::Dressed;

use crate::{community_card, usage_page::card_key};

/// Seen this lately counts as "on now": the app writes to the site while open,
/// but the site keeps no "who is here".
pub const LATELY_SECS: u64 = 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Signed in with Discord (their Discord id).
    Account(String),
    /// In the Discord server, never signed in.
    Member(String),
    /// A PC nobody signed in on (`card_key`).
    Pc(String),
}

impl Key {
    pub fn discord(&self) -> Option<&str> {
        match self {
            Key::Account(id) | Key::Member(id) => Some(id),
            Key::Pc(_) => None,
        }
    }
}

/// What the list is made from.
pub struct Data<'a> {
    pub friends: &'a [Friend],
    pub accounts: &'a Accounts,
    pub community: &'a Community,
    pub access: &'a Access,
    pub blocked: &'a Blocked,
    /// The owner's PCs, and everyone somebody knows (`app.known_pcs`).
    pub owners: &'a BTreeSet<String>,
    pub known: &'a BTreeSet<String>,
    /// Install ids that pressed Request help.
    pub helping: &'a BTreeSet<String>,
    pub looks: &'a BTreeMap<String, Card>,
    /// The owner's hand-picked buddies, by `pick_key`.
    pub picks: &'a Picks,
    pub now: u64,
}

#[derive(Debug, Clone)]
pub struct Person {
    pub key: Key,
    pub name: String,
    /// What they are doing, or were.
    pub line: String,
    /// Their PCs' install ids (`card_key` for one without).
    pub pcs: Vec<String>,
    pub you: bool,
    pub waiting: bool,
    /// The PCs they are waiting with (install ids), when it isn't an account
    /// that waits.
    pub asking: Vec<String>,
    pub help: bool,
    pub blocked: bool,
    pub not_on: bool,
    pub quiet: bool,
    pub lately: bool,
    pub last: Option<u64>,
    pub visits: u64,
    /// `None`: they have no buddy yet.
    pub buddy: Option<Dressed>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    OnNow,
    Away,
    NotOn,
}

impl Filter {
    pub const ALL: [Filter; 4] = [Filter::All, Filter::OnNow, Filter::Away, Filter::NotOn];

    pub fn shows(self, p: &Person) -> bool {
        match self {
            Filter::All => true,
            Filter::OnNow => p.lately,
            Filter::Away => !p.lately && !p.not_on && !p.waiting,
            Filter::NotOn => p.not_on,
        }
    }
}

impl<'a> Data<'a> {
    /// The PC the log knows by this key.
    pub fn pc(&self, key: &str) -> Option<&'a Friend> {
        self.friends.iter().find(|f| card_key(f) == key)
    }

    /// A PC that was refused and is neither approved nor blocked, while only
    /// approved PCs are let in.
    pub fn pc_waits(&self, f: &Friend) -> bool {
        self.access.on
            && f.refused.is_some()
            && f.id.as_deref().is_some_and(|id| !self.access.is_approved(id) && !self.blocked.ids.contains(id))
    }

    /// The buddy made from `seed`, unless the owner picked one or their app
    /// sent its own.
    pub fn buddy_of(&self, key: &str, seed: &str) -> Dressed {
        if let Some(picked) = self.picks.get(&pick_key(seed)) {
            let worn = self.looks.get(key).map(|c| Dressed::from_card(&Card { buddy: *picked, ..c.clone() }));
            return worn.unwrap_or_else(|| Dressed::plain(*picked));
        }
        self.looks.get(key).map_or_else(|| Dressed::plain(Buddy::of(seed)), Dressed::from_card)
    }

    fn base(&self, key: Key, name: String, pcs: Vec<String>) -> Person {
        let seen = community_card::seen(&pcs, self.friends);
        let lately = seen.last.is_some_and(|t| self.now.saturating_sub(t) < LATELY_SECS);
        let quiet = seen.last.is_some_and(|t| self.now.saturating_sub(t) >= QUIET_AFTER_SECS);
        Person {
            you: pcs.iter().any(|p| self.owners.contains(p)),
            help: pcs.iter().any(|p| self.helping.contains(p)),
            key,
            name,
            line: String::new(),
            pcs,
            waiting: false,
            asking: Vec::new(),
            blocked: false,
            not_on: false,
            quiet,
            lately,
            last: seen.last,
            visits: seen.visits,
            buddy: None,
        }
    }

    fn say(&self, p: &mut Person) {
        let ago = |t| usage::format_ago(t, self.now);
        p.line = match p.last {
            _ if p.blocked => "Blocked".to_owned(),
            _ if p.help => "Wants help".to_owned(),
            Some(t) if p.waiting => format!("Waiting, asked {}", ago(t)),
            None if p.waiting => "Waiting".to_owned(),
            _ if p.not_on => "Not on Banada".to_owned(),
            Some(t) if p.lately => format!("Here {}", ago(t)),
            Some(t) if p.quiet => format!("Quiet, seen {}", ago(t)),
            Some(t) => format!("Seen {}", ago(t)),
            None => "Nothing logged yet".to_owned(),
        };
    }

    /// Those waiting first, then who wants help, the owner, then by when they
    /// were last seen, then who isn't on Banada by name.
    pub fn people(&self) -> Vec<Person> {
        let mut all = Vec::new();
        for (id, a) in &self.accounts.accounts {
            let mut p = self.base(Key::Account(id.clone()), a.name().to_owned(), a.devices.clone());
            p.blocked = a.blocked;
            p.waiting = self.access.on && !a.approved && !a.blocked && !a.denied;
            let seed = a.buddy_seed.clone();
            p.buddy = Some(self.buddy_of(id, &seed));
            all.push(p);
        }
        let mut theirs = BTreeSet::new();
        for m in &self.community.members {
            if self.accounts.accounts.contains_key(&m.id) || self.community.left_out.contains(&m.id) {
                continue;
            }
            let pcs: Vec<String> = community_card::pcs_of(&m.id, self.accounts, self.community).into_iter().collect();
            theirs.extend(pcs.iter().cloned());
            let mut p = self.base(Key::Member(m.id.clone()), m.name.clone(), pcs);
            p.not_on = p.pcs.is_empty();
            p.asking = p.pcs.iter().filter(|pc| self.pc(pc).is_some_and(|f| self.pc_waits(f))).cloned().collect();
            p.waiting = !p.asking.is_empty();
            // One PC blocked while another asks: they are still waiting.
            p.blocked = !p.waiting && p.pcs.iter().any(|pc| self.blocked.ids.contains(pc));
            p.buddy = p.pcs.first().map(|pc| self.buddy_of(pc, pc));
            all.push(p);
        }
        for f in self.friends {
            let key = card_key(f);
            let signed = f.id.as_deref().is_some_and(|id| self.accounts.of_device(id).is_some());
            if signed || theirs.contains(&key) {
                continue;
            }
            let waits = self.pc_waits(f);
            // Nobody the owner knows: listed under Who gets in instead.
            if !waits && !self.known.contains(&key) {
                continue;
            }
            let mut p = self.base(Key::Pc(key.clone()), f.label(), vec![key.clone()]);
            p.waiting = waits;
            p.asking = f.id.iter().filter(|_| waits).cloned().collect();
            p.blocked = f.id.as_deref().is_some_and(|id| self.blocked.ids.contains(id));
            p.buddy = f.id.as_deref().map(|id| self.buddy_of(id, id));
            all.push(p);
        }
        for p in &mut all {
            self.say(p);
        }
        all.sort_by_cached_key(|p| {
            (!p.waiting, !p.help, !p.you, p.not_on, u64::MAX - p.last.unwrap_or(0), p.name.to_lowercase())
        });
        all
    }

    /// Everybody who waits to be let in: the one count and the one list, for
    /// the tabs, Who gets in and Today.
    pub fn waiting(&self) -> Vec<Person> {
        let mut all = self.people();
        all.retain(|p| p.waiting);
        all
    }

    /// PCs nobody has named, let in or signed in.
    pub fn strangers(&self) -> Vec<&'a Friend> {
        self.friends.iter().filter(|f| !self.known.contains(&card_key(f))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::{
        accounts::{sign_in, Profile},
        community::Member,
    };

    #[test]
    fn every_pc_that_waits_is_somebody_waiting() {
        let dir = std::env::temp_dir().join(format!("banada-friends-waiting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (linked, alone, signed, named) = ("a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(32));
        let now = usage::now_secs();
        let sam = Profile { id: "1000001".into(), username: "sam".into(), ..Profile::default() };
        sign_in(&dir, &signed, &sam, None, None, now).unwrap();
        let accounts = Accounts::read(&dir).unwrap();
        let pc = |id: &str| Friend { id: Some(id.to_owned()), last_seen: now, refused: Some(now), ..Friend::default() };
        let friends = [pc(&linked), pc(&alone), pc(&signed), pc(&named)];
        let mut community = Community { members: vec![Member { id: "100007".into(), username: "robin".into(), name: "Robin".into(), joined: 0 }], ..Community::default() };
        community.link("100007", &linked);
        let access = Access { on: true, ..Access::default() };
        let (blocked, looks, picks) = (Blocked::default(), BTreeMap::new(), Picks::new());
        let known = BTreeSet::from([linked.clone(), signed.clone(), named.clone()]);
        let none = BTreeSet::new();
        let mut data = Data {
            friends: &friends,
            accounts: &accounts,
            community: &community,
            access: &access,
            blocked: &blocked,
            owners: &none,
            known: &known,
            helping: &none,
            looks: &looks,
            picks: &picks,
            now,
        };
        let waiting = data.waiting();
        for f in friends.iter().filter(|f| data.pc_waits(f)) {
            let key = card_key(f);
            assert!(waiting.iter().any(|p| p.pcs.contains(&key)), "{key} counts but nobody is listed for it");
        }
        assert_eq!(waiting.len(), 4);
        let robin = waiting.iter().find(|p| p.key == Key::Member("100007".into())).unwrap();
        assert!(!robin.not_on && robin.asking == [linked.clone()]);
        // With everyone let in, nobody waits.
        let open = Access::default();
        data.access = &open;
        assert!(data.waiting().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_list_of_accounts_members_and_known_pcs() {
        let dir = std::env::temp_dir().join(format!("banada-friends-people-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (desk, known, waits, stranger) = ("a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(32));
        let now = usage::now_secs();
        let sam = Profile { id: "1000001".into(), username: "sam".into(), ..Profile::default() };
        sign_in(&dir, &desk, &sam, None, None, now).unwrap();
        let accounts = Accounts::read(&dir).unwrap();
        let pc = |id: &str, ago: u64, refused: bool| Friend {
            id: Some(id.to_owned()),
            last_seen: now - ago,
            sittings: 2,
            refused: refused.then_some(now - ago),
            ..Friend::default()
        };
        let friends = [pc(&desk, 60, false), pc(&known, QUIET_AFTER_SECS + 1, false), pc(&waits, 7200, true), pc(&stranger, 60, false)];
        let community = Community { members: vec![Member { id: "100007".into(), username: "robin".into(), name: "Robin".into(), joined: 0 }], ..Community::default() };
        let mut access = Access { on: true, ..Access::default() };
        access.set_approved(&known, true).unwrap();
        let (blocked, looks, picks) = (Blocked::default(), BTreeMap::new(), Picks::new());
        let owners = BTreeSet::from([desk.clone()]);
        let known_set = BTreeSet::from([desk.clone(), known.clone()]);
        let helping = BTreeSet::new();
        let data = Data {
            friends: &friends,
            accounts: &accounts,
            community: &community,
            access: &access,
            blocked: &blocked,
            owners: &owners,
            known: &known_set,
            helping: &helping,
            looks: &looks,
            picks: &picks,
            now,
        };
        let all = data.people();
        let keys: Vec<Key> = all.iter().map(|p| p.key.clone()).collect();
        // Sam waits (signed in, not approved), and so does the refused PC.
        assert_eq!(
            keys,
            [Key::Account("1000001".into()), Key::Pc(waits.clone()), Key::Pc(known.clone()), Key::Member("100007".into())]
        );
        assert!(all[0].you && all[0].waiting && all[0].lately);
        assert!(all[2].quiet && all[2].line.starts_with("Quiet"), "{}", all[2].line);
        assert!(all[3].not_on && all[3].buddy.is_none() && all[3].line == "Not on Banada");
        let show = |f: Filter| all.iter().filter(|p| f.shows(p)).count();
        assert_eq!((show(Filter::All), show(Filter::OnNow), show(Filter::Away), show(Filter::NotOn)), (4, 1, 1, 1));
        let strangers: Vec<_> = data.strangers().iter().filter_map(|f| f.id.clone()).collect();
        assert_eq!(strangers, [waits, stranger]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

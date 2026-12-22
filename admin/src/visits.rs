//! The site's book of buddy visits (`usage\buddy-visits.json`, beside
//! `buddy-gifts.json`, never served): the visits waiting for each host, and
//! who already visited whom today. Only the site server writes it, under the
//! lineup's lock (`buddies::Lineup`), which also decides who may be visited.
//! Every limit is here, so no app can get around them, and every list has a
//! bound, so no app can grow the file.
//!
//! Days are UTC days. Nothing is taken from the visitor.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use banada_core::visit::{Kind, Left, Visit};
use serde::{Deserialize, Serialize};

use crate::night;

/// Buddies one friend can send in a day, each to a different host.
pub const SENT_A_DAY: usize = 5;
/// Visits kept waiting for one host; the oldest makes room.
pub const WAITING_PER_HOST: usize = 20;
/// A visit nobody fetched is dropped after this long.
pub const KEPT_SECS: u64 = 14 * 24 * 60 * 60;
/// A buddy wanders over from among friends seen this lately.
pub const SEEN_SECS: u64 = 24 * 60 * 60;
/// The chance of a wander at each check-in (apps write about once a minute),
/// so it turns up some time while Banada is open, not the moment it starts.
pub const WANDER_ONE_IN: u64 = 30;
/// The most recent arrivals remembered (`Book::arrived`).
const RECENT_KEPT: usize = 500;

/// A waiting visit, by the visitor's key on this site (a Discord or install
/// id: never sent as it is).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub id: String,
    pub from: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub left: Left,
    pub made: u64,
}

impl Waiting {
    /// As the host's app gets it: `from` is the visitor's `Friend::key`.
    pub fn for_app(&self, from: String) -> Option<Visit> {
        Visit { id: self.id.clone(), from, kind: self.kind, left: self.left, made: self.made }.cleaned()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// The day (since 1970) the three lists below are about.
    day: u64,
    /// Who sent their buddy to whom.
    sent: BTreeSet<(String, String)>,
    /// Whose buddy wandered to whom: at most one per visitor and per host.
    wandered: BTreeSet<(String, String)>,
    /// Makes ids differ.
    serial: u64,
    waiting: BTreeMap<String, Vec<Waiting>>,
    /// Visits each host ever got, for the owner's Buddies page.
    received: BTreeMap<String, u32>,
    /// Who was at whose lately (`night::WINDOW_SECS`), also once the host's
    /// app has the visit.
    recent: Vec<Arrival>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Arrival {
    host: String,
    from: String,
    made: u64,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("buddy-visits.json")
}

impl Book {
    /// What was kept. A damaged file is set aside: it only holds surprises.
    pub fn open(dir: &Path) -> Book {
        let Ok(bytes) = fs::read(file(dir)) else { return Book::default() };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            drop(fs::rename(file(dir), dir.join("buddy-visits.damaged.json")));
            Book::default()
        })
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = file(dir).with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        fs::rename(&tmp, file(dir))
    }

    /// Forget yesterday's counts and old visits.
    pub fn tidy(&mut self, now: u64) {
        let day = now / 86_400;
        if day != self.day {
            self.day = day;
            self.sent.clear();
            self.wandered.clear();
        }
        for list in self.waiting.values_mut() {
            list.retain(|w| now.saturating_sub(w.made) < KEPT_SECS);
        }
        self.waiting.retain(|_, list| !list.is_empty());
        self.recent.retain(|a| now.saturating_sub(a.made) <= night::WINDOW_SECS);
    }

    /// Everyone who had a buddy over lately.
    pub fn hosts(&self) -> BTreeSet<String> {
        self.recent.iter().map(|a| a.host.clone()).collect()
    }

    /// Whose buddies came to `host` within the window before `now`.
    pub fn arrived(&self, host: &str, now: u64) -> BTreeSet<&str> {
        self.recent
            .iter()
            .filter(|a| a.host == host && a.from != host && a.made <= now && now - a.made <= night::WINDOW_SECS)
            .map(|a| a.from.as_str())
            .collect()
    }

    /// Has `from`'s buddy been at `to`'s today, either way?
    pub fn visited(&self, from: &str, to: &str) -> bool {
        let pair = (from.to_owned(), to.to_owned());
        self.sent.contains(&pair) || self.wandered.contains(&pair)
    }

    /// May `from` send their buddy to `to` today? (Whether they are friends
    /// is the lineup's to say.)
    pub fn may_send(&self, from: &str, to: &str) -> bool {
        from != to && !self.visited(from, to) && self.sent.iter().filter(|(f, _)| f == from).count() < SENT_A_DAY
    }

    /// Has a buddy wandered to `host` today?
    pub fn hosted_a_wander(&self, host: &str) -> bool {
        self.wandered.iter().any(|(_, to)| to == host)
    }

    /// Has `from`'s buddy been for its walk today?
    pub fn has_wandered(&self, from: &str) -> bool {
        self.wandered.iter().any(|(f, _)| f == from)
    }

    /// Note a visit. `roll` picks what it leaves (`Left::surprise`).
    pub fn add(&mut self, from: &str, to: &str, kind: Kind, roll: u64, now: u64) {
        let pair = (from.to_owned(), to.to_owned());
        match kind {
            Kind::Sent => self.sent.insert(pair),
            Kind::Wander => self.wandered.insert(pair),
        };
        self.serial = self.serial.wrapping_add(1);
        let list = self.waiting.entry(to.to_owned()).or_default();
        list.push(Waiting { id: format!("v{now}-{}", self.serial), from: from.to_owned(), kind, left: Left::surprise(roll), made: now });
        let over = list.len().saturating_sub(WAITING_PER_HOST);
        list.drain(..over);
        self.recent.push(Arrival { host: to.to_owned(), from: from.to_owned(), made: now });
        let over = self.recent.len().saturating_sub(RECENT_KEPT);
        self.recent.drain(..over);
        let count = self.received.entry(to.to_owned()).or_default();
        *count = count.saturating_add(1);
    }

    /// The visits waiting for `host`, oldest first.
    pub fn waiting(&self, host: &str) -> &[Waiting] {
        self.waiting.get(host).map_or(&[], Vec::as_slice)
    }

    /// `host`'s app has these now. True if any was waiting.
    pub fn got(&mut self, host: &str, ids: &[String]) -> bool {
        let Some(list) = self.waiting.get_mut(host) else { return false };
        let before = list.len();
        list.retain(|w| !ids.contains(&w.id));
        let changed = list.len() != before;
        if list.is_empty() {
            self.waiting.remove(host);
        }
        changed
    }

    /// A PC's buddy moved into an account (`Lineup::move_in`): its visits
    /// and today's counts go along.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let before = self.clone();
        let key = |k: String| if k == old { new.to_owned() } else { k };
        for set in [&mut self.sent, &mut self.wandered] {
            *set = std::mem::take(set).into_iter().map(|(f, t)| (key(f), key(t))).collect();
        }
        if let Some(moved) = self.waiting.remove(old) {
            let list = self.waiting.entry(new.to_owned()).or_default();
            list.extend(moved);
            list.sort_by_key(|w| w.made);
            let over = list.len().saturating_sub(WAITING_PER_HOST);
            list.drain(..over);
        }
        for list in self.waiting.values_mut() {
            list.iter_mut().filter(|w| w.from == old).for_each(|w| new.clone_into(&mut w.from));
        }
        // Two of one person's own buddies are one friend now: never yourself.
        for set in [&mut self.sent, &mut self.wandered] {
            set.retain(|(f, t)| f != t);
        }
        for (host, list) in &mut self.waiting {
            list.retain(|w| w.from != *host);
        }
        self.waiting.retain(|_, list| !list.is_empty());
        for a in &mut self.recent {
            for k in [&mut a.host, &mut a.from] {
                if k == old {
                    new.clone_into(k);
                }
            }
        }
        self.recent.retain(|a| a.host != a.from);
        if let Some(n) = self.received.remove(old) {
            let count = self.received.entry(new.to_owned()).or_default();
            *count = count.saturating_add(n);
        }
        *self != before
    }
}

/// How many visits each host got so far, for the owner's Buddies page (read
/// from the file, so it shows what a separately running server wrote).
pub fn received(dir: &Path) -> BTreeMap<String, u32> {
    fs::read(file(dir)).ok().and_then(|b| serde_json::from_slice::<Book>(&b).ok()).map(|b| b.received).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 20_000 * 86_400;

    #[test]
    fn one_per_pair_and_five_a_day() {
        let mut book = Book::default();
        book.tidy(DAY);
        assert!(!book.may_send("a", "a"), "never yourself");
        for i in 0..SENT_A_DAY {
            let host = format!("h{i}");
            assert!(book.may_send("a", &host));
            book.add("a", &host, Kind::Sent, 0, DAY);
            assert!(!book.may_send("a", &host), "once a day");
        }
        assert!(!book.may_send("a", "another"), "five are enough");
        assert!(book.may_send("b", "h0"));
        // A wander counts for the pair, not against the five.
        book.add("b", "h0", Kind::Wander, 0, DAY);
        assert!(!book.may_send("b", "h0") && book.may_send("b", "h1"));
        book.tidy(DAY + 86_400);
        assert!(book.may_send("a", "h0") && book.may_send("a", "another") && !book.hosted_a_wander("h0"));
    }

    #[test]
    fn the_waiting_list_has_a_bound_and_old_ones_go() {
        let mut book = Book::default();
        for i in 0..100 {
            book.add(&format!("f{i}"), "host", Kind::Sent, 6, DAY + i);
        }
        assert_eq!(book.waiting("host").len(), WAITING_PER_HOST);
        assert_eq!(book.waiting("host")[0].from, "f80", "the oldest made room");
        let ids: Vec<String> = book.waiting("host").iter().map(|w| w.id.clone()).collect();
        assert!(!book.got("someone else", &ids), "only your own");
        assert!(book.got("host", &ids[..5]));
        assert!(!book.got("host", &ids[..5]));
        assert_eq!(book.waiting("host").len(), 15);
        book.tidy(DAY + 100 + KEPT_SECS);
        assert!(book.waiting("host").is_empty());
    }

    #[test]
    fn it_survives_a_restart_a_damaged_file_and_a_move() {
        let dir = std::env::temp_dir().join(format!("banada-visits-book-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut book = Book::default();
        book.tidy(DAY);
        book.add("pc", "host", Kind::Sent, 6, DAY);
        book.add("host", "pc", Kind::Sent, 3, DAY);
        book.save(&dir).unwrap();
        let mut book = Book::open(&dir);
        assert!(book.visited("pc", "host"));
        assert!(book.rename("pc", "account"));
        assert!(book.visited("account", "host") && book.visited("host", "account"));
        assert_eq!(book.waiting("account").len(), 1);
        assert_eq!(book.waiting("host")[0].from, "account");
        assert_eq!(received(&dir).get("host"), Some(&1));
        fs::write(file(&dir), b"{nonsense").unwrap();
        assert_eq!(Book::open(&dir), Book::default());
        assert!(dir.join("buddy-visits.damaged.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}

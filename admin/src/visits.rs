//! The site's book of buddy visits (`usage\buddy-visits.json`, beside
//! `buddy-gifts.json`, never served): the visits waiting for each host, and
//! who already visited whom today. Only the site server writes it, under the
//! lineup's lock (`buddies::Lineup`), which also decides who may be visited.
//! Every limit is here, so no app can get around them, and every list has a
//! bound, so no app can grow the file.
//!
//! Days are UTC days. Nothing is taken from the visitor. A treat the sender
//! sends along is counted here (`may_treat`); the sender's app pays for it.
//! The news that comes back to a sender (`Backing`) is kept here too.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use banada_core::visit::{Back, Kind, Left, Treat, Visit, TREATS_A_WEEK, WEEK_SECS};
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
/// A visit can be waved at this long.
pub const WAVE_SECS: u64 = 7 * 24 * 60 * 60;
/// News kept waiting for one sender; the oldest makes room.
pub const BACKS_PER_SENDER: usize = 20;
/// Visits remembered as not waved at yet, over all hosts.
const OPEN_KEPT: usize = 1000;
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub treat: Option<Treat>,
    pub made: u64,
}

impl Waiting {
    /// As the host's app gets it: `from` is the visitor's `Friend::key`.
    pub fn for_app(&self, from: String) -> Option<Visit> {
        Visit { id: self.id.clone(), from, kind: self.kind, left: self.left, treat: self.treat, made: self.made }.cleaned()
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
    /// When each sender's treats of the last seven days went.
    treated: BTreeMap<String, Vec<u64>>,
    /// Visits the host hasn't waved at.
    open: Vec<Open>,
    /// News waiting for senders.
    backs: BTreeMap<String, Vec<Backing>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Open {
    id: String,
    host: String,
    from: String,
    #[serde(default)]
    kind: Kind,
    made: u64,
}

/// News for a sender, by the host's key on this site (never sent as it is).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backing {
    pub id: String,
    pub host: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub waved: bool,
    pub made: u64,
}

impl Backing {
    /// As the sender's app gets it: `host` is the host's `Friend::key`.
    pub fn for_app(&self, host: String) -> Back {
        Back { id: self.id.clone(), host, kind: self.kind, waved: self.waved, made: self.made }
    }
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
        for list in self.treated.values_mut() {
            list.retain(|at| now.saturating_sub(*at) < WEEK_SECS);
        }
        self.treated.retain(|_, list| !list.is_empty());
        self.open.retain(|o| now.saturating_sub(o.made) < WAVE_SECS);
        for list in self.backs.values_mut() {
            list.retain(|b| now.saturating_sub(b.made) < KEPT_SECS);
        }
        self.backs.retain(|_, list| !list.is_empty());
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

    /// May `from` send another treat along? (After `tidy`.)
    pub fn may_treat(&self, from: &str) -> bool {
        self.treated.get(from).map_or(0, Vec::len) < TREATS_A_WEEK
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
    /// `treat`: what the sender sent along (ask `may_treat` first).
    pub fn add(&mut self, from: &str, to: &str, kind: Kind, treat: Option<Treat>, roll: u64, now: u64) {
        let pair = (from.to_owned(), to.to_owned());
        match kind {
            Kind::Sent => self.sent.insert(pair),
            Kind::Wander => self.wandered.insert(pair),
        };
        self.serial = self.serial.wrapping_add(1);
        let id = format!("v{now}-{}", self.serial);
        if treat.is_some() {
            self.treated.entry(from.to_owned()).or_default().push(now);
        }
        self.open.push(Open { id: id.clone(), host: to.to_owned(), from: from.to_owned(), kind, made: now });
        let over = self.open.len().saturating_sub(OPEN_KEPT);
        self.open.drain(..over);
        let list = self.waiting.entry(to.to_owned()).or_default();
        list.push(Waiting { id, from: from.to_owned(), kind, left: Left::surprise(roll), treat, made: now });
        trim_waiting(list);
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

    /// `host`'s app has these now. Returns those that were waiting.
    pub fn got(&mut self, host: &str, ids: &[String]) -> Vec<Waiting> {
        let Some(list) = self.waiting.get_mut(host) else { return Vec::new() };
        let (had, left): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(list).into_iter().partition(|w| ids.contains(&w.id));
        *list = left;
        if list.is_empty() {
            self.waiting.remove(host);
        }
        had
    }

    /// Tell the sender of `visit` that their buddy was at `host`'s.
    pub fn came_home(&mut self, host: &str, visit: &Waiting, now: u64) {
        self.back(&visit.from, host, visit.kind, false, now);
    }

    /// `host` waves at the visitor of the visit `id`: once, and only at their
    /// own. True if the sender will hear of it.
    pub fn wave(&mut self, host: &str, id: &str, now: u64) -> bool {
        let Some(at) = self.open.iter().position(|o| o.id == id && o.host == host) else { return false };
        let open = self.open.remove(at);
        self.back(&open.from, host, open.kind, true, now);
        true
    }

    /// Who sent the visit `id` to `host`, while it can still be waved at.
    pub fn waveable(&self, host: &str, id: &str) -> Option<&str> {
        self.open.iter().find(|o| o.id == id && o.host == host).map(|o| o.from.as_str())
    }

    fn back(&mut self, sender: &str, host: &str, kind: Kind, waved: bool, now: u64) {
        self.serial = self.serial.wrapping_add(1);
        let list = self.backs.entry(sender.to_owned()).or_default();
        list.push(Backing { id: format!("h{now}-{}", self.serial), host: host.to_owned(), kind, waved, made: now });
        let over = list.len().saturating_sub(BACKS_PER_SENDER);
        list.drain(..over);
    }

    /// The news waiting for `sender`, oldest first.
    pub fn backs(&self, sender: &str) -> &[Backing] {
        self.backs.get(sender).map_or(&[], Vec::as_slice)
    }

    /// `sender`'s app has this news now.
    pub fn got_backs(&mut self, sender: &str, ids: &[String]) {
        if let Some(list) = self.backs.get_mut(sender) {
            list.retain(|b| !ids.contains(&b.id));
            if list.is_empty() {
                self.backs.remove(sender);
            }
        }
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
            trim_waiting(list);
        }
        if let Some(moved) = self.treated.remove(old) {
            self.treated.entry(new.to_owned()).or_default().extend(moved);
        }
        for o in &mut self.open {
            for k in [&mut o.host, &mut o.from] {
                if k == old {
                    new.clone_into(k);
                }
            }
        }
        self.open.retain(|o| o.host != o.from);
        if let Some(moved) = self.backs.remove(old) {
            let list = self.backs.entry(new.to_owned()).or_default();
            list.extend(moved);
            list.sort_by_key(|b| b.made);
            let over = list.len().saturating_sub(BACKS_PER_SENDER);
            list.drain(..over);
        }
        for (sender, list) in &mut self.backs {
            list.iter_mut().filter(|b| b.host == old).for_each(|b| new.clone_into(&mut b.host));
            list.retain(|b| b.host != *sender);
        }
        self.backs.retain(|_, list| !list.is_empty());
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

/// Keep the list within its bound: the oldest without a treat makes room
/// first, since a treat was paid for.
fn trim_waiting(list: &mut Vec<Waiting>) {
    while list.len() > WAITING_PER_HOST {
        let at = list.iter().position(|w| w.treat.is_none()).unwrap_or(0);
        list.remove(at);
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
            book.add("a", &host, Kind::Sent, None, 0, DAY);
            assert!(!book.may_send("a", &host), "once a day");
        }
        assert!(!book.may_send("a", "another"), "five are enough");
        assert!(book.may_send("b", "h0"));
        // A wander counts for the pair, not against the five.
        book.add("b", "h0", Kind::Wander, None, 0, DAY);
        assert!(!book.may_send("b", "h0") && book.may_send("b", "h1"));
        book.tidy(DAY + 86_400);
        assert!(book.may_send("a", "h0") && book.may_send("a", "another") && !book.hosted_a_wander("h0"));
    }

    #[test]
    fn the_waiting_list_has_a_bound_and_old_ones_go() {
        let mut book = Book::default();
        for i in 0..100 {
            book.add(&format!("f{i}"), "host", Kind::Sent, None, 6, DAY + i);
        }
        assert_eq!(book.waiting("host").len(), WAITING_PER_HOST);
        assert_eq!(book.waiting("host")[0].from, "f80", "the oldest made room");
        let ids: Vec<String> = book.waiting("host").iter().map(|w| w.id.clone()).collect();
        assert!(book.got("someone else", &ids).is_empty(), "only your own");
        assert_eq!(book.got("host", &ids[..5]).len(), 5);
        assert!(book.got("host", &ids[..5]).is_empty());
        assert_eq!(book.waiting("host").len(), 15);
        book.tidy(DAY + 100 + KEPT_SECS);
        assert!(book.waiting("host").is_empty());
    }

    #[test]
    fn three_treats_in_seven_days_and_one_wave_each() {
        let mut book = Book::default();
        for i in 0..TREATS_A_WEEK as u64 {
            book.tidy(DAY + i * 86_400);
            assert!(book.may_treat("a"));
            book.add("a", "host", Kind::Sent, Some(Treat::Salmon), 0, DAY + i * 86_400);
        }
        assert!(!book.may_treat("a") && book.may_treat("b"));
        book.tidy(DAY + WEEK_SECS - 1);
        assert!(!book.may_treat("a"));
        book.tidy(DAY + WEEK_SECS);
        assert!(book.may_treat("a"), "the first one is a week old");

        let id = book.waiting("host")[0].id.clone();
        assert!(!book.wave("a", &id, DAY + WEEK_SECS), "not your own visit");
        assert_eq!(book.waveable("host", &id), None, "too old to wave at");
        let id = book.waiting("host")[2].id.clone();
        assert_eq!(book.waveable("host", &id), Some("a"));
        assert!(book.wave("host", &id, DAY + WEEK_SECS));
        assert!(!book.wave("host", &id, DAY + WEEK_SECS), "once");
        let news: Vec<String> = book.backs("a").iter().map(|b| b.id.clone()).collect();
        assert!(book.backs("a").last().is_some_and(|b| b.waved && b.host == "host"));
        book.got_backs("b", &news);
        assert_eq!(book.backs("a").len(), news.len());
        book.got_backs("a", &news);
        assert!(book.backs("a").is_empty());
    }

    #[test]
    fn a_full_list_lets_go_of_visits_without_a_treat_first() {
        let mut book = Book::default();
        book.add("payer", "host", Kind::Sent, Some(Treat::Sardine), 0, DAY);
        for i in 0..50 {
            book.add(&format!("f{i}"), "host", Kind::Sent, None, 0, DAY + i);
        }
        assert_eq!(book.waiting("host").len(), WAITING_PER_HOST);
        assert_eq!(book.waiting("host")[0].from, "payer");
    }

    #[test]
    fn it_survives_a_restart_a_damaged_file_and_a_move() {
        let dir = std::env::temp_dir().join(format!("banada-visits-book-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut book = Book::default();
        book.tidy(DAY);
        book.add("pc", "host", Kind::Sent, None, 6, DAY);
        book.add("host", "pc", Kind::Sent, None, 3, DAY);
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

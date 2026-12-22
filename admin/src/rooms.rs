//! The friends' rooms for chess, the board game and the small games
//! (`banada_core::rooms`). Only the site server has them.
//!
//! Rooms are written to `usage\rooms.json` (hands and all, never served), so a
//! day-long game outlives a restart. Inside, seats are by the site's own keys;
//! an app only ever sees the public ones.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex, MutexGuard,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    buddy::Temper,
    gamenight_result::{Finished, NightGame},
    holdem::below,
    rooms::{self, Answer, Ask, BotStyle, GameKind, Room, RoomView, Saved, HOLD_SECS},
    table::AWAY_SECS,
};

use crate::holdem::Friends;

const FILE: &str = "rooms.json";
const MOST_ROOMS: usize = 60;
/// Unfinished rooms one friend may sit in.
const MOST_EACH: usize = 10;
const DAY: u64 = 24 * 3600 * 1000;
/// Not begun for this long: cleared away.
const LOBBY_MS: u64 = DAY;
/// A live game with no friend watching for this long ends unreported.
const ALONE_MS: u64 = 5 * 60 * 1000;
/// Finished rooms stay to be looked at.
const DONE_MS: u64 = 10 * 60 * 1000;
const DONE_SLOW_MS: u64 = 3 * DAY;
const IDLE_SLOW_MS: u64 = 30 * DAY;
const LOOK_EVERY: Duration = Duration::from_millis(400);

type Kinds = fn(NightGame) -> Option<&'static GameKind>;
/// Random words; `None` when the system has none.
type Words = fn() -> Option<u64>;

fn random() -> Option<u64> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).ok()?;
    Some(u64::from_le_bytes(bytes))
}

struct Store {
    dir: PathBuf,
    rooms: Vec<Room>,
    next: u64,
    rev: u64,
    friends: Friends,
    /// When each friend's app was last heard from.
    seen: BTreeMap<String, u64>,
    /// Games that ended, until Game Night takes them.
    finished: Vec<Finished>,
    unsaved: bool,
    kinds: Kinds,
    words: Words,
}

impl Store {
    fn open(dir: PathBuf, rev: u64, kinds: Kinds, words: Words) -> Store {
        let saved: Vec<Saved> = fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let rooms: Vec<Room> = saved.into_iter().filter_map(|s| Room::load(s, kinds)).collect();
        let next = rooms.iter().map(|r| r.id).max().unwrap_or(rev).max(rev) + 1;
        Store { dir, rooms, next, rev, friends: Friends::new(), seen: BTreeMap::new(), finished: Vec::new(), unsaved: false, kinds, words }
    }

    fn save(&mut self) {
        if !self.unsaved {
            return;
        }
        let saved: Vec<Saved> = self.rooms.iter().map(Room::save).collect();
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&self.dir)?;
            let tmp = self.dir.join(FILE).with_extension("tmp");
            fs::write(&tmp, serde_json::to_vec(&saved)?)?;
            fs::rename(&tmp, self.dir.join(FILE))
        };
        // Tried again with the next change.
        self.unsaved = write().is_err();
    }

    fn changed(&mut self) {
        self.rev += 1;
        self.unsaved = true;
    }

    fn style(&self, key: &str) -> BotStyle {
        self.friends.get(key).map_or(BotStyle { temper: Temper::Sleepy, skill: 1 }, |p| BotStyle { temper: p.temper, skill: p.skill })
    }

    fn here(&self, key: &str, now: u64) -> bool {
        self.friends.contains_key(key) && self.seen.get(key).is_some_and(|&t| now < t + AWAY_SECS * 1000)
    }

    /// The site's key for a public one.
    fn site_key(&self, public: &str) -> Option<String> {
        self.friends.iter().find(|(_, p)| p.key == public).map(|(site, _)| site.clone())
    }

    fn open_to(&self, key: &str) -> bool {
        self.rooms.iter().filter(|r| !r.over() && r.seat_of(key).is_some()).count() < MOST_EACH
    }

    /// Everything that is due by `now`.
    fn tick(&mut self, now: u64) {
        let words = self.words;
        let mut dice = move |n| below(n, &mut || words()).unwrap_or(0);
        let present: BTreeSet<String> = self.friends.keys().filter(|k| self.here(k, now)).cloned().collect();
        let mut changed = false;
        for room in &mut self.rooms {
            changed |= room.presence(|k| present.contains(k));
            // Buddies move one at a time, a pause apart, so one step is all
            // that can be due, however long nobody looked.
            changed |= room.tick(now, &mut dice);
            self.finished.extend(room.take_finished());
        }
        let before = self.rooms.len();
        let seen = &self.seen;
        self.rooms.retain(|r| {
            let idle = now.saturating_sub(r.touched());
            if r.empty() {
                false
            } else if r.over() {
                idle < if r.slow() { DONE_SLOW_MS } else { DONE_MS }
            } else if !r.started() {
                idle < LOBBY_MS
            } else if r.slow() {
                idle < IDLE_SLOW_MS
            } else {
                let watched = r.seats().iter().any(|s| s.buddy.is_none() && seen.get(&s.key).is_some_and(|&t| now < t + ALONE_MS));
                watched || idle < ALONE_MS
            }
        });
        if changed || before != self.rooms.len() {
            self.changed();
        }
        self.save();
    }

    fn act(&mut self, key: &str, ask: Ask, now: u64) {
        let words = self.words;
        let mut dice = move |n| below(n, &mut || words()).unwrap_or(0);
        let style = self.style(key);
        let at = |rooms: &[Room], id| rooms.iter().position(|r| r.id == id);
        let done = match ask {
            Ask::Open { game, invite, options } => {
                let invited: Vec<String> = invite.iter().filter_map(|p| self.site_key(p)).filter(|k| k != key).collect();
                // Asking only people who aren't there is not asking everyone.
                let lost = !invite.is_empty() && invited.is_empty();
                let waiting = self.rooms.iter().any(|r| r.kind().game == game && !r.started() && r.host() == Some(key));
                match (self.kinds)(game) {
                    Some(kind) if !lost && !waiting && self.rooms.len() < MOST_ROOMS && self.open_to(key) => {
                        let invited = if invited.is_empty() { invited } else { invited.into_iter().chain([key.to_owned()]).collect() };
                        self.rooms.push(Room::open(self.next, kind, key, invited, options, now));
                        self.next += 1;
                        true
                    }
                    _ => false,
                }
            }
            Ask::Sit { room } => {
                let free = self.open_to(key);
                at(&self.rooms, room).is_some_and(|i| free && self.rooms[i].sit(key, now))
            }
            Ask::Leave { room } => at(&self.rooms, room).is_some_and(|i| self.rooms[i].leave(key, style, now)),
            Ask::Start { room, buddies } => {
                let free: Vec<(String, BotStyle)> = self.friends.keys().map(|k| (k.clone(), self.style(k))).collect();
                at(&self.rooms, room).is_some_and(|i| self.rooms[i].start(key, &free, usize::from(buddies), now, &mut dice))
            }
            Ask::Play { room, m } => at(&self.rooms, room).is_some_and(|i| self.rooms[i].play(key, &m, now, &mut dice)),
        };
        if done {
            self.finished.extend(self.rooms.iter_mut().filter_map(Room::take_finished));
            self.changed();
        }
    }

    /// The rooms as `key`'s app sees them: public keys only.
    fn answer(&self, key: &str, now: u64) -> Answer {
        let public = |site: &str| self.friends.get(site).map_or_else(String::new, |p| p.key.clone());
        let shown = |r: &Room| {
            let mut view: RoomView = r.shown(key, now);
            for seat in &mut view.seats {
                seat.key = public(&seat.key);
            }
            view.host = view.host.map(|k| public(&k));
            view.invited = view.invited.iter().map(|k| public(k)).collect();
            view
        };
        // Someone else's invitation is nothing to see until the game is on.
        let rooms = self.rooms.iter().filter(|r| r.started() || r.asks(key)).map(shown).collect();
        Answer { rev: self.rev, rooms, ..Answer::default() }
    }

    /// The next time anything happens by itself.
    fn next_due(&self) -> Option<u64> {
        self.rooms.iter().filter_map(Room::next_due).min()
    }
}

pub struct Live {
    store: Mutex<Store>,
    changed: Condvar,
    /// The time when it started, and a clock that can't be set back since.
    since: (u64, Instant),
}

impl Live {
    pub fn open(dir: impl AsRef<Path>) -> Live {
        let start = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let store = Store::open(dir.as_ref().to_owned(), start / 1000, rooms::kind, random);
        Live { store: Mutex::new(store), changed: Condvar::new(), since: (start, Instant::now()) }
    }

    fn now(&self) -> u64 {
        self.since.0 + self.since.1.elapsed().as_millis() as u64
    }

    fn locked(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `key`'s app is here.
    fn arrive(&self, store: &mut Store, key: &str, friends: Friends) -> u64 {
        let now = self.now();
        store.friends = friends;
        store.seen.insert(key.to_owned(), now);
        now
    }

    fn wake(&self, store: &Store, had: u64) {
        if store.rev != had {
            self.changed.notify_all();
        }
    }

    /// `POST /room`.
    pub fn ask(&self, key: &str, friends: Friends, ask: Ask) -> Answer {
        let mut store = self.locked();
        let rev = store.rev;
        let now = self.arrive(&mut store, key, friends);
        store.tick(now);
        store.act(key, ask, now);
        store.save();
        self.wake(&store, rev);
        store.answer(key, now)
    }

    /// `GET /room`: once the revision is no longer `had`, or after
    /// `HOLD_SECS`, or at once without `had`.
    pub fn watch(&self, key: &str, friends: Friends, had: Option<u64>, stopping: &AtomicBool) -> Answer {
        let mut store = self.locked();
        let rev = store.rev;
        let now = self.arrive(&mut store, key, friends);
        store.tick(now);
        self.wake(&store, rev);
        let start = Instant::now();
        let hold = Duration::from_secs(HOLD_SECS);
        while had == Some(store.rev) && store.friends.contains_key(key) && start.elapsed() < hold && !stopping.load(Ordering::SeqCst) {
            let due = store.next_due().map_or(hold, |d| Duration::from_millis(d.saturating_sub(self.now())));
            let pause = due.min(LOOK_EVERY).min(hold.saturating_sub(start.elapsed())).max(Duration::from_millis(5));
            store = self.changed.wait_timeout(store, pause).unwrap_or_else(|e| e.into_inner()).0;
            let rev = store.rev;
            store.tick(self.now());
            self.wake(&store, rev);
        }
        // Still waiting at the end is still here.
        let now = self.now();
        store.seen.insert(key.to_owned(), now);
        store.answer(key, now)
    }

    /// The games that ended since last asked.
    pub fn take_finished(&self) -> Vec<Finished> {
        let mut store = self.locked();
        let rev = store.rev;
        store.tick(self.now());
        self.wake(&store, rev);
        std::mem::take(&mut store.finished)
    }
}

#[cfg(test)]
mod tests {
    use banada_core::rooms::{Dice, Rules};
    use serde::{Deserialize, Serialize};
    use serde_json::{json, Value};

    use super::*;
    use crate::holdem::Pal;

    /// First move wins.
    #[derive(Serialize, Deserialize)]
    struct Quick {
        won: Option<usize>,
    }

    impl Rules for Quick {
        const GAME: NightGame = NightGame::Cards;
        const NAME: &'static str = "Quick";
        const MIN_SEATS: usize = 2;
        const MAX_SEATS: usize = 4;
        const TURN_SECS: Option<u32> = Some(30);
        type Move = bool;
        type View = bool;
        fn new(_: usize, _: &Value, _: u64, _: &mut Dice) -> Self {
            Quick { won: None }
        }
        fn turn(&self) -> Vec<usize> {
            if self.won.is_some() {
                vec![]
            } else {
                vec![0]
            }
        }
        fn play(&mut self, seat: usize, _: bool, _: u64, _: &mut Dice) -> bool {
            self.won = Some(seat);
            true
        }
        fn view(&self, _: Option<usize>) -> bool {
            self.won.is_some()
        }
        fn winners(&self) -> Option<Vec<usize>> {
            self.won.map(|s| vec![s])
        }
        fn bot(&self, _: usize, _: BotStyle, _: &mut Dice) -> bool {
            true
        }
    }

    static QUICK: GameKind = GameKind::of::<Quick>();

    fn kinds(_: NightGame) -> Option<&'static GameKind> {
        Some(&QUICK)
    }

    fn friends() -> Friends {
        ["a", "b", "c"].iter().map(|k| (format!("site-{k}"), Pal { key: (*k).to_owned(), temper: Temper::Sleepy, skill: 0 })).collect()
    }

    fn temp(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("banada-rooms-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        path
    }

    fn store(dir: &Path) -> Store {
        let mut s = Store::open(dir.to_owned(), 1, kinds, || Some(0));
        s.friends = friends();
        s
    }

    fn open(invite: &[&str]) -> Ask {
        Ask::Open { game: NightGame::Cards, invite: invite.iter().map(|s| (*s).to_owned()).collect(), options: Value::Null }
    }

    #[test]
    fn invitations_public_keys_saving_and_the_report() {
        let dir = temp("play");
        let mut s = store(&dir);
        s.act("site-a", open(&["b"]), 0);
        let id = s.answer("site-a", 0).rooms[0].id;
        assert!(s.answer("site-c", 0).rooms.is_empty(), "not asked");
        let seen = s.answer("site-b", 0);
        assert_eq!(seen.rooms[0].host.as_deref(), Some("a"));
        assert!(!serde_json::to_string(&seen).unwrap().contains("site-"));
        s.act("site-b", Ask::Sit { room: id }, 0);
        s.act("site-a", Ask::Start { room: id, buddies: 0 }, 0);
        s.save();
        let mut back = store(&dir);
        assert!(back.answer("site-b", 0).rooms[0].started);
        back.act("site-a", Ask::Play { room: id, m: json!(true) }, 5000);
        assert_eq!(back.finished.len(), 1);
        assert_eq!(back.finished[0].winners, ["site-a"]);
        back.tick(5000 + DONE_MS);
        assert!(back.rooms.is_empty());
    }

    #[test]
    fn asking_only_strangers_opens_nothing() {
        let dir = temp("strangers");
        let mut s = store(&dir);
        s.act("site-a", open(&["zed"]), 0);
        assert!(s.rooms.is_empty());
    }
}

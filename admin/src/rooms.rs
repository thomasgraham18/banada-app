//! The friends' rooms for chess, the board game and the small games
//! (`banada_core::rooms`). Only the site server has them.
//!
//! Rooms are written to `usage\rooms.json` (hands and all, never served), so a
//! day-long game outlives a restart. Inside, seats are by the site's own keys;
//! an app only ever sees the public ones.
//!
//! **Pot rooms** (`banada_core::pot`) move shells between friends, so for them:
//! a game is paid once, all at once (`pot`, `usage\pot.json`); whatever takes a
//! ticket or gives a due is on disk before an app hears of it; and while either
//! file can't be read or written, no app is told anything about money
//! (`Answer::pot` is `None`). Rooms for fun don't care.

#[cfg(test)]
use std::fs;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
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
    gamenight::NightAsk,
    hands::Word,
    holdem::below,
    open_games::{shelved, Game},
    pot::{Buy, PotState},
    rooms::{self, Answer, Ask, BotStyle, GameKind, Room, RoomView, Saved, HOLD_SECS},
    table::AWAY_SECS,
};

use crate::{
    dues,
    gamenight::{Book, Post},
    holdem::Friends,
    open_games::Gate,
    pot,
};

const FILE: &str = "rooms.json";
const BOOK: &str = "gamenight.json";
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
/// A pot that couldn't be written down is tried again this much later.
const PAY_AGAIN_MS: u64 = 5000;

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
    /// Game Night and the prizes.
    book: Book,
    unsaved: bool,
    kinds: Kinds,
    words: Words,
    /// The pots' ledger; `None` while it can't be read.
    ledger: Option<pot::Ledger>,
    /// `rooms.json` can't be read: it is not written over.
    blind: bool,
    /// Nor `gamenight.json`. Until it is read the server answers nothing
    /// about rooms (`Live::readable`): what was played would be lost.
    book_blind: bool,
    /// No pot is written before this.
    pay_after: u64,
    /// Tickets posted and not yet written as used, and when.
    new_tickets: BTreeMap<u64, u64>,
    /// Which games are open, and to whom.
    gate: Gate,
}

/// The rooms written down. A damaged file is set aside: its tickets are then
/// unknown, so the buy-ins come back.
fn saved_rooms(dir: &Path) -> io::Result<Vec<Saved>> {
    dues::open(dir, FILE)
}

impl Store {
    fn open(dir: PathBuf, rev: u64, kinds: Kinds, words: Words) -> Store {
        let mut store = Store {
            gate: Gate::open(&dir),
            dir,
            rooms: Vec::new(),
            next: rev + 1,
            rev,
            friends: Friends::new(),
            seen: BTreeMap::new(),
            book: Book::default(),
            unsaved: false,
            kinds,
            words,
            ledger: None,
            blind: true,
            book_blind: true,
            pay_after: 0,
            new_tickets: BTreeMap::new(),
        };
        store.reopen();
        store
    }

    /// Read what couldn't be read yet. `true` if something now could.
    fn reopen(&mut self) -> bool {
        let mut read = false;
        // Before the rooms: a paid one's result goes into the book.
        if self.book_blind {
            if let Ok(book) = dues::open(&self.dir, BOOK) {
                (self.book, self.book_blind, read) = (book, false, true);
            }
        }
        if self.blind {
            if let Ok(saved) = saved_rooms(&self.dir) {
                for room in saved.into_iter().filter_map(|s| Room::load(s, self.kinds)) {
                    // One opened meanwhile has the id: what is dropped is refunded.
                    if !self.rooms.iter().any(|r| r.id == room.id) {
                        self.next = self.next.max(room.id + 1);
                        self.rooms.push(room);
                    }
                }
                (self.blind, read) = (false, true);
            }
        }
        if self.ledger.is_none() {
            if let Ok(ledger) = pot::Ledger::open(&self.dir) {
                (self.ledger, read) = (Some(ledger), true);
            }
        }
        if read {
            self.drop_paid();
        }
        read
    }

    /// A pot room that has paid already is gone: `rooms.json` was behind.
    fn drop_paid(&mut self) {
        let Some(ledger) = self.ledger.as_ref().filter(|_| !self.blind && !self.book_blind) else { return };
        self.next = self.next.max(ledger.last_room().map_or(0, |id| id + 1));
        let (paid, rest): (Vec<Room>, Vec<Room>) = std::mem::take(&mut self.rooms).into_iter().partition(|r| r.stake().is_some() && ledger.paid(r.id));
        self.rooms = rest;
        for mut room in paid {
            // Its result, if the restart came before it was told.
            room.paid(room.touched());
            Self::tell(&mut self.book, &mut room);
            self.unsaved = true;
        }
    }

    /// May pot rooms go on? Not while what they owe or hold is unknown.
    fn pot_open(&self) -> bool {
        self.ledger.is_some() && !self.blind && !self.book_blind
    }

    /// Hand a paid pot room's result to the book.
    fn tell(book: &mut Book, room: &mut Room) {
        if let Some(done) = room.take_finished() {
            book.report_pot(room.id, &done, done.ended, local_day);
        }
    }

    fn save(&mut self) {
        self.write_tickets();
        if !self.unsaved {
            return;
        }
        let saved: Vec<Saved> = self.rooms.iter().map(Room::save).collect();
        let all = || -> io::Result<()> {
            if !self.book_blind {
                dues::write(&self.dir, BOOK, &serde_json::to_vec(&self.book)?)?;
            }
            if !self.blind {
                dues::write(&self.dir, FILE, &serde_json::to_vec(&saved)?)?;
            }
            Ok(())
        };
        // Tried again with the next change.
        self.unsaved = all().is_err();
    }

    /// Write down what every pot game that is over came to, each all at once;
    /// only then is anyone told.
    fn pay(&mut self, now: u64) {
        if !self.pot_open() || now < self.pay_after {
            return;
        }
        let due = |r: &Room| r.stake().is_some() && r.over() && !r.settled();
        while let Some(i) = self.rooms.iter().position(due) {
            // The end is written first, so that a restart can't lose the result.
            self.save();
            let Some(mut next) = self.ledger.clone() else { return };
            next.apply(&self.rooms[i], now / 1000);
            if !next.paid(self.rooms[i].id) || next.save(&self.dir).is_err() {
                self.pay_after = now + PAY_AGAIN_MS;
                return;
            }
            self.ledger = Some(next);
            self.rooms[i].paid(now);
            Self::tell(&mut self.book, &mut self.rooms[i]);
            self.changed();
        }
    }

    /// Change the ledger, on disk before it counts. `false`: not changed.
    fn write_ledger(&mut self, change: impl FnOnce(&mut pot::Ledger) -> bool) -> bool {
        let Some(mut next) = self.ledger.clone() else { return false };
        if !change(&mut next) || next.save(&self.dir).is_err() {
            return false;
        }
        self.ledger = Some(next);
        true
    }

    /// May `key` (on `pc`) put `buy` down? Its ticket is used up either way, so
    /// that the same post again, or late, does nothing.
    fn buy_in(&mut self, key: &str, pc: &str, buy: Buy, now: u64) -> bool {
        if !buy.allowed() {
            return false;
        }
        let seats = || self.rooms.iter().filter(|r| r.stake().is_some()).flat_map(|r| r.seats().iter().map(move |s| (r, s)));
        let known = seats().any(|(_, s)| s.ticket == buy.ticket) || self.ledger.as_ref().is_some_and(|l| l.used(buy.ticket)) || self.new_tickets.contains_key(&buy.ticket);
        // One hold a PC in the app, so one seat a friend here.
        let sits = seats().any(|(r, s)| !r.settled() && (s.key == key || s.key == pc));
        if !known {
            self.new_tickets.insert(buy.ticket, now / 1000);
        }
        self.write_tickets() && self.pot_open() && !known && !sits
    }

    /// Write down the tickets posted. `false`: some still aren't, and until
    /// they are no app is told that its ticket isn't seated.
    fn write_tickets(&mut self) -> bool {
        if self.new_tickets.is_empty() {
            return true;
        }
        let new = self.new_tickets.clone();
        let written = self.write_ledger(|l| {
            new.iter().for_each(|(ticket, at)| l.use_ticket(*ticket, *at));
            true
        });
        if written {
            self.new_tickets.clear();
        }
        written
    }

    /// Signed in since: what the PC `pc` sat on and was owed is the account's.
    fn takeover(&mut self, key: &str, pc: &str) {
        self.book.rename(pc, key);
        let mut changed = false;
        for room in &mut self.rooms {
            changed |= room.takeover(pc, key);
        }
        changed |= self.write_ledger(|l| l.rename(pc, key));
        if changed {
            self.changed();
        }
    }

    /// The asker's own part of the pots. `None`: not to be said just now.
    fn pot_state(&self, key: &str, pc: &str, now: u64) -> Option<PotState> {
        let ledger = self.ledger.as_ref().filter(|_| !self.blind && !self.unsaved && self.new_tickets.is_empty())?;
        // Also the PC's own: a seat or a due that couldn't move to the account.
        let mine = |k: &str| k == key || k == pc;
        let held = self.rooms.iter().filter(|r| r.stake().is_some() && !r.settled());
        let tickets = held.flat_map(Room::seats).filter(|s| mine(&s.key)).map(|s| s.ticket).collect();
        let mut owed: Vec<_> = ledger.owed(key, now / 1000).cloned().collect();
        if key != pc {
            owed.extend(ledger.owed(pc, now / 1000).cloned());
        }
        Some(PotState { tickets, owed })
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
        let open = self.pot_open();
        let before = self.rooms.len();
        if open {
            self.rooms.iter_mut().for_each(|r| r.resume(now));
            // Called off, before anyone's return starts the clocks again: every
            // ticket goes, so every app takes its buy-in back.
            self.rooms.retain(|r| !r.abandoned(now, ALONE_MS));
        }
        let mut ended = Vec::new();
        for room in &mut self.rooms {
            changed |= room.presence(|k| present.contains(k));
            if room.stake().is_some() && !open {
                continue;
            }
            changed |= room.drop_absent(now, ALONE_MS, |k| self.seen.get(k).copied());
            // Buddies move one at a time, a pause apart, so one step is all
            // that can be due, however long nobody looked.
            changed |= room.tick(now, &mut dice);
            room.hear(now);
            ended.extend(room.take_finished());
        }
        changed |= self.gate.changed();
        // A held game's results are kept too: whoever tried it keeps what they
        // won, and `talk_view` hides it until the game is open.
        for done in ended {
            self.book.report(&done, true, now / 1000, local_day);
            changed = true;
        }
        changed |= self.book.tick(now / 1000, fits, local_day, &mut dice);
        // A host not heard since the site started is given the same few
        // minutes as one who just left.
        for host in self.rooms.iter().filter(|r| !r.started()).filter_map(|r| r.host()) {
            self.seen.entry(host.to_owned()).or_insert(now);
        }
        let seen = &self.seen;
        self.rooms.retain(|r| {
            let idle = now.saturating_sub(r.touched());
            if r.stake().is_some() {
                // Never gone before it has paid. Under way, only `abandoned`.
                match (r.over(), r.started()) {
                    (true, _) => !r.settled() || (!r.empty() && idle < DONE_MS),
                    (false, false) => !r.empty() && idle < LOBBY_MS,
                    (false, true) => true,
                }
            } else if r.empty() {
                false
            } else if r.over() {
                idle < if r.slow() { DONE_SLOW_MS } else { DONE_MS }
            } else if !r.started() {
                // A table waiting to start goes a few minutes after its host
                // does (a game played over days waits for them).
                let hosted = r.host().is_some_and(|h| seen.get(h).is_some_and(|&t| now < t + ALONE_MS));
                idle < LOBBY_MS && (r.slow() || hosted || idle < ALONE_MS)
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
        self.pay(now);
        self.save();
    }

    fn act_from(&mut self, key: &str, pc: &str, ask: Ask, now: u64) {
        let words = self.words;
        let mut dice = move |n| below(n, &mut || words()).unwrap_or(0);
        let style = self.style(key);
        let open = self.pot_open();
        // A pot room is left as it is while pots are closed.
        let at = |rooms: &[Room], id| rooms.iter().position(|r| r.id == id && (open || r.stake().is_none()));
        let closed = self.gate.closed_to(key, pc).held;
        let done = match ask {
            Ask::Open { game, invite, options, pot } => {
                // Only a game on the player's own PC is "solo": it may show more.
                let mut options = options;
                if let Some(m) = options.as_object_mut() {
                    m.remove("solo");
                }
                let paid = pot.is_none_or(|buy| self.buy_in(key, pc, buy, now));
                let invited: Vec<String> = invite.iter().filter_map(|p| self.site_key(p)).filter(|k| k != key).collect();
                // Asking only people who aren't there is not asking everyone.
                let lost = !invite.is_empty() && invited.is_empty();
                let waiting = self.rooms.iter().any(|r| r.kind().game == game && !r.started() && r.host() == Some(key));
                match (self.kinds)(game) {
                    Some(kind) if paid && !closed.contains(&game) && !lost && !waiting && self.rooms.len() < MOST_ROOMS && self.open_to(key) => {
                        let invited = if invited.is_empty() { invited } else { invited.into_iter().chain([key.to_owned()]).collect() };
                        let room = Room::open_with(self.next, kind, key, invited, options, pot, now);
                        self.next += 1;
                        room.map(|r| self.rooms.push(r)).is_some()
                    }
                    _ => false,
                }
            }
            Ask::Sit { room, pot } => {
                let paid = pot.is_none_or(|buy| self.buy_in(key, pc, buy, now));
                let free = self.open_to(key);
                at(&self.rooms, room).is_some_and(|i| paid && free && !closed.contains(&self.rooms[i].kind().game) && self.rooms[i].sit_with(key, pot, now))
            }
            Ask::Leave { room } => at(&self.rooms, room).is_some_and(|i| self.rooms[i].leave(key, style, now)),
            Ask::Start { room, buddies } => {
                let free: Vec<(String, BotStyle)> = self.friends.keys().map(|k| (k.clone(), self.style(k))).collect();
                at(&self.rooms, room).is_some_and(|i| !closed.contains(&self.rooms[i].kind().game) && self.rooms[i].start(key, &free, usize::from(buddies), now, &mut dice))
            }
            Ask::Play { room, m } => at(&self.rooms, room).is_some_and(|i| self.rooms[i].play(key, &m, now, &mut dice)),
            // The PC's too, should the account not have taken it over.
            Ask::PotGot { ticket } => open && self.write_ledger(|l| l.got(key, ticket) | (key != pc && l.got(pc, ticket))),
            Ask::Night { mut ask } => {
                // The night is everyone's: only games open to all are voted on.
                if let NightAsk::Vote { games } = &mut ask {
                    games.retain(|&g| !self.gate.is_held(g));
                }
                let changed = self.book.ask(key, ask, now / 1000, local_day);
                // A seat or a tick may close the vote.
                changed | self.book.tick(now / 1000, fits, local_day, &mut dice)
            }
        };
        if done {
            for ended in self.rooms.iter_mut().filter_map(Room::take_finished).collect::<Vec<_>>() {
                self.book.report(&ended, true, now / 1000, local_day);
            }
            self.changed();
            self.pay(now);
        }
    }

    /// `act_from` a PC nobody signed in on.
    #[cfg(test)]
    fn act(&mut self, key: &str, ask: Ask, now: u64) {
        self.act_from(key, key, ask, now);
    }

    /// The rooms as `key`'s app sees them: public keys only.
    fn answer(&mut self, key: &str, pc: &str, now: u64) -> Answer {
        // Nothing is told that isn't written down.
        self.save();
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
        // A closed game isn't there to look at; a seat already taken stays.
        let closed = self.gate.closed_to(key, pc);
        let may = |r: &&Room| (r.started() || r.asks(key)) && (!closed.held.contains(&r.kind().game) || r.seat_of(key).is_some());
        let rooms = self.rooms.iter().filter(may).map(shown).collect();
        let mut answer = Answer { rev: self.rev, rooms, ..Answer::default() };
        let friends = &self.friends;
        let public = |site: &str| friends.get(site).map_or_else(String::new, |p| p.key.clone());
        let (night, stamped) = self.book.state(key, pc, now / 1000, public);
        answer.night = night;
        answer.closed = Some(closed);
        // Which PC is paid is written down before it is told.
        if stamped {
            self.unsaved = true;
            self.save();
        }
        answer.pot = self.pot_state(key, pc, now);
        answer
    }

    /// `key`'s app, on the PC `pc`, is here.
    fn arrive(&mut self, key: &str, pc: &str, friends: Friends, now: u64) {
        self.friends = friends;
        if self.reopen() {
            self.changed();
        }
        if key != pc {
            self.takeover(key, pc);
        }
        self.seen.insert(key.to_owned(), now);
    }

    fn ask(&mut self, key: &str, pc: &str, friends: Friends, ask: Ask, now: u64) -> Answer {
        self.arrive(key, pc, friends, now);
        self.tick(now);
        self.act_from(key, pc, ask, now);
        self.save();
        self.answer(key, pc, now)
    }

    /// The next time anything happens by itself.
    fn next_due(&self) -> Option<u64> {
        let open = self.pot_open();
        // A pot room that isn't ticked is never due, or a held question would spin.
        self.rooms.iter().filter(|r| open || r.stake().is_none()).filter_map(Room::next_due).min()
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

    fn wake(&self, store: &Store, had: u64) {
        if store.rev != had {
            self.changed.notify_all();
        }
    }

    /// `POST /room`.
    pub fn ask(&self, key: &str, pc: &str, friends: Friends, ask: Ask) -> Answer {
        // The other tables' rule: nobody without a buddy card sits down.
        if !friends.contains_key(key) {
            return Answer { word: Word::NoCard, ..Answer::default() };
        }
        let mut store = self.locked();
        let (rev, now) = (store.rev, self.now());
        let answer = store.ask(key, pc, friends, ask, now);
        self.wake(&store, rev);
        answer
    }

    /// `GET /room`: once the revision is no longer `had`, or after
    /// `HOLD_SECS`, or at once without `had`.
    pub fn watch(&self, key: &str, pc: &str, friends: Friends, had: Option<u64>, stopping: &AtomicBool) -> Answer {
        if !friends.contains_key(key) {
            return Answer { word: Word::NoCard, ..Answer::default() };
        }
        let mut store = self.locked();
        let (rev, now) = (store.rev, self.now());
        store.arrive(key, pc, friends, now);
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
        store.answer(key, pc, now)
    }

    /// Has Game Night's book been read? Tried again if not. While it hasn't,
    /// nothing about the rooms is answered or told to the book.
    pub fn readable(&self) -> bool {
        let mut store = self.locked();
        if store.book_blind && store.reopen() {
            store.changed();
        }
        !store.book_blind
    }

    /// Do something with Hold'em's or Igloo 21's news for Game Night.
    pub(crate) fn book<T>(&self, change: impl FnOnce(&mut Book, u64) -> T) -> T {
        let mut store = self.locked();
        let rev = store.rev;
        let now = self.now() / 1000;
        let out = change(&mut store.book, now);
        store.changed();
        store.tick(self.now());
        self.wake(&store, rev);
        out
    }

    /// Finished games of Hold'em, and whole rounds of Igloo 21.
    pub fn heard(&self, finished: Vec<Finished>, rounds: Vec<(u64, String, i32)>) {
        if finished.is_empty() && rounds.is_empty() {
            return;
        }
        self.book(|book, now| {
            for done in &finished {
                book.report(done, false, now, local_day);
            }
            book.rounds(&rounds, now);
            book.decide_rounds(now);
        });
    }

    /// What the lineup and the board are told of the book, and who sits at
    /// which game: the newest live room of each. A day-long game isn't a table
    /// anyone sits at.
    pub(crate) fn talk_view(&self) -> crate::talk::Snapshot {
        let store = self.locked();
        let mut view = store.book.talk_view();
        view.hide(&store.gate.held());
        let mut live: Vec<&Room> = store.rooms.iter().filter(|r| !r.over() && !r.slow()).collect();
        live.sort_by_key(|r| r.id);
        for room in live.into_iter().filter(|r| !store.gate.is_held(r.kind().game)) {
            for seat in room.seats().iter().filter(|s| s.buddy.is_none()) {
                view.sitting.insert(seat.key.clone(), room.kind().game);
            }
        }
        view
    }

    /// Who wears the Night Crown.
    pub fn crown(&self) -> BTreeSet<String> {
        self.locked().book.keys()
    }

    /// What to say in Discord, once.
    pub fn take_posts(&self) -> Vec<Post> {
        self.locked().book.take_posts()
    }

    pub fn announced(&self, at: u64, message: String) {
        self.book(|book, _| book.announced(at, message));
    }
}

pub(crate) fn local_day(secs: u64) -> u64 {
    crate::hands::local_secs(secs) / 86400
}

/// Who may sit at a game, for the night's vote.
fn fits(game: NightGame) -> Option<(usize, usize)> {
    // A vote from before, or from an older app, never picks a shelved game.
    // Not in this crate's tests, which play those games for other things' sake.
    if !cfg!(test) && shelved(Game::Table(game)) {
        return None;
    }
    match game {
        NightGame::Holdem => Some((2, 6)),
        NightGame::Igloo21 => Some((2, 5)),
        _ => rooms::kind(game).map(|k| (k.min, k.max)),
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
        crate::open_games::open_all(dir);
        let mut s = Store::open(dir.to_owned(), 1, kinds, || Some(0));
        s.friends = friends();
        s
    }

    fn open(invite: &[&str]) -> Ask {
        Ask::Open { game: NightGame::Cards, invite: invite.iter().map(|s| (*s).to_owned()).collect(), options: Value::Null, pot: None }
    }

    #[test]
    fn invitations_public_keys_saving_and_the_report() {
        let dir = temp("play");
        let mut s = store(&dir);
        s.act("site-a", open(&["b"]), 0);
        let id = s.answer("site-a", "pc", 0).rooms[0].id;
        assert!(s.answer("site-c", "pc", 0).rooms.is_empty(), "not asked");
        let seen = s.answer("site-b", "pc", 0);
        assert_eq!(seen.rooms[0].host.as_deref(), Some("a"));
        assert!(!serde_json::to_string(&seen).unwrap().contains("site-"));
        s.act("site-b", Ask::Sit { room: id, pot: None }, 0);
        s.act("site-a", Ask::Start { room: id, buddies: 0 }, 0);
        s.save();
        let mut back = store(&dir);
        assert!(back.answer("site-b", "pc", 0).rooms[0].started);
        back.act("site-a", Ask::Play { room: id, m: json!(true) }, 5000);
        assert_eq!(back.answer("site-a", "pc", 5000).night.dues[0].pay, 15);
        back.tick(5000 + DONE_MS);
        assert!(back.rooms.is_empty());
    }

    /// "Carry on later": kept over days from then on, through a restart.
    #[test]
    fn a_book_that_cant_be_read_is_not_written_over() {
        let dir = temp("book-locked");
        fs::create_dir_all(dir.join(BOOK)).unwrap();
        let mut store = store(&dir);
        store.changed();
        store.save();
        assert!(store.book_blind && dir.join(BOOK).is_dir());
        // Let go of: it is read, not replaced by what was in memory.
        fs::remove_dir(dir.join(BOOK)).unwrap();
        fs::write(dir.join(BOOK), r#"{"won":{"site-a":3}}"#).unwrap();
        store.changed();
        store.save();
        assert!(fs::read_to_string(dir.join(BOOK)).unwrap().contains(r#""site-a":3"#));
        assert!(store.reopen() && !store.book_blind);
        store.changed();
        store.save();
        assert!(fs::read_to_string(dir.join(BOOK)).unwrap().contains(r#""site-a":3"#));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_book_is_set_aside() {
        let dir = temp("book-junk");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(BOOK), b"{nonsense").unwrap();
        assert!(!store(&dir).book_blind);
        let aside = fs::read_dir(&dir).unwrap().filter_map(Result::ok).find(|f| f.file_name().to_string_lossy().starts_with("gamenight.damaged-"));
        assert_eq!(fs::read(aside.unwrap().path()).unwrap(), b"{nonsense");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_waiting_table_goes_a_few_minutes_after_its_host() {
        let dir = temp("left-waiting");
        let mut s = store(&dir);
        s.kinds = rooms::kind;
        s.seen.insert("site-a".into(), 0);
        s.act("site-a", Ask::Open { game: NightGame::Chess, invite: Vec::new(), options: json!({"side": "white"}), pot: None }, 0);
        // Its host still about: it stays past the few minutes.
        s.seen.insert("site-a".into(), ALONE_MS);
        s.tick(ALONE_MS + 1000);
        assert_eq!(s.rooms.len(), 1);
        s.tick(2 * ALONE_MS - 1);
        assert_eq!(s.rooms.len(), 1);
        s.tick(2 * ALONE_MS);
        assert!(s.rooms.is_empty(), "left standing after its host went");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_live_game_that_turns_slow_is_kept() {
        let dir = temp("later");
        let chess = |s: &mut Store| s.kinds = rooms::kind;
        let mut s = store(&dir);
        chess(&mut s);
        s.act("site-a", Ask::Open { game: NightGame::Chess, invite: Vec::new(), options: json!({"side": "white"}), pot: None }, 0);
        let id = s.answer("site-a", "pc", 0).rooms[0].id;
        s.act("site-b", Ask::Sit { room: id, pot: None }, 0);
        s.act("site-a", Ask::Start { room: id, buddies: 0 }, 0);
        s.act("site-a", Ask::Play { room: id, m: json!("offer_later") }, 1000);
        s.act("site-b", Ask::Play { room: id, m: json!("accept_later") }, 2000);
        s.save();
        let mut back = Store::open(dir.clone(), 1, rooms::kind, || Some(0));
        back.friends = friends();
        back.tick(2 * DAY);
        let room = &back.rooms[0];
        assert!(room.slow() && !room.over());
        assert_eq!(room.next_due(), Some(2000 + 3 * DAY));
        back.tick(2000 + 3 * DAY);
        assert!(back.rooms[0].over(), "out of time");
        back.tick(2000 + 4 * DAY);
        assert_eq!(back.rooms.len(), 1, "a finished one is shown for days");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn asking_only_strangers_opens_nothing() {
        let dir = temp("strangers");
        let mut s = store(&dir);
        s.act("site-a", open(&["zed"]), 0);
        assert!(s.rooms.is_empty());
    }

    #[test]
    fn a_held_game_is_neither_shown_nor_opened_to_a_friend() {
        let dir = temp("held");
        let mut s = store(&dir);
        // A change is seen by the file's time, which Windows moves in steps:
        // wait before each write, so that it differs from the last one's.
        let later = || std::thread::sleep(std::time::Duration::from_millis(50));
        // Back to the first choice: dice is held, chess is not.
        later();
        crate::open_games::Choice::default().save(&dir).unwrap();
        s.tick(0);
        let dice = || Ask::Open { game: NightGame::Dice, invite: Vec::new(), options: Value::Null, pot: None };
        s.act("site-a", dice(), 0);
        assert!(s.rooms.is_empty(), "a friend can't open it");
        let answer = s.answer("site-a", "site-a", 0);
        assert!(answer.closed.unwrap().held.contains(&NightGame::Dice));

        // A tester can, and it stays between testers.
        let mut choice = crate::open_games::Choice::default();
        choice.testers.insert("site-a".into());
        later();
        choice.save(&dir).unwrap();
        let rev = s.rev;
        s.tick(0);
        assert!(s.rev > rev, "waiting apps are woken");
        s.act("site-a", dice(), 0);
        let room = s.rooms[0].id;
        let mine = s.answer("site-a", "site-a", 0);
        assert!(mine.rooms.len() == 1 && mine.closed.unwrap().early.contains(&NightGame::Dice));
        assert!(s.answer("site-b", "site-b", 0).rooms.is_empty());
        s.act("site-b", Ask::Sit { room, pot: None }, 0);
        assert!(s.rooms[0].seat_of("site-b").is_none(), "a friend can't join it");
    }

}

#[cfg(test)]
mod pot_tests;

//! The server's Hold'em table: a `Room` behind its own lock, the system's
//! clock and randomness, and questions that wait for a change.

use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex, MutexGuard,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_core::holdem::{Answer, Ask, HOLD_SECS};

use super::{Friends, Room};

/// How often a held question looks whether the server is stopping.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// The system's randomness. `None` if it has none: then nothing is dealt.
fn random() -> Option<u64> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).ok()?;
    Some(u64::from_le_bytes(bytes))
}

pub struct Live {
    room: Mutex<Room>,
    changed: Condvar,
    /// The time when it started, and a clock that can't be set back since.
    since: (u64, Instant),
}

impl Live {
    pub fn open(dir: impl Into<PathBuf>) -> Live {
        let start = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let room = Mutex::new(Room::new(dir, start, random, crate::hands::local_secs));
        Live { room, changed: Condvar::new(), since: (start, Instant::now()) }
    }

    fn now(&self) -> u64 {
        self.since.0 + self.since.1.elapsed().as_millis() as u64
    }

    fn locked(&self) -> MutexGuard<'_, Room> {
        self.room.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Change the table, then wake who waits.
    fn with<T>(&self, room: &mut Room, change: impl FnOnce(&mut Room) -> T) -> T {
        let rev = room.rev();
        let out = change(room);
        if room.rev() != rev {
            self.changed.notify_all();
        }
        out
    }

    /// Take `key`'s app (on the PC `pc`) in as here.
    fn arrive(&self, room: &mut Room, key: &str, pc: &str, friends: Friends) -> u64 {
        let now = self.now();
        room.set_friends(friends);
        room.takeover(key, pc);
        room.tick(now);
        room.heard(key, now);
        now
    }

    /// `POST /holdem`: `key`'s app, on the PC `pc`, asks. `friends`: everyone
    /// with a buddy to show.
    pub fn ask(&self, key: &str, pc: &str, friends: Friends, ask: Ask) -> Answer {
        let mut room = self.locked();
        self.with(&mut room, |room| {
            let now = self.arrive(room, key, pc, friends);
            room.act(key, ask, now);
            room.tick(now);
            room.answer(key, now)
        })
    }

    /// `GET /holdem`: the table once its revision is no longer `had`, or after
    /// `HOLD_SECS`, or at once without `had`.
    pub fn watch(&self, key: &str, pc: &str, friends: Friends, had: Option<u64>, stopping: &AtomicBool) -> Answer {
        let mut room = self.locked();
        self.with(&mut room, |room| {
            let now = self.arrive(room, key, pc, friends);
            room.tick(now);
        });
        let start = Instant::now();
        let hold = Duration::from_secs(HOLD_SECS);
        while had == Some(room.rev()) && room.friends.contains_key(key) && start.elapsed() < hold && !stopping.load(Ordering::SeqCst) {
            let due = room.next_due().map_or(hold, |d| Duration::from_millis(d.saturating_sub(self.now())));
            let pause = due.min(LOOK_EVERY).min(hold.saturating_sub(start.elapsed())).max(Duration::from_millis(1));
            room = self.changed.wait_timeout(room, pause).unwrap_or_else(|e| e.into_inner()).0;
            self.with(&mut room, |room| room.tick(self.now()));
        }
        room.answer(key, self.now())
    }

    /// The friends at the table, and who holds the tusk (for the lineup).
    pub fn lineup(&self) -> (BTreeSet<String>, Option<String>) {
        let mut room = self.locked();
        self.with(&mut room, |room| {
            room.tick(self.now());
            (room.sitting(), room.tusk())
        })
    }
}

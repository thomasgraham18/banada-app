//! What finished pot games came to (`usage\pot.json`, never served): what is
//! owed, which rooms have paid, and the tickets already used. A game is put in
//! all at once, and nobody is told of a due before it is on disk. The rules of
//! the pot are `banada_core::pot`, the rooms are `rooms`.

use std::{collections::BTreeMap, io, path::Path};

use banada_core::{pot::Due, rooms::Room};
use serde::{Deserialize, Serialize};

use crate::dues::{self, Dues, OWED_SECS};

const FILE: &str = "pot.json";
/// Used tickets kept, the newest.
const MOST_TICKETS: usize = 20_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Ledger {
    /// By the friend's key on this site.
    dues: Dues<Due>,
    /// The rooms that have paid, and when: none pays twice.
    done: BTreeMap<u64, u64>,
    /// Every buy-in ticket an app has posted, and when: a post that arrives
    /// again, however late, seats nobody (its app may have taken it back).
    tickets: BTreeMap<u64, u64>,
}

impl Ledger {
    pub fn open(dir: &Path) -> io::Result<Ledger> {
        dues::open(dir, FILE)
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        dues::save(dir, FILE, self)
    }

    /// Put in what `room`, a pot game that is over, owes everyone who paid,
    /// unless it has paid already. `at`: seconds since 1970.
    pub fn apply(&mut self, room: &Room, at: u64) {
        if self.done.contains_key(&room.id) {
            return;
        }
        let owed = room.dues(at);
        if owed.is_empty() {
            return;
        }
        self.done.insert(room.id, at);
        for (key, due) in owed {
            dues::push(&mut self.dues, &key, due);
        }
        dues::forget_old(&mut self.dues, at);
        self.done.retain(|_, when| at.saturating_sub(*when) < OWED_SECS);
    }

    pub fn paid(&self, room: u64) -> bool {
        self.done.contains_key(&room)
    }

    /// The highest room that has paid: ids go on above it.
    pub fn last_room(&self) -> Option<u64> {
        self.done.keys().next_back().copied()
    }

    /// Has `ticket` been posted before?
    pub fn used(&self, ticket: u64) -> bool {
        self.tickets.contains_key(&ticket) || self.dues.values().flatten().any(|d| d.ticket == ticket)
    }

    pub fn use_ticket(&mut self, ticket: u64, at: u64) {
        self.tickets.retain(|_, when| at.saturating_sub(*when) < OWED_SECS);
        while self.tickets.len() >= MOST_TICKETS {
            let Some(oldest) = self.tickets.iter().min_by_key(|t| *t.1).map(|t| *t.0) else { break };
            self.tickets.remove(&oldest);
        }
        self.tickets.insert(ticket, at);
    }

    /// What `key` is still owed at `now` (seconds).
    pub fn owed(&self, key: &str, now: u64) -> impl Iterator<Item = &Due> {
        self.dues.get(key).into_iter().flatten().filter(move |d| now.saturating_sub(d.at) < OWED_SECS)
    }

    pub fn got(&mut self, key: &str, ticket: u64) -> bool {
        dues::got(&mut self.dues, key, ticket)
    }

    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        dues::rename(&mut self.dues, from, to)
    }
}

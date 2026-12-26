//! "Get help": a guest asks the owner to look at their screen.
//!
//! The requests are kept **in memory only**, never in the usage folder: each
//! holds a password that opens a stranger's PC until the session ends. The
//! site server and the owner's page are one process (`banada-server`), so a
//! restart forgets them, and the guest's Banada then ends the session.
//!
//! A request is gone when its guest is silent for `EXPIRES_AFTER_SECS`, after
//! an hour, when the playtest closes or the guest is removed. Ended by the
//! owner (or by closing), it is kept as a mark until then, so that the guest's
//! next "still here" hears it.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use banada_core::{
    playtest::{self as wire, HelpAsk, Place},
    remote_help,
};

use super::{lock, Guest, No, Store, DAY, LOCK};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Waiting,
    Connected,
    /// The owner said no or stopped it, or the playtest closed.
    Ended,
}

struct Request {
    usage: PathBuf,
    /// The guest's page id.
    guest: String,
    name: String,
    session: String,
    remote_id: String,
    /// Gone once the owner's RustDesk has it.
    password: Option<String>,
    mouse: bool,
    place: Place,
    asked: u64,
    alive: u64,
    state: State,
}

static REQUESTS: Mutex<Vec<Request>> = Mutex::new(Vec::new());

fn requests() -> MutexGuard<'static, Vec<Request>> {
    REQUESTS.lock().unwrap_or_else(|e| e.into_inner())
}

fn expired(r: &Request, now: u64) -> bool {
    now.saturating_sub(r.alive) >= remote_help::EXPIRES_AFTER_SECS || now.saturating_sub(r.asked) >= wire::HELP_LASTS_SECS
}

pub(super) fn end_all(usage: &Path) {
    for r in requests().iter_mut().filter(|r| r.usage == usage) {
        r.state = State::Ended;
        r.password = None;
    }
}

/// What the owner's page shows of one request. No password, no way to the PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The guest's page id.
    pub id: String,
    pub name: String,
    pub place: Place,
    /// Seconds since it was asked.
    pub waited: u64,
    pub mouse: bool,
    pub connected: bool,
}

/// What the owner's RustDesk needs, once.
pub struct Connect {
    pub session: String,
    pub remote_id: String,
    pub password: String,
    pub mouse: bool,
}

/// What became of a guest's post.
#[derive(Debug, PartialEq, Eq)]
pub enum Said {
    Ok,
    /// A new request: tell the owner. Their name.
    Asked(String),
    /// The owner said no or stopped it.
    Over,
    /// No such session.
    Unknown,
}

impl Store {
    /// `POST /playtest/help`. Checked as every guest route: the token still
    /// counts and the playtest is open.
    pub fn help(&self, guest: &Guest, ask: HelpAsk, now: u64) -> Result<Said, No> {
        if !ask.is_valid() {
            return Err(No::Bad);
        }
        let asking = matches!(ask, HelpAsk::Ask { .. });
        let session = match &ask {
            HelpAsk::Ask { session, .. } | HelpAsk::Alive { session } | HelpAsk::End { session } => session.clone(),
        };
        let name = {
            let _lock = lock(&LOCK);
            let mut data = self.read()?.ok_or(No::Refused)?;
            let open = data.open;
            let kept = Self::kept(&mut data, guest)?;
            if !open {
                return Err(No::Closed);
            }
            kept.heard = now;
            kept.name.clone()
        };
        let mut all = requests();
        all.retain(|r| r.usage != self.usage || !expired(r, now));
        let mine = all.iter().position(|r| r.usage == self.usage && r.guest == guest.id && r.session == session);
        if !asking {
            let Some(at) = mine else { return Ok(Said::Unknown) };
            return Ok(match ask {
                HelpAsk::End { .. } => {
                    all.remove(at);
                    Said::Ok
                }
                _ if all[at].state == State::Ended => Said::Over,
                _ => {
                    all[at].alive = now;
                    Said::Ok
                }
            });
        }
        let HelpAsk::Ask { remote_id, password, mouse, place, .. } = ask else { return Err(No::Bad) };
        // The same one, sent again after an answer got lost.
        if mine.is_some() {
            return Ok(Said::Ok);
        }
        let open = |r: &&Request| r.usage == self.usage && r.state != State::Ended;
        if all.iter().filter(open).any(|r| r.guest == guest.id) || all.iter().filter(open).count() >= wire::HELPS_WAITING {
            return Err(No::TooMany);
        }
        // Counted on disk, so a restart gives nobody five more.
        self.change(now, |data| {
            let kept = Self::kept(data, guest)?;
            if kept.asked.0 != now / DAY {
                kept.asked = (now / DAY, 0);
            }
            if kept.asked.1 >= wire::HELPS_A_DAY {
                return Err(No::TooMany);
            }
            kept.asked.1 += 1;
            Ok(())
        })?;
        all.retain(|r| !(r.usage == self.usage && r.guest == guest.id));
        all.push(Request {
            usage: self.usage.clone(),
            guest: guest.id.clone(),
            name: name.clone(),
            session,
            remote_id,
            password: Some(password),
            mouse,
            place,
            asked: now,
            alive: now,
            state: State::Waiting,
        });
        Ok(Said::Asked(name))
    }

    /// The guests who still count, by page id with their names; `None` when
    /// the playtest is closed or can't be read.
    fn here(&self) -> Option<Vec<(String, String)>> {
        let _lock = lock(&LOCK);
        let data = self.read().ok()??;
        data.open.then(|| data.guests.into_iter().map(|g| (g.id, g.name)).collect())
    }

    /// The requests the owner sees, the oldest first.
    pub fn help_rows(&self, now: u64) -> Vec<Row> {
        let here = self.here();
        let mut all = requests();
        all.retain(|r| r.usage != self.usage || !expired(r, now));
        let Some(here) = here else { return Vec::new() };
        all.retain(|r| r.usage != self.usage || here.iter().any(|(id, _)| *id == r.guest));
        all.iter()
            .filter(|r| r.usage == self.usage && r.state != State::Ended)
            .map(|r| Row {
                id: r.guest.clone(),
                name: here.iter().find(|g| g.0 == r.guest).map_or_else(|| r.name.clone(), |g| g.1.clone()),
                place: r.place,
                waited: now.saturating_sub(r.asked),
                mouse: r.mouse,
                connected: r.state == State::Connected,
            })
            .collect()
    }

    fn waiting<T>(&self, id: &str, now: u64, f: impl FnOnce(&mut Request) -> Option<T>) -> Option<T> {
        let shown = self.help_rows(now).into_iter().any(|r| r.id == id);
        let mut all = requests();
        let mine = all.iter_mut().find(|r| r.usage == self.usage && r.guest == id && r.state != State::Ended);
        mine.filter(|_| shown).and_then(f)
    }

    /// What Connect needs; `None`: nothing waits (any more).
    pub fn help_to_connect(&self, id: &str, now: u64) -> Option<Connect> {
        self.waiting(id, now, |r| {
            let password = r.password.clone()?;
            Some(Connect { session: r.session.clone(), remote_id: r.remote_id.clone(), password, mouse: r.mouse })
        })
    }

    /// RustDesk has it: the password is forgotten here.
    pub fn help_connected(&self, id: &str, session: &str, now: u64) {
        self.waiting(id, now, |r| {
            (r.session == session).then(|| {
                r.password = None;
                r.state = State::Connected;
            })
        });
    }

    /// "Not now" and Stop. `false`: there was nothing to end.
    pub fn help_end(&self, id: &str, now: u64) -> bool {
        self.waiting(id, now, |r| {
            r.state = State::Ended;
            r.password = None;
            Some(())
        })
        .is_some()
    }
}

#[cfg(test)]
mod tests;

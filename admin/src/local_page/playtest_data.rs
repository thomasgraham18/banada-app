//! The playtest as the owner's page shows it, and its changes. The rules are
//! `playtest`'s.

use banada_core::playtest::{Game, Happened, Place, Stats};
use serde_json::{json, Value};

use super::{text, Reply};
use crate::playtest::{No, Person, Store, ONLINE_SECS};

const LINK: &str = "https://thomasg.ca/play#";
const BROKEN: &str = "The playtest file can't be read, so nobody gets in. Nothing was changed.";

fn ago(then: u64, now: u64) -> String {
    let secs = now.saturating_sub(then);
    let (n, word) = match secs {
        0..=59 => return "just now".to_owned(),
        60..=3599 => (secs / 60, "minute"),
        3600..=86_399 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {word}{} ago", if n == 1 { "" } else { "s" })
}

fn long(secs: u64) -> String {
    match (secs / 3600, secs % 3600 / 60) {
        (0, 0) => "Under a minute".to_owned(),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn times(n: u64) -> String {
    match n {
        0 => "Never".to_owned(),
        1 => "Once".to_owned(),
        n => format!("{n} times"),
    }
}

fn shells(n: u64) -> String {
    if n == 0 {
        "None yet".to_owned()
    } else {
        format!("{n} shells")
    }
}

fn played(stats: &Stats, game: Game) -> bool {
    stats.games.get(&game).is_some_and(|p| p.seconds > 0 || p.rounds > 0)
}

fn never(stats: &Stats) -> String {
    let mut left: Vec<&str> = Game::ALL.into_iter().filter(|g| !played(stats, *g)).map(Game::words).collect();
    if played(stats, Game::Igloo21) {
        if stats.doubled == 0 {
            left.push("doubling");
        }
        if stats.split == 0 {
            left.push("splitting");
        }
    }
    if left.is_empty() {
        "Tried everything".to_owned()
    } else {
        left.join(", ")
    }
}

fn last(stats: &Stats) -> String {
    let Some(last) = stats.last else { return "Nothing yet".to_owned() };
    let what = match last.what {
        Happened::Looked => "Looked around",
        Happened::Won => "Won",
        Happened::Lost => "Lost",
        Happened::Pushed => "Tied",
        Happened::Broke => "Ran out of shells",
    };
    format!("{what}: {}", last.at.words())
}

/// Where somebody is now, and for how long. Everybody starts in the game room.
fn here(at: Option<Place>, secs: u64) -> String {
    let at = match at {
        None | Some(Place::Room) => "In the game room".to_owned(),
        Some(at) => format!("At {}", at.words()),
    };
    match (secs / 3600, secs / 60) {
        (0, 0) => at,
        (0, 1) => format!("{at}, 1 minute"),
        (0, m) => format!("{at}, {m} minutes"),
        _ => format!("{at}, {}", long(secs)),
    }
}

/// `help`: where they were when they asked for help, until their numbers come.
fn person(p: &Person, help: Option<Place>, now: u64) -> Value {
    let online = now.saturating_sub(p.heard) < ONLINE_SECS;
    let at = here(help.or(p.stats.last.map(|l| l.at)), now.saturating_sub(p.since));
    let games: Vec<_> = Game::ALL
        .into_iter()
        .filter(|g| played(&p.stats, *g))
        .map(|g| {
            let played = p.stats.games[&g];
            let many = |n: u64, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
            let did = match g {
                Game::Plinko => many(played.rounds, "drop"),
                _ => format!("{}, won {}", many(played.rounds, "hand"), played.won),
            };
            json!([g.words(), long(played.seconds), did])
        })
        .collect();
    let stats = json!({
        "first": ago(p.joined, now),
        "played": long(p.stats.games.values().fold(0, |n, g| n.saturating_add(g.seconds))),
        "opened": times(p.stats.opened),
        "usualBet": shells(p.stats.usual_bet),
        "biggestWin": shells(p.stats.biggest_win),
        "broke": times(p.stats.broke),
        "never": never(&p.stats),
        "last": last(&p.stats),
        "games": games,
    });
    let now_words = if online { at } else { format!("Last here {}", ago(p.heard, now)) };
    json!({ "id": p.id, "name": p.name, "looksLike": p.looks_like, "online": online, "now": now_words, "stats": stats })
}

/// The `"playtest"` of `GET /data`.
pub(super) fn data(store: &Store, now: u64) -> Value {
    let Ok(view) = store.view(now) else {
        return json!({ "trouble": BROKEN, "open": false, "link": "", "people": [], "notes": [], "help": [] });
    };
    let link = view.code.map_or(String::new(), |c| format!("{LINK}{}", c.as_str()));
    let rows = store.help_rows(now);
    let asked = |p: &Person| rows.iter().find(|r| r.id == p.id).map(|r| r.place).filter(|_| p.stats.last.is_none());
    let people: Vec<_> = view.people.iter().map(|p| person(p, asked(p), now)).collect();
    let notes: Vec<_> = view
        .notes
        .iter()
        .map(|n| {
            let at = format!("{}, {}", n.place.words(), ago(n.at, now));
            json!({ "id": n.id, "from": n.from, "where": at, "text": n.text, "picture": n.picture, "unread": n.unread })
        })
        .collect();
    let help: Vec<_> = rows
        .into_iter()
        .map(|r| {
            let state = if r.connected { "connected" } else { "waiting" };
            let waited = long(r.waited).to_lowercase();
            json!({ "id": r.id, "name": r.name, "where": r.place.words(), "waited": waited, "mouse": r.mouse, "state": state })
        })
        .collect();
    json!({ "open": view.open, "link": link, "full": view.full, "people": people, "notes": notes, "help": help })
}

/// `POST /change` for the playtest.
pub(super) fn change(store: &Store, what: &str, id: Option<&str>, name: Option<&str>, now: u64) -> Reply {
    let found = |b: bool| if b { Ok(()) } else { Err(No::Bad) };
    let done = match (what, id) {
        ("open", None) => store.open(),
        ("close", None) => store.close(),
        ("notes-read", None) => match store.notes_read(now) {
            // Never opened: there is nothing to read.
            Err(No::Refused) => Ok(()),
            done => done,
        },
        ("rename", Some(id)) => name.ok_or(No::Bad).and_then(|name| store.rename(id, name, now)).and_then(found),
        ("remove", Some(id)) => store.remove(id, now).and_then(found),
        _ => Err(No::Bad),
    };
    match done {
        Ok(()) => text(200, "saved"),
        Err(No::Broken) => text(503, BROKEN),
        Err(No::Name(why)) => text(400, why),
        Err(_) => text(400, "That didn't work."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_they_are_and_for_how_long() {
        assert_eq!(here(None, 5), "In the game room");
        assert_eq!(here(Some(Place::Room), 60), "In the game room, 1 minute");
        assert_eq!(here(Some(Place::Igloo21), 12 * 60 + 3), "At Igloo 21, 12 minutes");
        assert_eq!(here(Some(Place::Holdem), 3 * 3600), "At Hold'em, 3 h 0 min");
    }
}

//! Table talk on this PC (`banada_core::talk`): what the lineup's answer
//! brought, what has been shown already, the one pop-up limit for friends'
//! tables, and the two posts to `POST /talk`. What is drawn is
//! `shell::games::room`'s.

use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use banada_core::talk::{
    parse_answer, parse_away, parse_moments, Away, AwayPost, Line, TalkAnswer, TalkAsk,
};
use serde::{Deserialize, Serialize};

use super::{account, log, settings::Settings};

/// The table talk and away news of one lineup answer, oldest first.
#[derive(Debug, Clone, Default)]
pub struct News {
    pub moments: Vec<Line>,
    pub away: Vec<Away>,
}

impl News {
    pub fn parse(answer: &[u8]) -> News {
        News {
            moments: parse_moments(answer),
            away: parse_away(answer),
        }
    }
}

/// At most one new ruling comes up in this long.
const HOUR: u64 = 3600;
/// How many ids are remembered. The site keeps 20 of each for a week.
const KEEP: usize = 100;

/// What this PC has shown, in `settings.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    rulings: Vec<u64>,
    /// The ruling on Home, and when the last one came up.
    current: Option<u64>,
    at: u64,
    away: Vec<String>,
}

fn remember<T: PartialEq>(list: &mut Vec<T>, one: T) {
    if !list.contains(&one) {
        list.push(one);
        let over = list.len().saturating_sub(KEEP);
        list.drain(..over);
    }
}

impl Seen {
    /// The ruling for Home's line. `ids`: those that can be shown, oldest
    /// first. The newest unseen one comes up, but not within an hour of the
    /// last; the rest wait.
    pub fn surface(&mut self, ids: &[u64], now: u64) -> Option<u64> {
        if now.abs_diff(self.at) >= HOUR {
            if let Some(&new) = ids.iter().rev().find(|id| !self.rulings.contains(id)) {
                remember(&mut self.rulings, new);
                (self.current, self.at) = (Some(new), now);
            }
        }
        self.current.filter(|id| ids.contains(id))
    }

    /// The whole list was read: nothing of it is news any more.
    pub fn read(&mut self, ids: &[u64]) {
        for &id in ids {
            remember(&mut self.rulings, id);
        }
        self.current = None;
    }

    /// Is this away news new? Remembers it: true once.
    pub fn first_time(&mut self, id: &str) -> bool {
        let new = !self.away.iter().any(|a| a == id);
        remember(&mut self.away, id.to_owned());
        new
    }
}

/// A friend's next table is no news for this long, whatever the game.
const TABLE_AGAIN: Duration = Duration::from_secs(30 * 60);

/// How to tell of a friend who opened (or sat down at) a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tell {
    /// Switched off, or told of this friend a moment ago.
    No,
    /// A line in Activity only: Do Not Disturb is on.
    Quietly,
    /// Activity, and a Windows pop-up if the window isn't in front.
    PopUp,
}

/// The one limit every game's "a friend opened a table" goes through.
#[derive(Debug, Default)]
pub struct TableLimit {
    told: HashMap<String, Instant>,
}

impl TableLimit {
    /// Ask once for each piece of news; a yes counts as told.
    pub fn table_opened(&mut self, friend: &str, settings: &Settings, now: Instant) -> Tell {
        let lately = self
            .told
            .get(friend)
            .is_some_and(|at| now.saturating_duration_since(*at) < TABLE_AGAIN);
        if settings.skip_table_news || lately {
            return Tell::No;
        }
        self.told.insert(friend.to_owned(), now);
        if settings.may_disturb() {
            Tell::PopUp
        } else {
            Tell::Quietly
        }
    }
}

/// `POST /talk`. `None`: no answer to go by.
fn post(ask: &TalkAsk) -> Option<TalkAnswer> {
    let body = serde_json::to_value(ask).ok()?;
    let (server, turn) = account::social_server().ok()?;
    match server.post_answer("/talk", &body) {
        Ok((status, answer)) => {
            account::heard(status, turn);
            (status == 200).then(|| parse_answer(&answer)).flatten()
        }
        Err(e) => {
            log::info(format!("talk: no answer: {e}"));
            None
        }
    }
}

/// Tell the site the player just finished a solo game against `buddy_of`'s
/// buddy (their lineup key), so that they hear of it. `won`: the player won.
/// Call it once per finished game. Never waits, never tries again.
pub fn post_away(game: &str, buddy_of: &str, won: bool) {
    let ask = TalkAsk::Away(AwayPost {
        game: game.to_owned(),
        buddy_of: buddy_of.to_owned(),
        won,
    });
    thread::spawn(move || {
        post(&ask);
    });
}

/// Ask for one game's board, or all games' without `game`.
pub fn fetch_board(
    game: Option<String>,
    repaint: impl Fn() + Send + 'static,
) -> Receiver<Option<TalkAnswer>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(post(&TalkAsk::Board { game }));
        repaint();
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_new_ruling_an_hour_and_none_twice() {
        let mut seen = Seen::default();
        assert_eq!(seen.surface(&[], 10_000), None);
        assert_eq!(seen.surface(&[1, 2], 10_000), Some(2), "the newest first");
        assert_eq!(
            seen.surface(&[1, 2, 3], 10_000 + HOUR - 1),
            Some(2),
            "the next waits"
        );
        assert_eq!(seen.surface(&[1, 2, 3], 10_000 + HOUR), Some(3));
        assert_eq!(seen.surface(&[1, 2, 3], 10_000 + 2 * HOUR), Some(1));
        assert_eq!(
            seen.surface(&[1, 2, 3], 10_000 + 3 * HOUR),
            Some(1),
            "nothing new: it stays"
        );
        assert_eq!(
            seen.surface(&[2, 3], 10_000 + 3 * HOUR),
            None,
            "gone from the site's list"
        );
        seen.read(&[1, 2, 3, 4]);
        assert_eq!(seen.surface(&[1, 2, 3, 4], 10_000 + 5 * HOUR), None);
        // It all survives a restart.
        let kept: Seen = serde_json::from_str(&serde_json::to_string(&seen).unwrap()).unwrap();
        assert_eq!(kept, seen);
    }

    #[test]
    fn seen_ids_are_once_and_bounded() {
        let mut seen = Seen::default();
        assert!(seen.first_time("away-1"));
        assert!(!seen.first_time("away-1"));
        for i in 2..200 {
            seen.first_time(&format!("away-{i}"));
        }
        seen.read(&(0..500).collect::<Vec<_>>());
        assert_eq!((seen.away.len(), seen.rulings.len()), (KEEP, KEEP));
        assert!(!seen.first_time("away-199"));
    }

    #[test]
    fn tables_pop_up_once_per_friend_in_half_an_hour() {
        let mut limit = TableLimit::default();
        let mut settings = Settings::default();
        let start = Instant::now();
        let later = |min: u64| start + Duration::from_secs(60 * min);
        assert_eq!(limit.table_opened("sam", &settings, start), Tell::PopUp);
        assert_eq!(
            limit.table_opened("sam", &settings, later(29)),
            Tell::No,
            "whatever the game"
        );
        assert_eq!(limit.table_opened("jo", &settings, later(1)), Tell::PopUp);
        assert_eq!(limit.table_opened("sam", &settings, later(30)), Tell::PopUp);
        settings.do_not_disturb = true;
        assert_eq!(limit.table_opened("kim", &settings, start), Tell::Quietly);
        settings.skip_table_news = true;
        assert_eq!(limit.table_opened("lee", &settings, start), Tell::No);
    }
}

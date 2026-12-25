//! Which of the game room's games are open to friends.
//!
//! The owner holds finished games back and opens them one at a time. The site
//! decides (`POST`/`GET /room` answer with what is closed to the asker, and
//! refuse to open or join it); the app keeps the last answer and, before it has
//! ever had one, takes [`HELD_AT_FIRST`] as closed. Igloo 21 and Hold'em are
//! not here: friends have had them for a while, so they can't be taken back.
//!
//! [`SHELVED`] is another thing: games put away for more work, which nobody
//! sees, the owner and testers included, whatever is ticked.
//!
//! Plinko is no table game (no [`NightGame`]), so it has a word of its own,
//! [`Closed::plinko`]. It is open from the start, and until the owner closes it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::gamenight_result::NightGame;

/// The games that can be held back.
pub const HOLDABLE: [NightGame; 7] = [
    NightGame::Board,
    NightGame::Chess,
    NightGame::Dice,
    NightGame::FourInARow,
    NightGame::Fleet,
    NightGame::Cards,
    NightGame::Draw,
];

/// Open until the owner says otherwise. A game added later starts closed.
const OPEN_AT_FIRST: [NightGame; 2] = [NightGame::Board, NightGame::Chess];

/// The games closed when the owner has never chosen.
pub fn held_at_first() -> BTreeSet<NightGame> {
    held(&open_at_first())
}

pub fn open_at_first() -> BTreeSet<NightGame> {
    OPEN_AT_FIRST.into()
}

/// What `open` leaves closed.
pub fn held(open: &BTreeSet<NightGame>) -> BTreeSet<NightGame> {
    HOLDABLE.into_iter().filter(|g| !open.contains(g)).collect()
}

/// A game that can be put away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Table(NightGame),
    SnowRun,
    PolarPulse,
}

/// Put away for more work (the owner, 2026-12-24 and 25: 1.0 is Igloo 21,
/// Hold'em and Brick by Brick). Only hidden: the code, the saves, scores and
/// trophies all stay. To bring one back, delete its line.
pub const SHELVED: &[Game] = &[
    Game::Table(NightGame::Board),
    Game::Table(NightGame::Dice),
    Game::Table(NightGame::Draw),
    // Kings of the Ice.
    Game::Table(NightGame::Chess),
    // Icefall.
    Game::Table(NightGame::FourInARow),
    // Under the Ice.
    Game::Table(NightGame::Fleet),
    // Whiteout.
    Game::Table(NightGame::Cards),
    Game::SnowRun,
    Game::PolarPulse,
];

pub fn shelved(game: Game) -> bool {
    SHELVED.contains(&game)
}

/// The table games among them.
pub fn shelved_tables() -> impl Iterator<Item = NightGame> {
    SHELVED.iter().filter_map(|g| match g {
        Game::Table(game) => Some(*game),
        _ => None,
    })
}

/// What one asker is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    /// Not to be shown, opened or joined.
    #[serde(default, deserialize_with = "known")]
    pub held: BTreeSet<NightGame>,
    /// Closed to friends, and open to this one: the owner or a tester.
    #[serde(default, deserialize_with = "known")]
    pub early: BTreeSet<NightGame>,
    /// Plinko is open to this one. No word of it (never asked, or an older
    /// site) is open; an older app skips the word.
    #[serde(default = "yes")]
    pub plinko: bool,
}

fn yes() -> bool {
    true
}

/// Nothing closed.
impl Default for Closed {
    fn default() -> Self {
        Closed { held: BTreeSet::new(), early: BTreeSet::new(), plinko: true }
    }
}

impl Closed {
    /// Before the site has ever been heard.
    pub fn at_first() -> Closed {
        Closed { held: held_at_first(), ..Closed::default() }.shelve()
    }

    /// With the shelved games closed, whoever asks.
    pub fn shelve(mut self) -> Closed {
        for game in shelved_tables() {
            self.early.remove(&game);
            self.held.insert(game);
        }
        self
    }
}

/// The games this build knows; others are left out.
fn known<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeSet<NightGame>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_are_held_until_the_owner_says_and_unknown_games_are_skipped() {
        assert_eq!(held_at_first().len(), 5);
        assert!(!held_at_first().contains(&NightGame::Chess) && !held_at_first().contains(&NightGame::Board));
        let closed: Closed = serde_json::from_str(r#"{"held":["dice","chutes"]}"#).unwrap();
        assert_eq!(closed.held, [NightGame::Dice].into());
    }

    #[test]
    fn plinko_is_open_until_closed_and_an_older_app_skips_the_word() {
        assert!(Closed::at_first().plinko);
        // An older site, or what an older app kept.
        let old: Closed = serde_json::from_str(r#"{"held":["dice"],"early":[]}"#).unwrap();
        assert!(old.plinko);
        let new = serde_json::to_string(&Closed { plinko: false, ..old.clone() }).unwrap();
        assert!(!serde_json::from_str::<Closed>(&new).unwrap().shelve().plinko);
        // What an older app reads of it.
        #[derive(Deserialize)]
        struct Before {
            held: BTreeSet<NightGame>,
        }
        assert_eq!(serde_json::from_str::<Before>(&new).unwrap().held, old.held);
    }
}

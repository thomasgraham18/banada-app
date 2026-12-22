//! Which of the game room's games are open to friends.
//!
//! The owner holds finished games back and opens them one at a time. The site
//! decides (`POST`/`GET /room` answer with what is closed to the asker, and
//! refuse to open or join it); the app keeps the last answer and, before it has
//! ever had one, takes [`HELD_AT_FIRST`] as closed. Igloo 21 and Hold'em are
//! not here: friends have had them for a while, so they can't be taken back.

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

/// What one asker is told.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    /// Not to be shown, opened or joined.
    #[serde(default, deserialize_with = "known")]
    pub held: BTreeSet<NightGame>,
    /// Closed to friends, and open to this one: the owner or a tester.
    #[serde(default, deserialize_with = "known")]
    pub early: BTreeSet<NightGame>,
}

impl Closed {
    /// Before the site has ever been heard.
    pub fn at_first() -> Closed {
        Closed { held: held_at_first(), early: BTreeSet::new() }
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
}

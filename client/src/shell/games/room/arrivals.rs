//! Games the owner has opened since the player last looked in the game room.

use std::collections::BTreeSet;
use std::path::Path;

use banada_core::gamenight_result::NightGame;
use serde::{Deserialize, Serialize};

const FILE: &str = "new_games.json";

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Arrivals {
    /// What the site last said was held; `None` until it has said.
    #[serde(default)]
    held: Option<BTreeSet<NightGame>>,
    /// Opened since, and not yet looked at.
    #[serde(default)]
    pub fresh: BTreeSet<NightGame>,
}

impl Arrivals {
    pub fn load(dir: Option<&Path>) -> Self {
        dir.and_then(|d| std::fs::read(d.join(FILE)).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: Option<&Path>) {
        let (Some(dir), Ok(bytes)) = (dir, serde_json::to_vec(self)) else {
            return;
        };
        let tmp = dir.join("new_games.tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(FILE));
        }
    }

    /// The site's word. True: something to keep. The first word announces
    /// nothing, and a game held again is no longer news.
    pub fn heard(&mut self, held: &BTreeSet<NightGame>) -> bool {
        if self.held.as_ref() == Some(held) {
            return false;
        }
        if let Some(before) = &self.held {
            self.fresh.extend(before.difference(held));
        }
        self.fresh.retain(|g| !held.contains(g));
        self.held = Some(held.clone());
        true
    }
}

/// "Cold Bluff is open in the game room.", or nothing to say.
pub fn words(names: &[&str]) -> Option<String> {
    let (last, rest) = names.split_last()?;
    Some(match rest {
        [] => format!("{last} is open in the game room."),
        _ => format!("{} and {last} are open in the game room.", rest.join(", ")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use NightGame::{Cards, Dice, Fleet};

    #[test]
    fn only_a_game_that_was_held_is_news() {
        let mut a = Arrivals::default();
        assert!(a.heard(&[Cards, Dice, Fleet].into()));
        assert!(a.fresh.is_empty(), "the first word announces nothing");
        assert!(!a.heard(&[Cards, Dice, Fleet].into()));
        assert!(a.heard(&[Fleet].into()));
        assert_eq!(a.fresh, [Cards, Dice].into());
        // Held again before anyone looked.
        assert!(a.heard(&[Dice, Fleet].into()));
        assert_eq!(a.fresh, [Cards].into());
    }

    #[test]
    fn the_line_names_every_game() {
        assert_eq!(words(&[]), None);
        assert_eq!(words(&["A"]).unwrap(), "A is open in the game room.");
        assert_eq!(
            words(&["A", "B", "C"]).unwrap(),
            "A, B and C are open in the game room."
        );
    }
}

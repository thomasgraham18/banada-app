//! UI-testing builds only: the village's `do` commands (`test_control`).

use banada_core::village::{Decor, Project};

use super::App;
use crate::games::village as rules;

impl App {
    /// `decor <key|all|none>`: own and set out. `village built|empty`: the
    /// projects, every one or none.
    pub(super) fn test_village(&mut self, what: &str, word: Option<&str>) -> Result<(), String> {
        let word = word.unwrap_or_default();
        if what == "village" {
            let built = match word {
                "built" => Project::ALL.to_vec(),
                "empty" => Vec::new(),
                _ => return Err("Want: village built|empty.".into()),
            };
            self.games.igloo.update(|s| s.village.built = built);
        } else {
            let thing = Decor::ALL.iter().copied().find(|d| d.word() == word);
            if thing.is_none() && !["all", "none"].contains(&word) {
                let words: Vec<&str> = Decor::ALL.iter().map(|d| d.word()).collect();
                return Err(format!("Which decoration? One of: all, none, {}.", words.join(", ")));
            }
            self.games.igloo.update(|s| match (thing, word) {
                (Some(thing), _) => rules::test_set_out(&mut s.village, thing),
                (None, "all") => rules::test_everything(&mut s.village),
                _ => (s.village.owned, s.village.out) = Default::default(),
            });
        }
        Ok(())
    }
}

//! UI-testing builds only: the village's `do` commands (`test_control`).

use banada_core::village::{Decor, News, Once, Project};

use super::{buddy, App};
use crate::{games::village as rules, services::village::fake_use};

/// What `village-answer` can have the site say.
const ANSWERS: [&str; 7] = ["ok", "already", "no", "full", "old", "off", "unsure"];

impl App {
    /// `village-answer <word>`: what the made-up site says from now on. `old`
    /// is a site from before the village, whose answers have none.
    pub(super) fn test_village_answer(&mut self, word: &str) -> Result<(), String> {
        if !ANSWERS.contains(&word) {
            return Err(format!("Which answer? One of: {}.", ANSWERS.join(", ")));
        }
        let site = self.friends.fake_village();
        {
            let mut news = site.lock().unwrap_or_else(|e| e.into_inner());
            match word {
                "old" => *news = None,
                _ => drop(news.get_or_insert_with(News::default)),
            }
        }
        self.games.village.test_answer(word, buddy::key(self.settings.get()), site);
        self.friends.village_changed();
        Ok(())
    }

    /// `village-use <once> [friend]`: the player uses it, as by its button;
    /// with a friend buddy's name, theirs turns up in the village.
    pub(super) fn test_village_use(&mut self, word: Option<&str>, friend: Option<&str>) -> Result<(), String> {
        let once = word.and_then(banada_core::village::once).ok_or_else(|| {
            let words: Vec<&str> = Once::ALL.iter().map(|o| o.word()).collect();
            format!("Which thing? One of: {}.", words.join(", "))
        })?;
        if let Some(friend) = friend {
            let key = self.friends.others().iter().find(|f| f.card.name.eq_ignore_ascii_case(friend)).map(|f| f.key.clone());
            let key = key.ok_or("No friend's buddy of that name. Make some first: friends <n>.")?;
            if let Some(news) = self.friends.fake_village().lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                fake_use(news, once, &key);
            }
            self.friends.village_changed();
            return Ok(());
        }
        let offline = self.settings.get().appear_offline;
        if self.games.village.use_it(&mut self.games.igloo, once, offline) {
            Ok(())
        } else {
            Err("Its button can't be pressed now (shells, today's limit, the site, or appearing offline).".into())
        }
    }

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

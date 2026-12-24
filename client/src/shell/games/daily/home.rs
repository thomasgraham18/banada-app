//! Home's one line about the hands of the day. It says only what the site has
//! said: it looks once a day (and once more when the site's day is over), and
//! otherwise goes by what the page itself last heard. Nothing is asked over
//! and over.

use std::time::Duration;

use banada_core::{
    buddy::Friend,
    hands::{Answer, HANDS},
};

use super::{
    pieces::face,
    words::{listed, place_of},
    Daily,
};
use crate::services::settings::Settings;

/// Names written out in the line; more are counted.
const NAMED: usize = 3;

/// A line of Home's news: the words, and what to press.
pub(in crate::shell) type Line = (String, &'static str);

/// What there is to say of `answer` to the player `me`.
fn line(answer: &Answer, me: &str, settings: &Settings, friends: &[Friend]) -> Line {
    let known = |key: &String| face(key, me, settings, friends);
    if answer.finished {
        let rows: Vec<_> = answer.board.iter().filter(|r| known(&r.key).is_some()).collect();
        let place = 1 + rows.iter().filter(|r| r.chips > answer.chips).count();
        let words = match rows.len() {
            0 | 1 => "You're the first to finish today's ten hands".to_owned(),
            of => format!("{} in today's ten hands, so far", place_of(place, of)),
        };
        return (words, "See the board");
    }
    let names: Vec<String> = answer.played.iter().filter(|k| *k != me).filter_map(|k| Some(known(k)?.owner)).collect();
    let words = match names.len() {
        0 => format!("Today's {} hands are ready", if HANDS == 10 { "ten" } else { "new" }),
        1 => format!("Today's ten hands: {} has played", names[0]),
        n if n <= NAMED => format!("Today's ten hands: {} have played", listed(&names)),
        n => format!("Today's ten hands: {}, {} and {} others have played", names[0], names[1], n - 2),
    };
    (words, "Play yours")
}

impl Daily {
    /// Home's line, if there is one for this player: signed in, and the site
    /// has said how today stands.
    pub fn home_line(&mut self, ctx: &eframe::egui::Context, settings: &Settings, friends: &[Friend]) -> Option<Line> {
        let me = settings.account.as_ref().map(|a| a.key.clone())?;
        self.belongs_to(&me);
        if let Some(before) = self.hands.poll() {
            self.heard(before);
        }
        // The site's day ran out since the answer was asked for.
        let over = |daily: &Daily| daily.hands.answer().zip(daily.hands.age()).is_some_and(|(a, age)| age >= Duration::from_secs(u64::from(a.left.max(60))));
        let today = crate::services::local_date();
        if !self.hands.busy() && (self.looked != today || over(self)) {
            self.looked = today;
            self.hands.ask(None, super::repaint(ctx));
        }
        let answer = self.hands.answer().filter(|_| !over(self))?;
        Some(line(answer, &me, settings, friends))
    }
}

#[cfg(test)]
mod tests {
    use banada_core::hands::Row;

    use super::*;

    #[test]
    fn homes_line_names_who_played_and_then_your_place() {
        let (mut settings, mut friends, mut daily) = (crate::shell::games::tests::settings(), crate::services::friends::Friends::default(), Daily::default());
        friends.make_up(5);
        daily.preview("intro", &mut settings, &mut friends);
        let others = friends.others();
        let names: Vec<String> = others.iter().map(|f| crate::shell::buddy::lineup::owner(f).to_owned()).collect();
        let me = settings.get().account.as_ref().unwrap().key.clone();
        let say = |answer: &Answer| line(answer, &me, settings.get(), others);
        let played = |n: usize| Answer { played: others.iter().take(n).map(|f| f.key.clone()).chain(["a stranger".to_owned()]).collect(), ..Answer::default() };
        assert_eq!(say(&played(0)), ("Today's ten hands are ready".to_owned(), "Play yours"));
        assert_eq!(say(&played(1)).0, format!("Today's ten hands: {} has played", names[0]));
        assert_eq!(say(&played(3)).0, format!("Today's ten hands: {}, {} and {} have played", names[0], names[1], names[2]));
        assert_eq!(say(&played(5)).0, format!("Today's ten hands: {}, {} and 3 others have played", names[0], names[1]));
        let row = |key: &str, chips| Row { key: key.into(), chips, ..Row::default() };
        let mut done = Answer { finished: true, chips: 1200, board: vec![row(&others[0].key, 1500), row(&me, 1200), row(&others[1].key, 900), row("a stranger", 9000)], ..Answer::default() };
        assert_eq!(say(&done), ("Second of three in today's ten hands, so far".to_owned(), "See the board"));
        done.board = vec![row(&me, 1200)];
        assert_eq!(say(&done).0, "You're the first to finish today's ten hands");
    }

    #[test]
    fn home_looks_once_and_says_nothing_without_an_account_or_the_site() {
        let ctx = eframe::egui::Context::default();
        let wait = |daily: &mut Daily, settings: &crate::services::settings::SettingsStore, friends: &crate::services::friends::Friends| {
            let mut said = None;
            for _ in 0..1000 {
                said = daily.home_line(&ctx, settings.get(), friends.others());
                if !daily.hands.busy() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            said
        };
        for (state, says) in [("intro", Some("Play yours")), ("board", Some("See the board")), ("off", None), ("signed-out", None)] {
            let (mut settings, mut friends, mut daily) = (crate::shell::games::tests::settings(), crate::services::friends::Friends::default(), Daily::default());
            daily.preview(state, &mut settings, &mut friends);
            assert_eq!(wait(&mut daily, &settings, &friends).map(|l| l.1), says, "{state}");
            // Once is enough: nothing more goes out the same day.
            assert!(!daily.hands.busy(), "{state}");
        }
    }
}

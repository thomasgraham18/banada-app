//! Thaw & Order on screen (Home's line, the whole list), "while you were
//! away", and what the lineup's table talk means to this player.

use banada_core::{buddy::Friend, talk::Line};
use banada_ui::{self as kit, space, text, text_strong};
use eframe::egui::{self, RichText};

use super::lines;
use crate::{
    services::{notify::Level, talk::News},
    shell::{
        buddy::{self, lineup},
        App, Page,
    },
};

/// How long the buddy of a friend a ruling is about is marked "in court".
const IN_COURT: u64 = 24 * 3600;

/// One ruling, ready to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruling {
    pub id: u64,
    /// The game's title.
    pub game: &'static str,
    pub words: String,
    /// The same to paste somewhere else: the player by name.
    pub copy: String,
    /// Who it is about: a lineup key, empty for the player.
    pub about: String,
    /// Who did it to them, the same way; `None`: nobody did.
    pub by: Option<String>,
    /// The game's id on the wire.
    pub id_of_game: String,
    /// Seconds since 1970.
    pub at: u64,
}

/// What the pages show of the table talk and the trophies (`BuddyUi::talk`).
#[derive(Debug, Clone, Default)]
pub struct Shown {
    /// Home's line.
    pub home: Option<Ruling>,
    /// Lineup keys of those in court today; empty is the player.
    pub court: Vec<String>,
    /// The player's own trophies.
    pub holds: Vec<String>,
}

/// The rulings this PC can read out, oldest first. A game or word it doesn't
/// know, or a friend who isn't in the lineup, leaves the ruling out.
/// `me`: the player's lineup key; `name`: what others call them.
pub fn rulings(moments: &[Line], friends: &[Friend], me: &str, name: &str) -> Vec<Ruling> {
    // `Some(None)`: the reader.
    let who = |key: &str| match key == me {
        true => Some(None),
        false => friends
            .iter()
            .find(|f| f.key == key)
            .map(|f| Some(lineup::owner(f))),
    };
    moments
        .iter()
        .filter_map(|line| {
            let about = who(&line.about)?;
            let by = match &line.by {
                Some(key) => Some(who(key)?),
                None => None,
            };
            let ruling = lines::ruling(&line.game, &line.word)?;
            let words = lines::fill(ruling, line.id, about, by, line.n)?;
            let game = lines::title(&line.game)?;
            let named = lines::fill(
                ruling,
                line.id,
                about.or(Some(name)),
                by.map(|by| by.or(Some(name))),
                line.n,
            )?;
            let copy = format!("Thaw & Order, {game}: {named}");
            let about = if line.about == me {
                String::new()
            } else {
                line.about.clone()
            };
            let by = line.by.as_ref().map(|key| {
                if key == me {
                    String::new()
                } else {
                    key.clone()
                }
            });
            Some(Ruling {
                id: line.id,
                game,
                words,
                copy,
                about,
                by,
                id_of_game: line.game.clone(),
                at: line.at,
            })
        })
        .collect()
}

fn court(rulings: &[Ruling], now: u64) -> Vec<String> {
    rulings
        .iter()
        .filter(|r| now < r.at.saturating_add(IN_COURT))
        .map(|r| r.about.clone())
        .collect()
}

/// "Sam beat Waffles at chess while you were out." `won`: the friend won.
pub fn away_words(friend: &str, mine: &str, game: &str, won: bool) -> String {
    let (winner, loser) = if won { (friend, mine) } else { (mine, friend) };
    format!("{winner} beat {loser} at {game} while you were out.")
}

/// "Just now", "5 min ago".
fn ago(secs: u64) -> String {
    match secs {
        0..60 => "Just now".to_owned(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86_400 => format!("{} h ago", secs / 3600),
        _ => format!("{} ago", kit::plural((secs / 86_400) as usize, "day")),
    }
}

/// The widest a ruling's card is, at the usual size.
const WIDEST: f32 = 900.0;

/// The whole list, newest first, `by` times its usual size.
pub(super) fn list(ui: &mut egui::Ui, rulings: &[Ruling], now: u64, by: f32) {
    ui.set_max_width(ui.available_width().min(WIDEST * by));
    kit::section_label_scaled(ui, "Thaw & Order", by);
    ui.add_space(space::S * by);
    if rulings.is_empty() {
        ui.label(
            RichText::new("The court has nothing on its desk. Play someone and give it work.")
                .font(text(14.0 * by))
                .color(kit::pal::muted()),
        );
        return;
    }
    for ruling in rulings.iter().rev() {
        kit::card_scaled(ui, by, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(ruling.game)
                        .font(text_strong(13.0 * by))
                        .color(kit::pal::amber()),
                );
                ui.label(
                    RichText::new(ago(now.saturating_sub(ruling.at)))
                        .font(text(12.0 * by))
                        .color(kit::pal::muted()),
                );
            });
            ui.label(
                RichText::new(&ruling.words)
                    .font(text(15.0 * by))
                    .color(kit::pal::text()),
            );
            if kit::link(ui, "Copy", kit::accent(), true) {
                ui.ctx().copy_text(ruling.copy.clone());
            }
        });
        ui.add_space(space::S * by);
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl App {
    /// Every frame, also in the tray: what the last lineup says for Thaw &
    /// Order, the trophies, and "while you were away".
    pub(in crate::shell) fn talk_news(&mut self) {
        if !buddy::has_buddy(self.settings.get()) {
            self.buddy.talk = Shown::default();
            self.games.room.side.rulings.clear();
            return;
        }
        let settings = self.settings.get();
        let now = now_secs();
        let News { moments, away } = self.friends.talk();
        let name = settings
            .account
            .as_ref()
            .map_or("A friend", |a| a.name.as_str());
        let all = rulings(moments, self.friends.others(), &buddy::key(settings), name);
        let ids: Vec<u64> = all.iter().map(|r| r.id).collect();
        let mut seen = settings.talk.clone();
        // Nothing comes up where nobody is looking.
        let home = if self.page == Page::GameNight && !self.hidden && self.games.room.side.reading()
        {
            seen.read(&ids);
            None
        } else if self.page == Page::Home && !self.hidden {
            seen.surface(&ids, now)
        } else {
            self.buddy.talk.home.as_ref().map(|r| r.id)
        };
        let mine = settings.buddy.name.clone();
        let mut news = Vec::new();
        for one in away {
            let friend = self.friends.others().iter().find(|f| f.key == one.by);
            let (Some(friend), Some(game)) = (friend, lines::in_words(&one.game)) else {
                continue;
            };
            if seen.first_time(&one.id) {
                news.push(away_words(lineup::owner(friend), &mine, game, one.won));
            }
        }
        self.buddy.talk = Shown {
            home: all.iter().find(|r| Some(r.id) == home).cloned(),
            court: court(&all, now),
            holds: self.friends.holds().to_vec(),
        };
        self.games.room.side.rulings = all;
        if seen != self.settings.get().talk {
            self.settings.update(|s| s.talk = seen);
        }
        for body in news {
            self.notes
                .push(Level::Info, format!("{mine}: while you were out"), body);
        }
    }

    /// `do talk`: made-up friends with trophies, rulings and boards.
    #[cfg(feature = "ui-testing")]
    pub(in crate::shell) fn test_talk(&mut self, own: &[&str]) {
        use banada_core::talk::{Away, DETHRONED, FIRST_WIN, STREAK};
        if self.friends.others().is_empty() {
            self.friends.make_up(3);
        }
        let me = buddy::key(self.settings.get());
        let mine = me.clone();
        let keys: Vec<String> = self
            .friends
            .others()
            .iter()
            .map(|f| f.key.clone())
            .collect();
        let key = |i: usize| keys[i % keys.len()].clone();
        let now = now_secs();
        let line = |id, game: &str, word: &str, about: String, by: Option<String>, n, ago| Line {
            id,
            game: game.into(),
            word: word.into(),
            about,
            by,
            n,
            at: now - ago,
        };
        let moments = vec![
            line(1, "fleet", FIRST_WIN, key(2), None, 1, 2 * 86_400),
            line(3, "chess", DETHRONED, me, Some(key(1)), 4, 5 * 3600),
            line(5, "fourinarow", STREAK, key(0), Some(key(1)), 3, 600),
        ];
        let away = vec![Away {
            id: "away-9".into(),
            game: "chess".into(),
            by: key(0),
            won: false,
            at: now - 900,
        }];
        let words = |list: &[&str]| list.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let theirs = vec![
            words(&[
                "chess",
                "tusk",
                "chess_gold",
                "chess_silver",
                "chess_bronze",
                "dice_bronze",
                "three_nights",
            ]),
            words(&["dice", "cards_bronze", "every_game"]),
            words(&["fleet_bronze"]),
        ];
        self.friends
            .test_talk(&mine, News { moments, away }, words(own), theirs);
        self.games.room.side.fake = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Buddy, Card};

    fn friend(key: &str, owner: &str) -> Friend {
        let card = Card {
            name: "Pixel".into(),
            buddy: Buddy::of(key),
            days: 1,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        };
        Friend {
            key: key.into(),
            owner: owner.into(),
            card,
            here: true,
            treats: false,
            status: None,
            pc: None,
            news: None,
            song: None,
            jam: None,
            crown: false,
            spot: vec![],
            at_table: false,
            at_holdem: false,
            tusk: false,
            night_crown: false,
            standing: None,
            holds: vec![],
            at: None,
        }
    }

    fn line(id: u64, word: &str, about: &str, by: Option<&str>) -> Line {
        Line {
            id,
            game: "chess".into(),
            word: word.into(),
            about: about.into(),
            by: by.map(str::to_owned),
            n: 3,
            at: 1000,
        }
    }

    #[test]
    fn rulings_name_people_and_skip_what_is_unknown() {
        let friends = [friend("v", "Vince"), friend("z", "Zach")];
        let moments = [
            line(3, "streak", "v", Some("z")),
            line(4, "something_newer", "v", Some("z")),
            line(5, "streak", "gone", Some("z")),
            line(6, "streak", "v", None),
            line(7, "dethroned", "me", Some("z")),
            Line {
                game: "chutes".into(),
                ..line(8, "streak", "v", Some("z"))
            },
        ];
        let got = rulings(&moments, &friends, "me", "Ash");
        assert_eq!(got.iter().map(|r| r.id).collect::<Vec<_>>(), [3, 7]);
        assert_eq!(
            got[0].words,
            "Zach beat Vince 3 times running. The court calls it a habit."
        );
        assert_eq!(
            got[1].words,
            "Let the record show that your trophy now lives with Zach."
        );
        assert_eq!((got[0].about.as_str(), got[1].about.as_str()), ("v", ""));
        // The same id reads the same, and "you" starts a sentence with a capital.
        assert_eq!(rulings(&moments, &friends, "me", "Ash"), got);
        let mine = rulings(&[line(3, "streak", "v", Some("me"))], &friends, "me", "Ash");
        assert_eq!(
            mine[0].words,
            "You beat Vince 3 times running. The court calls it a habit."
        );
        assert_eq!(court(&got, 1000 + IN_COURT - 1), ["v", ""]);
        assert!(court(&got, 1000 + IN_COURT).is_empty());
    }

    #[test]
    fn every_book_word_fills_without_holes() {
        for word in ["streak", "dethroned", "first_win"] {
            let lines = lines::ruling("chess", word).unwrap();
            assert_eq!(lines.len(), 3);
            for id in 0..3 {
                for (about, by) in [(Some("Vince"), Some(None)), (None, Some(Some("Zach")))] {
                    let words = lines::fill(lines, id, about, by, 2).unwrap();
                    assert!(!words.contains('{'), "{words}");
                }
            }
        }
    }

    #[test]
    fn away_news_reads_both_ways() {
        assert_eq!(
            away_words("Sam", "Waffles", "chess", true),
            "Sam beat Waffles at chess while you were out."
        );
        assert_eq!(
            away_words("Sam", "Waffles", "chess", false),
            "Waffles beat Sam at chess while you were out."
        );
    }
}

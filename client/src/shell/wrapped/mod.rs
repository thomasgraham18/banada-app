//! Banada Wrapped, the 2026 edition "The First Winter": a parcel on Home, up
//! to four full-window cards (`view`), a postcard to keep (`postcard`) and a
//! shelf of keepsakes on the buddy's page.
//!
//! Everything shown comes from the year files (`services::year`) and from the
//! buddy as it is now. Nothing here is sent anywhere.

pub mod postcard;
mod view;

use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use banada_core::pc::days_since_1970;
use eframe::egui::{Color32, ColorImage, TextureHandle};

use crate::services::{
    settings::Settings,
    year::{self, FirstWinter, Year},
};
use banada_ui::{self as kit, buddy::Dressed};

use super::buddy;

/// The day Banada first opened its door to anyone.
const OPENED: &str = "2026-12-18";
/// The year of the First Winter.
pub const FIRST: u16 = 2026;
/// How often the year files are looked at again.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// Which year's Wrapped is on show on this local date ("YYYY-MM-DD"), if any.
/// The first one runs from the release until January 31; later ones from
/// December 15 to January 15.
pub fn edition(today: &str) -> Option<u16> {
    days_since_1970(today)?;
    let year = year::year_of(today)?;
    let day = today.get(5..)?;
    if (today >= OPENED && year == FIRST) || (year == FIRST + 1 && day <= "01-31") {
        Some(FIRST)
    } else if year > FIRST && day >= "12-15" {
        Some(year)
    } else if year > FIRST + 1 && day <= "01-15" {
        Some(year - 1)
    } else {
        None
    }
}

/// Is this the owner's own PC? Only there is Banada Admin set up, and that
/// needs no name or id of anyone in the app. Looked for once.
fn owners_pc() -> bool {
    static OWNERS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if crate::services::pretend::on() {
        return false;
    }
    *OWNERS.get_or_init(|| {
        std::env::var_os("APPDATA").is_some_and(|dir| has_admin(std::path::Path::new(&dir)))
    })
}

/// Has Banada Admin saved its settings under this `%APPDATA%`?
fn has_admin(appdata: &std::path::Path) -> bool {
    appdata.join("banada-admin").join("config.json").is_file()
}

/// "Dec 21" for "2026-12-21".
fn short_date(day: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    days_since_1970(day)?;
    let month: usize = day.get(5..7)?.parse().ok()?;
    let date: u32 = day.get(8..10)?.parse().ok()?;
    Some(format!("{} {date}", MONTHS.get(month.checked_sub(1)?)?))
}

/// Minutes as "40 min" or "14 h".
pub fn time_played(minutes: u32) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h", minutes / 60)
    }
}

pub use super::snow_run::metres;

pub fn count(n: u32, one: &str, many: &str) -> String {
    format!(
        "{} {}",
        banada_ui::format::thousands(n),
        if n == 1 { one } else { many }
    )
}

/// One of the cards.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub eyebrow: &'static str,
    pub big: String,
    pub label: String,
    /// What the buddy says on it.
    pub says: &'static str,
    pub color: Color32,
}

/// The cards there is something to say on, in order. `name`: the buddy's.
pub fn cards(winter: &FirstWinter, name: &str) -> Vec<Card> {
    let mut cards = Vec::new();
    let since = winter.since.as_str();
    let since_known = days_since_1970(since).is_some() && since < "2027-01-01";
    if let Some((first, opened)) = days_since_1970(since)
        .zip(days_since_1970(OPENED))
        .filter(|_| since_known && since >= OPENED)
    {
        cards.push(Card {
            eyebrow: "You were early",
            big: format!("Day {}", first - opened + 1),
            label: "of Banada, when you first came in".to_owned(),
            says: "The paint was still wet.",
            color: kit::accent(),
        });
    }
    if winter.days > 0 || winter.played > 0 {
        let (big, label) = match (winter.days, winter.played) {
            (0, played) => (time_played(played), "played".to_owned()),
            (days, 0) => (count(days, "day", "days"), "at the igloo".to_owned()),
            (days, played) => (
                count(days, "day", "days"),
                format!("at the igloo \u{b7} {} played", time_played(played)),
            ),
        };
        cards.push(Card {
            eyebrow: "So far",
            big,
            label,
            says: "A short winter. A good one.",
            color: kit::pal::mint(),
        });
    }
    if winter.best > 0 || winter.nights_cleared > 0 {
        let nights = count(winter.nights_cleared, "Night", "Nights");
        let (big, label) = match (winter.best, winter.nights_cleared) {
            (0, _) => (nights, "cleared in Polar Pulse".to_owned()),
            (best, 0) => (metres(best), "best slide".to_owned()),
            (best, _) => (metres(best), format!("best slide \u{b7} {nights} cleared")),
        };
        cards.push(Card {
            eyebrow: "On the ice",
            big,
            label,
            says: "We are only warming up.",
            color: kit::pal::violet(),
        });
    }
    let mut us = Vec::new();
    if let Some(date) = short_date(since).filter(|_| since_known) {
        us.push(format!("hatched {date}"));
    }
    if winter.pets > 0 {
        us.push(format!("petted {}", count(winter.pets, "time", "times")));
    }
    if !name.is_empty() && !us.is_empty() {
        cards.push(Card {
            eyebrow: "Us",
            big: name.to_owned(),
            label: us.join(" \u{b7} "),
            says: "Same time next year?",
            color: kit::pal::amber(),
        });
    }
    cards
}

/// The names of the friends who were in at the same time, in the alphabet's
/// order and nothing else: no counts, no ranking.
fn friends_of(year: &Year) -> Vec<String> {
    let mut names: Vec<String> = year
        .friends
        .values()
        .map(|p| p.name.clone())
        .filter(|n| !n.is_empty())
        .collect();
    names.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
    names
}

/// What the year files hold for whoever the buddy belongs to.
#[derive(Default)]
pub struct Files {
    pub winter: Option<Year>,
    /// The year being counted now, and its days so far (from 2027 on).
    pub running: Option<(u16, u32)>,
}

impl Files {
    fn read(who: &str, today: &str) -> Files {
        let running = year::year_of(today)
            .filter(|y| *y > FIRST && year::years(who, today).contains(y))
            .and_then(|y| Year::load(who, y).map(|found| (y, found.total_days())))
            .filter(|(_, days)| *days > 0);
        Files {
            winter: Year::load(who, FIRST),
            running,
        }
    }

    fn first_winter(&self) -> Option<&FirstWinter> {
        self.winter.as_ref().and_then(|y| y.first_winter.as_ref())
    }
}

/// What the buddy's page shows of all this.
#[derive(Clone, Copy, Default)]
pub struct Shelf {
    /// The "Founding friend" stamp.
    pub founding: bool,
    /// There is a First Winter to open again.
    pub winter: bool,
    pub running: Option<(u16, u32)>,
}

/// The postcard as last drawn: the same pixels for the preview, the copy and
/// the saved file.
pub struct Picture {
    of: (postcard::Data, postcard::Lines),
    pub image: std::sync::Arc<ColorImage>,
    pub rgba: std::sync::Arc<Vec<u8>>,
    pub texture: TextureHandle,
}

#[derive(Default)]
pub struct Wrapped {
    open: bool,
    /// The card being looked at; one past the last is the postcard. Kept when
    /// the player leaves.
    place: usize,
    pub lines: postcard::Lines,
    picture: Option<Picture>,
    files: Files,
    looked: Option<(Instant, String)>,
    /// What copying or saving said.
    note: Option<String>,
    saving: Option<Receiver<Option<String>>>,
    /// For now only the owner sees any of Wrapped (`owners_pc`). The counting
    /// goes on for everyone.
    pub shown: bool,
    /// Debug builds, `BANADA_BUDDY_PREVIEW`: made-up numbers.
    #[cfg(debug_assertions)]
    preview: bool,
}

impl Wrapped {
    /// Look at the year files again, now and then.
    pub fn refresh(&mut self, settings: &Settings) {
        #[cfg(debug_assertions)]
        if self.preview {
            return;
        }
        self.shown = self.shown || owners_pc();
        let who = year::who(settings);
        if self
            .looked
            .as_ref()
            .is_some_and(|(at, of)| *of == who && at.elapsed() < LOOK_AGAIN)
        {
            return;
        }
        if self.looked.as_ref().is_some_and(|(_, of)| *of != who) {
            // Somebody else's: nothing of the last one's stays.
            (self.open, self.place, self.picture, self.note) = (false, 0, None, None);
            self.lines = Default::default();
        }
        self.files = Files::read(&who, &crate::services::local_date());
        self.looked = Some((Instant::now(), who));
    }

    /// The cards of this player's First Winter. Empty: there is none.
    fn cards(&self, settings: &Settings) -> Vec<Card> {
        if !buddy::has_buddy(settings) {
            return Vec::new();
        }
        self.files
            .first_winter()
            .map_or_else(Vec::new, |w| cards(w, &settings.buddy.name))
    }

    /// Should the parcel be on Home? With how many cards are in it.
    pub fn parcel(&self, settings: &Settings, today: &str) -> Option<usize> {
        let in_time = edition(today) == Some(FIRST);
        #[cfg(debug_assertions)]
        let in_time = in_time || self.preview;
        Some(self.cards(settings).len()).filter(|n| self.shown && in_time && *n > 0)
    }

    pub fn shelf(&self, settings: &Settings) -> Shelf {
        if !self.shown {
            return Shelf::default();
        }
        Shelf {
            founding: year::founding_friend(&settings.buddy, self.files.winter.as_ref()),
            winter: !self.cards(settings).is_empty(),
            running: self.files.running,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// From Home: where the player left it.
    pub fn unwrap(&mut self) {
        self.open = true;
        self.note = None;
    }

    /// From the shelf: straight to the postcard.
    pub fn keepsake(&mut self, settings: &Settings) {
        self.unwrap();
        self.place = self.cards(settings).len();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.picture = None;
    }

    /// What can go on the postcard. No shells: there is no place for them.
    fn postcard_data(&self, settings: &Settings, dressed: Dressed) -> Option<postcard::Data> {
        let winter = self.files.first_winter()?;
        let friends = self
            .files
            .winter
            .as_ref()
            .map(friends_of)
            .unwrap_or_default();
        let player = settings
            .account
            .as_ref()
            .and_then(|me| me.name.split_whitespace().next().map(str::to_owned));
        Some(postcard::Data::new(
            winter,
            &settings.buddy.name,
            player,
            dressed,
            friends,
        ))
    }

    /// Debug builds: `wrapped-home`, `wrapped-1` to `wrapped-4`,
    /// `wrapped-card` (the postcard, `wrapped-friends` with their names on it)
    /// and `wrapped-shelf`, all with made-up numbers. True for the shelf.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&mut self) -> Option<bool> {
        let words = std::env::var("BANADA_BUDDY_PREVIEW").ok()?;
        let word = words
            .split_whitespace()
            .find_map(|w| w.strip_prefix("wrapped-"))?;
        (self.preview, self.shown) = (true, true);
        let winter = FirstWinter {
            days: 9,
            since: "2026-12-21".into(),
            played: 14 * 60 + 20,
            best: 620,
            nights_cleared: 2,
            pets: 37,
            hats: vec!["toque".into(), "goggles".into()],
            packs: [("Dirt Town".to_owned(), 600), ("Sky Camp".to_owned(), 200)].into(),
            ..Default::default()
        };
        let friends = ["Sam", "Jess", "Mike"]
            .iter()
            .map(|n| {
                (
                    n.to_string(),
                    year::Pal {
                        name: n.to_string(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        self.files = Files {
            winter: Some(Year {
                year: FIRST,
                first_winter: Some(winter),
                friends,
                ..Default::default()
            }),
            running: None,
        };
        match word {
            "home" => {}
            "shelf" => {
                self.files.running = Some((2027, 41));
                return Some(true);
            }
            "card" | "friends" => {
                self.open = true;
                self.place = 4;
                self.lines.friends = word == "friends";
            }
            n => {
                self.open = true;
                self.place = n.parse::<usize>().unwrap_or(1).saturating_sub(1);
            }
        }
        Some(false)
    }
}

#[cfg(test)]
mod tests;

//! What the buddy remembers of its player, so it can bring it up later: when
//! Banada is opened, the packs played, the friends who came by, and moments
//! worth a "remember when". Kept in `settings.json` with the buddy and never
//! sent anywhere. Everything here is capped, so the file stays small.

use std::collections::BTreeMap;

use banada_core::pc::days_since_1970;
use serde::{Deserialize, Serialize};

/// It doesn't say a line again until this many others were said.
const SAID: usize = 120;
const MOMENTS: usize = 60;
const PACKS: usize = 20;
const PALS: usize = 40;
/// A moment is old enough to be remembered after this many days, and isn't
/// brought up again for `RETELL`.
const OLD: u64 = 10;
const RETELL: u64 = 90;

/// A part of the day, as people live it: 3 AM still belongs to the night.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Morning,
    Afternoon,
    Evening,
    Night,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Morning, Part::Afternoon, Part::Evening, Part::Night];

    pub fn of(hour: u16) -> Part {
        match hour {
            5..=11 => Part::Morning,
            12..=17 => Part::Afternoon,
            18..=22 => Part::Evening,
            _ => Part::Night,
        }
    }
}

/// Something that happened: `kind` is what (`feat`, `stage`, `days`,
/// `year`, `best`, `pack`, `long`, `late`, `friend`), `detail` which one.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub day: String,
    pub kind: String,
    pub detail: String,
    /// When it was last brought up.
    pub told: String,
}

/// A friend who was in Banada at the same time.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pal {
    pub days: u32,
    pub last: String,
}

/// How far a running joke is.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct JokeAt {
    /// Steps told.
    pub told: usize,
    pub day: String,
}

/// How far the buddy is with its story (`shell::buddy::tale`).
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StoryAt {
    /// Whose story this is: another kind of buddy starts over.
    pub species: String,
    /// Chapters heard to their end.
    pub heard: usize,
    /// The day the last one ended.
    pub day: String,
    /// Beats of the coming one said so far. Not written down: a chapter cut
    /// short by closing Banada starts again.
    #[serde(skip)]
    pub beat: usize,
    /// The Elder's line about it was said.
    pub elder: bool,
}

/// What Mr. Walrus has let slip.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WalrusAt {
    /// The last day he had something to say to the player sitting down.
    pub day: String,
    /// His lines shown, oldest first (`line_id`).
    pub said: Vec<u32>,
    /// He gave his name.
    pub named: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memories {
    /// The player asked it to be quiet.
    pub quiet: bool,
    /// The last day Banada was opened, and how many days before that one was
    /// the visit before it.
    pub seen: String,
    pub away: u64,
    /// Days in a row, today included. Only ever mentioned while it grows.
    pub in_a_row: u32,
    /// How often Banada was opened today.
    pub visits: u32,
    /// Days it was first opened in the morning, afternoon, evening, night.
    pub parts: [u32; 4],
    /// Minutes played, by the pack's name.
    pub packs: BTreeMap<String, u32>,
    /// By `Friend::key`, a hash.
    pub pals: BTreeMap<String, Pal>,
    pub moments: Vec<Moment>,
    /// Still to be told: the same words as a moment's kind and detail.
    pub news: Vec<(String, String)>,
    /// Lines said lately, oldest first (`line_id`).
    pub said: Vec<u32>,
    pub jokes: BTreeMap<String, JokeAt>,
    /// The last day a joke went on, and the last day it remembered something.
    pub joked: String,
    pub recalled: String,
    pub pets: u32,
    /// The last day it said something unhinged, and how many that day.
    pub unhinged_day: String,
    pub unhinged_today: u32,
    pub story: StoryAt,
    pub walrus: WalrusAt,
}

/// Days from `then` to `now` (both "YYYY-MM-DD"); 0 if either is no date or
/// the clock went back.
pub fn days_between(then: &str, now: &str) -> u64 {
    days_since_1970(now)
        .zip(days_since_1970(then))
        .map_or(0, |(now, then)| now.saturating_sub(then))
}

/// 0 is Sunday.
pub fn weekday(day: &str) -> u64 {
    // 1970 began on a Thursday.
    (days_since_1970(day).unwrap_or(0) + 4) % 7
}

/// A line's short name in the file: FNV-1a, which stays the same between
/// versions (the standard library's hash may not).
pub fn line_id(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

impl Memories {
    /// Banada was opened (or came back from the tray). True for the first
    /// visit of a day.
    pub fn visit(&mut self, today: &str, hour: u16) -> bool {
        if self.seen == today {
            self.visits = self.visits.saturating_add(1);
            return false;
        }
        let first = self.seen.is_empty();
        self.away = if first {
            0
        } else {
            days_between(&self.seen, today)
        };
        self.in_a_row = if self.away == 1 {
            self.in_a_row.saturating_add(1)
        } else {
            1
        };
        self.visits = 1;
        self.seen = today.to_owned();
        let part = Part::of(hour);
        self.parts[part as usize] = self.parts[part as usize].saturating_add(1);
        if matches!(hour, 2..=4) {
            self.happened(today, "late", "");
        }
        true
    }

    /// The part of the day Banada is mostly opened in, once that is clear.
    pub fn usual_part(&self) -> Option<Part> {
        let all: u32 = self.parts.iter().sum();
        let most = Part::ALL
            .into_iter()
            .max_by_key(|p| self.parts[*p as usize])?;
        (all >= 8 && self.parts[most as usize] * 10 >= all * 6).then_some(most)
    }

    /// Another minute of this pack. `today`: minutes played today, this one
    /// included.
    pub fn played(&mut self, pack: &str, today_minutes: u32, today: &str) {
        if !self.packs.contains_key(pack) {
            if self.packs.len() >= PACKS {
                let least = self
                    .packs
                    .iter()
                    .min_by_key(|(_, m)| **m)
                    .map(|(k, _)| k.clone());
                least.map(|k| self.packs.remove(&k));
            }
            self.happened(today, "pack", pack);
        }
        let minutes = self.packs.entry(pack.to_owned()).or_default();
        *minutes = minutes.saturating_add(1);
        if today_minutes == 180 {
            self.happened(today, "long", pack);
        }
    }

    /// The pack played most: its name and minutes.
    pub fn favourite(&self) -> Option<(&str, u32)> {
        self.packs
            .iter()
            .max_by_key(|(_, m)| **m)
            .map(|(name, m)| (name.as_str(), *m))
    }

    /// Does this friend being here change anything? (Asked every frame.)
    pub fn is_new_today(&self, key: &str, today: &str) -> bool {
        self.pals.get(key).is_none_or(|p| p.last != today)
    }

    pub fn met(&mut self, key: &str, owner: &str, today: &str) {
        if !self.pals.contains_key(key) {
            if self.pals.len() >= PALS {
                let oldest = self
                    .pals
                    .iter()
                    .min_by(|a, b| a.1.last.cmp(&b.1.last))
                    .map(|(k, _)| k.clone());
                oldest.map(|k| self.pals.remove(&k));
            }
            // Someone without a name isn't worth remembering out loud.
            if !owner.is_empty() {
                self.happened(today, "friend", owner);
            }
        }
        let pal = self.pals.entry(key.to_owned()).or_default();
        pal.days = pal.days.saturating_add(1);
        pal.last = today.to_owned();
    }

    /// Something worth remembering. The same thing is kept once.
    pub fn happened(&mut self, today: &str, kind: &str, detail: &str) {
        if self
            .moments
            .iter()
            .any(|m| m.kind == kind && m.detail == detail)
        {
            return;
        }
        if self.moments.len() >= MOMENTS {
            // One it already told, else the oldest. A growing moment stays:
            // its keepsake says the day it came.
            let goes = |m: &&Moment| m.kind != "moment";
            let told = self
                .moments
                .iter()
                .position(|m| goes(&m) && !m.told.is_empty());
            let out = told
                .or_else(|| self.moments.iter().position(|m| goes(&m)))
                .unwrap_or(0);
            self.moments.remove(out);
        }
        self.moments.push(Moment {
            day: today.to_owned(),
            kind: kind.to_owned(),
            detail: detail.to_owned(),
            told: String::new(),
        });
    }

    /// The same, and it is bursting to tell.
    pub fn news(&mut self, today: &str, kind: &str, detail: &str) {
        self.happened(today, kind, detail);
        let news = (kind.to_owned(), detail.to_owned());
        if !self.news.contains(&news) {
            self.news.push(news);
        }
        // After a long time in the tray: only the newest few.
        let extra = self.news.len().saturating_sub(4);
        self.news.drain(..extra);
    }

    /// Moments old enough to remember, not brought up lately.
    pub fn old_moments<'a>(&'a self, today: &'a str) -> impl Iterator<Item = &'a Moment> {
        self.moments.iter().filter(move |m| {
            days_between(&m.day, today) >= OLD
                && (m.told.is_empty() || days_between(&m.told, today) >= RETELL)
        })
    }

    pub fn said(&mut self, id: u32) {
        self.said.retain(|s| *s != id);
        self.said.push(id);
        let extra = self.said.len().saturating_sub(SAID);
        self.said.drain(..extra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_notices_when_you_come_and_go() {
        let mut m = Memories::default();
        m.visit("2027-01-01", 20);
        assert_eq!((m.away, m.in_a_row, m.visits), (0, 1, 1));
        m.visit("2027-01-01", 21);
        assert_eq!((m.away, m.visits), (0, 2));
        m.visit("2027-01-02", 20);
        m.visit("2027-01-03", 20);
        assert_eq!((m.away, m.in_a_row), (1, 3));
        m.visit("2027-01-20", 9);
        assert_eq!((m.away, m.in_a_row, m.visits), (17, 1, 1));
        // A clock set back is no long time away.
        m.visit("2027-01-05", 9);
        assert_eq!(m.away, 0);
    }

    #[test]
    fn a_habit_needs_some_days_to_show() {
        let mut m = Memories::default();
        for day in 1..=7 {
            m.visit(&format!("2027-01-{day:02}"), 20);
        }
        assert_eq!(m.usual_part(), None);
        m.visit("2027-01-08", 21);
        assert_eq!(m.usual_part(), Some(Part::Evening));
        assert_eq!(
            [4, 5, 12, 18, 23, 2].map(Part::of),
            [
                Part::Night,
                Part::Morning,
                Part::Afternoon,
                Part::Evening,
                Part::Night,
                Part::Night
            ]
        );
    }

    #[test]
    fn moments_are_kept_once_and_told_when_old() {
        let mut m = Memories::default();
        m.played("Snowpack", 1, "2027-01-01");
        m.played("Snowpack", 2, "2027-01-01");
        m.happened("2027-01-09", "pack", "Snowpack");
        assert_eq!(m.moments.len(), 1);
        assert_eq!(m.favourite(), Some(("Snowpack", 2)));
        assert_eq!(m.old_moments("2027-01-10").count(), 0);
        assert_eq!(m.old_moments("2027-01-11").count(), 1);
        m.moments[0].told = "2027-01-11".into();
        assert_eq!(m.old_moments("2027-02-11").count(), 0);
        assert_eq!(m.old_moments("2027-05-11").count(), 1);
    }

    #[test]
    fn nothing_grows_without_end() {
        let mut m = Memories::default();
        for i in 0..500u32 {
            m.happened("2027-01-01", "feat", &i.to_string());
            m.news("2027-01-01", "feat", &i.to_string());
            m.met(&i.to_string(), "Sam", "2027-01-01");
            m.played(&i.to_string(), 1, "2027-01-01");
            m.said(i);
        }
        assert!(
            m.moments.len() <= MOMENTS
                && m.pals.len() <= PALS
                && m.packs.len() <= PACKS
                && m.said.len() <= SAID
                && m.news.len() <= 4
        );
    }

    #[test]
    fn weekdays() {
        // 2026-12-21 is a Monday, 2026-12-20 a Sunday.
        assert_eq!((weekday("2026-12-21"), weekday("2026-12-20")), (1, 0));
    }
}

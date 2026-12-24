//! The count of each year, for Banada Wrapped: `<data>\years\<who>\<year>.json`.
//!
//! **It stays on this PC.** Recording sends nothing, and none of it may ever go
//! into diagnostics, reports, the buddy's `Keep` or its card. The log gets no
//! names and nothing that was counted.
//!
//! `<who>` is the account the buddy belongs to (`Settings::buddy_of`), or
//! `local` before anyone signed in; the first sign-in takes `local` over.
//!
//! Events are queued where they happen (`SettingsStore::note`, `Igloo`), each
//! with its own local date, and `App::poll` hands them to the `Recorder`, which
//! puts each into the year of that date. Days are a set of dates, so a clock
//! turned back can't count one twice. Nothing is ever finalised: a year is past
//! only compared with today. A damaged file is set aside and one from a newer
//! Banada is never written over. A file that can't be read or written costs a
//! log line, nothing else.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use banada_core::{pc::days_since_1970, shells::Shells};
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::{account::patiently, log, memories::Part, settings::BuddySave, settings::Settings};
use crate::games::{blackjack::Outcome, save::IglooSave};

const SCHEMA: u32 = 1;
const LOCAL: &str = "local";
const MAX_BYTES: usize = 64 * 1024;
/// A file far too big to be ours isn't even read.
const MAX_READ: u64 = 4 * 1024 * 1024;
const PACKS: usize = 40;
const GAMES: usize = 100;
const FRIENDS: usize = 40;
const MOMENTS: usize = 60;
/// Longest pack or friend name kept, in characters.
const NAME: usize = 64;
/// The year of the First Winter, and the month after it in which the numbers
/// can still be copied.
const FIRST_WINTER: u16 = 2026;
const LATE_COPY: &str = "2027-01";
/// A file in use by another program is tried again this often; until then so
/// many events wait.
const TRY_AGAIN: Duration = Duration::from_secs(2);
const WAITING: usize = 2000;

// --------------------------------------------------------------- events ---

/// Something that counts towards a year.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// Banada was in front of the player, at this hour.
    Opened {
        hour: u16,
    },
    /// A minute of a game on this PC (`services::playtime`).
    Game {
        name: String,
    },
    /// A minute of a pack; `sitting`: minutes of it in a row, this one too.
    Minute {
        pack: String,
        sitting: u32,
    },
    Installed,
    Updated,
    Downloaded,
    Repair,
    Send,
    CheckPc,
    Help,
    /// The buddy grew up to this stage (`Stage::label`).
    Stage(String),
    /// A hat was earned (`Hat::word`).
    Hat(String),
    Pet,
    Slide {
        metres: u32,
        fish: u32,
    },
    /// A Night was cleared for the first time (from 0).
    Night(u8),
    Pearls(u32),
    /// Igloo 21 hands finished, and how many of them the Walrus won.
    Hands {
        played: u32,
        lost: u32,
    },
    Shells {
        earned: Shells,
        spent: Shells,
    },
    /// A friend (`Friend::key`, a hash) was in at the same time.
    Together {
        key: String,
        name: String,
    },
}

/// An event and the local date, "YYYY-MM-DD", it happened on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Note {
    pub day: String,
    pub event: Event,
}

/// What a change to the igloo's save means for the year. Winnings at the table
/// and the owner's gifts are not shells "earned" or "spent".
pub fn igloo_events(before: &IglooSave, after: &IglooSave) -> Vec<Event> {
    let mut events = Vec::new();
    let mut pearls = 0;
    for i in 0..after.nights.len() {
        let (was, is) = (before.night(i), after.night(i));
        if is.cleared && !was.cleared {
            events.extend(u8::try_from(i).map(Event::Night));
        }
        pearls += (0..3).filter(|p| is.pearls[*p] && !was.pearls[*p]).count() as u32;
    }
    if pearls > 0 {
        events.push(Event::Pearls(pearls));
    }
    if before.table != after.table {
        // Only when every place is finished, and then all of them at once.
        if after.table.over() && !before.table.rounds().eq(after.table.rounds()) {
            let hands = after.table.rounds().flat_map(|r| &r.hands);
            let lost = hands
                .clone()
                .filter(|h| {
                    matches!(
                        h.outcome,
                        Some(Outcome::Lose | Outcome::Bust | Outcome::Surrender)
                    )
                })
                .count();
            events.push(Event::Hands {
                played: hands.count() as u32,
                lost: lost as u32,
            });
        }
    } else if before.gifts == after.gifts && before.total() != after.total() {
        // With what is set aside (at the friends' table, or for the village):
        // holding isn't spending, nor is getting it back earning.
        events.push(Event::Shells {
            earned: after.total().saturating_sub(before.total()),
            spent: before.total().saturating_sub(after.total()),
        });
    }
    events
}

/// The pack being played without a break.
#[derive(Default)]
pub struct Sitting {
    now: Option<(String, u16, u32)>,
}

impl Sitting {
    /// Another minute of `pack` in `year`: how long this sitting is now. A
    /// different pack, or a new year, begins a new one.
    pub fn minute(&mut self, pack: &str, year: u16) -> u32 {
        let minutes = match &self.now {
            Some((p, y, m)) if p == pack && *y == year => m.saturating_add(1),
            _ => 1,
        };
        self.now = Some((pack.to_owned(), year, minutes));
        minutes
    }

    pub fn stop(&mut self) {
        self.now = None;
    }

    /// Stop if another pack is running now.
    pub fn playing(&mut self, pack: &str) {
        if self.now.as_ref().is_some_and(|(p, ..)| p != pack) {
            self.now = None;
        }
    }
}

// ----------------------------------------------------------------- days ---

/// The year of a date "YYYY-MM-DD", if it is one.
pub fn year_of(day: &str) -> Option<u16> {
    days_since_1970(day)?;
    day.get(..4)?.parse().ok()
}

/// A "MM-DD" as its place in a leap year, from 0.
fn day_index(day: &str) -> Option<usize> {
    const BEFORE: [usize; 12] = [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335];
    const LENGTH: [usize; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let (m, d) = day.split_once('-')?;
    let number = |s: &str| {
        (s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<usize>().ok())
            .flatten()
    };
    let (m, d) = (number(m)?.checked_sub(1)?, number(d)?);
    (m < 12 && (1..=LENGTH[m]).contains(&d)).then(|| BEFORE[m] + d - 1)
}

/// Some days of one year, small in the file: a bit for each, in hex.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DayBits(String);

impl DayBits {
    fn bytes(&self) -> [u8; 46] {
        let mut out = [0u8; 46];
        for (i, pair) in self.0.as_bytes().chunks(2).take(out.len()).enumerate() {
            out[i] = std::str::from_utf8(pair)
                .ok()
                .and_then(|p| u8::from_str_radix(p, 16).ok())
                .unwrap_or(0);
        }
        out
    }

    /// True if this "MM-DD" is new.
    fn insert(&mut self, day: &str) -> bool {
        let Some(i) = day_index(day) else {
            return false;
        };
        let mut bytes = self.bytes();
        if bytes[i / 8] & (1 << (i % 8)) != 0 {
            return false;
        }
        bytes[i / 8] |= 1 << (i % 8);
        self.0 = bytes.iter().map(|b| format!("{b:02x}")).collect();
        true
    }

    pub fn count(&self) -> u32 {
        self.bytes().iter().map(|b| b.count_ones()).sum()
    }
}

// ------------------------------------------------------------- the file ---

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Longest {
    pub minutes: u32,
    /// "MM-DD".
    pub day: String,
    pub pack: String,
}

/// A dated event worth a place on a card: `kind` is `stage` or `hat`.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub day: String,
    pub kind: String,
    pub what: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pal {
    /// The first name last seen; "" once they are gone from the lineup.
    pub name: String,
    /// The days they were in at the same time.
    pub days: DayBits,
}

/// The lifetime numbers as they stood at the end of 2026, the source of "The
/// First Winter".
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FirstWinter {
    pub days: u32,
    pub since: String,
    /// Minutes.
    pub played: u32,
    pub best: u32,
    pub brought: u32,
    pub fish: u32,
    pub slides: u32,
    pub tools: Vec<String>,
    pub hats: Vec<String>,
    pub feats: Vec<String>,
    /// Morning, afternoon, evening, night.
    pub parts: [u32; 4],
    pub packs: BTreeMap<String, u32>,
    pub pets: u32,
    /// Days in a row when it was copied (the run then, not the longest).
    pub in_a_row: u32,
    pub nights_cleared: u32,
    pub pearls: u32,
}

impl FirstWinter {
    pub fn of(buddy: &BuddySave, igloo: &IglooSave) -> Self {
        let memories = &buddy.memories;
        FirstWinter {
            days: buddy.days,
            since: buddy.since.clone(),
            played: buddy.played,
            best: buddy.best,
            brought: buddy.brought,
            fish: buddy.fish,
            slides: buddy.slides,
            tools: buddy.tools.clone(),
            hats: buddy.hats.iter().map(|h| h.word().to_owned()).collect(),
            feats: buddy.feats.iter().map(|f| f.word().to_owned()).collect(),
            parts: memories.parts,
            packs: memories
                .packs
                .iter()
                .map(|(name, m)| (short(name), *m))
                .collect(),
            pets: memories.pets,
            in_a_row: memories.in_a_row,
            nights_cleared: igloo.nights.iter().filter(|n| n.cleared).count() as u32,
            pearls: igloo
                .nights
                .iter()
                .flat_map(|n| n.pearls)
                .filter(|p| *p)
                .count() as u32,
        }
    }

    /// These newer numbers on top of what was copied before. Totals only go
    /// up: a buddy that comes back from the site after another account was
    /// signed in, or after the settings were lost, has forgotten its memories.
    fn on_top_of(mut self, old: &FirstWinter) -> Self {
        for (new, old) in [
            (&mut self.days, old.days),
            (&mut self.played, old.played),
            (&mut self.best, old.best),
            (&mut self.brought, old.brought),
            (&mut self.fish, old.fish),
            (&mut self.slides, old.slides),
            (&mut self.pets, old.pets),
            (&mut self.nights_cleared, old.nights_cleared),
            (&mut self.pearls, old.pearls),
        ] {
            *new = (*new).max(old);
        }
        self.parts = std::array::from_fn(|i| self.parts[i].max(old.parts[i]));
        if self.since.is_empty() || (!old.since.is_empty() && old.since < self.since) {
            self.since.clone_from(&old.since);
        }
        for (new, old) in [
            (&mut self.tools, &old.tools),
            (&mut self.hats, &old.hats),
            (&mut self.feats, &old.feats),
        ] {
            // In the order they came.
            let more: Vec<String> = new.drain(..).filter(|w| !old.contains(w)).collect();
            new.extend(old.iter().cloned().chain(more));
        }
        for (pack, minutes) in &old.packs {
            let now = self.packs.entry(pack.clone()).or_default();
            *now = (*now).max(*minutes);
        }
        while self.packs.len() > PACKS && drop_least(&mut self.packs, |m| *m) {}
        self
    }
}

/// Was this buddy here before 2027? Derived, never stored or sent. `winter`:
/// its 2026 file, for a buddy from before the day it moved in was kept.
pub fn founding_friend(buddy: &BuddySave, winter: Option<&Year>) -> bool {
    if buddy.since.is_empty() {
        buddy.days > 0 && winter.is_some_and(|y| y.first_winter.is_some())
    } else {
        buddy.since.as_str() < "2027-01-01"
    }
}

/// A field this version can't read gets its default, not the whole file.
fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).unwrap_or_default())
}

/// One year of one player.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Year {
    #[serde(deserialize_with = "lenient")]
    pub schema: u32,
    /// Which year; the file's name decides.
    #[serde(deserialize_with = "lenient")]
    pub year: u16,
    /// The days Banada was opened, "MM-DD".
    #[serde(deserialize_with = "lenient")]
    pub days: BTreeSet<String>,
    /// Days first opened in the morning, afternoon, evening, night.
    #[serde(deserialize_with = "lenient")]
    pub parts: [u32; 4],
    /// Days a friend was in at the same time, "MM-DD".
    #[serde(deserialize_with = "lenient")]
    pub company: BTreeSet<String>,
    /// Minutes of each game on this PC, January first.
    #[serde(
        deserialize_with = "lenient",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub games: BTreeMap<String, [u32; 12]>,
    /// Minutes played, by the pack's name.
    #[serde(deserialize_with = "lenient")]
    pub packs: BTreeMap<String, u32>,
    #[serde(deserialize_with = "lenient")]
    pub longest: Longest,
    #[serde(deserialize_with = "lenient")]
    pub installs: u32,
    #[serde(deserialize_with = "lenient")]
    pub updates: u32,
    #[serde(deserialize_with = "lenient")]
    pub downloads: u32,
    #[serde(deserialize_with = "lenient")]
    pub repairs: u32,
    #[serde(deserialize_with = "lenient")]
    pub sends: u32,
    #[serde(deserialize_with = "lenient")]
    pub checks: u32,
    #[serde(deserialize_with = "lenient")]
    pub helps: u32,
    #[serde(deserialize_with = "lenient")]
    pub moments: Vec<Moment>,
    #[serde(deserialize_with = "lenient")]
    pub pets: u32,
    /// Metres.
    #[serde(deserialize_with = "lenient")]
    pub best_slide: u32,
    #[serde(deserialize_with = "lenient")]
    pub slides: u32,
    #[serde(deserialize_with = "lenient")]
    pub fish: u32,
    /// Nights cleared for the first time this year.
    #[serde(deserialize_with = "lenient")]
    pub nights: BTreeSet<u8>,
    #[serde(deserialize_with = "lenient")]
    pub pearls: u32,
    #[serde(deserialize_with = "lenient")]
    pub hands: u32,
    #[serde(deserialize_with = "lenient")]
    pub hands_lost: u32,
    /// Shells: a private number, never on anything shared.
    #[serde(deserialize_with = "lenient")]
    pub earned: Shells,
    #[serde(deserialize_with = "lenient")]
    pub spent: Shells,
    /// By `Friend::key`.
    #[serde(deserialize_with = "lenient")]
    pub friends: BTreeMap<String, Pal>,
    #[serde(deserialize_with = "lenient", skip_serializing_if = "Option::is_none")]
    pub first_winter: Option<FirstWinter>,
    /// Fields added later, kept as they are.
    #[serde(flatten)]
    pub other: serde_json::Map<String, Value>,
}

/// A game's minutes over the whole year.
pub fn total(months: &[u32; 12]) -> u32 {
    months.iter().fold(0, |sum, m| sum.saturating_add(*m))
}

fn short(name: &str) -> String {
    name.chars().take(NAME).collect()
}

fn count(n: &mut u32, by: u32) {
    *n = n.saturating_add(by);
}

/// Make room for `key` in a capped map: the smallest entry goes.
fn make_room<V, W: Ord>(
    map: &mut BTreeMap<String, V>,
    key: &str,
    cap: usize,
    weight: impl Fn(&V) -> W,
) {
    if !map.contains_key(key) && map.len() >= cap {
        drop_least(map, weight);
    }
}

fn drop_least<V, W: Ord>(map: &mut BTreeMap<String, V>, weight: impl Fn(&V) -> W) -> bool {
    let least = map
        .iter()
        .min_by_key(|(_, v)| weight(v))
        .map(|(k, _)| k.clone());
    least.is_some_and(|k| map.remove(&k).is_some())
}

impl Year {
    fn new(year: u16) -> Self {
        Year {
            schema: SCHEMA,
            year,
            ..Year::default()
        }
    }

    /// Count one event that happened on `day` ("YYYY-MM-DD", of this year).
    /// True if anything changed.
    pub fn apply(&mut self, day: &str, event: &Event) -> bool {
        let Some(date) = day.get(5..).filter(|d| day_index(d).is_some()) else {
            return false;
        };
        let before = self.clone();
        match event {
            Event::Opened { hour } => {
                if self.days.insert(date.to_owned()) {
                    count(&mut self.parts[Part::of(*hour) as usize], 1);
                }
            }
            Event::Minute { pack, sitting } => {
                let pack = short(pack);
                make_room(&mut self.packs, &pack, PACKS, |m| *m);
                count(self.packs.entry(pack.clone()).or_default(), 1);
                if *sitting > self.longest.minutes {
                    self.longest = Longest {
                        minutes: *sitting,
                        day: date.to_owned(),
                        pack,
                    };
                }
            }
            Event::Game { name } => {
                let Some(month) = date
                    .get(..2)
                    .and_then(|m| m.parse::<usize>().ok())
                    .and_then(|m| m.checked_sub(1))
                else {
                    return false;
                };
                let name = short(name);
                make_room(&mut self.games, &name, GAMES, total);
                count(&mut self.games.entry(name).or_default()[month], 1);
            }
            Event::Installed => count(&mut self.installs, 1),
            Event::Updated => count(&mut self.updates, 1),
            Event::Downloaded => count(&mut self.downloads, 1),
            Event::Repair => count(&mut self.repairs, 1),
            Event::Send => count(&mut self.sends, 1),
            Event::CheckPc => count(&mut self.checks, 1),
            Event::Help => count(&mut self.helps, 1),
            Event::Stage(what) => self.moment(date, "stage", what),
            Event::Hat(what) => self.moment(date, "hat", what),
            Event::Pet => count(&mut self.pets, 1),
            Event::Slide { metres, fish } => {
                self.best_slide = self.best_slide.max(*metres);
                count(&mut self.slides, 1);
                count(&mut self.fish, *fish);
            }
            Event::Night(night) => {
                if *night < 64 {
                    self.nights.insert(*night);
                }
            }
            Event::Pearls(n) => count(&mut self.pearls, *n),
            Event::Hands { played, lost } => {
                count(&mut self.hands, *played);
                count(&mut self.hands_lost, *lost);
            }
            Event::Shells { earned, spent } => {
                self.earned += *earned;
                self.spent += *spent;
            }
            Event::Together { key, name } => {
                let key = short(key);
                self.company.insert(date.to_owned());
                make_room(&mut self.friends, &key, FRIENDS, |p| p.days.count());
                let pal = self.friends.entry(key).or_default();
                pal.days.insert(date);
                if !name.is_empty() {
                    pal.name = short(name);
                }
            }
        }
        *self != before
    }

    fn moment(&mut self, date: &str, kind: &str, what: &str) {
        if self.moments.len() < MOMENTS
            && !self
                .moments
                .iter()
                .any(|m| m.kind == kind && m.what == what)
        {
            self.moments.push(Moment {
                day: date.to_owned(),
                kind: kind.to_owned(),
                what: short(what),
            });
        }
    }

    /// Erase the names of friends who aren't among `here_still`. Their days
    /// stay, without a name. True if anything changed.
    fn forget_absent(&mut self, here_still: &BTreeSet<String>) -> bool {
        let mut changed = false;
        for (key, pal) in &mut self.friends {
            if !pal.name.is_empty() && !here_still.contains(key) {
                pal.name.clear();
                changed = true;
            }
        }
        changed
    }

    #[cfg_attr(not(test), allow(dead_code))] // the cards read these
    pub fn total_days(&self) -> u32 {
        self.days.len() as u32
    }

    /// Days opened in each month, January first.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn days_by_month(&self) -> [u32; 12] {
        let mut months = [0; 12];
        for day in &self.days {
            if let Some(m) = day
                .get(..2)
                .and_then(|m| m.parse::<usize>().ok())
                .and_then(|m| months.get_mut(m.wrapping_sub(1)))
            {
                *m += 1;
            }
        }
        months
    }

    /// 1 to 12; the earliest of equals. `None`: no day yet.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn busiest_month(&self) -> Option<u8> {
        let months = self.days_by_month();
        let most = months.into_iter().max().filter(|n| *n > 0)?;
        months.iter().position(|n| *n == most).map(|i| i as u8 + 1)
    }

    /// The most days in a row, within this year.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn longest_run(&self) -> u32 {
        let (mut best, mut run, mut last) = (0, 0, None);
        // "MM-DD" sorts by date.
        for day in self
            .days
            .iter()
            .filter_map(|d| days_since_1970(&format!("{:04}-{d}", self.year)))
        {
            run = if last.is_some_and(|l| l + 1 == day) {
                run + 1
            } else {
                1
            };
            best = best.max(run);
            last = Some(day);
        }
        best
    }

    /// The file's contents, within the size cap: the least important go first.
    fn to_bytes(&self) -> Vec<u8> {
        let mut year = self.clone();
        loop {
            // Plain data: this can't fail.
            let bytes = serde_json::to_vec_pretty(&year).unwrap_or_default();
            if bytes.len() <= MAX_BYTES
                || !(year.moments.pop().is_some()
                    || drop_least(&mut year.friends, |p| p.days.count())
                    || drop_least(&mut year.packs, |m| *m)
                    || drop_least(&mut year.games, total)
                    || !std::mem::take(&mut year.other).is_empty())
            {
                return bytes;
            }
        }
    }

    /// Read a year of `who` from the app's data folder, for showing. `None`:
    /// there is none this version can read.
    pub fn load(who: &str, year: u16) -> Option<Year> {
        Year::load_from(&super::dirs::data_dir().ok()?, who, year)
    }

    pub fn load_from(data: &Path, who: &str, year: u16) -> Option<Year> {
        match read(&file(data, who, year), year) {
            Read::Found(found) => Some(*found),
            _ => None,
        }
    }
}

/// The years `who` has a file for, oldest first, without any after `today`'s
/// (a clock that was set ahead can leave one).
pub fn years(who: &str, today: &str) -> Vec<u16> {
    super::dirs::data_dir().map_or_else(|_| Vec::new(), |data| years_in(&data, who, today))
}

pub fn years_in(data: &Path, who: &str, today: &str) -> Vec<u16> {
    let now = year_of(today).unwrap_or(0);
    all_years(&folder(data, who))
        .into_iter()
        .filter(|y| *y <= now)
        .collect()
}

fn all_years(dir: &Path) -> BTreeSet<u16> {
    let entries = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok);
    entries
        .filter_map(|e| {
            let name = e.file_name();
            let stem = name.to_str()?.strip_suffix(".json")?;
            (stem.len() == 4 && stem.bytes().all(|b| b.is_ascii_digit()))
                .then(|| stem.parse().ok())
                .flatten()
        })
        .collect()
}

/// Whose years these are.
pub fn who(settings: &Settings) -> String {
    folder_name(&settings.buddy_of)
}

/// An account's key as a folder's name. It comes from the site, so nothing that
/// could leave the folder gets through.
fn folder_name(key: &str) -> String {
    let safe: String = key
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(64)
        .collect();
    if safe.is_empty() {
        LOCAL.to_owned()
    } else {
        safe
    }
}

fn folder(data: &Path, who: &str) -> PathBuf {
    data.join("years").join(folder_name(who))
}

fn file(data: &Path, who: &str, year: u16) -> PathBuf {
    folder(data, who).join(format!("{year}.json"))
}

enum Read {
    Found(Box<Year>),
    Missing,
    Damaged,
    /// From a newer Banada: never written over.
    Newer,
    /// Locked, no permission: try again another time.
    Unreadable(ErrorKind),
}

fn read(path: &Path, year: u16) -> Read {
    let failed = |e: std::io::Error| {
        if e.kind() == ErrorKind::NotFound {
            Read::Missing
        } else {
            Read::Unreadable(e.kind())
        }
    };
    match fs::metadata(path) {
        Ok(m) if m.len() > MAX_READ => return Read::Damaged,
        Ok(_) => {}
        Err(e) => return failed(e),
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => return failed(e),
    };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return Read::Damaged;
    };
    if !value.is_object() {
        return Read::Damaged;
    }
    if value
        .get("schema")
        .and_then(Value::as_u64)
        .is_some_and(|s| s > u64::from(SCHEMA))
    {
        return Read::Newer;
    }
    if bytes.len() > MAX_BYTES {
        return Read::Damaged;
    }
    match serde_json::from_value::<Year>(value) {
        Ok(mut found) => {
            (found.schema, found.year) = (SCHEMA, year);
            found.days.retain(|d| day_index(d).is_some());
            found.company.retain(|d| day_index(d).is_some());
            Read::Found(Box::new(found))
        }
        Err(_) => Read::Damaged,
    }
}

// ------------------------------------------------------------ recording ---

fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut out = patiently(|| fs::File::create(&tmp))?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    patiently(|| fs::rename(&tmp, path))
}

type Saves = Sender<(PathBuf, Vec<u8>)>;

/// One thread writes in order; of several saves of a file only the newest.
/// One that fails is tried again with the next, and at the end. Dropping it
/// waits for the last one.
struct Saver(Option<(Saves, JoinHandle<()>)>);

impl Saver {
    fn start() -> Option<Saver> {
        let (tx, rx) = mpsc::channel::<(PathBuf, Vec<u8>)>();
        let thread = thread::Builder::new()
            .name("year".into())
            .spawn(move || {
                let mut left: BTreeMap<PathBuf, Vec<u8>> = BTreeMap::new();
                let mut told = false;
                loop {
                    let next = rx.recv();
                    let last = next.is_err();
                    left.extend(next);
                    left.extend(rx.try_iter());
                    left.retain(|path, bytes| {
                        let Err(e) = write(path, bytes) else {
                            return false;
                        };
                        // Once: the other errors in the diagnostics matter more.
                        if !std::mem::replace(&mut told, true) {
                            log::error(format!("year: couldn't save: {}", e.kind()));
                        }
                        true
                    });
                    if last {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Saver(Some((tx, thread))))
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        if let Some((tx, thread)) = self.0.take() {
            drop(tx);
            let _ = thread.join();
        }
    }
}

enum Slot {
    Open(Box<Year>),
    LeaveAlone,
}

/// Puts events into the files of whoever's buddy is on this PC.
pub struct Recorder {
    data: Option<PathBuf>,
    /// "" until `set_who` was called.
    who: String,
    /// Whose folder is written: `who`, or still `local` if that couldn't be
    /// moved (the next start tries again).
    home: String,
    years: BTreeMap<u16, Slot>,
    /// Files in use by another program, since when, and what waits for them.
    locked: BTreeMap<u16, Instant>,
    waiting: Vec<Note>,
    /// There was a file for a year after the First Winter's (looked up once).
    later: Option<bool>,
    saver: Option<Saver>,
    /// The lineup the names were last checked against.
    lineup: Option<BTreeSet<String>>,
    /// A file couldn't be read, and that was logged.
    told: bool,
}

impl Recorder {
    /// `data`: the app's data folder (`None`: nothing is kept).
    pub fn new(data: Option<PathBuf>) -> Self {
        Recorder {
            data,
            who: String::new(),
            home: String::new(),
            years: BTreeMap::new(),
            locked: BTreeMap::new(),
            waiting: Vec::new(),
            later: None,
            saver: None,
            lineup: None,
            told: false,
        }
    }

    /// Whose buddy this is now (`who`). Ask all the time: the first sign-in
    /// takes over what was counted before it.
    pub fn set_who(&mut self, who: &str) {
        if self.who == who {
            return;
        }
        // Everything on disk before a folder moves.
        self.last_try();
        self.saver = None;
        self.years.clear();
        self.locked.clear();
        self.later = None;
        self.lineup = None;
        let waiting = std::mem::take(&mut self.waiting);
        let before = std::mem::replace(&mut self.who, who.to_owned());
        let home = std::mem::replace(&mut self.home, who.to_owned());
        let Some(data) = &self.data else { return };
        let local = folder(data, LOCAL);
        // It couldn't be moved to the last player: not the next one's either.
        if home == LOCAL
            && before != LOCAL
            && patiently(|| fs::rename(&local, folder(data, &before))).is_err()
        {
            return;
        }
        if who == LOCAL || !local.is_dir() {
            return;
        }
        let failed = |e: std::io::Error| {
            log::error(format!(
                "year: couldn't move the years from before signing in: {}",
                e.kind()
            ))
        };
        let to = folder(data, who);
        if to.exists() {
            // Somebody who has years here already doesn't get these too, and
            // nobody after them may: set them aside.
            let aside = local.with_file_name(format!("{LOCAL}.old-{}", now_millis()));
            patiently(|| fs::rename(&local, &aside)).unwrap_or_else(failed);
            return;
        }
        if let Err(e) = patiently(|| fs::rename(&local, &to)) {
            failed(e);
            // Go on in there: a folder of their own now would be in the way
            // of moving it later.
            self.home = LOCAL.to_owned();
        }
        if before == LOCAL {
            self.waiting = waiting;
        }
    }

    /// Before the end: what still waits for a file.
    fn last_try(&mut self) {
        self.locked.clear();
        self.record(&[]);
    }

    /// The year's numbers, read once. `None`: that file is to be left alone,
    /// or can't be read right now (`locked`).
    fn year(&mut self, year: u16) -> Option<&mut Year> {
        if !self.years.contains_key(&year) {
            if self
                .locked
                .get(&year)
                .is_some_and(|at| at.elapsed() < TRY_AGAIN)
            {
                return None;
            }
            let path = file(self.data.as_ref()?, &self.home, year);
            let slot = match read(&path, year) {
                Read::Found(found) => Slot::Open(found),
                Read::Missing => Slot::Open(Box::new(Year::new(year))),
                Read::Newer => Slot::LeaveAlone,
                Read::Damaged => {
                    let aside =
                        path.with_file_name(format!("{year}.json.damaged-{}", now_millis()));
                    log::error("year: a file couldn't be read, so it was set aside");
                    match fs::rename(&path, aside) {
                        Ok(()) => Slot::Open(Box::new(Year::new(year))),
                        Err(_) => Slot::LeaveAlone,
                    }
                }
                Read::Unreadable(why) => {
                    if !std::mem::replace(&mut self.told, true) {
                        log::error(format!("year: couldn't read a file: {why}"));
                    }
                    self.locked.insert(year, Instant::now());
                    return None;
                }
            };
            self.locked.remove(&year);
            self.years.insert(year, slot);
        }
        match self.years.get_mut(&year) {
            Some(Slot::Open(found)) => Some(found),
            _ => None,
        }
    }

    fn save(&mut self, year: u16) {
        let (Some(data), Some(Slot::Open(found))) = (&self.data, self.years.get(&year)) else {
            return;
        };
        if self.saver.is_none() {
            self.saver = Saver::start();
        }
        if let Some((tx, _)) = self.saver.as_ref().and_then(|s| s.0.as_ref()) {
            let _ = tx.send((file(data, &self.home, year), found.to_bytes()));
        }
    }

    /// Count these, each in the year of its own date.
    pub fn record(&mut self, notes: &[Note]) {
        if self.who.is_empty() {
            return;
        }
        let mut changed = BTreeSet::new();
        let waited = std::mem::take(&mut self.waiting);
        for note in waited.iter().chain(notes) {
            let Some(year) = year_of(&note.day) else {
                continue;
            };
            if let Some(found) = self.year(year) {
                if found.apply(&note.day, &note.event) {
                    changed.insert(year);
                }
            } else if self.locked.contains_key(&year) && self.waiting.len() < WAITING {
                self.waiting.push(note.clone());
            }
        }
        changed.into_iter().for_each(|y| self.save(y));
    }

    /// Keep the First Winter's numbers: as they are all through 2026, or once
    /// in January 2027 for a PC that had no Banada with this in 2026. Call it
    /// before today is counted for the buddy.
    ///
    /// Once a later year was counted, 2026 on the clock means it was set back,
    /// and the totals have more in them than 2026: what was copied stays. (A
    /// clock that was ahead for a moment in 2026 costs the days after that;
    /// the other way round the First Winter would be lost for good.)
    pub fn snapshot(&mut self, today: &str, buddy: &BuddySave, igloo: &IglooSave) {
        if self.who.is_empty() {
            return;
        }
        let in_2026 = year_of(today) == Some(FIRST_WINTER);
        // Not a buddy that moved in this January.
        let late = today.starts_with(LATE_COPY)
            && buddy.days > 0
            && (buddy.since.is_empty() || buddy.since.as_str() < "2027-01-01");
        if !in_2026 && !late {
            return;
        }
        if in_2026 && self.after_winter() {
            return;
        }
        let Some(year) = self.year(FIRST_WINTER) else {
            return;
        };
        if !in_2026 && year.first_winter.is_some() {
            return;
        }
        let now = FirstWinter::of(buddy, igloo);
        let now = Some(match &year.first_winter {
            Some(old) => now.on_top_of(old),
            None => now,
        });
        if year.first_winter != now {
            year.first_winter = now;
            self.save(FIRST_WINTER);
        }
    }

    /// Was a year after the First Winter's counted here?
    fn after_winter(&mut self) -> bool {
        let Some(data) = &self.data else { return false };
        self.years.keys().any(|y| *y > FIRST_WINTER)
            || *self.later.get_or_insert_with(|| {
                all_years(&folder(data, &self.home))
                    .iter()
                    .any(|y| *y > FIRST_WINTER)
            })
    }

    /// The site answered with these friends (`Friend::key`): names of anyone
    /// else are erased, in every year.
    pub fn lineup<'a>(&mut self, keys: impl Iterator<Item = &'a str> + Clone) {
        if self.who.is_empty() {
            return;
        }
        if let Some(seen) = &self.lineup {
            if seen.len() == keys.clone().count() && keys.clone().all(|k| seen.contains(k)) {
                return;
            }
        }
        let keys: BTreeSet<String> = keys.map(short).collect();
        let Some(data) = &self.data else { return };
        let mut years = all_years(&folder(data, &self.home));
        years.extend(self.years.keys());
        let mut all_seen = true;
        for year in years {
            match self.year(year).map(|y| y.forget_absent(&keys)) {
                Some(true) => self.save(year),
                Some(false) => {}
                // Locked right now: look again with the next answer.
                None => all_seen &= matches!(self.years.get(&year), Some(Slot::LeaveAlone)),
            }
        }
        self.lineup = all_seen.then_some(keys);
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.last_try();
    }
}

fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

#[cfg(test)]
mod tests;

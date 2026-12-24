//! When the buddy speaks and what about. `Voice` keeps it pleasant: a hello
//! per visit, then a remark every few minutes, further and further apart
//! while nobody reacts, nothing at all while the player plays or asked for
//! quiet. `speak` picks the words: news first, then a chapter of its story
//! when one is due (`tale`), then now and then the next step of a running
//! joke, a memory or a word about the story, else small talk that fits the moment
//! (`smalltalk::TOPICS`) and wasn't said lately.

use std::{
    mem::{discriminant, Discriminant},
    time::{Duration, Instant, SystemTime},
};

use banada_core::{
    buddy::{Species, Stage, Temper},
    open_games::{shelved, Game},
};
use banada_ui::buddy::Hat;

use super::{
    jam::Song,
    jokes::JOKES,
    smalltalk::{For, Topic, When, TOPICS},
    tale, unhinged, Mood,
};
use crate::services::{
    memories::{days_between, line_id, weekday, Memories, Moment, Part},
    settings::{Settings, SettingsStore},
};

/// From the window opening to its hello.
const HELLO_AFTER: Duration = Duration::from_millis(1200);
/// Days between two memories.
const RECALL_EVERY: u64 = 3;
/// Running jokes going on at the same time.
const JOKES_AT_ONCE: usize = 2;
/// Unanswered remarks only stretch the pause up to here.
const PATIENCE: u32 = 4;

/// xorshift: plenty for small talk.
pub struct Dice(u64);

impl Default for Dice {
    fn default() -> Self {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        Dice::new(now.as_nanos() as u64)
    }
}

impl Dice {
    fn new(seed: u64) -> Dice {
        Dice(seed | 1)
    }

    /// 0 up to, not including, `n` (which must not be 0).
    pub fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n
    }
}

/// A friend who is here now: their name, their buddy's, and on how many days
/// they were seen.
#[derive(Clone, PartialEq, Debug)]
pub struct Guest {
    pub who: String,
    pub pal: String,
    pub days: u32,
}

/// Everything small talk can be about, besides the memories.
#[derive(Clone, Debug)]
pub struct Scene {
    pub temper: Temper,
    pub species: Species,
    pub stage: Stage,
    /// Growth points (`growth::total`).
    pub points: u32,
    /// Starborn.
    pub night: bool,
    /// It has opened a Master's envelope (`BuddyUi::enveloped`).
    pub enveloped: bool,
    pub hat: Option<Hat>,
    pub name: String,
    pub owner: String,
    pub today: String,
    pub hour: u16,
    pub days: u32,
    pub played_today: u32,
    pub fish: u32,
    pub best: u32,
    pub slides: u32,
    pub here: Vec<Guest>,
    /// Tags from the hatching quiz.
    pub traits: Vec<&'static str>,
    /// The slide that just ended: metres, and whether it's a record.
    pub slid: Option<(u32, bool)>,
    /// The song to say something about.
    pub song: Option<Song>,
    /// It may now and then say something way out of line (`unhinged.rs`).
    pub unhinged: bool,
}

impl Scene {
    pub fn of(settings: &Settings, owner: &str, here: Vec<Guest>) -> Scene {
        let save = &settings.buddy;
        let dressed = super::of(settings);
        Scene {
            temper: dressed.buddy.temper,
            species: dressed.buddy.species,
            stage: dressed.stage,
            points: super::growth::total(save),
            night: dressed.night,
            enveloped: false,
            hat: dressed.hat,
            name: save.name.clone(),
            owner: owner.to_owned(),
            today: crate::services::local_date(),
            hour: crate::services::local_hour(),
            days: save.days,
            played_today: save.today_played,
            fish: save.fish,
            best: save.best,
            slides: save.slides,
            here,
            traits: save
                .met
                .as_ref()
                .and_then(|m| m.answers)
                .map_or_else(Vec::new, |a| a.traits().to_vec()),
            slid: None,
            song: None,
            unhinged: !settings.skip_unhinged,
        }
    }

    /// Does a topic's condition hold? `about`: the news or memory it is for.
    fn is(&self, when: When, m: &Memories, about: Option<&Moment>) -> bool {
        let part = Part::of(self.hour);
        match when {
            When::Is(temper) => self.temper == temper,
            When::Kind(species) => self.species == species,
            When::Wears(hat) => self.hat == Some(hat),
            When::Only(stage) => self.stage == stage,
            When::AtLeast(stage) => self.stage >= stage,
            When::Points(points) => self.points >= points,
            When::Starlit => self.night,
            When::Enveloped => self.enveloped,
            When::Now(p) => part == p,
            When::Usually(p) => m.usual_part() == Some(p),
            When::Unusual => m.usual_part().is_some_and(|p| p != part),
            When::Weekday(day) => weekday(&self.today) == day,
            When::Dates(from, to) => {
                month_and_day(&self.today).is_some_and(|d| from <= d && d <= to)
            }
            // Only the day's first visits: later on it isn't "back" any more.
            When::Away(days) => m.away >= days && m.visits <= 1,
            When::Again(times) => m.visits >= times,
            When::InARow(days) => m.in_a_row >= days,
            When::Days(days) => self.days >= days,
            When::PlayedToday(minutes) => self.played_today >= minutes,
            When::Favourite(minutes) => m.favourite().is_some_and(|(_, played)| played >= minutes),
            When::Here(days) => self.here.first().is_some_and(|g| g.days >= days),
            When::Crowd(n) => self.here.len() >= n,
            When::Fish(n) => self.fish >= n,
            When::Best(n) => self.best >= n,
            When::Slides(n) => self.slides >= n && !shelved(Game::SnowRun),
            When::NeverSlid => self.slides == 0 && !shelved(Game::SnowRun),
            When::Pets(n) => m.pets >= n,
            When::Heard(id) => {
                let steps = JOKES
                    .iter()
                    .find(|j| j.id == id)
                    .map_or(usize::MAX, |j| j.steps.len());
                m.jokes.get(id).is_some_and(|at| at.told >= steps)
            }
            When::Trait(tag) => self.traits.iter().any(|t| t.eq_ignore_ascii_case(tag)),
            When::About(kind, detail) => {
                about.is_some_and(|a| a.kind == kind && (detail.is_empty() || a.detail == detail))
            }
            When::Slid(from, below) => self
                .slid
                .is_some_and(|(metres, _)| (from..below).contains(&metres)),
            When::Titled => self.song.as_ref().is_some_and(|s| !s.title.is_empty()),
            When::SameArtist => self.song.as_ref().is_some_and(|s| s.again),
            When::Record => self.slid.is_some_and(|(_, record)| record),
        }
    }

    pub(super) fn fill(&self, line: &str, m: &Memories, about: Option<&Moment>) -> String {
        let (pack, minutes) = m.favourite().unwrap_or_default();
        let guest = self.here.first();
        let number = banada_ui::format::thousands;
        let mut out = line.to_owned();
        for (slot, value) in [
            ("{name}", self.name.clone()),
            ("{owner}", self.owner.clone()),
            ("{who}", guest.map_or_else(String::new, |g| short(&g.who))),
            ("{pal}", guest.map_or_else(String::new, |g| short(&g.pal))),
            ("{pack}", short(pack)),
            ("{hours}", number(minutes / 60)),
            ("{days}", number(self.days)),
            ("{row}", number(m.in_a_row)),
            ("{fish}", number(self.fish)),
            ("{best}", number(self.best)),
            (
                "{metres}",
                number(self.slid.map_or(0, |(metres, _)| metres)),
            ),
            (
                "{title}",
                self.song
                    .as_ref()
                    .map_or_else(String::new, |s| cut(&s.title, 26)),
            ),
            (
                "{artist}",
                self.song
                    .as_ref()
                    .map_or_else(String::new, |s| cut(&s.artist, 22)),
            ),
            ("{pets}", number(m.pets)),
            (
                "{what}",
                about.map_or_else(String::new, |a| short(&a.detail)),
            ),
            (
                "{ago}",
                about
                    .map_or("", |a| ago(days_between(&a.day, &self.today)))
                    .to_owned(),
            ),
        ] {
            if out.contains(slot) {
                out = out.replace(slot, &value);
            }
        }
        // "{ago}, we slid": a sentence starts with a capital.
        let mut letters = out.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(letters).collect()
        })
    }
}

/// Names come from people and packs: one that is too long for the tag is cut.
fn short(name: &str) -> String {
    cut(name, 18)
}

/// At most `chars` characters of it.
fn cut(name: &str, chars: usize) -> String {
    if name.chars().count() <= chars {
        return name.to_owned();
    }
    let cut: String = name.chars().take(chars - 1).collect();
    format!("{}…", cut.trim_end())
}

fn month_and_day(date: &str) -> Option<(u32, u32)> {
    let mut parts = date.split('-').skip(1).map(|p| p.parse().ok());
    Some((parts.next()??, parts.next()??))
}

fn ago(days: u64) -> &'static str {
    match days {
        0..=20 => "a while back",
        21..=59 => "weeks ago",
        60..=364 => "months ago",
        _ => "over a year ago",
    }
}

/// A line for this, from a topic that fits and not said lately. If all were,
/// the one said longest ago.
pub fn pick(
    what_for: For,
    scene: &Scene,
    m: &mut Memories,
    about: Option<&Moment>,
    dice: &mut Dice,
) -> Option<String> {
    let fits = |t: &&Topic| t.what_for == what_for && t.when.iter().all(|w| scene.is(*w, m, about));
    let topics: Vec<(&Topic, Vec<&str>)> = TOPICS
        .iter()
        .filter(fits)
        .map(|t| {
            (
                t,
                t.lines
                    .iter()
                    .copied()
                    .filter(|l| !m.said.contains(&line_id(l)))
                    .collect(),
            )
        })
        .collect();
    let all: usize = topics
        .iter()
        .filter(|(_, fresh)| !fresh.is_empty())
        .map(|(t, _)| t.weight as usize)
        .sum();
    let line = if all > 0 {
        let mut at = dice.roll(all);
        let (_, fresh) = topics
            .iter()
            .filter(|(_, fresh)| !fresh.is_empty())
            .find(|(t, _)| {
                let here = at < t.weight as usize;
                at = at.saturating_sub(t.weight as usize);
                here
            })?;
        fresh[dice.roll(fresh.len())]
    } else {
        let when = |line: &str| m.said.iter().position(|s| *s == line_id(line));
        topics
            .iter()
            .flat_map(|(t, _)| t.lines.iter().copied())
            .min_by_key(|l| when(l))?
    };
    m.said(line_id(line));
    Some(scene.fill(line, m, about))
}

/// What it says unasked: `hello` right after Banada was opened.
pub fn speak(hello: bool, scene: &Scene, m: &mut Memories, dice: &mut Dice) -> Option<String> {
    while !m.news.is_empty() {
        let (kind, detail) = m.news.remove(0);
        let about = Moment {
            day: scene.today.clone(),
            kind,
            detail,
            ..Moment::default()
        };
        // News this version has no words for is skipped.
        if let Some(words) = pick(For::News, scene, m, Some(&about), dice) {
            return Some(words);
        }
    }
    if hello {
        return pick(For::Hello, scene, m, None, dice);
    }
    if let Some(words) = tale::beat(scene, m).or_else(|| tale::elder(scene, m)) {
        return Some(words);
    }
    if let Some(words) = blurt(scene, m, dice) {
        return Some(words);
    }
    // A new buddy first says who it is.
    if scene.days >= 2 && m.joked != scene.today && dice.roll(3) == 0 {
        if let Some(words) = next_joke(scene, m, dice) {
            return Some(words);
        }
    }
    if (m.recalled.is_empty() || days_between(&m.recalled, &scene.today) >= RECALL_EVERY)
        && dice.roll(4) == 0
    {
        if let Some(words) = remember(scene, m, dice) {
            return Some(words);
        }
    }
    if let Some(words) = tale::after(scene, m, dice) {
        return Some(words);
    }
    pick(For::Remark, scene, m, None, dice)
}

/// Rarely, instead of a remark, something unhinged: at most
/// `unhinged::PER_DAY` a day, never on its first day, not if it's switched off.
fn blurt(scene: &Scene, m: &mut Memories, dice: &mut Dice) -> Option<String> {
    let today = if m.unhinged_day == scene.today {
        m.unhinged_today
    } else {
        0
    };
    if !scene.unhinged
        || scene.days < 2
        || today >= unhinged::PER_DAY
        || dice.roll(unhinged::CHANCE) != 0
    {
        return None;
    }
    let lines: Vec<&str> = unhinged::ANYTIME
        .iter()
        .chain(if scene.here.is_empty() {
            &[][..]
        } else {
            unhinged::FRIENDS
        })
        .copied()
        .collect();
    let fresh: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !m.said.contains(&line_id(l)))
        .collect();
    let line = if fresh.is_empty() {
        let when = |line: &str| m.said.iter().position(|s| *s == line_id(line));
        lines.iter().copied().min_by_key(|l| when(l))?
    } else {
        fresh[dice.roll(fresh.len())]
    };
    m.said(line_id(line));
    m.unhinged_day = scene.today.clone();
    m.unhinged_today = today + 1;
    Some(scene.fill(line, m, None))
}

fn remember(scene: &Scene, m: &mut Memories, dice: &mut Dice) -> Option<String> {
    let old: Vec<Moment> = m.old_moments(&scene.today).cloned().collect();
    if old.is_empty() {
        return None;
    }
    let about = &old[dice.roll(old.len())];
    let words = pick(For::Memory, scene, m, Some(about), dice);
    // Also one there are no words for, so it isn't tried again every time.
    if let Some(moment) = m
        .moments
        .iter_mut()
        .find(|x| x.kind == about.kind && x.detail == about.detail)
    {
        moment.told = scene.today.clone();
    }
    if words.is_some() {
        m.recalled = scene.today.clone();
    }
    words
}

/// The next step of a running joke, if it is time for one.
fn next_joke(scene: &Scene, m: &mut Memories, dice: &mut Dice) -> Option<String> {
    let mine = JOKES
        .iter()
        .filter(|j| j.whose.is_none_or(|t| t == scene.temper));
    let (mut going, mut new) = (0, Vec::new());
    // The one that waited longest goes on.
    let mut due = None;
    for joke in mine {
        let Some(at) = m.jokes.get(joke.id) else {
            new.push(joke);
            continue;
        };
        let Some((wait, _)) = joke.steps.get(at.told) else {
            continue;
        };
        going += 1;
        let waited = days_between(&at.day, &scene.today);
        if waited >= *wait && due.is_none_or(|(most, _)| waited > most) {
            due = Some((waited, joke));
        }
    }
    let joke = match due {
        Some((_, joke)) => joke,
        None if going < JOKES_AT_ONCE && !new.is_empty() => {
            // Its own comes first.
            new.iter()
                .find(|j| j.whose.is_some())
                .copied()
                .unwrap_or_else(|| new[dice.roll(new.len())])
        }
        None => return None,
    };
    let at = m.jokes.entry(joke.id.to_owned()).or_default();
    let (_, line) = joke.steps.get(at.told)?;
    at.told += 1;
    at.day = scene.today.clone();
    m.joked = scene.today.clone();
    Some(scene.fill(line, m, None))
}

/// What it says after a slide, and what it will remember of it.
pub fn after_slide(
    metres: u32,
    record: bool,
    settings: &mut SettingsStore,
    dice: &mut Dice,
) -> Option<String> {
    let mut scene = Scene::of(settings.get(), "", Vec::new());
    scene.slid = Some((metres, record));
    let mut m = settings.get().buddy.memories.clone();
    if record && metres >= 500 {
        // Only the best one is worth a story.
        m.moments.retain(|x| x.kind != "best");
        m.happened(&scene.today, "best", &metres.to_string());
    }
    let words = if !settings.get().buddy_may_chat() {
        None
    } else {
        pick(For::Slide, &scene, &mut m, None, dice)
    };
    settings.update(|s| s.buddy.memories = m);
    words
}

/// What happened in Brick by Brick.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrickNews {
    /// A long run of taps.
    Streak,
    Built,
    /// The crew's pile from while Banada was away.
    Haul,
    Thaw,
}

/// What it says about it, unless it was asked to be quiet.
pub fn about_bricks(
    news: BrickNews,
    settings: &mut SettingsStore,
    dice: &mut Dice,
) -> Option<String> {
    if !settings.get().buddy_may_chat() {
        return None;
    }
    let what_for = match news {
        BrickNews::Streak => For::Cutting,
        BrickNews::Built => For::Built,
        BrickNews::Haul => For::Hauled,
        BrickNews::Thaw => For::Thawed,
    };
    let scene = Scene::of(settings.get(), "", Vec::new());
    let mut m = settings.get().buddy.memories.clone();
    let words = pick(what_for, &scene, &mut m, None, dice);
    settings.update(|s| s.buddy.memories = m);
    words
}

/// What it says about the song that plays.
pub fn about_song(song: Song, scene: &Scene, m: &mut Memories, dice: &mut Dice) -> Option<String> {
    pick(
        For::Song,
        &Scene {
            song: Some(song),
            ..scene.clone()
        },
        m,
        None,
        dice,
    )
}

/// How long it waits between two remarks.
fn pause(temper: Temper) -> Duration {
    Duration::from_secs(match temper {
        Temper::Chatty => 3 * 60,
        Temper::Nosy | Temper::Gremlin => 4 * 60,
        Temper::Brave => 5 * 60,
        Temper::Sleepy => 8 * 60,
    })
}

/// Between two beats of a chapter, after the first one could be read.
const BETWEEN_BEATS: Duration = Duration::from_secs(3);

/// Long enough to look up from something else and read it.
pub(super) fn reading_time(words: &str) -> Duration {
    Duration::from_secs(6) + Duration::from_millis(70) * words.chars().count() as u32
}

/// Is there nothing to act on, so it can chat?
pub fn calm(mood: Mood) -> bool {
    matches!(mood, Mood::UpToDate | Mood::ServerAsleep)
}

#[derive(Default)]
pub struct Voice {
    pub dice: Dice,
    saying: Option<(String, Instant)>,
    /// When it speaks up next; `None` before the first visit.
    next: Option<Instant>,
    hello: bool,
    /// Remarks since the player last did something with it.
    unanswered: u32,
    /// The mood its words are for, and which of them.
    mood: Option<(Discriminant<Mood>, bool, usize)>,
}

impl Voice {
    /// The window opened after a while: a hello is due.
    pub fn visit(&mut self, now: Instant) {
        self.hello = true;
        self.unanswered = 0;
        self.next = Some(now + HELLO_AFTER);
    }

    /// Which of a mood's words to use: the same ones until the mood changes.
    pub fn words_for(&mut self, mood: Mood) -> u32 {
        let (kind, chats) = (discriminant(&mood), calm(mood));
        if self.mood.is_none_or(|(k, ..)| k != kind) {
            // Small talk doesn't get in the way of something to act on.
            if !(chats && self.mood.is_none_or(|(_, chatted, _)| chatted)) {
                self.saying = None;
            }
            self.mood = Some((kind, chats, self.dice.roll(1000)));
        }
        self.mood.map_or(0, |(.., pick)| pick as u32)
    }

    /// News of its own, told instead of the hello.
    pub fn tell(&mut self, words: String, now: Instant) {
        self.hello = false;
        self.say(words, now);
    }

    pub fn say(&mut self, words: String, now: Instant) {
        self.saying = Some((words.clone(), now + reading_time(&words)));
    }

    /// What it just said goes on: the next words come right after it, and it
    /// all counts as one remark.
    pub fn goes_on(&mut self) {
        if let Some((_, until)) = &self.saying {
            self.next = Some(*until + BETWEEN_BEATS);
            self.unanswered = self.unanswered.saturating_sub(1);
        }
    }

    /// The small talk to show now. `hold`: it stays while its menu is open.
    pub fn saying(&mut self, now: Instant, hold: bool) -> Option<&str> {
        if !hold && self.saying.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.saying = None;
        }
        self.saying.as_ref().map(|(words, _)| words.as_str())
    }

    pub fn speaking(&self) -> bool {
        self.saying.is_some()
    }

    /// The player petted it or opened its menu: it likes that.
    pub fn answered(&mut self) {
        self.unanswered = 0;
    }

    /// Is it time to say something? True once per remark; the next one is
    /// then planned. `hello` in the answer: it's the visit's first.
    pub fn speaks_up(&mut self, now: Instant, temper: Temper) -> Option<bool> {
        if self.saying.is_some() || self.next.is_none_or(|at| now < at) {
            return None;
        }
        let stretch = 1.5f32.powi(self.unanswered.min(PATIENCE) as i32);
        let jitter = 0.75 + self.dice.roll(51) as f32 / 100.0;
        self.next = Some(now + pause(temper).mul_f32(stretch * jitter));
        self.unanswered += 1;
        Some(std::mem::take(&mut self.hello))
    }

    /// The visit's hello is still to come.
    pub fn greets(&self) -> bool {
        self.hello
    }

    /// It just said something else of its own accord: the next remark can wait.
    pub fn spoke(&mut self, now: Instant, temper: Temper) {
        self.next = self.next.max(Some(now + pause(temper)));
    }

    /// How long until something changes here.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let next = self
            .saying
            .as_ref()
            .map(|(_, until)| *until)
            .or(self.next)?;
        Some(next.saturating_duration_since(now) + Duration::from_millis(20))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    /// Fits its tag on Home (four lines, or five at the very most).
    const FITS: usize = 88;

    fn scene(temper: Temper) -> Scene {
        Scene {
            temper,
            species: Species::Puffin,
            stage: Stage::Fledgling,
            points: 300,
            night: false,
            hat: None,
            name: "Biscuit".into(),
            owner: "Thomas".into(),
            today: "2027-02-10".into(),
            hour: 19,
            days: 30,
            played_today: 0,
            fish: 0,
            best: 0,
            slides: 0,
            here: vec![],
            traits: vec![],
            slid: None,
            song: None,
            unhinged: false,
            enveloped: false,
        }
    }

    fn long_song() -> Song {
        Song {
            title: "The Very Long Road Home Through All That Snow".into(),
            artist: "The Extraordinarily Loud Icebergs".into(),
            again: true,
        }
    }

    #[test]
    fn a_moment_gives_it_more_to_say() {
        let line = "I made a snowball. Then a second one, to keep it company.";
        let says = |points| {
            let s = Scene {
                points,
                ..scene(Temper::Brave)
            };
            let mut m = Memories::default();
            let mut dice = Dice::new(3);
            (0..2000).any(|_| {
                pick(For::Remark, &s, &mut m, None, &mut dice).is_some_and(|words| words == line)
            })
        };
        assert!(!says(399));
        assert!(says(400));
    }

    #[test]
    fn it_knows_the_song() {
        let mut dice = Dice::new(21);
        let mut all = |song: &Song, temper| -> BTreeSet<String> {
            (0..2000)
                .filter_map(|_| {
                    about_song(
                        song.clone(),
                        &scene(temper),
                        &mut Memories::default(),
                        &mut dice,
                    )
                })
                .collect()
        };
        for &temper in Temper::ALL {
            // A video, or a player that doesn't say.
            let unnamed = all(&Song::default(), temper);
            assert!(
                unnamed.len() >= 7 && !unnamed.iter().any(|l| l.contains('{') || l.contains("  ")),
                "{unnamed:#?}"
            );
            let named = all(
                &Song {
                    title: "Night Drive".into(),
                    artist: "The Floes".into(),
                    again: false,
                },
                temper,
            );
            assert!(named.contains("Ooh, Night Drive! Good pick."));
            assert!(!named.iter().any(|l| l.contains("again?")));
            let again = all(
                &Song {
                    title: "Day Drive".into(),
                    artist: "The Floes".into(),
                    again: true,
                },
                temper,
            );
            assert!(again.contains("The Floes again? I'm not complaining."));
        }
        let long = all(&long_song(), Temper::Brave);
        assert!(
            long.contains("Ooh, The Very Long Road Home T…! Good pick."),
            "{long:#?}"
        );
    }

    #[test]
    fn after_a_song_the_next_remark_waits() {
        let start = Instant::now();
        let mut voice = Voice::default();
        voice.visit(start);
        assert!(voice.greets());
        assert_eq!(
            voice.speaks_up(start + HELLO_AFTER, Temper::Brave),
            Some(true)
        );
        assert!(!voice.greets());
        let later = start + Duration::from_secs(3600);
        voice.spoke(later, Temper::Brave);
        assert_eq!(
            voice.speaks_up(later + Duration::from_secs(60), Temper::Brave),
            None
        );
        assert_eq!(
            voice.speaks_up(later + pause(Temper::Brave), Temper::Brave),
            Some(false)
        );
    }

    fn day(n: u64) -> String {
        // Enough calendar for a year of tests.
        const MONTHS: [u64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let (mut n, mut month) = (n, 0);
        while n >= MONTHS[month] {
            n -= MONTHS[month];
            month += 1;
        }
        format!("2027-{:02}-{:02}", month + 1, n + 1)
    }

    #[test]
    fn there_is_plenty_and_no_line_twice() {
        let mut seen = HashSet::new();
        let lines: Vec<&str> = TOPICS
            .iter()
            .flat_map(|t| t.lines.iter().copied())
            .chain(JOKES.iter().flat_map(|j| j.steps.iter().map(|s| s.1)))
            .collect();
        for line in &lines {
            assert!(seen.insert(line_id(line)), "twice: {line}");
        }
        assert!(lines.len() >= 430, "{}", lines.len());
        // One buddy alone has hundreds for an ordinary evening and the weeks around it.
        for temper in Temper::ALL {
            let theirs = TOPICS.iter().filter(|t| {
                t.when
                    .iter()
                    .all(|w| !matches!(w, When::Is(x) if x != temper))
            });
            assert!(
                theirs.map(|t| t.lines.len()).sum::<usize>() >= 250,
                "{temper:?}"
            );
        }
    }

    #[test]
    fn a_line_only_uses_what_its_topic_makes_sure_of() {
        for t in TOPICS {
            let has = |f: fn(&When) -> bool| t.when.iter().any(f);
            for line in t.lines {
                let needs = |slot: &str, ok: bool| {
                    assert!(!line.contains(slot) || ok, "{slot} may be missing: {line}")
                };
                needs("{who}", has(|w| matches!(w, When::Here(_))));
                needs("{pal}", has(|w| matches!(w, When::Here(_))));
                needs("{pack}", has(|w| matches!(w, When::Favourite(_))));
                needs(
                    "{hours}",
                    has(|w| matches!(w, When::Favourite(m) if *m >= 120)),
                );
                needs("{row}", has(|w| matches!(w, When::InARow(_))));
                needs("{days}", has(|w| matches!(w, When::Days(_))));
                needs("{fish}", has(|w| matches!(w, When::Fish(_))));
                needs("{best}", has(|w| matches!(w, When::Best(_))));
                needs("{pets}", has(|w| matches!(w, When::Pets(_))));
                needs("{metres}", has(|w| matches!(w, When::Slid(..))));
                needs(
                    "{title}",
                    has(|w| matches!(w, When::Titled | When::SameArtist)),
                );
                needs(
                    "{artist}",
                    has(|w| matches!(w, When::Titled | When::SameArtist)),
                );
                needs("{what}", has(|w| matches!(w, When::About(..))));
                needs("{ago}", has(|w| matches!(w, When::About(..))));
            }
        }
    }

    #[test]
    fn every_line_fits_its_tag() {
        let guest = Guest {
            who: "Alexander".into(),
            pal: "Dumpling".into(),
            days: 9,
        };
        let s = Scene {
            days: 1234,
            fish: 1234,
            best: 12345,
            slid: Some((12345, true)),
            here: vec![guest],
            song: Some(long_song()),
            ..scene(Temper::Nosy)
        };
        let mut m = Memories {
            pets: 1234,
            in_a_row: 123,
            ..Memories::default()
        };
        m.packs.insert("Banadaland Deluxe".into(), 60_000);
        let about = Moment {
            day: "2025-01-01".into(),
            kind: "pack".into(),
            detail: "Banadaland Deluxe".into(),
            told: String::new(),
        };
        let mut too_long = Vec::new();
        for line in TOPICS
            .iter()
            .flat_map(|t| t.lines.iter().copied())
            .chain(JOKES.iter().flat_map(|j| j.steps.iter().map(|s| s.1)))
        {
            let words = s.fill(line, &m, Some(&about));
            assert!(!words.contains('{'), "{words}");
            if words.chars().count() > FITS {
                too_long.push(words);
            }
        }
        assert!(too_long.is_empty(), "{too_long:#?}");
    }

    #[test]
    fn it_never_guilt_trips() {
        for line in TOPICS.iter().flat_map(|t| t.lines.iter()) {
            let line = line.to_lowercase();
            for word in [
                "miss you",
                "missed you",
                "lonely",
                "where were you",
                "abandon",
                "forgot me",
                "sad",
            ] {
                assert!(!line.contains(word), "{line}");
            }
        }
    }

    #[test]
    fn unhinged_lines_are_well_formed() {
        let guest = Guest {
            who: "Alexander".into(),
            pal: "Dumpling".into(),
            days: 9,
        };
        let s = Scene {
            here: vec![guest],
            ..scene(Temper::Nosy)
        };
        let mut seen: HashSet<u32> = TOPICS
            .iter()
            .flat_map(|t| t.lines.iter())
            .chain(JOKES.iter().flat_map(|j| j.steps.iter().map(|s| &s.1)))
            .map(|l| line_id(l))
            .collect();
        for (line, friends) in unhinged::ANYTIME
            .iter()
            .map(|l| (l, false))
            .chain(unhinged::FRIENDS.iter().map(|l| (l, true)))
        {
            assert!(
                seen.insert(line_id(line)),
                "twice (or also in small talk): {line}"
            );
            assert!(
                friends || !(line.contains("{who}") || line.contains("{pal}")),
                "{{who}} and {{pal}} only in FRIENDS: {line}"
            );
            let words = s.fill(line, &Memories::default(), None);
            assert!(
                !words.contains('{') && !words.contains('}'),
                "unknown {{word}}: {line}"
            );
            assert!(
                words.chars().count() <= FITS,
                "too long for the bubble ({} > {FITS}): {words}",
                words.chars().count()
            );
        }
        assert!(unhinged::ANYTIME.len() >= 20 && unhinged::FRIENDS.len() >= 5);
    }

    /// Unhinged lines over a month of evenings: a surprise, not the main thing.
    #[test]
    fn unhinged_is_rare_and_can_be_switched_off() {
        let count = |on: bool, here: Vec<Guest>| {
            let mut m = Memories::default();
            let mut dice = Dice::new(42);
            let (mut wild, mut all, mut friends) = (0, 0, 0);
            for d in 0..30 {
                let s = Scene {
                    today: day(d),
                    days: d as u32 + 1,
                    unhinged: on,
                    here: here.clone(),
                    ..scene(Temper::Chatty)
                };
                let mut today = 0;
                for i in 0..20 {
                    let words = speak(i == 0, &s, &mut m, &mut dice).unwrap();
                    all += 1;
                    let is = |l: &&str| s.fill(l, &m, None) == words;
                    if unhinged::ANYTIME.iter().any(is) || unhinged::FRIENDS.iter().any(is) {
                        wild += 1;
                        today += 1;
                        assert!(d >= 1 && i > 0, "never the first day or a hello");
                        friends += usize::from(unhinged::FRIENDS.iter().any(is));
                    }
                }
                assert!(today <= unhinged::PER_DAY);
            }
            (wild, all, friends)
        };
        assert_eq!(count(false, vec![]).0, 0);
        let (wild, all, friends) = count(true, vec![]);
        assert!((10..=all / 8).contains(&wild), "{wild} of {all}");
        assert_eq!(friends, 0, "no friend lines with nobody here");
        let guest = Guest {
            who: "Sam".into(),
            pal: "Pixel".into(),
            days: 6,
        };
        assert!(count(true, vec![guest]).2 > 0);
    }

    #[test]
    fn there_are_words_whatever_happens() {
        let kinds: Vec<(&str, String)> = banada_core::buddy::Feat::ALL
            .iter()
            .map(|f| ("feat", f.word().to_owned()))
            .chain(
                [Stage::Fledgling, Stage::Grown, Stage::Elder]
                    .map(|s| ("stage", s.label().to_owned())),
            )
            .chain([("days", "50".to_owned()), ("year", "1".to_owned())])
            .collect();
        for temper in Temper::ALL {
            let mut dice = Dice::new(7);
            let mut m = Memories::default();
            let s = scene(*temper);
            for (kind, detail) in &kinds {
                let about = Moment {
                    kind: (*kind).into(),
                    detail: detail.clone(),
                    ..Moment::default()
                };
                assert!(
                    pick(For::News, &s, &mut m, Some(&about), &mut dice).is_some(),
                    "{kind} {detail}"
                );
            }
            for what_for in [
                For::Hello,
                For::Remark,
                For::Pet,
                For::Shh,
                For::TalkAgain,
                For::Cutting,
                For::Built,
                For::Hauled,
                For::Thawed,
            ] {
                assert!(pick(what_for, &s, &mut m, None, &mut dice).is_some());
            }
            for metres in [0, 99, 100, 499, 500, 1499, 1500, 90_000] {
                let s = Scene {
                    slid: Some((metres, false)),
                    ..s.clone()
                };
                let words = pick(For::Slide, &s, &mut m, None, &mut dice).unwrap();
                assert!(
                    !words.contains("record") && !words.contains("best ever"),
                    "{words}"
                );
            }
        }
    }

    #[test]
    fn small_talk_knows_the_moment() {
        // Everything it could say now, by asking often.
        let all = |s: &Scene, m: &Memories, what_for| -> BTreeSet<String> {
            let mut dice = Dice::new(3);
            (0..4000)
                .filter_map(|_| pick(what_for, s, &mut m.clone(), None, &mut dice))
                .collect()
        };
        let evening = scene(Temper::Brave);
        let m = Memories {
            seen: "2027-02-10".into(),
            visits: 1,
            away: 1,
            in_a_row: 2,
            ..Memories::default()
        };
        let hellos = all(&evening, &m, For::Hello);
        assert!(hellos.contains("Good evening. How was the day?"));
        assert!(!hellos
            .iter()
            .any(|l| l.contains("orning") || l.contains("You're back") || l.contains("in a row")));
        let back = all(
            &evening,
            &Memories {
                away: 5,
                ..m.clone()
            },
            For::Hello,
        );
        assert!(back.contains("Nothing got past me while you were out. Not one snowflake."));
        // The second time that day it isn't "back" any more.
        assert!(!all(
            &evening,
            &Memories {
                away: 5,
                visits: 2,
                ..m.clone()
            },
            For::Hello
        )
        .iter()
        .any(|l| l.contains("You're back!")));
        let christmas = Scene {
            today: "2027-12-24".into(),
            ..evening.clone()
        };
        assert!(all(&christmas, &m, For::Hello)
            .iter()
            .any(|l| l.starts_with("Merry Christmas")));
        let owl = Scene {
            traits: vec!["NIGHT OWL"],
            hour: 2,
            ..evening.clone()
        };
        assert!(all(&owl, &m, For::Hello).contains("Our time of day. Finally."));
        let guest = Guest {
            who: "Sam".into(),
            pal: "Pixel".into(),
            days: 6,
        };
        let company = Scene {
            here: vec![guest],
            ..evening
        };
        assert!(all(&company, &m, For::Remark)
            .contains("You and Sam, me and Pixel. That's a good four."));
    }

    #[test]
    fn some_lines_are_only_for_the_starborn() {
        let theirs: Vec<&str> = TOPICS
            .iter()
            .filter(|t| t.when.contains(&When::Starlit))
            .flat_map(|t| t.lines.iter().copied())
            .collect();
        assert_eq!(theirs.len(), 6);
        for (night, said) in [(false, false), (true, true)] {
            let s = Scene {
                night,
                ..scene(Temper::Brave)
            };
            let mut dice = Dice::new(5);
            let mut heard = false;
            for _ in 0..4000 {
                let line = pick(For::Remark, &s, &mut Memories::default(), None, &mut dice);
                heard |= line.is_some_and(|l| theirs.contains(&l.as_str()));
            }
            assert_eq!(heard, said);
        }
    }

    #[test]
    fn it_doesnt_repeat_itself() {
        let mut m = Memories::default();
        let mut dice = Dice::new(11);
        let s = scene(Temper::Sleepy);
        let lines: Vec<String> = (0..40)
            .filter_map(|_| pick(For::Remark, &s, &mut m, None, &mut dice))
            .collect();
        assert_eq!(lines.iter().collect::<HashSet<_>>().len(), 40);
        // Even with nothing new left it has something to say.
        for _ in 0..500 {
            assert!(pick(For::Pet, &s, &mut m, None, &mut dice).is_some());
        }
    }

    #[test]
    fn news_comes_first_and_once() {
        let mut m = Memories::default();
        let mut dice = Dice::new(5);
        let s = scene(Temper::Chatty);
        m.news(&s.today, "feat", "gone_fishing");
        m.news(&s.today, "something_from_later", "x");
        assert_eq!(
            speak(true, &s, &mut m, &mut dice).as_deref(),
            Some("A hundred fish! I ate the evidence.")
        );
        let hello = speak(true, &s, &mut m, &mut dice).unwrap();
        assert!(m.news.is_empty() && !hello.contains("fish!"));
    }

    /// Half a year with a buddy, opened every day for an hour or so.
    #[test]
    fn jokes_pay_off_over_weeks_and_memories_come_back() {
        for (n, temper) in Temper::ALL.iter().enumerate() {
            let mut m = Memories::default();
            let mut dice = Dice::new(100 + n as u64);
            m.happened(&day(0), "pack", "Snowpack");
            let mut told: Vec<(u64, String)> = Vec::new();
            let mut remembered = 0;
            for d in 0..180 {
                let s = Scene {
                    today: day(d),
                    days: d as u32 + 1,
                    ..scene(*temper)
                };
                m.visit(&s.today, 19);
                for i in 0..10 {
                    let before = m.jokes.clone();
                    let recalled = m.recalled.clone();
                    let words = speak(i == 0, &s, &mut m, &mut dice).unwrap();
                    remembered += u32::from(m.recalled != recalled);
                    if m.jokes != before {
                        told.push((d, words));
                    }
                }
            }
            let own = JOKES.iter().find(|j| j.whose == Some(*temper)).unwrap();
            let when = |line: &str| {
                told.iter()
                    .find(|(_, words)| words == line)
                    .map(|(d, _)| *d)
            };
            let (first, last) = (
                when(own.steps[0].1).unwrap(),
                when(own.steps[own.steps.len() - 1].1).unwrap(),
            );
            assert!(
                (20..=70).contains(&(last - first)),
                "{temper:?}: {first} to {last}"
            );
            let days: Vec<u64> = told.iter().map(|(d, _)| *d).collect();
            assert!(
                days.windows(2).all(|w| w[0] < w[1]),
                "one step a day at most"
            );
            // Nobody else's own joke.
            assert!(JOKES
                .iter()
                .filter(|j| j.whose.is_some_and(|t| t != *temper))
                .all(|j| !m.jokes.contains_key(j.id)));
            // All of them, by now.
            assert_eq!(m.jokes.len(), 6, "{temper:?}");
            // One moment, brought up again after months at the soonest.
            assert!((1..=2).contains(&remembered), "{remembered}");
        }
    }

    #[test]
    fn it_leaves_you_in_peace_when_you_are_busy() {
        let start = Instant::now();
        let remarks = |temper, answers: bool| {
            let mut voice = Voice {
                dice: Dice::new(9),
                ..Voice::default()
            };
            voice.visit(start);
            let mut count = 0;
            for second in 0..2 * 3600 {
                let now = start + Duration::from_secs(second);
                voice.saying(now, false);
                if let Some(hello) = voice.speaks_up(now, temper) {
                    assert_eq!(hello, count == 0, "one hello, first");
                    count += 1;
                    voice.say("Hi.".into(), now);
                    if answers {
                        voice.answered();
                    }
                }
            }
            count
        };
        let (ignored, sleepy, chatty) = (
            remarks(Temper::Chatty, false),
            remarks(Temper::Sleepy, false),
            remarks(Temper::Chatty, true),
        );
        assert!((8..=15).contains(&ignored), "{ignored}");
        assert!((3..=8).contains(&sleepy), "{sleepy}");
        assert!((30..=50).contains(&chatty), "{chatty}");
    }

    #[test]
    fn something_to_act_on_cuts_small_talk_short() {
        let now = Instant::now();
        let mut voice = Voice::default();
        voice.words_for(Mood::UpToDate);
        voice.say("Hi.".into(), now);
        voice.words_for(Mood::ServerAsleep);
        assert_eq!(voice.saying(now, false), Some("Hi."));
        let pick = voice.words_for(Mood::Update(1));
        assert_eq!(voice.saying(now, false), None);
        assert_eq!(
            voice.words_for(Mood::Update(2)),
            pick,
            "it doesn't change its words halfway"
        );
        voice.say("Oh! That's nice.".into(), now);
        assert!(voice.saying(now + Duration::from_secs(60), true).is_some());
        assert!(voice.saying(now + Duration::from_secs(60), false).is_none());
    }
}

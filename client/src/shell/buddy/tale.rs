//! Who says the story (`story`, the words only) and when: the buddy's chapters
//! and the remarks after them, Mr. Walrus's hints at his tables, and the lines
//! over Nana Moss's and Pip's counters. Where everybody is with it is kept in
//! `Memories`.

use std::time::Duration;

use banada_core::buddy::{Species, Stage};

use super::{
    story::{self, keeper, villagers, walrus, Story},
    talk::{reading_time, Dice, Scene},
};
use crate::services::memories::{days_between, line_id, Memories, StoryAt};

/// Days from one chapter's end to the next one.
const APART: u64 = 6;
/// The first one comes on this day.
const FIRST_DAY: u32 = 2;
/// A line about a heard chapter isn't made again among this many lines.
const LATELY: usize = 20;
/// Lines of Mr. Walrus's that are remembered, to rotate.
const WALRUS_SAID: usize = 128;

fn word(species: Species) -> String {
    format!("{species:?}")
}

/// How many chapters this kind of buddy has told.
pub fn heard(m: &Memories, species: Species) -> usize {
    if m.story.species == word(species) {
        m.story.heard
    } else {
        0
    }
}

/// The story of this buddy, and its progress: a new kind of buddy starts over.
fn mine(m: &mut Memories, species: Species) -> Option<&'static Story> {
    if m.story.species != word(species) {
        m.story = StoryAt {
            species: word(species),
            ..StoryAt::default()
        };
    }
    story::of(species)
}

/// The next beat of a chapter: one that was begun goes on, else a new one if
/// one is due. It counts as heard with its last beat.
pub(super) fn beat(scene: &Scene, m: &mut Memories) -> Option<String> {
    let story = mine(m, scene.species)?;
    let at = &m.story;
    let due =
        scene.days >= FIRST_DAY && (at.heard == 0 || days_between(&at.day, &scene.today) >= APART);
    if at.beat == 0 && !due {
        return None;
    }
    let chapter = story.chapters.get(at.heard)?;
    let line = chapter.beats.get(at.beat)?;
    m.story.beat += 1;
    if m.story.beat >= chapter.beats.len() {
        m.story.heard += 1;
        m.story.beat = 0;
        m.story.day = scene.today.clone();
    }
    Some(scene.fill(line, m, None))
}

/// An Elder that told all of it has one more thing to say, once, right away.
pub(super) fn elder(scene: &Scene, m: &mut Memories) -> Option<String> {
    let story = mine(m, scene.species)?;
    if scene.stage < Stage::Elder || m.story.heard < story.chapters.len() || m.story.elder {
        return None;
    }
    let line = story.elder.first()?;
    m.story.elder = true;
    m.said(line_id(line));
    Some(scene.fill(line, m, None))
}

/// Now and then, a remark about what it has told. One not said lately.
pub(super) fn after(scene: &Scene, m: &mut Memories, dice: &mut Dice) -> Option<String> {
    let story = mine(m, scene.species)?;
    let told = m.story.heard.min(story.chapters.len());
    let elder =
        (told == story.chapters.len() && scene.stage >= Stage::Elder).then_some(story.elder);
    let lately = &m.said[m.said.len().saturating_sub(LATELY)..];
    let lines: Vec<&str> = story.chapters[..told]
        .iter()
        .flat_map(|c| c.after.iter().copied())
        // The keeper of the village comes up once it has begun its own story.
        .chain(if told > 0 { keeper::ABOUT } else { &[] }.iter().copied())
        .chain(elder.into_iter().flatten().copied())
        .filter(|l| !lately.contains(&line_id(l)))
        .collect();
    if lines.is_empty() || dice.roll(4) != 0 {
        return None;
    }
    let fresh: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !m.said.contains(&line_id(l)))
        .collect();
    let line = if fresh.is_empty() {
        lines
            .iter()
            .copied()
            .min_by_key(|l| m.said.iter().position(|s| *s == line_id(l)))?
    } else {
        fresh[dice.roll(fresh.len())]
    };
    m.said(line_id(line));
    Some(scene.fill(line, m, None))
}

// ------------------------------------------------------------ Mr. Walrus ---

/// Seconds it takes to read, for lines that follow one another.
pub fn reading(line: &str) -> f64 {
    reading_time(line).as_secs_f64()
}

/// The one he showed longest ago (or never), now remembered as shown.
fn walrus_picks(m: &mut Memories, lines: &[(&'static str, &str)]) -> Option<String> {
    let said = &mut m.walrus.said;
    let (line, name) = *lines.iter().min_by_key(|(l, _)| {
        said.iter()
            .position(|s| *s == line_id(l))
            .map_or(0, |at| at + 1)
    })?;
    let id = line_id(line);
    said.retain(|s| *s != id);
    said.push(id);
    let extra = said.len().saturating_sub(WALRUS_SAID);
    said.drain(..extra);
    Some(line.replace("{name}", name))
}

/// What Mr. Walrus says instead of his greeting when the player sits down on
/// their own: his name, once ever, to an Elder's player (three lines, see
/// `named`); else on one visit a day a hint or a word of lore.
pub fn sits_down(
    m: &mut Memories,
    species: Species,
    stage: Stage,
    name: &str,
    enveloped: bool,
    today: &str,
) -> Vec<String> {
    if stage >= Stage::Elder && !m.walrus.named {
        m.walrus.day = today.to_owned();
        return walrus::NAME.iter().map(|l| (*l).to_owned()).collect();
    }
    if m.walrus.day == today {
        return Vec::new();
    }
    m.walrus.day = today.to_owned();
    // A hint about their own buddy among every few words of lore.
    let hints = walrus::hints(species);
    let lore: Vec<&str> = walrus::LORE
        .iter()
        .chain(keeper::WALRUS)
        .chain(keeper::WALRUS_ON_HUNTER)
        .chain(if m.walrus.named { walrus::NAMED } else { &[] })
        .chain(envelope_after(enveloped))
        .copied()
        .collect();
    let mut lines = Vec::new();
    for (i, few) in lore.chunks(2).enumerate() {
        lines.extend(hints.get(i).map(|l| (*l, name)));
        lines.extend(few.iter().map(|l| (*l, name)));
    }
    walrus_picks(m, &lines).into_iter().collect()
}

/// His word about the envelope, once the player's buddy has opened one.
fn envelope_after(enveloped: bool) -> &'static [&'static str] {
    if enveloped {
        walrus::ENVELOPE_AFTER
    } else {
        &[]
    }
}

/// A hint about one of the buddies at a friends' table.
pub fn about_friends(
    m: &mut Memories,
    seated: &[(Species, String)],
    enveloped: bool,
) -> Option<String> {
    let mut lines: Vec<(&str, &str)> = seated
        .iter()
        .flat_map(|(species, name)| {
            walrus::hints(*species)
                .iter()
                .map(move |l| (*l, name.as_str()))
        })
        .collect();
    if !lines.is_empty() {
        lines.extend(envelope_after(enveloped).iter().map(|l| (*l, "")));
    }
    walrus_picks(m, &lines)
}

/// One aside per visit to a friends' table: said in a quiet moment, for as
/// long as it takes to read, and then never again.
#[derive(Default)]
pub struct Aside(Option<(String, f64)>);

impl Aside {
    /// `quiet`: he has nothing to say but small talk. The second value: how
    /// long until the line goes.
    pub fn line(
        &mut self,
        quiet: bool,
        time: f64,
        pick: impl FnOnce() -> Option<String>,
    ) -> Option<(&str, Duration)> {
        if !quiet {
            return None;
        }
        if self.0.is_none() {
            self.0 = pick().map(|line| (line, time));
        }
        let (line, since) = self.0.as_ref()?;
        let left = reading_time(line).as_secs_f64() - (time - since);
        (left > 0.0).then(|| (line.as_str(), Duration::from_secs_f64(left)))
    }
}

// ----------------------------------------------------------- The villagers ---

/// What Nana Moss says this time: about one time in three, about this buddy.
pub fn nana(species: Species, name: &str, dice: &mut Dice) -> String {
    let line = if dice.roll(3) == 0 {
        villagers::nana_on(species)
    } else {
        {
            let all: Vec<&str> = villagers::NANA
                .iter()
                .chain(keeper::NANA)
                .chain(keeper::NANA_ON_HUNTER)
                .copied()
                .collect();
            all[dice.roll(all.len())]
        }
    };
    line.replace("{name}", name)
}

/// And Pip.
pub fn pip(name: &str, dice: &mut Dice) -> String {
    let all: Vec<&str> = villagers::PIP.iter().chain(keeper::PIP).copied().collect();
    all[dice.roll(all.len())].replace("{name}", name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{services::settings::Settings, shell::buddy::talk};
    use banada_core::buddy::Temper;
    use banada_core::ranks::Branch;

    /// Fits its tag on Home, as in `talk`'s tests.
    const FITS: usize = 88;

    fn scene(today: u64) -> Scene {
        let settings = Settings {
            install_id: "0123456789abcdef0123456789abcdef".into(),
            ..Settings::default()
        };
        let mut scene = Scene::of(&settings, "Thomas", Vec::new());
        scene.name = "Biscuit".into();
        scene.species = Species::Dragon;
        scene.temper = Temper::Chatty;
        scene.stage = Stage::Fledgling;
        // Enough calendar for the test: from March on.
        scene.today = if today < 31 {
            format!("2027-03-{:02}", today + 1)
        } else {
            format!("2027-04-{:02}", today - 30)
        };
        scene.days = today as u32 + 1;
        scene.unhinged = false;
        scene
    }

    fn titles_beats() -> Vec<&'static str> {
        story::of(Species::Dragon)
            .unwrap()
            .chapters
            .iter()
            .flat_map(|c| c.beats.iter().copied())
            .collect()
    }

    #[test]
    fn every_buddy_has_a_whole_story() {
        for &species in Species::ALL {
            let story = story::of(species).unwrap_or_else(|| panic!("no story: {species:?}"));
            for chapter in &story.chapters {
                assert!(
                    chapter.beats.len() >= 3 && !chapter.after.is_empty(),
                    "{species:?}: {}",
                    chapter.title
                );
            }
            assert!(
                !story.elder.is_empty() && !walrus::hints(species).is_empty(),
                "{species:?}"
            );
        }
    }

    #[test]
    fn every_line_fits_and_only_names_the_buddy() {
        let mut lines: Vec<&str> = Vec::new();
        for &species in Species::ALL {
            let story = story::of(species).unwrap();
            lines.extend(
                story
                    .chapters
                    .iter()
                    .flat_map(|c| c.beats.iter().chain(c.after).copied()),
            );
            lines.extend(story.elder.iter().chain(walrus::hints(species)).copied());
            lines.push(villagers::nana_on(species));
        }
        lines.extend(
            [
                Branch::Army,
                Branch::Marines,
                Branch::Navy,
                Branch::AirForce,
            ]
            .into_iter()
            .flat_map(walrus::eagle)
            .copied(),
        );
        lines.extend(
            [
                walrus::ENVELOPES,
                walrus::MAPLE,
                walrus::CLOSE,
                walrus::ENVELOPE_AFTER,
                walrus::LORE,
                walrus::NAME,
                walrus::NAMED,
                villagers::NANA,
                villagers::PIP,
                keeper::ABOUT,
                keeper::NANA,
                keeper::PIP,
                keeper::WALRUS,
                keeper::SAYS,
                keeper::FOREMAN,
                keeper::WALRUS_ON_HUNTER,
                keeper::NANA_ON_HUNTER,
            ]
            .into_iter()
            .flatten()
            .copied(),
        );
        let bad: Vec<(usize, &str)> = lines
            .iter()
            .filter_map(|line| {
                // The name `talk`'s tests fill in.
                let words = line.replace("{name}", "Biscuit");
                (words.chars().count() > FITS || words.contains(['{', '}']))
                    .then(|| (words.chars().count(), *line))
            })
            .collect();
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn five_chapters_in_order_about_a_week_apart() {
        let beats = titles_beats();
        let mut m = Memories::default();
        let mut dice = Dice::default();
        let mut told: Vec<(u64, String)> = Vec::new();
        for day in 0..45 {
            let s = scene(day);
            for _ in 0..12 {
                let words = talk::speak(false, &s, &mut m, &mut dice).unwrap();
                if beats.contains(&words.as_str()) {
                    told.push((day, words));
                }
            }
        }
        assert_eq!(
            told.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>(),
            beats
        );
        assert_eq!(heard(&m, Species::Dragon), 5);
        let chapters = &story::of(Species::Dragon).unwrap().chapters;
        let mut at = 0;
        let days: Vec<u64> = chapters
            .iter()
            .map(|c| {
                let part = &told[at..at + c.beats.len()];
                at += c.beats.len();
                assert!(part.iter().all(|(day, _)| *day == part[0].0), "one sitting");
                part[0].0
            })
            .collect();
        assert_eq!(days, [1, 7, 13, 19, 25]);
    }

    #[test]
    fn a_chapter_cut_short_starts_again() {
        let beats = titles_beats();
        let mut m = Memories::default();
        let s = scene(3);
        assert_eq!(beat(&s, &mut m).as_deref(), Some(beats[0]));
        assert_eq!(beat(&s, &mut m).as_deref(), Some(beats[1]));
        // Banada closes: how far it got is not written down.
        let mut m: Memories = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(heard(&m, Species::Dragon), 0);
        assert_eq!(beat(&s, &mut m).as_deref(), Some(beats[0]));
        // Another kind of buddy starts its own story.
        let other = Scene {
            species: Species::Yeti,
            ..s.clone()
        };
        assert_eq!(
            beat(&other, &mut m).as_deref(),
            Some(story::of(Species::Yeti).unwrap().chapters[0].beats[0])
        );
    }

    #[test]
    fn an_elder_says_its_line_once_it_has_told_all() {
        let line = story::of(Species::Dragon).unwrap().elder[0];
        let story = StoryAt {
            species: word(Species::Dragon),
            heard: 5,
            ..StoryAt::default()
        };
        let mut m = Memories {
            story,
            ..Memories::default()
        };
        let mut s = scene(20);
        assert_eq!(elder(&s, &mut m), None, "not yet an Elder");
        s.stage = Stage::Elder;
        assert_eq!(
            talk::speak(false, &s, &mut m, &mut Dice::default()).as_deref(),
            Some(line)
        );
        assert_eq!(elder(&s, &mut m), None, "once");
    }

    #[test]
    fn settings_from_before_the_story_load() {
        let m: Memories =
            serde_json::from_str(r#"{"quiet":true,"seen":"2027-01-01","pets":3}"#).unwrap();
        assert!(
            m.quiet && m.story == StoryAt::default() && !m.walrus.named && m.walrus.said.is_empty()
        );
    }

    #[test]
    fn mr_walrus_gives_his_name_once() {
        let mut m = Memories::default();
        let at = |m: &mut Memories, stage, day: &str| {
            sits_down(m, Species::Dragon, stage, "Biscuit", false, day)
        };
        let first = at(&mut m, Stage::Grown, "2027-01-01");
        assert!(
            first.len() == 1 && first[0].contains("Biscuit"),
            "{first:?}"
        );
        assert!(
            at(&mut m, Stage::Grown, "2027-01-01").is_empty(),
            "one visit a day"
        );
        assert_ne!(at(&mut m, Stage::Grown, "2027-01-02"), first);
        assert_eq!(at(&mut m, Stage::Elder, "2027-01-02"), walrus::NAME);
        // Left before the end: again. Heard to the end: never.
        assert_eq!(at(&mut m, Stage::Elder, "2027-01-03"), walrus::NAME);
        m.walrus.named = true;
        let mut lines = Vec::new();
        for day in 0..40 {
            lines.extend(at(&mut m, Stage::Elder, &format!("day {day}")));
        }
        assert!(!lines.iter().any(|l| l == walrus::NAME[2]));
        assert!(walrus::NAMED
            .iter()
            .all(|l| lines.iter().any(|said| said == l)));
    }

    #[test]
    fn what_envelope() {
        let said = |enveloped: bool| {
            let mut m = Memories::default();
            (1..60)
                .flat_map(|d| {
                    sits_down(
                        &mut m,
                        Species::Dragon,
                        Stage::Fledgling,
                        "Biscuit",
                        enveloped,
                        &format!("day {d}"),
                    )
                })
                .any(|l| l == walrus::ENVELOPE_AFTER[0])
        };
        assert!(said(true) && !said(false));
        let mut m = Memories::default();
        let seated = [(Species::Yeti, "Momo".to_owned())];
        assert!((0..9).any(|_| about_friends(&mut m, &seated, true)
            .is_some_and(|l| l == walrus::ENVELOPE_AFTER[0])));
        assert!((0..9).all(|_| about_friends(&mut m, &seated, false)
            .is_some_and(|l| l != walrus::ENVELOPE_AFTER[0])));
    }
}

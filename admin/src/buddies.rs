//! The friends' lineup: each app sends its buddy's card (`POST /buddies`)
//! about once a minute while its window is open, and gets everyone's back.
//! Only approved friends are listed or answered (`server` checks), and what
//! they get holds first names, never install ids.
//!
//! Kept as `buddies.json` in the usage folder (beside `site\`, never
//! served). Who is here right now is only remembered, not written.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use banada_core::{
    aura::Aura,
    buddy::{growth, pick_key, Buddy, Card, CardPost, Feat, Friend, Stage, NAME_CHARS},
    identity::clean_name,
};
use serde::{Deserialize, Serialize};

use crate::{access::Access, inbox::Refused, usage};

/// Longest `/buddies` body accepted.
pub const MAX_BYTES: usize = 1024;
/// Apps write once a minute: after this many quiet seconds a friend left.
const HERE_FOR: u64 = 150;
/// More than anyone can have, so a made-up number can't stretch the page.
const MAX_METRES: u32 = 999_999;
/// A hatch Discord didn't hear about (the bot was off) is news this long.
const NEWS_FOR: u64 = 7 * 24 * 60 * 60;
/// Wait this long before telling the bot again after it didn't listen.
const RETRY_AFTER: u64 = 10 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    /// `None`: the friend turned usage off.
    #[serde(default)]
    card: Option<Card>,
    /// When its card first came (seconds since 1970, UTC).
    hatched: u64,
    /// Discord knows.
    #[serde(default)]
    told: bool,
    /// How far along Discord thinks it is, in growth points.
    #[serde(default)]
    told_growth: u32,
    /// The achievements Discord knows.
    #[serde(default)]
    told_feats: Vec<String>,
}

impl Kept {
    /// What happened since Discord last heard, once it has welcomed it.
    fn grew(&self) -> Option<What> {
        let card = self.card.as_ref()?;
        let stage = Some(card.stage()).filter(|s| *s > Stage::at(self.told_growth));
        let feats: Vec<Feat> =
            card.feats.iter().filter(|w| !self.told_feats.contains(w)).filter_map(|w| Feat::of(w)).collect();
        (stage.is_some() || !feats.is_empty()).then_some(What::Grew { stage, feats })
    }
}

#[derive(Default)]
struct State {
    kept: BTreeMap<String, Kept>,
    seen: HashMap<String, u64>,
    /// When the bot was last told about each hatch.
    tried: HashMap<String, u64>,
}

/// The server's lineup.
pub struct Lineup {
    dir: PathBuf,
    state: Mutex<State>,
}

/// Something about a buddy that Discord should hear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub id: String,
    pub owner: String,
    pub card: Card,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Hatched {
        /// Buddies in the igloo now, this one included.
        count: usize,
    },
    /// It reached a stage, achieved something, or both.
    Grew { stage: Option<Stage>, feats: Vec<Feat> },
}

fn file(dir: &Path) -> PathBuf {
    dir.join("buddies.json")
}

fn tidy(card: Card, now: u64) -> Option<Card> {
    let mut card = card.honest(now);
    let name: String = clean_name(&card.name)?.chars().take(NAME_CHARS).collect();
    card.name = name.trim().to_owned();
    card.best = card.best.min(MAX_METRES);
    card.buddy.aura = card.buddy.aura.map(Aura::tidy);
    card.hat = card.hat.filter(|h| h.len() <= 20 && h.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
    Some(card)
}

impl Lineup {
    /// Read what was kept. A damaged file is set aside: apps send their
    /// cards again within a minute.
    pub fn open(dir: impl Into<PathBuf>) -> Lineup {
        let dir = dir.into();
        let mut state = State::default();
        if let Ok(bytes) = fs::read(file(&dir)) {
            match serde_json::from_slice(&bytes) {
                Ok(kept) => state.kept = kept,
                Err(_) => drop(fs::rename(file(&dir), dir.join("buddies.damaged.json"))),
            }
        }
        Lineup { dir, state: Mutex::new(state) }
    }

    /// Take `id`'s card (`usage` = it may be shown) and answer with the
    /// lineup, as JSON.
    pub fn post(&self, id: &str, usage: bool, body: &[u8], access: &Access, now: u64) -> Result<String, Refused> {
        let post: CardPost = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
        let card = match post.card.filter(|_| usage) {
            Some(card) => Some(tidy(card, now).ok_or(Refused::Bad)?),
            None => None,
        };
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if card.is_some() {
            state.seen.insert(id.to_owned(), now);
        } else {
            state.seen.remove(id);
        }
        let changed = match (state.kept.get_mut(id), card) {
            (Some(kept), card) => {
                let changed = kept.card != card;
                kept.card = card;
                changed
            }
            (None, Some(card)) => {
                // What it had when it came isn't news, only what follows.
                let (told_growth, told_feats) = (growth(card.days, card.extra), card.feats.clone());
                state.kept.insert(id.to_owned(), Kept { card: Some(card), hatched: now, told: false, told_growth, told_feats });
                true
            }
            (None, None) => false,
        };
        if changed {
            self.save(&state).map_err(|_| Refused::Full)?;
        }
        let names = usage::load_labels(&self.dir);
        let friends: Vec<Friend> = shown(&state, access)
            .map(|(id, card)| Friend {
                key: pick_key(id),
                owner: names.get(id).cloned().unwrap_or_default(),
                card: card.clone(),
                here: state.seen.get(id).is_some_and(|at| now.saturating_sub(*at) < HERE_FOR),
            })
            .collect();
        Ok(serde_json::json!({ "friends": friends }).to_string())
    }

    /// Is there anything about `id`'s buddy Discord hasn't heard? (A quick
    /// look, before the bot's settings are read.)
    pub fn maybe_news(&self, id: &str) -> bool {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.kept.get(id).is_some_and(|k| k.card.is_some() && (!k.told || k.grew().is_some()))
    }

    /// What Discord should hear about `id`'s buddy now: first that it
    /// hatched (while that is news), then what it achieved. Counts as a try,
    /// so the bot isn't asked again right away.
    pub fn news(&self, id: &str, access: &Access, now: u64) -> Option<News> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let kept = state.kept.get(id)?;
        let card = kept.card.clone()?;
        let tried = state.tried.get(id).is_some_and(|at| now.saturating_sub(*at) < RETRY_AFTER);
        if tried {
            return None;
        }
        let what = if !kept.told && now.saturating_sub(kept.hatched) <= NEWS_FOR {
            What::Hatched { count: shown(&state, access).count() }
        } else {
            kept.grew()?
        };
        state.tried.insert(id.to_owned(), now);
        let owner = usage::load_labels(&self.dir).get(id).cloned().unwrap_or_default();
        Some(News { id: id.to_owned(), owner, card, what })
    }

    /// Discord heard this.
    pub fn told(&self, news: &News) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.tried.remove(&news.id);
        if let Some(kept) = state.kept.get_mut(&news.id) {
            match &news.what {
                What::Hatched { .. } => kept.told = true,
                What::Grew { .. } => {
                    kept.told_growth = kept.told_growth.max(growth(news.card.days, news.card.extra));
                    for feat in &news.card.feats {
                        if !kept.told_feats.contains(feat) {
                            kept.told_feats.push(feat.clone());
                        }
                    }
                }
            }
            let _ = self.save(&state);
        }
    }

    fn save(&self, state: &State) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let tmp = file(&self.dir).with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&state.kept).map_err(std::io::Error::other)?)?;
        fs::rename(&tmp, file(&self.dir))
    }
}

/// Everyone's buddy as their app last sent it, by install id, for the
/// owner's Usage page.
pub fn kept(dir: &Path) -> BTreeMap<String, Buddy> {
    let kept: BTreeMap<String, Kept> = fs::read(file(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    kept.into_iter().filter_map(|(id, k)| Some((id, k.card?.buddy))).collect()
}

/// The cards friends may see: those of approved friends.
fn shown<'a>(state: &'a State, access: &'a Access) -> impl Iterator<Item = (&'a String, &'a Card)> {
    state.kept.iter().filter(|(id, _)| access.is_approved(id)).filter_map(|(id, k)| Some((id, k.card.as_ref()?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::{
        aura::{Charm, Colours, Motion, Shape, PACE, SHADE, TILT},
        buddy::{parse_lineup, Glow, Species, Temper},
    };

    /// 2027-01-19: buddies are 30 days old.
    const NOW: u64 = 1_797_724_800 + 30 * 86_400;

    const SAM: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const JO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn body(name: &str, best: u32) -> Vec<u8> {
        grown(name, best, 3, 0, &[])
    }

    fn grown(name: &str, best: u32, days: u32, extra: u32, feats: &[&str]) -> Vec<u8> {
        let feats = feats.iter().map(|f| (*f).to_owned()).collect();
        let card = Card { name: name.into(), buddy: Buddy::of(name), days, hat: None, best, extra, feats };
        serde_json::to_vec(&CardPost { card: Some(card) }).unwrap()
    }

    fn setup(name: &str) -> (PathBuf, Access) {
        let dir = std::env::temp_dir().join(format!("banada-buddies-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut access = Access::default();
        access.set_approved(SAM, true).unwrap();
        access.set_approved(JO, true).unwrap();
        usage::set_label(&dir, SAM, "Sam").unwrap();
        (dir, access)
    }

    #[test]
    fn everyone_sees_everyone_without_ids() {
        let (dir, mut access) = setup("lineup");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, true, &body("Pixel", 1980), &access, 1000).unwrap();
        let answer = lineup.post(JO, true, &body("A very long name\u{7}", u32::MAX), &access, 1100).unwrap();
        assert!(!answer.contains(SAM) && !answer.contains(JO));
        let friends = parse_lineup(answer.as_bytes()).unwrap();
        assert_eq!((friends[0].owner.as_str(), friends[0].card.name.as_str(), friends[0].here), ("Sam", "Pixel", true));
        assert_eq!((friends[1].owner.as_str(), friends[1].card.name.as_str()), ("", "A very long na"));
        assert_eq!(friends[1].card.best, MAX_METRES);
        // Later Sam has closed it; a restarted server still knows the card.
        let lineup = Lineup::open(&dir);
        let friends = parse_lineup(lineup.post(JO, true, &body("Moose", 5), &access, 2000).unwrap().as_bytes()).unwrap();
        assert_eq!(friends.iter().map(|f| f.here).collect::<Vec<_>>(), [false, true]);
        // No longer approved: gone from the lineup.
        access.set_approved(SAM, false).unwrap();
        let friends = parse_lineup(lineup.post(JO, true, &body("Moose", 5), &access, 2001).unwrap().as_bytes()).unwrap();
        assert_eq!(friends.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_aura_is_passed_on_and_fits() {
        let (dir, access) = setup("aura");
        let lineup = Lineup::open(&dir);
        // The longest of everything.
        let aura = Aura {
            motion: Motion::Shimmer, pace: 255, colours: Colours::VioletCoral, shape: Shape::Curtain,
            charm: Charm::Snowflakes, phase: 255, tilt: -128, strands: 255, shade: 255,
        };
        let buddy = Buddy { species: Species::Narwhal, glow: Glow::Violet, accent: Glow::Amber, temper: Temper::Gremlin, aura: Some(aura) };
        let card = Card {
            name: "\u{1F427}".repeat(NAME_CHARS), buddy, days: u32::MAX, hat: Some("goggles".into()), best: u32::MAX, extra: u32::MAX,
            feats: Feat::ALL.iter().map(|f| f.word().to_owned()).collect(),
        };
        let body = serde_json::to_vec(&CardPost { card: Some(card) }).unwrap();
        assert!(body.len() <= MAX_BYTES, "{} bytes", body.len());
        let answer = lineup.post(SAM, true, &body, &access, NOW).unwrap();
        let got = parse_lineup(answer.as_bytes()).unwrap()[0].card.buddy;
        assert_eq!(got, Buddy { aura: Some(aura.tidy()), ..buddy });
        let a = got.aura.unwrap();
        assert!(a.pace <= PACE && a.tilt.abs() <= TILT && a.shade <= SHADE);
        assert_eq!(kept(&dir), BTreeMap::from([(SAM.to_owned(), got)]));
        assert!(kept(&dir.join("nowhere")).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn usage_off_leaves_the_lineup() {
        let (dir, access) = setup("off");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, true, &body("Pixel", 1), &access, 1).unwrap();
        assert_eq!(lineup.post(SAM, false, &body("Pixel", 1), &access, 2).unwrap(), r#"{"friends":[]}"#);
        assert!(!fs::read_to_string(file(&dir)).unwrap().contains("Pixel"));
        assert!(lineup.post(SAM, true, b"nonsense", &access, 3).is_err());
        assert!(lineup.post(SAM, true, &body("  ", 1), &access, 3).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hatch_is_told_once_and_only_while_it_is_news() {
        let (dir, access) = setup("news");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, true, &body("Pixel", 0), &access, 1000).unwrap();
        let hatch = lineup.news(SAM, &access, 1000).unwrap();
        assert_eq!((hatch.owner.as_str(), &hatch.what), ("Sam", &What::Hatched { count: 1 }));
        assert_eq!(lineup.news(SAM, &access, 1060), None, "not again right away");
        assert!(lineup.news(SAM, &access, 1000 + RETRY_AFTER).is_some(), "the bot was off: try again");
        lineup.told(&hatch);
        let lineup = Lineup::open(&dir);
        assert_eq!(lineup.news(SAM, &access, 9000), None);
        lineup.post(JO, true, &body("Moose", 0), &access, 1000).unwrap();
        assert_eq!(lineup.news(JO, &access, 1001 + NEWS_FOR), None, "old news");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn growing_up_and_achievements_are_told_once() {
        let (dir, access) = setup("grew");
        let lineup = Lineup::open(&dir);
        // What it brought along is no news, its hatch is.
        lineup.post(SAM, true, &grown("Pixel", 0, 9, 0, &["unpacked"]), &access, NOW).unwrap();
        let hatch = lineup.news(SAM, &access, NOW).unwrap();
        lineup.told(&hatch);
        assert!(!lineup.maybe_news(SAM));
        // Ten busy days: a Fledgling, and one achievement.
        lineup.post(SAM, true, &grown("Pixel", 0, 11, 90, &["unpacked", "handy", "nonsense"]), &access, NOW + 60).unwrap();
        assert!(lineup.maybe_news(SAM));
        let news = lineup.news(SAM, &access, NOW + 60).unwrap();
        assert_eq!(news.what, What::Grew { stage: Some(Stage::Fledgling), feats: vec![Feat::Handy] });
        assert_eq!(lineup.news(SAM, &access, NOW + 120), None, "not again right away");
        assert!(lineup.news(SAM, &access, NOW + 60 + RETRY_AFTER).is_some(), "the bot was off: try again");
        lineup.told(&news);
        // Still so after a restart, and when an app forgets and earns it again.
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, true, &grown("Pixel", 0, 1, 0, &[]), &access, NOW + 9000).unwrap();
        lineup.post(SAM, true, &grown("Pixel", 0, 11, 90, &["handy"]), &access, NOW + 9060).unwrap();
        assert!(!lineup.maybe_news(SAM));
        // Nobody is an elder yet, whatever an app says.
        lineup.post(SAM, true, &grown("Pixel", 0, 5000, 90_000, &["handy"]), &access, NOW + 9120).unwrap();
        assert_eq!(lineup.news(SAM, &access, NOW + 9120), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lineup_from_before_achievements_still_opens() {
        let (dir, access) = setup("older");
        let old = r#"{"SAM":{"card":{"name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2,"best":7},"hatched":5,"told":true}}"#;
        fs::write(file(&dir), old.replace("SAM", SAM)).unwrap();
        let lineup = Lineup::open(&dir);
        assert!(!lineup.maybe_news(SAM));
        lineup.post(SAM, true, &grown("Pixel", 7, 2, 4, &["unpacked"]), &access, NOW).unwrap();
        assert_eq!(lineup.news(SAM, &access, NOW).unwrap().what, What::Grew { stage: None, feats: vec![Feat::Unpacked] });
        let _ = fs::remove_dir_all(&dir);
    }
}

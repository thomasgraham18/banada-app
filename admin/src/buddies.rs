//! The friends' lineup: each app sends its buddy's card (`POST /buddies`)
//! about once a minute while it runs, and gets everyone's back.
//! Only approved friends are listed or answered (`server` checks), and what
//! they get holds first names, never install or Discord ids.
//!
//! A friend is filed under their Discord id, or under the install id of a PC
//! nobody has signed in on yet (`accounts::Friend::key`). For an account, the
//! buddy's name, hats and days are kept here too, so they are the same on
//! each of its PCs.
//!
//! Buddy visits (`POST /visit`, and the wanders) are decided here, where it
//! is known who is a friend; their limits and their file are in `visits`.
//! The same goes for Igloo 21's hands of the day (`POST /hands`, `hands`).
//!
//! Kept as `buddies.json` in the usage folder (beside `site\`, never
//! served). Who is here right now, and what their PC is busy with, is only
//! remembered, not written. Someone who appears offline stays in the lineup,
//! but is never shown as here (`State::sees`).
//!
//! A friend who opted in (off unless they turned it on) also posts their PC's
//! card and their newest pack news (`banada_core::pc_card`). The newest post
//! says it all: one without them takes them away.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use banada_core::{
    account::{Keep, Outcome},
    aura::Aura,
    buddy::{growth, or_default, Buddy, Species, Card, CardPost, Doing, Feat, Friend, Gift, Purse, Stage, Standing, Wipe, Worn, MAX_GOT, NAME_CHARS, NightBest, Reroll},
    identity::clean_name,
    naming,
    visit::{is_back_id, Ask, Kind, Reply, Word, MAX_KEY},
    hands::{self as daily, Answer},
    hatch,
    pc_card::{PackNews, PcCard},
    skins,
    village::clean_spot,
    gamenight_result::NightGame,
    talk::game_id,
    jam::JamLink,
    song::Song,
};
use serde::{Deserialize, Serialize};

use crate::{
    discord::Face,
    accounts::People,
    dues,
    hands,
    inbox::Refused,
    night,
    picks,
    talk,
    visits::{self, Book, SEEN_SECS, WANDER_ONE_IN},
};

/// Longest `/buddies` body accepted.
pub const MAX_BYTES: usize = 12 * 1024;
/// Apps write once a minute: after this many quiet seconds a friend left.
const HERE_FOR: u64 = 150;
/// More than anyone can have, so a made-up number can't stretch the page.
const MAX_METRES: u32 = 999_999;
/// A hatch Discord didn't hear about (the bot was off) is news this long.
const NEWS_FOR: u64 = 7 * 24 * 60 * 60;
/// Wait this long before telling the bot again after it didn't listen.
const RETRY_AFTER: u64 = 10 * 60;
/// Gift ids remembered as delivered, per friend.
const GOT_KEPT: usize = 500;
/// Gifts kept per friend on the owner's Buddies page (delivered ones go first).
const GIFTS_KEPT: usize = 30;
/// A PC that was handed a gift has this long to say it has it, before another
/// of the account's PCs is handed it. Long, because one that put it in and was
/// closed before saying so does say so when it next opens: only a PC that
/// stays away (reinstalled, sold) should lose it.
const HANDED_SECS: u64 = 3 * 24 * 60 * 60;

/// A gift a PC was handed and hasn't said it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Handed {
    pc: String,
    at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    /// `None`: the friend turned usage off (or it is an animal from a newer
    /// Banada than this one: their app sends it again).
    #[serde(default, deserialize_with = "or_default")]
    card: Option<Card>,
    /// Gifts on their way, by id: each PC has its own purse, so only one of
    /// an account's PCs is handed each.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    handed: BTreeMap<String, Handed>,
    /// When its card first came (seconds since 1970, UTC).
    hatched: u64,
    /// Discord knows.
    #[serde(default)]
    told: bool,
    /// How far along Discord thinks it is, in growth points.
    #[serde(default)]
    told_growth: u32,
    /// The stage Discord knows. `None`: kept before this, by `told_growth`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    told_stage: Option<Stage>,
    /// The achievements Discord knows.
    #[serde(default)]
    told_feats: Vec<String>,
    /// An account's buddy, together from all its PCs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keep: Option<Keep>,
    /// What its igloo held when the app last wrote (owner's eyes only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    purse: Option<Purse>,
    /// Level, purse and things, as friends see them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    standing: Option<Standing>,
    /// The owner's gifts the app put in its igloo (`Gift::id`), oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    got: Vec<String>,
    /// When the app last wrote (seconds since 1970); saved only with a change.
    #[serde(default)]
    last: u64,
    /// The species this account has claimed (one per person): set once, when
    /// the first card of a signed-in friend arrives, and kept even if the
    /// friend later turns usage off. Before this was kept, the card's species.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claimed: Option<String>,
    /// "Let buddies visit", as the app last said (`None`: an app from before
    /// visits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    visitors: Option<bool>,
    /// A PC of theirs can take treats and show what comes back from a visit
    /// (`CardPost::replies`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    replies: bool,
    /// PCs with "Let buddies visit" off: any one of them keeps the account's
    /// visits off (`visitors`), whichever PC checked in last.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    off_pcs: BTreeSet<String>,
    /// Opt-in: the PC's card and the newest pack news, as the last post had
    /// them (friends see these).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pc: Option<PcCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    news: Option<PackNews>,
    /// Starborn since then. Here, not in `card`: apps can't say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    night: Option<u64>,
    /// The owner's last gift that switched it, so it counts once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    night_gift: Option<String>,
    /// When the site first saw it an Elder: its skins open from then
    /// (`banada_core::skins`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    elder_since: Option<u64>,
    /// The skin its app last asked for, open or not.
    #[serde(default, skip_serializing_if = "no_skin")]
    skin: u8,
    /// The second skin was paid for, and whose buddies have visited since it
    /// became an Elder (for the third).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    skin_bought: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    guests: BTreeSet<String>,
    /// The PC whose post `pc`, `news` and `card` are from ("": from before
    /// this was kept).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    shared_by: String,
    /// What is out at their spot in the village, and the PC that said so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spot: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    spot_by: String,
    /// "Friends hear about my games" is off, as the app last said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    quiet_games: bool,
    /// The newest wipe when this was first kept: from before a newer one, it
    /// is gone.
    #[serde(default, skip_serializing_if = "is_zero")]
    wipe: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Kept {
    /// The species this one holds.
    fn species(&self) -> Option<Species> {
        self.claimed.as_deref().and_then(Species::of_word).or_else(|| self.card.as_ref().map(|c| c.buddy.species))
    }

    /// Nobody else can roll these: its own, and while a reroll isn't decided
    /// the one on offer.
    fn holds(&self) -> impl Iterator<Item = Species> {
        let offer = self.keep.as_ref().and_then(|k| k.reroll).filter(|r| !r.done).map(|r| r.offer);
        self.species().into_iter().chain(offer)
    }

    /// The stage Discord knows. Kept from before it was written down, nobody
    /// was past a Fledgling.
    fn told(&self) -> Stage {
        self.told_stage.unwrap_or_else(|| Stage::at(self.told_growth).min(Stage::Fledgling))
    }

    /// What happened since Discord last heard, once it has welcomed it.
    fn grew(&self) -> Option<What> {
        let card = self.card.as_ref()?;
        // One set by hand (testing) is no news for Discord.
        let stage = Some(card.natural_stage()).filter(|s| *s > self.told());
        let feats: Vec<Feat> =
            card.feats.iter().filter(|w| !self.told_feats.contains(w)).filter_map(|w| Feat::of(w)).collect();
        (stage.is_some() || !feats.is_empty()).then_some(What::Grew { stage, feats })
    }
}

#[derive(Default)]
struct State {
    kept: BTreeMap<String, Kept>,
    /// Who wrote lately, per friend and then per PC of theirs.
    seen: HashMap<String, HashMap<String, Seen>>,
    /// When the bot was last told about each hatch.
    tried: HashMap<String, u64>,
    visits: Book,
    hands: hands::Book,
    /// The shapes each friend was just offered, and until when.
    offers: HashMap<String, (Vec<Species>, u64)>,
    /// A file couldn't be read: nothing is taken or written until it can.
    unread: bool,
}

/// The last word from one PC.
struct Seen {
    at: u64,
    offline: bool,
    status: Option<Doing>,
    /// Never written to disk.
    song: Option<Song>,
    /// The Jam being hosted. Never written to disk either.
    jam: Option<JamLink>,
}

impl State {
    /// Read what was kept. A damaged file is set aside: apps send their cards
    /// again within a minute. One that can't be read leaves all of it unread.
    fn load(&mut self, dir: &Path) {
        let read = || Ok::<_, io::Error>((dues::open(dir, KEPT_FILE)?, Book::open(dir)?, hands::Book::open(dir)?));
        self.unread = match read() {
            Ok((kept, visits, hands)) => {
                (self.kept, self.visits, self.hands) = (kept, visits, hands);
                false
            }
            Err(_) => true,
        };
    }

    /// What friends see of `id` now: here or not, and busy with what.
    /// Appearing offline on one PC hides the others too.
    fn sees(&self, id: &str, now: u64) -> (bool, Option<Doing>) {
        let recent = || self.recent(id, now);
        if recent().next().is_none() || self.hides(id, now) {
            return (false, None);
        }
        (true, recent().filter_map(|s| s.status).min())
    }

    /// The song `id` is listening to, from the PC that said so last; nothing
    /// while they aren't seen as here.
    fn hears(&self, id: &str, now: u64) -> Option<Song> {
        if self.hides(id, now) {
            return None;
        }
        self.recent(id, now).filter(|s| s.song.is_some()).max_by_key(|s| s.at).and_then(|s| s.song.clone())
    }

    /// The Jam `id` is hosting, from the PC that said so last; nothing while
    /// they aren't seen as here.
    fn hosts(&self, id: &str, now: u64) -> Option<JamLink> {
        if self.hides(id, now) {
            return None;
        }
        self.recent(id, now).filter(|s| s.jam.is_some()).max_by_key(|s| s.at).and_then(|s| s.jam.clone())
    }

    /// The PCs of `id` that wrote lately.
    fn recent<'a>(&'a self, id: &str, now: u64) -> impl Iterator<Item = &'a Seen> {
        self.seen.get(id).into_iter().flat_map(HashMap::values).filter(move |s| now.saturating_sub(s.at) < HERE_FOR)
    }

    /// Appearing offline on any of them.
    fn hides(&self, id: &str, now: u64) -> bool {
        self.recent(id, now).any(|s| s.offline)
    }

    /// The last time `id` was here since the server started.
    fn last_seen(&self, id: &str) -> Option<&Seen> {
        self.seen.get(id)?.values().max_by_key(|s| s.at)
    }

    /// For visits, stricter than `hides`: also someone who appeared offline
    /// and then left. Their buddy stays home, and nothing wanders to them.
    fn stays_home(&self, id: &str, now: u64) -> bool {
        self.hides(id, now) || self.last_seen(id).is_some_and(|s| s.offline)
    }

    /// Mark whoever is due to be Starborn (`night`). True if anyone was.
    fn gather(&mut self, people: &People, now: u64) -> bool {
        let mut marked = false;
        for host in self.visits.hosts() {
            let ready: BTreeMap<&str, u32> = shown(self, people)
                .filter_map(|(id, card)| Some((id.as_str(), night::brings(card, self.kept.get(id)?.night.is_some())?)))
                .collect();
            let Some(&own) = ready.get(host.as_str()) else { continue };
            let (mut due, brought): (Vec<String>, Vec<u32>) = self
                .visits
                .arrived(&host, now)
                .into_iter()
                .filter_map(|from| Some((from.to_owned(), *ready.get(from)?)))
                .unzip();
            if !night::enough(own, &brought) {
                continue;
            }
            due.push(host);
            for id in due {
                if let Some(kept) = self.kept.get_mut(&id).filter(|k| k.night.is_none()) {
                    kept.night = Some(now);
                    marked = true;
                }
            }
        }
        marked
    }

    /// Maybe a friend's buddy wanders over to `host`, who just checked in:
    /// at most one a day per host and per buddy, only between friends whose
    /// apps let buddies visit, only one seen lately and not hiding.
    fn wander(&mut self, host: &str, people: &People, now: u64, dice: fn() -> u64) {
        // Never to someone hiding: a wander would tell the sender they are here.
        if self.stays_home(host, now) || self.visits.hosted_a_wander(host) || self.visits.waiting(host).len() >= visits::WAITING_PER_HOST {
            return;
        }
        let candidates: Vec<String> = shown(self, people)
            .map(|(id, _)| id)
            .filter(|id| {
                id.as_str() != host
                    && self.kept.get(*id).is_some_and(|k| k.visitors == Some(true))
                    && self.last_seen(id).is_some_and(|s| now.saturating_sub(s.at) < SEEN_SECS)
                    && !self.stays_home(id, now)
                    && !self.visits.has_wandered(id)
                    && !self.visits.visited(id, host)
            })
            .cloned()
            .collect();
        if candidates.is_empty() || !dice().is_multiple_of(WANDER_ONE_IN) {
            return;
        }
        let from = &candidates[(dice() % candidates.len() as u64) as usize];
        self.visits.add(from, host, Kind::Wander, None, dice(), now);
    }
}

/// A random number for the surprises. Should the system have none, nothing
/// happens by chance.
pub(crate) fn random() -> u64 {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_or(1, |()| u64::from_le_bytes(bytes))
}

/// The server's lineup.
pub struct Lineup {
    dir: PathBuf,
    state: Mutex<State>,
    /// Who sits at the friends' table, as the server last said. Kept apart, so
    /// the table's lock and this one are never held together.
    at_table: Mutex<BTreeSet<String>>,
    /// The same for Igloo Hold'em's table: who sits, and who holds the tusk.
    at_holdem: Mutex<(BTreeSet<String>, Option<String>)>,
    /// Who wears Game Night's crown (`set_night_crown`).
    night_crown: Mutex<BTreeSet<String>>,
    /// Game Night's book as last told (`set_talk`).
    talk: Mutex<talk::Snapshot>,
    /// Where chance comes from (tests bring their own).
    dice: fn() -> u64,
    /// This PC's clock from seconds since 1970 (tests bring their own).
    pub(crate) clock: fn(u64) -> u64,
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

const KEPT_FILE: &str = "buddies.json";
const GIFTS_FILE: &str = "buddy-gifts.json";
const WIPE_FILE: &str = "buddy-wipe.json";

fn file(dir: &Path) -> PathBuf {
    dir.join(KEPT_FILE)
}

/// The owner's gifts, by friend (`Kept`'s key). Written by Banada Admin only;
/// the site server only reads it.
fn read_gifts(dir: &Path) -> io::Result<BTreeMap<String, Vec<Gift>>> {
    dues::open(dir, GIFTS_FILE)
}

/// The newest buddy wipe. Written by Banada Admin only, like the gifts.
fn wipe_file(dir: &Path) -> PathBuf {
    dir.join(WIPE_FILE)
}

/// The newest wipe; number 0 if there was none.
pub fn last_wipe(dir: &Path) -> Wipe {
    fs::read(wipe_file(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Everyone hatches again (`everything`: the igloos are cleared too). The site
/// and each app see to their own part when they next meet; what the site had
/// is copied aside first. Returns the wipe's number.
pub fn wipe(dir: &Path, everything: bool, now: u64) -> std::io::Result<u32> {
    // Not `last_wipe`: one that can't be read must not start over at 1.
    let mut wipe: Wipe = match dues::read(dir, WIPE_FILE)? {
        Some(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
        None => Wipe::default(),
    };
    wipe.number += 1;
    wipe.at = now;
    if everything {
        wipe.everything = wipe.number;
    }
    fs::create_dir_all(dir)?;
    if file(dir).exists() {
        fs::copy(file(dir), dir.join(format!("buddies-before-wipe-{}.json", wipe.number)))?;
    }
    dues::save(dir, WIPE_FILE, &wipe)?;
    Ok(wipe.number)
}

/// What is kept, without what a wipe has ended since.
fn read_kept(dir: &Path) -> BTreeMap<String, Kept> {
    let mut kept: BTreeMap<String, Kept> = fs::read(file(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let number = last_wipe(dir).number;
    kept.retain(|_, k| k.wipe >= number);
    kept
}

/// A gift that is about the old buddy (or, after a full wipe, the old igloo):
/// it must not reach the new one.
fn ended_by_wipe(gift: &Gift, wipe: Wipe) -> bool {
    gift.made <= wipe.at && (wipe.everything == wipe.number || gift.edit.as_ref().is_some_and(|e| e.buddy.is_some() || e.set_stage || e.hats.is_some() || e.name.is_some() || e.night.is_some() || e.worn.is_some()))
}

/// The owner's gifts for one friend that still count.
fn live_gifts(dir: &Path, key: &str) -> Vec<Gift> {
    let wipe = last_wipe(dir);
    let mut gifts = read_gifts(dir).unwrap_or_default().remove(key).unwrap_or_default();
    gifts.retain(|g| wipe.number == 0 || !ended_by_wipe(g, wipe));
    gifts
}

/// FNV-1a over ids: the same ids, the same number; 0 for none.
fn fingerprint<'a>(ids: impl Iterator<Item = &'a str>) -> u64 {
    let mut ids = ids.peekable();
    if ids.peek().is_none() {
        return 0;
    }
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for b in ids.flat_map(|id| id.bytes().chain(std::iter::once(b'/'))) {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    hash.max(1)
}

/// `pc` said whether buddies may visit (`None`: its app can't say). True if
/// that changed what is kept.
fn note_visitors(kept: &mut Kept, pc: &str, visitors: Option<bool>) -> bool {
    let Some(on) = visitors else { return false };
    let changed = if on { kept.off_pcs.remove(pc) } else { kept.off_pcs.insert(pc.to_owned()) };
    let all = Some(kept.off_pcs.is_empty());
    let changed = changed || kept.visitors != all;
    kept.visitors = all;
    changed
}

fn note_got(kept: &mut Kept, got: &[String]) -> bool {
    let mut changed = false;
    for id in got {
        if !kept.got.contains(id) {
            kept.got.push(id.clone());
            changed = true;
        }
    }
    let over = kept.got.len().saturating_sub(GOT_KEPT);
    kept.got.drain(..over);
    changed
}

/// The stage the owner last set for this friend, once their app has it. An
/// app's own word for it (`Card::grown`) is never taken.
fn set_stage(gifts: &[Gift], got: &[String]) -> Option<Stage> {
    gifts.iter().rev().filter(|g| got.contains(&g.id)).find_map(|g| g.edit.as_ref().filter(|e| e.set_stage)).and_then(|e| e.stage)
}

/// Cut `gifts` down to those for this PC, and note them as its own if it
/// puts gifts in. `true` if what is kept changed.
fn hand_out(kept: &mut Kept, gifts: &mut Vec<Gift>, pc: &str, takes: bool, now: u64) -> bool {
    let had = kept.handed.len();
    kept.handed.retain(|id, h| !kept.got.contains(id) && now.saturating_sub(h.at) < HANDED_SECS);
    let mut changed = kept.handed.len() != had;
    gifts.retain(|g| !kept.got.contains(&g.id) && kept.handed.get(&g.id).is_none_or(|h| h.pc == pc));
    for gift in gifts.iter().filter(|_| takes) {
        kept.handed.entry(gift.id.clone()).or_insert_with(|| {
            changed = true;
            Handed { pc: pc.to_owned(), at: now }
        });
    }
    changed
}

/// What the owner last put on this buddy for show, once their app has it. An
/// app's own word for it (`Card::worn`) is never taken.
fn set_worn(gifts: &[Gift], got: &[String]) -> Option<Worn> {
    gifts.iter().rev().filter(|g| got.contains(&g.id)).find_map(|g| g.edit.as_ref()?.worn).filter(|w| *w != Worn::default())
}

fn tidy(card: Card, now: u64) -> Option<Card> {
    let mut card = card.honest(now);
    let name: String = clean_name(&card.name)?.chars().take(NAME_CHARS).collect();
    card.name = naming::shown(name.trim().to_owned());
    (card.night, card.worn) = (None, None);
    card.best = card.best.min(MAX_METRES);
    card.buddy.aura = card.buddy.aura.map(Aura::tidy);
    card.hat = card.hat.filter(|h| h.len() <= 20 && h.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
    Some(card)
}

impl Lineup {
    /// Read what was kept (`State::load`).
    pub fn open(dir: impl Into<PathBuf>) -> Lineup {
        let dir = dir.into();
        let mut state = State::default();
        state.load(&dir);
        Lineup { dir, state: Mutex::new(state), at_table: Mutex::default(), at_holdem: Mutex::default(), night_crown: Mutex::default(), talk: Mutex::default(), dice: random, clock: hands::local_secs }
    }

    /// Has what is kept been read? Tried again if not. While it hasn't, the
    /// server answers nothing about buddies: it would look like nobody's.
    pub fn readable(&self) -> bool {
        !self.locked().unread
    }

    /// Take `id`'s card (`usage` = it may be shown) and answer with the
    /// lineup, as JSON. `id`: see the top; `pc`: the install id it came from.
    /// An account also gets `me`.
    pub fn post(&self, id: &str, pc: &str, usage: bool, body: &[u8], people: &People, now: u64) -> Result<String, Refused> {
        let post: CardPost = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
        let got: Vec<String> = post.got.into_iter().filter(|id| id.len() <= 40).take(MAX_GOT).collect();
        // Visits and their news are forgotten once the app has them; gifts are
        // remembered.
        let (visits_got, got): (Vec<String>, Vec<String>) = got.into_iter().partition(|id| banada_core::visit::is_visit_id(id));
        let (backs_got, got): (Vec<String>, Vec<String>) = got.into_iter().partition(|id| is_back_id(id));
        let visitors = post.visitors;
        let quiet_games = post.quiet_games;
        let has_card = post.card.is_some();
        let (skin, skin_bought) = (post.skin.min(skins::NAMES.len() as u8), post.skin_bought);
        let purse = post.purse.filter(|_| usage && post.card.is_some()).map(Purse::tidy);
        let mut card = match post.card.filter(|_| usage) {
            Some(card) => Some(tidy(card, now).ok_or(Refused::Bad)?),
            None => None,
        };
        // Only with a card, and only as this post has them: leaving one out
        // is how turning its switch off takes it away.
        let pc_card = post.pc.filter(|_| card.is_some()).map(PcCard::cleaned);
        let news = post.news.filter(|_| card.is_some() && !post.appear_offline).and_then(|n| n.cleaned(now));
        let spot = clean_spot(post.spot);
        let song = post.song.filter(|_| card.is_some() && !post.appear_offline).and_then(|s| s.cleaned());
        let jam = post.jam.filter(|_| card.is_some() && !post.appear_offline);
        let is_account = people.accounts.accounts.contains_key(id);
        // A PC with a buddy sends its card, and only it puts gifts in.
        let owners = live_gifts(&self.dir, id);
        let mut state = self.locked();
        if state.unread {
            return Err(Refused::Full);
        }
        let wipe = last_wipe(&self.dir);
        // An app that hasn't been through the newest wipe still has the old
        // buddy: nothing of it is taken, it only hears about the wipe.
        let stale = post.wipe < wipe.number;
        if stale {
            card = None;
        }
        let purse = purse.filter(|_| !stale);
        let standing = post.standing.filter(|_| card.is_some()).map(Standing::honest);
        // Only an accepted card that isn't hiding may tell a sender that their
        // buddy got here.
        let may_tell = card.is_some() && !post.appear_offline;
        // Does this post say that an edit of the buddy itself has arrived?
        let edited = {
            let had = state.kept.get(id).map(|k| k.got.as_slice()).unwrap_or_default();
            owners.iter().any(|g| g.edit.as_ref().is_some_and(|e| e.buddy.is_some()) && got.contains(&g.id) && !had.contains(&g.id))
        };
        let undecided = |k: Option<&Keep>| k.and_then(|k| k.reroll).is_none_or(|r| !r.done);
        let was_undecided = undecided(state.kept.get(id).and_then(|k| k.keep.as_ref()));
        if let Some(card) = &mut card {
            let had = state.kept.get(id).map(|k| k.got.clone()).unwrap_or_default();
            let has = [had, got.clone()].concat();
            (card.grown, card.worn) = (set_stage(&owners, &has), set_worn(&owners, &has));
        }
        // An account's PCs each know a part of it: put them together first.
        let mut keep = state.kept.get(id).and_then(|k| k.keep.clone());
        if let (true, Some(card)) = (is_account, &mut card) {
            let sent = post.keep.and_then(|k| k.cleaned(now)).unwrap_or_else(|| Keep::of_card(card));
            let all = keep.get_or_insert_with(|| sent.clone());
            all.merge(&sent);
            card.name = all.name.clone();
            card.hat = all.wearing.clone();
            (card.days, card.extra, card.best) = (all.days, all.extra, all.best.min(MAX_METRES));
            card.feats = all.feats.clone();
            // A PC that hasn't heard of a change still shows the old buddy.
            if let Some(changed) = all.made.buddy {
                card.buddy = Buddy { aura: changed.aura.or(card.buddy.aura), ..changed };
            }
            // From a PC whose Banada doesn't know about auras yet.
            card.buddy.aura = card.buddy.aura.or(all.met.map(|m| m.aura));
        }
        // A new animal by the owner's edit or the reroll: the claim moves along,
        // and the other one is free again.
        let moved = edited || (was_undecided && !undecided(keep.as_ref()));
        // A song or a Jam isn't held for anyone who has gone quiet. (The rest of what
        // was seen stays: visits go by it.)
        for seen in state.seen.values_mut().flat_map(HashMap::values_mut).filter(|s| now.saturating_sub(s.at) >= HERE_FOR) {
            seen.song = None;
            seen.jam = None;
        }
        if card.is_some() {
            let pcs = state.seen.entry(id.to_owned()).or_default();
            pcs.retain(|_, s| now.saturating_sub(s.at) < HERE_FOR);
            pcs.insert(pc.to_owned(), Seen { at: now, offline: post.appear_offline, status: post.status, song, jam });
        } else if let Some(pcs) = state.seen.get_mut(id) {
            pcs.remove(pc);
        }
        // Two PCs have two igloos: only the one that last set the spot says
        // what it is, until it goes quiet and another has something out.
        let spot_lately = state.kept.get(id).is_some_and(|k| {
            state.seen.get(id).and_then(|pcs| pcs.get(&k.spot_by)).is_some_and(|s| now.saturating_sub(s.at) < HERE_FOR)
        });
        let changed = match (state.kept.get_mut(id).filter(|_| !stale), card) {
            (Some(kept), mut card) => {
                // Each of an account's PCs knows its own Polar Pulse rides.
                // Not from before a wipe: that one starts over.
                if let (true, Some(card), Some(had)) = (is_account && kept.wipe >= wipe.number, &mut card, &kept.card) {
                    NightBest::merge(&mut card.pulse, &had.pulse);
                }
                // A clock that runs ahead is cut back to now on every post:
                // not a change worth writing down.
                let told = |n: &Option<PackNews>| n.as_ref().map(|n| (n.pack.clone(), n.version.clone(), n.verb));
                let changed = kept.card != card || kept.keep != keep || kept.purse != purse || kept.standing != standing || kept.pc != pc_card || told(&kept.news) != told(&news);
                (kept.pc, kept.news) = (pc_card, news);
                if card.is_some() {
                    kept.shared_by = pc.to_owned();
                }
                let before = kept.spot.clone();
                if card.is_none() {
                    kept.spot.clear();
                } else if kept.spot_by == pc || (!spot.is_empty() && !spot_lately) {
                    // Nothing out: the say is free for the other PC.
                    let by = if spot.is_empty() { String::new() } else { pc.to_owned() };
                    (kept.spot, kept.spot_by) = (spot.clone(), by);
                }
                let changed = changed || kept.spot != before || kept.quiet_games != quiet_games;
                kept.quiet_games = quiet_games;
                kept.card = card;
                kept.keep = keep.clone();
                kept.purse = purse;
                kept.standing = standing;
                let mut changed = note_got(kept, &got) || changed;
                changed |= post.replies && kept.card.is_some() && !std::mem::replace(&mut kept.replies, true);
                changed |= note_visitors(kept, pc, visitors);
                if is_account && (kept.claimed.is_none() || (moved && kept.card.is_some())) {
                    // Claimed by the first card; an older buddy keeps its species.
                    kept.claimed = kept.card.as_ref().map(|c| c.buddy.species.word().to_owned());
                    changed |= kept.claimed.is_some();
                }
                if changed {
                    kept.last = now;
                }
                changed
            }
            (None, Some(card)) => {
                // What it had when it came isn't news, only what follows.
                let (told_growth, told_feats) = (growth(card.days, card.extra), card.feats.clone());
                let mut kept = Kept {
                    claimed: is_account.then(|| card.buddy.species.word().to_owned()),
                    told_stage: Some(card.natural_stage()),
                    card: Some(card), handed: BTreeMap::new(), hatched: now, told: false, told_growth, told_feats, keep: keep.clone(), purse, standing, got: Vec::new(), last: now,
                    visitors: None,
                    replies: post.replies,
                    off_pcs: BTreeSet::new(),
                    pc: pc_card, news,
                    night: None,
                    night_gift: None,
                    elder_since: None,
                    skin: 0,
                    skin_bought: false,
                    guests: BTreeSet::new(),
                    shared_by: pc.to_owned(),
                    spot_by: if spot.is_empty() { String::new() } else { pc.to_owned() },
                    spot: spot.clone(),
                    quiet_games,
                    wipe: wipe.number,
                };
                note_visitors(&mut kept, pc, visitors);
                note_got(&mut kept, &got);
                state.kept.insert(id.to_owned(), kept);
                true
            }
            (None, None) => false,
        };
        let mut changed = changed;
        if let Some(kept) = state.kept.get_mut(id).filter(|_| has_card) {
            if skin_bought && !kept.skin_bought {
                (kept.skin_bought, changed) = (true, true);
            }
            if kept.skin != skin {
                (kept.skin, changed) = (skin, true);
            }
            if kept.elder_since.is_none() && kept.card.as_ref().is_some_and(|c| c.natural_stage() == Stage::Elder) {
                (kept.elder_since, changed) = (Some(now), true);
            }
        }
        // The owner's testing switch, newest first, once.
        let switch = owners.iter().rev().find_map(|g| Some((&g.id, g.edit.as_ref()?.night?)));
        if let (Some((gift, on)), Some(kept)) = (switch, state.kept.get_mut(id)) {
            if kept.night_gift.as_ref() != Some(gift) {
                kept.night = kept.night.filter(|_| on).or(on.then_some(now));
                kept.night_gift = Some(gift.clone());
                changed = true;
            }
        }
        // The owner's gifts it hasn't put in its igloo yet. (An app from before
        // the editor would call an edit arrived and drop it.)
        let mut gifts: Vec<Gift> = owners.iter().filter(|g| post.edits || g.edit.is_none()).cloned().filter_map(Gift::cleaned).collect();
        if let Some(kept) = state.kept.get_mut(id) {
            changed |= hand_out(kept, &mut gifts, pc, has_card, now);
        }
        // Which PC has a gift is written down before it is told.
        if changed {
            self.save(&state).map_err(|_| Refused::Full)?;
        }
        // Visits: what it has, what may wander over, and what waits for it.
        // Only for a PC with a card that lets buddies visit. A book that
        // can't be saved must not cost the lineup: it is tried again later.
        let before = state.visits.clone();
        state.visits.tidy(now);
        // The sender hears that their buddy is back, unless that would give
        // away a host who appears offline.
        let arrived = state.visits.got(id, &visits_got);
        if may_tell && !state.stays_home(id, now) {
            for visit in &arrived {
                state.visits.came_home(id, visit, now);
            }
        }
        state.visits.got_backs(id, &backs_got);
        if let Some(kept) = state.kept.get_mut(id).filter(|k| k.elder_since.is_some()) {
            let mut new = false;
            for visit in &arrived {
                new |= kept.guests.insert(visit.from.clone());
            }
            if new {
                drop(self.save(&state));
            }
        }
        let hosting = visitors == Some(true) && state.kept.get(id).is_some_and(|k| k.card.is_some() && k.visitors == Some(true)) && people.is_friend(id);
        if hosting {
            state.wander(id, people, now, self.dice);
        }
        if state.visits != before && state.visits.save(&self.dir).is_err() {
            state.visits = before;
        }
        // Kept in memory if it can't be written now: the next save has it.
        if state.gather(people, now) {
            drop(self.save(&state));
        }
        // A new day, and the old one's crown.
        let before = state.hands.clone();
        state.hands.tidy((self.clock)(now), |k| people.is_friend(k), self.dice);
        if state.hands != before && state.hands.save(&self.dir).is_err() {
            state.hands = before;
        }
        let crowned: BTreeSet<String> = state.hands.crowned().iter().filter(|k| people.is_friend(k)).cloned().collect();
        let visiting: Vec<_> = if hosting {
            let friends: BTreeSet<&String> = shown(&state, people).map(|(id, _)| id).collect();
            // One with a treat waits for a PC that can take it.
            state.visits.waiting(id).iter().filter(|w| friends.contains(&w.from) && (post.replies || w.treat.is_none())).filter_map(|w| w.for_app(people.public_key(&w.from))).collect()
        } else {
            Vec::new()
        };
        let backs: Vec<_> = if post.replies && state.kept.get(id).is_some_and(|k| k.card.is_some()) && people.is_friend(id) {
            let friends: BTreeSet<&String> = shown(&state, people).map(|(id, _)| id).collect();
            state.visits.backs(id).iter().filter(|b| friends.contains(&b.host)).map(|b| b.for_app(people.public_key(&b.host))).collect()
        } else {
            Vec::new()
        };
        let seated = self.at_table.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (holdem, tusk) = self.at_holdem.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let book = self.talk.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Everyone in the lineup, by the site's key and the public one.
        let publics: BTreeMap<String, String> = shown(&state, people).map(|(id, _)| (id.clone(), people.public_key(id))).collect();
        let quiet: BTreeSet<String> = publics.keys().filter(|k| state.kept.get(*k).is_some_and(|k| k.quiet_games)).cloned().collect();
        let friends: Vec<Friend> = shown(&state, people)
            .map(|(id, card)| {
                let (here, status) = state.sees(id, now);
                let kept = state.kept.get(id);
                let pc = kept.and_then(|k| k.pc.clone());
                // News would give away someone who appears offline.
                let news = kept.and_then(|k| k.news.clone()).filter(|_| !state.hides(id, now)).and_then(|n| n.cleaned(now));
                let mut card = Card { night: kept.and_then(|k| k.night), ..card.clone() };
                // Its skin, only an open one; what the owner put on beats it.
                let skin = kept.map_or(0, |k| k.skin.min(skins::open(k.elder_since, now, k.skin_bought, k.guests.len() as u32)));
                if skin > 0 && card.stage() == Stage::Elder && card.worn.is_none_or(|w| w.look == 0) {
                    card.worn = Some(Worn { look: skin, ..card.worn.unwrap_or_default() });
                }
                let spot = kept.map(|k| clean_spot(k.spot.clone())).unwrap_or_default();
                let song = state.hears(id, now);
                let jam = state.hosts(id, now);
                let treats = kept.is_some_and(|k| k.replies && k.visitors != Some(false));
                let holds = book.holds(id, tusk.as_ref() == Some(id), self.night_crown.lock().unwrap_or_else(|e| e.into_inner()).contains(id), publics.keys());
                // A room, else Hold'em's table, else Igloo 21's.
                let at = book.room_of(id)
                    .or_else(|| holdem.contains(id).then(|| game_id(NightGame::Holdem)))
                    .or_else(|| seated.contains(id).then(|| game_id(NightGame::Igloo21)))
                    .filter(|_| !state.hides(id, now));
                Friend { key: people.public_key(id), owner: people.name(id), card, here, treats, status, pc, news, song, jam, spot, crown: crowned.contains(id), at_table: seated.contains(id) && !state.hides(id, now), at_holdem: holdem.contains(id) && !state.hides(id, now), tusk: tusk.as_ref() == Some(id), night_crown: self.night_crown.lock().unwrap_or_else(|e| e.into_inner()).contains(id), standing: kept.and_then(|k| k.standing), holds, at }
            })
            .collect();
        let taken = taken_by_others(&state, people, id);
        let elder_since = state.kept.get(id).and_then(|k| k.elder_since);
        let guests = state.kept.get(id).map_or(0, |k| k.guests.len());
        drop(state);
        let mut answer = serde_json::json!({ "friends": friends });
        if let Some(since) = elder_since {
            answer["elder_since"] = since.into();
            answer["skin_guests"] = guests.into();
        }
        if crowned.contains(id) {
            answer["crown"] = true.into();
        }
        if tusk.as_deref() == Some(id) {
            answer["tusk"] = true.into();
        }
        if self.night_crown.lock().unwrap_or_else(|e| e.into_inner()).contains(id) {
            answer["night_crown"] = true.into();
        }
        let moments = book.lines(now, |k| publics.get(k).filter(|_| !quiet.contains(k)).cloned());
        if !moments.is_empty() {
            answer["moments"] = serde_json::to_value(moments).map_err(|_| Refused::Bad)?;
        }
        let away = book.away(id, now, |k| publics.get(k).cloned());
        if !away.is_empty() {
            answer["away"] = serde_json::to_value(away).map_err(|_| Refused::Bad)?;
        }
        if wipe.number > 0 {
            answer["wipe"] = serde_json::to_value(wipe).map_err(|_| Refused::Bad)?;
        }
        if !taken.is_empty() {
            answer["taken"] = serde_json::json!(taken.iter().map(|s| s.word()).collect::<Vec<_>>());
        }
        if let Some(mut me) = people.accounts.me(id, keep) {
            crate::mc_friends::fill(self.dir.parent().unwrap_or(&self.dir), &people.accounts, id, &mut me);
            answer["me"] = serde_json::to_value(me).map_err(|_| Refused::Bad)?;
        }
        if !gifts.is_empty() {
            answer["gifts"] = serde_json::to_value(gifts).map_err(|_| Refused::Bad)?;
        }
        if !visiting.is_empty() {
            answer["visits"] = serde_json::to_value(visiting).map_err(|_| Refused::Bad)?;
        }
        if !backs.is_empty() {
            answer["backs"] = serde_json::to_value(backs).map_err(|_| Refused::Bad)?;
        }
        Ok(answer.to_string())
    }

    /// A `/buddies` post from a PC of `account` that isn't signed in: it can
    /// only take away what that PC shares, so that signing out doesn't leave
    /// anything behind for good. Whatever it would add is ignored, and there
    /// is nothing to answer.
    pub fn clear(&self, account: &str, pc: &str, usage: bool, body: &[u8]) -> Result<(), Refused> {
        let post: CardPost = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
        let mut state = self.locked();
        if state.unread {
            return Err(Refused::Full);
        }
        if let Some(pcs) = state.seen.get_mut(account) {
            pcs.remove(pc);
        }
        let Some(kept) = state.kept.get_mut(account) else { return Ok(()) };
        let mut changed = post.visitors == Some(false) && note_visitors(kept, pc, post.visitors);
        if kept.shared_by.is_empty() || kept.shared_by == pc {
            let card = usage && post.card.is_some();
            if !card {
                changed |= kept.card.take().is_some() | kept.purse.take().is_some() | kept.standing.take().is_some();
                changed |= !std::mem::take(&mut kept.spot).is_empty();
            }
            if !card || post.pc.is_none() {
                changed |= kept.pc.take().is_some();
            }
            if !card || post.news.is_none() {
                changed |= kept.news.take().is_some();
            }
        }
        if changed {
            self.save(&state).map_err(|_| Refused::Full)?;
        }
        Ok(())
    }

    /// `POST /visit`: `id` (a friend, as for `post`) sends their buddy to
    /// the friend named in the body, perhaps with a treat, or waves at a
    /// visitor of their own. Answers `{"visit": "ok" | "already" | "no" |
    /// "no_treat" | "enough", "treat": bool}`. Every key that isn't another
    /// shown friend's gets the same "no", so nothing can be found out by
    /// asking.
    pub fn visit(&self, id: &str, body: &[u8], people: &People, now: u64) -> Result<String, Refused> {
        let ask: Ask = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
        let mut state = self.locked();
        if state.unread {
            return Err(Refused::Full);
        }
        state.visits.tidy(now);
        let word = 'word: {
            // The sender has a card to show and isn't hiding.
            if !shown(&state, people).any(|(k, _)| k == id) || state.stays_home(id, now) || ask.to.len() > MAX_KEY {
                break 'word Word::No;
            }
            if !ask.wave.is_empty() {
                // Only at a visitor who is still a friend.
                let still = state.visits.waveable(id, &ask.wave).is_some_and(|from| shown(&state, people).any(|(k, _)| k == from));
                if !still {
                    break 'word Word::No;
                }
                let before = state.visits.clone();
                state.visits.wave(id, &ask.wave, now);
                if state.visits.save(&self.dir).is_err() {
                    state.visits = before;
                    return Err(Refused::Full);
                }
                break 'word Word::Ok;
            }
            let host = shown(&state, people).map(|(k, _)| k).find(|k| k.as_str() != id && people.public_key(k) == ask.to).cloned();
            let Some(host) = host else { break 'word Word::No };
            if state.kept.get(&host).is_some_and(|k| k.visitors == Some(false)) {
                break 'word Word::No;
            }
            if !state.visits.may_send(id, &host) {
                break 'word Word::Already;
            }
            if ask.treat.is_some() {
                if !state.kept.get(&host).is_some_and(|k| k.replies) {
                    break 'word Word::NoTreat;
                }
                if !state.visits.may_treat(id) {
                    break 'word Word::Enough;
                }
                // No room without dropping a treat somebody paid for.
                if state.visits.waiting(&host).iter().filter(|w| w.treat.is_some()).count() >= visits::WAITING_PER_HOST {
                    break 'word Word::No;
                }
            }
            let before = state.visits.clone();
            state.visits.add(id, &host, Kind::Sent, ask.treat, (self.dice)(), now);
            if state.visits.save(&self.dir).is_err() {
                state.visits = before;
                return Err(Refused::Full);
            }
            if state.gather(people, now) {
                drop(self.save(&state));
            }
            Word::Ok
        };
        let treat = word == Word::Ok && ask.wave.is_empty() && ask.treat.is_some();
        serde_json::to_string(&Reply { visit: word, treat }).map_err(|_| Refused::Bad)
    }

    /// `POST /hands`: how `id`'s run of the hands of the day stands, after
    /// the play the body asks for, if it may be made (`banada_core::hands`).
    pub fn hands(&self, id: &str, body: &[u8], people: &People, now: u64) -> Result<String, Refused> {
        let ask: daily::Ask = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
        let local = (self.clock)(now);
        let mut state = self.locked();
        // Everyone who may be named: the lineup's friends.
        let friends: BTreeMap<String, String> = shown(&state, people).map(|(k, _)| (k.clone(), people.public_key(k))).collect();
        let answer = if friends.contains_key(id) {
            let before = state.hands.clone();
            state.hands.tidy(local, |k| people.is_friend(k), self.dice);
            let day = state.hands.ask(id, &ask);
            // The day may close with this very play.
            state.hands.tidy(local, |k| people.is_friend(k), self.dice);
            if state.hands != before && state.hands.save(&self.dir).is_err() {
                state.hands = before;
                return Err(Refused::Full);
            }
            state.hands.answer(id, day, local, &friends)
        } else {
            Answer { word: daily::Word::NoCard, ..Answer::default() }
        };
        serde_json::to_string(&answer).map_err(|_| Refused::Bad)
    }

    /// Who the friends' table says is sitting at it (`Friend::at_table`).
    pub fn set_at_table(&self, keys: BTreeSet<String>) {
        *self.at_table.lock().unwrap_or_else(|e| e.into_inner()) = keys;
    }

    /// Everyone who may sit at the friends' table: the lineup's friends.
    pub fn table_friends(&self, people: &People) -> crate::table::Friends {
        let state = self.locked();
        shown(&state, people).map(|(k, _)| (k.clone(), people.public_key(k))).collect()
    }

    /// Who wears Game Night's crown, for the lineup (`Friend::night_crown`).
    pub fn set_night_crown(&self, keys: BTreeSet<String>) {
        *self.night_crown.lock().unwrap_or_else(|e| e.into_inner()) = keys;
    }

    /// Game Night's book, for trophies, table talk and away news.
    pub fn set_talk(&self, book: talk::Snapshot) {
        *self.talk.lock().unwrap_or_else(|e| e.into_inner()) = book;
    }

    /// Has `id` chosen "Appear Offline" on a PC that is here?
    pub fn appears_offline(&self, id: &str, now: u64) -> bool {
        self.locked().hides(id, now)
    }

    /// Who Hold'em's table says is sitting at it, and holds the Lucky Tusk
    /// (`Friend::at_holdem`, `Friend::tusk`).
    pub fn set_holdem(&self, sitting: BTreeSet<String>, tusk: Option<String>) {
        *self.at_holdem.lock().unwrap_or_else(|e| e.into_inner()) = (sitting, tusk);
    }

    /// Everyone who may sit at Hold'em's table, with how their buddy plays.
    pub fn holdem_friends(&self, people: &People) -> crate::holdem::Friends {
        let state = self.locked();
        let pal = |id: &str, card: &Card| crate::holdem::Pal { key: people.public_key(id), temper: card.buddy.temper, skill: card.stage() as u8 };
        shown(&state, people).map(|(id, card)| (id.clone(), pal(id, card))).collect()
    }

    /// Each friend's buddy's name and their own, by the site's key.
    pub fn night_names(&self, people: &People) -> BTreeMap<String, (String, String)> {
        let state = self.locked();
        shown(&state, people).map(|(id, card)| (id.clone(), (card.name.clone(), people.name(id)))).collect()
    }

    /// A number for the visits and visit news waiting for `id`, like
    /// `waiting_gifts`. Also changes when `id` becomes Starborn, so an open
    /// app asks at once.
    pub fn waiting_visits(&self, id: &str) -> u64 {
        let state = self.locked();
        let night = state.kept.get(id).and_then(|k| k.night).map(|t| format!("n{t}"));
        let waiting = state.visits.waiting(id).iter().map(|w| w.id.as_str());
        let backs = state.visits.backs(id).iter().map(|b| b.id.as_str());
        fingerprint(waiting.chain(backs).chain(night.as_deref()))
    }

    /// A number for the owner's gifts that `id`'s app hasn't got yet: it
    /// changes when one is sent or taken back (for the doorbell). 0: none.
    pub fn waiting_gifts(&self, id: &str) -> u64 {
        let done = {
            let state = self.locked();
            state.kept.get(id).map(|k| k.got.clone()).unwrap_or_default()
        };
        let gifts = live_gifts(&self.dir, id);
        fingerprint(gifts.iter().filter(|g| !done.contains(&g.id)).map(|g| g.id.as_str()))
    }

    /// What an account's buddy is so far.
    pub fn keep_of(&self, account: &str) -> Option<Keep> {
        let state = self.locked();
        let wipe = last_wipe(&self.dir).number;
        // One from before the newest reset is already gone (`read_kept`), but
        // this server may have read it before the reset.
        state.kept.get(account).filter(|k| k.wipe >= wipe)?.keep.clone().map(|keep| Keep { wipe, ..keep })
    }

    /// Someone signed in on a PC that may have had a buddy of its own: it
    /// moves into the account. True if that one is the older of two: then it
    /// is the one that stays (`accounts::use_buddy_of`), with its name.
    pub fn move_in(&self, install_id: &str, account: &str, now: u64) -> std::io::Result<bool> {
        let mut state = self.locked();
        if state.unread {
            return Err(io::Error::other("the buddies can't be read"));
        }
        let Some(mut pc) = state.kept.remove(install_id) else {
            // A wipe can leave the visits without a buddy: they move too.
            if state.visits.rename(install_id, account) {
                drop(state.visits.save(&self.dir));
            }
            if state.hands.rename(install_id, account) {
                drop(state.hands.save(&self.dir));
            }
            return Ok(false);
        };
        state.seen.remove(install_id);
        let mut from_pc = pc.card.as_ref().map(Keep::of_card);
        let older = match state.kept.get_mut(account) {
            None => {
                pc.keep = from_pc;
                state.kept.insert(account.to_owned(), pc);
                false
            }
            Some(have) => {
                let older = pc.hatched < have.hatched && from_pc.is_some();
                if let (true, Some(k)) = (older, &mut from_pc) {
                    k.styled = now;
                }
                have.hatched = have.hatched.min(pc.hatched);
                // Discord hears nothing twice.
                have.told |= pc.told;
                have.replies |= pc.replies;
                have.quiet_games |= pc.quiet_games;
                have.off_pcs.extend(std::mem::take(&mut pc.off_pcs));
                if !have.off_pcs.is_empty() {
                    have.visitors = Some(false);
                }
                have.told_growth = have.told_growth.max(pc.told_growth);
            have.told_stage = Some(have.told().max(pc.told()));
                have.night = have.night.or(pc.night);
                have.elder_since = have.elder_since.into_iter().chain(pc.elder_since).min();
                have.skin_bought |= pc.skin_bought;
                have.guests.append(&mut pc.guests);
                have.handed.append(&mut pc.handed);
                if have.spot.is_empty() {
                    (have.spot, have.spot_by) = (std::mem::take(&mut pc.spot), pc.spot_by.clone());
                }
                for feat in pc.told_feats {
                    if !have.told_feats.contains(&feat) {
                        have.told_feats.push(feat);
                    }
                }
                if let Some(k) = from_pc {
                    let keep = have.keep.get_or_insert_with(Keep::default);
                    keep.merge(&k);
                    if older {
                        // The buddy that stays keeps its own aura too.
                        let theirs = pc.card.map(|c| c.buddy);
                        let own = theirs.map(|b| Buddy { aura: None, ..b }).filter(|b| *b != Buddy::of(install_id));
                        let aura = theirs.and_then(|b| b.aura).or(keep.met.map(|m| m.aura));
                        keep.met = aura.map(|aura| Outcome { own, aura });
                    }
                }
                older
            }
        };
        self.save(&state)?;
        // The buddy has moved by now, so a visits file that can't be saved must
        // not fail the sign-in: it goes out with the next save.
        if state.visits.rename(install_id, account) {
            drop(state.visits.save(&self.dir));
        }
        if state.hands.rename(install_id, account) {
            drop(state.hands.save(&self.dir));
        }
        Ok(older)
    }

    /// Is there anything about `id`'s buddy Discord hasn't heard? (A quick
    /// look, before the bot's settings are read.)
    pub fn maybe_news(&self, id: &str) -> bool {
        let state = self.locked();
        state.kept.get(id).is_some_and(|k| k.card.is_some() && (!k.told || k.grew().is_some()))
    }

    /// What Discord should hear about `id`'s buddy now: first that it
    /// hatched (while that is news), then what it achieved. Counts as a try,
    /// so the bot isn't asked again right away.
    pub fn news(&self, id: &str, people: &People, now: u64) -> Option<News> {
        let mut state = self.locked();
        let kept = state.kept.get(id)?;
        let card = kept.card.clone()?;
        let tried = state.tried.get(id).is_some_and(|at| now.saturating_sub(*at) < RETRY_AFTER);
        if tried {
            return None;
        }
        let what = if !kept.told && now.saturating_sub(kept.hatched) <= NEWS_FOR {
            What::Hatched { count: shown(&state, people).count() }
        } else {
            kept.grew()?
        };
        state.tried.insert(id.to_owned(), now);
        Some(News { id: id.to_owned(), owner: people.name(id), card, what })
    }

    /// Whose buddy is whose, for the bot's buddy replies: signed-in friends
    /// with a card in the lineup (`key` is their Discord id), in id order.
    pub fn faces(&self, people: &People) -> Vec<Face> {
        let state = self.locked();
        shown(&state, people)
            .filter(|(id, _)| people.accounts.accounts.contains_key(*id))
            .map(|(id, card)| Face::of(id, card))
            .collect()
    }

    /// Discord heard this.
    pub fn told(&self, news: &News) {
        let mut state = self.locked();
        state.tried.remove(&news.id);
        if let Some(kept) = state.kept.get_mut(&news.id) {
            match &news.what {
                What::Hatched { .. } => kept.told = true,
                What::Grew { .. } => {
                    kept.told_growth = kept.told_growth.max(growth(news.card.days, news.card.extra));
                    kept.told_stage = kept.told_stage.max(Some(news.card.natural_stage()));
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

    /// The friends with a card in the lineup, by their key here.
    pub fn shown_keys(&self, people: &People) -> BTreeSet<String> {
        shown(&self.locked(), people).map(|(id, _)| id.clone()).collect()
    }

    /// Who of those has written something since `since` (their app writes at
    /// least on each new day it is opened).
    pub fn active_keys(&self, people: &People, since: u64) -> Vec<(String, u64)> {
        let state = self.locked();
        shown(&state, people).filter_map(|(id, _)| state.kept.get(id).filter(|k| k.last >= since).map(|k| (id.clone(), k.last))).collect()
    }

    /// Who of those is here right now (and not appearing offline).
    pub fn here_keys(&self, people: &People, now: u64) -> Vec<String> {
        let state = self.locked();
        shown(&state, people).map(|(id, _)| id).filter(|id| state.sees(id, now).0).cloned().collect()
    }

    /// Nothing of `id`'s goes out to friends: no card shown, or appearing
    /// offline (also just before leaving), as for visits.
    pub fn is_out_of_sight(&self, id: &str, people: &People, now: u64) -> bool {
        let state = self.locked();
        !shown(&state, people).any(|(k, _)| k == id) || state.stays_home(id, now)
    }

    /// What is kept, after any wipe since it was last looked at.
    fn locked(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.unread {
            state.load(&self.dir);
        }
        let number = last_wipe(&self.dir).number;
        if state.kept.values().any(|k| k.wipe < number) {
            state.kept.retain(|_, k| k.wipe >= number);
            state.seen.clear();
            state.tried.clear();
            // Should this fail, the next change writes it.
            let _ = self.save(&state);
        }
        state
    }

    fn save(&self, state: &State) -> io::Result<()> {
        if state.unread {
            return Err(io::Error::other("the buddies can't be read"));
        }
        dues::save(&self.dir, KEPT_FILE, &state.kept)
    }
}

/// Everyone's buddy as their app last sent it, by install id, for the
/// owner's Usage page.
pub fn kept(dir: &Path) -> BTreeMap<String, Buddy> {
    let kept = read_kept(dir);
    kept.into_iter().filter_map(|(id, k)| Some((id, k.card?.buddy))).collect()
}

/// Each friend's buddy and the age friends see it as, by `Kept`'s key.
pub(crate) type Looks = BTreeMap<String, (Card, Stage)>;

/// The buddies the friends' lineup shows, as their apps last sent them.
/// `None`: nothing has been kept yet. A file that is there but can't be read is an error, so whoever
/// copies it on never takes trouble for an empty igloo.
pub(crate) fn looks(dir: &Path) -> Result<Option<Looks>, String> {
    let bytes = match fs::read(file(dir)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Can't read the buddies: {e}")),
    };
    let kept: BTreeMap<String, Kept> = serde_json::from_slice(&bytes).map_err(|e| format!("The buddies file is damaged: {e}"))?;
    // An unreadable wipe must not bring the wiped buddies back.
    let number = match fs::read(wipe_file(dir)) {
        Ok(bytes) => serde_json::from_slice::<Wipe>(&bytes).map_err(|e| format!("The buddy wipe file is damaged: {e}"))?.number,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => return Err(format!("Can't read the buddy wipe: {e}")),
    };
    let looks = kept.into_iter().filter(|(_, k)| k.wipe >= number).filter_map(|(key, k)| {
        let card = k.card?;
        let stage = if k.night.is_some() { Stage::Elder } else { card.stage() };
        Some((key, (card, stage)))
    });
    Ok(Some(looks.collect()))
}

/// One friend's buddy on the owner's Buddies page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Discord id, or the install id of a PC nobody signed in on.
    pub key: String,
    /// `None`: the friend turned usage off.
    pub card: Option<Card>,
    pub purse: Option<Purse>,
    /// Only if they share it.
    pub pc: Option<PcCard>,
    pub hatched: u64,
    /// The hats it has, as far as the site knows (an account's, else the one
    /// on its card).
    pub hats: Vec<String>,
    /// The reroll, once used.
    pub reroll: Option<Reroll>,
    /// When the app last wrote something new (0: before this was kept).
    pub last: u64,
    /// The owner's gifts, oldest first, and whether each arrived.
    pub gifts: Vec<(Gift, bool)>,
    /// Buddy visits their igloo was sent so far.
    pub visits: u32,
    /// What is out at their spot in the village (words).
    pub spot: Vec<String>,
    /// Level and prestige as their app last said (`None`: an older one).
    pub standing: Option<Standing>,
}

/// Which of these rows is the owner's own: the account one of his PCs
/// (`owner.json`) is signed in to, the one used last if there are several, or
/// else a PC of his that nobody signed in on. `None`: none is known to be.
pub fn own_row<'a>(keys: impl IntoIterator<Item = &'a str>, pcs: &BTreeSet<String>, accounts: &crate::accounts::Accounts) -> Option<&'a str> {
    let keys: Vec<&str> = keys.into_iter().collect();
    let account = accounts
        .sessions
        .values()
        .filter(|s| pcs.contains(&s.device) && keys.contains(&s.account.as_str()))
        .max_by_key(|s| s.used)
        .map(|s| s.account.as_str());
    keys.iter().copied().find(|k| account == Some(*k)).or_else(|| keys.iter().copied().find(|k| pcs.contains(*k)))
}

/// Every buddy the site knows, for the owner's Buddies page. Reads the files,
/// so it shows what a separately running server wrote.
pub fn rows(dir: &Path) -> Vec<Row> {
    let kept = read_kept(dir);
    let mut gifts = read_gifts(dir).unwrap_or_default();
    let wipe = last_wipe(dir);
    let received = visits::received(dir);
    kept.into_iter()
        .map(|(key, k)| {
            let gifts = gifts.remove(&key).unwrap_or_default().into_iter().filter(|g| wipe.number == 0 || !ended_by_wipe(g, wipe) || k.got.contains(&g.id)).map(|g| {
                let got = k.got.contains(&g.id);
                (g, got)
            });
            let visits = received.get(&key).copied().unwrap_or(0);
            let gifts = gifts.collect();
            let hats = match &k.keep {
                Some(keep) => keep.hats.clone(),
                None => k.card.iter().filter_map(|c| c.hat.clone()).collect(),
            };
            let reroll = k.keep.as_ref().and_then(|keep| keep.reroll);
            let card = k.card.map(|c| Card { night: k.night, ..c });
            let spot = clean_spot(k.spot);
            Row { card, purse: k.purse, pc: k.pc, hatched: k.hatched, last: k.last, gifts, hats, reroll, visits, spot, standing: k.standing, key }
        })
        .collect()
}

/// Send `key`'s igloo a gift (or take something). Their app puts it in the
/// next time it is open and writes to the site. Returns the gift's id.
pub fn send_gift(dir: &Path, key: &str, mut gift: Gift, now: u64) -> std::io::Result<String> {
    let mut all = read_gifts(dir)?;
    let list = all.entry(key.to_owned()).or_default();
    gift.made = now;
    gift.id = format!("g{now}-{}", list.len() + 1);
    while list.iter().any(|g| g.id == gift.id) {
        gift.id.push('x');
    }
    let gift = gift.cleaned().filter(|g| !g.is_empty()).ok_or_else(|| std::io::Error::other("there is nothing in that gift"))?;
    let id = gift.id.clone();
    list.push(gift);
    // Keep the list short: the oldest delivered ones go first.
    let got = got_of(dir, key)?;
    while list.len() > GIFTS_KEPT {
        // The newest stage and show set by hand stay: the site reads them here.
        let stage = list.iter().rposition(|g| g.edit.as_ref().is_some_and(|e| e.set_stage));
        let worn = list.iter().rposition(|g| g.edit.as_ref().is_some_and(|e| e.worn.is_some()));
        let at = (0..list.len()).find(|i| ![stage, worn].contains(&Some(*i)) && got.contains(&list[*i].id)).unwrap_or(0);
        list.remove(at);
    }
    write_gifts(dir, &all)?;
    Ok(id)
}

/// Take back a gift that hasn't arrived yet. False if it already has (or is
/// gone): send the opposite instead.
pub fn cancel_gift(dir: &Path, key: &str, id: &str) -> std::io::Result<bool> {
    if got_of(dir, key)?.iter().any(|g| g == id) {
        return Ok(false);
    }
    let mut all = read_gifts(dir)?;
    let Some(list) = all.get_mut(key) else { return Ok(false) };
    let before = list.len();
    list.retain(|g| g.id != id);
    if list.len() == before {
        return Ok(false);
    }
    if list.is_empty() {
        all.remove(key);
    }
    write_gifts(dir, &all)?;
    Ok(true)
}

/// Not `read_kept`: what can't be read is not "nothing has arrived".
fn got_of(dir: &Path, key: &str) -> io::Result<Vec<String>> {
    let Some(bytes) = dues::read(dir, KEPT_FILE)? else { return Ok(Vec::new()) };
    let mut kept: BTreeMap<String, Kept> = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    let number = last_wipe(dir).number;
    Ok(kept.remove(key).filter(|k| k.wipe >= number).map(|k| k.got).unwrap_or_default())
}

fn write_gifts(dir: &Path, all: &BTreeMap<String, Vec<Gift>>) -> std::io::Result<()> {
    dues::save(dir, GIFTS_FILE, all)
}

/// The cards friends may see: those of approved friends.
/// The species other signed-in friends have claimed, so a new hatch rolls
/// among the rest. Only accounts claim (a PC nobody signed in on doesn't),
/// and the owner's hand-picks count, because they are on the card.
fn taken_by_others(state: &State, people: &People, except: &str) -> Vec<Species> {
    let mut taken: Vec<Species> = state
        .kept
        .iter()
        .filter(|(id, _)| id.as_str() != except && people.accounts.accounts.contains_key(id.as_str()))
        .flat_map(|(_, k)| k.holds())
        .collect();
    taken.sort_by_key(|s| Species::ALL.iter().position(|a| a == s));
    taken.dedup();
    taken
}

impl Lineup {
    /// Three shapes for `key` out of the animals its app can draw (`hatch`).
    /// The same three while they are held, and nobody else is offered them
    /// meanwhile. What the owner picked for a friend of the series (`picks`)
    /// comes first, whoever else holds it.
    pub fn offer(&self, key: &str, can: &[Species], of_the_ice: bool, people: &People, now: u64) -> Vec<Species> {
        let mut state = self.locked();
        state.offers.retain(|_, (_, until)| *until > now);
        let mut held = taken_by_others(&state, people, key);
        held.extend(state.offers.iter().filter(|(k, _)| k.as_str() != key).flat_map(|(_, (s, _))| s.iter().copied()));
        let before = state.offers.get(key).map(|(shapes, _)| shapes.clone()).unwrap_or_default();
        // Asked again: what was offered stays, unless it is no longer theirs to have.
        let ice = of_the_ice && can.iter().any(|s| Species::ICE.contains(s));
        let still = !before.is_empty() && before.iter().all(|s| can.contains(s) && Species::ICE.contains(s) == ice);
        // Picks the app can draw; the places left over are filled as usual.
        let mut picked = if ice { picks::of(&self.dir, key) } else { Vec::new() };
        picked.retain(|s| can.contains(s));
        let shapes = if !picked.is_empty() {
            let rest: Vec<Species> = can.iter().copied().filter(|s| !picked.contains(s)).collect();
            picked.extend(hatch::pick(&rest, of_the_ice, &held));
            picked.truncate(hatch::SHAPES);
            picked
        } else if still {
            before
        } else {
            hatch::pick(can, of_the_ice, &held)
        };
        state.offers.insert(key.to_owned(), (shapes.clone(), now + hatch::HOLD_SECS));
        shapes
    }
}

/// How many species are claimed, and how many there are (for the owner's
/// Buddies page: once all are claimed, new friends get a repeat).
pub fn claimed(dir: &Path, accounts: &crate::accounts::Accounts) -> (usize, usize) {
    let kept = read_kept(dir);
    let mut taken: Vec<Species> =
        kept.iter().filter(|(id, _)| accounts.accounts.contains_key(id.as_str())).flat_map(|(_, k)| k.holds()).filter(|s| Species::BASIC.contains(s)).collect();
    taken.sort_by_key(|s| Species::ALL.iter().position(|a| a == s));
    taken.dedup();
    (taken.len(), Species::BASIC.len())
}

fn shown<'a>(state: &'a State, people: &'a People) -> impl Iterator<Item = (&'a String, &'a Card)> {
    state.kept.iter().filter(|(id, _)| people.is_friend(id)).filter_map(|(id, k)| Some((id, k.card.as_ref()?)))
}

fn no_skin(skin: &u8) -> bool {
    *skin == 0
}

#[cfg(test)]
mod tests {
    use banada_core::visit::{Treat, WEEK_SECS};
    fn holder() -> crate::accounts::Heard {
        let role = crate::accounts::ChosenRole { id: "900".into(), name: "the boys".into() };
        crate::accounts::Heard { member: true, role: Some(role), has_role: Some(true) }
    }

    use super::*;
    use banada_core::shells::Shells;
    use crate::{
        access::Access,
        accounts::{self, Profile},
        usage,
    };
    use banada_core::{
        buddy::{Edit, Made},
        account::{parse_me, public_key},
        aura::{Charm, Colours, Motion, Shape, PACE, SHADE, TILT},
        buddy::{parse_gifts, parse_lineup, parse_wipe, pick_key, Glow, Species, Temper},
        visit::Left,
        pc_card::{Verb, NEWS_SECONDS},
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
        let card = Card { name: name.into(), buddy: Buddy::of(name), days, hat: None, best, extra, feats, grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        serde_json::to_vec(&CardPost { card: Some(card), keep: None, ..CardPost::default() }).unwrap()
    }

    fn setup(name: &str) -> (PathBuf, People) {
        let dir = std::env::temp_dir().join(format!("banada-buddies-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut access = Access::default();
        access.set_approved(SAM, true).unwrap();
        access.set_approved(JO, true).unwrap();
        usage::set_label(&dir, SAM, "Sam").unwrap();
        access.save(&dir).unwrap();
        let people = People::load(&dir, access);
        (dir, people)
    }

    /// What the owner puts on their own buddy reaches friends once their app
    /// has it; nobody can claim one.
    #[test]
    fn what_is_worn_for_show_comes_only_from_an_edit() {
        use banada_core::buddy::{Edit, WornRank};
        let edit = |worn| Gift { id: format!("g{}", u8::from(worn != Worn::default())), edit: Some(Edit { worn: Some(worn), ..Edit::default() }), ..Gift::default() };
        let worn = Worn { alien: true, rank: Some(WornRank { level: 50, prestige: 10, master: 3, envelope: None }), ..Worn::default() };
        let gifts = [edit(worn), edit(Worn::default())];
        assert_eq!(set_worn(&gifts, &[]), None);
        assert_eq!(set_worn(&gifts, &["g1".into()]), Some(worn));
        assert_eq!(set_worn(&gifts, &["g1".into(), "g0".into()]), None, "taken off");
        let card = Card { name: "Pixel".into(), buddy: Buddy::of("x"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: Some(worn), pulse: vec![], deck: None, camo: None };
        assert_eq!(tidy(card, NOW).unwrap().worn, None);
    }

    #[test]
    fn everyone_sees_everyone_without_ids() {
        let (dir, mut people) = setup("lineup");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, SAM, true, &body("Pixel", 1980), &people, 1000).unwrap();
        let answer = lineup.post(JO, JO, true, &body("A very long name\u{7}", u32::MAX), &people, 1100).unwrap();
        assert!(!answer.contains(SAM) && !answer.contains(JO));
        let friends = parse_lineup(answer.as_bytes()).unwrap();
        assert_eq!((friends[0].owner.as_str(), friends[0].card.name.as_str(), friends[0].here), ("Sam", "Pixel", true));
        assert_eq!((friends[1].owner.as_str(), friends[1].card.name.as_str()), ("", "A very long na"));
        assert_eq!(friends[1].card.best, MAX_METRES);
        // Later Sam has closed it; a restarted server still knows the card.
        let lineup = Lineup::open(&dir);
        let friends = parse_lineup(lineup.post(JO, JO, true, &body("Moose", 5), &people, 2000).unwrap().as_bytes()).unwrap();
        assert_eq!(friends.iter().map(|f| f.here).collect::<Vec<_>>(), [false, true]);
        // No longer approved: gone from the lineup.
        people.access.set_approved(SAM, false).unwrap();
        let friends = parse_lineup(lineup.post(JO, JO, true, &body("Moose", 5), &people, 2001).unwrap().as_bytes()).unwrap();
        assert_eq!(friends.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_bot_hears_only_of_signed_in_friends_buddies() {
        let (dir, mut people) = setup("faces");
        let account = r#"{"discord_name":"S","approved":true,"devices":[],"buddy_seed":"s","created":1}"#;
        people.accounts.accounts.insert("1000001".into(), serde_json::from_str(account).unwrap());
        let lineup = Lineup::open(&dir);
        lineup.post("1000001", SAM, true, &body("Pixel", 0), &people, 1000).unwrap();
        // A PC nobody signed in on has no Discord id to answer.
        lineup.post(JO, JO, true, &body("Moose", 0), &people, 1000).unwrap();
        let faces = lineup.faces(&people);
        assert_eq!(faces, [Face::of("1000001", &lineup.news("1000001", &people, 1000).unwrap().card)]);
        let json = serde_json::to_value(&faces[0]).unwrap();
        assert_eq!((json["discordId"].as_str(), json["name"].as_str()), (Some("1000001"), Some("Pixel")));
        assert_eq!(json["legend"], Species::ICE.contains(&Buddy::of("Pixel").species));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_pcs_dont_flip_the_spot() {
        let (dir, people) = setup("spot");
        let lineup = Lineup::open(&dir);
        let post = |pc: &str, spot: &[&str], now| {
            let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            let spot = spot.iter().map(|s| (*s).to_owned()).collect();
            let body = serde_json::to_vec(&CardPost { card, spot, ..CardPost::default() }).unwrap();
            lineup.post(SAM, pc, true, &body, &people, now).unwrap();
            rows(&dir).into_iter().find(|r| r.key == SAM).unwrap().spot
        };
        assert_eq!(post("desk", &["flag", "moon", "jetpack"], 1000), ["flag"], "only what can be");
        // The other one, minute after minute, changes nothing.
        assert_eq!(post("laptop", &["chair"], 1010), ["flag"]);
        assert_eq!(post("laptop", &[], 1020), ["flag"]);
        assert_eq!(post("desk", &["spruce", "fort"], 1060), ["spruce", "fort"]);
        // The one that said it may take it all away, and then the other PC's
        // spot shows, though the desk was just here.
        assert!(post("desk", &[], 1070).is_empty());
        assert_eq!(post("laptop", &["chair"], 1080), ["chair"]);
        // Now the laptop has the say, until it goes quiet.
        assert_eq!(post("desk", &["fort"], 1090), ["chair"]);
        assert_eq!(post("desk", &["fort"], 1080 + HERE_FOR), ["fort"]);
        assert_eq!(post("laptop", &["chair"], 1080 + HERE_FOR + HERE_FOR), ["chair"]);
        let friends = parse_lineup(lineup.post(JO, JO, true, &body("Moose", 1), &people, 1300).unwrap().as_bytes()).unwrap();
        assert_eq!(friends.iter().find(|f| f.owner == "Sam").unwrap().spot, ["chair"]);
        // No card, no spot.
        let no_card = serde_json::to_vec(&CardPost::default()).unwrap();
        lineup.post(SAM, "laptop", true, &no_card, &people, 1400).unwrap();
        assert!(rows(&dir).iter().find(|r| r.key == SAM).unwrap().spot.is_empty());
        post("laptop", &["chair"], 1500);
        lineup.clear(SAM, "laptop", false, &no_card).unwrap();
        assert!(rows(&dir).iter().find(|r| r.key == SAM).unwrap().spot.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn appearing_offline_is_out_of_sight_for_the_village() {
        let (dir, people) = setup("village-sight");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, SAM, true, &body("Pixel", 1), &people, 1000).unwrap();
        lineup.post(JO, JO, true, &busy("Moose", None, true), &people, 1000).unwrap();
        assert!(!lineup.is_out_of_sight(SAM, &people, 1001));
        assert!(lineup.is_out_of_sight(JO, &people, 1001) && lineup.is_out_of_sight(JO, &people, 9000));
        assert!(lineup.is_out_of_sight("nobody", &people, 1001));
        assert_eq!(lineup.here_keys(&people, 1001), [SAM]);
        assert_eq!(lineup.shown_keys(&people).len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_animal_from_a_newer_banada_doesnt_cost_the_whole_file() {
        let (dir, people) = setup("newer");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, SAM, true, &body("Pixel", 1), &people, 1000).unwrap();
        lineup.post(JO, JO, true, &body("Moose", 1), &people, 1001).unwrap();
        // As a newer server left it.
        let mut kept: serde_json::Value = serde_json::from_slice(&fs::read(file(&dir)).unwrap()).unwrap();
        kept[SAM]["card"]["species"] = "unicorn".into();
        fs::write(file(&dir), kept.to_string()).unwrap();
        let lineup = Lineup::open(&dir);
        let answer = lineup.post(JO, JO, true, &body("Moose", 1), &people, 2000).unwrap();
        let names: Vec<String> = parse_lineup(answer.as_bytes()).unwrap().into_iter().map(|f| f.card.name).collect();
        assert_eq!(names, ["Moose"]);
        assert!(!dir.join("buddies.damaged.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_aura_is_passed_on_and_fits() {
        let (dir, people) = setup("aura");
        let lineup = Lineup::open(&dir);
        // The longest of everything.
        let aura = Aura {
            motion: Motion::Shimmer, pace: 255, colours: Colours::VioletCoral, shape: Shape::Blizzard,
            charm: Charm::Snowflakes, phase: 255, tilt: -128, strands: 255, shade: 255,
        };
        let buddy = Buddy { species: Species::Narwhal, glow: Glow::Violet, accent: Glow::Amber, temper: Temper::Gremlin, aura: Some(aura) };
        let card = Card {
            name: "\u{1F427}".repeat(NAME_CHARS), buddy, days: u32::MAX, hat: Some("goggles".into()), best: u32::MAX, extra: u32::MAX,
            feats: Feat::ALL.iter().map(|f| f.word().to_owned()).collect(),
            grown: None,
            night: None, worn: None,
            pulse: vec![NightBest { aurora: true, percent: 100, pearls: 3 }; banada_core::buddy::MAX_NIGHTS],
            deck: Some("_".repeat(16)),
            camo: None,
        };
        let body = serde_json::to_vec(&CardPost { card: Some(card), keep: None, ..CardPost::default() }).unwrap();
        assert!(body.len() <= MAX_BYTES, "{} bytes", body.len());
        let answer = lineup.post(SAM, SAM, true, &body, &people, NOW).unwrap();
        let got = parse_lineup(answer.as_bytes()).unwrap()[0].card.buddy;
        assert_eq!(got, Buddy { aura: Some(aura.tidy()), ..buddy });
        let a = got.aura.unwrap();
        assert!(a.pace <= PACE && a.tilt.abs() <= TILT && a.shade <= SHADE);
        assert_eq!(kept(&dir), BTreeMap::from([(SAM.to_owned(), got)]));
        assert!(kept(&dir.join("nowhere")).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_owners_gifts_arrive_once_and_the_purse_stays_private() {
        let (dir, people) = setup("gifts");
        let lineup = Lineup::open(&dir);
        let post = |purse: Option<Purse>, got: &[&str]| {
            let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            let got = got.iter().map(|g| (*g).to_owned()).collect();
            serde_json::to_vec(&CardPost { card, purse, got, ..CardPost::default() }).unwrap()
        };
        let purse = Purse { shells: 120u32.into(), sardines: 2, owned: vec!["bow_tie".into(), "Not A Word".into()], ..Purse::default() };
        let answer = lineup.post(SAM, SAM, true, &post(Some(purse.clone()), &[]), &people, NOW).unwrap();
        assert!(!answer.contains("shells") && !answer.contains("gifts"));
        let row = rows(&dir).into_iter().find(|r| r.key == SAM).unwrap();
        assert_eq!(row.purse, Some(Purse { owned: vec!["bow_tie".into()], ..purse.clone() }));
        // Jo never sees Sam's purse.
        let jo = lineup.post(JO, JO, true, &body("Moose", 1), &people, NOW).unwrap();
        assert!(!jo.contains("120") && !jo.contains("bow_tie"));

        // The owner sends 50 shells and takes a sardine; a gift of nothing is refused.
        assert!(send_gift(&dir, SAM, Gift::default(), NOW).is_err());
        let gift = Gift { shells: 50.into(), sardines: -1, give: vec!["sled".into()], ..Gift::default() };
        let id = send_gift(&dir, SAM, gift, NOW + 1).unwrap();
        let other = send_gift(&dir, SAM, Gift { jellies: 1, ..Gift::default() }, NOW + 2).unwrap();
        assert_ne!(id, other);
        assert!(cancel_gift(&dir, SAM, &other).unwrap());
        let answer = lineup.post(SAM, SAM, true, &post(Some(purse.clone()), &[]), &people, NOW + 60).unwrap();
        let gifts = banada_core::buddy::parse_gifts(answer.as_bytes());
        assert_eq!(gifts.len(), 1);
        assert_eq!((gifts[0].id.as_str(), gifts[0].shells, gifts[0].sardines), (id.as_str(), 50.into(), -1));
        assert!(parse_lineup(answer.as_bytes()).is_some(), "still a lineup");
        // Still there until the app says it got it; then never again.
        assert_eq!(banada_core::buddy::parse_gifts(lineup.post(SAM, SAM, true, &post(None, &[]), &people, NOW + 61).unwrap().as_bytes()).len(), 1);
        let answer = lineup.post(SAM, SAM, true, &post(None, &[&id]), &people, NOW + 120).unwrap();
        assert!(banada_core::buddy::parse_gifts(answer.as_bytes()).is_empty());
        let lineup = Lineup::open(&dir);
        assert!(banada_core::buddy::parse_gifts(lineup.post(SAM, SAM, true, &post(None, &[]), &people, NOW + 180).unwrap().as_bytes()).is_empty());
        // Delivered: it can't be cancelled, and the page says so.
        assert!(!cancel_gift(&dir, SAM, &id).unwrap());
        let row = rows(&dir).into_iter().find(|r| r.key == SAM).unwrap();
        assert_eq!(row.gifts.iter().map(|(g, got)| (g.id.clone(), *got)).collect::<Vec<_>>(), [(id, true)]);
        let _ = fs::remove_dir_all(&dir);
    }

    fn aside(dir: &Path, stem: &str) -> bool {
        fs::read_dir(dir).unwrap().filter_map(Result::ok).any(|f| f.file_name().to_string_lossy().starts_with(&format!("{stem}.damaged-")))
    }

    #[test]
    fn what_cant_be_read_is_not_written_over() {
        for name in [KEPT_FILE, "buddy-visits.json", "hands-of-the-day.json"] {
            let (dir, people) = setup(&format!("locked-{name}"));
            Lineup::open(&dir).post(SAM, SAM, true, &body("Pixel", 7), &people, 1000).unwrap();
            let had = fs::read(file(&dir)).unwrap();
            // A directory stands in for a file that is locked.
            let _ = fs::remove_file(dir.join(name));
            fs::create_dir(dir.join(name)).unwrap();
            let lineup = Lineup::open(&dir);
            assert!(!lineup.readable(), "{name}");
            assert!(lineup.post(JO, JO, true, &body("Moose", 5), &people, 1100).is_err(), "{name}");
            assert!(lineup.move_in(SAM, JO, 1100).is_err(), "{name}");
            fs::remove_dir(dir.join(name)).unwrap();
            if name == KEPT_FILE {
                fs::write(file(&dir), &had).unwrap();
            }
            // Let go of: read, and Sam is still there.
            let answer = lineup.post(JO, JO, true, &body("Moose", 5), &people, 1200).unwrap();
            assert!(answer.contains("Pixel"), "{name}");
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn damaged_buddies_are_set_aside() {
        let (dir, _) = setup("junk");
        fs::write(file(&dir), b"{nonsense").unwrap();
        assert!(Lineup::open(&dir).readable());
        assert!(aside(&dir, "buddies") && !file(&dir).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gifts_that_cant_be_read_are_not_written_over() {
        let (dir, _) = setup("gift-file");
        let gift = || Gift { shells: 5.into(), ..Gift::default() };
        fs::create_dir(dir.join(GIFTS_FILE)).unwrap();
        assert!(send_gift(&dir, SAM, gift(), NOW).is_err());
        assert!(cancel_gift(&dir, SAM, "g1").is_err());
        assert!(dir.join(GIFTS_FILE).is_dir());
        fs::remove_dir(dir.join(GIFTS_FILE)).unwrap();
        fs::write(dir.join(GIFTS_FILE), b"{nonsense").unwrap();
        send_gift(&dir, SAM, gift(), NOW).unwrap();
        assert!(aside(&dir, "buddy-gifts"));
        // Nor is a gift taken back while it isn't known whether it arrived.
        let id = send_gift(&dir, SAM, gift(), NOW + 1).unwrap();
        fs::create_dir(file(&dir)).unwrap();
        assert!(cancel_gift(&dir, SAM, &id).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_gift_goes_to_one_pc_of_an_account() {
        let (dir, people) = setup("one-pc");
        let lineup = Lineup::open(&dir);
        let post = |lineup: &Lineup, pc: &str, got: &[&str], now: u64| {
            let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            let got = got.iter().map(|g| (*g).to_owned()).collect();
            let post = serde_json::to_vec(&CardPost { card, got, ..CardPost::default() }).unwrap();
            let answer = lineup.post(SAM, pc, true, &post, &people, now).unwrap();
            parse_gifts(answer.as_bytes()).len()
        };
        post(&lineup, "desk", &[], NOW);
        let id = send_gift(&dir, SAM, Gift { shells: 500.into(), ..Gift::default() }, NOW).unwrap();
        assert_eq!((post(&lineup, "desk", &[], NOW + 60), post(&lineup, "laptop", &[], NOW + 61)), (1, 0));
        // Also after a restart of the site, and again to the same PC.
        let lineup = Lineup::open(&dir);
        assert_eq!((post(&lineup, "laptop", &[], NOW + 90), post(&lineup, "desk", &[], NOW + 120)), (0, 1));
        post(&lineup, "desk", &[&id], NOW + 180);
        assert_eq!((post(&lineup, "desk", &[], NOW + 240), post(&lineup, "laptop", &[], NOW + 241)), (0, 0));
        // One that never says so loses it in the end.
        send_gift(&dir, SAM, Gift { shells: 5.into(), ..Gift::default() }, NOW + 300).unwrap();
        let start = NOW + 360;
        assert_eq!(post(&lineup, "desk", &[], start), 1);
        assert_eq!(post(&lineup, "laptop", &[], start + HANDED_SECS - 1), 0);
        assert_eq!(post(&lineup, "laptop", &[], start + HANDED_SECS), 1);
        assert_eq!(post(&lineup, "desk", &[], start + HANDED_SECS + 1), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn standing_is_kept_cut_down_and_shown_to_friends() {
        let (dir, people) = setup("standing");
        let lineup = Lineup::open(&dir);
        let post = |standing: Option<Standing>| {
            let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            serde_json::to_vec(&CardPost { card, standing, ..CardPost::default() }).unwrap()
        };
        let jo_sees = |lineup: &Lineup| {
            let answer = lineup.post(JO, JO, true, &body("Moose", 1), &people, NOW).unwrap();
            parse_lineup(answer.as_bytes()).unwrap().into_iter().find(|f| f.owner == "Sam").unwrap().standing
        };
        let wild = Standing { level: 80, prestige: 30, master: 2, purse: Shells::MAX, things: 9, envelope: None, ..Standing::default() };
        lineup.post(SAM, SAM, true, &post(Some(wild)), &people, NOW).unwrap();
        let kept = Standing { level: 50, prestige: 10, master: 2, purse: Shells::PURSE, things: 9, envelope: None, ..Standing::default() };
        assert_eq!(jo_sees(&lineup), Some(kept));
        // Still there after the site starts again.
        assert_eq!(jo_sees(&Lineup::open(&dir)), Some(kept));
        // An app from before says nothing.
        lineup.post(SAM, SAM, true, &post(None), &people, NOW).unwrap();
        assert_eq!(jo_sees(&lineup), None);
        let _ = fs::remove_dir_all(&dir);
    }

    /// `body`, with what the PC is doing.
    fn busy(name: &str, status: Option<Doing>, appear_offline: bool) -> Vec<u8> {
        let CardPost { card, .. } = serde_json::from_slice(&body(name, 1)).unwrap();
        serde_json::to_vec(&CardPost { card, status, appear_offline, ..CardPost::default() }).unwrap()
    }

    /// What Jo sees of Sam at `now`.
    fn sam_for_jo(lineup: &Lineup, people: &People, now: u64) -> Option<(bool, Option<Doing>)> {
        let answer = lineup.post(JO, JO, true, &body("Moose", 1), people, now).unwrap();
        parse_lineup(answer.as_bytes()).unwrap().into_iter().find(|f| f.owner == "Sam").map(|f| (f.here, f.status))
    }

    #[test]
    fn a_status_is_passed_on_while_its_owner_is_here() {
        let (dir, people) = setup("status");
        let lineup = Lineup::open(&dir);
        for doing in Doing::ALL {
            lineup.post(SAM, SAM, true, &busy("Pixel", Some(doing), false), &people, NOW).unwrap();
            assert_eq!(sam_for_jo(&lineup, &people, NOW + 1), Some((true, Some(doing))));
        }
        // Gone quiet: no longer here, nor busy.
        assert_eq!(sam_for_jo(&lineup, &people, NOW + HERE_FOR), Some((false, None)));
        // Done, or an app from before statuses.
        lineup.post(SAM, SAM, true, &body("Pixel", 1), &people, NOW + 200).unwrap();
        assert_eq!(sam_for_jo(&lineup, &people, NOW + 201), Some((true, None)));
        assert!(!fs::read_to_string(file(&dir)).unwrap().contains("playing"), "never written down");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn appearing_offline_stays_in_the_lineup_but_is_never_here() {
        let (dir, people) = setup("offline");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, SAM, true, &busy("Pixel", Some(Doing::Playing), false), &people, NOW).unwrap();
        assert_eq!(sam_for_jo(&lineup, &people, NOW + 1), Some((true, Some(Doing::Playing))));
        // Even if an app sends a status along.
        let answer = lineup.post(SAM, SAM, true, &busy("Pixel", Some(Doing::Playing), true), &people, NOW + 2).unwrap();
        assert_eq!(sam_for_jo(&lineup, &people, NOW + 3), Some((false, None)));
        let jo = lineup.post(JO, JO, true, &body("Moose", 1), &people, NOW + 3).unwrap();
        assert!(!jo.contains("offline") && !jo.contains("playing"), "nothing gives it away: {jo}");
        // Sam still sees the others.
        assert!(parse_lineup(answer.as_bytes()).unwrap().iter().any(|f| f.card.name == "Moose" && f.here));
        // Switched off again: back at once.
        lineup.post(SAM, SAM, true, &body("Pixel", 1), &people, NOW + 4).unwrap();
        assert_eq!(sam_for_jo(&lineup, &people, NOW + 5), Some((true, None)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn polar_pulse_rides_from_both_pcs_count() {
        let (dir, people, lineup) = ann_and_ben("two-pcs-pulse");
        let ride = |percent| NightBest { aurora: false, percent, pearls: 0 };
        let from = |pc: &str, pulse: Vec<NightBest>, now| {
            let mut post: CardPost = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            post.card.as_mut().unwrap().pulse = pulse;
            let answer = lineup.post("1000001", pc, true, &serde_json::to_vec(&post).unwrap(), &people, now).unwrap();
            parse_lineup(answer.as_bytes()).unwrap()[0].card.pulse.clone()
        };
        from("desk", vec![ride(80), ride(20)], NOW);
        assert_eq!(from("laptop", vec![ride(30), ride(100)], NOW + 60), [ride(80), ride(100)]);
        // An older Banada sends none: nothing is lost.
        assert_eq!(from("desk", vec![], NOW + 120), [ride(80), ride(100)]);
        // A wipe starts over.
        wipe(&dir, true, NOW + 130).unwrap();
        let mut post: CardPost = serde_json::from_slice(&body("Pixel", 1)).unwrap();
        post.wipe = 1;
        let answer = lineup.post("1000001", "desk", true, &serde_json::to_vec(&post).unwrap(), &people, NOW + 180).unwrap();
        assert!(parse_lineup(answer.as_bytes()).unwrap()[0].card.pulse.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_friends_pcs_count_together() {
        let (dir, people) = setup("two-pcs");
        let lineup = Lineup::open(&dir);
        let from = |pc: &str, status, offline, now| lineup.post(SAM, pc, true, &busy("Pixel", status, offline), &people, now).unwrap();
        // The laptop idles in the tray while the desk plays, whoever wrote last.
        from("desk", Some(Doing::Playing), false, NOW);
        from("laptop", None, false, NOW + 1);
        assert_eq!(sam_for_jo(&lineup, &people, NOW + 2), Some((true, Some(Doing::Playing))));
        // Offline on one is offline.
        from("laptop", None, true, NOW + 3);
        from("desk", Some(Doing::Playing), false, NOW + 4);
        assert_eq!(sam_for_jo(&lineup, &people, NOW + 5), Some((false, None)));
        // Usage off on the desk says nothing about the laptop.
        from("laptop", None, false, NOW + 6);
        lineup.post(SAM, "desk", false, &body("Pixel", 1), &people, NOW + 7).unwrap();
        from("laptop", None, false, NOW + 8);
        assert_eq!(sam_for_jo(&lineup, &people, NOW + 9), Some((true, None)));
        let _ = fs::remove_dir_all(&dir);
    }

    fn shared(pc: Option<PcCard>, news: Option<PackNews>, appear_offline: bool) -> Vec<u8> {
        let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
        serde_json::to_vec(&CardPost { card, pc, news, appear_offline, ..CardPost::default() }).unwrap()
    }

    /// What Jo gets of Sam's opt-ins at `now`.
    fn sams_shared(lineup: &Lineup, people: &People, now: u64) -> (Option<PcCard>, Option<PackNews>) {
        let answer = lineup.post(JO, JO, true, &body("Moose", 1), people, now).unwrap();
        let sam = parse_lineup(answer.as_bytes()).unwrap().into_iter().find(|f| f.owner == "Sam").unwrap();
        (sam.pc, sam.news)
    }

    #[test]
    fn the_pc_card_and_news_are_passed_on_until_a_post_leaves_them_out() {
        let (dir, people) = setup("shared");
        let lineup = Lineup::open(&dir);
        let pc = PcCard { processor: "AMD Ryzen 7 7800X3D".into(), graphics: "NVIDIA GeForce RTX 4070".into(), memory_gb: 32, ..PcCard::default() };
        let news = PackNews { pack: "Banada SMP".into(), version: "2.0.3".into(), verb: Verb::Updated, t: NOW - 60 };
        lineup.post(SAM, SAM, true, &shared(Some(pc.clone()), Some(news.clone()), false), &people, NOW).unwrap();
        assert_eq!(sams_shared(&lineup, &people, NOW + 1), (Some(pc.clone()), Some(news.clone())));
        assert_eq!(rows(&dir).into_iter().find(|r| r.key == SAM).unwrap().pc, Some(pc.clone()));
        // Still there after a restart, and for a friend who has since closed it.
        let lineup = Lineup::open(&dir);
        assert_eq!(sams_shared(&lineup, &people, NOW + 1000), (Some(pc.clone()), Some(news.clone())));
        // A week later the news is gone, the PC isn't.
        assert_eq!(sams_shared(&lineup, &people, NOW + NEWS_SECONDS), (Some(pc.clone()), None));
        // Appearing offline keeps the news back.
        lineup.post(SAM, SAM, true, &shared(Some(pc.clone()), Some(news.clone()), true), &people, NOW + 2000).unwrap();
        assert_eq!(sams_shared(&lineup, &people, NOW + 2001), (Some(pc.clone()), None));
        // Switched off: gone from the answer and from the file.
        lineup.post(SAM, SAM, true, &shared(None, None, false), &people, NOW + 3000).unwrap();
        assert_eq!(sams_shared(&lineup, &people, NOW + 3001), (None, None));
        let file = fs::read_to_string(file(&dir)).unwrap();
        assert!(!file.contains("7800X3D") && !file.contains("Banada SMP"), "{file}");
        // Usage off takes them away too.
        lineup.post(SAM, SAM, true, &shared(Some(pc.clone()), Some(news), false), &people, NOW + 4000).unwrap();
        lineup.post(SAM, SAM, false, &shared(Some(pc), None, false), &people, NOW + 4001).unwrap();
        assert!(!fs::read_to_string(super::file(&dir)).unwrap().contains("7800X3D"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_signed_out_pc_can_only_take_away_what_it_shares() {
        let (dir, people) = setup("clear");
        let lineup = Lineup::open(&dir);
        let pc = PcCard { processor: "p".into(), ..PcCard::default() };
        let news = PackNews { pack: "Banada SMP".into(), version: "2".into(), verb: Verb::Updated, t: NOW };
        lineup.post(SAM, SAM, true, &shared(Some(pc.clone()), Some(news.clone()), false), &people, NOW).unwrap();
        let seen = || sams_shared(&lineup, &people, NOW);
        let both = (Some(pc.clone()), Some(news.clone()));
        assert_eq!(seen(), both);
        // Another of their PCs can't take this one's away, and nothing is added.
        let none = serde_json::to_vec(&CardPost::default()).unwrap();
        lineup.clear(SAM, JO, true, &none).unwrap();
        assert_eq!(seen(), both);
        lineup.clear(SAM, SAM, true, &shared(Some(pc.clone()), None, false)).unwrap();
        assert_eq!(seen(), (Some(pc.clone()), None), "the switch turned off");
        lineup.clear(SAM, SAM, true, &shared(None, Some(news.clone()), false)).unwrap();
        assert_eq!(seen(), (None, None), "and nothing comes back");
        lineup.clear(SAM, SAM, true, &shared(Some(pc), Some(news), false)).unwrap();
        assert_eq!(seen(), (None, None));
        let in_lineup = || lineup.state.lock().unwrap().kept[SAM].card.is_some();
        assert!(in_lineup());
        lineup.clear(SAM, SAM, false, &none).unwrap();
        assert!(!in_lineup(), "usage off");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_shared_is_cleaned() {
        let (dir, people) = setup("shared-clean");
        let lineup = Lineup::open(&dir);
        let pc = PcCard { processor: format!("a\u{7}{}", "x".repeat(500)), memory_gb: u32::MAX, ..PcCard::default() };
        let news = PackNews { pack: "y".repeat(500), version: "1".into(), verb: Verb::Installed, t: u64::MAX };
        let body = shared(Some(pc), Some(news), false);
        assert!(body.len() <= MAX_BYTES);
        lineup.post(SAM, SAM, true, &body, &people, NOW).unwrap();
        let (pc, news) = sams_shared(&lineup, &people, NOW + 1);
        let (pc, news) = (pc.unwrap(), news.unwrap());
        assert_eq!((pc.processor.len(), pc.memory_gb), (80, 4096));
        assert_eq!((news.pack.len(), news.t), (80, NOW));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_song_is_passed_on_while_its_listener_is_here_and_never_written_down() {
        let (dir, people) = setup("song");
        let lineup = Lineup::open(&dir);
        let playing = |title: &str, offline| {
            let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            let song = Some(Song { title: title.into(), artist: "Drake".into() });
            serde_json::to_vec(&CardPost { card, song, appear_offline: offline, ..CardPost::default() }).unwrap()
        };
        let heard = |now| {
            let answer = lineup.post(JO, JO, true, &body("Moose", 1), &people, now).unwrap();
            parse_lineup(answer.as_bytes()).unwrap().into_iter().find(|f| f.owner == "Sam").and_then(|f| f.song).map(|s| s.title)
        };
        lineup.post(SAM, "desk", true, &playing("One\u{7} Dance", false), &people, NOW).unwrap();
        assert_eq!(heard(NOW + 1).as_deref(), Some("One Dance"));
        assert!(!fs::read_to_string(file(&dir)).unwrap().contains("Drake"));
        // A silent PC of theirs doesn't hide the one that plays.
        lineup.post(SAM, "laptop", true, &body("Pixel", 1), &people, NOW + 2).unwrap();
        assert_eq!(heard(NOW + 3).as_deref(), Some("One Dance"));
        // The music stopped.
        lineup.post(SAM, "desk", true, &body("Pixel", 1), &people, NOW + 4).unwrap();
        assert_eq!(heard(NOW + 5), None);
        // Not from someone who appears offline, on this PC or another.
        lineup.post(SAM, "desk", true, &playing("One Dance", true), &people, NOW + 6).unwrap();
        assert_eq!(heard(NOW + 7), None);
        lineup.post(SAM, "desk", true, &playing("One Dance", false), &people, NOW + 8).unwrap();
        lineup.post(SAM, "laptop", true, &busy("Pixel", None, true), &people, NOW + 9).unwrap();
        assert_eq!(heard(NOW + 10), None);
        // Gone with the listener.
        lineup.post(SAM, "laptop", true, &body("Pixel", 1), &people, NOW + 11).unwrap();
        assert_eq!(heard(NOW + 12).as_deref(), Some("One Dance"));
        assert_eq!(heard(NOW + 1000), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_jam_is_passed_on_only_while_hosted_and_never_written_down() {
        let (dir, people) = setup("jam");
        let lineup = Lineup::open(&dir);
        let hosting = |link: &str, offline| {
            let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            let mut post = serde_json::to_value(CardPost { card, appear_offline: offline, ..CardPost::default() }).unwrap();
            post["jam"] = link.into();
            serde_json::to_vec(&post).unwrap()
        };
        let link = "https://open.spotify.com/socialsession/abc123";
        let heard = |now| {
            let answer = lineup.post(JO, JO, true, &body("Moose", 1), &people, now).unwrap();
            parse_lineup(answer.as_bytes()).unwrap().into_iter().find(|f| f.owner == "Sam").and_then(|f| f.jam).map(|j| j.url().to_owned())
        };
        lineup.post(SAM, "desk", true, &hosting(link, false), &people, NOW).unwrap();
        assert_eq!(heard(NOW + 1).as_deref(), Some(link));
        assert!(!fs::read_to_string(file(&dir)).unwrap().contains("socialsession"));
        // A silent PC of theirs doesn't end it.
        lineup.post(SAM, "laptop", true, &body("Pixel", 1), &people, NOW + 2).unwrap();
        assert_eq!(heard(NOW + 3).as_deref(), Some(link));
        // Stopped.
        lineup.post(SAM, "desk", true, &body("Pixel", 1), &people, NOW + 4).unwrap();
        assert_eq!(heard(NOW + 5), None);
        // Another address is nothing, and the post still counts.
        lineup.post(SAM, "desk", true, &hosting("https://evil.example/socialsession/abc", false), &people, NOW + 6).unwrap();
        assert_eq!(heard(NOW + 7), None);
        // Not while appearing offline, on this PC or another.
        lineup.post(SAM, "desk", true, &hosting(link, true), &people, NOW + 8).unwrap();
        assert_eq!(heard(NOW + 9), None);
        lineup.post(SAM, "desk", true, &hosting(link, false), &people, NOW + 10).unwrap();
        lineup.post(SAM, "laptop", true, &busy("Pixel", None, true), &people, NOW + 11).unwrap();
        assert_eq!(heard(NOW + 12), None);
        // Gone with the host.
        lineup.post(SAM, "laptop", true, &body("Pixel", 1), &people, NOW + 13).unwrap();
        assert_eq!(heard(NOW + 14).as_deref(), Some(link));
        assert_eq!(heard(NOW + 1000), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn usage_off_leaves_the_lineup() {
        let (dir, people) = setup("off");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, SAM, true, &body("Pixel", 1), &people, 1).unwrap();
        assert_eq!(lineup.post(SAM, SAM, false, &body("Pixel", 1), &people, 2).unwrap(), r#"{"friends":[]}"#);
        assert!(!fs::read_to_string(file(&dir)).unwrap().contains("Pixel"));
        assert!(lineup.post(SAM, SAM, true, b"nonsense", &people, 3).is_err());
        assert!(lineup.post(SAM, SAM, true, &body("  ", 1), &people, 3).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hatch_is_told_once_and_only_while_it_is_news() {
        let (dir, people) = setup("news");
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, SAM, true, &body("Pixel", 0), &people, 1000).unwrap();
        let hatch = lineup.news(SAM, &people, 1000).unwrap();
        assert_eq!((hatch.owner.as_str(), &hatch.what), ("Sam", &What::Hatched { count: 1 }));
        assert_eq!(lineup.news(SAM, &people, 1060), None, "not again right away");
        assert!(lineup.news(SAM, &people, 1000 + RETRY_AFTER).is_some(), "the bot was off: try again");
        lineup.told(&hatch);
        let lineup = Lineup::open(&dir);
        assert_eq!(lineup.news(SAM, &people, 9000), None);
        lineup.post(JO, JO, true, &body("Moose", 0), &people, 1000).unwrap();
        assert_eq!(lineup.news(JO, &people, 1001 + NEWS_FOR), None, "old news");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn growing_up_and_achievements_are_told_once() {
        let (dir, people) = setup("grew");
        let lineup = Lineup::open(&dir);
        // What it brought along is no news, its hatch is.
        lineup.post(SAM, SAM, true, &grown("Pixel", 0, 4, 0, &["unpacked"]), &people, NOW).unwrap();
        let hatch = lineup.news(SAM, &people, NOW).unwrap();
        lineup.told(&hatch);
        assert!(!lineup.maybe_news(SAM));
        // Ten busy days: a Fledgling, and one achievement.
        lineup.post(SAM, SAM, true, &grown("Pixel", 0, 11, 90, &["unpacked", "handy", "nonsense"]), &people, NOW + 60).unwrap();
        assert!(lineup.maybe_news(SAM));
        let news = lineup.news(SAM, &people, NOW + 60).unwrap();
        assert_eq!(news.what, What::Grew { stage: Some(Stage::Fledgling), feats: vec![Feat::Handy] });
        assert_eq!(lineup.news(SAM, &people, NOW + 120), None, "not again right away");
        assert!(lineup.news(SAM, &people, NOW + 60 + RETRY_AFTER).is_some(), "the bot was off: try again");
        lineup.told(&news);
        // Still so after a restart, and when an app forgets and earns it again.
        let lineup = Lineup::open(&dir);
        lineup.post(SAM, SAM, true, &grown("Pixel", 0, 1, 0, &[]), &people, NOW + 9000).unwrap();
        lineup.post(SAM, SAM, true, &grown("Pixel", 0, 11, 90, &["handy"]), &people, NOW + 9060).unwrap();
        assert!(!lineup.maybe_news(SAM));
        // Nobody is an elder yet, whatever an app says.
        lineup.post(SAM, SAM, true, &grown("Pixel", 0, 5000, 90_000, &["handy"]), &people, NOW + 9120).unwrap();
        let news = lineup.news(SAM, &people, NOW + 9120).unwrap();
        assert_eq!(news.what, What::Grew { stage: Some(Stage::Grown), feats: vec![] });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lineup_from_before_achievements_still_opens() {
        let (dir, people) = setup("older");
        let old = r#"{"SAM":{"card":{"name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2,"best":7},"hatched":5,"told":true}}"#;
        fs::write(file(&dir), old.replace("SAM", SAM)).unwrap();
        let lineup = Lineup::open(&dir);
        assert!(!lineup.maybe_news(SAM));
        lineup.post(SAM, SAM, true, &grown("Pixel", 7, 2, 4, &["unpacked"]), &people, NOW).unwrap();
        assert_eq!(lineup.news(SAM, &people, NOW).unwrap().what, What::Grew { stage: None, feats: vec![Feat::Unpacked] });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wipe_starts_everyone_over_and_old_apps_bring_nothing_back() {
        let (dir, _) = setup("wipe");
        let sam = Profile { id: "1000001".into(), username: "sammy".into(), ..Profile::default() };
        accounts::sign_in(&dir, SAM, &sam, Some(&holder()), None, NOW).unwrap();
        let people = People::load(&dir, Access::read(&dir).unwrap());
        let lineup = Lineup::open(&dir);
        let send = |name: &str, done: u32| {
            let mut post: CardPost = serde_json::from_slice(&grown(name, 70, 30, 40, &["handy"])).unwrap();
            post.wipe = done;
            post.keep = Some(Keep::of_card(post.card.as_ref().unwrap()));
            post.edits = true;
            serde_json::to_vec(&post).unwrap()
        };
        lineup.post(&sam.id, SAM, true, &send("Pixel", 0), &people, NOW).unwrap();
        lineup.post(JO, JO, true, &send("Moose", 0), &people, NOW).unwrap();
        // A change to the old buddy that hasn't arrived, and shells.
        let edit = banada_core::buddy::Edit { name: Some("Waffles".into()), ..Default::default() };
        send_gift(&dir, &sam.id, Gift { edit: Some(edit), ..Gift::default() }, NOW + 1).unwrap();
        send_gift(&dir, &sam.id, Gift { shells: 50.into(), ..Gift::default() }, NOW + 2).unwrap();

        assert_eq!(wipe(&dir, false, NOW + 10).unwrap(), 1);
        assert!(rows(&dir).is_empty() && dir.join("buddies-before-wipe-1.json").exists());
        assert_eq!(lineup.keep_of(&sam.id), None, "a sign-in gets nothing old");
        // An app that hasn't heard: it is told, and nothing of it is taken.
        let answer = lineup.post(&sam.id, SAM, true, &send("Pixel", 0), &people, NOW + 20).unwrap();
        assert_eq!(parse_wipe(answer.as_bytes()), Some(Wipe { number: 1, at: NOW + 10, everything: 0 }));
        assert!(parse_lineup(answer.as_bytes()).unwrap().is_empty() && rows(&dir).is_empty());
        let gifts = parse_gifts(answer.as_bytes());
        assert_eq!((gifts.len(), gifts[0].shells), (1, 50.into()), "the shells still come, the rename doesn't");
        // The new buddy is kept, and it is all that is.
        let answer = lineup.post(&sam.id, SAM, true, &send("Bolt", 1), &people, NOW + 30).unwrap();
        assert_eq!(parse_lineup(answer.as_bytes()).unwrap()[0].card.name, "Bolt");
        assert_eq!(parse_me(answer.as_bytes()).unwrap().keep.unwrap().name, "Bolt");
        assert!(lineup.news(&sam.id, &people, NOW + 30).is_some(), "Discord hears of the new hatch");
        lineup.post(&sam.id, SAM, true, &send("Pixel", 0), &people, NOW + 40).unwrap();
        assert_eq!(lineup.keep_of(&sam.id).unwrap().name, "Bolt", "an old PC changes nothing");
        // Still so after a restart. A full wipe takes the old gifts too.
        let lineup = Lineup::open(&dir);
        assert_eq!(rows(&dir).len(), 1);
        assert_eq!(wipe(&dir, true, NOW + 50).unwrap(), 2);
        let answer = lineup.post(&sam.id, SAM, true, &send("Bolt", 1), &people, NOW + 60).unwrap();
        assert_eq!(parse_wipe(answer.as_bytes()).unwrap().everything, 2);
        assert!(parse_gifts(answer.as_bytes()).is_empty() && rows(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_aura_goes_with_the_account() {
        let (dir, people) = setup("account-aura");
        let lineup = Lineup::open(&dir);
        let post = |buddy: Buddy, met: Option<Outcome>| {
            let CardPost { card, .. } = serde_json::from_slice(&grown("Pixel", 0, 3, 0, &[])).unwrap();
            let card = Card { buddy, ..card.unwrap() };
            let keep = met.map(|m| Keep { name: "Pixel".into(), days: 3, met: Some(m), ..Keep::default() });
            serde_json::to_vec(&CardPost { card: Some(card), keep, ..CardPost::default() }).unwrap()
        };
        let plain = |id| Buddy { aura: None, ..Buddy::of(id) };
        // Jo's PC came first; its buddy hatched from the answers.
        let hatched = plain("the answers");
        let first = Aura::of("first").tidy();
        lineup.post(JO, JO, true, &post(Buddy { aura: Some(first), ..hatched }, None), &people, NOW).unwrap();
        lineup.post(SAM, SAM, true, &post(plain(SAM), None), &people, NOW + 50).unwrap();
        let sam = Profile { id: "1000001".into(), username: "sammy".into(), ..Profile::default() };
        accounts::sign_in(&dir, SAM, &sam, Some(&holder()), None, NOW + 100).unwrap();
        lineup.move_in(SAM, &sam.id, NOW + 100).unwrap();
        let people = People::load(&dir, Access::read(&dir).unwrap());
        let met = |answer: &str| parse_me(answer.as_bytes()).unwrap().keep.unwrap().met;
        // That PC answers, for its aura alone. Whoever is later changes nothing.
        let second = Outcome { own: None, aura: Aura::of("second").tidy() };
        let third = Outcome { own: None, aura: Aura::of("third").tidy() };
        assert_eq!(met(&lineup.post(&sam.id, &sam.id, true, &post(plain(SAM), Some(second)), &people, NOW + 101).unwrap()), Some(second));
        assert_eq!(met(&lineup.post(&sam.id, &sam.id, true, &post(plain(SAM), Some(third)), &people, NOW + 102).unwrap()), Some(second));
        // A Banada from before auras shows it to friends all the same.
        let answer = lineup.post(&sam.id, &sam.id, true, &post(plain(SAM), None), &people, NOW + 103).unwrap();
        let friends = parse_lineup(answer.as_bytes()).unwrap();
        assert_eq!(friends.iter().find(|f| f.key == public_key(&sam.id)).unwrap().card.buddy.aura, Some(second.aura));
        // The older buddy stays, as it is.
        accounts::sign_in(&dir, JO, &sam, Some(&holder()), None, NOW + 200).unwrap();
        assert!(lineup.move_in(JO, &sam.id, NOW + 200).unwrap());
        assert_eq!(lineup.keep_of(&sam.id).unwrap().met, Some(Outcome { own: Some(hatched), aura: first }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_buddy_moves_into_the_account_and_the_older_one_stays() {
        let (dir, people) = setup("account");
        let lineup = Lineup::open(&dir);
        // Sam's laptop came first, then the desk.
        lineup.post(JO, JO, true, &grown("Bolt", 40, 9, 20, &["handy"]), &people, NOW).unwrap();
        let hatch = lineup.news(JO, &people, NOW).unwrap();
        lineup.told(&hatch);
        lineup.post(SAM, SAM, true, &grown("Pixel", 900, 4, 30, &[]), &people, NOW + 50).unwrap();
        let sam = Profile { id: "1000001".into(), username: "sammy".into(), ..Profile::default() };
        for (pc, older) in [(SAM, false), (JO, true)] {
            accounts::sign_in(&dir, pc, &sam, Some(&holder()), None, NOW + 100).unwrap();
            assert_eq!(lineup.move_in(pc, &sam.id, NOW + 100).unwrap(), older);
        }
        accounts::use_buddy_of(&dir, &sam.id, JO).unwrap();
        let people = People::load(&dir, Access::read(&dir).unwrap());

        // From a PC that knows less: it hears the rest, and nothing goes down.
        let answer = lineup.post(&sam.id, &sam.id, true, &grown("Pixel", 5, 2, 0, &[]), &people, NOW + 200).unwrap();
        assert!(!answer.contains(&sam.id) && !answer.contains(SAM) && !answer.contains(JO));
        let friends = parse_lineup(answer.as_bytes()).unwrap();
        assert_eq!(friends.len(), 1, "one friend, not two PCs");
        let f = &friends[0];
        assert_eq!((f.key.clone(), f.owner.as_str()), (public_key(&sam.id), "Sam"));
        assert_eq!((f.card.name.as_str(), f.card.days, f.card.extra, f.card.best), ("Bolt", 9, 30, 900));
        let me = parse_me(answer.as_bytes()).unwrap();
        assert_eq!((me.buddy, me.pick_key), (Buddy::of(JO), pick_key(JO)));
        assert_eq!(me.keep.map(|k| (k.name, k.days)), Some(("Bolt".into(), 9)));
        // Discord heard of it already.
        assert!(!lineup.maybe_news(&sam.id));

        // A new name on one PC reaches the others, also after a restart.
        let named = Keep { name: "Comet".into(), styled: NOW + 300, days: 9, ..Keep::default() };
        let CardPost { card, .. } = serde_json::from_slice(&grown("Comet", 0, 9, 0, &[])).unwrap();
        let post = serde_json::to_vec(&CardPost { card, keep: Some(named), ..CardPost::default() }).unwrap();
        lineup.post(&sam.id, &sam.id, true, &post, &people, NOW + 300).unwrap();
        assert_eq!(Lineup::open(&dir).keep_of(&sam.id).unwrap().name, "Comet");
        // Usage off: out of the lineup, but the buddy isn't lost.
        assert!(parse_lineup(lineup.post(&sam.id, &sam.id, false, &post, &people, NOW + 400).unwrap().as_bytes()).unwrap().is_empty());
        assert_eq!(lineup.keep_of(&sam.id).unwrap().name, "Comet");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Ann signed in, a post of hers with this buddy, and what Ben sees taken.
    fn ann_and_ben(name: &str) -> (PathBuf, People, Lineup) {
        let (dir, _) = setup(name);
        for (pc, id) in [(SAM, "1000001"), (JO, "1000002")] {
            let profile = Profile { id: id.into(), username: format!("u{id}"), ..Profile::default() };
            accounts::sign_in(&dir, pc, &profile, Some(&holder()), None, NOW).unwrap();
        }
        let people = People::load(&dir, Access::read(&dir).unwrap());
        let lineup = Lineup::open(&dir);
        (dir, people, lineup)
    }

    fn posted(species: Species, change: impl FnOnce(&mut CardPost)) -> Vec<u8> {
        let card = Card { name: "Pixel".into(), buddy: Buddy { species, ..Buddy::of("x") }, days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let keep = Keep { name: "Pixel".into(), days: 1, ..Keep::default() };
        let mut post = CardPost { card: Some(card), keep: Some(keep), edits: true, ..CardPost::default() };
        change(&mut post);
        serde_json::to_vec(&post).unwrap()
    }

    fn taken_for_ben(lineup: &Lineup, people: &People) -> Vec<Species> {
        let ask = serde_json::to_vec(&CardPost::default()).unwrap();
        banada_core::buddy::parse_taken(lineup.post("1000002", JO, true, &ask, people, NOW + 100).unwrap().as_bytes())
    }

    #[test]
    fn a_reroll_holds_both_animals_until_one_is_chosen() {
        for keeps_new in [false, true] {
            let (dir, people, lineup) = ann_and_ben(if keeps_new { "reroll-new" } else { "reroll-old" });
            let ann = "1000001";
            lineup.post(ann, SAM, true, &posted(Species::Fox, |_| {}), &people, NOW).unwrap();
            assert_eq!(taken_for_ben(&lineup, &people), [Species::Fox]);
            let offered = |p: &mut CardPost| p.keep.as_mut().unwrap().reroll = Some(Reroll { offer: Species::Seal, done: false });
            lineup.post(ann, SAM, true, &posted(Species::Fox, offered), &people, NOW + 1).unwrap();
            assert_eq!(taken_for_ben(&lineup, &people), [Species::Fox, Species::Seal]);
            assert_eq!(rows(&dir)[0].reroll, Some(Reroll { offer: Species::Seal, done: false }));

            let now_is = if keeps_new { Species::Seal } else { Species::Fox };
            let chosen = |p: &mut CardPost| {
                let keep = p.keep.as_mut().unwrap();
                keep.reroll = Some(Reroll { offer: Species::Seal, done: true });
                if keeps_new {
                    keep.made = Made { at: NOW, buddy: Some(Buddy { species: Species::Seal, ..Buddy::of("x") }), stage: None, worn: None };
                }
            };
            lineup.post(ann, SAM, true, &posted(now_is, chosen), &people, NOW + 2).unwrap();
            assert_eq!(taken_for_ben(&lineup, &people), [now_is], "the other one is free again");
            // A second offer never replaces the first, and nothing reopens it.
            let again = |p: &mut CardPost| p.keep.as_mut().unwrap().reroll = Some(Reroll { offer: Species::Owl, done: false });
            lineup.post(ann, SAM, true, &posted(Species::Fox, again), &people, NOW + 3).unwrap();
            assert_eq!(taken_for_ben(&lineup, &people), [now_is]);
            assert_eq!(lineup.keep_of(ann).unwrap().reroll, Some(Reroll { offer: Species::Seal, done: true }));
            // A PC that hasn't heard yet shows the chosen animal all the same.
            let answer = lineup.post(ann, SAM, true, &posted(Species::Fox, |_| {}), &people, NOW + 4).unwrap();
            assert_eq!(parse_lineup(answer.as_bytes()).unwrap()[0].card.buddy.species, now_is);
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn the_editors_changes_arrive_and_the_claim_moves() {
        let (dir, people, lineup) = ann_and_ben("edit");
        let ann = "1000001";
        lineup.post(ann, SAM, true, &posted(Species::Fox, |_| {}), &people, NOW).unwrap();
        let buddy = Buddy { species: Species::Bear, ..Buddy::of("x") };
        let edit = Edit { buddy: Some(buddy), set_stage: true, stage: Some(Stage::Elder), ..Edit::default() };
        let id = send_gift(&dir, ann, Gift { edit: Some(edit), ..Gift::default() }, NOW).unwrap();

        // An app from before the editor doesn't get it, so it can't lose it.
        let old = posted(Species::Fox, |p| p.edits = false);
        let answer = lineup.post(ann, SAM, true, &old, &people, NOW + 1).unwrap();
        assert!(banada_core::buddy::parse_gifts(answer.as_bytes()).is_empty());
        let answer = lineup.post(ann, SAM, true, &posted(Species::Fox, |_| {}), &people, NOW + 2).unwrap();
        assert_eq!(banada_core::buddy::parse_gifts(answer.as_bytes()).len(), 1);
        assert_eq!(taken_for_ben(&lineup, &people), [Species::Fox], "not yet in");

        let applied = |p: &mut CardPost| {
            p.got = vec![id.clone()];
            p.keep.as_mut().unwrap().made = Made { at: NOW, buddy: Some(buddy), stage: Some(Stage::Elder), worn: None };
        };
        let answer = lineup.post(ann, SAM, true, &posted(Species::Bear, applied), &people, NOW + 3).unwrap();
        assert_eq!(taken_for_ben(&lineup, &people), [Species::Bear]);
        let card = parse_lineup(answer.as_bytes()).unwrap()[0].card.clone();
        assert_eq!((card.buddy.species, card.stage(), card.natural_stage()), (Species::Bear, Stage::Elder, Stage::Hatchling));
        // Friends see the stage, Discord hears nothing of it.
        assert!(lineup.news(ann, &people, NOW + 3).is_none_or(|n| matches!(n.what, What::Hatched { .. })));

        // An app can't give itself one.
        let cheat = posted(Species::Seal, |p| p.card.as_mut().unwrap().grown = Some(Stage::Elder));
        let ben = lineup.post("1000002", JO, true, &cheat, &people, NOW + 4).unwrap();
        let friends = parse_lineup(ben.as_bytes()).unwrap();
        assert_eq!(friends.iter().map(|f| f.card.grown).collect::<Vec<_>>(), [Some(Stage::Elder), None]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_animal_per_signed_in_person() {
        let (dir, _) = setup("one-each");
        let lineup = Lineup::open(&dir);
        let card = |species: Species| {
            let card = Card { name: "Pixel".into(), buddy: Buddy { species, ..Buddy::of("x") }, days: 3, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
            serde_json::to_vec(&CardPost { card: Some(card), ..CardPost::default() }).unwrap()
        };
        const CY: &str = "cccccccccccccccccccccccccccccccc";
        let (ann, ben, cy) = ("1000001", "1000002", "1000003");
        for (pc, id) in [(SAM, ann), (JO, ben), (CY, cy)] {
            let profile = Profile { id: id.into(), username: format!("u{id}"), ..Profile::default() };
            accounts::sign_in(&dir, pc, &profile, Some(&holder()), None, NOW).unwrap();
        }
        let people = People::load(&dir, Access::read(&dir).unwrap());
        let taken = |answer: &str| banada_core::buddy::parse_taken(answer.as_bytes());
        // Nothing taken yet: no list. A hatch that was only asked about claims nothing.
        assert!(taken(&lineup.post(ann, SAM, true, &serde_json::to_vec(&CardPost::default()).unwrap(), &people, NOW).unwrap()).is_empty());
        // Ann's card claims the penguin; Ben hears of it, Ann doesn't.
        let answer = lineup.post(ann, SAM, true, &card(Species::Penguin), &people, NOW + 1).unwrap();
        assert!(taken(&answer).is_empty(), "your own isn't taken from you");
        assert_eq!(taken(&lineup.post(ben, JO, true, &serde_json::to_vec(&CardPost::default()).unwrap(), &people, NOW + 2).unwrap()), [Species::Penguin]);
        // Two friends who already share an animal: both keep it, one claim.
        lineup.post(ben, JO, true, &card(Species::Penguin), &people, NOW + 3).unwrap();
        assert_eq!(taken(&lineup.post(cy, CY, true, &serde_json::to_vec(&CardPost::default()).unwrap(), &people, NOW + 4).unwrap()), [Species::Penguin]);
        // A claim outlives the card: Ann turns usage off, and it stays hers.
        lineup.post(ann, SAM, false, &card(Species::Penguin), &people, NOW + 5).unwrap();
        assert_eq!(taken(&lineup.post(cy, CY, true, &card(Species::Seal), &people, NOW + 6).unwrap()), [Species::Penguin]);
        // And a restarted server knows.
        let lineup = Lineup::open(&dir);
        let both = taken(&lineup.post(ann, SAM, true, &serde_json::to_vec(&CardPost::default()).unwrap(), &people, NOW + 7).unwrap());
        assert!(both.contains(&Species::Seal) && both.contains(&Species::Penguin));
        let (claimed, all) = claimed(&dir, &people.accounts);
        assert_eq!((claimed, all), (2, Species::BASIC.len()));
        let _ = fs::remove_dir_all(&dir);
    }

    // -- Starborn: see `night`.

    /// Well after the first buddies could be Elders.
    const LATE: u64 = 1_797_724_800 + 500 * 86_400;
    const DEE: &str = "dddddddddddddddddddddddddddddddd";
    const FOUR: [&str; 4] = [SAM, JO, CY, DEE];

    fn four(name: &str) -> (PathBuf, People, Lineup) {
        let (dir, mut people) = three(name);
        people.access.set_approved(DEE, true).unwrap();
        let lineup = quiet(&dir);
        (dir, people, lineup)
    }

    /// A skin shows to friends only once it is open: time as an Elder first,
    /// then paid for.
    #[test]
    fn a_skin_shows_once_it_is_open() {
        let (_dir, people, lineup) = four("skin-open");
        let day = 86_400;
        let ask = |id: &str, skin: u8, skin_bought: bool, now: u64| {
            let card = Card { name: id[..1].into(), buddy: Buddy::of(id), days: 200, hat: None, best: 0, extra: 0, feats: vec![], deck: None, grown: None, night: None, worn: None, pulse: vec![], camo: None };
            let post = CardPost { card: Some(card), skin, skin_bought, edits: true, ..CardPost::default() };
            lineup.post(id, id, true, &serde_json::to_vec(&post).unwrap(), &people, now).unwrap()
        };
        let sams = |skin: u8, bought: bool, now: u64| {
            ask(SAM, skin, bought, now);
            let friends = parse_lineup(ask(DEE, 0, false, now).as_bytes()).unwrap();
            friends.iter().find(|f| f.key == people.public_key(SAM)).unwrap().card.worn.map_or(0, |w| w.look)
        };
        let later = |days: u64| LATE + days * day;
        assert_eq!(sams(1, false, later(0)), 0);
        assert!(ask(SAM, 1, false, later(1)).contains("elder_since"));
        assert_eq!(sams(1, false, later(59)), 0);
        assert_eq!(sams(1, false, later(60)), 1);
        assert_eq!(sams(2, false, later(61)), 1, "not paid for");
        assert_eq!(sams(2, true, later(61)), 2);
        assert_eq!(sams(3, false, later(62)), 2, "nobody has visited");
        assert_eq!(sams(0, false, later(62)), 0, "its own colours again");
    }

    /// Check in as a buddy `past` points past Elder (below it if negative).
    fn check_in(lineup: &Lineup, people: &People, id: &str, past: i32, got: &[String], now: u64) -> String {
        let days = u32::try_from(180 + past.div_euclid(10)).unwrap();
        let card = Card { name: id[..1].into(), buddy: Buddy::of(id), days, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let post = CardPost { card: Some(card), got: got.to_vec(), visitors: Some(true), edits: true, ..CardPost::default() };
        lineup.post(id, id, true, &serde_json::to_vec(&post).unwrap(), people, now).unwrap()
    }

    /// Since when each of the four is Starborn, as `SAM` is told.
    fn nights(lineup: &Lineup, people: &People, past: i32, now: u64) -> Vec<Option<u64>> {
        let friends = parse_lineup(check_in(lineup, people, SAM, past, &[], now).as_bytes()).unwrap();
        FOUR.iter().map(|id| friends.iter().find(|f| f.key == people.public_key(id)).and_then(|f| f.card.night)).collect()
    }

    /// `FOUR` check in, then `visitors` of them send their buddy to Sam's.
    fn evening(name: &str, pasts: [i32; 4], visitors: usize) -> Vec<Option<u64>> {
        let (dir, people, lineup) = four(name);
        for (id, past) in FOUR.into_iter().zip(pasts) {
            check_in(&lineup, &people, id, past, &[], LATE);
        }
        for id in FOUR.into_iter().skip(1).take(visitors) {
            assert_eq!(send(&lineup, &people, id, SAM, LATE + 60), Word::Ok);
        }
        let out = nights(&lineup, &people, pasts[0], LATE + 120);
        let _ = fs::remove_dir_all(&dir);
        out
    }

    #[test]
    fn it_takes_three_visitors_who_are_all_ready_and_enough_together() {
        let none = vec![None; 4];
        let all = vec![Some(LATE + 60); 4];
        assert_eq!(evening("night-all", [300; 4], 3), all);
        assert_eq!(evening("night-two", [600; 4], 2), none);
        // One below Elder, or only just one.
        for (i, past) in [(0, -10i32), (2, -10), (0, 90), (3, 90)] {
            let mut pasts = [600; 4];
            pasts[i] = past;
            assert_eq!(evening(&format!("night-young-{i}-{}", past.unsigned_abs()), pasts, 3), none, "{pasts:?}");
        }
        // One buddy counts for 600 at most: 100 + 100 + 100 + 600 is too little.
        assert_eq!(evening("night-cap", [100, 100, 100, 900], 3), none);
        assert_eq!(evening("night-mixed", [100, 100, 400, 600], 3), all);
        assert_eq!(evening("night-short", [100, 100, 400, 590], 3), none);
    }

    #[test]
    fn a_fourth_visitor_is_marked_too_and_the_best_three_count() {
        assert!(night::enough(100, &[100, 400, 100, 600]));
        assert!(!night::enough(100, &[100, 100, 100, 100]));
        assert!(!night::enough(600, &[600, 600]));
    }

    #[test]
    fn only_visits_of_one_evening_count_delivered_or_not() {
        let (dir, people, lineup) = four("night-window");
        for id in FOUR {
            check_in(&lineup, &people, id, 300, &[], LATE);
        }
        send(&lineup, &people, JO, SAM, LATE);
        let late = LATE + night::WINDOW_SECS + 1;
        send(&lineup, &people, CY, SAM, late - 60);
        send(&lineup, &people, DEE, SAM, late);
        assert_eq!(nights(&lineup, &people, 300, late), vec![None; 4]);
        // The next day: Sam's app takes each visit at once, and the server
        // restarts in between. They still count.
        let next = LATE + 86_400;
        for (n, id) in [JO, CY].into_iter().enumerate() {
            let at = next + n as u64 * 60;
            send(&lineup, &people, id, SAM, at);
            let ids: Vec<String> = visits_in(&check_in(&lineup, &people, SAM, 300, &[], at + 1)).into_iter().map(|v| v.id).collect();
            check_in(&lineup, &people, SAM, 300, &ids, at + 2);
        }
        let lineup = quiet(&dir);
        send(&lineup, &people, DEE, SAM, next + night::WINDOW_SECS);
        assert_eq!(nights(&lineup, &people, 300, next + night::WINDOW_SECS), vec![Some(next + night::WINDOW_SECS); 4]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wander_counts_and_so_does_getting_ready_later_that_evening() {
        let (dir, people, mut lineup) = four("night-wander");
        for id in FOUR {
            check_in(&lineup, &people, id, if id == JO { 90 } else { 400 }, &[], LATE);
        }
        send(&lineup, &people, JO, SAM, LATE + 1);
        send(&lineup, &people, CY, SAM, LATE + 2);
        lineup.dice = || 0;
        check_in(&lineup, &people, SAM, 400, &[], LATE + 3);
        lineup.dice = || 7;
        assert_eq!(nights(&lineup, &people, 400, LATE + 4), vec![None; 4]);
        // Jo's buddy grows enough: the three visits are still this evening's.
        check_in(&lineup, &people, JO, 100, &[], LATE + 5);
        assert_eq!(nights(&lineup, &people, 400, LATE + 6), vec![Some(LATE + 5); 4]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_stays_once_and_helps_the_next_friends_quietly() {
        let (dir, mut people, lineup) = four("night-stays");
        const EVE: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
        people.access.set_approved(EVE, true).unwrap();
        for id in FOUR {
            let answer = check_in(&lineup, &people, id, 300, &[], LATE);
            assert!(!answer.contains("night"), "{answer}");
            while let Some(news) = lineup.news(id, &people, LATE) {
                lineup.told(&news);
            }
        }
        let bell = lineup.waiting_visits(DEE);
        for id in [JO, CY, DEE] {
            send(&lineup, &people, id, SAM, LATE + 60);
        }
        assert_ne!(lineup.waiting_visits(DEE), bell, "an open app hears of it");
        let marked = vec![Some(LATE + 60); 4];
        assert_eq!(nights(&lineup, &people, 300, LATE + 70), marked);
        assert!(FOUR.iter().all(|id| lineup.news(id, &people, LATE + RETRY_AFTER).is_none()));
        // Later posts, another gathering and a restart change nothing.
        let lineup = quiet(&dir);
        for id in [JO, CY, DEE] {
            check_in(&lineup, &people, id, 300, &[], LATE + 86_400);
            send(&lineup, &people, id, SAM, LATE + 86_400);
        }
        assert_eq!(nights(&lineup, &people, 300, LATE + 86_401), marked);

        // A Starborn visitor is ready whatever its points, and counts 600:
        // with only 100 each, Eve's host and the other two need that.
        let next = LATE + 2 * 86_400;
        for id in [EVE, JO, CY, DEE] {
            check_in(&lineup, &people, id, 0, &[], next);
        }
        for id in [JO, CY, DEE] {
            send(&lineup, &people, id, EVE, next + 1);
        }
        check_in(&lineup, &people, EVE, 100, &[], next + 2);
        let friends = parse_lineup(check_in(&lineup, &people, EVE, 100, &[], next + 3).as_bytes()).unwrap();
        let eve = friends.iter().find(|f| f.key == people.public_key(EVE)).unwrap();
        assert_eq!(eve.card.night, Some(next + 2));
        assert_eq!(nights(&lineup, &people, 300, next + 4), marked, "the first four keep their own time");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_app_cannot_say_it_but_the_owners_testing_switch_can() {
        let (dir, people, lineup) = four("night-switch");
        let card = Card { name: "s".into(), buddy: Buddy::of("x"), days: 3, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: Some(9), worn: None, pulse: vec![], deck: None, camo: None };
        let cheat = serde_json::to_vec(&CardPost { card: Some(card), ..CardPost::default() }).unwrap();
        for now in [LATE, LATE + 1] {
            let answer = lineup.post(SAM, SAM, true, &cheat, &people, now).unwrap();
            assert!(!answer.contains("night"), "{answer}");
        }
        assert!(!fs::read_to_string(file(&dir)).unwrap().contains("night"));

        let switch = |on| Gift { edit: Some(Edit { night: Some(on), ..Edit::default() }), ..Gift::default() };
        let on = send_gift(&dir, SAM, switch(true), LATE).unwrap();
        assert_eq!(nights(&lineup, &people, -100, LATE + 10)[0], Some(LATE + 10));
        assert_eq!(rows(&dir)[0].card.as_ref().unwrap().night, Some(LATE + 10));
        check_in(&lineup, &people, SAM, -100, std::slice::from_ref(&on), LATE + 20);
        let off = send_gift(&dir, SAM, switch(false), LATE + 30).unwrap();
        assert_eq!(nights(&lineup, &people, -100, LATE + 40)[0], None);
        check_in(&lineup, &people, SAM, -100, std::slice::from_ref(&off), LATE + 50);
        assert_eq!(nights(&lineup, &people, -100, LATE + 60)[0], None);
        let _ = fs::remove_dir_all(&dir);
    }

    const CY: &str = "cccccccccccccccccccccccccccccccc";

    /// Friends Sam, Jo and Cy, and their keys in the lineup.
    fn three(name: &str) -> (PathBuf, People) {
        let (dir, mut people) = setup(name);
        people.access.set_approved(CY, true).unwrap();
        (dir, people)
    }

    /// A check-in from an app that knows visits.
    fn hello(lineup: &Lineup, people: &People, id: &str, visitors: bool, offline: bool, got: &[&str], now: u64) -> String {
        let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
        let got = got.iter().map(|g| (*g).to_owned()).collect();
        let post = CardPost { card, got, appear_offline: offline, visitors: Some(visitors), ..CardPost::default() };
        lineup.post(id, id, true, &serde_json::to_vec(&post).unwrap(), people, now).unwrap()
    }

    fn send(lineup: &Lineup, people: &People, from: &str, to: &str, now: u64) -> Word {
        let body = serde_json::to_vec(&Ask { to: people.public_key(to), ..Ask::default() }).unwrap();
        banada_core::visit::parse_reply(lineup.visit(from, &body, people, now).unwrap().as_bytes()).unwrap().visit
    }

    /// Plays `id`'s day to its end, standing on every hand of `bet`.
    fn all_hands(lineup: &Lineup, people: &People, id: &str, bet: u32, now: u64) -> Answer {
        let mut ask = daily::Ask::default();
        loop {
            let body = serde_json::to_vec(&ask).unwrap();
            let answer = daily::parse_answer(lineup.hands(id, &body, people, now).unwrap().as_bytes()).unwrap();
            if answer.finished {
                return answer;
            }
            let play = [daily::Play::Decline, daily::Play::Stand, daily::Play::Deal(bet)].into_iter().find(|p| answer.can(*p));
            ask = daily::Ask { day: answer.day, step: answer.step, play, got: false };
        }
    }

    #[test]
    fn the_hands_of_the_day_and_their_crown_in_the_lineup() {
        let (dir, mut people) = three("hands");
        let mut lineup = quiet(&dir);
        lineup.clock = |now| now;
        let noon = NOW + 12 * 3600;
        // No card yet: a word that says so, and nothing kept.
        assert_eq!(lineup.hands(SAM, b"{}", &people, noon).unwrap(), r#"{"word":"no_card","day":0,"left":0,"step":0,"chips":0,"hand":0,"finished":false,"reward":false}"#);
        assert!(lineup.hands(SAM, b"nonsense", &people, noon).is_err());
        for id in [SAM, JO] {
            hello(&lineup, &people, id, true, false, &[], noon);
        }
        let sam = all_hands(&lineup, &people, SAM, 10, noon);
        assert_eq!((sam.board.len(), sam.played.len()), (1, 1));
        let jo = all_hands(&lineup, &people, JO, 20, noon);
        assert_eq!(jo.board.len(), 2);
        let best = jo.board[0].chips;
        let winners: Vec<String> = jo.board.iter().filter(|r| r.chips == best).map(|r| r.key.clone()).collect();
        assert!(jo.crowned.is_empty(), "not before the day closes");

        let crowns = |people: &People, id: &str| {
            let answer = hello(&lineup, people, id, true, false, &[], noon + 86_400);
            let top = serde_json::from_str::<serde_json::Value>(&answer).unwrap()["crown"].as_bool();
            let friends = parse_lineup(answer.as_bytes()).unwrap();
            (top, friends.into_iter().filter(|f| f.crown).map(|f| f.key).collect::<Vec<_>>())
        };
        for id in [SAM, JO] {
            let (top, mut worn) = crowns(&people, id);
            worn.sort();
            let mut winners = winners.clone();
            winners.sort();
            assert_eq!(worn, winners);
            assert_eq!(top, winners.contains(&people.public_key(id)).then_some(true));
        }
        // No longer a friend: no crown, and no board has them.
        let lost = if winners.contains(&people.public_key(SAM)) { SAM } else { JO };
        let other = if lost == SAM { JO } else { SAM };
        people.access.set_approved(lost, false).unwrap();
        assert!(!crowns(&people, other).1.contains(&people.public_key(lost)));
        let tomorrow = daily::parse_answer(lineup.hands(other, b"{}", &people, noon + 86_400).unwrap().as_bytes()).unwrap();
        assert_eq!(tomorrow.yesterday.iter().map(|r| r.key.clone()).collect::<Vec<_>>(), [people.public_key(other)]);
        assert!(!tomorrow.crowned.contains(&people.public_key(lost)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_run_moves_into_the_account_with_the_buddy() {
        let (dir, people) = setup("hands-move");
        let mut lineup = quiet(&dir);
        lineup.clock = |now| now;
        hello(&lineup, &people, SAM, true, false, &[], NOW);
        let mine = all_hands(&lineup, &people, SAM, 10, NOW);
        lineup.move_in(SAM, "1000001", NOW).unwrap();
        let kept = fs::read_to_string(dir.join("hands-of-the-day.json")).unwrap();
        assert!(kept.contains("1000001") && !kept.contains(SAM), "{}", mine.chips);
        let _ = fs::remove_dir_all(&dir);
    }

    fn visits_in(answer: &str) -> Vec<banada_core::visit::Visit> {
        banada_core::visit::parse_visits(answer.as_bytes())
    }

    /// No wanders unless a test asks for them.
    fn quiet(dir: &Path) -> Lineup {
        let mut lineup = Lineup::open(dir);
        lineup.dice = || 7;
        lineup
    }

    /// A check-in from an app that takes treats and shows visit news.
    fn modern(lineup: &Lineup, people: &People, id: &str, offline: bool, got: &[&str], now: u64) -> String {
        let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
        let got = got.iter().map(|g| (*g).to_owned()).collect();
        let post = CardPost { card, got, appear_offline: offline, visitors: Some(true), replies: true, ..CardPost::default() };
        lineup.post(id, id, true, &serde_json::to_vec(&post).unwrap(), people, now).unwrap()
    }

    fn ask(lineup: &Lineup, people: &People, from: &str, ask: Ask, now: u64) -> Reply {
        banada_core::visit::parse_reply(lineup.visit(from, &serde_json::to_vec(&ask).unwrap(), people, now).unwrap().as_bytes()).unwrap()
    }

    fn backs_in(answer: &str) -> Vec<banada_core::visit::Back> {
        banada_core::visit::parse_backs(answer.as_bytes())
    }

    #[test]
    fn the_sender_hears_the_buddy_is_back_and_gets_one_wave() {
        let (dir, people) = three("visit-wave");
        let lineup = quiet(&dir);
        for id in [SAM, JO, CY] {
            modern(&lineup, &people, id, false, &[], NOW);
        }
        assert_eq!(send(&lineup, &people, SAM, JO, NOW), Word::Ok);
        assert!(backs_in(&modern(&lineup, &people, SAM, false, &[], NOW + 1)).is_empty(), "not there yet");
        let visit = visits_in(&modern(&lineup, &people, JO, false, &[], NOW + 2)).remove(0);
        let quiet_stamp = lineup.waiting_visits(SAM);
        modern(&lineup, &people, JO, false, &[&visit.id], NOW + 3);
        assert_ne!(lineup.waiting_visits(SAM), quiet_stamp, "the doorbell rings for the sender");
        let answer = modern(&lineup, &people, SAM, false, &[], NOW + 4);
        assert!(!answer.contains(JO));
        let home = backs_in(&answer).remove(0);
        assert_eq!((home.host.as_str(), home.waved), (people.public_key(JO).as_str(), false));
        modern(&lineup, &people, SAM, false, &[&home.id], NOW + 5);
        assert!(backs_in(&modern(&lineup, &people, SAM, false, &[], NOW + 6)).is_empty());

        // Only the host waves, once, and it carries nothing.
        let wave = Ask { wave: visit.id.clone(), ..Ask::default() };
        assert_eq!(ask(&lineup, &people, CY, wave.clone(), NOW + 7).visit, Word::No);
        assert_eq!(ask(&lineup, &people, SAM, wave.clone(), NOW + 7).visit, Word::No);
        assert_eq!(ask(&lineup, &people, JO, wave.clone(), NOW + 7), Reply { visit: Word::Ok, treat: false });
        assert_eq!(ask(&lineup, &people, JO, wave, NOW + 8).visit, Word::No);
        let waved = backs_in(&modern(&lineup, &people, SAM, false, &[], NOW + 9)).remove(0);
        assert!(waved.waved);
        assert!(visits_in(&modern(&lineup, &people, SAM, false, &[], NOW + 10)).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_host_who_appears_offline_is_not_given_away() {
        let (dir, people) = three("visit-wave-hidden");
        let lineup = quiet(&dir);
        for id in [SAM, JO] {
            modern(&lineup, &people, id, false, &[], NOW);
        }
        assert_eq!(send(&lineup, &people, SAM, JO, NOW), Word::Ok);
        let visit = visits_in(&modern(&lineup, &people, JO, true, &[], NOW + 2)).remove(0);
        modern(&lineup, &people, JO, true, &[&visit.id], NOW + 3);
        assert!(backs_in(&modern(&lineup, &people, SAM, false, &[], NOW + 4)).is_empty());
        let wave = Ask { wave: visit.id, ..Ask::default() };
        assert_eq!(ask(&lineup, &people, JO, wave, NOW + 5).visit, Word::No);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_treat_goes_three_times_a_week_to_apps_that_take_it() {
        let (dir, mut people) = three("visit-treat");
        for id in ["dddddddddddddddddddddddddddddddd", "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "ffffffffffffffffffffffffffffffff"] {
            people.access.set_approved(id, true).unwrap();
        }
        let (dee, eve, fay) = ("dddddddddddddddddddddddddddddddd", "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "ffffffffffffffffffffffffffffffff");
        let lineup = quiet(&dir);
        for id in [SAM, CY, dee, eve] {
            modern(&lineup, &people, id, false, &[], NOW);
        }
        hello(&lineup, &people, JO, true, false, &[], NOW);
        hello(&lineup, &people, fay, true, false, &[], NOW);
        let treat = |to: &str| Ask { to: people.public_key(to), treat: Some(Treat::Salmon), ..Ask::default() };
        // An older app can't take it, and nothing goes.
        assert_eq!(ask(&lineup, &people, SAM, treat(JO), NOW), Reply { visit: Word::NoTreat, treat: false });
        assert!(visits_in(&hello(&lineup, &people, JO, true, false, &[], NOW)).is_empty());
        for to in [CY, dee, eve] {
            assert_eq!(ask(&lineup, &people, SAM, treat(to), NOW), Reply { visit: Word::Ok, treat: true });
        }
        modern(&lineup, &people, fay, false, &[], NOW);
        assert_eq!(ask(&lineup, &people, SAM, treat(fay), NOW), Reply { visit: Word::Enough, treat: false });
        assert_eq!(send(&lineup, &people, SAM, fay, NOW), Word::Ok, "without one it still goes");
        // It waits for a PC that can take it.
        assert!(visits_in(&hello(&lineup, &people, CY, true, false, &[], NOW + 1)).is_empty());
        assert_eq!(visits_in(&modern(&lineup, &people, CY, false, &[], NOW + 2))[0].treat, Some(Treat::Salmon));
        // The treat count survives a restart and frees up after a week.
        let lineup = quiet(&dir);
        let later = NOW + WEEK_SECS;
        for id in [SAM, CY] {
            modern(&lineup, &people, id, false, &[], later - 1);
        }
        assert_eq!(ask(&lineup, &people, SAM, treat(CY), later - 1).visit, Word::Enough);
        assert_eq!(ask(&lineup, &people, SAM, treat(CY), later), Reply { visit: Word::Ok, treat: true });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_visit_only_goes_between_friends() {
        let (dir, mut people) = three("visit-who");
        let lineup = quiet(&dir);
        for id in [SAM, JO] {
            hello(&lineup, &people, id, true, false, &[], NOW);
        }
        let no = |body: &[u8], from: &str| assert_eq!(lineup.visit(from, body, &people, NOW).unwrap(), r#"{"visit":"no"}"#);
        // Yourself, a made-up key, an install id, nobody, a friend without a card.
        for to in [people.public_key(SAM), "0".repeat(32), JO.to_owned(), String::new(), "x".repeat(MAX_KEY + 1), people.public_key(CY)] {
            no(&serde_json::to_vec(&Ask { to, ..Ask::default() }).unwrap(), SAM);
        }
        no(b"{}", SAM);
        // A sender without a card: not in the lineup yet, or not a friend.
        let to_jo = serde_json::to_vec(&Ask { to: people.public_key(JO), ..Ask::default() }).unwrap();
        no(&to_jo, CY);
        no(&to_jo, "dddddddddddddddddddddddddddddddd");
        assert!(lineup.visit(SAM, b"nonsense", &people, NOW).is_err());
        assert!(visits_in(&hello(&lineup, &people, JO, true, false, &[], NOW)).is_empty());
        assert!(visits::received(&dir).is_empty(), "a refusal leaves nothing behind");
        // No longer approved: neither way.
        people.access.set_approved(JO, false).unwrap();
        assert_eq!(send(&lineup, &people, SAM, JO, NOW), Word::No);
        assert_eq!(send(&lineup, &people, JO, SAM, NOW), Word::No);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_site_picks_the_surprise_and_it_arrives_once() {
        let (dir, mut people) = three("visit-once");
        let mut lineup = quiet(&dir);
        lineup.dice = || 9;
        for id in [SAM, JO, CY] {
            hello(&lineup, &people, id, true, false, &[], NOW);
        }
        // Whatever else the body says.
        let body = format!(r#"{{"to":"{}","left":{{"shells":1000000,"sardines":50}},"shells":999,"kind":"wander","id":"v-mine"}}"#, people.public_key(JO));
        assert_eq!(lineup.visit(SAM, body.as_bytes(), &people, NOW).unwrap(), r#"{"visit":"ok"}"#);
        let answer = hello(&lineup, &people, JO, true, false, &[], NOW + 60);
        assert!(!answer.contains(SAM) && !answer.contains(JO));
        let visits = visits_in(&answer);
        assert_eq!(visits.len(), 1);
        let v = &visits[0];
        assert_eq!((v.from.as_str(), v.kind, v.left), (people.public_key(SAM).as_str(), Kind::Sent, Left::surprise(9)));
        assert_eq!(v.left, Left { shells: 6, sardines: 0 });
        assert!(visits_in(&hello(&lineup, &people, CY, true, false, &[], NOW + 61)).is_empty(), "nobody else's");
        // Another friend can't take it away.
        hello(&lineup, &people, CY, true, false, &[&v.id], NOW + 62);
        assert_eq!(visits_in(&hello(&lineup, &people, JO, true, false, &[], NOW + 63)).len(), 1, "until the app says so");
        assert!(visits_in(&hello(&lineup, &people, JO, true, false, &[&v.id], NOW + 120)).is_empty());
        let lineup = quiet(&dir);
        assert!(visits_in(&hello(&lineup, &people, JO, true, false, &[], NOW + 180)).is_empty());
        assert!(!fs::read_to_string(file(&dir)).unwrap().contains(&v.id), "not kept with the gifts' ids");
        assert_eq!(rows(&dir).into_iter().find(|r| r.key == JO).unwrap().visits, 1);
        // Once a day, also after a restart; tomorrow again.
        for id in [SAM, JO] {
            hello(&lineup, &people, id, true, false, &[], NOW + 200);
        }
        assert_eq!(send(&lineup, &people, SAM, JO, NOW + 200), Word::Already);
        assert_eq!(send(&lineup, &people, SAM, JO, NOW + 86_400), Word::Ok);
        // A sender who is no longer a friend: what waits isn't handed out.
        people.access.set_approved(SAM, false).unwrap();
        assert!(visits_in(&hello(&lineup, &people, JO, true, false, &[], NOW + 86_500)).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn five_sends_a_day_and_twenty_waiting() {
        let (dir, mut people) = setup("visit-limits");
        let ids: Vec<String> = (0..25).map(|i| format!("{i:032x}")).collect();
        for id in &ids {
            people.access.set_approved(id, true).unwrap();
        }
        let lineup = quiet(&dir);
        for id in &ids {
            hello(&lineup, &people, id, true, false, &[], NOW);
        }
        let words: Vec<Word> = (1..8).map(|to| send(&lineup, &people, &ids[0], &ids[to], NOW)).collect();
        assert_eq!(words, [Word::Ok, Word::Ok, Word::Ok, Word::Ok, Word::Ok, Word::Already, Word::Already]);
        // An unknown key is "no" all the same.
        let body = serde_json::to_vec(&Ask { to: "f".repeat(32), ..Ask::default() }).unwrap();
        assert_eq!(lineup.visit(&ids[0], &body, &people, NOW).unwrap(), r#"{"visit":"no"}"#);
        for from in &ids[1..] {
            send(&lineup, &people, from, &ids[0], NOW);
        }
        assert_eq!(visits_in(&hello(&lineup, &people, &ids[0], true, false, &[], NOW + 1)).len(), visits::WAITING_PER_HOST);
        assert!(fs::metadata(dir.join("buddy-visits.json")).unwrap().len() < 32 * 1024);
        // Old ones are dropped.
        assert!(visits_in(&hello(&lineup, &people, &ids[0], true, false, &[], NOW + visits::KEPT_SECS)).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn appearing_offline_keeps_your_buddy_home_but_visits_still_arrive() {
        let (dir, people) = three("visit-offline");
        let mut lineup = quiet(&dir);
        hello(&lineup, &people, SAM, true, true, &[], NOW);
        hello(&lineup, &people, JO, true, false, &[], NOW);
        assert_eq!(send(&lineup, &people, SAM, JO, NOW + 1), Word::No);
        // Gone for a while after appearing offline: still not.
        assert_eq!(send(&lineup, &people, SAM, JO, NOW + HERE_FOR), Word::No);
        assert_eq!(send(&lineup, &people, JO, SAM, NOW + 1), Word::Ok);
        assert_eq!(visits_in(&hello(&lineup, &people, SAM, true, true, &[], NOW + 2)).len(), 1);
        // Nor does it wander, to anyone.
        lineup.dice = || 0;
        assert!(visits_in(&hello(&lineup, &people, CY, true, false, &[], NOW + 3)).iter().all(|v| v.from != people.public_key(SAM)));
        hello(&lineup, &people, SAM, true, false, &[], NOW + 4);
        assert_eq!(send(&lineup, &people, SAM, CY, NOW + 5), Word::Ok);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_wander_a_day_and_only_where_visits_are_welcome() {
        let (dir, people) = three("visit-wander");
        let mut lineup = Lineup::open(&dir);
        lineup.dice = || 0;
        let wanders = |answer: &str| visits_in(answer).into_iter().filter(|v| v.kind == Kind::Wander).collect::<Vec<_>>();
        // Sam is alone: nobody to come over.
        assert!(wanders(&hello(&lineup, &people, SAM, true, false, &[], NOW)).is_empty());
        // Jo's check-in: Sam's buddy, seen today, wanders over. Footprints at this roll.
        let got = wanders(&hello(&lineup, &people, JO, true, false, &[], NOW + 100));
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].from.clone(), got[0].left), (people.public_key(SAM), Left::default()));
        // Once a day for a host, whoever else turns up.
        hello(&lineup, &people, CY, true, false, &[], NOW + 101);
        assert_eq!(wanders(&hello(&lineup, &people, JO, true, false, &[&got[0].id], NOW + 160)), []);
        // And once a day for a buddy: Sam's has had its walk.
        assert!(wanders(&hello(&lineup, &people, SAM, true, false, &[], NOW + 200)).iter().all(|v| v.from != people.public_key(SAM)));
        assert_eq!(send(&lineup, &people, SAM, JO, NOW + 201), Word::Already, "it was just there");
        // The next day, but Sam wasn't seen for longer than that and Cy let nobody in or out.
        let later = NOW + SEEN_SECS + 3600;
        assert!(wanders(&hello(&lineup, &people, CY, false, false, &[], later)).is_empty());
        assert!(wanders(&hello(&lineup, &people, JO, true, false, &[], later + 1)).is_empty());
        assert_eq!(send(&lineup, &people, JO, CY, later + 2), Word::No, "visitors are off");
        // By chance only, at each check-in.
        let mut unlucky = Lineup::open(&dir);
        unlucky.dice = || 1;
        let next_day = later + 86_400;
        hello(&unlucky, &people, CY, true, false, &[], next_day);
        assert!(wanders(&hello(&unlucky, &people, SAM, true, false, &[], next_day + 1)).iter().all(|v| v.made < next_day), "no new one");
        let _ = fs::remove_dir_all(&dir);

        // An app from before visits neither gets wanderers nor lets its buddy go.
        let (dir, people) = three("visit-old-app");
        let mut lineup = Lineup::open(&dir);
        lineup.dice = || 0;
        let old = |id| lineup.post(id, id, true, &body("Old", 1), &people, NOW).unwrap();
        old(SAM);
        assert!(wanders(&hello(&lineup, &people, JO, true, false, &[], NOW + 1)).is_empty());
        assert!(!old(SAM).contains("visits"));
        // It can be sent to: the visit waits until it is updated.
        assert_eq!(send(&lineup, &people, JO, SAM, NOW + 2), Word::Ok);
        assert_eq!(visits_in(&hello(&lineup, &people, SAM, true, false, &[], NOW + 3)).len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_wanders_to_someone_hiding_and_one_pc_off_is_off() {
        let (dir, people) = three("visit-privacy");
        let mut lineup = Lineup::open(&dir);
        lineup.dice = || 0;
        hello(&lineup, &people, SAM, true, false, &[], NOW);
        assert!(visits_in(&hello(&lineup, &people, JO, true, true, &[], NOW + 1)).is_empty());
        assert_eq!(send(&lineup, &people, SAM, JO, NOW + 2), Word::Ok, "so this gives nothing away");

        // A second PC of the same friend with visits on doesn't undo the first's off.
        lineup.dice = || 7;
        let pc = |pc: &str, on: bool| {
            let CardPost { card, .. } = serde_json::from_slice(&body("Pixel", 1)).unwrap();
            let post = CardPost { card, visitors: Some(on), ..CardPost::default() };
            lineup.post(CY, pc, true, &serde_json::to_vec(&post).unwrap(), &people, NOW + 3).unwrap();
        };
        pc("desk", false);
        pc("laptop", true);
        assert_eq!(send(&lineup, &people, SAM, CY, NOW + 4), Word::No);
        pc("desk", true);
        assert_eq!(send(&lineup, &people, SAM, CY, NOW + 5), Word::Ok);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_visit_number_changes_with_what_waits() {
        let (dir, people) = three("visit-bell");
        let lineup = quiet(&dir);
        for id in [SAM, JO] {
            hello(&lineup, &people, id, true, false, &[], NOW);
        }
        assert_eq!(lineup.waiting_visits(JO), 0);
        send(&lineup, &people, SAM, JO, NOW);
        assert_ne!(lineup.waiting_visits(JO), 0);
        assert_eq!(lineup.waiting_visits(SAM), 0);
        let id = visits_in(&hello(&lineup, &people, JO, true, false, &[], NOW + 1))[0].id.clone();
        hello(&lineup, &people, JO, true, false, &[&id], NOW + 2);
        assert_eq!(lineup.waiting_visits(JO), 0);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn the_owners_row_is_his_account_before_his_pc() {
        use crate::accounts::{Accounts, Session};
        let pcs = BTreeSet::from([SAM.to_owned()]);
        let mut accounts = Accounts::default();
        let keys = ["111", SAM, "222"];
        // Nobody signed in: the PC itself.
        assert_eq!(own_row(keys, &pcs, &accounts), Some(SAM));
        let session = |account: &str, device: &str, used| Session { account: account.into(), device: device.into(), created: 0, used };
        accounts.sessions.insert("a".into(), session("222", SAM, 5));
        assert_eq!(own_row(keys, &pcs, &accounts), Some("222"));
        // Two accounts on his PCs: the one used last.
        accounts.sessions.insert("b".into(), session("111", SAM, 9));
        assert_eq!(own_row(keys, &pcs, &accounts), Some("111"));
        // Somebody else's PC says nothing, and no PC known means nobody.
        accounts.sessions.clear();
        accounts.sessions.insert("c".into(), session("222", JO, 9));
        assert_eq!(own_row(keys, &pcs, &accounts), Some(SAM));
        assert_eq!(own_row(keys, &BTreeSet::new(), &accounts), None);
        assert_eq!(own_row(["111"], &pcs, &Accounts::default()), None);
    }
}

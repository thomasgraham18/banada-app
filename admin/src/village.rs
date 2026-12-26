//! The village as the site keeps it (`usage\village.json`): the projects' pots,
//! what friends have used today, and one receipt for every asking
//! (`POST /village`), so that nothing is ever taken twice and a voided id is
//! never taken at all. A pot and the receipt that filled it are written
//! together, before the answer. Receipts are never served: no screen may say
//! who gave how much.
//!
//! Friends will have paid into this file: a damaged or unreadable one is left
//! exactly as it is, and the village is closed until somebody looks. Only a
//! missing file is a new village.
//!
//! Every change is read, made and written under `village.lock` (temp file,
//! `sync_all`, rename) before the answer goes out. Never held together with
//! `accounts::lock` or the lineup's lock: `server::village_route` takes what
//! it needs from the lineup first.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::SystemTime,
};

use banada_core::village::{self as wire, Act, Ask, Goal, GoalNews, News, Once, Out, Pot, Project, Raised, Reply, Word, CHIP_LEAST, MOST_ENDS_IN, ACTIVE_SECS, SHARES_EACH};
use serde::{Deserialize, Serialize};

use crate::accounts::People;

const FILE: &str = "village.json";
/// Receipts are kept this long, and at most this many per friend.
const RECEIPT_SECS: u64 = 60 * DAY;
const RECEIPTS_EACH: usize = 500;
/// New ids a friend may send in one UTC day: purchases, and apart from them
/// voids, so that a day's buying never stops a void. Both fit in
/// `RECEIPTS_EACH`.
const NEW_A_DAY: usize = 60;
const VOIDS_A_DAY: usize = 300;
const DAY: u64 = 24 * 60 * 60;
/// How long a sparkler burns, and how long a firework is offered.
const SPARKLER_SECS: u64 = 60 * 60;
const FIREWORK_SECS: u64 = 120;

/// `pots` and `receipts` have to be there: a file without them (`{}`) is
/// damaged, not new.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
struct Data {
    /// Rises with each use and each build: the doorbell's sign.
    #[serde(default)]
    serial: u64,
    pots: BTreeMap<String, Kitty>,
    /// By the sender's lineup key on the site (`accounts::Friend::key`).
    #[serde(default)]
    uses: BTreeMap<String, Vec<Used>>,
    /// Oldest first.
    receipts: Vec<Receipt>,
    /// The goal being raised.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raising: Option<Raising>,
    /// Those finished, first first. Never removed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    raised: Vec<Done>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Raising {
    goal: String,
    /// Who gave, first first. The count is for the limit and the total, and
    /// is never served to anyone but its owner.
    #[serde(default)]
    who: Vec<Gave>,
    /// When each friend was last known to have opened Banada: what the size
    /// is counted from. Only ever added to, so that a buddy wipe or a lineup
    /// that can't be read for a moment never shrinks a goal into being built.
    #[serde(default)]
    seen: BTreeMap<String, u64>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Gave {
    key: String,
    shares: u8,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Done {
    goal: String,
    givers: Vec<String>,
    at: u64,
}

impl Raising {
    fn given(&self) -> u32 {
        self.who.iter().map(|g| u32::from(g.shares)).sum()
    }

    /// The shares it takes: by who has opened Banada in the last two weeks.
    fn needed(&self, now: u64) -> u32 {
        wire::goal_size(self.seen.values().filter(|at| now.saturating_sub(**at) <= ACTIVE_SECS).count())
    }

    /// Note who is around. True if that is worth writing down: someone new,
    /// or a day or more later than was known.
    fn note(&mut self, active: &[(String, u64)]) -> bool {
        let mut changed = false;
        for (key, at) in active {
            if self.seen.get(key).is_none_or(|had| *at >= had.saturating_add(DAY)) {
                self.seen.insert(key.clone(), *at);
                changed = true;
            }
        }
        changed
    }

    fn of(&self, key: &str) -> u8 {
        self.who.iter().find(|g| g.key == key).map_or(0, |g| g.shares)
    }
}

/// One project's pot. No amounts per friend are kept.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kitty {
    #[serde(rename = "in")]
    put: u32,
    /// Who chipped in, first first.
    who: Vec<String>,
    built_at: Option<u64>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Used {
    id: String,
    thing: String,
    at: u64,
    /// The sender's next midnight, as their app had it.
    day_ends: u64,
    /// Seen until then.
    until: u64,
    /// A firework: only those who were here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    to: Vec<String>,
}

/// What an id got. It gets the same every time it comes again.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Receipt {
    id: String,
    who: String,
    pc: String,
    act: Act,
    thing: String,
    taken: u32,
    word: Word,
    at: u64,
}

/// What the lineup knows about who is asking (`server::village_route`).
#[derive(Clone, Debug, Default)]
pub struct Sender<'a> {
    /// Their key on the site, and the PC they ask from.
    pub who: &'a str,
    pub pc: &'a str,
    /// No card to show, or appearing offline: nothing of theirs goes out.
    pub out_of_sight: bool,
    /// Who is here right now (their own key among them).
    pub here: Vec<String>,
}

#[derive(Default)]
struct Cached {
    /// The file as last read; `None`: it can't be.
    data: Option<Data>,
    /// What it was then: its time and length.
    stamp: Option<(Option<SystemTime>, u64)>,
}

/// The server's village.
pub struct Village {
    dir: PathBuf,
    cached: Mutex<Cached>,
}

fn file(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// `Err`: the file is there and can't be understood or read.
fn read(dir: &Path) -> Result<Data, ()> {
    match fs::read(file(dir)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Data::default()),
        Err(_) => Err(()),
    }
}

fn lock(dir: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(dir)?;
    let file = fs::File::options().create(true).truncate(false).write(true).open(dir.join("village.lock"))?;
    file.lock()?;
    Ok(file)
}

fn write(dir: &Path, data: &Data) -> io::Result<()> {
    let tmp = dir.join("village.tmp");
    let mut out = fs::File::create(&tmp)?;
    out.write_all(&serde_json::to_vec(data).map_err(io::Error::other)?)?;
    out.sync_all()?;
    drop(out);
    fs::rename(&tmp, file(dir))
}

impl Data {
    /// Is anything under this key?
    fn knows(&self, key: &str) -> bool {
        self.uses.contains_key(key)
            || self.uses.values().flatten().any(|u| u.to.iter().any(|k| k == key))
            || self.receipts.iter().any(|r| r.who == key)
            || self.pots.values().any(|p| p.who.iter().any(|k| k == key))
            || self.raising.iter().any(|r| r.seen.contains_key(key) || r.who.iter().any(|g| g.key == key))
            || self.raised.iter().any(|d| d.givers.iter().any(|k| k == key))
    }
}

/// Today's uses of `once`, and those of the last 24 hours.
fn counted(uses: &[Used], once: Once, now: u64) -> (usize, usize) {
    let of = || uses.iter().filter(move |u| u.thing == once.word());
    (of().filter(|u| u.day_ends > now).count(), of().filter(|u| now.saturating_sub(u.at) < DAY).count())
}

/// The limit a day, by the sender's own midnight; and however that was said,
/// at most twice as many in any 24 hours.
fn left(uses: &[Used], once: Once, now: u64) -> u8 {
    let (today, lately) = counted(uses, once, now);
    let a_day = usize::from(once.a_day());
    u8::try_from(a_day.saturating_sub(today).min((2 * a_day).saturating_sub(lately))).unwrap_or(0)
}

/// What a new id gets, and what it puts in the village.
fn decide(data: &mut Data, ask: &Ask, sender: &Sender, now: u64) -> (Word, u32) {
    if ask.void {
        return (Word::Void, 0);
    }
    match ask.act {
        Act::Use => use_once(data, ask, sender, now),
        Act::Chip => chip(data, ask, sender, now),
        Act::Share => share(data, ask, sender, now),
    }
}

/// One share of the goal being raised: at most `SHARES_EACH` a friend, and
/// none once it has what it needs. Returns 1 if it counted.
fn share(data: &mut Data, ask: &Ask, sender: &Sender, now: u64) -> (Word, u32) {
    // A group that shrank may already have given enough.
    finish(data, now);
    let Some(goal) = wire::goal(&ask.thing) else { return (Word::No, 0) };
    if data.raised.iter().any(|d| d.goal == goal.word()) {
        return (Word::Full, 0);
    }
    let Some(raising) = data.raising.as_mut().filter(|r| r.goal == goal.word()) else { return (Word::No, 0) };
    if ask.shells == 0 {
        return (Word::No, 0);
    }
    if raising.of(sender.who) >= SHARES_EACH {
        return (Word::Already, 0);
    }
    match raising.who.iter_mut().find(|g| g.key == sender.who) {
        Some(gave) => gave.shares += 1,
        None => raising.who.push(Gave { key: sender.who.to_owned(), shares: 1 }),
    }
    // Whoever gives is around.
    raising.note(&[(sender.who.to_owned(), now)]);
    data.serial += 1;
    finish(data, now);
    (Word::Ok, 1)
}

/// The goal being raised has what it takes: it stands, for good.
fn finish(data: &mut Data, now: u64) -> bool {
    if data.raising.as_ref().is_none_or(|r| r.seen.is_empty() || r.given() < r.needed(now)) {
        return false;
    }
    let Some(done) = data.raising.take() else { return false };
    data.raised.push(Done { goal: done.goal, givers: done.who.into_iter().map(|g| g.key).collect(), at: now });
    data.serial += 1;
    true
}

/// The goal as Banada Admin shows it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GoalLine {
    /// Being raised, with the shares given, the shares it takes and who gave
    /// (first names).
    pub raising: Option<(Goal, u32, u32, Vec<String>)>,
    pub raised: Vec<Goal>,
}

/// For the owner. Reads only.
pub fn goals(dir: &Path, people: &People, now: u64) -> Result<GoalLine, Unreadable> {
    let data = read(dir).map_err(|()| Unreadable)?;
    let raising = data.raising.as_ref().and_then(|r| {
        let names = r.who.iter().map(|g| first_name(&people.name(&g.key))).filter(|n| !n.is_empty()).collect();
        Some((wire::goal(&r.goal)?, r.given(), r.needed(now), names))
    });
    Ok(GoalLine { raising, raised: data.raised.iter().filter_map(|d| wire::goal(&d.goal)).collect() })
}

/// The owner picks what is raised next. Not while another has shares in it,
/// and not one that already stands: `Ok(false)`, nothing changed.
pub fn pick_goal(dir: &Path, goal: Goal, active: &[(String, u64)]) -> io::Result<bool> {
    let _lock = lock(dir)?;
    let mut data = read(dir).map_err(|()| io::Error::other("village.json can't be read"))?;
    let started = data.raising.as_ref().is_some_and(|r| r.given() > 0);
    if started || data.raised.iter().any(|d| d.goal == goal.word()) {
        return Ok(false);
    }
    let mut raising = Raising { goal: goal.word().to_owned(), who: Vec::new(), seen: BTreeMap::new() };
    raising.note(active);
    data.raising = Some(raising);
    data.serial += 1;
    write(dir, &data)?;
    Ok(true)
}

/// Shells into a project's pot: never more than it still needs, and at least
/// `CHIP_LEAST` unless that is less. A full pot is built, for good.
fn chip(data: &mut Data, ask: &Ask, sender: &Sender, now: u64) -> (Word, u32) {
    let Some(project) = wire::project(&ask.thing) else { return (Word::No, 0) };
    let kitty = data.pots.get(project.word());
    let (put, built) = kitty.map_or((0, false), |k| (k.put, k.built_at.is_some()));
    let remaining = project.pot().saturating_sub(put);
    if built || remaining == 0 {
        return (Word::Full, 0);
    }
    if ask.shells < CHIP_LEAST.min(remaining) {
        return (Word::No, 0);
    }
    let taken = ask.shells.up_to_u32().min(remaining);
    let kitty = data.pots.entry(project.word().to_owned()).or_default();
    kitty.put = put + taken;
    if !kitty.who.iter().any(|k| k == sender.who) {
        kitty.who.push(sender.who.to_owned());
    }
    if taken == remaining {
        kitty.built_at = Some(now);
        data.serial += 1;
    }
    (Word::Ok, taken)
}

fn use_once(data: &mut Data, ask: &Ask, sender: &Sender, now: u64) -> (Word, u32) {
    let Some(once) = wire::once(&ask.thing) else { return (Word::No, 0) };
    if sender.out_of_sight || ask.shells < once.price() {
        return (Word::No, 0);
    }
    let uses = data.uses.entry(sender.who.to_owned()).or_default();
    if left(uses, once, now) == 0 {
        return (Word::Already, 0);
    }
    let day_ends = now + u64::from(ask.ends_in.clamp(1, MOST_ENDS_IN));
    let (until, to) = match once {
        Once::SkyLantern | Once::Cocoa => (day_ends, Vec::new()),
        Once::Sparkler => (now + SPARKLER_SECS, Vec::new()),
        Once::Firework => {
            let mut to = sender.here.clone();
            if !to.iter().any(|k| k == sender.who) {
                to.push(sender.who.to_owned());
            }
            (now + FIREWORK_SECS, to)
        }
    };
    uses.push(Used { id: ask.id.clone(), thing: once.word().to_owned(), at: now, day_ends, until, to });
    data.serial += 1;
    (Word::Ok, once.price())
}

/// What a friend is called under a pot: the first word of their name.
fn first_name(name: &str) -> String {
    name.split_whitespace().next().unwrap_or_default().to_owned()
}

/// One pot as Banada Admin shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PotLine {
    pub project: Project,
    pub put: u32,
    /// First names, in the order they first chipped in.
    pub names: Vec<String>,
    pub built: bool,
}

/// The village file is there and can't be read or understood.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unreadable;

/// The six pots, for the owner. Reads only.
pub fn board(dir: &Path, people: &People) -> Result<Vec<PotLine>, Unreadable> {
    let data = read(dir).map_err(|()| Unreadable)?;
    let line = |project: &Project| {
        let kitty = data.pots.get(project.word()).cloned().unwrap_or_default();
        let names = kitty.who.iter().map(|k| first_name(&people.name(k))).filter(|n| !n.is_empty()).collect();
        PotLine { project: *project, put: kitty.put, names, built: kitty.built_at.is_some() }
    };
    Ok(Project::ALL.iter().map(line).collect())
}

/// Forget what no limit and no screen needs any more.
fn tidy(data: &mut Data, now: u64) {
    for uses in data.uses.values_mut() {
        uses.retain(|u| u.day_ends > now || u.until > now || now.saturating_sub(u.at) < DAY);
    }
    data.uses.retain(|_, uses| !uses.is_empty());
    data.receipts.retain(|r| now.saturating_sub(r.at) < RECEIPT_SECS);
    // The newest of each friend.
    let mut many: BTreeMap<String, usize> = BTreeMap::new();
    let mut keep: Vec<bool> = data.receipts.iter().rev().map(|r| {
        let n = many.entry(r.who.clone()).or_default();
        *n += 1;
        *n <= RECEIPTS_EACH
    }).collect();
    keep.reverse();
    let mut keep = keep.into_iter();
    data.receipts.retain(|_| keep.next().unwrap_or(true));
}

impl Village {
    pub fn open(dir: impl Into<PathBuf>) -> Village {
        Village { dir: dir.into(), cached: Mutex::default() }
    }

    /// The file as it is now, read again only when it changed.
    fn look(&self) -> MutexGuard<'_, Cached> {
        let mut cached = self.cached.lock().unwrap_or_else(|e| e.into_inner());
        let stamp = fs::metadata(file(&self.dir)).ok().map(|m| (m.modified().ok(), m.len()));
        if cached.data.is_none() || cached.stamp != stamp {
            cached.data = read(&self.dir).ok();
            cached.stamp = stamp;
        }
        cached
    }

    /// A PC's things move into its account with its buddy. Asked for at every
    /// request of a signed-in friend: the file is locked only when the copy in
    /// memory has something under the PC's id.
    pub fn rename(&self, old: &str, new: &str) {
        let there = self.look().data.as_ref().is_some_and(|d| d.knows(old));
        if !there {
            return;
        }
        let Ok(_lock) = lock(&self.dir) else { return };
        let Ok(mut data) = read(&self.dir) else { return };
        let before = data.clone();
        let swap = |key: &mut String| {
            if key == old {
                *key = new.to_owned();
            }
        };
        if let Some(uses) = data.uses.remove(old) {
            data.uses.entry(new.to_owned()).or_default().extend(uses);
        }
        data.uses.values_mut().flatten().flat_map(|u| u.to.iter_mut()).for_each(swap);
        data.receipts.iter_mut().for_each(|r| swap(&mut r.who));
        if let Some(raising) = &mut data.raising {
            // Given as the PC and as the account: one giver, both counts.
            let mut merged: Vec<Gave> = Vec::new();
            for mut gave in std::mem::take(&mut raising.who) {
                swap(&mut gave.key);
                match merged.iter_mut().find(|m| m.key == gave.key) {
                    Some(m) => m.shares = m.shares.saturating_add(gave.shares),
                    None => merged.push(gave),
                }
            }
            raising.who = merged;
            if let Some(at) = raising.seen.remove(old) {
                let had = raising.seen.entry(new.to_owned()).or_insert(at);
                *had = (*had).max(at);
            }
        }
        for done in &mut data.raised {
            done.givers.iter_mut().for_each(swap);
            let mut seen = BTreeSet::new();
            done.givers.retain(|k| seen.insert(k.clone()));
        }
        for kitty in data.pots.values_mut() {
            kitty.who.iter_mut().for_each(swap);
            let mut seen = BTreeSet::new();
            kitty.who.retain(|k| seen.insert(k.clone()));
        }
        if data != before {
            // Failing, they stay under the PC's id: nothing is lost.
            drop(write(&self.dir, &data));
        }
    }

    /// A number that changes with what everybody should see (0: nothing yet,
    /// or the file can't be read).
    pub fn serial(&self) -> u64 {
        self.look().data.as_ref().map_or(0, |d| d.serial)
    }

    /// `POST /village`. Refused: `Full` (nothing was changed; ask again
    /// later) for a file that can't be read or written, and for too many ids.
    pub fn post(&self, ask: &Ask, sender: &Sender, now: u64) -> Result<Reply, PostError> {
        let _lock = lock(&self.dir).map_err(|_| PostError::Closed)?;
        // Always the file itself: another server may have written it.
        let mut data = read(&self.dir).map_err(|()| PostError::Closed)?;
        let mine = |r: &&Receipt| r.id == ask.id && (r.who == sender.who || r.pc == sender.pc);
        let found = data.receipts.iter().find(mine).map(|r| (r.word, r.taken));
        let (word, taken) = match found {
            Some(found) => found,
            None => {
                // Voids and purchases are counted apart (`Word::Void` is a void's receipt).
                let today = data.receipts.iter().filter(|r| r.who == sender.who && r.at / DAY == now / DAY && (r.word == Word::Void) == ask.void).count();
                if today >= if ask.void { VOIDS_A_DAY } else { NEW_A_DAY } {
                    return Err(PostError::TooMany);
                }
                let (word, taken) = decide(&mut data, ask, sender, now);
                data.receipts.push(Receipt {
                    id: ask.id.clone(),
                    who: sender.who.to_owned(),
                    pc: sender.pc.to_owned(),
                    act: ask.act,
                    thing: ask.thing.chars().take(20).collect(),
                    taken,
                    word,
                    at: now,
                });
                tidy(&mut data, now);
                write(&self.dir, &data).map_err(|_| PostError::Closed)?;
                (word, taken)
            }
        };
        Ok(Reply { word, taken, village: None })
    }

    /// Note who has opened Banada (`active`: key and when), and finish the
    /// goal if a shrunken group has already given enough. Writes only when
    /// there is something to note or finish.
    pub fn settle_goal(&self, active: &[(String, u64)], now: u64) {
        let due = self.look().data.as_ref().and_then(|d| d.raising.clone()).is_some_and(|mut r| r.note(active) || (!r.seen.is_empty() && r.given() >= r.needed(now)));
        if !due {
            return;
        }
        let Ok(_lock) = lock(&self.dir) else { return };
        let Ok(mut data) = read(&self.dir) else { return };
        let noted = data.raising.as_mut().is_some_and(|r| r.note(active));
        if finish(&mut data, now) || noted {
            // Failing, it is finished by the next one who asks.
            drop(write(&self.dir, &data));
        }
    }

    /// The village as `asker` sees it. `shown`: the friends with a card in
    /// the lineup; `people` gives their names and public keys.
    pub fn news(&self, asker: &str, shown: &BTreeSet<String>, people: &People, now: u64) -> News {
        let cached = self.look();
        let Some(data) = &cached.data else { return News { closed: true, ..News::default() } };
        let mut news = News::default();
        for (word, kitty) in &data.pots {
            let names = kitty.who.iter().filter(|k| shown.contains(*k)).map(|k| first_name(&people.name(k))).filter(|n| !n.is_empty()).collect();
            news.pots.insert(word.clone(), Pot { put: kitty.put, names });
        }
        news.built = Project::ALL.iter().copied().filter(|p| data.pots.get(p.word()).is_some_and(|k| k.built_at.is_some())).collect();
        for (who, uses) in data.uses.iter().filter(|(who, _)| shown.contains(*who)) {
            for u in uses.iter().filter(|u| u.until > now) {
                let Some(thing) = wire::once(&u.thing) else { continue };
                if thing == Once::Firework && !u.to.iter().any(|k| k == asker) {
                    continue;
                }
                let secs = u32::try_from(u.until - now).unwrap_or(u32::MAX);
                news.out.push(Out { id: u.id.clone(), thing, by: people.public_key(who), left: secs });
            }
        }
        let mine = data.uses.get(asker).map(Vec::as_slice).unwrap_or_default();
        news.goal = data.raising.as_ref().map(|r| GoalNews {
            goal: r.goal.clone(),
            given: r.given(),
            needed: r.needed(now),
            names: r.who.iter().filter(|g| shown.contains(&g.key)).map(|g| first_name(&people.name(&g.key))).filter(|n| !n.is_empty()).collect(),
            mine: r.of(asker),
        });
        news.raised = data.raised.iter().map(|d| Raised { goal: d.goal.clone(), mine: d.givers.iter().any(|k| k == asker) }).collect();
        news.scenery = crate::scenery::load(&self.dir);
        news.left = Once::ALL.iter().map(|o| (o.word().to_owned(), left(mine, *o, now))).collect();
        news
    }
}

/// Why `POST /village` got no receipt. Nothing was changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostError {
    /// The file can't be read or written.
    Closed,
    /// Too many new ids from one friend today.
    TooMany,
}

impl PostError {
    pub fn status(self) -> u16 {
        match self {
            PostError::Closed => 503,
            PostError::TooMany => 429,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Access;

    const NOW: u64 = 1_800_000_000;
    const SAM: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const JO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn village(name: &str) -> (Dir, Village) {
        let dir = std::env::temp_dir().join(format!("banada-village-site-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (Dir(dir.clone()), Village::open(dir))
    }

    fn id(n: u32) -> String {
        format!("p{n:032x}")
    }

    fn ask(n: u32, once: Once) -> Ask {
        Ask { id: id(n), act: Act::Use, thing: once.word().into(), shells: once.price().into(), ends_in: 3600, void: false }
    }

    fn void(n: u32, once: Once) -> Ask {
        Ask { void: true, ..ask(n, once) }
    }

    fn sam() -> Sender<'static> {
        Sender { who: SAM, pc: SAM, out_of_sight: false, here: vec![SAM.into()] }
    }

    fn got(village: &Village, ask: &Ask, sender: &Sender, now: u64) -> (Word, u32) {
        let reply = village.post(ask, sender, now).unwrap();
        (reply.word, reply.taken)
    }

    fn people() -> People {
        let mut access = Access::default();
        access.set_approved(SAM, true).unwrap();
        access.set_approved(JO, true).unwrap();
        People { access, ..People::default() }
    }

    fn news(village: &Village, asker: &str, now: u64) -> News {
        village.news(asker, &[SAM.to_owned(), JO.to_owned()].into(), &people(), now)
    }

    #[test]
    fn the_limit_is_by_the_senders_own_midnight() {
        let (_dir, village) = village("midnight");
        // An hour to midnight: one lantern today.
        assert_eq!(got(&village, &ask(1, Once::SkyLantern), &sam(), NOW), (Word::Ok, 60));
        assert_eq!(got(&village, &ask(2, Once::SkyLantern), &sam(), NOW + 3599), (Word::Already, 0));
        assert_eq!(news(&village, JO, NOW + 10).left["skylantern"], 1, "Jo's own");
        assert_eq!(news(&village, SAM, NOW + 10).left["skylantern"], 0);
        // It is gone at their midnight, and the next day begins there.
        assert!(news(&village, JO, NOW + 3600).out.is_empty());
        assert_eq!(got(&village, &ask(3, Once::SkyLantern), &sam(), NOW + 3600), (Word::Ok, 60));
        // Three fireworks a day.
        for n in 10..13 {
            assert_eq!(got(&village, &ask(n, Once::Firework), &sam(), NOW), (Word::Ok, 40));
        }
        assert_eq!(got(&village, &ask(13, Once::Firework), &sam(), NOW), (Word::Already, 0));
    }

    #[test]
    fn a_false_midnight_gains_at_most_twice_in_a_day() {
        let (_dir, village) = village("backstop");
        let soon = |n| Ask { ends_in: 1, ..ask(n, Once::Cocoa) };
        assert_eq!(got(&village, &soon(1), &sam(), NOW).0, Word::Ok);
        assert_eq!(got(&village, &soon(2), &sam(), NOW + 2).0, Word::Ok);
        assert_eq!(got(&village, &soon(3), &sam(), NOW + 4).0, Word::Already);
        assert_eq!(news(&village, SAM, NOW + 4).left["cocoa"], 0);
        assert_eq!(got(&village, &soon(4), &sam(), NOW + DAY + 1).0, Word::Ok);
        // And a midnight far away is cut back.
        assert_eq!(got(&village, &Ask { ends_in: u32::MAX, ..ask(5, Once::SkyLantern) }, &sam(), NOW).0, Word::Ok);
        let lantern = news(&village, SAM, NOW).out.into_iter().find(|o| o.thing == Once::SkyLantern).unwrap();
        assert_eq!(lantern.left, MOST_ENDS_IN);
    }

    #[test]
    fn who_is_out_of_sight_or_short_gets_nothing_out() {
        let (_dir, village) = village("sight");
        let hidden = Sender { out_of_sight: true, ..sam() };
        assert_eq!(got(&village, &ask(1, Once::Firework), &hidden, NOW), (Word::No, 0));
        assert_eq!(got(&village, &Ask { shells: 39u32.into(), ..ask(2, Once::Firework) }, &sam(), NOW), (Word::No, 0));
        assert_eq!(got(&village, &Ask { thing: "confetti".into(), ..ask(3, Once::Firework) }, &sam(), NOW), (Word::No, 0));
        // A chip is not a thing to use.
        assert_eq!(got(&village, &Ask { act: Act::Chip, shells: 40u32.into(), ..ask(4, Once::Firework) }, &sam(), NOW), (Word::No, 0));
        assert!(news(&village, SAM, NOW).out.is_empty());
        // The refusal is the id's answer from now on.
        assert_eq!(got(&village, &ask(1, Once::Firework), &sam(), NOW), (Word::No, 0));
        assert_eq!(village.serial(), 0);
    }

    #[test]
    fn a_firework_is_for_those_who_were_here_and_the_rest_for_everyone() {
        let (_dir, village) = village("who");
        assert_eq!(got(&village, &ask(1, Once::Firework), &sam(), NOW).0, Word::Ok);
        assert_eq!(got(&village, &ask(2, Once::Sparkler), &sam(), NOW).0, Word::Ok);
        assert_eq!(village.serial(), 2);
        let things = |asker, now| news(&village, asker, now).out.into_iter().map(|o| (o.thing, o.left)).collect::<Vec<_>>();
        assert_eq!(things(SAM, NOW + 20), [(Once::Firework, 100), (Once::Sparkler, 3580)]);
        assert_eq!(things(JO, NOW + 20), [(Once::Sparkler, 3580)], "Jo was away");
        assert_eq!(things(SAM, NOW + 120), [(Once::Sparkler, 3480)]);
        assert!(things(SAM, NOW + 3600).is_empty());
        // By public key, and only of a friend with a card.
        let out = &news(&village, JO, NOW).out[0];
        assert!(out.by == people().public_key(SAM) && !out.by.contains(SAM));
        assert!(village.news(JO, &[JO.to_owned()].into(), &people(), NOW).out.is_empty());
    }

    #[test]
    fn an_id_is_taken_for_once() {
        let (dir, village) = village("once");
        for _ in 0..3 {
            assert_eq!(got(&village, &ask(1, Once::Firework), &sam(), NOW), (Word::Ok, 40));
        }
        assert_eq!(got(&village, &void(1, Once::Firework), &sam(), NOW + 5), (Word::Ok, 40), "a void is told what was taken");
        assert_eq!(news(&village, SAM, NOW).out.len(), 1);
        // The receipt and what it bought are in the file, also for a new server.
        let again = Village::open(&dir.0);
        assert_eq!(got(&again, &ask(1, Once::Firework), &sam(), NOW + 9), (Word::Ok, 40));
        let data = read(&dir.0).unwrap();
        assert_eq!((data.receipts.len(), data.uses[SAM].len()), (1, 1));
    }

    #[test]
    fn a_voided_id_is_never_taken_for() {
        let (_dir, village) = village("void");
        assert_eq!(got(&village, &void(1, Once::Cocoa), &sam(), NOW), (Word::Void, 0));
        // The original turns up late.
        assert_eq!(got(&village, &ask(1, Once::Cocoa), &sam(), NOW + 1), (Word::Void, 0));
        assert!(news(&village, SAM, NOW).out.is_empty());
        assert_eq!(news(&village, SAM, NOW).left["cocoa"], 1);
    }

    #[test]
    fn a_receipt_long_gone_voids_and_takes_nothing() {
        let (_dir, village) = village("trimmed");
        assert_eq!(got(&village, &ask(1, Once::Cocoa), &sam(), NOW).1, 80);
        let later = NOW + RECEIPT_SECS + 1;
        // Another asking tidies it away.
        got(&village, &ask(2, Once::Sparkler), &sam(), later);
        assert_eq!(got(&village, &void(1, Once::Cocoa), &sam(), later), (Word::Void, 0));
    }

    #[test]
    fn one_account_shares_its_limits_and_a_sign_in_keeps_the_receipt() {
        let (dir, village) = village("account");
        let desk = Sender { who: "1000001", pc: SAM, out_of_sight: false, here: vec![] };
        let laptop = Sender { pc: JO, ..desk.clone() };
        assert_eq!(got(&village, &ask(1, Once::Cocoa), &desk, NOW).0, Word::Ok);
        assert_eq!(got(&village, &ask(2, Once::Cocoa), &laptop, NOW).0, Word::Already);
        // Asked signed out, voided signed in (same PC), and the other way round.
        assert_eq!(got(&village, &ask(3, Once::Sparkler), &sam(), NOW).1, 20);
        assert_eq!(got(&village, &void(3, Once::Sparkler), &desk, NOW), (Word::Ok, 20));
        assert_eq!(got(&village, &void(1, Once::Cocoa), &Sender { pc: "c", ..desk.clone() }, NOW), (Word::Ok, 80));
        // The PC's things move into the account.
        village.rename(SAM, "1000001");
        let data = read(&dir.0).unwrap();
        assert!(!data.uses.contains_key(SAM) && data.uses["1000001"].len() == 2);
        assert!(data.receipts.iter().all(|r| r.who == "1000001"));
        assert_eq!(got(&village, &void(3, Once::Sparkler), &Sender { pc: "c", ..desk.clone() }, NOW), (Word::Ok, 20));
    }

    #[test]
    fn sixty_new_ids_a_day_from_one_friend() {
        let (_dir, village) = village("sixty");
        let morning = NOW / DAY * DAY;
        for n in 0..NEW_A_DAY as u32 {
            village.post(&ask(n, Once::Cocoa), &sam(), morning).unwrap();
        }
        assert_eq!(village.post(&ask(99, Once::Cocoa), &sam(), morning), Err(PostError::TooMany));
        assert_eq!(got(&village, &ask(5, Once::Cocoa), &sam(), morning).0, Word::Already, "an old one is still answered");
        assert_eq!(got(&village, &ask(99, Once::Cocoa), &sam(), morning + DAY).0, Word::Ok);
    }

    #[test]
    fn a_void_has_its_own_limit() {
        let (_dir, village) = village("voids");
        let morning = NOW / DAY * DAY;
        for n in 0..NEW_A_DAY as u32 {
            village.post(&ask(n, Once::Cocoa), &sam(), morning).unwrap();
        }
        // The day's purchases are used up, and voids still go through.
        for n in 0..VOIDS_A_DAY as u32 {
            assert_eq!(got(&village, &void(1000 + n, Once::Cocoa), &sam(), morning).0, Word::Void);
        }
        assert_eq!(village.post(&void(5000, Once::Cocoa), &sam(), morning), Err(PostError::TooMany));
        // And voids don't use up purchases.
        assert_eq!(got(&village, &ask(6000, Once::Sparkler), &sam(), morning + DAY).0, Word::Ok);
    }

    #[test]
    fn five_hundred_receipts_are_kept_of_each_friend() {
        let receipt = |n: u32, who: &str| Receipt { id: id(n), who: who.into(), pc: who.into(), act: Act::Use, thing: "cocoa".into(), taken: 0, word: Word::No, at: NOW };
        let mut data = Data::default();
        data.receipts.push(receipt(9000, JO));
        data.receipts.extend((0..RECEIPTS_EACH as u32 + 3).map(|n| receipt(n, SAM)));
        tidy(&mut data, NOW);
        let of = |who| data.receipts.iter().filter(|r| r.who == who).map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!((of(JO).len(), of(SAM).len()), (1, 500), "each their own");
        assert_eq!((of(SAM)[0].clone(), of(SAM)[499].clone()), (id(3), id(502)), "the newest");
    }

    #[test]
    fn a_file_without_its_pots_or_receipts_is_damaged() {
        let (dir, village) = village("empty");
        for damaged in ["{}", "[]", r#"{"pots": {}}"#, r#"{"receipts": []}"#] {
            fs::write(file(&dir.0), damaged).unwrap();
            assert_eq!(village.post(&ask(1, Once::Cocoa), &sam(), NOW), Err(PostError::Closed), "{damaged}");
            assert!(news(&village, SAM, NOW).closed);
            assert_eq!(fs::read_to_string(file(&dir.0)).unwrap(), damaged);
        }
        // No file is a new village, and what is written has both.
        fs::remove_file(file(&dir.0)).unwrap();
        assert_eq!(got(&village, &void(2, Once::Cocoa), &sam(), NOW).0, Word::Void);
        let written: serde_json::Value = serde_json::from_slice(&fs::read(file(&dir.0)).unwrap()).unwrap();
        assert!(written["pots"].is_object() && written["receipts"].is_array());
    }

    #[test]
    fn a_rename_with_nothing_to_move_neither_writes_nor_locks() {
        let (dir, village) = village("rename");
        got(&village, &chip_in(1, Project::Bell, 50), &sam(), NOW);
        let stamp = || (fs::read(file(&dir.0)).unwrap(), fs::metadata(file(&dir.0)).unwrap().modified().unwrap());
        let before = stamp();
        fs::remove_file(dir.0.join("village.lock")).unwrap();
        village.rename(JO, "account");
        assert!(stamp() == before && !dir.0.join("village.lock").exists());
        village.rename(SAM, JO);
        assert!(dir.0.join("village.lock").exists());
        assert_eq!(pot(&village, Project::Bell).who, [JO]);
        assert!(read(&dir.0).unwrap().receipts.iter().all(|r| r.who == JO));
    }

    #[test]
    fn a_write_that_fails_changes_nothing() {
        let (dir, village) = village("write");
        got(&village, &ask(1, Once::Sparkler), &sam(), NOW);
        let before = fs::read(file(&dir.0)).unwrap();
        fs::create_dir_all(dir.0.join("village.tmp")).unwrap();
        assert_eq!(village.post(&ask(2, Once::Cocoa), &sam(), NOW), Err(PostError::Closed));
        assert_eq!(fs::read(file(&dir.0)).unwrap(), before);
        assert_eq!((news(&village, SAM, NOW).out.len(), village.serial()), (1, 1));
        fs::remove_dir(dir.0.join("village.tmp")).unwrap();
        assert_eq!(got(&village, &ask(2, Once::Cocoa), &sam(), NOW).0, Word::Ok);
    }

    #[test]
    fn a_damaged_file_is_left_alone_and_the_village_is_closed() {
        let (dir, village) = village("damaged");
        fs::write(file(&dir.0), b"{\"pots\": {\"bell\": {\"in\": 90").unwrap();
        assert_eq!(village.post(&ask(1, Once::Cocoa), &sam(), NOW), Err(PostError::Closed));
        assert!(news(&village, SAM, NOW).closed);
        village.rename(SAM, JO);
        assert_eq!(fs::read(file(&dir.0)).unwrap(), b"{\"pots\": {\"bell\": {\"in\": 90");
        assert_eq!(village.serial(), 0);
    }

    fn chip_in(n: u32, project: Project, shells: u32) -> Ask {
        Ask { id: id(n), act: Act::Chip, thing: project.word().into(), shells: shells.into(), ends_in: 0, void: false }
    }

    fn named() -> People {
        let mut people = people();
        people.labels.insert(SAM.into(), "Sam Smith".into());
        people.labels.insert(JO.into(), "Jo".into());
        people
    }

    fn pot(village: &Village, project: Project) -> Kitty {
        read(&village.dir).unwrap().pots.get(project.word()).cloned().unwrap_or_default()
    }

    #[test]
    fn a_chip_is_ten_or_more_and_never_more_than_the_pot_needs() {
        let (_dir, village) = village("chip");
        let jo = Sender { who: JO, pc: JO, ..sam() };
        assert_eq!(got(&village, &chip_in(1, Project::Wish, 9), &sam(), NOW), (Word::No, 0));
        assert_eq!(got(&village, &chip_in(2, Project::Wish, 0), &sam(), NOW), (Word::No, 0));
        assert_eq!(got(&village, &Ask { thing: "moat".into(), ..chip_in(3, Project::Wish, 50) }, &sam(), NOW), (Word::No, 0));
        assert_eq!(got(&village, &chip_in(4, Project::Wish, 1494), &jo, NOW), (Word::Ok, 1494));
        assert_eq!(village.serial(), 0, "a chip rings nobody");
        // Six left: less than six is short, more takes six.
        assert_eq!(got(&village, &chip_in(5, Project::Wish, 5), &sam(), NOW), (Word::No, 0));
        assert_eq!(got(&village, &chip_in(6, Project::Wish, 100), &sam(), NOW + 1), (Word::Ok, 6));
        assert_eq!(village.serial(), 1, "a build does");
        let wish = pot(&village, Project::Wish);
        assert_eq!((wish.put, wish.who.as_slice(), wish.built_at), (1500, [JO.to_owned(), SAM.to_owned()].as_slice(), Some(NOW + 1)));
        // Built and full take nothing, and the day it was built stays.
        assert_eq!(got(&village, &chip_in(7, Project::Wish, 10), &sam(), NOW + 9), (Word::Full, 0));
        assert_eq!(pot(&village, Project::Wish), wish);
        assert_eq!(news(&village, SAM, NOW).built, [Project::Wish]);
    }

    #[test]
    fn many_at_once_fill_a_pot_exactly() {
        let (dir, village) = village("race");
        // Two servers on the same folder, many friends at each.
        let other = Village::open(&dir.0);
        let taken: u32 = std::thread::scope(|s| {
            let threads: Vec<_> = (0..24u32)
                .map(|t| {
                    let village = if t % 2 == 0 { &village } else { &other };
                    s.spawn(move || {
                        let who = format!("{t:032x}");
                        let sender = Sender { who: &who, pc: &who, out_of_sight: false, here: vec![] };
                        (0..4).map(|n| got(village, &chip_in(t * 10 + n, Project::Wish, 37), &sender, NOW).1).sum::<u32>()
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).sum()
        });
        let wish = pot(&village, Project::Wish);
        assert_eq!((taken, wish.put, wish.built_at), (1500, 1500, Some(NOW)));
        let data = read(&dir.0).unwrap();
        assert_eq!(data.receipts.iter().map(|r| r.taken).sum::<u32>(), 1500);
        assert_eq!(village.serial(), 1);
    }

    #[test]
    fn the_same_chip_twice_pays_once() {
        let (dir, village) = village("chip-once");
        for _ in 0..3 {
            assert_eq!(got(&village, &chip_in(1, Project::Bell, 100), &sam(), NOW), (Word::Ok, 100));
        }
        let again = Village::open(&dir.0);
        assert_eq!(got(&again, &Ask { void: true, ..chip_in(1, Project::Bell, 100) }, &sam(), NOW + 5), (Word::Ok, 100), "a void is told what was taken");
        assert_eq!(pot(&village, Project::Bell).put, 100);
        // Voided first: the late original takes nothing.
        assert_eq!(got(&village, &Ask { void: true, ..chip_in(2, Project::Bell, 50) }, &sam(), NOW), (Word::Void, 0));
        assert_eq!(got(&village, &chip_in(2, Project::Bell, 50), &sam(), NOW + 1), (Word::Void, 0));
        assert_eq!(pot(&village, Project::Bell).put, 100);
    }

    #[test]
    fn a_damaged_file_takes_no_chip_and_stays_as_it_is() {
        let (dir, village) = village("chip-damaged");
        for damaged in [b"{\"pots\": {\"bell\": {\"in\": 90".as_slice(), b"", b"{\"pots\": {\"bell\": {\"in\": -4}}}"] {
            fs::write(file(&dir.0), damaged).unwrap();
            assert_eq!(village.post(&chip_in(1, Project::Bell, 100), &sam(), NOW), Err(PostError::Closed));
            assert!(news(&village, SAM, NOW).closed);
            assert_eq!(board(&dir.0, &named()), Err(Unreadable));
            assert_eq!(fs::read(file(&dir.0)).unwrap(), damaged);
        }
    }

    /// Every number and every field name anywhere in `value`.
    fn walk(value: &serde_json::Value, numbers: &mut Vec<u64>, fields: &mut BTreeSet<String>) {
        match value {
            serde_json::Value::Number(n) => numbers.extend(n.as_u64()),
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, numbers, fields)),
            serde_json::Value::Object(map) => map.iter().for_each(|(k, v)| {
                fields.insert(k.clone());
                walk(v, numbers, fields);
            }),
            _ => {}
        }
    }

    #[test]
    fn no_answer_says_who_gave_how_much() {
        let (dir, village) = village("amounts");
        got(&village, &chip_in(1, Project::Bell, 1111), &sam(), NOW);
        let jo = Sender { who: JO, pc: JO, ..sam() };
        let reply = village.post(&chip_in(2, Project::Bell, 777), &jo, NOW).unwrap();
        let reply = Reply { village: Some(village.news(JO, &[SAM.to_owned(), JO.to_owned()].into(), &named(), NOW)), ..reply };
        let lineup = serde_json::to_value(news(&village, SAM, NOW)).unwrap();
        for value in [serde_json::to_value(&reply).unwrap(), lineup.clone()] {
            let pot = &value.pointer("/village/pots/bell").or_else(|| value.pointer("/pots/bell")).unwrap().as_object().unwrap();
            assert_eq!(pot.keys().collect::<Vec<_>>(), ["in", "names"]);
            assert_eq!(pot["in"], 1888);
            let (mut numbers, mut fields) = (Vec::new(), BTreeSet::new());
            walk(&value, &mut numbers, &mut fields);
            assert!(!numbers.contains(&1111), "{value}");
            assert!(["receipts", "who", "pc"].iter().all(|f| !fields.contains(*f)), "{value}");
            let text = value.to_string();
            assert!(!text.contains(SAM) && !text.contains(JO), "{text}");
        }
        // The asker is told what was taken from them, and only that.
        assert_eq!(serde_json::to_value(&reply).unwrap()["taken"], 777);
        assert!(!lineup.to_string().contains("777") && !lineup.to_string().contains("taken"));
        // First names, those with a card only, in the order of first chip.
        let names = |shown: &[&str]| village.news(JO, &shown.iter().map(|s| (*s).to_owned()).collect(), &named(), NOW).pots["bell"].names.clone();
        assert_eq!(names(&[JO, SAM]), ["Sam", "Jo"]);
        assert_eq!(names(&[JO]), ["Jo"]);
        // The pot keeps no amounts either.
        let kept: serde_json::Value = serde_json::from_slice(&fs::read(file(&dir.0)).unwrap()).unwrap();
        assert_eq!(kept["pots"]["bell"].as_object().unwrap().keys().collect::<Vec<_>>(), ["built_at", "in", "who"]);
        let line = board(&dir.0, &named()).unwrap().into_iter().find(|l| l.project == Project::Bell).unwrap();
        assert_eq!(line, PotLine { project: Project::Bell, put: 1888, names: vec!["Sam".into(), "Jo".into()], built: false });
    }

    #[test]
    fn a_buddy_wipe_keeps_the_pots() {
        let (dir, village) = village("chip-wipe");
        got(&village, &chip_in(1, Project::Wish, 1500), &sam(), NOW);
        got(&village, &chip_in(2, Project::Bell, 40), &sam(), NOW);
        let before = fs::read(file(&dir.0)).unwrap();
        for everything in [false, true] {
            crate::buddies::wipe(&dir.0, everything, NOW).unwrap();
        }
        assert_eq!(fs::read(file(&dir.0)).unwrap(), before);
        let news = news(&village, JO, NOW);
        assert_eq!((news.built.as_slice(), news.pots["bell"].put), ([Project::Wish].as_slice(), 40));
    }

    #[test]
    fn pots_are_read_and_shown_without_amounts_per_friend() {
        let (dir, village) = village("pots");
        fs::write(file(&dir.0), format!(r#"{{"pots": {{"bell": {{"in": 3000, "who": ["{SAM}", "gone"], "built_at": 5}}, "walrus": {{"in": 10}}}}, "receipts": []}}"#)).unwrap();
        let mut people = people();
        people.labels.insert(SAM.into(), "Sam".into());
        let news = village.news(JO, &[SAM.to_owned()].into(), &people, NOW);
        assert_eq!((news.built.as_slice(), news.pots["bell"].put, news.pots["bell"].names.clone()), ([Project::Bell].as_slice(), 3000, vec!["Sam".to_owned()]));
        assert_eq!(news.pots["walrus"].put, 10);
    }

    fn give(n: u32, goal: Goal) -> Ask {
        Ask { id: id(n), act: Act::Share, thing: goal.word().into(), shells: 500u32.into(), ends_in: 0, void: false }
    }

    fn around(n: u32) -> Vec<(String, u64)> {
        (0..n).map(|i| (format!("friend{i}"), NOW)).collect()
    }

    #[test]
    fn a_share_counts_once_and_ten_each() {
        let (dir, village) = village("shares");
        let jo = Sender { who: JO, pc: JO, ..sam() };
        assert_eq!(got(&village, &give(1, Goal::Harbour), &sam(), NOW), (Word::No, 0), "none picked");
        assert!(pick_goal(&dir.0, Goal::Lighthouse, &around(20)).unwrap());
        assert_eq!(got(&village, &give(2, Goal::Harbour), &sam(), NOW), (Word::No, 0), "not that one");
        for n in 10..20 {
            assert_eq!(got(&village, &give(n, Goal::Lighthouse), &sam(), NOW), (Word::Ok, 1));
        }
        assert_eq!(got(&village, &give(20, Goal::Lighthouse), &sam(), NOW), (Word::Already, 0));
        // The same id again, and its void, are told the same and add nothing.
        assert_eq!(got(&village, &give(10, Goal::Lighthouse), &sam(), NOW), (Word::Ok, 1));
        assert_eq!(got(&village, &Ask { void: true, ..give(10, Goal::Lighthouse) }, &sam(), NOW), (Word::Ok, 1));
        assert_eq!(got(&village, &give(30, Goal::Lighthouse), &jo, NOW), (Word::Ok, 1));
        let seen = news(&village, JO, NOW).goal.unwrap();
        // Twenty around, and Sam and Jo who gave.
        assert_eq!((seen.given, seen.needed, seen.mine), (11, 110, 1));
        // Started: it can't be swapped away.
        assert!(!pick_goal(&dir.0, Goal::Harbour, &[]).unwrap());
    }

    #[test]
    fn a_full_goal_stands_and_takes_no_more() {
        let (dir, village) = village("full-goal");
        assert!(pick_goal(&dir.0, Goal::Lighthouse, &[(SAM.to_owned(), NOW), (JO.to_owned(), NOW)]).unwrap());
        for n in 1..=10 {
            assert_eq!(got(&village, &give(n, Goal::Lighthouse), &sam(), NOW), (Word::Ok, 1));
        }
        let jo = Sender { who: JO, pc: JO, ..sam() };
        assert_eq!(got(&village, &give(11, Goal::Lighthouse), &jo, NOW), (Word::Full, 0));
        let mine = |who| news(&village, who, NOW).raised;
        assert_eq!(mine(SAM), [Raised { goal: "lighthouse".into(), mine: true }]);
        assert_eq!(mine(JO), [Raised { goal: "lighthouse".into(), mine: false }]);
        assert!(news(&village, SAM, NOW).goal.is_none());
        assert!(!pick_goal(&dir.0, Goal::Lighthouse, &[]).unwrap(), "it stands already");
        assert!(pick_goal(&dir.0, Goal::Harbour, &[]).unwrap());
    }

    #[test]
    fn only_a_real_absence_shrinks_a_goal() {
        let (dir, village) = village("shrink");
        assert!(pick_goal(&dir.0, Goal::LongTable, &around(3)).unwrap());
        for n in 1..=6 {
            assert_eq!(got(&village, &give(n, Goal::LongTable), &sam(), NOW).0, Word::Ok);
        }
        // A buddy wipe or an unreadable lineup: nobody is reported.
        village.settle_goal(&[], NOW);
        assert_eq!(news(&village, SAM, NOW).goal.unwrap().needed, 20);
        // Two weeks on, only Sam has been back.
        let later = NOW + ACTIVE_SECS + 1;
        village.settle_goal(&[(SAM.to_owned(), later)], later);
        assert_eq!(news(&village, SAM, later).raised.len(), 1);
        // Signing in keeps the keepsake.
        village.rename(SAM, "1000001");
        assert!(news(&village, "1000001", later).raised[0].mine);
    }
}

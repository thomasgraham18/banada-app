//! `igloo.json` in the app's data folder: shells, treats, what was bought,
//! the Nights and the hand on the blackjack table.
//!
//! The first line is a seal over the rest (`banada_core::seal`). A file whose
//! seal is wrong still counts: it only gets a note that somebody edited it,
//! since there is nobody to cheat but yourself. A file that can't be read at
//! all is set aside, never deleted, like the settings, and the copy of the
//! last one that loaded (`igloo.json.good`) takes its place.
//!
//! Saves are numbered and written in the background; `settled` says whether
//! everything up to now is on disk. The blackjack table shows no new card
//! before that, so quitting never undoes a hand.

use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use banada_core::{
    buddy::{Glow, NightBest},
    fair::{Broken, Promise, Proof},
    rare::Rare,
    ranks::Envelope,
    seal::seal,
    stats::Stats,
    shells::Shells,
};
use banada_ui::Item;
use banada_ui::{camos::Camo, chip_sets::ChipSet, decks::Deck};
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};

use super::{
    blackjack::Table,
    bricks::BrickSave,
    by_book::ByBook,
    holdem::PokerSave,
    finishes::{self, Finishes},
    levels::Rank,
    pulse::world::Run,
    stats::Counted,
    village::VillageSave,
    yard,
    visits::{Entry, Guest},
};
use crate::services::{account::patiently, local_date, notify::Level, year};

const FILE: &str = "igloo.json";
/// The file as it was the last time it loaded.
const GOOD: &str = "igloo.json.good";

/// What was already given today, by Banada's own day counter
/// (`BuddySave::days`): turning the PC's clock back doesn't make it new.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Today {
    /// The shells for opening Banada.
    pub opened: bool,
    /// Shells from clearing Nights again.
    pub replays: u32,
    /// Sardines from Snow Run.
    pub sardines: u32,
    /// Mr. Walrus's treat.
    pub walrus: bool,
    /// Brick by Brick: the first haul or tap was paid.
    pub brick_first: bool,
    /// The day's order was paid.
    pub brick_order: bool,
    /// A game against buddies was paid.
    pub solo_game: bool,
    /// The fishing hut was asked for its sardine.
    pub brick_hut: bool,
    /// Seconds of away work paid.
    pub away: u64,
    /// Loads of the day's order delivered, and bricks towards the next.
    pub loads: u32,
    /// A new name in the file: an older Banada reads `load_made` as a small
    /// number and would set the whole file aside over a large one.
    #[serde(rename = "order_made", alias = "load_made")]
    pub load_made: Shells,
    /// A visitor was waved at.
    pub waved: bool,
    /// Use-once village things used, by their word.
    pub used: BTreeMap<String, u8>,
    /// The wishing hole has had its toss.
    pub wished: bool,
    /// Bonuses of the friends' table.
    pub table_bonuses: u32,
    /// Today's first solo game of Igloo Hold'em was counted.
    pub poker_solo: bool,
    /// Shells won and lost at Igloo 21 today, once a hand has been played
    /// for shells.
    pub table_net: Option<i64>,
    /// The same in shells, won and lost apart. `table_net` is no longer
    /// written.
    pub table_played: bool,
    pub table_won: Shells,
    pub table_lost: Shells,
    /// Shells won from friends' pots, over the stakes. A loss takes nothing off
    /// (`economy::pot::room_left`).
    pub pot_won: Shells,
    /// Igloo 21 hands paid for being played by the book, and what they paid
    /// (`by_book`).
    pub book_hands: u32,
    pub book_shells: Shells,
}

/// The shells put down on one round of the friends' table, out of the purse
/// until the site says how it ended. A bet for fun holds none.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    pub round: u64,
    /// In chips, as the site counts them.
    pub shells: u32,
    /// Shells a chip (`blackjack::in_shells`).
    pub unit: Shells,
    /// Half chips put down on top (insurance on an odd bet).
    #[serde(default)]
    pub halves: u32,
}

impl Held {
    /// What is out of the purse.
    pub fn out(&self) -> Shells {
        banada_core::blackjack::in_shells(self.shells.into(), self.unit) + banada_core::blackjack::half_chip(self.unit).times(self.halves.into())
    }
}

/// What a given-up round moved when the site told its ending after all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Late {
    /// Paid: the winnings, and the table's bonus.
    pub won: Shells,
    /// Taken: what the round lost.
    pub lost: Shells,
}

/// The checked proofs that are kept.
pub const PROOFS: usize = 5;

/// A checked round of the friends' table, so it can be looked at again.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Kept {
    pub proof: Proof,
    pub promise: Promise,
    pub broken: Option<Broken>,
    /// Seconds since 1970.
    pub at: u64,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NightSave {
    /// How far the best run came, in percent.
    pub best: u32,
    pub attempts: u32,
    pub cleared: bool,
    /// The hidden pearls brought home.
    pub pearls: [bool; 3],
    /// Cleared with every hop on the beat.
    pub aurora: bool,
    /// The best run's inputs: enough to play it back exactly.
    pub run: Option<Run>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IglooSave {
    pub shells: Shells,
    /// The Old Walrus's shells still in the purse: they can't buy a seat
    /// among friends (`economy::pot::can_pay`). Spending takes them along.
    #[serde(deserialize_with = "count")]
    pub helped: u32,
    pub sardines: u32,
    pub salmon: u32,
    pub jellies: u32,
    /// The day `today` is about.
    pub day: u32,
    pub today: Today,
    /// Fish towards the next sardine.
    pub fish: u32,
    /// Treats fed so far (a salmon counts as three).
    pub jar: u32,
    /// The week `fed` and `bonus` are about, counted from 1.
    pub week: u32,
    pub fed: u32,
    /// This week's bonus day was given.
    pub bonus: bool,
    /// Its favourite food was found.
    pub favourite_known: bool,
    /// Growing up paid out for this many stages.
    pub stages_paid: u32,
    /// The newest day whose hands of the day paid their shells.
    pub hands_paid: u32,
    pub held: Option<Held>,
    /// Shells a chip for the hand on the solo Igloo 21 table.
    pub table_unit: Shells,
    /// Shells a chip at the last bet for shells, alone or with friends: what
    /// the next one's worth is kept to while the purse hardly moves.
    pub last_chip: Shells,
    /// Igloo 21 by the book, and its little pay.
    #[serde(deserialize_with = "lenient")]
    pub by_book: ByBook,
    /// The last round of the friends' table that was settled here.
    pub last_paid: u64,
    /// Rounds whose bet came back because the site was silent, the newest
    /// last. Their ending is still owed or due if the site tells it after all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gave_up: Vec<Held>,
    /// What rounds settled late moved, until the player has been told.
    #[serde(skip)]
    pub late: Vec<Late>,
    /// Game Night's and the game room's dues paid here, the newest last.
    pub room_paid: Vec<u64>,
    #[serde(deserialize_with = "known")]
    pub owned: Vec<Item>,
    /// The bought things standing by the igloo, or in use in a game.
    #[serde(deserialize_with = "known")]
    pub out: Vec<Item>,
    /// What is theirs from the owner's own stall (`games::stall`).
    #[serde(deserialize_with = "super::stall::readable")]
    pub bought: Vec<super::stall::Bought>,
    /// The card decks bought, and the one in use (`None`: the plain cards).
    #[serde(with = "super::decks::words")]
    pub decks: Vec<Deck>,
    #[serde(with = "super::decks::word")]
    pub deck: Option<Deck>,
    /// The chip sets bought, and the one in use (`None`: the plain chips).
    #[serde(with = "super::decks::set_words")]
    pub chip_sets: Vec<ChipSet>,
    #[serde(with = "super::decks::set_word")]
    pub chip_set: Option<ChipSet>,
    /// The prestige camos on the cards and on the chips (`games::camos`).
    #[serde(with = "super::camos::word", skip_serializing_if = "Option::is_none")]
    pub card_camo: Option<Camo>,
    #[serde(with = "super::camos::word", skip_serializing_if = "Option::is_none")]
    pub chip_camo: Option<Camo>,
    /// The floe's colour, once those are bought.
    #[serde(deserialize_with = "banada_core::buddy::or_default")]
    pub floe: Option<Glow>,
    pub nights: Vec<NightSave>,
    /// The account whose rides these are (`Settings::buddy_of`), once one has
    /// been signed in: another player on this PC doesn't show them as theirs.
    pub rides_of: String,
    pub muted: bool,
    pub table: Table,
    /// The owner's gifts already put in (`Gift::id`), newest last, so none
    /// counts twice (`gift::apply`).
    pub gifts: Vec<String>,
    /// The visits already put in (`Visit::id`), newest last (`visits::apply`).
    pub visits: Vec<String>,
    /// When the treats of the last seven days were sent along.
    pub treats_sent: Vec<u64>,
    /// What the buddy has to tell about its last outing, until it has.
    pub home_line: Option<String>,
    /// Visitors by the igloo: the first stands there, the others wait.
    #[serde(deserialize_with = "known")]
    pub guests: Vec<Guest>,
    /// Who came over, oldest first.
    #[serde(deserialize_with = "known")]
    pub guestbook: Vec<Entry>,
    /// The friends whose buddies came, and the friends this one went to, by
    /// lineup key: for the two visiting hats.
    pub hosted: Vec<String>,
    pub visited: Vec<String>,
    /// Brick by Brick.
    pub bricks: BrickSave,
    /// Level and prestige.
    pub rank: Rank,
    /// The envelope opened as a Master (`levels::open_envelope`).
    #[serde(deserialize_with = "banada_core::buddy::or_default", skip_serializing_if = "Option::is_none")]
    pub envelope: Option<Envelope>,
    /// Igloo Hold'em.
    pub poker: PokerSave,
    #[serde(deserialize_with = "lenient")]
    pub plinko: super::plinko::PlinkoSave,
    /// The village decorations on Home.
    pub village: VillageSave,
    /// The finishes bought for things by the igloo and in the village.
    #[serde(deserialize_with = "finishes::lenient", skip_serializing_if = "Finishes::is_empty")]
    pub finishes: Finishes,
    /// Where Arrange moved things in the yard to.
    #[serde(deserialize_with = "yard::lenient", skip_serializing_if = "yard::Places::is_empty")]
    pub places: yard::Places,
    /// Sardines from the fishing hut in `week`.
    pub hut_sardines: u32,
    /// The file was changed outside Banada at some point.
    pub edited: bool,
    /// The day each monthly Snow Market thing came.
    #[serde(deserialize_with = "known")]
    pub got_on: Vec<(Item, String)>,
    /// What this PC has counted of the games played on it (`games::stats`).
    /// One that can't be read starts over, and nothing else with it.
    #[serde(deserialize_with = "lenient")]
    pub stats: Stats,
    #[serde(deserialize_with = "lenient")]
    pub counted: Counted,
    /// The last rounds checked at the friends' table, newest last. They stay
    /// like `stats`.
    #[serde(deserialize_with = "readable")]
    pub proofs: Vec<Kept>,
    /// The little book: how often each rare hand of Igloo 21 was found, by
    /// `Rare::word`. A newer Banada's words are kept as they are. It stays
    /// like `stats`.
    #[serde(deserialize_with = "tallies", skip_serializing_if = "BTreeMap::is_empty")]
    pub rare_hands: BTreeMap<String, u32>,
}

impl IglooSave {
    /// Every shell that is the player's: the purse, a bet at the friends'
    /// table (`held`), a seat at Hold'em's (`PokerSave::hold`) and what is set aside for the village while the site is
    /// asked (`VillageSave::pending`). Each hold is settled by its own answer.
    pub fn total(&self) -> Shells {
        let held = self.held.map_or(Shells::ZERO, |h| h.out());
        let seat = self.poker.hold.map_or(Shells::ZERO, |h| h.put());
        self.shown() + held + seat
    }

    /// What the purse shows, here and to the owner: the shells, with what is
    /// set aside for the village (not spent until the site says so). A bet at
    /// the friends' table has left the purse, as on main.
    pub fn shown(&self) -> Shells {
        self.shells + self.village.pending.as_ref().map_or(Shells::ZERO, |p| p.held)
    }

    pub fn uses(&self, item: Item) -> bool {
        if item.is_dome_light() {
            return self.dome_light() == Some(item);
        }
        if item.is_frame() {
            return self.frame() == Some(item);
        }
        self.owned.contains(&item) && self.out.contains(&item)
    }

    /// The lights over the dome: the set put out last, should a file have
    /// more than one out.
    pub fn dome_light(&self) -> Option<Item> {
        self.out.iter().rev().copied().find(|i| i.is_dome_light() && self.owned.contains(i))
    }

    /// The frame around the buddy's name: the one put on last.
    pub fn frame(&self) -> Option<Item> {
        self.out.iter().rev().copied().find(|i| i.is_frame() && self.owned.contains(i))
    }

    /// The rides `account` may show as its own: the first account signed in
    /// on this PC claims them. Nobody signed in: they go with the PC.
    pub fn claim_rides(&mut self, account: &str) -> Vec<NightBest> {
        if self.rides_of.is_empty() {
            account.clone_into(&mut self.rides_of);
        }
        if self.rides_of == account { self.pulse_bests() } else { Vec::new() }
    }

    /// What this PC knows of Polar Pulse, as friends see it (`Card::pulse`).
    pub fn pulse_bests(&self) -> Vec<NightBest> {
        let mut bests: Vec<NightBest> = self
            .nights
            .iter()
            .map(|n| NightBest {
                aurora: n.aurora,
                percent: if n.cleared { 100 } else { n.best.min(100) as u8 },
                pearls: n.pearls.iter().filter(|p| **p).count() as u8,
            })
            .collect();
        while bests.last() == Some(&NightBest::default()) {
            bests.pop();
        }
        bests
    }

    /// How often this rare hand was found.
    pub fn found(&self, rare: Rare) -> u32 {
        self.rare_hands.get(rare.word()).copied().unwrap_or(0)
    }

    pub fn night(&self, i: usize) -> NightSave {
        self.nights.get(i).cloned().unwrap_or_default()
    }

    pub fn night_mut(&mut self, i: usize) -> &mut NightSave {
        if self.nights.len() <= i {
            self.nights.resize(i + 1, NightSave::default());
        }
        &mut self.nights[i]
    }
}

/// A count, or 0 for something this version can't read.
fn count<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_u64().map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)))
}

/// The default for something this version can't read.
fn lenient<'de, T: DeserializeOwned + Default, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// The counts that can be read, each by itself.
fn tallies<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, u32>, D::Error> {
    let all: BTreeMap<String, serde_json::Value> = lenient(d)?;
    Ok(all.into_iter().filter_map(|(word, n)| Some((word, u32::try_from(n.as_u64()?).ok()?))).collect())
}

/// The entries this version can read, of a list or of anything else.
fn readable<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Kept>, D::Error> {
    let all: Vec<serde_json::Value> = lenient(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

/// A list without the things a newer Banada added.
pub(super) fn known<'de, T: DeserializeOwned, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<serde_json::Value>::deserialize(d)?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

pub(super) fn to_bytes(save: &IglooSave, install_id: &str) -> Vec<u8> {
    // Plain data: this can't fail.
    let body = serde_json::to_vec_pretty(save).unwrap_or_default();
    let mut out = seal("banada-igloo", install_id, &body).into_bytes();
    out.push(b'\n');
    out.extend(body);
    out
}

pub(super) fn from_bytes(bytes: &[u8], install_id: &str) -> Option<IglooSave> {
    let cut = bytes.iter().position(|b| *b == b'\n')?;
    let (first, body) = (&bytes[..cut], &bytes[cut + 1..]);
    let mut save: IglooSave = serde_json::from_slice(body).ok()?;
    save.edited |= first != seal("banada-igloo", install_id, body).as_bytes();
    save.shells += super::village::orphaned_hold(&save, body);
    super::bricks::from_bricks(&mut save);
    save.bricks.settle_guest_star();
    if !save.table.is_sound() {
        save.table = Table::default();
    }
    Some(save)
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.tmp"));
    let mut file = patiently(|| fs::File::create(&tmp))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    patiently(|| fs::rename(&tmp, dir.join(name)))
}

/// What `Igloo::open` found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Loaded {
    /// The save, or none yet.
    Fine,
    /// The file couldn't be read, so it was set aside and the last good copy
    /// is used.
    RestoredFromCopy,
    /// No good copy either: the file was set aside here.
    StartedEmptyDamagedKept(PathBuf),
    /// Locked or no permission: nothing is saved this time.
    CouldNotRead,
}

impl Loaded {
    /// What the player is told about it.
    pub fn note(&self) -> Option<(Level, &'static str, String)> {
        match self {
            Loaded::Fine => None,
            Loaded::RestoredFromCopy => Some((
                Level::Info,
                "Your igloo was restored",
                "Your igloo's save couldn't be read, so it was set aside and the last good copy is used. The newest changes may be missing.".into(),
            )),
            Loaded::StartedEmptyDamagedKept(aside) => Some((
                Level::Info,
                "Your igloo was reset",
                format!(
                    "Your igloo's save couldn't be read, so it was set aside and you're starting afresh. The old one is kept in Banada's data folder as {}.",
                    aside.file_name().unwrap_or_default().to_string_lossy()
                ),
            )),
            Loaded::CouldNotRead => Some((
                Level::Error,
                "Your igloo couldn't be opened",
                "Banada couldn't read your igloo's save, so progress this time will not be saved. Close Banada and open it again to retry.".into(),
            )),
        }
    }
}

/// The save in `dir`, keeping a copy of one that loads for the day one doesn't.
fn load(dir: &Path, install_id: &str) -> (IglooSave, Loaded) {
    let (path, good) = (dir.join(FILE), dir.join(GOOD));
    let failed = (IglooSave::default(), Loaded::CouldNotRead);
    let bytes = match patiently(|| fs::read(&path)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return (IglooSave::default(), Loaded::Fine),
        // Don't save over it.
        Err(_) => return failed,
    };
    if let Some(save) = from_bytes(&bytes, install_id) {
        if fs::read(&good).ok().as_ref() != Some(&bytes) {
            let _ = write(dir, GOOD, &bytes);
        }
        return (save, Loaded::Fine);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let aside = dir.join(format!("{FILE}.damaged-{now}"));
    let copy = patiently(|| fs::read(&good)).ok().and_then(|bytes| Some((from_bytes(&bytes, install_id)?, bytes)));
    match copy {
        // Copied aside and then written over: without an `igloo.json` the next
        // start would take this for the first one.
        Some((save, bytes)) => match patiently(|| fs::copy(&path, &aside)).and_then(|_| write(dir, FILE, &bytes)) {
            Ok(()) => (save, Loaded::RestoredFromCopy),
            Err(_) => failed,
        },
        None => match patiently(|| fs::rename(&path, &aside)) {
            Ok(()) => (IglooSave::default(), Loaded::StartedEmptyDamagedKept(aside)),
            Err(_) => failed,
        },
    }
}

type Saves = Sender<(u64, Vec<u8>)>;

pub struct Igloo {
    save: IglooSave,
    loaded: Loaded,
    install_id: String,
    /// The number of the newest save, and of the newest one written.
    made: u64,
    written: u64,
    /// When it was last handed over to be written, and whether what came in
    /// since still has to be.
    sent: Option<Instant>,
    unsent: bool,
    /// The pause it still has to be written after.
    pause: Duration,
    saver: Option<(Saves, JoinHandle<()>)>,
    done: Receiver<(u64, bool)>,
    failed: bool,
    /// The newest save that was tried didn't work.
    unkept: bool,
    /// When that was.
    failed_at: Instant,
    /// What changes meant for the year's count, until `App::poll` takes it.
    year: Vec<year::Note>,
    /// The day's shells not handed over yet: the village earns every second,
    /// and the year's file isn't written that often.
    shells_due: Option<year::Note>,
    /// When shells were last handed over.
    shells_told: Option<Instant>,
}

/// How often the village's earnings go to the year's count.
const TELL_SHELLS: Duration = Duration::from_secs(60);

impl Igloo {
    /// Load it from the data folder (`None`: nothing is kept).
    pub fn open(dir: Option<PathBuf>, install_id: &str) -> Self {
        let (save, loaded) = dir.as_deref().map_or_else(|| (IglooSave::default(), Loaded::Fine), |d| load(d, install_id));
        let keep = dir.filter(|_| loaded != Loaded::CouldNotRead);
        let (done_tx, done) = mpsc::channel();
        let saver = keep.and_then(|dir| spawn_saver(dir, done_tx));
        Igloo { save, loaded, install_id: install_id.to_owned(), made: 0, written: 0, sent: None, unsent: false, pause: Duration::ZERO, saver, done, failed: false, unkept: false, failed_at: Instant::now(), year: Vec::new(), shells_due: None, shells_told: None }
    }

    pub fn loaded(&self) -> &Loaded {
        &self.loaded
    }

    pub fn get(&self) -> &IglooSave {
        &self.save
    }

    /// Change it and save it, if anything changed.
    pub fn update<R>(&mut self, change: impl FnOnce(&mut IglooSave) -> R) -> R {
        let (result, changed) = self.change(change);
        if changed {
            self.send();
        }
        result
    }

    /// `update` for what comes in all the time and is made up for if Banada
    /// stops at once (the village's work, by `BrickSave::last`): written every
    /// `pause` at most, or with the next `update`. `write_due` writes the rest
    /// when nothing comes in any more.
    pub fn update_often<R>(&mut self, pause: Duration, change: impl FnOnce(&mut IglooSave) -> R) -> R {
        let (result, changed) = self.change(change);
        self.unsent |= changed;
        if self.unsent && self.sent.is_none_or(|at| at.elapsed() >= pause) {
            self.send();
        }
        self.pause = pause;
        result
    }

    /// Every frame: what `update_often` held back is written once its pause is
    /// over. Returns how long that still is, if anything waits.
    pub fn write_due(&mut self) -> Option<Duration> {
        let left = self.pause.saturating_sub(self.sent.map_or(Duration::MAX, |at| at.elapsed()));
        if self.unsent && left.is_zero() {
            self.send();
        }
        self.unsent.then_some(left)
    }

    /// Change it. Was anything changed?
    fn change<R>(&mut self, change: impl FnOnce(&mut IglooSave) -> R) -> (R, bool) {
        let before = self.save.clone();
        let result = change(&mut self.save);
        // Shells spent take the Walrus's help with them. Not during a solo
        // hand, whose bet is out of the purse only until it ends.
        if !self.save.table.playing() {
            self.save.helped = self.save.helped.min(self.save.total().up_to_u32());
        }
        let changed = self.save != before;
        if changed {
            let events = year::igloo_events(&before, &self.save);
            if !events.is_empty() {
                let day = local_date();
                for event in events {
                    self.note(&day, event);
                }
            }
        }
        (result, changed)
    }

    fn note(&mut self, day: &str, event: year::Event) {
        let year::Event::Shells { earned, spent } = event else {
            self.year.push(year::Note { day: day.to_owned(), event });
            return;
        };
        match &mut self.shells_due {
            Some(year::Note { day: of, event: year::Event::Shells { earned: e, spent: s } }) if of == day => {
                *e += earned;
                *s += spent;
            }
            due => self.year.extend(due.replace(year::Note { day: day.to_owned(), event })),
        }
    }

    /// The owner's buddy wipe: what belonged to the old buddy goes, and with
    /// `everything` all the rest too. Not a change the year's count hears of.
    pub fn wipe(&mut self, everything: bool) {
        let save = &self.save;
        // What was already put in stays known, so nothing counts twice.
        let mut new = IglooSave { gifts: save.gifts.clone(), visits: save.visits.clone(), hands_paid: save.hands_paid, last_paid: save.last_paid, room_paid: save.room_paid.clone(), stats: save.stats.clone(), counted: save.counted.clone(), proofs: save.proofs.clone(), rare_hands: save.rare_hands.clone(), muted: save.muted, edited: save.edited, ..IglooSave::default() };
        // What the village built is everybody's: it stays.
        new.village.built = save.village.built.clone();
        new.village.raised = save.village.raised.clone();
        new.village.keepsakes = save.village.keepsakes.clone();
        new.poker = save.poker.after_wipe(everything);
        if !everything {
            new = IglooSave {
                village: save.village.clone(),
                finishes: save.finishes.clone(),
                places: save.places.clone(),
                shells: save.shells,
                helped: save.helped,
                sardines: save.sardines,
                salmon: save.salmon,
                jellies: save.jellies,
                fish: save.fish,
                owned: save.owned.clone(),
                out: save.out.clone(),
                bought: save.bought.clone(),
                got_on: save.got_on.clone(),
                floe: save.floe,
                nights: save.nights.clone(),
                rides_of: save.rides_of.clone(),
                table: save.table.clone(),
                table_unit: save.table_unit,
                last_chip: save.last_chip,
                plinko: save.plinko.clone(),
                by_book: save.by_book.clone(),
                held: save.held,
                gave_up: save.gave_up.clone(),
                bricks: save.bricks.clone(),
                rank: save.rank,
                envelope: save.envelope,
                ..new
            };
        }
        // Day and week counts start over with the new buddy's days.
        self.save = new;
        self.send();
    }

    /// What is there, as the file has it (for the copy kept before a wipe).
    pub fn bytes(&self) -> Vec<u8> {
        to_bytes(&self.save, &self.install_id)
    }

    fn send(&mut self) {
        (self.sent, self.unsent) = (Some(Instant::now()), false);
        if let Some((tx, _)) = &self.saver {
            self.made += 1;
            let _ = tx.send((self.made, to_bytes(&self.save, &self.install_id)));
        }
    }

    pub fn take_notes(&mut self) -> Vec<year::Note> {
        if self.shells_told.is_none_or(|at| at.elapsed() >= TELL_SHELLS) {
            self.hand_over_shells();
        }
        std::mem::take(&mut self.year)
    }

    /// The next `take_notes` has the shells too (before Banada closes).
    pub fn hand_over_shells(&mut self) {
        if let Some(note) = self.shells_due.take() {
            self.shells_told = Some(Instant::now());
            self.year.push(note);
        }
    }

    /// Is everything up to now on disk? A save that failed counts too (the
    /// player is told once): a full disk shouldn't freeze the table.
    pub fn settled(&mut self) -> bool {
        while let Ok((number, ok)) = self.done.try_recv() {
            self.written = number;
            // Told once, however often it is tried again.
            self.failed |= !ok && !self.unkept;
            self.unkept = !ok;
            if !ok {
                self.failed_at = Instant::now();
            }
        }
        self.written >= self.made || self.saver.as_ref().is_some_and(|(_, thread)| thread.is_finished())
    }

    /// Is everything up to now really on disk? Unlike `settled`, a failed
    /// save doesn't count: nothing is asked of the site that this PC could
    /// forget. Without a data folder the answer is no.
    pub fn on_disk(&mut self) -> bool {
        self.settled();
        self.saver.is_some() && !self.unkept && self.written >= self.made
    }

    /// Everything up to now is on disk, for sure. (Without a data folder
    /// there is nothing to wait for.)
    pub fn kept(&mut self) -> bool {
        self.settled() && !self.unkept && (self.written >= self.made)
    }

    /// Every frame: a save that failed `pause` ago is tried again, even if
    /// nothing changes any more. Else what waits for it (`kept`) waits for good.
    pub fn save_again(&mut self, pause: Duration) {
        if self.settled() && self.unkept && self.failed_at.elapsed() >= pause {
            self.send();
        }
    }

    /// True if a save failed since the last call.
    pub fn save_failed(&mut self) -> bool {
        self.settled();
        std::mem::take(&mut self.failed)
    }
}

impl Drop for Igloo {
    fn drop(&mut self) {
        self.quit();
    }
}

impl Igloo {
    /// What `update_often` still holds back goes to be written now: the
    /// player leaves the page it came from.
    pub fn write_now(&mut self) {
        if self.unsent {
            self.send();
        }
    }

    /// Banada quits: waits for the last save (a few milliseconds). NOTHING is
    /// saved after this. A page that is left wants `write_now`.
    pub fn quit(&mut self) {
        self.write_now();
        if let Some((tx, thread)) = self.saver.take() {
            drop(tx);
            let _ = thread.join();
        }
    }
}

fn spawn_saver(dir: PathBuf, done: Sender<(u64, bool)>) -> Option<(Saves, JoinHandle<()>)> {
    let (tx, rx) = mpsc::channel::<(u64, Vec<u8>)>();
    let thread = thread::Builder::new()
        .name("igloo".into())
        .spawn(move || {
            while let Ok(mut latest) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    latest = newer;
                }
                let _ = done.send((latest.0, write(&dir, FILE, &latest.1).is_ok()));
            }
        })
        .ok()?;
    Some((tx, thread))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_in_all_the_time_is_written_now_and_then_and_never_lost() {
        let dir = std::env::temp_dir().join(format!("banada-igloo-often-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut igloo = Igloo::open(Some(dir.clone()), "me");
        for _ in 0..5 {
            igloo.update_often(Duration::from_secs(60), |s| s.shells += Shells::from(1u32));
        }
        assert_eq!((igloo.made, igloo.unsent), (1, true));
        // Any other change takes it along.
        igloo.update(|s| s.sardines += 1);
        assert_eq!((igloo.made, igloo.unsent), (2, false));
        igloo.update_often(Duration::from_secs(60), |s| s.shells += Shells::from(1u32));
        assert_eq!(igloo.made, 2);
        assert!(igloo.write_due().is_some_and(|left| left > Duration::from_secs(50)));
        assert_eq!(igloo.made, 2);
        // Nothing more comes in: the rest is written when the pause is over.
        igloo.pause = Duration::ZERO;
        assert_eq!((igloo.write_due(), igloo.made, igloo.unsent), (None, 3, false));
        assert_eq!((igloo.write_due(), igloo.made), (None, 3));
        drop(igloo);
        assert_eq!(Igloo::open(Some(dir.clone()), "me").get().shells, Shells::from(6u32));
        let _ = fs::remove_dir_all(&dir);
    }

    /// `igloo.json` as Banada 0.32.0 itself wrote it (for the install id "me").
    #[test]
    fn a_save_from_0_32_0_comes_through_whole() {
        use crate::games::bricks::{Crew, Landmark};
        let old = include_bytes!("save/igloo-0.32.0.json");
        let check = |save: &IglooSave| {
            // Its shells, and its bricks as shells, one for one.
            assert_eq!(save.shells, Shells::from(48_213 + 7_654_321_098_765u64));
            assert_eq!((save.sardines, save.salmon, save.jellies, save.day, save.fish), (7, 3, 1, 41, 912));
            assert_eq!(save.owned, [Item::Sled, Item::BowTie, Item::PaperStar, Item::CardBacks]);
            assert_eq!((&save.out[..], &save.gifts[..]), (&[Item::Sled, Item::PaperStar][..], &["g1".to_owned()][..]));
            let b = &save.bricks;
            assert_eq!((b.crew, b.tools, b.night, b.stars, b.count(Crew::Kiln)), ([130, 80, 41, 12, 3, 1], [3, 2], 3, 14, 1));
            assert_eq!((b.early_risers, b.long_nights, b.warm_mittens, b.guests_paid, b.last), (1, 1, true, 2, 1_797_900_000));
            assert!(b.has(Landmark::Lanterns) && b.paid.len() == 3);
            assert!(!save.edited && save.rank == Default::default());
        };
        let save = from_bytes(old, "me").expect("it reads");
        check(&save);
        // Written and read again, the bricks aren't paid twice.
        let body = serde_json::to_vec(&save).unwrap();
        let again = [seal("banada-igloo", "me", &body).as_bytes(), b"\n", &body].concat();
        check(&from_bytes(&again, "me").unwrap());
    }

    /// More than one place at Igloo 21 is read back in the middle of the hand;
    /// a table that couldn't have been is cleared away.
    #[test]
    fn several_places_at_the_table_come_back_from_the_file() {
        use crate::games::blackjack;
        let written = |save: &IglooSave| {
            let body = serde_json::to_vec(save).unwrap();
            from_bytes(&sealed(std::str::from_utf8(&body).unwrap()), ID).unwrap()
        };
        let fresh = IglooSave { shells: 1000u32.into(), ..IglooSave::default() };
        // A shoe on which this is still being played.
        let mut save = (1..)
            .find_map(|seed| {
                let mut s = fresh.clone();
                blackjack::deal_at_home_places(&mut s, &[(5, [0; 3]), (10, [0; 3]), (15, [0; 3])], &[2, 1, 0], blackjack::SideKind::Bounty, || seed).unwrap();
                s.table.playing().then_some(s)
            })
            .unwrap();
        let mut back = written(&save);
        assert_eq!(back.table, save.table);
        while save.table.playing() {
            for s in [&mut save, &mut back] {
                blackjack::decline(s);
                blackjack::stand(s);
            }
        }
        assert_eq!((back.table.clone(), back.shells), (save.table.clone(), save.shells));
        save.table.beside[0].dealer.push(blackjack::Card(0));
        assert_eq!(written(&save).table, Default::default());
    }

    #[test]
    fn a_pending_from_a_newer_banada_gives_its_shells_back() {
        for (act, thing, shells) in [("borrow", "cocoa", 140u32), ("use", "confetti", 140), ("chip", "moonbase", 140), ("use", "cocoa", 100)] {
            let body = format!(r#"{{"shells":100,"village":{{"owned":["flag"],"pending":{{"id":"p1","act":"{act}","thing":"{thing}","held":40}}}}}}"#);
            let mut bytes = seal("banada-igloo", "me", body.as_bytes()).into_bytes();
            bytes.push(b'\n');
            bytes.extend(body.as_bytes());
            let save = from_bytes(&bytes, "me").expect("the rest of the file still reads");
            assert_eq!((save.shells, save.total(), save.village.owned.len()), (shells.into(), 140u32.into(), 1), "{act} {thing}");
            assert_eq!(save.village.pending.is_some(), shells == 100);
        }
    }

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn sealed(body: &str) -> Vec<u8> {
        let mut bytes = seal("banada-igloo", ID, body.as_bytes()).into_bytes();
        bytes.push(b'\n');
        bytes.extend(body.as_bytes());
        bytes
    }

    /// Before `Shells`, every amount was a plain number; a small purse still
    /// is, so either Banada reads the other's file.
    #[test]
    fn plain_numbers_read_and_small_purses_stay_plain() {
        let body = r#"{"shells":4294967295,"held":{"round":7,"shells":25},"village":{"pending":{"id":"p1","act":"use","thing":"cocoa","held":80,"asked":true}},"poker":{"hold":{"ticket":5,"shells":50}}}"#;
        let save = from_bytes(&sealed(body), ID).unwrap();
        assert!(!save.edited, "the seal holds");
        assert_eq!((save.shells, save.held.map(|h| h.shells), save.poker.hold.map(|h| h.chips)), (u32::MAX.into(), Some(25), Some(50)));
        assert_eq!(save.village.pending.as_ref().map(|p| p.held), Some(80u32.into()));
        assert_eq!(save.total(), Shells::from(u64::from(u32::MAX) + 25 + 80 + 50));
        let written = to_bytes(&IglooSave { shells: 1285u32.into(), ..save }, ID);
        let body = &written[written.iter().position(|b| *b == b'\n').unwrap() + 1..];
        let value: serde_json::Value = serde_json::from_slice(body).unwrap();
        assert_eq!((value["shells"].as_u64(), value["village"]["pending"]["held"].as_u64()), (Some(1285), Some(80)));
    }

    #[test]
    fn a_huge_purse_goes_through_a_whole_save() {
        let dir = folder("huge");
        let big = Shells::pow10(40);
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        igloo.update(|s| s.shells = big);
        assert!(igloo.update(|s| crate::games::village::hold(s, "p1".into(), banada_core::village::Once::Cocoa)));
        drop(igloo);
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        assert!(!igloo.get().edited);
        assert_eq!((igloo.get().total(), igloo.get().shown()), (big, big));
        // Spent, earned, bet and paid back: not one is lost or made.
        assert!(igloo.update(|s| crate::games::village::settle(s, "p1", 80)));
        assert!(igloo.update(|s| crate::games::economy::buy_treat(s, crate::games::economy::Treat::Salmon)));
        assert_eq!(igloo.update(|s| crate::games::economy::earn(s, 500u32)), 500);
        assert!(igloo.update(|s| crate::games::economy::table_bet(s, 3, 100, false)));
        let bet = crate::games::blackjack::in_shells(100, igloo.get().held.unwrap().unit);
        assert_eq!(igloo.update(crate::games::economy::table_give_up), bet);
        let want = big.checked_sub(80u32 + 60).unwrap() + 500;
        assert!(!igloo.take_notes().is_empty(), "the year hears of it");
        drop(igloo);
        let again = Igloo::open(Some(dir.clone()), ID);
        assert_eq!((again.get().shells, again.get().total(), again.get().edited), (want, want, false));
        assert_eq!((again.get().shells.words(), again.get().shells.short()), ("10 walrusillion".to_owned(), "10Wa".to_owned()));
        assert_eq!(crate::games::gift::purse(again.get()).shells, want);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Only `earn` and gifts stop at a full purse.
    #[test]
    fn a_full_purse_takes_nothing_more_but_keeps_what_is_paid_out() {
        let mut save = IglooSave { shells: Shells::PURSE.checked_sub(5u32).unwrap(), ..IglooSave::default() };
        assert_eq!(crate::games::economy::earn(&mut save, 20u32), 5);
        assert_eq!(crate::games::economy::earn(&mut save, 20u32), 0);
        assert_eq!(save.shells, Shells::PURSE);
        assert!(crate::games::economy::table_bet(&mut save, 1, 25, false));
        save.shells = Shells::PURSE;
        let bet = crate::games::blackjack::in_shells(25, save.held.unwrap().unit);
        crate::games::economy::table_give_up(&mut save);
        assert_eq!(save.shells, Shells::PURSE + bet);
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-igloo-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn it_is_all_there_after_quitting() {
        let dir = folder("quit");
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        for shells in 1u32..=40 {
            igloo.update(|s| s.shells = shells.into());
        }
        igloo.update(|s| s.night_mut(2).pearls[1] = true);
        drop(igloo);
        let again = Igloo::open(Some(dir.clone()), ID);
        assert_eq!((again.get().shells, again.get().nights.len(), again.get().night(2).pearls[1]), (40u32.into(), 3, true));
        assert!(!again.get().edited);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_buddy_wipe_keeps_what_the_hand_on_the_table_is_worth() {
        let mut igloo = Igloo::open(None, ID);
        igloo.update(|s| s.table_unit = 1_000u32.into());
        igloo.wipe(false);
        assert_eq!(igloo.get().table_unit, 1_000u32);
    }

    #[test]
    fn a_wipe_keeps_the_belongings_unless_everything_goes() {
        let mut igloo = Igloo::open(None, ID);
        igloo.update(|s| {
            (s.shells, s.jar, s.day, s.week, s.stages_paid) = (80u32.into(), 12, 40, 6, 3);
            s.owned = vec![Item::Sled];
            s.bought = vec![crate::games::stall::Bought { id: "moon".into(), name: "Moon".into(), out: true }];
            s.gifts = vec!["g1".into()];
            s.hosted = vec!["jo".into()];
            s.night_mut(1).cleared = true;
        });
        igloo.take_notes();
        igloo.wipe(false);
        let s = igloo.get();
        assert_eq!((s.shells, s.jar, s.day, s.week, s.stages_paid), (80u32.into(), 0, 0, 0, 0));
        assert_eq!(s.bought.len(), 1);
        assert!(s.owned == [Item::Sled] && s.night(1).cleared && s.hosted.is_empty() && s.gifts == ["g1"]);
        igloo.wipe(true);
        let s = igloo.get();
        assert!(s.bought.is_empty());
        assert!(s.shells == 0 && s.owned.is_empty() && s.nights.is_empty() && s.gifts == ["g1"]);
        assert!(igloo.take_notes().is_empty(), "nothing for the year's count");
    }

    #[test]
    fn levels_and_the_ledger_stay_unless_everything_goes() {
        let mut igloo = Igloo::open(None, ID);
        igloo.update(|s| (s.rank, s.bricks.pages) = (Rank { level: 12, prestige: 2, master: 0 }, 9));
        igloo.wipe(false);
        assert_eq!((igloo.get().rank, igloo.get().bricks.pages), (Rank { level: 12, prestige: 2, master: 0 }, 9));
        igloo.wipe(true);
        assert_eq!((igloo.get().rank, igloo.get().bricks.pages), (Rank::default(), 0));
        // A save from before levels starts at the first.
        assert_eq!(from_bytes(&sealed(r#"{"shells":1}"#), ID).unwrap().rank, Rank { level: 1, prestige: 0, master: 0 });
        // A Master from before envelopes, an opened one, and a word from a
        // later version: the save loads each time.
        let envelope = |more: &str| from_bytes(&sealed(&format!(r#"{{"shells":1,"rank":{{"prestige":10}}{more}}}"#)), ID).unwrap();
        assert_eq!(envelope("").envelope, None);
        assert_eq!(envelope(r#","envelope":"eagle""#).envelope, Some(Envelope::Eagle));
        let odd = envelope(r#","envelope":"walrus""#);
        assert_eq!((odd.envelope, odd.shells, odd.rank.prestige), (None, 1u32.into(), 10));
    }

    #[test]
    fn a_wipe_and_the_village() {
        use banada_core::village::{Decor, Project};
        let mut igloo = Igloo::open(None, ID);
        igloo.update(|s| {
            s.village.owned = vec![Decor::Flag, Decor::Moon];
            s.village.out = vec![Decor::Flag];
            s.village.built = vec![Project::Bell];
        });
        let before = igloo.get().village.clone();
        igloo.wipe(false);
        assert_eq!(igloo.get().village, before);
        igloo.wipe(true);
        assert_eq!(igloo.get().village, VillageSave { built: vec![Project::Bell], ..Default::default() });
    }

    /// An `igloo.json` as 0.30 wrote it, before there was a village.
    #[test]
    fn a_save_from_before_the_village_loads_and_keeps_its_seal() {
        let dir = folder("pre-village");
        let body = br#"{
  "shells": 1285,
  "sardines": 2,
  "day": 14,
  "today": { "opened": true, "walrus": true, "waved": true },
  "jar": 30,
  "owned": ["sled", "bow_tie"],
  "out": ["sled"],
  "gifts": ["g1"],
  "muted": true,
  "edited": false
}"#;
        let mut bytes = seal("banada-igloo", ID, body).into_bytes();
        bytes.push(b'\n');
        bytes.extend_from_slice(body);
        fs::write(dir.join(FILE), bytes).unwrap();
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        assert_eq!((igloo.get().shells, igloo.get().day, igloo.get().edited), (1285u32.into(), 14, false));
        assert_eq!(igloo.get().village, VillageSave::default());
        assert!(!igloo.get().today.wished && igloo.get().today.used.is_empty());
        let loaded = igloo.get().clone();
        igloo.update(|s| s.village.owned.push(banada_core::village::Decor::Stones));
        drop(igloo);
        let again = Igloo::open(Some(dir.clone()), ID);
        assert!(!again.get().edited, "the seal holds");
        assert_eq!(again.get().village.owned, [banada_core::village::Decor::Stones]);
        assert_eq!(IglooSave { village: Default::default(), ..again.get().clone() }, loaded);
        drop(again);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_save_is_settled_but_not_on_disk() {
        let dir = folder("on-disk");
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        assert!(igloo.on_disk());
        // Something in the way of the temp file.
        fs::create_dir_all(dir.join(format!("{FILE}.tmp"))).unwrap();
        igloo.update(|s| s.shells = 7u32.into());
        let start = std::time::Instant::now();
        while !igloo.settled() {
            assert!(start.elapsed().as_secs() < 5);
            thread::yield_now();
        }
        assert!(!igloo.on_disk());
        assert!(igloo.save_failed());
        // Not before the pause, and it isn't told twice.
        igloo.save_again(Duration::from_secs(60));
        assert!(igloo.settled());
        igloo.save_again(Duration::ZERO);
        while !igloo.settled() {
            thread::yield_now();
        }
        assert!(!igloo.on_disk() && !igloo.save_failed());
        fs::remove_dir(dir.join(format!("{FILE}.tmp"))).unwrap();
        // Nothing changes any more, and it is saved all the same.
        igloo.save_again(Duration::ZERO);
        while !igloo.on_disk() {
            assert!(start.elapsed().as_secs() < 5);
            thread::yield_now();
        }
        assert!(!Igloo::open(None, ID).on_disk(), "kept nowhere");
        drop(igloo);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn it_knows_when_it_is_on_disk() {
        let dir = folder("settled");
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        assert!(igloo.settled());
        igloo.update(|s| s.shells = 7u32.into());
        let start = std::time::Instant::now();
        while !igloo.settled() {
            assert!(start.elapsed().as_secs() < 5, "never written");
            thread::yield_now();
        }
        assert!(String::from_utf8(fs::read(dir.join(FILE)).unwrap()).unwrap().contains("\"shells\": 7"));
        drop(igloo);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_edited_file_counts_but_says_so() {
        let dir = folder("edited");
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        igloo.update(|s| s.shells = 12u32.into());
        drop(igloo);
        let text = fs::read_to_string(dir.join(FILE)).unwrap().replace("\"shells\": 12", "\"shells\": 99999");
        fs::write(dir.join(FILE), text).unwrap();
        let igloo = Igloo::open(Some(dir.clone()), ID);
        assert_eq!((igloo.get().shells, igloo.get().edited), (99999u32.into(), true));
        drop(igloo);
        // Somebody else's file, too.
        fs::write(dir.join(FILE), to_bytes(&IglooSave { shells: 5u32.into(), ..Default::default() }, "another")).unwrap();
        assert!(Igloo::open(Some(dir.clone()), ID).get().edited);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_broken_file_is_set_aside() {
        let dir = folder("broken");
        fs::write(dir.join(FILE), "what is this").unwrap();
        assert_eq!(Igloo::open(Some(dir.clone()), ID).get(), &IglooSave::default());
        let kept = fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().contains("damaged"));
        assert!(kept);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_word_from_a_newer_banada_is_dropped_and_nothing_else() {
        use crate::games::bricks::Landmark;
        let body = r#"{"shells":5000,"floe":"something_new","bricks":{"built":["something_new","igloo"],"paid":["something_new"]}}"#;
        let save = from_bytes(&sealed(body), ID).expect("the rest of the file still reads");
        assert_eq!((save.shells, &save.bricks.built[..], save.bricks.paid.len(), save.floe), (Shells::from(5000u32), &[Landmark::Igloo][..], 0, None));
    }

    #[test]
    fn a_damaged_file_with_no_copy_is_kept_and_told_of() {
        let dir = folder("nocopy");
        fs::write(dir.join(FILE), "what is this").unwrap();
        // A copy that is no better.
        fs::write(dir.join(GOOD), "nor this").unwrap();
        let igloo = Igloo::open(Some(dir.clone()), ID);
        let Loaded::StartedEmptyDamagedKept(aside) = igloo.loaded() else { panic!("{:?}", igloo.loaded()) };
        assert_eq!((igloo.get(), fs::read(aside).unwrap()), (&IglooSave::default(), b"what is this".to_vec()));
        assert!(igloo.loaded().note().is_some());
        drop(igloo);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        let dir = folder("unreadable");
        fs::create_dir_all(dir.join(FILE)).unwrap();
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        assert_eq!(igloo.loaded(), &Loaded::CouldNotRead);
        igloo.update(|s| s.shells = 3u32.into());
        assert!(!igloo.on_disk());
        drop(igloo);
        assert!(dir.join(FILE).is_dir());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_good_copy_is_written_only_when_it_changed() {
        let dir = folder("good");
        let first = sealed(r#"{"shells":7}"#);
        fs::write(dir.join(FILE), &first).unwrap();
        assert_eq!(Igloo::open(Some(dir.clone()), ID).loaded(), &Loaded::Fine);
        assert_eq!(fs::read(dir.join(GOOD)).unwrap(), first);
        let written = || fs::metadata(dir.join(GOOD)).unwrap().modified().unwrap();
        let before = written();
        thread::sleep(Duration::from_millis(50));
        drop(Igloo::open(Some(dir.clone()), ID));
        assert_eq!(written(), before);
        let second = sealed(r#"{"shells":8}"#);
        fs::write(dir.join(FILE), &second).unwrap();
        drop(Igloo::open(Some(dir.clone()), ID));
        assert_eq!(fs::read(dir.join(GOOD)).unwrap(), second);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_file_gives_way_to_the_last_good_copy() {
        let dir = folder("restore");
        fs::write(dir.join(FILE), sealed(r#"{"shells":7}"#)).unwrap();
        drop(Igloo::open(Some(dir.clone()), ID));
        fs::write(dir.join(FILE), "what is this").unwrap();
        let igloo = Igloo::open(Some(dir.clone()), ID);
        assert_eq!((igloo.get().shells, igloo.loaded()), (Shells::from(7u32), &Loaded::RestoredFromCopy));
        drop(igloo);
        assert_eq!(damaged(&dir), [b"what is this".to_vec()]);
        // It is the file again, though nothing was saved since.
        assert_eq!(Igloo::open(Some(dir.clone()), ID).get().shells, Shells::from(7u32));
        fs::remove_dir_all(dir).unwrap();
    }

    /// What was set aside in `dir`.
    fn damaged(dir: &Path) -> Vec<Vec<u8>> {
        let all = fs::read_dir(dir).unwrap().filter_map(|e| e.ok());
        all.filter(|e| e.file_name().to_string_lossy().contains("damaged")).map(|e| fs::read(e.path()).unwrap()).collect()
    }

    #[test]
    fn an_igloo_from_before_the_bricks_still_loads() {
        let dir = folder("old");
        let body = br#"{"shells": 7, "today": {"opened": true}, "nights": []}"#;
        let mut bytes = seal("banada-igloo", ID, body).into_bytes();
        bytes.push(b'\n');
        bytes.extend_from_slice(body);
        fs::write(dir.join(FILE), bytes).unwrap();
        let igloo = Igloo::open(Some(dir.clone()), ID);
        assert_eq!((igloo.get().shells, &igloo.get().bricks, igloo.get().edited), (7u32.into(), &BrickSave::default(), false));
        assert!(igloo.get().today.opened && !igloo.get().today.brick_first);
        // Nor had it any ice chips.
        assert!(igloo.get().owned.is_empty() && !igloo.get().uses(Item::IceChips));
        drop(igloo);
        fs::remove_dir_all(dir).unwrap();
    }

    /// An `igloo.json` as main wrote it, when bricks were their own money.
    const WITH_BRICKS: &str = r#"{
  "shells": 1285,
  "day": 40,
  "today": { "opened": true, "replays": 30, "loads": 1, "load_made": 700 },
  "owned": ["sled"],
  "bricks": {
    "bricks": 184500000,
    "carry": 5999999,
    "crew": [31, 24, 18, 12, 7, 3],
    "tools": [2, 1],
    "built": ["igloo", "lanterns"],
    "guests": [{ "key": "k", "name": "Sam" }],
    "paid": ["igloo", "lanterns"],
    "guests_paid": 1,
    "night": 1,
    "stars": 0,
    "early_risers": 0,
    "long_nights": 0,
    "warm_mittens": false,
    "globes": [],
    "thaw_paid": false,
    "last": 1800000000
  },
  "edited": false
}"#;

    #[test]
    fn bricks_become_shells_once() {
        let dir = folder("bricks");
        fs::write(dir.join(FILE), sealed(WITH_BRICKS)).unwrap();
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        let s = igloo.get();
        assert_eq!((s.shells, s.edited), (Shells::from(1285u32 + 184_500_000), false));
        assert_eq!((s.bricks.crew, s.bricks.tools, s.bricks.built.len(), s.bricks.guests.len()), ([31, 24, 18, 12, 7, 3], [2, 1], 2, 1));
        assert_eq!((s.bricks.carry, s.today.replays, s.today.loads, s.today.load_made), (59_999_990, 3, 1, Shells::from(700u32)));
        assert!(s.bricks.bricks_before.is_none() && s.bricks.pages == 0);
        assert!(igloo.take_notes().is_empty(), "nothing earned by loading");
        let loaded = igloo.get().clone();
        // Saved, and loaded again: nothing is added.
        igloo.update(|s| s.muted = true);
        drop(igloo);
        let text = fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(!text.contains("\"bricks\": 184500000") && !text.contains("load_made"), "{text}");
        for _ in 0..2 {
            let mut again = Igloo::open(Some(dir.clone()), ID);
            assert_eq!((again.get().shells, again.get().today.replays, again.get().bricks.carry), (loaded.shells, 3, 59_999_990));
            assert_eq!(again.get().today.load_made, loaded.today.load_made);
            again.update(|s| s.muted = !s.muted);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_save_without_bricks_loads_and_the_most_bricks_all_count() {
        let save = from_bytes(&sealed(r#"{"shells":7,"bricks":{"crew":[1,0,0,0,0,0],"carry":50000000}}"#), ID).unwrap();
        assert_eq!((save.shells, save.bricks.carry), (7u32.into(), 50_000_000));
        let save = from_bytes(&sealed(r#"{"shells":"18446744073709551615","bricks":{"bricks":18446744073709551615}}"#), ID).unwrap();
        assert_eq!(save.shells, Shells::from(u64::MAX) + Shells::from(u64::MAX));
    }

    #[test]
    fn the_years_shells_are_handed_over_now_and_then() {
        use crate::services::year::Event;
        let shells = |notes: Vec<year::Note>| notes.into_iter().map(|n| n.event).collect::<Vec<_>>();
        let event = |earned: u32, spent: u32| Event::Shells { earned: earned.into(), spent: spent.into() };
        let mut igloo = Igloo::open(None, ID);
        igloo.update(|s| s.shells += 5);
        assert_eq!(shells(igloo.take_notes()), [event(5, 0)]);
        for _ in 0..100 {
            igloo.update(|s| s.shells += 2);
            assert!(igloo.take_notes().is_empty(), "not every second");
        }
        igloo.update(|s| assert!(s.shells.pay(50u32)));
        igloo.hand_over_shells();
        assert_eq!(shells(igloo.take_notes()), [event(200, 50)]);
    }

    #[test]
    fn the_little_book_loads_with_old_saves_and_keeps_newer_words() {
        let none: IglooSave = serde_json::from_str(r#"{"shells": 7}"#).unwrap();
        assert!(none.rare_hands.is_empty());
        let save: IglooSave = serde_json::from_str(r#"{"rare_hands": {"thin_ice": 4, "polar_night": 2, "cold_snap": "odd"}}"#).unwrap();
        assert_eq!((save.found(Rare::ThinIce), save.found(Rare::ColdSnap), save.rare_hands.get("polar_night")), (4, 0, Some(&2)));
        let bad: IglooSave = serde_json::from_str(r#"{"shells": 7, "rare_hands": [1]}"#).unwrap();
        assert_eq!((bad.shells, bad.rare_hands.len()), (7u32.into(), 0));
        // It survives a buddy wipe, like the counters.
        let mut igloo = Igloo::open(None, ID);
        igloo.update(|s| s.rare_hands = save.rare_hands.clone());
        igloo.wipe(true);
        assert_eq!(igloo.get().rare_hands, save.rare_hands);
    }

    #[test]
    fn counters_that_cant_be_read_never_lose_the_igloo() {
        let none: IglooSave = serde_json::from_str(r#"{"shells": 7}"#).unwrap();
        assert_eq!((none.shells, none.stats, none.counted), (Shells::from(7u32), Stats::default(), Counted::default()));
        for bad in [r#""nonsense""#, "7", "null", r#"{"since": "noon", "dice": [1]}"#] {
            let save: IglooSave = serde_json::from_str(&format!(r#"{{"shells": 7, "stats": {bad}, "counted": {bad}}}"#)).unwrap();
            assert_eq!((save.shells, save.stats, save.counted), (Shells::from(7u32), Stats::default(), Counted::default()), "{bad}");
        }
        let mut igloo = Igloo::open(None, ID);
        igloo.update(|s| (s.stats.since, s.counted.table) = (5, 9));
        igloo.wipe(true);
        assert_eq!((igloo.get().stats.since, igloo.get().counted.table), (5, 9), "a wipe keeps them");
    }

    #[test]
    fn proofs_survive_a_wipe_and_what_cant_be_read_never_loses_the_igloo() {
        let seal = "ab".repeat(32);
        let kept = format!(r#"{{"proof":{{"round":1,"seal":"{seal}","secret":"00","seats":[],"plays":[]}},"promise":{{"round":1,"seal":"{seal}","seat":0,"bet":5,"salt":3}},"broken":null,"at":9}}"#);
        for bad in [r#""nonsense""#, "7", "null", "{}"] {
            let save: IglooSave = serde_json::from_str(&format!(r#"{{"shells": 7, "proofs": {bad}, "stats": {{"since": 4, "proven": {bad}}}}}"#)).unwrap();
            assert_eq!((save.shells, save.proofs.len(), save.stats.since, save.stats.proven.rounds), (7u32.into(), 0, 4, 0), "{bad}");
        }
        let save: IglooSave = serde_json::from_str(&format!(r#"{{"shells": 7, "proofs": [3, {kept}, {{}}]}}"#)).unwrap();
        assert_eq!(save.proofs.len(), 1);
        for everything in [false, true] {
            let mut igloo = Igloo::open(None, ID);
            igloo.update(|s| (s.proofs, s.stats.proven.rounds) = (save.proofs.clone(), 1));
            igloo.wipe(everything);
            assert_eq!((&igloo.get().proofs, igloo.get().stats.proven.rounds), (&save.proofs, 1), "a wipe keeps them");
        }
    }

    #[test]
    fn things_from_a_newer_banada_are_left_out() {
        let text = r#"{"shells": 3, "owned": ["sled", "jetpack"], "out": ["jetpack", "sled"], "got_on": [["jetpack", "x"], ["kite", "2027-03-02"]], "new": 1}"#;
        let save: IglooSave = serde_json::from_str(text).unwrap();
        assert_eq!((save.shells, &save.owned, &save.out), (3u32.into(), &vec![Item::Sled], &vec![Item::Sled]));
        assert_eq!(save.got_on, [(Item::Kite, "2027-03-02".to_owned())]);
        let save: IglooSave = serde_json::from_str(r#"{"owned": ["ice_chips"]}"#).unwrap();
        assert_eq!(save.owned, [Item::IceChips]);
    }
}

//! Brick by Brick, the idle game: the buddy cuts snow bricks, a crew keeps
//! cutting, and the bricks build a village. All whole numbers, saturating, so
//! an edited file can't make it panic. Nothing here reads a clock: the caller
//! says how long went by, or what time it is.
//!
//! Bricks never turn into shells, except through `economy`'s capped ways.

use banada_core::buddy::Friend;
use serde::{Deserialize, Serialize};

use super::{economy, save::IglooSave};

/// Taps counted in any one second.
pub const TAPS_A_SECOND: usize = 8;
/// Counted taps that fill the flurry meter.
pub const FLURRY_TAPS: u32 = 20;
/// The meter loses a step after this long without a tap.
pub const FLURRY_DRAIN_MS: u64 = 2_000;
/// How long the crew works double.
pub const FLURRY_MS: u64 = 60_000;
/// Each visiting friend speeds the crew up by this many percent.
pub const VISITOR_PERCENT: u64 = 5;
/// Each frost star, in percent.
pub const STAR_PERCENT: u64 = 10;
/// The crew works on for this long while Banada is away, in seconds.
pub const AWAY_CAP: u64 = 8 * HOUR;
const HOUR: u64 = 3_600;
/// What each Long nights memory adds, and how many count.
pub const LONG_NIGHT: u64 = 2 * HOUR;
pub const LONG_NIGHTS: u32 = 2;
/// Away time paid in one Banada day, in seconds. A real day holds no more, so
/// only a clock being moved about reaches it: nobody loses work by looking often.
pub const AWAY_A_DAY: u64 = 24 * HOUR;
/// A shorter gap than this is just work: no card, and no haul used up.
pub const SHORT_GAP: u64 = 60;
/// A gap longer than this is a wrong clock, and pays nothing.
const ABSURD_GAP: u64 = 365 * 24 * HOUR;
/// A "last seen" this far ahead of the clock was made by a wrong clock.
const AHEAD: u64 = 48 * HOUR;
pub const LOADS: u32 = 3;
/// A load is this many minutes of the crew's work, and never less than this.
pub const LOAD_MINUTES: u64 = 20;
pub const LOAD_LEAST: u64 = 60;
/// Minutes of work a wave is worth.
pub const WAVE_MINUTES: u64 = 10;
pub const GUESTS: usize = 10;
const GUEST_SHELLS: u32 = 20;
/// Snow globes kept.
pub const GLOBES: usize = 24;
/// Snowmen each Early risers memory starts a Night with.
pub const EARLY_SNOWMEN: u32 = 5;
pub const TOOL_LEVELS: u32 = 3;
/// What each level of a tool adds to a tap.
const TOOL_ADDS: [u64; TOOL_LEVELS as usize] = [1, 3, 10];
/// `carry` is in these: a brick a minute for a millisecond, in percent.
const BRICK: u128 = 100 * 60_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crew {
    Snowman,
    Lemmings,
    Sled,
    Saw,
    Walrus,
    Kiln,
}

impl Crew {
    pub const ALL: [Crew; 6] = [Crew::Snowman, Crew::Lemmings, Crew::Sled, Crew::Saw, Crew::Walrus, Crew::Kiln];

    pub fn label(self) -> &'static str {
        match self {
            Crew::Snowman => "Snowman",
            Crew::Lemmings => "Lemming crew",
            Crew::Sled => "Sled team",
            Crew::Saw => "Ice saw",
            Crew::Walrus => "Walrus foreman",
            Crew::Kiln => "Aurora kiln",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Crew::Snowman => "Pats bricks into shape",
            Crew::Lemmings => "Carry bricks two at a time",
            Crew::Sled => "Hauls a whole load",
            Crew::Saw => "Cuts a row in one pass",
            Crew::Walrus => "Mr. Walrus takes charge",
            Crew::Kiln => "Bakes snow under the lights",
        }
    }

    /// Bricks a minute, each.
    pub fn rate(self) -> u64 {
        [6, 30, 150, 700, 4_000, 20_000][self as usize]
    }

    /// What the first one costs.
    pub fn base(self) -> u64 {
        [15, 120, 1_100, 12_000, 130_000, 1_400_000][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Mittens,
    IcePick,
}

impl Tool {
    pub const ALL: [Tool; 2] = [Tool::Mittens, Tool::IcePick];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Mittens => "Mittens",
            Tool::IcePick => "Ice pick",
        }
    }

    fn prices(self) -> [u64; TOOL_LEVELS as usize] {
        match self {
            Tool::Mittens => [50, 500, 5_000],
            Tool::IcePick => [2_000, 20_000, 200_000],
        }
    }
}

/// The village, in the order it is built.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Landmark {
    Igloo,
    Lanterns,
    Hut,
    /// One each, for up to ten friends. Kept in `BrickSave::guests`.
    Guests,
    Depot,
    Cocoa,
    Rink,
    Lighthouse,
    HotSpring,
    Tower,
}

impl Landmark {
    pub const ALL: [Landmark; 10] = [
        Landmark::Igloo,
        Landmark::Lanterns,
        Landmark::Hut,
        Landmark::Guests,
        Landmark::Depot,
        Landmark::Cocoa,
        Landmark::Rink,
        Landmark::Lighthouse,
        Landmark::HotSpring,
        Landmark::Tower,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Landmark::Igloo => "Your igloo",
            Landmark::Lanterns => "Lantern path",
            Landmark::Hut => "Fishing hut",
            Landmark::Guests => "Guest igloo",
            Landmark::Depot => "Sled depot",
            Landmark::Cocoa => "Cocoa stand",
            Landmark::Rink => "Ice rink",
            Landmark::Lighthouse => "Lighthouse",
            Landmark::HotSpring => "Hot spring",
            Landmark::Tower => "Aurora tower",
        }
    }

    /// The first Night it can be built in.
    pub fn opens_in(self) -> u32 {
        match self {
            Landmark::Rink => 2,
            Landmark::HotSpring => 3,
            _ => 1,
        }
    }

    /// In bricks, on the first Night. For guest igloos: the first one.
    fn base(self) -> u64 {
        match self {
            Landmark::Igloo => 200,
            Landmark::Lanterns => 2_000,
            Landmark::Hut => 15_000,
            Landmark::Guests => 25_000,
            Landmark::Depot => 250_000,
            Landmark::Cocoa => 1_500_000,
            Landmark::Rink => 4_000_000,
            Landmark::Lighthouse => 10_000_000,
            Landmark::HotSpring => 40_000_000,
            Landmark::Tower => 100_000_000,
        }
    }

    /// Paid the first time it is ever built. For guest igloos: each.
    pub fn shells(self) -> u32 {
        match self {
            Landmark::Igloo => 25,
            Landmark::Lanterns => 50,
            Landmark::Hut => 75,
            Landmark::Guests => GUEST_SHELLS,
            Landmark::Depot => 100,
            Landmark::Cocoa => 150,
            Landmark::Lighthouse => 250,
            Landmark::Tower => 400,
            Landmark::Rink | Landmark::HotSpring => 0,
        }
    }
}

/// Kept for good after a Thaw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Memory {
    EarlyRisers,
    LongNights,
    WarmMittens,
}

impl Memory {
    pub const ALL: [Memory; 3] = [Memory::EarlyRisers, Memory::LongNights, Memory::WarmMittens];

    pub fn label(self) -> &'static str {
        match self {
            Memory::EarlyRisers => "Early risers",
            Memory::LongNights => "Long nights",
            Memory::WarmMittens => "Warm mittens",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Memory::EarlyRisers => "Every Winter starts with five more snowmen.",
            Memory::LongNights => "The crew keeps going two hours longer while you are away.",
            Memory::WarmMittens => "Your taps cut twice as much.",
        }
    }
}

/// A friend's igloo in the village.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Guest {
    /// `Friend::key`.
    pub key: String,
    /// Their first name ("" if the owner gave none).
    pub name: String,
}

/// A Night that melted.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Globe {
    pub night: u32,
    /// The Banada day it melted.
    pub day: u32,
    pub landmarks: u32,
    pub friends: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BrickSave {
    pub bricks: u64,
    /// Work not yet a whole brick (see `BRICK`).
    pub carry: u64,
    /// How many of each `Crew`.
    pub crew: [u32; 6],
    /// Each `Tool`'s level.
    pub tools: [u32; 2],
    /// Built this Night (guest igloos are in `guests`).
    pub built: Vec<Landmark>,
    /// These stay through a Thaw.
    pub guests: Vec<Guest>,
    /// Ever paid for in shells.
    pub paid: Vec<Landmark>,
    pub guests_paid: u32,
    /// The Night after the first is 2; 0 counts as 1.
    pub night: u32,
    pub stars: u32,
    pub early_risers: u32,
    pub long_nights: u32,
    pub warm_mittens: bool,
    pub globes: Vec<Globe>,
    pub thaw_paid: bool,
    /// When the crew was last seen at work, in seconds since 1970.
    pub last: u64,
}

impl BrickSave {
    pub fn night(&self) -> u32 {
        self.night.max(1)
    }

    pub fn count(&self, crew: Crew) -> u32 {
        self.crew[crew as usize]
    }

    pub fn level(&self, tool: Tool) -> u32 {
        self.tools[tool as usize].min(TOOL_LEVELS)
    }

    pub fn has(&self, landmark: Landmark) -> bool {
        match landmark {
            Landmark::Guests => !self.guests.is_empty(),
            _ => self.built.contains(&landmark),
        }
    }

    /// Landmarks standing this Night; the guest igloos count as one.
    pub fn standing(&self) -> u32 {
        Landmark::ALL.iter().filter(|l| self.has(**l)).count() as u32
    }

    fn has_crew(&self) -> bool {
        self.crew.iter().any(|n| *n > 0)
    }
}

/// `base * (up/100)^n`, rounded up, saturating.
fn grown(base: u64, up: u128, n: u32) -> u64 {
    const SCALE: u128 = 1_000_000_000_000_000;
    let top = u128::from(u64::MAX) * SCALE;
    let mut x = u128::from(base) * SCALE;
    for _ in 0..n {
        x = x * up / 100;
        if x >= top {
            return u64::MAX;
        }
    }
    u64::try_from(x.div_ceil(SCALE)).unwrap_or(u64::MAX)
}

// ------------------------------------------------------------------ Crew ---

pub fn crew_price(save: &BrickSave, crew: Crew) -> u64 {
    grown(crew.base(), 115, save.count(crew))
}

/// A kind shows once the one before it is owned or affordable.
pub fn crew_shows(save: &BrickSave, crew: Crew) -> bool {
    let i = crew as usize;
    i == 0 || save.crew[i] > 0 || save.crew[i - 1] > 0 || save.bricks >= crew_price(save, Crew::ALL[i - 1])
}

pub fn hire(save: &mut BrickSave, crew: Crew, now: u64) -> bool {
    let price = crew_price(save, crew);
    if !crew_shows(save, crew) || save.bricks < price {
        return false;
    }
    // The first helper starts now, not when somebody was last here.
    if !save.has_crew() {
        save.last = now;
    }
    save.bricks -= price;
    let n = &mut save.crew[crew as usize];
    *n = n.saturating_add(1);
    true
}

pub fn tool_price(save: &BrickSave, tool: Tool) -> Option<u64> {
    tool.prices().get(save.level(tool) as usize).copied()
}

pub fn buy_tool(save: &mut BrickSave, tool: Tool) -> bool {
    let Some(price) = tool_price(save, tool).filter(|p| *p <= save.bricks) else { return false };
    save.bricks -= price;
    save.tools[tool as usize] = save.level(tool) + 1;
    true
}

/// Bricks a tap. `stage`: 0 for a hatchling to 3.
pub fn tap_power(save: &BrickSave, stage: u32) -> u64 {
    let tools: u64 = Tool::ALL.iter().map(|t| TOOL_ADDS[..save.level(*t) as usize].iter().sum::<u64>()).sum();
    let power = 1 + u64::from(stage.min(3)) + tools;
    if save.warm_mittens { power * 2 } else { power }
}

/// Bricks a minute with no flurry and nobody visiting: what the crew does
/// while away, and what loads and waves are measured in.
pub fn base_rate(save: &BrickSave) -> u64 {
    scaled(save, percent(save, 0))
}

/// Bricks a minute now.
pub fn rate(save: &BrickSave, visitors: usize, flurry: bool) -> u64 {
    scaled(save, percent(save, visitors)).saturating_mul(if flurry { 2 } else { 1 })
}

fn percent(save: &BrickSave, visitors: usize) -> u64 {
    100 + STAR_PERCENT * u64::from(save.stars) + VISITOR_PERCENT * visitors.min(GUESTS) as u64
}

fn crew_sum(save: &BrickSave) -> u64 {
    Crew::ALL.iter().fold(0u64, |all, c| all.saturating_add(c.rate().saturating_mul(u64::from(save.count(*c)))))
}

fn scaled(save: &BrickSave, percent: u64) -> u64 {
    u64::try_from(u128::from(crew_sum(save)) * u128::from(percent) / 100).unwrap_or(u64::MAX)
}

// ---------------------------------------------------------------- Bricks ---

/// What a change brought in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Gain {
    pub bricks: u64,
    pub shells: u32,
}

/// How big one load of today's order is.
pub fn load(save: &BrickSave) -> u64 {
    base_rate(save).saturating_mul(LOAD_MINUTES).max(LOAD_LEAST)
}

/// Loads of today's order delivered, and how far the whole order is (0 to 1).
pub fn order(save: &IglooSave) -> (u32, f32) {
    let loads = save.today.loads.min(LOADS);
    let part = if loads == LOADS { 0.0 } else { (save.today.load_made as f64 / load(&save.bricks) as f64).min(1.0) };
    (loads, ((f64::from(loads) + part) / f64::from(LOADS)) as f32)
}

/// Bricks came in, however they were made: they count towards the order.
fn add(save: &mut IglooSave, bricks: u64) -> Gain {
    save.bricks.bricks = save.bricks.bricks.saturating_add(bricks);
    let each = load(&save.bricks);
    let today = &mut save.today;
    today.load_made = today.load_made.saturating_add(bricks);
    while today.loads < LOADS && today.load_made >= each {
        today.load_made -= each;
        today.loads += 1;
    }
    let shells = if today.loads >= LOADS { economy::brick_order(save) } else { 0 };
    Gain { bricks, shells }
}

/// The crew works for `ms`, `flurry_ms` of them twice as hard.
pub fn work(save: &mut IglooSave, ms: u64, flurry_ms: u64, visitors: usize) -> Gain {
    let b = &mut save.bricks;
    let ms = u128::from(ms) + u128::from(flurry_ms.min(ms));
    let done = u128::from(crew_sum(b))
        .saturating_mul(u128::from(percent(b, visitors)))
        .saturating_mul(ms)
        .saturating_add(u128::from(b.carry));
    b.carry = (done % BRICK) as u64;
    add(save, u64::try_from(done / BRICK).unwrap_or(u64::MAX))
}

/// Banada is open and the crew was seen at work. A clock set back doesn't move
/// this back, so setting it forward again earns nothing twice.
pub fn seen(save: &mut BrickSave, now: u64) {
    if now > save.last || save.last - now > AHEAD {
        save.last = now;
    }
}

/// A tap that counted.
pub fn tap(save: &mut IglooSave, stage: u32) -> Gain {
    let day = economy::brick_day(save);
    let mut gain = add(save, tap_power(&save.bricks, stage));
    gain.shells += day;
    gain
}

// ---------------------------------------------------------------- Flurry ---

/// The flurry meter and the tap limit. Not saved: it is about this moment.
#[derive(Clone, Debug, Default)]
pub struct Flurry {
    /// When the last few counted taps were, in ms.
    taps: Vec<u64>,
    pub meter: u32,
    quiet: u64,
    /// How long the double work still lasts.
    pub left: u64,
}

impl Flurry {
    pub fn on(&self) -> bool {
        self.left > 0
    }

    /// Time went by. Returns how much of it the flurry was on.
    pub fn pass(&mut self, ms: u64) -> u64 {
        if self.left > 0 {
            let on = ms.min(self.left);
            self.left -= on;
            if self.left == 0 {
                (self.meter, self.quiet) = (0, 0);
            }
            return on;
        }
        if self.meter > 0 {
            self.quiet = self.quiet.saturating_add(ms);
            let lost = u32::try_from(self.quiet / FLURRY_DRAIN_MS).unwrap_or(u32::MAX);
            self.meter = self.meter.saturating_sub(lost);
            self.quiet %= FLURRY_DRAIN_MS;
        }
        0
    }

    /// A tap at `now` (ms on any steady clock). False: too fast to count.
    pub fn tap(&mut self, now: u64) -> bool {
        self.taps.retain(|t| now.saturating_sub(*t) < 1_000);
        if self.taps.len() >= TAPS_A_SECOND {
            return false;
        }
        self.taps.push(now);
        if self.left == 0 {
            (self.meter, self.quiet) = (self.meter + 1, 0);
            if self.meter >= FLURRY_TAPS {
                self.left = FLURRY_MS;
            }
        }
        true
    }
}

// ------------------------------------------------------------------ Away ---

/// How long the crew works on by itself, in seconds.
pub fn away_cap(save: &BrickSave) -> u64 {
    AWAY_CAP + LONG_NIGHT * u64::from(save.long_nights.min(LONG_NIGHTS))
}

/// "While you were away".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Away {
    /// How long the crew cut, in seconds.
    pub seconds: u64,
    pub gain: Gain,
}

/// Banada is back, at `now` (seconds since 1970), after being closed or in the
/// tray. Flurry and visitors don't count for the time away.
pub fn back(save: &mut IglooSave, now: u64) -> Option<Away> {
    let last = save.bricks.last;
    seen(&mut save.bricks, now);
    if last == 0 || now <= last || !save.bricks.has_crew() {
        return None;
    }
    let gap = now - last;
    if gap > ABSURD_GAP {
        return None;
    }
    if gap < SHORT_GAP {
        work(save, gap * 1_000, 0, 0);
        return None;
    }
    let seconds = gap.min(away_cap(&save.bricks)).min(AWAY_A_DAY.saturating_sub(save.today.away));
    if seconds == 0 {
        return None;
    }
    save.today.away += seconds;
    let day = economy::brick_day(save);
    let mut gain = work(save, seconds * 1_000, 0, 0);
    gain.shells += day;
    Some(Away { seconds, gain })
}

// --------------------------------------------------------------- Village ---

/// The friends without an igloo yet, in the lineup's order.
fn homeless<'a>(save: &'a BrickSave, friends: &'a [Friend]) -> impl Iterator<Item = &'a Friend> {
    friends.iter().filter(|f| !save.guests.iter().any(|g| g.key == f.key))
}

/// A friend who signed in since has a new key: their igloo goes by their name.
pub fn same_friends(save: &mut BrickSave, friends: &[Friend]) {
    for i in 0..save.guests.len() {
        let guest = &save.guests[i];
        if guest.name.is_empty() || friends.iter().any(|f| f.key == guest.key) {
            continue;
        }
        let found = homeless(save, friends).find(|f| f.owner == guest.name).map(|f| f.key.clone());
        if let Some(key) = found {
            save.guests[i].key = key;
        }
    }
}

/// What is built next, and what it costs.
pub fn next(save: &BrickSave, friends: &[Friend]) -> Option<(Landmark, u64)> {
    let night = save.night();
    let landmark = Landmark::ALL.into_iter().filter(|l| l.opens_in() <= night).find(|l| match l {
        Landmark::Guests => save.guests.len() < GUESTS && homeless(save, friends).next().is_some(),
        _ => !save.has(*l),
    })?;
    Some((landmark, price(save, landmark)))
}

pub fn price(save: &BrickSave, landmark: Landmark) -> u64 {
    let base = match landmark {
        Landmark::Guests => grown(landmark.base(), 160, save.guests.len().min(GUESTS) as u32),
        _ => landmark.base(),
    };
    // A Night's prices are five times the last one's.
    (1..save.night().min(64)).fold(base, |p, _| p.saturating_mul(5))
}

/// Build the next landmark, if there are bricks for it. The shells only come
/// the first time it is ever built.
pub fn build(save: &mut IglooSave, friends: &[Friend]) -> Option<(Landmark, Gain)> {
    let (landmark, price) = next(&save.bricks, friends)?;
    if save.bricks.bricks < price {
        return None;
    }
    let guest = homeless(&save.bricks, friends).next().map(|f| Guest { key: f.key.clone(), name: f.owner.clone() });
    let b = &mut save.bricks;
    b.bricks -= price;
    let first = if landmark == Landmark::Guests {
        b.guests.push(guest?);
        let new = b.guests.len() as u32 > b.guests_paid;
        b.guests_paid = b.guests_paid.max(b.guests.len() as u32);
        new
    } else {
        b.built.push(landmark);
        let new = !b.paid.contains(&landmark);
        if new {
            b.paid.push(landmark);
        }
        new
    };
    let shells = if first { economy::earn_small(save, landmark.shells()) } else { 0 };
    Some((landmark, Gain { bricks: 0, shells }))
}

// -------------------------------------------------------------- Visitors ---

/// In Banada now, or `standing`: their buddy is by your igloo on a visit.
fn visiting_now(friend: &Friend, standing: Option<&str>) -> bool {
    friend.here || standing == Some(friend.key.as_str())
}

/// The friends who have an igloo and are visiting (`visiting_now`).
pub fn visitors<'a>(save: &IglooSave, friends: &'a [Friend]) -> Vec<&'a Friend> {
    // The first guest stands by the igloo; the others wait their turn.
    let standing = save.guests.first().map(|g| g.from.as_str());
    friends.iter().filter(|f| visiting_now(f, standing) && save.bricks.guests.iter().any(|g| g.key == f.key)).take(GUESTS).collect()
}

/// Wave at a visitor: once a day, ten minutes of the crew's work. With no
/// crew there is nothing to give, and the day's wave is kept.
pub fn wave(save: &mut IglooSave) -> Option<Gain> {
    if save.today.waved || base_rate(&save.bricks) == 0 {
        return None;
    }
    save.today.waved = true;
    let bricks = base_rate(&save.bricks).saturating_mul(WAVE_MINUTES);
    Some(add(save, bricks))
}

// ------------------------------------------------------------------ Thaw ---

pub fn can_thaw(save: &BrickSave) -> bool {
    save.has(Landmark::Tower)
}

/// The memories that can still be taken.
pub fn memories(save: &BrickSave) -> impl Iterator<Item = Memory> + '_ {
    Memory::ALL.into_iter().filter(|m| match m {
        Memory::EarlyRisers => true,
        Memory::LongNights => save.long_nights < LONG_NIGHTS,
        Memory::WarmMittens => !save.warm_mittens,
    })
}

/// The village melts: a frost star for each landmark, a memory, a snow globe.
/// Bricks, crew and tools go; guest igloos stay. `day`: Banada's day.
pub fn thaw(save: &mut IglooSave, memory: Memory, day: u32) -> Option<Gain> {
    if !can_thaw(&save.bricks) || !memories(&save.bricks).any(|m| m == memory) {
        return None;
    }
    let b = &mut save.bricks;
    let landmarks = b.standing();
    let friends = b.guests.iter().map(|g| g.name.clone()).filter(|n| !n.is_empty()).collect();
    b.globes.push(Globe { night: b.night(), day, landmarks, friends });
    let over = b.globes.len().saturating_sub(GLOBES);
    b.globes.drain(..over);
    b.stars = b.stars.saturating_add(landmarks);
    b.night = b.night().saturating_add(1);
    match memory {
        Memory::EarlyRisers => b.early_risers = b.early_risers.saturating_add(1),
        Memory::LongNights => b.long_nights += 1,
        Memory::WarmMittens => b.warm_mittens = true,
    }
    (b.bricks, b.carry, b.crew, b.tools) = (0, 0, [0; 6], [0; 2]);
    b.crew[Crew::Snowman as usize] = b.early_risers.saturating_mul(EARLY_SNOWMEN);
    b.built.clear();
    let first = !std::mem::replace(&mut b.thaw_paid, true);
    let shells = if first { economy::earn_small(save, economy::FIRST_THAW) } else { 0 };
    Some(Gain { bricks: 0, shells })
}

#[cfg(test)]
mod tests;

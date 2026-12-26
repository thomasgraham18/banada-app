//! Brick by Brick, the idle game: the buddy cuts snow bricks, a crew keeps
//! cutting, and the village earns shells, which pay for more crew, tools,
//! landmarks and the pages of Mr. Walrus's ledger. All whole numbers,
//! saturating, so an edited file can't make it panic. Nothing here reads a
//! clock: the caller says how long went by, or what time it is.
//!
//! Every shell the village earns comes in through `economy::earn`.

use banada_core::{buddy::Friend, shells::Shells};
use serde::{Deserialize, Serialize};

use super::{economy, save::IglooSave};

/// The small pile Mr. Walrus leaves a village that hasn't started: enough for
/// the first landmark, beside one snowman.
pub const HEAD_START: u32 = 200;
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
/// Each landmark standing and each frost star, in percent.
pub const STAR_PERCENT: u64 = 10;
/// What each level of the mittens adds to a tap, in percent.
pub const MITTEN_PERCENT: u64 = 50;
/// What each level of the ice pick adds to a flurry, in ms.
pub const PICK_MS: u64 = 20_000;
/// The crew works on for this long while Banada is away, in seconds.
pub const AWAY_CAP: u64 = 24 * HOUR;
const HOUR: u64 = 3_600;
/// What each Long nights memory adds, and how many count.
pub const LONG_NIGHT: u64 = 2 * HOUR;
pub const LONG_NIGHTS: u32 = 2;
/// Away time paid in one Banada day, in seconds, while the clock is under
/// suspicion (`BrickSave::forgot`). Any other day may also hold the night it
/// began with (`away_left`).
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
/// Pages in Mr. Walrus's ledger; each doubles what the village earns.
pub const PAGES: u32 = 191;
/// Page `k` (from 0) costs `PAGE_BASE * (PAGE_UP / 100)^k`.
const PAGE_BASE: u64 = 300_000_000;
const PAGE_UP: u32 = 214;
/// The village works this long before a page can be signed: the first, what
/// each later one adds, and the most.
const PAGE_FIRST_MS: u64 = 4 * HOUR * 1_000;
const PAGE_ADDS_MS: u64 = HOUR * 1_500;
const PAGE_MOST_MS: u64 = 40 * HOUR * 1_000;
/// From this Night on the landmarks cost the same.
const DEAREST_NIGHT: u32 = 23;
/// A tap is at least this part of a minute's work.
const TAP_PART: u64 = 2_000;
/// Snow globes kept.
pub const GLOBES: usize = 24;
/// Snowmen each Early risers memory starts a Night with.
pub const EARLY_SNOWMEN: u32 = 5;
pub const TOOL_LEVELS: u32 = 3;
/// `carry` is in these: a shell a minute for a millisecond, in thousandths.
const SHELL: u64 = 1_000 * 60_000;
/// A save from before the village earned shells counted `carry` in tenths
/// more: a percent, not a thousandth.
const BRICK_BEFORE: u64 = 100 * 60_000;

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

    /// Shells a minute, each, before doublings and boosts.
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

    /// The least each level costs.
    fn floors(self) -> [u32; TOOL_LEVELS as usize] {
        match self {
            Tool::Mittens => [50, 500, 5_000],
            Tool::IcePick => [2_000, 20_000, 200_000],
        }
    }

    /// Each level's price in minutes of the village's work, so it still means
    /// something when the village is big. Low, because a Thaw takes the tools:
    /// at a hundred taps a day the ice pick pays for itself in days.
    fn minutes(self) -> [u64; TOOL_LEVELS as usize] {
        match self {
            Tool::Mittens => [2, 5, 10],
            Tool::IcePick => [5, 10, 20],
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

    /// In shells, on the first Night. For guest igloos: the first one.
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

fn is_zero(n: &u64) -> bool {
    *n == 0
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
    /// Bricks laid by hand, ever.
    pub laid: u64,
    /// The bricks of a save from when they were their own money. Read once
    /// (`from_bricks`), never written again.
    #[serde(rename = "bricks", skip_serializing)]
    pub bricks_before: Option<u64>,
    /// What those bricks came to, until the player has read the note about it.
    pub walrus_bought: Shells,
    /// Work not yet a whole shell (see `SHELL`).
    pub carry: u64,
    /// How many of each `Crew`.
    pub crew: [u32; 6],
    /// Each `Tool`'s level.
    pub tools: [u32; 2],
    /// Built this Night (guest igloos are in `guests`).
    #[serde(deserialize_with = "super::save::known")]
    pub built: Vec<Landmark>,
    /// These stay through a Thaw.
    pub guests: Vec<Guest>,
    /// Ever built. Landmarks once paid shells the first time; kept so that
    /// saves from then still load.
    #[serde(deserialize_with = "super::save::known")]
    pub paid: Vec<Landmark>,
    pub guests_paid: u32,
    /// The Night after the first is 2; 0 counts as 1.
    pub night: u32,
    pub stars: u32,
    /// The guest igloos standing had their frost star at the last Thaw, so
    /// they give nothing on top of it until the next. `None`: no Thaw since
    /// landmarks paid at once (`settle_guest_star` reads an older one).
    pub guest_star: Option<bool>,
    pub early_risers: u32,
    pub long_nights: u32,
    pub warm_mittens: bool,
    pub globes: Vec<Globe>,
    pub thaw_paid: bool,
    /// Pages of Mr. Walrus's ledger signed.
    pub pages: u32,
    /// Village work since the last page, in ms.
    pub read_ms: u64,
    /// When the crew was last seen at work, in seconds since 1970.
    pub last: u64,
    /// The latest `last` that was forgotten because the clock went far back:
    /// until the clock is well past it, the same hours could be paid again.
    #[serde(skip_serializing_if = "is_zero")]
    pub forgot: u64,
    /// Mr. Walrus's head start was given. Once, ever.
    pub head_start: bool,
    /// The number names the purse has reached, the newest last.
    pub names: Vec<Named>,
    /// The highest name seen (`Shells::name`), and the highest made a fuss of.
    pub named: u32,
    pub cheered: u32,
    /// The names the purse had before anyone was counting were passed over.
    pub names_counted: bool,
    /// The day Mr. Walrus closed his full ledger and gave it away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book_closed: Option<String>,
}

/// A number name, and the day the purse first reached it.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    pub step: u32,
    pub day: String,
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

    /// Landmarks and frost stars that speed the crew up: each landmark from
    /// the moment it stands, and for good once a Thaw has made it a star.
    /// Guest igloos stay through a Thaw, so theirs isn't counted twice.
    pub fn boosts(&self) -> u64 {
        let starred = self.guest_star == Some(true) && self.has(Landmark::Guests);
        u64::from(self.stars) + u64::from(self.standing() - u32::from(starred))
    }

    /// Whether a save from before landmarks paid at once had guest igloos at
    /// its last Thaw, read off that Winter's snow globe: the tower needs every
    /// other landmark first, so any more than those were the guest igloos.
    pub(super) fn settle_guest_star(&mut self) {
        if self.guest_star.is_some() || self.night() == 1 {
            return;
        }
        let had = match self.globes.last() {
            Some(globe) => globe.landmarks as usize > Landmark::ALL.iter().filter(|l| **l != Landmark::Guests && l.opens_in() <= globe.night).count(),
            None => true,
        };
        self.guest_star = Some(had);
    }

    pub fn has_crew(&self) -> bool {
        self.crew.iter().any(|n| *n > 0)
    }
}

// ---------------------------------------------------------------- Prices ---

/// The scale of `Grown::x`: fifteen decimals.
const DECIMALS: u32 = 15;

/// `base * (up/100)^n` for n = 0, 1, 2, ... as a `u128` mantissa with a
/// decimal exponent, so a step is one multiplication and one division.
#[derive(Clone, Copy)]
struct Grown {
    x: u128,
    /// The value is `x * 10^(exp - DECIMALS)`.
    exp: u32,
    up: u128,
}

impl Grown {
    fn new(base: u64, up: u32) -> Grown {
        Grown { x: u128::from(base) * 10u128.pow(DECIMALS), exp: 0, up: u128::from(up) }
    }

    /// Past every amount of shells: no need to go on.
    fn over(&self) -> bool {
        self.exp >= 80
    }

    fn step(&mut self) {
        while self.x > u128::MAX / self.up {
            self.x /= 10;
            self.exp += 1;
        }
        self.x = self.x * self.up / 100;
    }

    /// The value times `10^tens`, rounded up; `Shells::MAX` past it.
    fn value(&self, tens: u32) -> Shells {
        let exp = self.exp.saturating_add(tens);
        if exp < DECIMALS {
            return wide(self.x.div_ceil(10u128.pow(DECIMALS - exp)));
        }
        // Nineteen tens at a time: as many as a `u64` holds.
        let (mut n, mut left) = (wide(self.x), (exp - DECIMALS).min(80));
        while left > 0 {
            let now = left.min(19);
            n = n.times(10u64.pow(now));
            left -= now;
        }
        n
    }
}

fn wide(n: u128) -> Shells {
    Shells::from((n >> 64) as u64).times(1 << 32).times(1 << 32) + Shells::from(n as u64)
}

/// `base * (up/100)^n * 10^tens`, rounded up, saturating.
pub(super) fn grown(base: u64, up: u32, n: u32, tens: u32) -> Shells {
    let mut price = Grown::new(base, up);
    for _ in 0..n {
        price.step();
        if price.over() {
            return Shells::MAX;
        }
    }
    price.value(tens)
}

// ------------------------------------------------------------------ Crew ---

const CREW_UP: u32 = 115;

/// How often a crew of `n` has doubled: at 25, 50, 100, then every 100 more.
pub fn doublings(n: u32) -> u32 {
    u32::from(n >= 25) + u32::from(n >= 50) + u32::from(n >= 100) + n.saturating_sub(100) / 100
}

/// How many more of a kind until it doubles again.
pub fn to_next_doubling(save: &BrickSave, crew: Crew) -> u32 {
    let n = save.count(crew);
    let next = match n {
        0..25 => 25,
        25..50 => 50,
        50..100 => 100,
        _ => (n / 100).saturating_add(1).saturating_mul(100),
    };
    next.saturating_sub(n)
}

pub fn crew_price(save: &BrickSave, crew: Crew) -> Shells {
    grown(crew.base(), CREW_UP, save.count(crew), 0)
}

/// The prices of the next ones of a kind, one by one, for as long as they can
/// be paid at all.
fn crew_prices(save: &BrickSave, crew: Crew) -> impl Iterator<Item = Shells> {
    let mut price = Grown::new(crew.base(), CREW_UP);
    let have = save.count(crew);
    for _ in 0..have {
        price.step();
        if price.over() {
            break;
        }
    }
    std::iter::from_fn(move || {
        let now = price.value(0);
        (!price.over() && now < Shells::MAX).then(|| {
            price.step();
            now
        })
    })
    .take((u32::MAX - have) as usize)
}

/// What the next `k` cost together: the sum of the `k` single prices.
/// `Shells::MAX`: they can't be had.
pub fn crew_price_for(save: &BrickSave, crew: Crew, k: u32) -> Shells {
    let (sum, n) = crew_prices(save, crew).take(k as usize).fold((Shells::ZERO, 0u32), |(sum, n), p| (sum + p, n + 1));
    if n < k { Shells::MAX } else { sum }
}

/// How many of a kind the purse affords.
pub fn most(save: &IglooSave, crew: Crew) -> u32 {
    if !crew_shows(save, crew) {
        return 0;
    }
    let mut left = save.shells;
    crew_prices(&save.bricks, crew).take_while(|p| left.pay(*p)).count() as u32
}

/// A kind shows once the one before it is owned or affordable.
pub fn crew_shows(save: &IglooSave, crew: Crew) -> bool {
    let i = crew as usize;
    let had = &save.bricks.crew;
    i == 0 || had[i] > 0 || had[i - 1] > 0 || save.shells >= crew_price(&save.bricks, Crew::ALL[i - 1])
}

/// Hire `k` of a kind, all or none.
pub fn hire(save: &mut IglooSave, crew: Crew, k: u32, now: u64) -> bool {
    if k == 0 || !crew_shows(save, crew) {
        return false;
    }
    let price = crew_price_for(&save.bricks, crew, k);
    if price == Shells::MAX || !save.shells.pay(price) {
        return false;
    }
    // The first helper starts now, not when somebody was last here.
    if !save.bricks.has_crew() {
        save.bricks.last = now;
    }
    let n = &mut save.bricks.crew[crew as usize];
    *n = n.saturating_add(k);
    true
}

/// The next level's price: minutes of the village's work, in round figures,
/// and never less than the floor. `None`: there is no next level.
pub fn tool_price(save: &IglooSave, tool: Tool) -> Option<Shells> {
    let level = save.bricks.level(tool) as usize;
    let floor = *tool.floors().get(level)?;
    Some(economy::two_figures(minutes_of_work(save, tool.minutes()[level])).max(Shells::from(floor)))
}

pub fn buy_tool(save: &mut IglooSave, tool: Tool) -> bool {
    let Some(price) = tool_price(save, tool) else { return false };
    if !save.shells.pay(price) {
        return false;
    }
    save.bricks.tools[tool as usize] = save.bricks.level(tool) + 1;
    true
}

/// How long a flurry lasts, in ms.
pub fn flurry_ms(save: &BrickSave) -> u64 {
    FLURRY_MS + PICK_MS * u64::from(save.level(Tool::IcePick))
}

/// Shells a tap. `stage`: 0 for a hatchling to 3. The mittens make it half as
/// strong again for each level, rounded up.
pub fn tap_power(save: &IglooSave, stage: u32) -> Shells {
    let b = &save.bricks;
    let warm = if b.warm_mittens { 2 } else { 1 };
    let hands = Shells::from((1 + u64::from(stage.min(3))) * warm);
    let plain = hands.max(base_rate(save).div_rem(TAP_PART).0.times(warm));
    let level = b.level(Tool::Mittens);
    let percent = 100 + MITTEN_PERCENT * u64::from(level);
    // Every pair does something, also while a tap is a single shell.
    (plain.times(percent) + Shells::from(99u32)).div_rem(100).0.max(plain + Shells::from(level))
}

/// Shells a minute with no flurry and nobody visiting: what the crew does
/// while away, and what loads, waves and payouts are measured in.
pub fn base_rate(save: &IglooSave) -> Shells {
    rate(save, 0, false)
}

/// Shells a minute now.
pub fn rate(save: &IglooSave, visitors: usize, flurry: bool) -> Shells {
    thousandths(save, visitors).part(if flurry { 2 } else { 1 }, 1_000)
}

/// The base rate for `minutes`.
pub fn minutes_of_work(save: &IglooSave, minutes: u64) -> Shells {
    thousandths(save, 0).part(minutes, 1_000)
}

/// Every kind's rate times how many and its doublings.
fn crew_sum(save: &BrickSave) -> Shells {
    Crew::ALL.iter().map(|c| crew_rate(save, *c)).sum()
}

/// What one kind makes a minute, before pages and boosts.
pub fn crew_rate(save: &BrickSave, crew: Crew) -> Shells {
    let n = save.count(crew);
    doubled(Shells::from(crew.rate()).times(u64::from(n)), doublings(n))
}

fn doubled(n: Shells, times: u32) -> Shells {
    let (mut n, mut left) = (n, times.min(256));
    while left > 0 && !n.is_zero() {
        let now = left.min(63);
        n = n.times(1 << now);
        left -= now;
    }
    n
}

/// Shells a minute, in thousandths: the crew, doubled by each page, then a
/// percentage for stars and visitors, then a tenth more for each prestige.
fn thousandths(save: &IglooSave, visitors: usize) -> Shells {
    boosted(save, crew_sum(&save.bricks), visitors)
}

fn boosted(save: &IglooSave, made: Shells, visitors: usize) -> Shells {
    let b = &save.bricks;
    let percent = 100 + STAR_PERCENT * b.boosts() + VISITOR_PERCENT * visitors.min(GUESTS) as u64;
    doubled(made, b.pages.min(PAGES)).times(percent).times(10 + u64::from(save.rank.prestige()))
}

// ------------------------------------------------------------- What it says ---

/// Whole minutes until the village has earned `price` by itself. 0: the purse
/// holds it. `None`: it earns nothing yet.
pub fn wait(save: &IglooSave, price: Shells, visitors: usize) -> Option<u64> {
    minutes_to(price.saturating_sub(save.shells), rate(save, visitors, false))
}

/// What hiring `k` more of a kind would add a minute, with every boost.
pub fn gain_of(save: &IglooSave, crew: Crew, k: u32, visitors: usize) -> Shells {
    let mut more = save.bricks.clone();
    let n = &mut more.crew[crew as usize];
    *n = n.saturating_add(k);
    let after = boosted(save, crew_sum(&more), visitors);
    after.saturating_sub(thousandths(save, visitors)).part(1, 1_000)
}

/// What the crew makes a minute before the village's and friends' percentages.
#[cfg(test)]
pub fn crew_made(save: &IglooSave) -> Shells {
    let b = &save.bricks;
    doubled(crew_sum(b), b.pages.min(PAGES)).times(10 + u64::from(save.rank.prestige())).part(1, 10)
}

/// Whole minutes until the village's own work fills the day's order.
pub fn order_left(save: &IglooSave, visitors: usize) -> Option<u64> {
    let (_, part) = order(save);
    let left = load(save).times(u64::from(LOADS)).part(((1.0 - part.min(1.0)) * 1_000.0) as u64, 1_000);
    minutes_to(left, rate(save, visitors, false))
}

// ----------------------------------------------------------------- Shells ---

/// What a change brought in: what the village made, and what was paid on top
/// (the day's first, the day's order, the first Thaw).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Gain {
    pub made: Shells,
    pub bonus: Shells,
}

/// How big one load of today's order is.
pub fn load(save: &IglooSave) -> Shells {
    base_rate(save).times(LOAD_MINUTES).max(Shells::from(LOAD_LEAST))
}

/// Loads of today's order delivered, and how far the whole order is (0 to 1).
pub fn order(save: &IglooSave) -> (u32, f32) {
    let loads = save.today.loads.min(LOADS);
    let part = if loads == LOADS { 0.0 } else { save.today.load_made.ratio(load(save)) };
    (loads, (loads as f32 + part) / LOADS as f32)
}

/// The village made this, however it did: it counts towards the order.
fn add(save: &mut IglooSave, made: Shells) -> Gain {
    let given = economy::earn(save, made);
    let each = load(save);
    let today = &mut save.today;
    today.load_made += made;
    while today.loads < LOADS && today.load_made.pay(each) {
        today.loads += 1;
    }
    let bonus = if today.loads >= LOADS { economy::brick_order(save) } else { Shells::ZERO };
    Gain { made: given, bonus }
}

/// The crew works for `ms`, `flurry_ms` of them twice as hard. What isn't a
/// whole shell yet waits in `carry`, so ticking often makes or loses nothing.
pub fn work(save: &mut IglooSave, ms: u64, flurry_ms: u64, visitors: usize) -> Gain {
    if save.bricks.has_crew() {
        save.bricks.read_ms = save.bricks.read_ms.saturating_add(ms);
    }
    let ms = ms.saturating_add(flurry_ms.min(ms));
    // Divided before multiplying: nothing near a full purse overflows.
    let (whole, rest) = thousandths(save, visitors).div_rem(SHELL);
    let rest = u128::from(rest) * u128::from(ms) + u128::from(save.bricks.carry);
    save.bricks.carry = (rest % u128::from(SHELL)) as u64;
    let made = whole.times(ms) + Shells::from(u64::try_from(rest / u128::from(SHELL)).unwrap_or(u64::MAX));
    add(save, made)
}

/// A save from when bricks were their own money: they become shells, one for
/// one. Does nothing to any other.
pub(super) fn from_bricks(save: &mut IglooSave) {
    let Some(bricks) = save.bricks.bricks_before.take() else { return };
    save.shells += Shells::from(bricks);
    save.bricks.walrus_bought += Shells::from(bricks);
    save.bricks.carry = (save.bricks.carry % BRICK_BEFORE) * (SHELL / BRICK_BEFORE);
    // `replays` counted shells then, and counts paid replays now.
    save.today.replays = save.today.replays.div_ceil(economy::REPLAY);
}

/// Banada is open and the crew was seen at work. A clock set back doesn't move
/// this back, so setting it forward again earns nothing twice.
pub fn seen(save: &mut BrickSave, now: u64) {
    if now < save.last && save.last - now > AHEAD {
        (save.forgot, save.last) = (save.forgot.max(save.last), now);
    }
    save.last = save.last.max(now);
}

/// A tap that counted.
pub fn tap(save: &mut IglooSave, stage: u32) -> Gain {
    let day = economy::brick_day(save);
    save.bricks.laid = save.bricks.laid.saturating_add(1);
    let mut gain = add(save, tap_power(save, stage));
    gain.bonus += day;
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
    /// `lasts`: how long a flurry it fills goes on (`flurry_ms`).
    pub fn tap(&mut self, now: u64, lasts: u64) -> bool {
        self.taps.retain(|t| now.saturating_sub(*t) < 1_000);
        if self.taps.len() >= TAPS_A_SECOND {
            return false;
        }
        self.taps.push(now);
        if self.left == 0 {
            (self.meter, self.quiet) = (self.meter + 1, 0);
            if self.meter >= FLURRY_TAPS {
                self.left = lasts;
            }
        }
        true
    }
}

// ----------------------------------------------------------------- Start ---

/// A village nobody has started yet.
fn untouched(save: &BrickSave) -> bool {
    !save.has_crew()
        && save.tools == [0; 2]
        && save.built.is_empty()
        && save.paid.is_empty()
        && save.guests.is_empty()
        && save.guests_paid == 0
        && save.globes.is_empty()
        && save.night() == 1
        && save.pages == 0
}

pub fn head_start_due(save: &BrickSave) -> bool {
    !save.head_start && untouched(save)
}

/// The first time the page opens: one snowman and `HEAD_START` shells.
/// Nothing for a village that already has anything.
pub fn head_start(save: &mut IglooSave, now: u64) -> Option<Shells> {
    if !head_start_due(&save.bricks) {
        return None;
    }
    save.bricks.head_start = true;
    save.bricks.crew[Crew::Snowman as usize] = 1;
    save.bricks.last = now;
    Some(economy::earn(save, HEAD_START))
}

// ----------------------------------------------------------------- Names ---

/// Does `names_heard` have something to write down?
pub fn names_due(save: &IglooSave) -> bool {
    !save.bricks.names_counted || save.shown().name().is_some_and(|(step, _)| step > save.bricks.named)
}

/// Write down a name the purse has just reached. What it already had the
/// first time of asking gets no fuss.
pub fn names_heard(save: &mut IglooSave, day: &str) {
    let step = save.shown().name().map_or(0, |(step, _)| step);
    let b = &mut save.bricks;
    if !b.names_counted {
        b.names_counted = true;
        (b.named, b.cheered) = (step, step);
    } else if step > b.named {
        b.named = step;
        b.names.push(Named { step, day: day.to_owned() });
    }
}

// ----------------------------------------------------------------- Goals ---

/// Something the village can buy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aim {
    Crew(Crew),
    Tool(Tool),
    Landmark(Landmark),
    /// The next page of the ledger.
    Page,
}

/// What the purse buys now, or how near it is to the nearest thing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Buys {
    Enough { aim: Aim, count: u32 },
    Toward { aim: Aim, percent: u32 },
}

/// The next of everything there is to buy, one of each, and its price. The
/// ledger's page is in only while it can't be signed yet or once it can.
fn on_sale(save: &IglooSave, friends: &[Friend]) -> Vec<(Aim, Shells)> {
    let mut all: Vec<(Aim, Shells)> = Crew::ALL.into_iter().filter(|c| crew_shows(save, *c)).map(|c| (Aim::Crew(c), crew_price(&save.bricks, c))).collect();
    all.extend(Tool::ALL.into_iter().filter_map(|t| tool_price(save, t).map(|p| (Aim::Tool(t), p))));
    all.extend(next(&save.bricks, friends).map(|(l, p)| (Aim::Landmark(l), p)));
    if save.bricks.pages < PAGES && save.bricks.has_crew() {
        all.push((Aim::Page, page_price(&save.bricks)));
    }
    all.retain(|(_, price)| *price < Shells::MAX);
    all
}

/// The one thing to say the purse is good for: a page that can be signed, then
/// the next landmark, then the best crew it can hire, then a tool; with none
/// of those, how far it is to the cheapest thing.
pub fn buys(save: &IglooSave, friends: &[Friend]) -> Option<Buys> {
    let enough = |aim, count| Some(Buys::Enough { aim, count });
    if page_ready(save) == Ready::Yes {
        return enough(Aim::Page, 1);
    }
    if let Some((landmark, _)) = next(&save.bricks, friends).filter(|(_, price)| save.shells >= *price && *price < Shells::MAX) {
        return enough(Aim::Landmark(landmark), 1);
    }
    if let Some((crew, count)) = Crew::ALL.into_iter().rev().map(|c| (c, most(save, c))).find(|(_, n)| *n > 0) {
        return enough(Aim::Crew(crew), count);
    }
    if let Some(tool) = Tool::ALL.into_iter().find(|t| tool_price(save, *t).is_some_and(|p| save.shells >= p)) {
        return enough(Aim::Tool(tool), 1);
    }
    let (aim, price) = on_sale(save, friends).into_iter().filter(|(aim, price)| *aim != Aim::Page && *price > save.shells).min_by_key(|(_, price)| *price)?;
    Some(Buys::Toward { aim, percent: (save.shells.ratio(price) * 100.0) as u32 })
}

/// Whole minutes, rounded up, to earn `short` at `rate` a minute.
fn minutes_to(short: Shells, rate: Shells) -> Option<u64> {
    if short.is_zero() {
        return Some(0);
    }
    if rate.is_zero() {
        return None;
    }
    if short <= rate {
        return Some(1);
    }
    let part = f64::from(rate.ratio(short));
    // A hair off, so a whole number of minutes isn't rounded up to the next.
    Some(if part > 0.0 { (1.0 / part - 1e-4).ceil() as u64 } else { u64::MAX })
}

// ------------------------------------------------------------------ Away ---

/// How long the crew works on by itself, in seconds.
pub fn away_cap(save: &BrickSave) -> u64 {
    AWAY_CAP + LONG_NIGHT * u64::from(save.long_nights.min(LONG_NIGHTS))
}

/// Seconds of away work this Banada day still pays, the crew having just been
/// `seen`. An honest day hardly ever reaches the end of it: a gap that began the
/// day before, and then less than a day.
fn away_left(save: &IglooSave) -> u64 {
    let b = &save.bricks;
    let again = b.forgot > 0 && b.last < b.forgot.saturating_add(AHEAD);
    let night = if again { 0 } else { away_cap(b) };
    (AWAY_A_DAY + night).saturating_sub(save.today.away)
}

/// "While you were away".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Away {
    /// How long the crew cut, in seconds.
    pub seconds: u64,
    pub gain: Gain,
}

/// What a haul brought, job by job, for Home to count up.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Haul {
    /// Everything that was paid: the rows add up to it.
    pub total: Shells,
    pub rows: Vec<(&'static str, Shells)>,
}

/// `gain` by who brought it: the crew's share of what they made, in the
/// crew's order, and the daily bonus. Only for showing: all of it has been
/// paid already.
pub fn haul_of(save: &BrickSave, gain: Gain) -> Haul {
    let rates: Vec<(Crew, Shells)> = Crew::ALL.into_iter().map(|c| (c, crew_rate(save, c))).filter(|(_, r)| !r.is_zero()).collect();
    let sum: Shells = rates.iter().map(|r| r.1).sum();
    let mut rows: Vec<(&'static str, Shells)> = rates.iter().map(|(c, r)| (c.label(), gain.made.part((f64::from(r.ratio(sum)) * 1e6) as u64, 1_000_000))).collect();
    // What rounding left goes to the biggest earner, so that the rows add up.
    if let Some(most) = (0..rows.len()).max_by_key(|i| rows[*i].1) {
        let others: Shells = rows.iter().enumerate().filter(|(i, _)| *i != most).map(|(_, r)| r.1).sum();
        rows[most].1 = gain.made.saturating_sub(others);
    } else if !gain.made.is_zero() {
        rows.push(("Your crew", gain.made));
    }
    rows.retain(|r| !r.1.is_zero());
    if !gain.bonus.is_zero() {
        rows.push(("Daily bonus", gain.bonus));
    }
    Haul { total: gain.made + gain.bonus, rows }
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
    let seconds = gap.min(away_cap(&save.bricks)).min(away_left(save));
    if seconds == 0 {
        return None;
    }
    save.today.away += seconds;
    let day = economy::brick_day(save);
    let mut gain = work(save, seconds * 1_000, 0, 0);
    gain.bonus += day;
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
pub fn next(save: &BrickSave, friends: &[Friend]) -> Option<(Landmark, Shells)> {
    let night = save.night();
    let landmark = Landmark::ALL.into_iter().filter(|l| l.opens_in() <= night).find(|l| match l {
        Landmark::Guests => save.guests.len() < GUESTS && homeless(save, friends).next().is_some(),
        _ => !save.has(*l),
    })?;
    Some((landmark, price(save, landmark)))
}

pub fn price(save: &BrickSave, landmark: Landmark) -> Shells {
    let base = match landmark {
        Landmark::Guests => grown(landmark.base(), 160, save.guests.len().min(GUESTS) as u32, 0),
        _ => Shells::from(landmark.base()),
    };
    // A Night's prices are a thousand times the last one's, up to where the
    // tower still fits in a purse: the Thaw never stops.
    (1..save.night().min(DEAREST_NIGHT)).fold(base, |p, _| p.times(1_000))
}

/// Build the next landmark, if there are shells for it. It speeds the crew up
/// from now on (`BrickSave::boosts`).
pub fn build(save: &mut IglooSave, friends: &[Friend]) -> Option<Landmark> {
    let (landmark, price) = next(&save.bricks, friends)?;
    if price == Shells::MAX || save.shells < price {
        return None;
    }
    let guest = homeless(&save.bricks, friends).next().map(|f| Guest { key: f.key.clone(), name: f.owner.clone() });
    if !save.shells.pay(price) {
        return None;
    }
    let b = &mut save.bricks;
    if landmark == Landmark::Guests {
        b.guests.push(guest?);
        b.guests_paid = b.guests_paid.max(b.guests.len() as u32);
    } else {
        b.built.push(landmark);
        if !b.paid.contains(&landmark) {
            b.paid.push(landmark);
        }
    }
    Some(landmark)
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
    if save.today.waved || base_rate(save).is_zero() {
        return None;
    }
    save.today.waved = true;
    let made = base_rate(save).times(WAVE_MINUTES);
    Some(add(save, made))
}

// ---------------------------------------------------------------- Ledger ---

/// Can the next page of the ledger be signed?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ready {
    /// Not until the village has worked this much longer.
    No { hours_left: u32, ms_left: u64 },
    /// This many shells short.
    Short(Shells),
    Yes,
    /// Every page is signed.
    Full,
}

pub fn page_price(save: &BrickSave) -> Shells {
    grown(PAGE_BASE, PAGE_UP, save.pages.min(PAGES), 0)
}

pub fn page_ready(save: &IglooSave) -> Ready {
    let b = &save.bricks;
    if b.pages >= PAGES {
        return Ready::Full;
    }
    let needed = (PAGE_FIRST_MS + PAGE_ADDS_MS * u64::from(b.pages)).min(PAGE_MOST_MS);
    let ms_left = needed.saturating_sub(b.read_ms);
    if ms_left > 0 {
        return Ready::No { hours_left: ms_left.div_ceil(HOUR * 1_000) as u32, ms_left };
    }
    match page_price(b).checked_sub(save.shells) {
        Some(short) if !short.is_zero() => Ready::Short(short),
        _ => Ready::Yes,
    }
}

/// Sign the next page: everything the village earns doubles.
pub fn sign_page(save: &mut IglooSave) -> bool {
    if page_ready(save) != Ready::Yes || !save.shells.pay(page_price(&save.bricks)) {
        return false;
    }
    save.bricks.pages += 1;
    save.bricks.read_ms = 0;
    true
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

/// The village melts: a frost star for each landmark (so its boost stays), a memory, a snow globe.
/// Crew and tools go; guest igloos, the shells and the ledger stay. `day`:
/// Banada's day.
pub fn thaw(save: &mut IglooSave, memory: Memory, day: u32) -> Option<Gain> {
    if !can_thaw(&save.bricks) || !memories(&save.bricks).any(|m| m == memory) {
        return None;
    }
    // Worked out while the village still stands.
    let reward = if save.bricks.thaw_paid { Shells::ZERO } else { economy::worth(save, economy::FIRST_THAW_MINUTES, economy::FIRST_THAW) };
    let b = &mut save.bricks;
    let landmarks = b.standing();
    let friends = b.guests.iter().map(|g| g.name.clone()).filter(|n| !n.is_empty()).collect();
    b.globes.push(Globe { night: b.night(), day, landmarks, friends });
    let over = b.globes.len().saturating_sub(GLOBES);
    b.globes.drain(..over);
    b.stars = b.stars.saturating_add(landmarks);
    b.guest_star = Some(!b.guests.is_empty());
    b.night = b.night().saturating_add(1);
    match memory {
        Memory::EarlyRisers => b.early_risers = b.early_risers.saturating_add(1),
        Memory::LongNights => b.long_nights += 1,
        Memory::WarmMittens => b.warm_mittens = true,
    }
    (b.crew, b.tools) = ([0; 6], [0; 2]);
    b.crew[Crew::Snowman as usize] = b.early_risers.saturating_mul(EARLY_SNOWMEN);
    b.built.clear();
    b.thaw_paid = true;
    let bonus = economy::earn(save, reward);
    Some(Gain { made: Shells::ZERO, bonus })
}

#[cfg(test)]
mod tests;

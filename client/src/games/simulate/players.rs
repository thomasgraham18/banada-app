//! A simulated friend: when they open Banada and what they do there (`Habit`),
//! how they spend (`Taste`), and what has opened for them yet (`Scenario`, on
//! top of the app's own `Opened`). A new kind of player is one more row of
//! `PROFILES`.

use banada_core::{
    buddy::{Buddy, Card, Friend, Stage},
    gamenight::Due,
    odds::{by_the_book, Move},
    shells::Shells,
    village::Decor,
};
use banada_ui::{chip_sets::ChipSet, decks::Deck, finish::MOST, Item};

use super::{date, headline::Number, midnight, weekday, Rng, Section, DAY};
use crate::{
    games::{
        blackjack as rules,
        decks,
        bricks::{self, Crew, Landmark, Memory, Ready, Tool},
        by_book, economy,
        finishes::{self, Thing},
        levels, market,
        save::IglooSave,
        village,
    },
    services::{deeds::Deed, notify::Notifications, settings::SettingsStore},
    shell::{
        buddy::{growth, unlocks::Opened},
        tour::GIFT,
        Page,
    },
};

/// An investment is made when it pays for itself within this many minutes.
const PAYS_BACK: f64 = 10.0 * 24.0 * 60.0;
/// Friends who get a guest igloo.
const FRIENDS: usize = 4;
/// A sensible Igloo 21 bet, in percent of the purse.
const BET_PERCENT: u64 = 5;

// --------------------------------------------------------------- Profiles ---

/// One time Banada is open in a day.
pub(super) struct Session {
    /// The hour it starts.
    pub hour: u64,
    /// Minutes of playing, how often they stop to shop, and minutes it is
    /// then left open without them.
    pub active: u64,
    pub every: u64,
    pub idle: u64,
}

const fn session(hour: u64, active: u64, every: u64, idle: u64) -> Session {
    Session { hour, active, every, idle }
}

/// What earns growth points besides the day (`growth::did`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Doing {
    Minecraft,
    LongMinecraft,
    Together,
    Visit,
}

/// What the player does there.
#[derive(Clone, Copy)]
pub(super) struct Does {
    pub bricks: bool,
    pub hands: bool,
    /// The day's game against buddies, in the game room and at Hold'em.
    pub games: bool,
    /// Polar Pulse: paid replays a day once the Nights are done (`None`: not played).
    pub pulse: Option<u32>,
    /// Dues of a game with the boys and a game night, one of each a week.
    pub dues: bool,
    /// Igloo 21 hands a day against the Walrus.
    pub igloo21: u32,
}

const EVERYTHING: Does = Does { bricks: true, hands: true, games: true, pulse: Some(economy::REPLAYS_A_DAY), dues: true, igloo21: 10 };
pub(super) const NOTHING: Does = Does { bricks: false, hands: false, games: false, pulse: None, dues: false, igloo21: 0 };

pub(super) struct Habit {
    /// Short, for file names and tables.
    pub id: &'static str,
    pub name: &'static str,
    /// Days of the week Banada is opened, Monday first.
    pub week: [bool; 7],
    /// The first calendar day, and days away: from which, for how many.
    pub start: u32,
    pub away: Option<(u32, u32)>,
    pub sessions: &'static [Session],
    /// Taps at the start of each session.
    pub taps: u32,
    pub does: Does,
    pub doing: &'static [Doing],
    pub taste: Taste,
}

const ALL_WEEK: [bool; 7] = [true; 7];
const SATURDAY: [bool; 7] = [false, false, false, false, false, true, false];
const WEEKEND: [bool; 7] = [false, false, false, false, false, true, true];

const REGULAR_DAY: &[Session] = &[session(17, 45, 15, 0), session(19, 0, 15, 180)];
const GRINDER_DAY: &[Session] = &[session(8, 16 * 60, 120, 0)];
const FEW_DAY: &[Session] = &[session(18, 10, 10, 0)];

pub(super) const REGULAR: Habit = Habit { id: "regular", name: "Daily regular", week: ALL_WEEK, start: 1, away: None, sessions: REGULAR_DAY, taps: 100, does: EVERYTHING, doing: &[Doing::Minecraft, Doing::Together], taste: Taste::Sensible };
const FEW: Habit = Habit { id: "few-minutes", name: "A few minutes a day", sessions: FEW_DAY, taps: 20, does: Does { pulse: Some(1), igloo21: 3, ..EVERYTHING }, doing: &[], ..REGULAR };
const GRINDER: Habit = Habit { id: "grinder", name: "Grinder", sessions: GRINDER_DAY, taps: 200, does: Does { igloo21: 30, ..EVERYTHING }, doing: &[Doing::Minecraft, Doing::LongMinecraft, Doing::Together, Doing::Visit], ..REGULAR };

pub(super) const PROFILES: [Habit; 11] = [
    REGULAR,
    FEW,
    GRINDER,
    Habit { id: "weekly", name: "Once a week", week: SATURDAY, sessions: &[session(18, 30, 10, 0)], taps: 100, doing: &[Doing::Minecraft], ..REGULAR },
    Habit { id: "checker", name: "Quick check", sessions: &[session(12, 2, 2, 0)], taps: 10, does: Does { bricks: true, ..NOTHING }, doing: &[], ..REGULAR },
    Habit { id: "weekends", name: "Weekends only", week: WEEKEND, sessions: &[session(14, 120, 30, 0)], doing: &[Doing::Minecraft], ..REGULAR },
    Habit { id: "bricks-only", name: "Brick by Brick only", sessions: &[session(18, 30, 10, 0)], does: Does { bricks: true, ..NOTHING }, doing: &[], taste: Taste::Village, ..REGULAR },
    Habit { id: "cards", name: "Card player", sessions: &[session(20, 45, 15, 0)], taps: 0, does: Does { hands: true, games: true, igloo21: 110, ..NOTHING }, doing: &[], taste: Taste::Cards, ..REGULAR },
    Habit { id: "quits", name: "Quits for a month", away: Some((31, 30)), ..REGULAR },
    Habit { id: "holiday", name: "Two weeks away", away: Some((40, 14)), ..REGULAR },
    Habit { id: "joins-late", name: "Joins on day 60", start: 60, ..REGULAR },
];

/// The habits the three ways of spending are compared over.
const COMPARED: [&Habit; 3] = [&GRINDER, &REGULAR, &FEW];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Taste {
    /// Village and investments first, buys Snow Market things and finishes,
    /// levels with about a third.
    Sensible,
    /// Invests, never buys levels.
    Hoarder,
    /// Invests, then levels with half its purse.
    Burner,
    /// The Snow Market and the village as soon as it can, then levels with a
    /// tenth.
    Buyer,
    /// Only Brick by Brick.
    Village,
    /// Never touches the village; shops and levels with a third.
    Cards,
}

/// What happens on top of the app's own `Opened`.
#[derive(Clone, Copy)]
pub(super) struct Scenario {
    /// Brick by Brick and the later games stay shut until this day too, to try
    /// a slower opening (`None`: as the app has it).
    pub games_day: Option<u32>,
    /// Shells for the tour, once, on the first day.
    pub tour: u32,
    /// Games held back: the day each opens.
    pub held: &'static [(u32, &'static str)],
}

impl Scenario {
    /// The main plan: the app as it is, with Mr. Walrus's tour on day 1 and
    /// a held back game every two weeks.
    pub(super) const AS_IS: Scenario = Scenario {
        games_day: None,
        tour: GIFT,
        held: &[(10, "Cold Bluff"), (24, "Icefall and Under the Ice"), (38, "Whiteout"), (52, "Snow Doodle")],
    };
}

// ---------------------------------------------------------------- Records ---

/// Where shells come from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Village,
    Opening,
    Hands,
    GameRoom,
    Holdem,
    Pulse,
    Igloo21,
    ByBook,
    Dues,
    GrowingUp,
}

impl Source {
    pub(super) const ALL: [Source; 10] = [Source::Village, Source::Opening, Source::Hands, Source::GameRoom, Source::Holdem, Source::Pulse, Source::Igloo21, Source::ByBook, Source::Dues, Source::GrowingUp];

    pub(super) fn label(self) -> &'static str {
        match self {
            Source::Village => "Village",
            Source::Opening => "Opening Banada",
            Source::Hands => "Hands of the day",
            Source::GameRoom => "Game room",
            Source::Holdem => "Hold'em",
            Source::Pulse => "Polar Pulse",
            Source::Igloo21 => "Igloo 21 wins",
            Source::ByBook => "Igloo 21 by the book",
            Source::Dues => "Game nights",
            Source::GrowingUp => "Growing up",
        }
    }
}

/// How a player's day ended.
#[derive(Clone, Default)]
pub(super) struct Day {
    pub day: u32,
    pub played: bool,
    pub purse: Shells,
    pub earned: Shells,
    pub spent: Shells,
    pub by: [Shells; 10],
    pub pages: u32,
    /// Levels bought, over all prestiges.
    pub levels: u32,
    pub prestige: u32,
    /// What the village makes in a day.
    pub income: Shells,
    /// Big new things that day, and how many small ones.
    pub big: Vec<String>,
    pub small: u32,
    /// What could be done at the end of the day.
    pub open: &'static str,
}

/// The day a thing first fit in the purse, for each in its list.
pub(super) type Afforded = Vec<Option<u32>>;

/// Shells amounts that don't grow with the village, to see them fade.
pub(super) fn flat_amounts() -> [(&'static str, u32); 5] {
    use crate::games::economy::holdem::BUY_INS;
    [
        ("A game room win, at least", economy::SOLO_WON),
        ("Opening Banada, at least", economy::DAILY),
        ("Hold'em buy-in, little village (small)", BUY_INS[0]),
        ("Hold'em buy-in, little village (middle)", BUY_INS[1]),
        ("Hold'em buy-in, little village (big)", BUY_INS[2]),
    ]
}

fn friends() -> Vec<Friend> {
    (0..FRIENDS)
        .map(|i| {
            let name = format!("F{i}");
            let card = Card { name: name.clone(), buddy: Buddy::of(&name), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None };
            Friend { key: name.clone(), owner: name, card, here: false, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None }
        })
        .collect()
}

// ----------------------------------------------------------------- Player ---

pub(super) struct Player {
    pub habit: &'static Habit,
    pub taste: Taste,
    pub scenario: Scenario,
    /// The buddy, kept in memory only: its days open things as in the app.
    pub store: SettingsStore,
    notes: Notifications,
    pub save: IglooSave,
    pub(super) friends: Vec<Friend>,
    rng: Rng,
    /// Every shell that came in and went out, as the functions said.
    pub earned: Shells,
    pub spent: Shells,
    by: [Shells; 10],
    /// The calendar day, and the time in seconds since 1970.
    pub day: u32,
    pub now: u64,
    visits_this_week: (u32, u32),
    big: Vec<String>,
    small: u32,
    pub lines: Vec<Day>,
    /// The first time the books didn't add up.
    pub wrong: Option<String>,
    /// The day of each number name, from "thousand".
    pub names: Vec<u32>,
    /// Each level reached: (prestige, level, day).
    pub climbed: Vec<(u32, u32, u32)>,
    pub items: Afforded,
    pub decks: Afforded,
    pub chips: Afforded,
    pub decor: Afforded,
    pub tiers: Afforded,
    pub flat_1: Afforded,
    pub flat_001: Afforded,
    /// The day each ledger page was signed.
    pub pages: Vec<u32>,
    pub thaw: Option<u32>,
    pub full: Option<u32>,
    /// What Igloo 21 has won less what it has lost.
    pub cards_net: i64,
    /// What the crew had cut on coming back after days away: (day, shells, hours).
    pub hauls: Vec<(u32, Shells, f64)>,
    crews_seen: [u32; 6],
    opened: (bool, bool, usize),
    stage: Stage,
    /// The save and the buddy's days at the start of these calendar days.
    pub snapshots: Vec<(u32, IglooSave)>,
    /// How they gamble, when it isn't the habit's few single hands.
    pub gambler: Option<super::fullhands::Gambler>,
    pub snapshot_on: &'static [u32],
}

impl Player {
    pub(super) fn new(habit: &'static Habit, taste: Taste, scenario: Scenario) -> Player {
        let (mut store, _) = SettingsStore::open(None);
        store.update(|s| {
            s.buddy.name = "Sim".into();
            s.buddy.gradual = Some(true);
            s.buddy.since = date(habit.start);
        });
        Player {
            habit,
            taste,
            scenario,
            store,
            notes: Notifications::default(),
            save: IglooSave::default(),
            friends: friends(),
            rng: Rng(habit.id.bytes().fold(7, |h, b| h * 31 + u64::from(b))),
            earned: Shells::ZERO,
            spent: Shells::ZERO,
            by: [Shells::ZERO; 10],
            day: 0,
            now: midnight(1),
            visits_this_week: (0, 0),
            big: Vec::new(),
            small: 0,
            lines: Vec::new(),
            wrong: None,
            names: Vec::new(),
            climbed: Vec::new(),
            items: vec![None; Item::ALL.len()],
            decks: vec![None; Deck::ALL.len()],
            chips: vec![None; ChipSet::ALL.len()],
            decor: vec![None; Decor::ALL.len()],
            tiers: vec![None; usize::from(MOST)],
            flat_1: vec![None; flat_amounts().len()],
            flat_001: vec![None; flat_amounts().len()],
            pages: Vec::new(),
            thaw: None,
            full: None,
            cards_net: 0,
            hauls: Vec::new(),
            crews_seen: [0; 6],
            opened: (false, false, 0),
            stage: Stage::Hatchling,
            snapshots: Vec::new(),
            gambler: None,
            snapshot_on: &[],
        }
    }

    /// The same habit with other dice.
    pub(super) fn reseed(&mut self, seed: u64) {
        self.rng = Rng(seed);
    }

    pub(super) fn run(habit: &'static Habit, taste: Taste, scenario: Scenario, days: u32) -> Player {
        let mut p = Player::new(habit, taste, scenario);
        for _ in 0..days {
            p.next_day();
        }
        p
    }

    /// Banada's own count of days.
    pub(super) fn days(&self) -> u32 {
        self.store.get().buddy.days
    }

    fn open(&self) -> Opened {
        Opened::of(&self.store.get().buddy)
    }

    fn not_held(&self) -> bool {
        self.scenario.games_day.is_none_or(|d| self.days() >= d)
    }

    pub(super) fn bricks_open(&self) -> bool {
        self.open().has(Page::Bricks) && self.not_held()
    }

    /// Levels, Polar Pulse and solo Hold'em.
    pub(super) fn games_open(&self) -> bool {
        self.open().has(Page::Levels) && self.not_held()
    }

    pub(super) fn market_open(&self) -> bool {
        self.open().has(Page::SnowMarket)
    }

    pub(super) fn earn(&mut self, source: Source, shells: impl Into<Shells>) {
        let shells = shells.into();
        self.earned += shells;
        self.by[source as usize] += shells;
    }

    pub(super) fn gain(&mut self, gain: bricks::Gain) {
        self.earn(Source::Village, gain.made + gain.bonus);
    }

    fn news(&mut self, what: impl Into<String>) {
        self.big.push(what.into());
    }

    /// Is the calendar day one Banada is opened on?
    pub(super) fn plays(&self, day: u32) -> bool {
        let h = self.habit;
        day >= h.start && h.week[weekday(day) as usize] && h.away.is_none_or(|(from, n)| day < from || day >= from + n)
    }

    /// One calendar day.
    pub(super) fn next_day(&mut self) {
        self.day += 1;
        let played = self.plays(self.day);
        if self.snapshot_on.contains(&self.day) {
            self.snapshots.push((self.day, self.save.clone()));
        }
        if played {
            let habit = self.habit;
            for (i, s) in habit.sessions.iter().enumerate() {
                self.now = midnight(self.day) + s.hour * 3600;
                self.opening(&date(self.day));
                if i == 0 {
                    self.dailies();
                }
                self.sit(s);
            }
        }
        self.close_day(played);
    }

    /// Banada comes to the front on `today`: the buddy's day, the day's
    /// shells, and what the crew did meanwhile (returned, when there is any).
    pub(super) fn opening(&mut self, today: &str) -> Option<bricks::Away> {
        growth::another_day(&mut self.store, &mut self.notes, today);
        for doing in self.habit.doing {
            let deed = match doing {
                Doing::Minecraft => Deed::Played(10),
                Doing::LongMinecraft => Deed::Played(60),
                Doing::Together => Deed::Together,
                Doing::Visit => Deed::Visit,
            };
            growth::did(&deed, &mut self.store, &mut self.notes, today);
        }
        let days = self.days();
        let first = self.save.day == 0;
        let paid = economy::opened(&mut self.save, days);
        self.earn(Source::Opening, paid);
        if first && self.scenario.tour > 0 {
            let tour = economy::earn(&mut self.save, self.scenario.tour);
            self.earn(Source::Opening, tour);
        }
        let hut = self.save.bricks.has(Landmark::Hut);
        economy::hut_sardine(&mut self.save, hut);
        if self.habit.does.bricks && self.bricks_open() {
            if let Some(pile) = bricks::head_start(&mut self.save, self.now) {
                self.earn(Source::Village, pile);
            }
        }
        self.grow();
        let back = bricks::back(&mut self.save, self.now);
        if let Some(away) = back {
            if self.lines.last().is_some_and(|d| !d.played) && self.hauls.last().is_none_or(|h| h.0 != self.day) {
                self.hauls.push((self.day, away.gain.made + away.gain.bonus, away.seconds as f64 / 3600.0));
            }
            self.gain(away.gain);
        }
        self.unlocks();
        back
    }

    fn grow(&mut self) {
        let stage = growth::stage(&self.store.get().buddy);
        if stage > self.stage {
            self.stage = stage;
            self.news(format!("Grew up ({})", stage.label()));
        }
        let paid = economy::grew_up(&mut self.save, stage);
        self.earn(Source::GrowingUp, paid);
    }

    fn unlocks(&mut self) {
        if self.games_open() && !self.opened.0 {
            self.opened.0 = true;
            self.news("Levels, Polar Pulse and solo Hold'em open");
        }
        if self.market_open() && !self.opened.1 {
            self.opened.1 = true;
            self.news("The Snow Market opens");
        }
        while let Some((_, name)) = self.scenario.held.get(self.opened.2).filter(|(day, _)| self.days() >= *day) {
            self.opened.2 += 1;
            self.news(format!("{name} opens"));
        }
    }

    /// What the day brings besides the village, in its first session.
    fn dailies(&mut self) {
        let does = self.habit.does;
        let day = self.day;
        if does.hands {
            let paid = economy::hands(&mut self.save, day);
            self.earn(Source::Hands, paid);
        }
        if does.games {
            let won = self.rng.below(2) == 0;
            let paid = economy::solo_game(&mut self.save, u64::from(day), won);
            self.earn(Source::GameRoom, paid);
            if self.games_open() && self.open().solo_holdem() {
                let place = 1 + self.rng.below(4) as usize;
                let paid = economy::holdem::solo_prize(&mut self.save, place).unwrap_or(Shells::ZERO);
                self.earn(Source::Holdem, paid);
            }
        }
        if let Some(replays) = does.pulse.filter(|_| self.games_open()) {
            // One new Night a day until all are done.
            if let Some(night) = (0..economy::FIRST_CLEAR.len()).find(|n| !self.save.night(*n).cleared) {
                let haul = economy::cleared(&mut self.save, night, [true; 3], true);
                self.news(format!("Polar Pulse Night {} finished", night + 1));
                self.earn(Source::Pulse, haul.shells);
            }
            for _ in 0..replays {
                let haul = economy::cleared(&mut self.save, 0, [false; 3], false);
                self.earn(Source::Pulse, haul.shells);
            }
        }
        if does.dues {
            let week = (day - 1) / 7;
            if self.visits_this_week.0 != week {
                self.visits_this_week = (week, 0);
            }
            self.visits_this_week.1 += 1;
            let due = match self.visits_this_week.1 {
                1 => Some(Due { id: u64::from(day), night: false, won: true, pay: 10 }),
                2 => Some(Due { id: 1_000_000 + u64::from(day), night: true, won: true, pay: 35 }),
                _ => None,
            };
            if let Some(due) = due {
                let paid = economy::room_due(&mut self.save, &due);
                self.earn(Source::Dues, paid);
            }
        }
    }

    /// One session: taps, hands of Igloo 21, playing and shopping, then left open.
    fn sit(&mut self, s: &Session) {
        let building = self.habit.does.bricks && self.bricks_open();
        if building {
            let stage = growth::stage(&self.store.get().buddy) as u32;
            for _ in 0..self.habit.taps {
                let gain = bricks::tap(&mut self.save, stage);
                self.gain(gain);
            }
        }
        self.look();
        // Someone reckless plays with all of it, before anything is bought.
        let first = self.now == midnight(self.day) + self.habit.sessions[0].hour * 3600;
        if first {
            self.gamble();
        }
        self.shop();
        // The day's hands of Igloo 21 are in the first session with play.
        if first && self.gambler.is_none() {
            self.cards();
        }
        for _ in 0..s.active / s.every.max(1) {
            self.pass(s.every);
            self.shop();
        }
        for _ in 0..s.idle / 60 {
            self.pass(60);
        }
        self.look();
    }

    /// Minutes with Banada open.
    fn pass(&mut self, minutes: u64) {
        let gain = bricks::work(&mut self.save, minutes * 60_000, 0, 0);
        self.gain(gain);
        self.now += minutes * 60;
        bricks::seen(&mut self.save.bricks, self.now);
        self.look();
    }

    /// The day's rounds of a gambler.
    fn gamble(&mut self) {
        let Some(mut g) = self.gambler.take() else { return };
        g.new_day();
        for _ in 0..g.style.rounds {
            let before = self.save.total();
            if economy::walrus(&mut self.save) {
                let given = self.save.total().saturating_sub(before);
                self.earn(Source::Opening, given);
                g.helped += 1;
            }
            let before = self.save.shells;
            let Some(places) = g.bets(&self.save) else {
                g.went_broke(self.day, &self.save);
                break;
            };
            let Some(gain) = round(&mut self.save, &places, &mut self.rng) else {
                self.broke(format!("Igloo 21 refused {places:?} from {before}"));
                break;
            };
            self.cards_net += gain;
            let amount = rules::in_shells(gain.unsigned_abs(), self.save.table_unit);
            let should = if gain >= 0 {
                self.earn(Source::Igloo21, amount);
                before + amount
            } else {
                self.spent += amount;
                before.saturating_sub(amount)
            };
            if should != self.save.shells {
                self.broke(format!("Igloo 21 said {gain}, the purse went from {before} to {}", self.save.shells));
            }
            self.booked();
            g.played(gain);
        }
        g.end_day();
        self.gambler = Some(g);
    }

    fn cards(&mut self) {
        for _ in 0..self.habit.does.igloo21 {
            let before = self.save.total();
            if economy::walrus(&mut self.save) {
                let given = self.save.total().saturating_sub(before);
                self.earn(Source::Opening, given);
            }
            let unit = economy::bet_unit(&self.save);
            let bet = rules::chips_in(self.save.shells.part(BET_PERCENT, 100), unit).clamp(rules::MIN_BET, rules::MAX_BET);
            let before = self.save.shells;
            let Some(gain) = hand(&mut self.save, bet, &mut self.rng) else { break };
            self.cards_net += gain;
            let amount = rules::in_shells(gain.unsigned_abs(), self.save.table_unit);
            if gain >= 0 {
                self.earn(Source::Igloo21, amount);
                if before + amount != self.save.shells {
                    self.broke(format!("Igloo 21 said +{gain}, the purse went from {before} to {}", self.save.shells));
                }
            } else {
                self.spent += amount;
                if before.saturating_sub(amount) != self.save.shells {
                    self.broke(format!("Igloo 21 said {gain}, the purse went from {before} to {}", self.save.shells));
                }
            }
            self.booked();
        }
    }

    /// The little pay for a hand by the book.
    fn booked(&mut self) {
        let paid = by_book::table_over(&mut self.save);
        self.earn(Source::ByBook, paid);
    }

    fn broke(&mut self, what: String) {
        let day = self.day;
        self.wrong.get_or_insert_with(|| format!("day {day}: {what}"));
    }

    /// What the counter shows now, and what would fit in the purse.
    fn look(&mut self) {
        let (purse, day) = (self.save.shells, self.day);
        while purse >= Shells::pow10(3 * (self.names.len() as u32 + 1)) && self.names.len() < 25 {
            self.names.push(day);
            let name = Shells::pow10(3 * self.names.len() as u32).words();
            self.news(format!("A new number on the counter: {}", name.trim_start_matches("1 ")));
        }
        if purse >= Shells::PURSE {
            self.full.get_or_insert(day);
        }
        for (i, (_, amount)) in flat_amounts().into_iter().enumerate() {
            let amount = Shells::from(amount);
            if purse > amount.times(100) {
                self.flat_1[i].get_or_insert(day);
            }
            if purse > amount.times(10_000) {
                self.flat_001[i].get_or_insert(day);
            }
        }
        let mut new = 0;
        let mut first = |slot: &mut Option<u32>, price: Shells| {
            if slot.is_none() && purse >= price {
                *slot = Some(day);
                new += 1;
            }
        };
        if self.opened.1 {
            let today = date(day);
            for (slot, item) in self.items.iter_mut().zip(Item::ALL.iter()) {
                if market::released(*item, &today) && !market::retired(*item) {
                    first(slot, market::price(*item).into());
                }
            }
            for (slot, deck) in self.decks.iter_mut().zip(Deck::ALL) {
                first(slot, decks::price(deck));
            }
            for (slot, set) in self.chips.iter_mut().zip(ChipSet::ALL) {
                first(slot, decks::chips_price(set));
            }
            for (slot, thing) in self.decor.iter_mut().zip(Decor::ALL.iter()) {
                first(slot, village::price(*thing).into());
            }
            let cheapest = Thing::all().map(Thing::price).min().unwrap_or(0);
            for (n, slot) in self.tiers.iter_mut().enumerate() {
                first(slot, finishes::finish_price(cheapest, n as u8 + 1));
            }
        }
        self.small += new;
    }

    fn build_village(&mut self) {
        while let Some((landmark, price)) = bricks::next(&self.save.bricks, &self.friends) {
            // The buyer at once; the others when it leaves a half over.
            let wanted = if self.taste == Taste::Buyer { price } else { price.part(3, 2) };
            if self.save.shells < wanted {
                break;
            }
            let guests = self.save.bricks.guests_paid;
            let new = !self.save.bricks.paid.contains(&landmark);
            if bricks::build(&mut self.save, &self.friends).is_none() {
                break;
            }
            self.spent += price;
            if if landmark == Landmark::Guests { self.save.bricks.guests_paid > guests } else { new } {
                self.news(format!("Built: {}", landmark.label()));
            }
        }
        if bricks::can_thaw(&self.save.bricks) && bricks::next(&self.save.bricks, &self.friends).is_none() {
            let memory = [Memory::LongNights, Memory::WarmMittens, Memory::EarlyRisers].into_iter().find(|m| bricks::memories(&self.save.bricks).any(|o| o == *m));
            let day = self.days();
            if let Some(gain) = memory.and_then(|m| bricks::thaw(&mut self.save, m, day)) {
                self.thaw.get_or_insert(self.day);
                self.news(format!("The Thaw, into Winter {}", self.save.bricks.night()));
                self.gain(gain);
            }
        }
        // The one wave a day, at a friend who has an igloo.
        if !self.save.bricks.guests.is_empty() {
            if let Some(gain) = bricks::wave(&mut self.save) {
                self.gain(gain);
            }
        }
    }

    fn buy_things(&mut self) {
        let today = date(self.day);
        let week = market::week_of(&today);
        for item in Item::ALL.iter().copied() {
            if market::buy(&mut self.save, item, week, &today) {
                self.spent += Shells::from(market::price(item));
                self.news(format!("Bought: {}", item.label()));
            }
        }
        for thing in Decor::ALL.iter().copied() {
            if village::buy(&mut self.save, thing, week) {
                self.spent += Shells::from(village::price(thing));
                self.news(format!("Bought for the village: {}", thing.word()));
            }
        }
    }

    /// Finishes as soon as one costs no more than a tenth of the purse, the
    /// cheapest first.
    fn buy_finishes(&mut self) {
        loop {
            let most = self.save.shells.part(1, 10);
            let cheapest = Thing::all()
                .filter_map(|t| finishes::next(&self.save, t).map(|(n, price)| (price, n, t)))
                .min_by_key(|(price, ..)| *price)
                .filter(|(price, ..)| *price <= most);
            let Some((price, n, thing)) = cheapest else { break };
            let had = Thing::all().any(|t| finishes::best(&self.save.finishes, t) >= n);
            if !finishes::buy_finish(&mut self.save, thing) {
                break;
            }
            self.spent += price;
            if had {
                self.small += 1;
            } else {
                self.news(format!("First {} finish", banada_ui::finish::name(n)));
            }
        }
    }

    fn buy_tools(&mut self) {
        // Taps are a small part of it: bought when they hardly matter.
        let most = if self.taste == Taste::Buyer { self.save.shells } else { self.save.shells.part(1, 20) };
        for tool in Tool::ALL {
            while let Some(price) = bricks::tool_price(&self.save, tool).filter(|p| *p <= most) {
                if !bricks::buy_tool(&mut self.save, tool) {
                    break;
                }
                self.spent += price;
                self.small += 1;
            }
        }
    }

    /// Crew and ledger pages, the best payback first, while one pays back.
    fn invest(&mut self) {
        let mut tried = self.save.clone();
        loop {
            let now = bricks::base_rate(&self.save).roughly();
            // Minutes to pay back, and what: a crew and how many, or a page.
            let mut best: Option<(f64, Option<(Crew, u32)>)> = None;
            for crew in Crew::ALL {
                if !bricks::crew_shows(&self.save, crew) {
                    continue;
                }
                let next = bricks::to_next_doubling(&self.save.bricks, crew);
                for k in [1, next] {
                    let price = bricks::crew_price_for(&self.save.bricks, crew, k);
                    if price > self.save.shells || price == Shells::MAX {
                        continue;
                    }
                    let had = tried.bricks.crew[crew as usize];
                    tried.bricks.crew[crew as usize] = had + k;
                    let gain = bricks::base_rate(&tried).roughly() - now;
                    tried.bricks.crew[crew as usize] = had;
                    let back = price.roughly() / gain;
                    if gain > 0.0 && best.is_none_or(|b| back < b.0) {
                        best = Some((back, Some((crew, k))));
                    }
                }
            }
            if bricks::page_ready(&self.save) == Ready::Yes {
                tried.bricks.pages += 1;
                let gain = bricks::base_rate(&tried).roughly() - now;
                tried.bricks.pages -= 1;
                let back = bricks::page_price(&self.save.bricks).roughly() / gain;
                if gain > 0.0 && best.is_none_or(|b| back < b.0) {
                    best = Some((back, None));
                }
            }
            match best.filter(|b| b.0 < PAYS_BACK) {
                Some((_, Some((crew, k)))) => {
                    let i = crew as usize;
                    let price = bricks::crew_price_for(&self.save.bricks, crew, k);
                    if !bricks::hire(&mut self.save, crew, k, self.now) {
                        break;
                    }
                    self.spent += price;
                    tried.bricks.crew[i] = self.save.bricks.crew[i];
                    // New kind of helper, or a doubling never had before.
                    let doubled = 1 + bricks::doublings(self.save.bricks.crew[i]);
                    if self.crews_seen[i] == 0 {
                        self.news(format!("First {}", crew.label()));
                    } else if doubled > self.crews_seen[i] {
                        self.small += 1;
                    }
                    self.crews_seen[i] = self.crews_seen[i].max(doubled);
                }
                Some((_, None)) => {
                    let price = bricks::page_price(&self.save.bricks);
                    if !bricks::sign_page(&mut self.save) {
                        break;
                    }
                    self.spent += price;
                    tried.bricks.pages = self.save.bricks.pages;
                    self.pages.push(self.day);
                    self.small += 1;
                }
                None => break,
            }
        }
    }

    /// Levels with this part of the purse; a prestige whenever there is one.
    fn level_up(&mut self, part: u64) {
        let mut budget = self.save.shells.part(1, part);
        loop {
            if levels::prestige(&mut self.save) {
                self.climbed.push((self.save.rank.prestige(), 1, self.day));
                self.news(format!("Prestige {}", self.save.rank.prestige()));
                continue;
            }
            let mut within = IglooSave { shells: budget, rank: self.save.rank, ..IglooSave::default() };
            let k = levels::most(&within);
            let Some(price) = levels::price_for(&self.save, k).filter(|_| k > 0) else { break };
            let from = self.save.rank.level();
            if !levels::buy(&mut self.save, k) {
                break;
            }
            self.spent += price;
            within.shells = budget.saturating_sub(price);
            budget = within.shells;
            self.small += k.min(1);
            let r = self.save.rank;
            if !r.is_master() {
                self.climbed.extend((from + 1..=r.level()).map(|l| (r.prestige(), l, self.day)));
            }
        }
    }

    pub(super) fn shop(&mut self) {
        use Taste::*;
        let taste = self.taste;
        let building = self.habit.does.bricks && self.bricks_open() && taste != Cards;
        if building {
            self.build_village();
        }
        let market = self.market_open() && matches!(taste, Sensible | Buyer | Cards);
        if market && taste == Buyer {
            self.buy_things();
            self.buy_finishes();
        }
        if building {
            self.buy_tools();
            self.invest();
        }
        if market && taste != Buyer {
            self.buy_things();
            self.buy_finishes();
        }
        if self.games_open() {
            match taste {
                Hoarder | Village => {}
                Burner => self.level_up(2),
                Sensible | Cards => self.level_up(3),
                Buyer => self.level_up(10),
            }
        }
        self.look();
    }

    fn close_day(&mut self, played: bool) {
        if self.earned.checked_sub(self.spent) != Some(self.save.total()) {
            let text = format!("earned {} less spent {} isn't the purse, {}", self.earned, self.spent, self.save.total());
            self.broke(text);
        }
        if self.save.shells > Shells::PURSE {
            self.broke("the purse is over its limit".into());
        }
        let open = match (self.games_open(), self.market_open()) {
            _ if self.days() == 0 => "",
            (false, false) => "Bricks, Snow Run, Pantry, Igloo 21, game room",
            (true, false) => "+ Levels, Pulse, solo Hold'em",
            (false, true) => "+ Snow Market",
            (true, true) => "everything",
        };
        let r = self.save.rank;
        let levels = r.prestige() * (levels::TOP - 1) + r.level() - 1 + r.master;
        self.lines.push(Day {
            day: self.day,
            played,
            purse: self.save.shells,
            earned: self.earned,
            spent: self.spent,
            by: self.by,
            pages: self.save.bricks.pages,
            levels,
            prestige: r.prestige(),
            income: bricks::minutes_of_work(&self.save, DAY / 60),
            big: std::mem::take(&mut self.big),
            small: std::mem::take(&mut self.small),
            open,
        });
    }

    /// The end of calendar day `day`.
    pub(super) fn at(&self, day: u32) -> Option<&Day> {
        self.lines.get(day.checked_sub(1)? as usize)
    }
}

/// A hand of Igloo 21 against the Walrus, played by the book
/// (`odds::by_the_book`). What the round says it brought or cost. `None`: the bet
/// couldn't be put down.
pub(super) fn hand(save: &mut IglooSave, bet: u32, rng: &mut Rng) -> Option<i64> {
    round(save, &[(bet, [0; 3])], rng)
}

/// The same for one to three places with their side bets.
pub(super) fn round(save: &mut IglooSave, places: &[(u32, [u32; 3])], rng: &mut Rng) -> Option<i64> {
    let spots: &[u8] = [&[1][..], &[0, 1], &[0, 1, 2]].get(places.len().checked_sub(1)?)?;
    rules::deal_at_home_places(save, places, spots, rules::SideKind::Bounty, || rng.next()).ok()?;
    while save.table.asking() {
        rules::decline(save);
    }
    play_out(save)
}

/// Every hand on the table by the book, to the end.
pub(super) fn play_out(save: &mut IglooSave) -> Option<i64> {
    while let Some(round) = save.table.current().filter(|_| save.table.playing()) {
        let cards = &round.hands[round.active()?].cards;
        let step = by_the_book(cards, round.dealer[0], rules::can_double(save), rules::can_split(save), rules::can_surrender(save));
        by_book::chose(save, save.table.at(), true, true);
        match step {
            Move::Hit => rules::hit(save),
            Move::Stand => rules::stand(save),
            Move::Double => rules::double(save),
            Move::Split => rules::split(save),
            Move::Surrender => rules::surrender(save),
        }
    }
    save.table.over().then(|| save.table.gain().shells)
}

// ------------------------------------------------------------------ The run ---

/// The days whose saves are kept, for what a day's minutes pay then.
pub(super) const PAY_DAYS: &[u32] = &[10, 30, 100];

/// Everyone, after `LONG` days.
pub(super) struct Year {
    /// Every profile under `Scenario::AS_IS`, in `PROFILES`' order.
    pub now: Vec<Player>,
    /// Each way of spending over each of `COMPARED`.
    pub tastes: Vec<Player>,
}

impl Year {
    pub(super) fn of(list: &[Player], id: &str) -> usize {
        list.iter().position(|p| p.habit.id == id).expect("a profile")
    }

    pub(super) fn player(&self, id: &str) -> &Player {
        &self.now[Self::of(&self.now, id)]
    }

    fn play() -> Year {
        let one = |habit: &'static Habit, taste, scenario| {
            move || {
                let mut p = Player::new(habit, taste, scenario);
                p.snapshot_on = PAY_DAYS;
                for _ in 0..super::LONG {
                    p.next_day();
                }
                p
            }
        };
        std::thread::scope(|scope| {
            let start = |habit, taste, scenario| scope.spawn(one(habit, taste, scenario));
            let now: Vec<_> = PROFILES.iter().map(|h| start(h, h.taste, Scenario::AS_IS)).collect();
            let tastes: Vec<_> = COMPARED
                .into_iter()
                .flat_map(|h| [Taste::Hoarder, Taste::Burner, Taste::Buyer].map(|t| (h, t)))
                .map(|(h, t)| start(h, t, Scenario::AS_IS))
                .collect();
            let join = |all: Vec<std::thread::ScopedJoinHandle<'_, Player>>| all.into_iter().map(|t| t.join().expect("a player")).collect();
            Year { now: join(now), tastes: join(tastes) }
        })
    }
}

/// Everything about the players: the year, the cheating and Igloo 21, and the
/// year's key numbers.
pub(super) fn sections() -> (Vec<Section>, Vec<Number>) {
    let year = Year::play();
    let mut all = super::measures::sections(&year);
    all.push(super::cards::section(&year));
    all.push(super::plinko::section(&year));
    all.push(super::cheats::section(&year));
    (all, super::measures::numbers(&year))
}

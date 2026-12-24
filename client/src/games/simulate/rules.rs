//! The rules that must always hold, however somebody plays: thousands of
//! random actions on one PC's igloo, through every function that moves shells,
//! with a test ledger kept beside it. Nothing here panics on a broken rule:
//! it is written down with the seed and the steps that led to it.

use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    panic::{catch_unwind, AssertUnwindSafe},
};

use banada_core::{
    buddy::{Buddy, Card, Edit, Friend, Gift, Purse, Stage},
    gamenight::{Due, MOST_GAME_DUE, MOST_NIGHT_DUE},
    holdem::Rng,
    pot,
    shells::Shells,
    stall::{Place, Thing as StallThing},
    table::{Answer, Chair, Phase, Settled, BONUS_SHELLS},
    village::{Decor, Once, Project},
    visit::{Kind, Left, Treat as Gifted, Visit},
};
use banada_ui::Item;

use super::{
    report::{Finding, Section, Table, Weight},
    tables::{below, chance},
};
use crate::games::{
    blackjack::{self, Stake},
    bricks::{self, Crew, Landmark, Memory, Tool},
    economy::{self, pot::Whose, Treat},
    finishes::{self, Thing},
    gift,
    levels::{self, Rank},
    market,
    save::{from_bytes, to_bytes, Igloo, IglooSave},
    stall, village, visits,
};

const SEEDS: u64 = 8;
const STEPS: u64 = 12_000;
const DAYS_FOR_OLD: u32 = 30;
/// Steps for which the site may say a due again. Far fewer than the 200
/// payments the app remembers (see `notes`).
const DUE_SAID_FOR: u64 = 1_000;
const ID: &str = "rules";

/// Rules this suite found not to hold, and which are not fixed yet. The
/// report still says Broken; the quick test only stops at new ones.
const KNOWN: [&str; 0] = [];

const LEDGER: &str = "Shells change by exactly what was said, in every action";
const OWED_AFTER_GIVEN_BACK: &str =
    "A seat given back and then counted by the site is paid for in full";
const CAP: &str = "Earning never takes a purse past its limit";
const NO_PANIC: &str = "No action crashes";
const ONCE_DAY: &str = "Daily things pay once a day";
const ONCE_ID: &str = "A payment with a number of its own is paid once";
const ONCE_EVER: &str = "Once-ever things pay once";
const AGAIN: &str = "Asking again right away pays nothing";
const LIMITS: &str = "Daily and weekly limits are never passed";
const RESTART: &str = "Closing and opening Banada changes nothing";
const EARN: &str = "Without shells held anywhere, there is always a way to earn";
const PRICES: &str = "The next landmark, ledger page and level always fit in a purse";
const RISING: &str = "Each level costs more than the one before";
const MOST: &str = "Buying as many levels as shown works, one more does not";

#[derive(Default)]
struct Rule {
    checked: u64,
    broke: u64,
    first: Option<String>,
}

#[derive(Default)]
struct Tally(BTreeMap<&'static str, Rule>);

impl Tally {
    fn check(&mut self, rule: &'static str, held: bool, evidence: impl FnOnce() -> String) {
        let r = self.0.entry(rule).or_default();
        r.checked += 1;
        if !held {
            r.broke += 1;
            r.first.get_or_insert_with(evidence);
        }
    }

    fn add(&mut self, other: Tally) {
        for (name, o) in other.0 {
            let r = self.0.entry(name).or_default();
            r.checked += o.checked;
            r.broke += o.broke;
            r.first = r.first.take().or(o.first);
        }
    }
}

/// What an action said it gave and took.
#[derive(Default)]
struct Moved {
    gave: Shells,
    took: Shells,
    /// It is a way of earning, so the purse's limit holds.
    earns: bool,
}

fn gave(shells: impl Into<Shells>) -> Moved {
    Moved {
        gave: shells.into(),
        earns: true,
        ..Moved::default()
    }
}

fn took(shells: impl Into<Shells>) -> Moved {
    Moved {
        took: shells.into(),
        ..Moved::default()
    }
}

fn none() -> Moved {
    Moved::default()
}

fn friends() -> Vec<Friend> {
    (0..6)
        .map(|i| {
            let name = format!("F{i}");
            let card = Card {
                name: name.clone(),
                buddy: Buddy::of(&name),
                days: 1,
                hat: None,
                best: 0,
                extra: 0,
                feats: vec![],
                grown: None,
                night: None,
                worn: None,
                pulse: vec![],
            };
            Friend {
                key: name.clone(),
                owner: name,
                card,
                here: false,
                treats: false,
                status: None,
                pc: None,
                news: None,
                song: None,
                jam: None,
                crown: false,
                spot: vec![],
                at_table: false,
                at_holdem: false,
                tusk: false,
                night_crown: false,
                standing: None,
                holds: vec![],
                at: None,
            }
        })
        .collect()
}

fn stall_things() -> Vec<StallThing> {
    let places = [
        ("moss", Place::Ground),
        ("cairn", Place::Ground),
        ("buoy", Place::Ground),
        ("drum", Place::Ground),
        ("comet", Place::Sky),
        ("owl", Place::Sky),
    ];
    places
        .iter()
        .enumerate()
        .map(|(i, (id, p))| crate::games::stall::tests::thing(id, *p, 100 + 7_000 * i as u32))
        .collect()
}

/// One PC, its clock and the site's side of what it is owed.
struct World {
    seed: u64,
    rng: Rng,
    igloo: Igloo,
    friends: Vec<Friend>,
    things: Vec<StallThing>,
    /// Banada's own day counter and the site's, and the clock in seconds.
    days: u32,
    site_day: u32,
    now: u64,
    step: u64,
    last: VecDeque<String>,
    /// Old saves only use what takes nothing away.
    gentle: bool,
    paid: HashSet<(&'static str, u64)>,
    round: u64,
    next_id: u64,
    /// What the site has said before, to be said again.
    gifts: Vec<Gift>,
    visits: Vec<Visit>,
    /// With the step they were first said at.
    dues: Vec<(u64, Due)>,
    solo: Vec<u64>,
    seats: Vec<(Whose, pot::Due)>,
    asked: Vec<String>,
    tally: Tally,
}

impl World {
    fn new(seed: u64, save: IglooSave, gentle: bool) -> World {
        let mut igloo = Igloo::open(None, ID);
        let days = save.day.max(1);
        let site_day = save.hands_paid.max(20_000);
        let now = save.bricks.last.max(1_800_000_000);
        igloo.update(|s| *s = save);
        World {
            seed,
            rng: Rng::new(seed),
            igloo,
            friends: friends(),
            things: stall_things(),
            days,
            site_day,
            now,
            step: 0,
            last: VecDeque::new(),
            gentle,
            paid: HashSet::new(),
            round: 1,
            next_id: 1_000,
            gifts: vec![],
            visits: vec![],
            dues: vec![],
            solo: vec![],
            seats: vec![],
            asked: vec![],
            tally: Tally::default(),
        }
    }

    fn n(&mut self, n: u64) -> u64 {
        below(&mut self.rng, n)
    }

    fn pick<T: Clone>(&mut self, of: &[T]) -> Option<T> {
        (!of.is_empty()).then(|| of[self.n(of.len() as u64) as usize].clone())
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn save(&self) -> &IglooSave {
        self.igloo.get()
    }

    fn said(&self) -> String {
        format!(
            "seed {}, step {}: {}",
            self.seed,
            self.step,
            self.last.iter().cloned().collect::<Vec<_>>().join(" / ")
        )
    }

    fn check(&mut self, rule: &'static str, held: bool, more: impl FnOnce() -> String) {
        let at = (!held).then(|| format!("{}. {}", more(), self.said()));
        self.tally.check(rule, held, || at.unwrap_or_default());
    }

    /// Something that pays once: `key` must be new.
    fn once(&mut self, rule: &'static str, what: &'static str, key: u64) {
        let new = self.paid.insert((what, key));
        self.check(rule, new, || format!("{what} {key} was paid a second time"));
    }

    /// Do one thing and hold the purse to what it said.
    fn act(
        &mut self,
        what: String,
        rule: &'static str,
        f: impl FnOnce(&mut IglooSave) -> Moved,
    ) -> Shells {
        if self.last.len() == 6 {
            self.last.pop_front();
        }
        self.last.push_back(what);
        let (before, purse, owed) = (
            self.save().total(),
            self.save().shells,
            self.save().poker.owes,
        );
        let igloo = &mut self.igloo;
        let done = catch_unwind(AssertUnwindSafe(|| igloo.update(f)));
        self.check(NO_PANIC, done.is_ok(), || "it crashed".into());
        let Ok(moved) = done else { return Shells::ZERO };
        let after = self.save().total();
        // What a lost seat still costs is taken later, from what is earned.
        let want = (before + moved.gave + self.save().poker.owes).checked_sub(moved.took + owed);
        self.check(rule, want == Some(after), || {
            format!(
                "had {before}, was told +{} -{}, has {after}",
                moved.gave, moved.took
            )
        });
        if moved.earns {
            let now = self.save().shells;
            self.check(CAP, now <= Shells::PURSE.max(purse), || {
                format!("the purse went to {now}")
            });
        }
        moved.gave
    }

    fn limits(&mut self) {
        let s = self.save();
        let t = &s.today;
        let fine = t.replays <= economy::REPLAYS_A_DAY
            && t.sardines <= economy::SARDINES_A_DAY
            && s.hut_sardines <= economy::HUT_SARDINES_A_WEEK
            && t.table_bonuses <= banada_core::table::BONUS_A_DAY
            && t.away <= bricks::AWAY_A_DAY;
        let words = format!("{t:?}, hut {}", s.hut_sardines);
        self.check(LIMITS, fine, || words);
    }

    fn open_day(&mut self) {
        let days = self.days;
        let given = self.act(format!("open day {days}"), LEDGER, |s| {
            gave(economy::opened(s, days))
        });
        if !given.is_zero() {
            self.once(ONCE_DAY, "opened", days.into());
        }
        self.act("open again".into(), AGAIN, |s| {
            gave(economy::opened(s, days))
        });
    }

    fn restart(&mut self) {
        let save = self.save().clone();
        let read = from_bytes(&to_bytes(&save, ID), ID);
        let same = read.as_ref() == Some(&save);
        self.check(RESTART, same, || {
            let differs = read.as_ref().map_or_else(
                || "it does not read back".to_owned(),
                |r| {
                    format!(
                        "shells {} then {}, total {} then {}",
                        save.shells,
                        r.shells,
                        save.total(),
                        r.total()
                    )
                },
            );
            format!("after a restart the save differs: {differs}")
        });
        if let Some(read) = read {
            let mut igloo = Igloo::open(None, ID);
            igloo.update(|s| *s = read);
            self.igloo = igloo;
        }
    }

    fn village(&mut self, what: u64) {
        let now = self.now;
        match what {
            0 => {
                let stage = self.n(4) as u32;
                self.act(format!("tap as stage {stage}"), LEDGER, move |s| {
                    let g = bricks::tap(s, stage);
                    gave(g.made + g.bonus)
                });
            }
            1 => {
                let ms = [1_000, 60_000, 3_600_000, 40 * 3_600_000][self.n(4) as usize];
                let visitors = self.n(12) as usize;
                self.act(format!("work {ms} ms"), LEDGER, move |s| {
                    let g = bricks::work(s, ms, ms / 4, visitors);
                    gave(g.made + g.bonus)
                });
            }
            2 => {
                self.act(format!("back at {now}"), LEDGER, move |s| {
                    // A gap too short for the card is just work: ask that.
                    let gap = now.saturating_sub(s.bricks.last);
                    let quiet = (s.bricks.last != 0
                        && gap > 0
                        && gap < bricks::SHORT_GAP
                        && s.bricks.has_crew())
                    .then(|| {
                        let mut same = s.clone();
                        bricks::seen(&mut same.bricks, now);
                        let g = bricks::work(&mut same, gap * 1_000, 0, 0);
                        g.made + g.bonus
                    });
                    let away = bricks::back(s, now);
                    gave(
                        away.map(|a| a.gain.made + a.gain.bonus)
                            .or(quiet)
                            .unwrap_or_default(),
                    )
                });
            }
            3 => {
                let had = self.save().today.waved;
                let given = self.act("wave".into(), LEDGER, |s| {
                    gave(
                        bricks::wave(s)
                            .map(|g| g.made + g.bonus)
                            .unwrap_or_default(),
                    )
                });
                if !had && !given.is_zero() {
                    self.once(ONCE_DAY, "wave", self.days.into());
                    self.act("wave again".into(), AGAIN, |s| {
                        gave(
                            bricks::wave(s)
                                .map(|g| g.made + g.bonus)
                                .unwrap_or_default(),
                        )
                    });
                }
            }
            4 => {
                let crew = Crew::ALL[self.n(6) as usize];
                let k = [1, 1, 5, 25, 100][self.n(5) as usize];
                self.act(format!("hire {k} {crew:?}"), LEDGER, move |s| {
                    let price = bricks::crew_price_for(&s.bricks, crew, k);
                    if bricks::hire(s, crew, k, now) {
                        took(price)
                    } else {
                        none()
                    }
                });
            }
            5 => {
                let tool = Tool::ALL[self.n(2) as usize];
                self.act(format!("tool {tool:?}"), LEDGER, move |s| {
                    let price = bricks::tool_price(s, tool);
                    if bricks::buy_tool(s, tool) {
                        took(price.unwrap_or_default())
                    } else {
                        none()
                    }
                });
            }
            6 => self.build(),
            7 => {
                self.act("sign a page".into(), LEDGER, |s| {
                    let price = bricks::page_price(&s.bricks);
                    if bricks::sign_page(s) {
                        took(price)
                    } else {
                        none()
                    }
                });
            }
            _ => {
                let memory = Memory::ALL[self.n(3) as usize];
                let days = self.days;
                let given = self.act(format!("thaw {memory:?}"), LEDGER, move |s| {
                    gave(
                        bricks::thaw(s, memory, days)
                            .map(|g| g.bonus)
                            .unwrap_or_default(),
                    )
                });
                if !given.is_zero() {
                    self.once(ONCE_EVER, "first thaw", 0);
                }
            }
        }
    }

    fn build(&mut self) {
        let friends = self.friends.clone();
        let next = bricks::next(&self.save().bricks, &friends);
        let Some((landmark, price)) = next else {
            return;
        };
        self.act(format!("build {landmark:?}"), LEDGER, move |s| {
            if bricks::build(s, &friends).is_some() {
                took(price)
            } else {
                none()
            }
        });
    }

    fn shopping(&mut self, what: u64) {
        match what {
            0 => {
                let want = 1 + self.n(3);
                self.act(format!("buy {want} levels, or all"), LEDGER, move |s| {
                    let most = levels::most(s);
                    let k = if want == 3 {
                        most
                    } else {
                        (want as u32).min(most)
                    };
                    let price = levels::price_for(s, k);
                    if levels::buy(s, k) {
                        took(price.unwrap_or_default())
                    } else {
                        none()
                    }
                });
            }
            1 => {
                self.act("prestige".into(), LEDGER, |s| {
                    levels::prestige(s);
                    none()
                });
            }
            2 => {
                let item = Item::ALL[self.n(Item::ALL.len() as u64) as usize];
                let week = self.n(8);
                self.act(format!("Snow Market {item:?}"), LEDGER, move |s| {
                    market::toggle(s, item);
                    if market::buy(s, item, week, "2027-09-01") {
                        took(market::price(item))
                    } else {
                        none()
                    }
                });
            }
            3 => {
                let thing = Decor::ALL[self.n(Decor::ALL.len() as u64) as usize];
                let week = self.n(8);
                self.act(format!("decoration {thing:?}"), LEDGER, move |s| {
                    village::toggle(s, thing);
                    if village::buy(s, thing, week) {
                        took(village::price(thing))
                    } else {
                        none()
                    }
                });
            }
            4 => {
                let all: Vec<Thing> = Thing::all().collect();
                let Some(thing) = self.pick(&all) else { return };
                let show = self.n(9) as u8;
                self.act(format!("finish {thing:?}"), LEDGER, move |s| {
                    finishes::show(s, thing, show);
                    let next = finishes::next(s, thing);
                    if finishes::buy_finish(s, thing) {
                        took(next.map(|n| n.1).unwrap_or_default())
                    } else {
                        none()
                    }
                });
            }
            5 => {
                let things = self.things.clone();
                let Some(thing) = self.pick(&things) else {
                    return;
                };
                self.act(format!("stall {}", thing.id), LEDGER, move |s| {
                    let all: Vec<&StallThing> = things.iter().collect();
                    stall::put_away(s, &thing.id);
                    if stall::buy(s, &thing.id, "2027-09-01", &all) {
                        took(thing.price)
                    } else {
                        none()
                    }
                });
            }
            6 => {
                let treat = Treat::ALL[self.n(3) as usize];
                let fish = self.n(120) as u32;
                self.act(format!("treat {treat:?}, {fish} fish"), LEDGER, move |s| {
                    let bought = economy::buy_treat(s, treat);
                    economy::feed(s, treat, Treat::Salmon);
                    economy::fished(s, fish);
                    if bought {
                        took(treat.price().unwrap_or_default())
                    } else {
                        none()
                    }
                });
            }
            _ => {
                let roll = self.rng.next_u64();
                let had = self.save().today.wished;
                let mut wished = false;
                self.act("wish".into(), LEDGER, |s| {
                    wished = village::wish(s, roll).is_some();
                    if wished {
                        took(village::WISH_PRICE)
                    } else {
                        none()
                    }
                });
                if wished {
                    self.check(ONCE_DAY, !had, || "a second wish in one day".into());
                }
            }
        }
    }

    fn daily(&mut self, what: u64) {
        let days = self.days;
        match what {
            0 => {
                let day = self.site_day - self.n(3) as u32;
                let given = self.act(format!("hands of site day {day}"), LEDGER, move |s| {
                    gave(economy::hands(s, day))
                });
                if !given.is_zero() {
                    self.once(ONCE_DAY, "hands", day.into());
                    self.act("hands again".into(), AGAIN, move |s| {
                        gave(economy::hands(s, day))
                    });
                }
            }
            1 => {
                let fresh = self.id() + (1 << 62);
                let id = if chance(&mut self.rng, 40) {
                    self.pick(&self.solo.clone()).unwrap_or(fresh)
                } else {
                    fresh
                };
                self.solo.push(id);
                let won = chance(&mut self.rng, 50);
                let given = self.act(format!("solo game {id}"), LEDGER, move |s| {
                    gave(economy::solo_game(s, id, won))
                });
                if !given.is_zero() {
                    self.once(ONCE_DAY, "solo game", days.into());
                    self.act("same solo game again".into(), AGAIN, move |s| {
                        gave(economy::solo_game(s, id, won))
                    });
                }
            }
            2 => {
                let place = 1 + self.n(4) as usize;
                let mut paid = false;
                self.act(format!("Hold'em alone, place {place}"), LEDGER, |s| {
                    let got = economy::holdem::solo_prize(s, place);
                    paid = got.is_some();
                    gave(got.unwrap_or_default())
                });
                if paid {
                    self.once(ONCE_DAY, "poker prize", days.into());
                }
            }
            3 => {
                let night = self.n(6) as usize;
                let bits = self.n(16);
                let (pearls, aurora) =
                    ([bits & 1 != 0, bits & 2 != 0, bits & 4 != 0], bits & 8 != 0);
                let had = self.save().night(night);
                let mut first = false;
                let mut found = 0;
                self.act(format!("clear night {night}"), LEDGER, |s| {
                    let haul = economy::cleared(s, night, pearls, aurora);
                    (first, found) = (haul.first, haul.pearls);
                    gave(haul.shells)
                });
                if first {
                    self.once(ONCE_EVER, "first clear", night as u64);
                }
                let new = had
                    .pearls
                    .iter()
                    .zip(pearls)
                    .filter(|(had, got)| !**had && *got)
                    .count() as u32;
                self.check(ONCE_EVER, found == new, || {
                    format!("{found} pearls paid, {new} were new")
                });
            }
            4 => {
                let night = chance(&mut self.rng, 40);
                let most = if night { MOST_NIGHT_DUE } else { MOST_GAME_DUE };
                let fresh = Due {
                    id: self.id(),
                    night,
                    won: true,
                    pay: self.n(u64::from(most) + 3) as u32,
                };
                // Sooner or later the site hears that a due is in, and drops it.
                let step = self.step;
                self.dues.retain(|d| step - d.0 < DUE_SAID_FOR);
                let old = if chance(&mut self.rng, 40) {
                    self.pick(&self.dues.clone())
                } else {
                    None
                };
                let due = old.map_or_else(|| fresh.clone(), |d| d.1);
                if due.id == fresh.id {
                    self.dues.push((step, fresh));
                }
                let id = due.id;
                let again = due.clone();
                let given = self.act(format!("due {id} of {}", due.pay), LEDGER, move |s| {
                    gave(economy::room_due(s, &due))
                });
                if !given.is_zero() {
                    self.once(ONCE_ID, "due", id);
                    self.act("same due again".into(), AGAIN, move |s| {
                        gave(economy::room_due(s, &again))
                    });
                }
            }
            5 => {
                let stage = Stage::ALL[self.n(4) as usize];
                let had = self.save().stages_paid;
                let given = self.act(format!("grew to {stage:?}"), LEDGER, move |s| {
                    gave(economy::grew_up(s, stage))
                });
                if !given.is_zero() {
                    for i in had + 1..=self.save().stages_paid {
                        self.once(ONCE_EVER, "stage", i.into());
                    }
                }
            }
            6 => {
                let had = self.save().today.walrus;
                let mut helped = false;
                self.act("Walrus".into(), LEDGER, |s| {
                    let total = s.total();
                    helped = economy::walrus(s);
                    if helped {
                        gave(Shells::from(economy::WALRUS_TO).saturating_sub(total))
                    } else {
                        none()
                    }
                });
                if helped {
                    self.check(ONCE_DAY, !had, || "the Walrus helped twice in a day".into());
                }
            }
            7 => {
                let had = (self.save().today.brick_first, self.save().today.brick_order);
                let order = chance(&mut self.rng, 50);
                let given = self.act(format!("brick day or order ({order})"), LEDGER, move |s| {
                    gave(if order {
                        economy::brick_order(s)
                    } else {
                        economy::brick_day(s)
                    })
                });
                if !given.is_zero() {
                    self.check(ONCE_DAY, !(if order { had.1 } else { had.0 }), || {
                        "paid again the same day".into()
                    });
                }
            }
            _ => {
                let hut = chance(&mut self.rng, 70);
                self.act("fishing hut".into(), LEDGER, move |s| {
                    economy::hut_sardine(s, hut);
                    none()
                });
            }
        }
    }

    fn post(&mut self, what: u64) {
        match what {
            // The owner's gifts, and now and then his editor setting a purse.
            0 if !self.gentle => {
                let id = format!("g{}", self.id());
                let shells = [-1_000_000, -30, -1, 0, 5, 40, 1_000_000][self.n(7) as usize];
                let exact = chance(&mut self.rng, 12).then(|| {
                    let n = [
                        Shells::ZERO,
                        5u32.into(),
                        24u32.into(),
                        100u32.into(),
                        Shells::from(1_000_000u32),
                        Shells::pow10(20),
                        Shells::pow10(40),
                        Shells::PURSE.saturating_sub(50u32),
                        Shells::PURSE,
                    ][self.n(9) as usize];
                    let owned = self.save().owned.clone();
                    Purse {
                        shells: n,
                        sardines: 2,
                        salmon: 1,
                        jellies: 1,
                        jar: self.save().jar,
                        owned: gift::purse(&IglooSave {
                            owned,
                            ..Default::default()
                        })
                        .owned,
                    }
                });
                let edit = exact.map(|purse| Edit {
                    purse: Some(purse),
                    ..Default::default()
                });
                let take = if chance(&mut self.rng, 10) {
                    vec!["sled".to_owned()]
                } else {
                    vec![]
                };
                let fresh = Gift {
                    id,
                    shells: shells.into(),
                    sardines: 1,
                    give: vec!["kite".into()],
                    take,
                    edit,
                    ..Gift::default()
                };
                let gift = if chance(&mut self.rng, 30) {
                    self.pick(&self.gifts.clone()).unwrap_or(fresh)
                } else {
                    fresh
                };
                // The site keeps thirty of a friend's gifts.
                self.gifts.push(gift.clone());
                let over = self.gifts.len().saturating_sub(30);
                self.gifts.drain(..over);
                let key = gift.id[1..].parse().unwrap_or(0);
                let mut new = false;
                self.act(format!("gift {} {shells}", gift.id), LEDGER, |s| {
                    // A gift moves the purse alone; the editor's exact purse
                    // also takes what was set aside for the village.
                    let mut purse = s.shells;
                    gift.shells.apply(&mut purse);
                    let had = s.shells;
                    let aside = s.village.pending.as_ref().map_or(Shells::ZERO, |p| p.held);
                    new = gift::apply(s, &gift).is_some();
                    let (now, had) = match gift.edit.as_ref().and_then(|e| e.purse.as_ref()) {
                        _ if !new => return none(),
                        Some(exact) => (exact.shells, had + aside),
                        None => (purse, had),
                    };
                    Moved {
                        gave: now.saturating_sub(had),
                        took: had.saturating_sub(now),
                        earns: false,
                    }
                });
                if new {
                    self.once(ONCE_ID, "gift", key);
                }
            }
            1 => {
                let n = self.id();
                let treat = [None, Some(Gifted::Sardine), Some(Gifted::Salmon)][self.n(3) as usize];
                let fresh = Visit {
                    id: format!("v{n}"),
                    from: "F1".into(),
                    kind: Kind::Sent,
                    left: Left {
                        shells: self.n(40) as u32,
                        sardines: 1,
                    },
                    treat,
                    made: self.now,
                };
                let visit = if chance(&mut self.rng, 40) {
                    self.pick(&self.visits.clone()).unwrap_or(fresh)
                } else {
                    fresh
                };
                // The site holds twenty visits for a host.
                self.visits.push(visit.clone());
                let over = self.visits.len().saturating_sub(20);
                self.visits.drain(..over);
                let card = self.friends[1].card.clone();
                let key = visit.id[1..].parse().unwrap_or(0);
                let mut new = false;
                self.act(format!("visit {}", visit.id), LEDGER, |s| {
                    let entry = visits::apply(s, &visit, Some(("F1", &card)));
                    new = entry.is_some();
                    visits::stayed(s, 7);
                    gave(entry.map(|e| e.shells).unwrap_or_default())
                });
                if new {
                    self.once(ONCE_ID, "visit", key);
                }
            }
            _ => {
                let treat = if chance(&mut self.rng, 50) {
                    Gifted::Sardine
                } else {
                    Gifted::Salmon
                };
                let now = self.now;
                self.act(format!("send a {treat:?}"), LEDGER, move |s| {
                    let cost = Shells::from(visits::price(treat)).min(s.shells);
                    visits::paid(s, treat, now);
                    took(cost)
                });
            }
        }
    }

    fn set_aside(&mut self, what: u64) {
        match what {
            0 => {
                let once = Once::ALL[self.n(Once::ALL.len() as u64) as usize];
                let id = format!("u{}", self.id());
                self.asked.push(id.clone());
                self.act(format!("hold for {once:?}"), LEDGER, move |s| {
                    village::hold(s, id, once);
                    none()
                });
            }
            1 => {
                let project = Project::ALL[self.n(Project::ALL.len() as u64) as usize];
                let shells = [1, 10, 80, 5_000][self.n(4) as usize];
                let id = format!("c{}", self.id());
                self.asked.push(id.clone());
                self.act(
                    format!("chip {shells} into {project:?}"),
                    LEDGER,
                    move |s| {
                        village::hold_chip(s, id, project, shells);
                        none()
                    },
                );
            }
            2 => {
                let pending = self.save().village.pending.as_ref().map(|p| p.id.clone());
                let old = self.pick(&self.asked.clone());
                let id = if chance(&mut self.rng, 75) {
                    pending.or(old)
                } else {
                    old
                };
                let Some(id) = id else { return };
                let taken = [0, 1, 25, 10_000][self.n(4) as usize];
                let mut settled = false;
                self.act(format!("village answers {id} took {taken}"), LEDGER, |s| {
                    let held = s.village.pending.as_ref().map_or(Shells::ZERO, |p| p.held);
                    settled = village::settle(s, &id, taken);
                    if settled {
                        took(held.min(taken.into()))
                    } else {
                        none()
                    }
                });
                if settled {
                    let key = id[1..].parse().unwrap_or(0);
                    self.once(ONCE_ID, "village asking", key);
                }
            }
            _ => {
                let project = Project::ALL[self.n(Project::ALL.len() as u64) as usize];
                self.act("the village builds".into(), LEDGER, move |s| {
                    village::add_built(&mut s.village, &[project]);
                    none()
                });
            }
        }
    }

    /// The friends' Igloo 21 table.
    fn friends_table(&mut self, what: u64) {
        let round = self.round;
        match what {
            0 => {
                let amount = [5, 25, 200][self.n(3) as usize];
                let fun = chance(&mut self.rng, 15);
                self.act(format!("bet {amount} on round {round}"), LEDGER, move |s| {
                    economy::table_bet(s, round, amount, fun);
                    none()
                });
            }
            1 => {
                let more = [5, 25][self.n(2) as usize];
                // Taken back as the app does it: right after, because it
                // couldn't be saved.
                let undo = chance(&mut self.rng, 25);
                if chance(&mut self.rng, 15) {
                    self.act(
                        format!("bet {more} on round {round} and take it back"),
                        LEDGER,
                        move |s| {
                            if economy::table_bet(s, round, more, false) {
                                economy::table_undo(s, more, true);
                            }
                            none()
                        },
                    );
                } else {
                    self.act(
                        format!("put {more} more (taken back: {undo})"),
                        LEDGER,
                        move |s| {
                            if economy::table_more(s, round, more) && undo {
                                economy::table_undo(s, more, false);
                            }
                            none()
                        },
                    );
                }
            }
            2 => {
                // By then the site is rounds further on.
                self.round += 1;
                self.act("table silent: give up".into(), LEDGER, |s| {
                    economy::table_give_up(s);
                    none()
                });
            }
            _ => {
                self.round += u64::from(chance(&mut self.rng, 70));
                let held = self.save().held;
                // The round held here, or one the site still remembers.
                let of = if chance(&mut self.rng, 75) {
                    held.map_or(round, |h| h.round)
                } else {
                    round.saturating_sub(self.n(4))
                };
                let staked = held.filter(|h| h.round == of).map_or(25, |h| h.shells);
                let paid_back = [0, staked, staked * 2, staked * 5 / 2][self.n(4) as usize];
                let over = Settled {
                    round: of,
                    staked,
                    back: paid_back,
                    bonus: chance(&mut self.rng, 20),
                    at: 0,
                };
                let phase = [
                    Phase::Betting,
                    Phase::Asking,
                    Phase::Picking,
                    Phase::Unknown,
                ][self.n(4) as usize];
                let there = chance(&mut self.rng, 30);
                let chair = there.then(|| Chair {
                    key: "me".into(),
                    bet: staked,
                    ..Chair::default()
                });
                let answer = Answer {
                    phase,
                    round: self.round,
                    me: chair.as_ref().map(|_| 0),
                    seats: chair.into_iter().collect(),
                    owed: vec![over],
                    ..Answer::default()
                };
                let sure = chance(&mut self.rng, 70);
                let mut settled = false;
                self.act(
                    format!("table says round {of}: {staked} became {paid_back}"),
                    LEDGER,
                    |s| {
                        let mine = s.held.filter(|h| h.round == over.round);
                        let mut bonus = Shells::ZERO;
                        if mine.is_some() {
                            let left = banada_core::blackjack::in_shells(
                                paid_back.into(),
                                mine.map_or(Shells::ZERO, |h| h.unit),
                            );
                            if over.bonus && s.today.table_bonuses < banada_core::table::BONUS_A_DAY
                            {
                                let room = Shells::PURSE.saturating_sub(s.shells + left);
                                bonus =
                                    economy::worth(s, economy::TABLE_BONUS_MINUTES, BONUS_SHELLS)
                                        .min(room);
                            }
                        }
                        economy::table_heard(s, &answer, sure);
                        economy::table_heard(s, &answer, sure);
                        settled = mine.is_some();
                        match mine {
                            Some(h) => {
                                let shells =
                                    |n: u32| banada_core::blackjack::in_shells(n.into(), h.unit);
                                Moved {
                                    gave: shells(paid_back) + bonus,
                                    took: shells(h.shells),
                                    earns: false,
                                }
                            }
                            None => none(),
                        }
                    },
                );
                if settled {
                    self.once(ONCE_ID, "table round", of);
                    // The site takes no bet on a round that is over.
                    self.round = self.round.max(of + 1);
                }
            }
        }
    }

    /// Buy-ins for pots: the game room's and Hold'em's.
    fn pots(&mut self, what: u64) {
        let now = self.now;
        match what {
            0 => {
                let whose = if chance(&mut self.rng, 50) {
                    Whose::Room
                } else {
                    Whose::Holdem
                };
                let stake = pot::BUY_INS[self.n(3) as usize];
                let ticket = self.id();
                let undone = chance(&mut self.rng, 10);
                let mut bought = false;
                self.act(
                    format!("buy in {stake} at {whose:?}, ticket {ticket}"),
                    LEDGER,
                    |s| {
                        bought = economy::pot::buy(s, whose, ticket, 1, stake, now);
                        if bought && undone {
                            economy::pot::undo(s, ticket);
                        }
                        none()
                    },
                );
                if bought && !undone {
                    let of = 2 + self.n(5) as u8;
                    let pay = [0, stake * u32::from(of), stake][self.n(3) as usize];
                    let due = pot::Due {
                        ticket,
                        game: banada_core::gamenight_result::NightGame::Dice,
                        room: 1,
                        stake,
                        pay,
                        place: if pay > 0 { 1 } else { 2 },
                        of,
                        at: now,
                    };
                    self.seats.push((whose, due));
                    let over = self.seats.len().saturating_sub(30);
                    self.seats.drain(..over);
                }
            }
            1 => {
                let held = self.save().poker.hold.map(|h| h.ticket);
                let mine = self
                    .seats
                    .iter()
                    .find(|s| Some(s.1.ticket) == held)
                    .cloned();
                let any = self.pick(&self.seats.clone());
                let Some((whose, due)) = (if chance(&mut self.rng, 50) {
                    mine.or(any)
                } else {
                    any
                }) else {
                    return;
                };
                let shown = chance(&mut self.rng, 20);
                let sure = chance(&mut self.rng, 60);
                let says = !shown && chance(&mut self.rng, 70);
                let ticket = due.ticket;
                let returned = self
                    .save()
                    .poker
                    .returned
                    .iter()
                    .any(|r| r.ticket == ticket);
                let rule = if says && returned {
                    OWED_AFTER_GIVEN_BACK
                } else {
                    LEDGER
                };
                let mut counted = false;
                // Today's limit on winnings, and how much was counted against it.
                let mut limit = (Shells::ZERO, Shells::ZERO);
                let what = format!("{whose:?} says ticket {ticket}: owed {says} (paid {}, gets {}), seated {shown}, sure {sure}", due.stake, due.pay);
                self.act(what, rule, |s| {
                    let hold = economy::pot::held(s, whose).filter(|h| h.ticket == ticket);
                    let back = s
                        .poker
                        .returned
                        .iter()
                        .find(|r| r.ticket == ticket && r.room == (whose == Whose::Room))
                        .copied();
                    // What the seat cost in this player's shells, and at what unit.
                    let seat = hold
                        .map(|h| (h.unit, h.free, h.put()))
                        .or_else(|| back.map(|r| (r.unit, r.free, r.put())));
                    let room = seat.map_or(Shells::ZERO, |(unit, ..)| {
                        economy::pot::room_for(s, due.stake, unit)
                    });
                    let (won, owes) = (s.today.pot_won, s.poker.owes);
                    let base = hold.map(|h| (s.shells + h.put()).saturating_sub(h.put()));
                    let owed = if says {
                        std::slice::from_ref(&due)
                    } else {
                        &[]
                    };
                    let tickets = if shown { vec![ticket] } else { vec![] };
                    let heard = economy::pot::settle(s, whose, 1, owed, &tickets, sure, now);
                    counted = heard.counted.contains(&ticket);
                    limit = (room, s.today.pot_won.saturating_sub(won));
                    let Some((unit, free, stake)) = seat.filter(|_| counted) else {
                        return none();
                    };
                    let full = if free {
                        Shells::ZERO
                    } else {
                        banada_core::blackjack::in_shells(due.pay.into(), unit)
                    };
                    let pay = if full > stake {
                        stake + full.saturating_sub(stake).min(room)
                    } else {
                        full
                    };
                    // The player's own stake goes back even into a full purse.
                    let gave = base.map_or(pay, |base| {
                        let own = if owes.is_zero() {
                            pay.min(stake)
                        } else {
                            Shells::ZERO
                        };
                        own + pay
                            .saturating_sub(own)
                            .min(Shells::PURSE.saturating_sub(base + own))
                    });
                    Moved {
                        gave,
                        took: stake,
                        earns: false,
                    }
                });
                self.check(LIMITS, limit.1 <= limit.0, || {
                    format!(
                        "{} more was won from pots with room for {}",
                        limit.1, limit.0
                    )
                });
                if counted {
                    self.once(ONCE_ID, "pot ticket", ticket);
                }
            }
            _ => {
                let whose = if chance(&mut self.rng, 50) {
                    Whose::Room
                } else {
                    Whose::Holdem
                };
                self.act(format!("give up on {whose:?}"), LEDGER, move |s| {
                    economy::pot::date_returned(s, now);
                    economy::pot::give_up(s, whose, now);
                    none()
                });
            }
        }
    }

    /// A hand of solo Igloo 21 through the real engine: the stake leaves the
    /// purse until the hand is over.
    fn hand(&mut self) {
        let playing = self.save().table.playing();
        let what = if playing { 1 + self.n(8) } else { 0 };
        let bet = [5, 25, 200][self.n(3) as usize];
        let stake = [Stake::Shells(bet), Stake::Shells(bet), Stake::Sardine][self.n(3) as usize];
        let seed = self.rng.next_u64();
        let down = |s: &IglooSave| {
            s.table.round.as_ref().map_or(0u64, |r| match r.stake {
                Stake::Shells(n) => {
                    r.hands
                        .iter()
                        .map(|h| u64::from(n) * (1 + u64::from(h.doubled)))
                        .sum::<u64>()
                        + u64::from(r.insured)
                }
                _ => 0,
            })
        };
        self.act(
            format!("Igloo 21 alone: move {what} ({stake:?})"),
            LEDGER,
            move |s| {
                let before = if s.table.playing() { down(s) } else { 0 };
                let was = s.table.clone();
                match what {
                    0 => {
                        let _ = blackjack::deal_at_home(s, stake, [0; 3], || seed);
                    }
                    1 => blackjack::hit(s),
                    2 => blackjack::stand(s),
                    3 => blackjack::double(s),
                    4 => blackjack::split(s),
                    5 => blackjack::insure(s),
                    6 => blackjack::decline(s),
                    7 => blackjack::even_money(s),
                    _ => blackjack::surrender(s),
                }
                let Some(round) = s.table.round.as_ref().filter(|_| s.table != was) else {
                    return none();
                };
                if round.over() {
                    let net = before as i64 + round.gain().shells;
                    let shells =
                        |n: i64| banada_core::blackjack::in_shells(n.max(0) as u64, s.table_unit);
                    Moved {
                        gave: shells(net),
                        took: shells(-net),
                        earns: false,
                    }
                } else {
                    took(banada_core::blackjack::in_shells(
                        down(s) - before,
                        s.table_unit,
                    ))
                }
            },
        );
    }

    /// What must be true whatever was just done.
    fn standing_rules(&mut self) {
        let mut s = self.save().clone();
        if s.held.is_none_or(|h| h.shells == 0)
            && s.poker.hold.is_none()
            && s.village.pending.is_none()
            && !s.table.playing()
        {
            let full = s.total() >= Shells::PURSE;
            let tapped = bricks::tap(&mut s, 0);
            let can =
                full || !(tapped.made + tapped.bonus).is_zero() || economy::walrus_would_help(&s);
            let words = format!("purse {}", s.shells);
            self.check(EARN, can, || words);
        }
        let next = bricks::next(&s.bricks, &self.friends).map(|n| n.1);
        let page = bricks::page_price(&s.bricks);
        let level = levels::price_for(&s, 1).unwrap_or_default();
        let fits = next.is_none_or(|p| p <= Shells::PURSE)
            && page <= Shells::PURSE
            && level <= Shells::PURSE;
        let words = format!(
            "landmark {next:?}, page {page}, level {level}, Winter {}",
            s.bricks.night()
        );
        self.check(PRICES, fits, || words);
    }

    fn step(&mut self) {
        self.step += 1;
        match self.n(100) {
            0..4 => {
                self.days += 1 + u32::from(chance(&mut self.rng, 5)) * self.n(9) as u32;
                self.site_day += 1;
                self.now += 3_600 * (1 + self.n(48));
                self.open_day();
            }
            4..8 => {
                // A clock that jumps, either way, by a little or a lot.
                let by = [
                    30,
                    61,
                    3_600,
                    9 * 3_600,
                    3 * 86_400,
                    40 * 86_400,
                    400 * 86_400,
                ][self.n(7) as usize];
                self.now = if chance(&mut self.rng, 40) {
                    self.now.saturating_sub(by).max(1_000_000)
                } else {
                    self.now + by
                };
                self.village(2);
            }
            8..11 => self.restart(),
            11..36 => {
                let what = self.n(9);
                self.village(what);
            }
            36..50 => {
                let what = self.n(8);
                self.shopping(what);
            }
            50..66 => {
                let what = self.n(9);
                self.daily(what);
            }
            66..72 => {
                let what = self.n(3);
                self.post(what);
            }
            72..79 => {
                let what = self.n(4);
                self.set_aside(what);
            }
            79..86 => {
                let what = self.n(4);
                self.friends_table(what);
            }
            86..93 => {
                let what = self.n(3);
                self.pots(what);
            }
            _ => self.hand(),
        }
        self.limits();
        self.standing_rules();
    }
}

/// Where a walk starts: from nothing up to everything.
fn start(seed: u64) -> IglooSave {
    let mut s = IglooSave::default();
    let kind = seed % 4;
    if kind == 0 {
        return s;
    }
    s.shells = [
        Shells::ZERO,
        Shells::from(100_000u32),
        Shells::pow10(40),
        Shells::PURSE,
    ][kind as usize];
    if kind >= 2 {
        s.bricks.crew = [120, 90, 60, 40, 20, 10];
        s.bricks.pages = if kind == 3 { 170 } else { 40 };
        s.bricks.night = if kind == 3 { 30 } else { 1 };
        s.owned = vec![Item::Sled, Item::Snowman];
        s.village.built = Project::ALL.to_vec();
        s.rank = Rank {
            level: 48,
            prestige: if kind == 3 { 9 } else { 2 },
            master: 0,
        };
        // As loading a village of an older Winter does.
        s.bricks.settle_guest_star();
    }
    s
}

fn walk(seed: u64, steps: u64) -> Tally {
    let mut world = World::new(seed, start(seed), false);
    world.open_day();
    for _ in 0..steps {
        world.step();
    }
    world.tally
}

// ----------------------------------------------------------------- Prices ---

/// Levels at every level of every prestige, and every dear thing there is.
fn prices(t: &mut Tally) {
    for prestige in 0..=levels::PRESTIGES {
        let master = prestige == levels::PRESTIGES;
        let mut before = Shells::ZERO;
        for level in 1..=if master { 1 } else { levels::TOP } {
            let at = |shells| IglooSave {
                shells,
                rank: Rank {
                    level,
                    prestige,
                    master: 0,
                },
                ..Default::default()
            };
            let s = at(Shells::ZERO);
            let next = levels::next_price(&s);
            if let Some(p) = next {
                t.check(PRICES, p <= Shells::PURSE, || {
                    format!("level {level}, prestige {prestige} costs {p}")
                });
                if !master {
                    t.check(RISING, p > before, || {
                        format!("level {level}, prestige {prestige}: {p} after {before}")
                    });
                    before = p;
                }
            }
            let left = if master { 1_000 } else { levels::TOP - level };
            for k in [1, 2, left / 2, left]
                .into_iter()
                .filter(|&k| k > 0 && k <= left)
            {
                let price = levels::price_for(&s, k).unwrap_or(Shells::MAX);
                for (shells, want) in [
                    (price.saturating_sub(1u32), k - 1),
                    (price, k),
                    (price + 1, k),
                ] {
                    let mut s = at(shells);
                    let most = levels::most(&s);
                    let past = levels::price_for(&s, most + 1).filter(|p| *p <= shells);
                    let one_more = levels::buy(&mut s, most + 1);
                    let all = most == 0 || levels::buy(&mut s, most);
                    t.check(MOST, most == want && !one_more && all && past.is_none(), || format!("level {level}, prestige {prestige}, {shells} shells: shows {most}, expected {want}, one more {one_more}"));
                }
            }
        }
    }
    for night in [1, 2, 5, 22, 23, 24, 100] {
        for guests in 0..bricks::GUESTS {
            let mut b = IglooSave::default().bricks;
            b.night = night;
            b.guests = vec![Default::default(); guests];
            for l in Landmark::ALL {
                let p = bricks::price(&b, l);
                t.check(PRICES, p <= Shells::PURSE, || {
                    format!("{l:?} in Winter {night} with {guests} guests costs {p}")
                });
            }
        }
    }
    for pages in 0..bricks::PAGES {
        let mut b = IglooSave::default().bricks;
        b.pages = pages;
        let p = bricks::page_price(&b);
        t.check(PRICES, p <= Shells::PURSE, || {
            format!("ledger page {} costs {p}", pages + 1)
        });
    }
    for thing in Thing::all() {
        for n in 1..=banada_ui::finish::MOST {
            let p = finishes::finish_price(thing.price(), n);
            t.check(PRICES, p <= Shells::PURSE, || {
                format!("finish {n} of {thing:?} costs {p}")
            });
        }
    }
}

// -------------------------------------------------------------- Old saves ---

const OLDEST: &str = r#"{"shells": 7}"#;
/// Before there were bricks.
const BEFORE_BRICKS: &str = r#"{"shells": 940, "sardines": 3, "salmon": 1, "jellies": 2, "day": 23, "today": {"opened": true, "replays": 20}, "fish": 11, "jar": 44, "week": 4, "stages_paid": 2, "hands_paid": 19990, "owned": ["sled", "bow_tie", "string_lights"], "out": ["sled"], "gifts": ["g1", "g2"], "nights": [{"best": 100, "attempts": 9, "cleared": true, "pearls": [true, false, true]}, {"best": 40, "attempts": 3}], "muted": false, "edited": false}"#;
/// Bricks were their own money, and there was no village.
const WITH_BRICKS: &str = r#"{"shells": 1285, "day": 40, "today": {"opened": true, "replays": 30, "loads": 1, "load_made": 700}, "owned": ["sled"], "bricks": {"bricks": 184500000, "carry": 5999999, "crew": [31, 24, 18, 12, 7, 3], "tools": [2, 1], "built": ["igloo", "lanterns"], "guests": [{"key": "k", "name": "Sam"}], "paid": ["igloo", "lanterns"], "guests_paid": 1, "night": 1, "last": 1800000000}, "held": {"round": 7, "shells": 25}, "edited": false}"#;
/// 0.30: before the village decorations.
const BEFORE_VILLAGE: &str = r#"{"shells": 1285, "sardines": 2, "day": 14, "today": {"opened": true, "walrus": true, "waved": true}, "jar": 30, "owned": ["sled", "bow_tie"], "out": ["sled"], "gifts": ["g1"], "visits": ["v1"], "room_paid": [3, 4], "last_paid": 12, "muted": true, "edited": false}"#;

fn read(body: &str) -> Option<IglooSave> {
    let mut bytes = banada_core::seal::seal("banada-igloo", ID, body.as_bytes()).into_bytes();
    bytes.push(b'\n');
    bytes.extend(body.as_bytes());
    from_bytes(&bytes, ID)
}

const OLD: &str = "An igloo saved by an older Banada loads and loses nothing";

fn old_saves(t: &mut Tally) {
    let now = include_bytes!("../save/igloo-0.32.0.json");
    let loaded = [
        ("the first", read(OLDEST), 7u64, 0usize),
        ("before the bricks", read(BEFORE_BRICKS), 940, 3),
        (
            "with bricks as money",
            read(WITH_BRICKS),
            1285 + 184_500_000,
            1,
        ),
        ("before the village", read(BEFORE_VILLAGE), 1285, 2),
        (
            "0.32.0",
            from_bytes(now, "me"),
            48_213 + 7_654_321_098_765,
            4,
        ),
    ];
    for (i, (name, save, shells, owned)) in loaded.into_iter().enumerate() {
        t.check(OLD, save.is_some(), || format!("{name}: it does not read"));
        let Some(save) = save else { continue };
        let kept = save.shells == Shells::from(shells) && save.owned.len() == owned && !save.edited;
        t.check(OLD, kept, || {
            format!(
                "{name}: {} shells and {} things after loading",
                save.shells,
                save.owned.len()
            )
        });
        let old = save.clone();
        let mut world = World::new(900 + i as u64, save, true);
        for _ in 0..DAYS_FOR_OLD {
            world.days += 1;
            world.site_day += 1;
            world.now += 86_400;
            world.open_day();
            for _ in 0..40 {
                world.step();
            }
        }
        let s = world.save();
        let lost = [
            (!old.owned.iter().all(|i| s.owned.contains(i))).then_some("a Snow Market thing"),
            (!old.gifts.iter().all(|i| s.gifts.contains(i))).then_some("a remembered gift"),
            (!old.bricks.paid.iter().all(|l| s.bricks.paid.contains(l)))
                .then_some("a paid landmark"),
            (s.bricks.stars < old.bricks.stars || s.bricks.pages < old.bricks.pages)
                .then_some("stars or pages"),
            (!old
                .nights
                .iter()
                .enumerate()
                .all(|(i, n)| !n.cleared || s.night(i).cleared))
            .then_some("a cleared Night"),
            (s.stages_paid < old.stages_paid || s.jar < old.jar).then_some("growth"),
        ];
        let lost: Vec<&str> = lost.into_iter().flatten().collect();
        t.check(OLD, lost.is_empty(), || {
            format!("{name}: after {DAYS_FOR_OLD} days lost {lost:?}")
        });
        t.add(world.tally);
    }
}

// --------------------------------------------- A case chance rarely finds ---

/// Offline for a day with a seat paid: the buy-in comes back and is spent.
/// Then the site says that the game was played, and lost.
fn lost_seat_spent(t: &mut Tally) {
    let mut s = IglooSave {
        shells: 100u32.into(),
        ..Default::default()
    };
    economy::pot::buy(&mut s, Whose::Room, 7, 1, 100, 10);
    let back = economy::pot::give_up(&mut s, Whose::Room, 10 + economy::pot::SILENT_SECS);
    let spent = s.shells.pay(100u32);
    let due = pot::Due {
        ticket: 7,
        game: banada_core::gamenight_result::NightGame::Dice,
        room: 1,
        stake: 100,
        pay: 0,
        place: 2,
        of: 2,
        at: 0,
    };
    let had = s.total();
    let heard = economy::pot::settle(&mut s, Whose::Room, 1, &[due], &[], true, 100_000);
    let paid = had.saturating_sub(s.total()) + s.poker.owes;
    t.check(OWED_AFTER_GIVEN_BACK, back == 100 && spent && heard.counted == [7] && paid == Shells::from(100u32), || {
        format!("sit down for 100 with 100 shells, hear nothing for a day (the 100 come back), spend them, then the site says the seat lost: it takes {paid} of the 100, and the winner keeps all of them, so shells appear from nowhere")
    });
}

// ------------------------------------------------------------- The report ---

/// Things that hold as written, but that the owner may want to know.
fn notes() -> Vec<Finding> {
    let mut notes = Vec::new();
    // The clock turned back and forward again.
    let mut s = IglooSave::default();
    s.bricks.crew[0] = 50;
    let t = 1_800_000_000;
    bricks::back(&mut s, t);
    let again = |s: &mut IglooSave, hours: u64| {
        bricks::back(s, t + 10 * 3_600);
        bricks::back(s, t + 10 * 3_600 - hours * 3_600);
        bricks::back(s, t + 10 * 3_600).map_or(0, |a| a.seconds / 3_600)
    };
    let short = again(&mut s.clone(), 24);
    let long = again(&mut s, 72);
    if long > 0 {
        notes.push(Finding { weight: Weight::Look, words: format!("Turning the PC's clock back 3 days and then forward again pays {long} hours of away work a second time (1 day back pays {short}). It stops at {} hours a Banada day.", bricks::AWAY_A_DAY / 3_600) });
    }
    // How many payments push an old number off the remembered list.
    let mut s = IglooSave::default();
    let due = Due {
        id: 1,
        night: false,
        won: true,
        pay: 5,
    };
    economy::room_due(&mut s, &due);
    let others = (1..1_000u64).find(|i| {
        economy::solo_game(&mut s, (1 << 62) + i, true);
        !economy::room_due(&mut s.clone(), &due).is_zero()
    });
    if let Some(others) = others {
        notes.push(Finding { weight: Weight::Fine, words: format!("A game payment could be paid again only after {others} other payments or games against buddies, with the site never hearing back in between. In practice the app answers the site long before.") });
    }
    notes
}

fn everything(seeds: u64, steps: u64) -> Tally {
    let mut t = Tally::default();
    std::thread::scope(|scope| {
        let running: Vec<_> = (0..seeds)
            .map(|seed| scope.spawn(move || walk(seed, steps)))
            .collect();
        for r in running {
            match r.join() {
                Ok(found) => t.add(found),
                Err(_) => t.check(NO_PANIC, false, || "a whole run crashed".into()),
            }
        }
    });
    lost_seat_spent(&mut t);
    prices(&mut t);
    old_saves(&mut t);
    t
}

fn section(t: &Tally, seeds: u64, steps: u64, notes: Vec<Finding>) -> Section {
    let mut table = Table {
        title: "Each rule".into(),
        head: ["Rule", "Times checked", "Held"].map(String::from).to_vec(),
        rows: vec![],
    };
    let mut findings = Vec::new();
    for (name, r) in &t.0 {
        let held = if r.broke == 0 {
            "yes".to_owned()
        } else {
            format!("no, {} of the checks", r.broke)
        };
        table
            .rows
            .push(vec![(*name).to_owned(), r.checked.to_string(), held]);
        if let Some(first) = &r.first {
            findings.push(Finding {
                weight: Weight::Broken,
                words: format!("{name}: broken. First time: {first}."),
            });
        }
    }
    if findings.is_empty() {
        findings.push(Finding {
            weight: Weight::Fine,
            words: "Every rule held every time it was checked.".into(),
        });
    }
    findings.extend(notes);
    Section {
        id: "money-rules",
        title: "The money rules".into(),
        lead: format!("{seeds} pretend PCs each did {steps} random things: playing, buying, closing Banada, turning the clock. A second count of the shells ran beside every one, to see that none appear or vanish."),
        findings,
        charts: vec![],
        tables: vec![table],
    }
}

/// The rules that must always hold, checked at random.
pub(super) fn sections() -> Vec<Section> {
    vec![section(&everything(SEEDS, STEPS), SEEDS, STEPS, notes())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn broken(t: &Tally) -> Vec<String> {
        t.0.iter()
            .filter(|(name, r)| r.broke > 0 && !KNOWN.contains(name))
            .map(|(name, r)| format!("{name}: {}", r.first.clone().unwrap_or_default()))
            .collect()
    }

    #[test]
    fn the_money_rules_hold_at_random() {
        let t = everything(4, 1_000);
        assert_eq!(broken(&t), Vec::<String>::new());
    }

    #[test]
    fn a_seat_given_back_spent_and_lost_is_still_paid_for() {
        let mut t = Tally::default();
        lost_seat_spent(&mut t);
        assert_eq!(broken(&t), Vec::<String>::new());
    }

    #[test]
    #[ignore = "the full count: run by hand, or by the suite"]
    fn every_money_rule() {
        let start = std::time::Instant::now();
        for s in sections() {
            println!("\n== {} ==\n{}", s.title, s.lead);
            for f in &s.findings {
                println!("  {:?}: {}", f.weight, f.words);
            }
            for t in &s.tables {
                for r in &t.rows {
                    println!("    {}", r.join(" | "));
                }
            }
        }
        println!("took {:?}", start.elapsed());
    }
}

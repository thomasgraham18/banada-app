//! Simulated players, to tune the economy's pacing. They call the functions
//! the screens call, so no formula is written twice here; time is passed in.
//!
//! `cargo test -p client --release a_year_of_the_economy -- --ignored --nocapture`
//! prints the table; with `BANADA_SIM_OUT` set, a CSV per player goes there.

use std::fmt::Write as _;

use banada_core::{
    buddy::{most_extra, Buddy, Card, Friend, Stage},
    gamenight::Due,
    pc::days_since_1970,
    shells::Shells,
    village::Decor,
};
use banada_ui::{finish::MOST, Item};

use super::{
    bricks::{self, Crew, Landmark, Memory, Ready, Tool},
    economy,
    finishes::{self, Thing},
    levels, market,
    save::IglooSave,
    village,
};

/// The first day, in seconds since 1970 and as a date.
const START: u64 = 1_800_000_000;
const FIRST_DATE: &str = "2027-01-01";
const DAY: u64 = 24 * 3600;
/// An investment is made when it pays for itself within this many minutes.
const PAYS_BACK: f64 = 10.0 * 24.0 * 60.0;
/// Friends who get a guest igloo.
const FRIENDS: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// Invests, never buys levels.
    Hoarder,
    /// Invests, then levels with half its purse.
    Burner,
    /// The Snow Market and the village as soon as it can, then levels with a
    /// tenth.
    Buyer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rhythm {
    /// Open sixteen hours, away eight.
    Hard,
    /// Sessions of one, two and one hour.
    Active,
    /// Ten minutes once a day.
    Opener,
}

impl Rhythm {
    /// Each session: the hour it starts, its length in minutes, and how often
    /// the player stops to shop.
    fn sessions(self) -> &'static [(u64, u64, u64)] {
        match self {
            Rhythm::Hard => &[(8, 16 * 60, 120)],
            Rhythm::Active => &[(8, 60, 30), (13, 120, 30), (22, 60, 30)],
            Rhythm::Opener => &[(18, 10, 10)],
        }
    }

    /// Taps at the start of each session.
    fn taps(self) -> u32 {
        match self {
            Rhythm::Hard => 200,
            Rhythm::Active => 100,
            Rhythm::Opener => 20,
        }
    }
}

/// An amount as a float, for comparing paybacks and printing powers.
fn float(n: Shells) -> f64 {
    n.to_string().parse().unwrap_or(f64::MAX)
}

/// The date `day` days after `FIRST_DATE` (day 1), and the week the stall is in.
fn date(day: u32) -> (String, u64) {
    let want = days_since_1970(FIRST_DATE).unwrap_or(0) + u64::from(day - 1);
    let (mut y, mut m) = (2027u32, 1u32);
    loop {
        let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        if days_since_1970(&format!("{ny}-{nm:02}-01")).is_some_and(|d| d > want) {
            break;
        }
        (y, m) = (ny, nm);
    }
    let first = days_since_1970(&format!("{y}-{m:02}-01")).unwrap_or(0);
    let text = format!("{y}-{m:02}-{:02}", want - first + 1);
    let week = market::week_of(&text);
    (text, week)
}

fn friends() -> Vec<Friend> {
    (0..FRIENDS)
        .map(|i| {
            let name = format!("F{i}");
            let card = Card { name: name.clone(), buddy: Buddy::of(&name), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, pulse: vec![] };
            Friend { key: name.clone(), owner: name, card, here: false, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None }
        })
        .collect()
}

/// What a player ended a day with.
struct Line {
    day: u32,
    purse: Shells,
    income: Shells,
    pages: u32,
    stars: u32,
    level: u32,
    prestige: u32,
    master: u32,
    left: u64,
}

struct Player {
    kind: Kind,
    rhythm: Rhythm,
    save: IglooSave,
    friends: Vec<Friend>,
    /// Every shell that came in and went out, as the functions said.
    earned: Shells,
    spent: Shells,
    day: u32,
    /// The time, in seconds since 1970.
    now: u64,
    /// The day each number name was first on the counter, from "thousand".
    names: Vec<u32>,
    prestiges: Vec<u32>,
    thaw: Option<u32>,
    full: Option<u32>,
    nothing_left: Option<u32>,
    lines: Vec<Line>,
    /// For each finish: the day the first and the last thing got it, and how
    /// many have.
    tiers: [Option<(u32, u32, u32)>; MOST as usize],
}

impl Player {
    fn new(kind: Kind, rhythm: Rhythm) -> Player {
        Player {
            kind,
            rhythm,
            save: IglooSave::default(),
            friends: friends(),
            earned: Shells::ZERO,
            spent: Shells::ZERO,
            day: 0,
            now: START,
            names: Vec::new(),
            prestiges: Vec::new(),
            thaw: None,
            full: None,
            nothing_left: None,
            lines: Vec::new(),
            tiers: [None; MOST as usize],
        }
    }

    fn gain(&mut self, gain: bricks::Gain) {
        self.earned += gain.made + gain.bonus;
    }

    /// What the counter shows now.
    fn look(&mut self) {
        let purse = self.save.shells;
        while purse >= Shells::pow10(3 * (self.names.len() as u32 + 1)) && self.names.len() < 25 {
            self.names.push(self.day);
        }
        if purse >= Shells::PURSE {
            self.full.get_or_insert(self.day);
        }
    }

    /// What the day brings besides the village, in its first session.
    fn dailies(&mut self) {
        let day = self.day;
        let s = &mut self.save;
        self.earned += economy::hands(s, day);
        if self.rhythm == Rhythm::Opener {
            let stage = Stage::of(day, 0);
            self.earned += economy::grew_up(s, stage);
            return;
        }
        self.earned += economy::grew_up(s, Stage::of(day, most_extra(day)));
        self.earned += economy::solo_game(s, u64::from(day), true);
        self.earned += economy::holdem::solo_prize(s, 1).unwrap_or(Shells::ZERO);
        if day <= 6 {
            self.earned += economy::cleared(s, day as usize - 1, [true; 3], true).shells;
        }
        for _ in 0..economy::REPLAYS_A_DAY {
            self.earned += economy::cleared(s, 0, [false; 3], false).shells;
        }
        // A game with the boys and a game night each week.
        if day % 7 == 3 {
            self.earned += economy::room_due(s, &Due { id: u64::from(day), night: false, won: true, pay: 10 });
        }
        if day % 7 == 6 {
            self.earned += economy::room_due(s, &Due { id: 1_000_000 + u64::from(day), night: true, won: true, pay: 35 });
        }
    }

    fn village(&mut self) {
        while let Some((_, price)) = bricks::next(&self.save.bricks, &self.friends) {
            // The buyer at once; the others when it leaves a half over.
            let wanted = if self.kind == Kind::Buyer { price } else { price.part(3, 2) };
            if self.save.shells < wanted {
                break;
            }
            let Some((_, gain)) = bricks::build(&mut self.save, &self.friends) else { break };
            self.spent += price;
            self.gain(gain);
        }
        if bricks::can_thaw(&self.save.bricks) && bricks::next(&self.save.bricks, &self.friends).is_none() {
            let memory = [Memory::LongNights, Memory::WarmMittens, Memory::EarlyRisers].into_iter().find(|m| bricks::memories(&self.save.bricks).any(|o| o == *m));
            if let Some(gain) = memory.and_then(|m| bricks::thaw(&mut self.save, m, self.day)) {
                self.thaw.get_or_insert(self.day);
                self.gain(gain);
            }
        }
    }

    fn market(&mut self) {
        let (today, week) = date(self.day);
        for item in Item::ALL.iter().copied() {
            if market::buy(&mut self.save, item, week, &today) {
                self.spent += Shells::from(market::price(item));
            }
        }
        for thing in Decor::ALL.iter().copied() {
            if village::buy(&mut self.save, thing, week) {
                self.spent += Shells::from(village::price(thing));
            }
        }
    }

    /// Finishes as soon as one costs no more than a tenth of the purse, the
    /// cheapest first.
    fn finishes(&mut self) {
        loop {
            let most = self.save.shells.part(1, 10);
            let cheapest = Thing::all()
                .filter_map(|t| finishes::next(&self.save, t).map(|(n, price)| (price, n, t)))
                .min_by_key(|(price, ..)| *price)
                .filter(|(price, ..)| *price <= most);
            let Some((price, n, thing)) = cheapest else { break };
            assert!(finishes::buy_finish(&mut self.save, thing));
            self.spent += price;
            let tier = &mut self.tiers[usize::from(n - 1)];
            *tier = Some((tier.map_or(self.day, |t| t.0), self.day, tier.map_or(1, |t| t.2 + 1)));
        }
    }

    fn tools(&mut self) {
        // Taps are a small part of it: bought when they hardly matter.
        let most = if self.kind == Kind::Buyer { self.save.shells } else { self.save.shells.part(1, 20) };
        for tool in Tool::ALL {
            while let Some(price) = bricks::tool_price(&self.save.bricks, tool).map(Shells::from).filter(|p| *p <= most) {
                if !bricks::buy_tool(&mut self.save, tool) {
                    break;
                }
                self.spent += price;
            }
        }
    }

    /// Crew and ledger pages, the best payback first, while one pays back.
    fn invest(&mut self) {
        let mut tried = self.save.clone();
        loop {
            let now = float(bricks::base_rate(&self.save));
            tried.clone_from(&self.save);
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
                    let gain = float(bricks::base_rate(&tried)) - now;
                    tried.bricks.crew[crew as usize] = had;
                    let back = float(price) / gain;
                    if gain > 0.0 && best.is_none_or(|b| back < b.0) {
                        best = Some((back, Some((crew, k))));
                    }
                }
            }
            if bricks::page_ready(&self.save) == Ready::Yes {
                tried.bricks.pages += 1;
                let gain = float(bricks::base_rate(&tried)) - now;
                let back = float(bricks::page_price(&self.save.bricks)) / gain;
                if gain > 0.0 && best.is_none_or(|b| back < b.0) {
                    best = Some((back, None));
                }
            }
            match best.filter(|b| b.0 < PAYS_BACK) {
                Some((_, Some((crew, k)))) => {
                    let price = bricks::crew_price_for(&self.save.bricks, crew, k);
                    assert!(bricks::hire(&mut self.save, crew, k, self.now));
                    self.spent += price;
                }
                Some((_, None)) => {
                    let price = bricks::page_price(&self.save.bricks);
                    assert!(bricks::sign_page(&mut self.save));
                    self.spent += price;
                }
                None => break,
            }
        }
    }

    /// Levels with this part of the purse; a prestige whenever there is one.
    fn levels(&mut self, part: u64) {
        let mut budget = self.save.shells.part(1, part);
        loop {
            if levels::prestige(&mut self.save) {
                self.prestiges.push(self.day);
                continue;
            }
            let mut within = self.save.clone();
            within.shells = budget;
            let k = levels::most(&within);
            let Some(price) = levels::price_for(&self.save, k).filter(|_| k > 0) else { break };
            assert!(levels::buy(&mut self.save, k));
            self.spent += price;
            budget = budget.saturating_sub(price);
        }
    }

    fn shop(&mut self) {
        self.look();
        self.village();
        if self.kind == Kind::Buyer {
            self.market();
            self.finishes();
        }
        self.tools();
        self.invest();
        match self.kind {
            Kind::Hoarder => {}
            Kind::Burner => self.levels(2),
            Kind::Buyer => self.levels(10),
        }
    }

    /// Things with an end still to be had: the Snow Market, the village
    /// decorations, ledger pages and levels up to the tenth prestige.
    fn left(&self) -> u64 {
        let s = &self.save;
        let items = Item::ALL.iter().filter(|i| !s.owned.contains(i)).count();
        let decor = Decor::ALL.iter().filter(|d| !s.village.owned.contains(d)).count();
        let pages = bricks::PAGES - s.bricks.pages;
        let levels = if s.rank.is_master() { 0 } else { u64::from(levels::PRESTIGES - s.rank.prestige()) * u64::from(levels::TOP - 1) + 1 - u64::from(s.rank.level()) };
        let finishes = Thing::all().map(|t| u64::from(MOST - finishes::best(&s.finishes, t))).sum::<u64>();
        (items + decor) as u64 + u64::from(pages) + levels + finishes
    }

    fn day(&mut self) {
        self.day += 1;
        let midnight = START + u64::from(self.day - 1) * DAY;
        for (i, &(hour, minutes, every)) in self.rhythm.sessions().iter().enumerate() {
            self.now = midnight + hour * 3600;
            self.earned += economy::opened(&mut self.save, self.day);
            let hut = self.save.bricks.has(Landmark::Hut);
            economy::hut_sardine(&mut self.save, hut);
            if let Some(away) = bricks::back(&mut self.save, self.now) {
                self.gain(away.gain);
            }
            if i == 0 {
                self.dailies();
            }
            let stage = Stage::of(self.day, 0) as u32;
            for _ in 0..self.rhythm.taps() {
                let gain = bricks::tap(&mut self.save, stage);
                self.gain(gain);
            }
            self.shop();
            for _ in 0..minutes / every {
                let gain = bricks::work(&mut self.save, every * 60_000, 0, 0);
                self.gain(gain);
                self.now += every * 60;
                bricks::seen(&mut self.save.bricks, self.now);
                self.shop();
            }
        }
        let left = self.left();
        if left == 0 {
            self.nothing_left.get_or_insert(self.day);
        }
        let s = &self.save;
        self.lines.push(Line {
            day: self.day,
            purse: s.shells,
            income: bricks::minutes_of_work(s, 24 * 60),
            pages: s.bricks.pages,
            stars: s.bricks.stars,
            level: s.rank.level(),
            prestige: s.rank.prestige(),
            master: s.rank.master,
            left,
        });
    }

    fn run(kind: Kind, rhythm: Rhythm, days: u32) -> Player {
        let mut p = Player::new(kind, rhythm);
        for _ in 0..days {
            p.day();
        }
        p
    }

    fn csv(&self) -> String {
        let mut out = "day,purse,income_a_day,pages,stars,level,prestige,master,things_left\n".to_owned();
        for l in &self.lines {
            let _ = writeln!(out, "{},{},{},{},{},{},{},{},{}", l.day, l.purse, l.income, l.pages, l.stars, l.level, l.prestige, l.master, l.left);
        }
        out
    }

    fn report(&self) -> String {
        let day = |d: Option<u32>| d.map_or_else(|| "-".to_owned(), |d| d.to_string());
        let names: Vec<String> = self.names.iter().enumerate().map(|(i, d)| format!("{}:{d}", Shells::pow10(3 * (i as u32 + 1)).short().trim_start_matches('1').replace(",000", "K"))).collect();
        let prestiges: Vec<String> = self.prestiges.iter().map(u32::to_string).collect();
        let last = self.lines.last();
        let end = last.map_or_else(String::new, |l| {
            format!("purse {}, a day {}, pages {}, stars {}, Winter {}, level {}, prestige {}, master {}, left {}", l.purse.short(), l.income.short(), l.pages, l.stars, self.save.bricks.night(), l.level, l.prestige, l.master, l.left)
        });
        format!(
            "{:?} {:?}: first Thaw {}, purse full {}, nothing left {}\n  names     {}\n  prestige  {}\n  day {}    {end}\n",
            self.kind,
            self.rhythm,
            day(self.thaw),
            day(self.full),
            day(self.nothing_left),
            names.join(" "),
            if prestiges.is_empty() { "-".to_owned() } else { prestiges.join(" ") },
            last.map_or(0, |l| l.day),
        )
    }
}

const KINDS: [Kind; 3] = [Kind::Hoarder, Kind::Burner, Kind::Buyer];
const RHYTHMS: [Rhythm; 3] = [Rhythm::Hard, Rhythm::Active, Rhythm::Opener];

#[test]
fn the_dates_go_on() {
    assert_eq!([1, 31, 32, 60, 366].map(|d| date(d).0), ["2027-01-01", "2027-01-31", "2027-02-01", "2027-03-01", "2028-01-01"]);
}

#[test]
fn a_month_of_each_kind_adds_up_every_day() {
    for kind in KINDS {
        let mut p = Player::new(kind, Rhythm::Active);
        for day in 1..=30 {
            p.day();
            assert_eq!(p.earned.checked_sub(p.spent), Some(p.save.shells), "{kind:?} day {day}");
        }
        assert!(p.earned > Shells::from(1_000_000u32) && p.spent > Shells::from(1_000_000u32), "{kind:?}");
        assert_eq!(p.save.rank != Default::default(), kind != Kind::Hoarder, "{kind:?}");
    }
}

#[test]
#[ignore = "the year's pacing: run by hand"]
fn a_year_of_the_economy() {
    let players: Vec<Player> = std::thread::scope(|scope| {
        let running: Vec<_> = KINDS.into_iter().flat_map(|k| RHYTHMS.into_iter().map(move |r| (k, r))).map(|(k, r)| scope.spawn(move || Player::run(k, r, 400))).collect();
        running.into_iter().map(|t| t.join().expect("a player")).collect()
    });
    let out = std::env::var_os("BANADA_SIM_OUT").map(std::path::PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).expect("the folder for the CSVs");
    }
    println!("Days of each new number name on the counter, of each prestige, of the first Thaw.");
    for p in &players {
        print!("{}", p.report());
        if p.kind == Kind::Buyer {
            for (i, tier) in p.tiers.iter().enumerate() {
                let name = banada_ui::finish::name(i as u8 + 1);
                match tier {
                    Some((first, last, n)) => println!("  {name:<9} first day {first}, last day {last}, {n} of {}", Thing::all().count()),
                    None => println!("  {name:<9} none"),
                }
            }
        }
        if let Some(dir) = &out {
            let name = format!("{:?}-{:?}.csv", p.kind, p.rhythm).to_lowercase();
            std::fs::write(dir.join(name), p.csv()).expect("a CSV");
        }
    }
}

mod report;
mod tables;
mod rules;
mod group;

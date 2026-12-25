//! Igloo 21 with one, two and three hands, each with its own top bet: what a
//! year of it does to careful, normal and reckless players, whether it can be
//! turned into a money machine, and whether the purse always adds up. Takes
//! minutes, so it is no part of `cargo economy`:
//! `cargo test -p client --bin banada -- three_full_hands --ignored --nocapture`

use banada_core::{blackjack::Card, shells::Shells};

use super::{
    cards::{at, shared},
    measures::{finding, table},
    players::{play_out, round, Player, Scenario, Taste, REGULAR},
    report::{Finding, Section, Table, Weight},
    Rng, YEAR,
};
use crate::games::{
    blackjack::{self as rules, MAX_BET, MIN_BET, SIDE_MAX},
    bricks, economy,
    save::IglooSave,
};

/// Years played for each kind of gambler.
const YEARS: u32 = 8;
/// Rounds for the averages, and rounds in an hour of three hands.
const ROUNDS: u32 = 600_000;
const AN_HOUR: f64 = 60.0;
/// Rounds of random play for the purse check.
const RANDOM: u32 = 200_000;

// --------------------------------------------------------------- Gambler ---

/// How somebody bets.
pub(super) struct Style {
    pub name: &'static str,
    /// A hand's bet in percent of the purse; `None`: the most the table and the purse allow.
    pub percent: Option<u64>,
    /// Chips on each of a hand's three side bets.
    pub side: u32,
    /// Rounds a day.
    pub rounds: u32,
}

const CAREFUL: Style = Style { name: "Careful", percent: Some(1), side: 0, rounds: 20 };
const NORMAL: Style = Style { name: "Normal", percent: Some(5), side: MIN_BET, rounds: 30 };
const RECKLESS: Style = Style { name: "Reckless", percent: None, side: SIDE_MAX, rounds: 60 };

pub(super) struct Gambler {
    pub style: &'static Style,
    hands: u32,
    /// Broke: the day, the round of that day, and the minutes of village work
    /// until the smallest bet fits again (`None`: no crew to earn it).
    pub broke: Vec<(u32, u32, Option<f64>)>,
    pub helped: u32,
    /// Today: rounds, chips up or down. A chip is a 200th of an hour's work.
    today: (u32, i64),
    worst_round: i64,
    worst_day: i64,
}

impl Gambler {
    fn new(style: &'static Style, hands: u32) -> Gambler {
        Gambler { style, hands, broke: Vec::new(), helped: 0, today: (0, 0), worst_round: 0, worst_day: 0 }
    }

    pub(super) fn new_day(&mut self) {
        self.today = (0, 0);
    }

    /// What goes on each hand now. `None`: not even the smallest bet.
    pub(super) fn bets(&self, save: &IglooSave) -> Option<Vec<(u32, [u32; 3])>> {
        let unit = economy::bet_unit(save);
        let purse = rules::chips_in(save.shells, unit);
        if purse < MIN_BET {
            return None;
        }
        // Fewer hands when they don't all fit; side bets only on top of a full hand.
        let hands = self.hands.min(purse / MIN_BET);
        let main = match self.style.percent {
            Some(percent) => rules::chips_in(save.shells.part(percent, 100), unit).clamp(MIN_BET, MAX_BET),
            None => MAX_BET,
        }
        .min(purse / hands);
        let left = purse - main * hands;
        let side = if left >= hands * 3 * self.style.side { self.style.side } else { 0 };
        Some(vec![(main, [side; 3]); hands as usize])
    }

    pub(super) fn went_broke(&mut self, day: u32, save: &IglooSave) {
        let short = rules::in_shells(MIN_BET.into(), economy::bet_unit(save)).saturating_sub(save.shells);
        let minute = bricks::minutes_of_work(save, 1);
        let wait = (!minute.is_zero()).then(|| super::ratio(short, minute));
        self.broke.push((day, self.today.0, wait));
    }

    pub(super) fn played(&mut self, gain: i64) {
        self.today = (self.today.0 + 1, self.today.1 + gain);
        self.worst_round = self.worst_round.min(gain);
    }

    pub(super) fn end_day(&mut self) {
        self.worst_day = self.worst_day.min(self.today.1);
    }
}

/// A style, and how many hands it plays.
type Bets = (&'static Style, u32);

/// Chips as hours of village work.
fn hours(chips: f64) -> f64 {
    chips / f64::from(MAX_BET)
}

fn year(gambler: Option<Bets>, village: bool, seed: u64) -> Player {
    static CARDS_ONLY: super::players::Habit = super::players::Habit { id: "cards-only", name: "No village", taste: Taste::Cards, taps: 0, does: super::players::NOTHING, doing: &[], ..REGULAR };
    static WITH_VILLAGE: super::players::Habit = REGULAR;
    let habit = if village { &WITH_VILLAGE } else { &CARDS_ONLY };
    let mut p = Player::new(habit, habit.taste, Scenario::AS_IS);
    p.reseed(seed);
    p.gambler = Some(match gambler {
        Some((style, hands)) => Gambler::new(style, hands),
        None => Gambler::new(&Style { name: "", percent: None, side: 0, rounds: 0 }, 1),
    });
    for _ in 0..YEAR {
        p.next_day();
    }
    p
}

/// The middle of some counts.
fn middle(mut all: Vec<f64>) -> f64 {
    all.sort_by(f64::total_cmp);
    at(&all, 0.5)
}

fn years(findings: &mut Vec<Finding>) -> Vec<Table> {
    let mut kinds: Vec<(String, Option<Bets>, bool)> = vec![("No Igloo 21".into(), None, true)];
    for style in [&CAREFUL, &NORMAL, &RECKLESS] {
        kinds.extend((1..=3).map(|n| (format!("{}, {}", style.name, hands(n)), Some((style, n)), true)));
    }
    kinds.push(("Reckless, 3 hands, never builds a village".into(), Some((&RECKLESS, 3)), false));
    let jobs: Vec<(usize, u64)> = (0..kinds.len()).flat_map(|k| (0..u64::from(YEARS)).map(move |y| (k, y))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut played: Vec<(usize, Player)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    while let Some(&(k, y)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        done.push((k, year(kinds[k].1, kinds[k].2, 900 + y)));
                    }
                    done
                })
            })
            .collect();
        threads.into_iter().flat_map(|t| t.join().expect("a year")).collect()
    });
    played.sort_by_key(|p| p.0);

    let (mut broke, mut ends) = (Vec::new(), Vec::new());
    for (k, (name, gambler, _)) in kinds.iter().enumerate() {
        let of: Vec<&Player> = played.iter().filter(|p| p.0 == k).map(|p| &p.1).collect();
        if let Some(wrong) = of.iter().find_map(|p| p.wrong.as_ref()) {
            findings.push(finding(Weight::Broken, format!("{name}: {wrong}.")));
        }
        let line = |p: &Player| p.at(YEAR).cloned().unwrap_or_default();
        let on = |day: u32, of_day: fn(&super::players::Day) -> u32| middle(of.iter().filter_map(|p| p.at(day)).map(|d| f64::from(of_day(d))).collect());
        ends.push(vec![
            name.clone(),
            format!("{:.0}", on(30, |d| d.levels)),
            format!("{:.0}", on(100, |d| d.levels)),
            format!("{:.0}", on(YEAR, |d| d.levels)),
            format!("{:.0}", on(YEAR, |d| d.prestige)),
            format!("{:.0}", on(YEAR, |d| d.pages)),
            format!("{:.0} to {:.0}", of.iter().map(|p| line(p).pages).min().unwrap_or(0), of.iter().map(|p| line(p).pages).max().unwrap_or(0)),
        ]);
        if gambler.is_none() {
            continue;
        }
        let g: Vec<&Gambler> = of.iter().filter_map(|p| p.gambler.as_ref()).collect();
        let days = |from: u32, to: u32| g.iter().flat_map(|g| &g.broke).filter(|b| (from..=to).contains(&b.0)).count() as f64 * 100.0 / f64::from(YEARS * (to - from + 1));
        let waits: Vec<f64> = g.iter().flat_map(|g| &g.broke).filter_map(|b| b.2).collect();
        let stuck = g.iter().flat_map(|g| &g.broke).filter(|b| b.2.is_none()).count();
        let rounds: Vec<f64> = g.iter().flat_map(|g| &g.broke).map(|b| f64::from(b.1)).collect();
        let none = || "never".to_owned();
        broke.push(vec![
            name.clone(),
            format!("{:.0}%", days(1, 30)),
            format!("{:.0}%", days(31, YEAR)),
            g.iter().flat_map(|g| g.broke.first()).map(|b| b.0).min().map_or_else(none, |d| format!("day {d}")),
            if rounds.is_empty() { none() } else { format!("{:.0}", middle(rounds)) },
            if waits.is_empty() { "-".into() } else { format!("{:.1} min", waits.iter().copied().fold(0.0, f64::max)) },
            stuck.to_string(),
            format!("{:.1} h", hours(-g.iter().map(|g| g.worst_round).min().unwrap_or(0) as f64)),
            format!("{:.0} h", hours(-g.iter().map(|g| g.worst_day).min().unwrap_or(0) as f64)),
            format!("{:+.1} h", hours(middle(of.iter().map(|p| p.cards_net as f64 / f64::from(YEAR)).collect()))),
            format!("{:.0}", middle(g.iter().map(|g| f64::from(g.helped)).collect())),
        ]);
    }
    vec![
        table(
            format!("Going broke, {YEARS} years of each (hours are of their own village's work)"),
            &["Player", "Days broke, first month", "Days broke, later", "First time", "Rounds until broke (middle)", "Longest wait for a bet", "Broke with no crew", "Worst round", "Worst day", "Cards a day (middle)", "Helped by Mr. Walrus"],
            broke,
        ),
        table("What the year comes to (middle player)", &["Player", "Levels, day 30", "Levels, day 100", "Levels, day 365", "Prestige", "Ledger pages", "Pages, worst to best"], ends),
    ]
}

fn hands(n: u32) -> String {
    if n == 1 { "1 hand".into() } else { format!("{n} hands") }
}

// ---------------------------------------------------------- Money machine ---

/// The high-low count: what a seen card says about the rest of the shoe.
fn count(card: Card) -> i64 {
    match card.value() {
        2..=6 => 1,
        7..=9 => 0,
        _ => -1,
    }
}

/// Somebody who counts every card on the table and bets the smallest single
/// hand until the shoe is good, then `top` on `hands`. Chips a round.
fn counting(hands: usize, top: u32) -> f64 {
    let chunk = 5_000;
    let sums = shared(ROUNDS / chunk, 61, |rng| {
        let mut save = IglooSave { shells: Shells::pow10(12), ..IglooSave::default() };
        let (mut seen, mut running, mut sum) = (0i64, 0i64, 0i64);
        for _ in 0..chunk {
            let left = (416 - seen).max(52) as f64 / 52.0;
            let good = running as f64 / left;
            let places = if good >= 1.0 { vec![(top, [0; 3]); hands] } else { vec![(MIN_BET, [0; 3])] };
            let spots: Vec<u8> = (0..places.len() as u8).collect();
            let mut fresh = false;
            let dealt = rules::deal_at_home_places(&mut save, &places, &spots, rules::SideKind::Bounty, || {
                fresh = true;
                rng.next()
            });
            if dealt.is_err() {
                break;
            }
            if fresh {
                (seen, running) = (0, 0);
            }
            while save.table.asking() {
                if good >= 3.0 && rules::can_insure(&save) { rules::insure(&mut save) } else { rules::decline(&mut save) }
            }
            sum += play_out(&mut save).map_or(0, |g| g.shells);
            let dealer = save.table.round.iter().flat_map(|r| &r.dealer);
            for card in dealer.chain(save.table.rounds().flat_map(|r| &r.hands).flat_map(|h| &h.cards)) {
                seen += 1;
                running += count(*card);
            }
        }
        sum
    });
    sums.iter().sum::<i64>() as f64 / f64::from(ROUNDS)
}

/// Chips a round by the book at the top bet.
fn by_the_book(hands: usize, side: u32) -> f64 {
    let chunk = 5_000;
    let sums = shared(ROUNDS / chunk, 62, |rng| {
        let mut save = IglooSave { shells: Shells::pow10(12), ..IglooSave::default() };
        (0..chunk).filter_map(|_| round(&mut save, &vec![(MAX_BET, [side; 3]); hands], rng)).map(|g| g.shells).sum::<i64>()
    });
    sums.iter().sum::<i64>() as f64 / f64::from(ROUNDS)
}

fn machine(findings: &mut Vec<Finding>) -> Table {
    let mut rows = Vec::new();
    for (n, side) in [(1, 0), (2, 0), (3, 0), (1, SIDE_MAX), (3, SIDE_MAX)] {
        let mean = by_the_book(n, side);
        let name = format!("By the book, {}, all full{}", hands(n as u32), if side > 0 { ", full side bets" } else { "" });
        if mean > 0.0 {
            findings.push(finding(Weight::Look, format!("{name}: it wins on average.")));
        }
        rows.push(vec![name, format!("{mean:+.2}"), format!("{:+.2} h", hours(mean) * AN_HOUR)]);
    }
    for (name, n, top) in [("Counts cards, 1 full hand (before)", 1, MAX_BET), ("Counts cards, 3 hands sharing 200 (before)", 3, 65), ("Counts cards, 3 full hands", 3, MAX_BET)] {
        let mean = counting(n, top);
        rows.push(vec![name.to_owned(), format!("{mean:+.2}"), format!("{:+.2} h", hours(mean) * AN_HOUR)]);
        if n == 3 && top == MAX_BET {
            let weight = if mean > 0.0 { Weight::Look } else { Weight::Fine };
            findings.push(finding(weight, format!("Somebody who counts every card without a slip and plays three full hands only when the shoe is good makes {:+.1} hours of village work in an hour of play.", hours(mean) * AN_HOUR)));
        }
    }
    table(format!("Can it be farmed? Averages over {ROUNDS} rounds, {AN_HOUR:.0} rounds an hour"), &["Player", "Chips a round", "Village hours won in an hour of play"], rows)
}

// ------------------------------------------------------------- The purse ---

/// Random bets, side bets and moves, from random purses.
fn purse_holds() -> Result<(i64, i64), String> {
    let all = shared(RANDOM / 1_000, 63, |rng| {
        let (mut low, mut high) = (0, 0);
        for _ in 0..1_000 {
            let mut save = IglooSave { shells: Shells::from(5 + rng.below(4_000) as u32), ..IglooSave::default() };
            let had = save.shells;
            let any = |rng: &mut Rng| [0, MIN_BET, SIDE_MAX][rng.below(3) as usize];
            let places: Vec<_> = (0..1 + rng.below(3)).map(|_| ([MIN_BET, 100, MAX_BET, MAX_BET][rng.below(4) as usize], [any(rng), any(rng), any(rng)])).collect();
            let spots: Vec<u8> = (0..places.len() as u8).collect();
            let wants: u32 = places.iter().map(|p| p.0 + p.1.iter().sum::<u32>()).sum();
            let dealt = rules::deal_at_home_places(&mut save, &places, &spots, rules::SideKind::Bounty, || rng.next()).is_ok();
            if dealt != (had >= wants) {
                return Err(format!("{places:?} from {had}: dealt is {dealt}"));
            }
            if !dealt {
                if save.shells != had {
                    return Err(format!("a refused {places:?} cost {had} to {}", save.shells));
                }
                continue;
            }
            while save.table.playing() {
                if !save.table.is_sound() {
                    return Err(format!("the table isn't sound: {:?}", save.table));
                }
                match rng.below(6) {
                    0 => rules::insure(&mut save),
                    1 => rules::decline(&mut save),
                    2 => rules::split(&mut save),
                    3 => rules::double(&mut save),
                    4 => rules::hit(&mut save),
                    _ => rules::stand(&mut save),
                }
            }
            let gain = save.table.gain().shells;
            let (up, by) = save.table.gain().at(save.table_unit);
            let should = if up { had + by } else { had.checked_sub(by).ok_or(format!("lost {gain} of {had}"))? };
            if should != save.shells {
                return Err(format!("{places:?} from {had}: the round says {gain}, the purse {}", save.shells));
            }
            (low, high) = (low.min(gain), high.max(gain));
        }
        Ok((low, high))
    });
    all.into_iter().try_fold((0, 0), |a, b| b.map(|b| (a.0.min(b.0), a.1.max(b.1))))
}

fn section() -> Section {
    let mut findings = Vec::new();
    findings.push(match purse_holds() {
        Ok((low, high)) => finding(Weight::Fine, format!("{RANDOM} random rounds of one to three hands with side bets, insurance, splits and doubles: never more on the table than the purse held, and every purse right to the shell. One round went as far as {low} and +{high} chips.")),
        Err(wrong) => finding(Weight::Broken, format!("Three hands and the purse: {wrong}.")),
    });
    let farmed = machine(&mut findings);
    let mut tables = years(&mut findings);
    tables.push(farmed);
    Section {
        id: "full-hands",
        title: "Igloo 21 with three full hands".into(),
        lead: format!("Each hand has its own top bet: an hour of village work, or a twentieth of the purse if that is more. Careful players bet 1% of the purse a hand, {} rounds a day; normal ones 5% and small side bets, {} rounds; reckless ones the most that fits with full side bets, {} rounds, before they buy anything.", CAREFUL.rounds, NORMAL.rounds, RECKLESS.rounds),
        findings,
        charts: Vec::new(),
        tables,
    }
}

#[test]
#[ignore = "years of cards: run by hand"]
fn three_full_hands() {
    let started = std::time::Instant::now();
    let s = section();
    for f in &s.findings {
        println!("[{:?}] {}", f.weight, f.words);
    }
    for t in &s.tables {
        println!("\n{}\n{}", t.title, t.head.join(" | "));
        for r in &t.rows {
            println!("{}", r.join(" | "));
        }
    }
    println!("{:.0} s", started.elapsed().as_secs_f64());
    assert!(s.findings.iter().all(|f| f.weight != Weight::Broken));
}

/// Nothing in the purse, no crew, and Mr. Walrus has helped already today:
/// tapping still brings the first crew.
#[test]
fn nobody_is_stuck_without_a_shell() {
    let mut s = IglooSave::default();
    (s.today.walrus, s.today.brick_first) = (true, true);
    let mut taps = 0;
    while !bricks::hire(&mut s, bricks::Crew::Snowman, 1, 0) {
        bricks::tap(&mut s, 0);
        taps += 1;
        assert!(taps < 200, "{} shells after {taps} taps", s.shells);
    }
    assert!(!bricks::minutes_of_work(&s, 60).is_zero());
}

/// Igloo 21 and the hands of the day are all they play, and what they make goes
/// into the village now and then: the pay for playing by the book
/// (`games/by_book.rs`) keeps them within a few levels of the daily regular,
/// however they bet. Without it they end the year at level 5.
#[test]
#[ignore = "years of cards: run by hand"]
fn only_blackjack_keeps_up() {
    static SMALLEST: Style = Style { name: "Smallest bets", percent: Some(0), side: 0, rounds: 60 };
    static TWENTY: Style = Style { name: "Twenty hands", percent: Some(0), side: 0, rounds: 20 };
    static HABIT: super::players::Habit = super::players::Habit { id: "only21", name: "Only blackjack", taste: Taste::Cards, taps: 0, does: super::players::Does { hands: true, ..super::players::NOTHING }, doing: &[], ..REGULAR };
    let kinds: [(&'static Style, u32); 4] = [(&TWENTY, 1), (&SMALLEST, 1), (&NORMAL, 1), (&RECKLESS, 1)];
    let one = |(style, hands): (&'static Style, u32), seed: u64| {
        let mut p = Player::new(&HABIT, HABIT.taste, Scenario::AS_IS);
        p.reseed(seed);
        p.gambler = Some(Gambler::new(style, hands));
        (0..YEAR).for_each(|_| p.next_day());
        p
    };
    let years: Vec<Vec<Player>> = std::thread::scope(|scope| {
        let running: Vec<_> = kinds.map(|kind| scope.spawn(move || (70..73).map(|seed| one(kind, seed)).collect())).into_iter().collect();
        running.into_iter().map(|t| t.join().expect("a thread")).collect()
    });
    let regular = Player::run(&REGULAR, REGULAR.taste, Scenario::AS_IS, YEAR);
    let levels = |p: &Player| [7, 30, 100, 365].map(|d| p.at(d).map_or(0, |d| d.levels));
    println!("{}: {:?}", regular.habit.name, levels(&regular));
    for ((style, hands), players) in kinds.iter().zip(&years) {
        for p in players {
            println!("{}, {hands}: {:?}", style.name, levels(p));
            assert!(p.wrong.is_none(), "{:?}", p.wrong);
            assert!(style.rounds < 60 || levels(p)[3] * 10 >= levels(&regular)[3] * 9);
        }
    }
}

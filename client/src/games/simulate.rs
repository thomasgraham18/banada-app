//! The economy and level suite: simulated friends playing for a year. They
//! call the functions the screens call with the app's own numbers, so no price
//! or formula is written twice; time is passed in and every roll of the dice
//! comes from `Rng`, so a run comes out the same each time.
//!
//! `cargo economy` runs it and writes the report (`BANADA_SIM_OUT`, or
//! `target/economy-report`). The tests that aren't ignored are quick ones.

mod cards;
mod cheats;
mod firstweek;
mod group;
mod headline;
mod latecomers;
mod measures;
mod players;
mod report;
mod rules;
mod stakes;
mod tables;

use std::path::PathBuf;

use banada_core::{pc::days_since_1970, shells::Shells};

use report::{Section, Weight};

// ---------------------------------------------------------------- Limits ---
// Past one of these is a "Look" in the report.

/// The first days a new friend has, and the longest a player may go in them,
/// and after them, without something big that is new (in days played).
const EARLY_DAYS: u32 = 30;
const DRY_EARLY: u32 = 3;
const DRY_LATER: u32 = 7;
/// A level may take this many times as long as the one before it.
const STEP_JUMP: f64 = 2.0;
/// A later ten minutes of a day may pay this many times the one before it.
const PAY_CLIMB: f64 = 1.2;
/// Days in the year, and how far the players are run for the long tail.
const YEAR: u32 = 365;
const LONG: u32 = 400;

// ------------------------------------------------------------------ Time ---

/// The first day, as a date (a Friday) and in seconds since 1970.
const FIRST_DATE: &str = "2027-01-01";
const DAY: u64 = 24 * 3600;

fn first_epoch_day() -> u64 {
    days_since_1970(FIRST_DATE).unwrap_or(0)
}

/// Seconds since 1970 at the start of calendar day `day` (the first is 1).
fn midnight(day: u32) -> u64 {
    (first_epoch_day() + u64::from(day - 1)) * DAY
}

/// Calendar day `day` as "YYYY-MM-DD".
fn date(day: u32) -> String {
    let want = first_epoch_day() + u64::from(day - 1);
    let (mut y, mut m) = (2027u32, 1u32);
    loop {
        let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        if days_since_1970(&format!("{ny}-{nm:02}-01")).is_some_and(|d| d > want) {
            break;
        }
        (y, m) = (ny, nm);
    }
    let first = days_since_1970(&format!("{y}-{m:02}-01")).unwrap_or(0);
    format!("{y}-{m:02}-{:02}", want - first + 1)
}

/// 0 is Monday.
fn weekday(day: u32) -> u32 {
    ((first_epoch_day() + u64::from(day - 1) + 3) % 7) as u32
}

// ------------------------------------------------------------------ Dice ---

/// splitmix64.
#[derive(Clone)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 up to, not with, `n`.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

// --------------------------------------------------------------- Numbers ---

/// An amount's power of ten, for charts. Nothing and one are both 0.
fn log10(n: Shells) -> f64 {
    let text = n.to_string();
    let head: f64 = text[..text.len().min(15)].parse().unwrap_or(0.0);
    if head <= 0.0 {
        0.0
    } else {
        head.log10() + (text.len().saturating_sub(15)) as f64
    }
}

/// How many times `of` goes into `n`. (`Shells::ratio` stops at 1: it is for
/// bars.)
fn ratio(n: Shells, of: Shells) -> f64 {
    if of.is_zero() {
        0.0
    } else {
        n.roughly() / of.roughly()
    }
}

/// `part` of `whole`, in percent.
fn percent(part: Shells, whole: Shells) -> f64 {
    ratio(part, whole) * 100.0
}

// ----------------------------------------------------------------- Tests ---

#[test]
fn the_dates_go_on() {
    assert_eq!(
        [1, 31, 32, 60, 366].map(date),
        [
            "2027-01-01",
            "2027-01-31",
            "2027-02-01",
            "2027-03-01",
            "2028-01-01"
        ]
    );
    assert_eq!([1, 2, 3, 4].map(weekday), [4, 5, 6, 0], "from a Friday");
}

#[test]
fn a_month_of_each_profile_adds_up_every_day() {
    use players::{Player, Scenario, PROFILES};
    std::thread::scope(|scope| {
        for habit in &PROFILES {
            scope.spawn(move || {
                // A month of days played: some profiles start late or play rarely.
                let p = Player::run(habit, habit.taste, Scenario::AS_IS, habit.start + 29);
                assert_eq!(p.wrong, None, "{}", habit.name);
                assert!(p.earned > Shells::ZERO, "{}", habit.name);
            });
        }
    });
}

/// Every part of the report, anything broken first, then the new friend's
/// week; and the run's key numbers.
fn everything() -> (Vec<Section>, Vec<headline::Number>) {
    // Side by side: each part's own dice keep it the same from run to run.
    let (first, players, rules, group, ideas) = std::thread::scope(|scope| {
        let first = scope.spawn(firstweek::section);
        let rules = scope.spawn(rules::sections);
        let group = scope.spawn(group::sections);
        let ideas = scope.spawn(|| {
            stakes::sections()
                .into_iter()
                .chain(latecomers::sections())
                .collect::<Vec<_>>()
        });
        let players = players::sections();
        (
            first.join().expect("the first week"),
            players,
            rules.join().expect("the rules"),
            group.join().expect("the group"),
            ideas.join().expect("the ideas"),
        )
    });
    let ((first_week, mut numbers), (players, of_players)) = (first, players);
    let mut all = vec![first_week];
    all.extend(players);
    all.extend(rules);
    numbers.extend(of_players);
    numbers.extend(headline::of_sections(&group));
    all.extend(group);
    all.extend(ideas);
    all.sort_by_key(|s| {
        s.findings
            .iter()
            .map(|f| f.weight)
            .min()
            .unwrap_or(Weight::Fine)
            != Weight::Broken
    });
    (all, numbers)
}

#[test]
#[ignore = "a year of play: cargo economy"]
fn the_economy_suite() {
    let started = std::time::Instant::now();
    // Read before the run writes, in case both are one folder.
    let before = std::env::var_os("BANADA_SIM_BEFORE")
        .map(|d| headline::read(&PathBuf::from(d)).expect("BANADA_SIM_BEFORE: its headline.csv"));
    let (mut sections, numbers) = everything();
    if let Some(before) = before {
        sections.insert(0, headline::compare(&before, &numbers));
    }
    // Cargo runs a test in its package's folder.
    let dir = std::env::var_os("BANADA_SIM_OUT").map_or_else(
        || {
            let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target"),
                PathBuf::from,
            );
            target.join("economy-report")
        },
        PathBuf::from,
    );
    report::write(&dir, &sections).expect("the report");
    headline::write(&dir, &numbers).expect("the key numbers");
    print!("{}", report::summary(&sections));
    println!(
        "Took {:.0} s. The report: {}",
        started.elapsed().as_secs_f64(),
        dir.join("report.html").display()
    );
    let broken = sections
        .iter()
        .flat_map(|s| &s.findings)
        .filter(|f| f.weight == Weight::Broken)
        .count();
    assert_eq!(
        broken, 0,
        "something that must always hold didn't: see the report"
    );
}

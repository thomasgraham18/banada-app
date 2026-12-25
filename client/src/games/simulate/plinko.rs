//! Plinko as a money sink, with the real drops and real purses: an evening by
//! hand, and Auto left running all night while the village goes on earning.

use banada_core::shells::Shells;

use super::{
    cards::{at, shared},
    measures::{finding, table},
    players::{Year, PAY_DAYS},
    ratio,
    report::{Section, Weight},
    Rng,
};
use crate::games::{bricks, economy, plinko::{self, PlinkoSave, CHIPS, FULL}, save::IglooSave};

/// Drops an hour with Auto, and holding a long line as fast as it falls.
const AUTO: u32 = 22_500;
const LINE: u32 = 250_000;
const NIGHT_HOURS: u32 = 10;
/// Friends who each do it, for the middle one and the lucky and unlucky.
const FRIENDS: u32 = 48;

/// What is left after `drops` of chip `which`, the village paying in as it
/// goes at `drops_an_hour`. Auto waits at `floor`.
fn run(start: &IglooSave, which: usize, drops: u32, drops_an_hour: u32, floor: Shells, seed: u64) -> (Shells, u32) {
    let mut save = IglooSave { shells: start.shells, last_chip: start.last_chip, bricks: start.bricks.clone(), rank: start.rank, plinko: PlinkoSave::seeded(seed.max(1)), ..IglooSave::default() };
    let income = bricks::minutes_of_work(&save, 60);
    let mut dropped = 0;
    for n in 0..drops {
        if n % FULL == 0 {
            save.shells += income.part(FULL.into(), drops_an_hour.into());
        }
        if plinko::over_floor(&save, which, floor, Shells::ZERO) && plinko::drop(&mut save, which, Shells::ZERO).is_some() {
            dropped += 1;
        }
    }
    (save.shells, dropped)
}

/// The middle friend's purse against what it was with no Plinko, the unlucky
/// and the lucky one in 20, in percent, and the share of drops that fell.
fn friends(start: &IglooSave, which: usize, hours: f64, pace: u32, floor: Shells) -> [f64; 4] {
    let drops = (f64::from(pace) * hours) as u32;
    let earned = bricks::minutes_of_work(start, 60).part((hours * 60.0) as u64, 60);
    let mut ends = shared(FRIENDS, 90 + which as u64, |rng: &mut Rng| run(start, which, drops, pace, floor, rng.next()));
    ends.sort_unstable();
    let without = start.shells + earned;
    let part = |p: f64| ratio(at(&ends, p).0, without) * 100.0;
    let fell = ends.iter().map(|e| f64::from(e.1)).sum::<f64>() / f64::from(FRIENDS) / f64::from(drops.max(1));
    [part(0.5), part(0.05), part(0.95), fell * 100.0]
}

fn row(name: String, r: [f64; 4]) -> Vec<String> {
    vec![name, format!("{:.0}%", r[0]), format!("{:.0}%", r[1]), format!("{:.0}%", r[2]), format!("{:.0}%", r[3])]
}

pub(super) fn section(year: &Year) -> Section {
    let regular = year.player("regular");
    let mut tables = Vec::new();
    let mut findings = Vec::new();
    for day in PAY_DAYS {
        let Some((_, save)) = regular.snapshots.iter().find(|s| s.0 == *day) else { continue };
        let hour = bricks::minutes_of_work(save, 60);
        let mut rows = Vec::new();
        for (which, name) in [(0, "smallest chip"), (4, "largest chip")] {
            let half = save.shells.part(1, 2);
            rows.push(row(format!("Five minutes of Auto, {name}, no floor"), friends(save, which, 1.0 / 12.0, AUTO, Shells::ZERO)));
            rows.push(row(format!("An hour of Auto, {name}, no floor"), friends(save, which, 1.0, AUTO, Shells::ZERO)));
            rows.push(row(format!("A line of 10,000, {name}, no floor"), friends(save, which, 10_000.0 / f64::from(LINE), LINE, Shells::ZERO)));
            let night = friends(save, which, NIGHT_HOURS.into(), AUTO, half);
            findings.push(finding(Weight::Fine, format!("Day {day}: a night of Auto with the {name} and a floor of half the purse leaves the middle friend {:.0}% of what they would have had, the lucky one in 20 {:.0}%.", night[0], night[2])));
            rows.push(row(format!("A night of Auto ({NIGHT_HOURS} h), {name}, floor at half"), night));
        }
        let unit = economy::bet_unit(save);
        let title = format!("Day {day}: a purse of {}, a village earning {} an hour, chips of {} to {}", save.shells.short(), hour.short(), unit.times(CHIPS[0].into()).short(), unit.times(CHIPS[4].into()).short());
        tables.push(table(title, &["What", "Middle friend", "Unlucky (1 in 20)", "Lucky (1 in 20)", "Drops that fell"], rows));
    }
    Section {
        id: "plinko",
        title: "Plinko as a money sink".into(),
        lead: format!("What Plinko does to a real purse, with Igloo 21's chips. {FRIENDS} friends each; every percentage is the purse afterwards against the same time without Plinko, the village's work included."),
        findings,
        charts: Vec::new(),
        tables,
    }
}

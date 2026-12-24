//! Igloo 21 as a money machine, with the real engine and basic strategy.

use banada_core::shells::Shells;

use super::{
    measures::{chart, finding, table},
    players::{hand, Year, PAY_DAYS},
    report::{Section, Series, Shape, Weight},
    Rng,
};
use crate::games::{
    blackjack::{deal_at_home, decline, stand, SideKind, Stake, MAX_BET, MIN_BET},
    bricks, economy,
    save::IglooSave,
};

/// Hands an hour, for someone who only plays cards.
const HANDS_AN_HOUR: u32 = 150;
/// Hands for the average, the friends who try the big bets, and their purse.
const HANDS: u32 = 1_000_000;
const TRIES: u32 = 1_000;
const TRY_HANDS: u32 = 1_000;
const PURSE: u32 = 5_000;
/// Years of living on the Walrus's help, and hands a day.
const YEARS: u32 = 40;
const DAY_HANDS: u32 = 100;
/// The all-in player stops for the day here.
const ENOUGH: u32 = 2_000;

fn purse(shells: u32) -> IglooSave {
    IglooSave {
        shells: shells.into(),
        ..IglooSave::default()
    }
}

/// The work shared out over threads, each with its own dice.
fn shared<T: Send>(n: u32, seed: u64, one: impl Fn(&mut Rng) -> T + Sync) -> Vec<T> {
    let threads = 8;
    std::thread::scope(|scope| {
        let one = &one;
        let running: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    let mut rng = Rng(seed + u64::from(t) * 1_000_003);
                    (t..n)
                        .step_by(threads as usize)
                        .map(|_| one(&mut rng))
                        .collect::<Vec<T>>()
                })
            })
            .collect();
        running
            .into_iter()
            .flat_map(|t| t.join().expect("a thread"))
            .collect()
    })
}

/// Shells a hand brings on average, at this bet, over `HANDS`.
fn average(bet: u32) -> f64 {
    let chunk = 10_000;
    let sums = shared(HANDS / chunk, 21, |rng| {
        let mut save = purse(100_000_000);
        (0..chunk)
            .filter_map(|_| hand(&mut save, bet, rng))
            .sum::<i64>()
    });
    sums.iter().sum::<i64>() as f64 / f64::from(HANDS)
}

/// What each side bet brings back on average, in chips for every chip put on
/// it, over `HANDS` deals of the real table.
fn side_returns() -> [f64; 3] {
    let chunk = 10_000;
    let sums = shared(HANDS / chunk, 34, |rng| {
        let mut save = purse(100_000_000);
        let mut sum = [0i64; 3];
        for _ in 0..chunk {
            if deal_at_home(&mut save, Stake::Shells(MIN_BET), [MIN_BET; 3], || {
                rng.next()
            })
            .is_err()
            {
                break;
            }
            // Settled by the deal, so the hand itself is left at once.
            decline(&mut save);
            while save.table.playing() {
                stand(&mut save);
            }
            for (sum, side) in sum
                .iter_mut()
                .zip(save.table.round.iter().flat_map(|r| &r.sides))
            {
                *sum += side.gain();
            }
        }
        sum
    });
    std::array::from_fn(|i| {
        sums.iter().map(|s| s[i]).sum::<i64>() as f64 / f64::from(HANDS) / f64::from(MIN_BET)
    })
}

/// `TRY_HANDS` at the top bet from `PURSE`: what is left, and did it run out.
fn big_bets(rng: &mut Rng) -> (u32, bool) {
    let mut save = purse(PURSE);
    for _ in 0..TRY_HANDS {
        if save.shells < economy::WALRUS_BELOW {
            return (save.shells.up_to_u32(), true);
        }
        let bet = save.shells.up_to_u32().clamp(MIN_BET, MAX_BET);
        hand(&mut save, bet, rng);
    }
    (save.shells.up_to_u32(), false)
}

/// A year from an empty purse, living on the Walrus: what is in the purse at
/// the end, and how often he helped. `double`: start small and double after
/// each loss; else everything on every hand until `ENOUGH`.
fn living_on_help(double: bool, rng: &mut Rng) -> (f64, u32) {
    let mut save = purse(0);
    let (mut helped, mut next) = (0, MIN_BET);
    for day in 1..=super::YEAR {
        economy::opened(&mut save, day);
        // The day's opening shells aren't the trick's.
        let opening = save.shells;
        save.shells = opening.saturating_sub(Shells::from(economy::DAILY.max(if day == 1 {
            economy::WELCOME
        } else {
            0
        })));
        for _ in 0..DAY_HANDS {
            helped += u32::from(economy::walrus(&mut save));
            let have = save.shells.up_to_u32();
            if have < MIN_BET || (!double && have >= ENOUGH) {
                break;
            }
            let bet = if double {
                next.min(have).min(MAX_BET)
            } else {
                have.min(MAX_BET)
            };
            let Some(gain) = hand(&mut save, bet.max(MIN_BET), rng) else {
                break;
            };
            if double {
                next = match gain {
                    ..0 => (next * 2).min(MAX_BET),
                    0 => next,
                    _ => MIN_BET,
                };
            }
        }
    }
    (save.shells.to_string().parse().unwrap_or(0.0), helped)
}

/// The value this far up a sorted list, 0 to 1.
fn at<T: Copy>(sorted: &[T], part: f64) -> T {
    sorted[((sorted.len() - 1) as f64 * part) as usize]
}

pub(super) fn section(year: &Year) -> Section {
    let mean = average(MAX_BET);
    let edge = mean * 100.0 / f64::from(MAX_BET);
    let an_hour = mean * f64::from(HANDS_AN_HOUR);
    let mut findings = Vec::new();
    let words = format!("Playing by the book, a hand of Igloo 21 brings {edge:+.2}% of the bet on average. At {HANDS_AN_HOUR} hands an hour with the top bet that is {an_hour:+.0} shells an hour.");
    findings.push(finding(
        if edge > 0.0 {
            Weight::Look
        } else {
            Weight::Fine
        },
        words,
    ));

    for (kind, back) in SideKind::ALL.into_iter().zip(side_returns()) {
        let words = format!(
            "The {} side bet brings {:+.2}% of what is put on it on average.",
            kind.name(),
            back * 100.0
        );
        findings.push(finding(
            if back > 0.0 {
                Weight::Broken
            } else {
                Weight::Fine
            },
            words,
        ));
    }

    let mut tries = shared(TRIES, 5, big_bets);
    let ruined = tries.iter().filter(|t| t.1).count() as f64 * 100.0 / f64::from(TRIES);
    tries.sort_unstable();
    let ends: Vec<u32> = tries.iter().map(|t| t.0).collect();
    let big = vec![vec![
        at(&ends, 0.5).to_string(),
        at(&ends, 0.05).to_string(),
        at(&ends, 0.95).to_string(),
        format!("{ruined:.1}%"),
    ]];

    let mut help = Vec::new();
    for (name, double) in [
        ("Everything on every hand", false),
        ("Double after a loss", true),
    ] {
        let mut years = shared(YEARS, 77, |rng| living_on_help(double, rng));
        years.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ends: Vec<f64> = years.iter().map(|y| y.0).collect();
        let helps = years.iter().map(|y| u64::from(y.1)).sum::<u64>() as f64 / f64::from(YEARS);
        help.push(vec![
            name.to_owned(),
            format!("{:.0}", at(&ends, 0.5)),
            format!("{:.0}", at(&ends, 0.05)),
            format!("{:.0}", at(&ends, 0.95)),
            format!("{:.0}", ends.iter().sum::<f64>() / f64::from(YEARS)),
            format!("{helps:.0}"),
        ]);
        findings.push(finding(Weight::Fine, format!("{name}, living on the Walrus's help for a year from nothing: the middle player ends with {:.0} shells.", at(&ends, 0.5))));
    }

    let regular = year.player("regular");
    let village: Vec<(u32, Shells)> = PAY_DAYS
        .iter()
        .filter_map(|day| {
            regular
                .snapshots
                .iter()
                .find(|s| s.0 == *day)
                .map(|(d, save)| (*d, bricks::minutes_of_work(save, 60)))
        })
        .collect();
    let rows = village
        .iter()
        .map(|(day, hour)| vec![day.to_string(), hour.short(), format!("{an_hour:+.0}")])
        .collect();
    let series = vec![Series {
        name: "A daily regular's village".into(),
        points: village
            .iter()
            .map(|(d, h)| (f64::from(*d), super::log10(*h)))
            .collect(),
    }];
    Section {
        id: "igloo21",
        title: "Igloo 21 as a money machine".into(),
        lead: format!("Can cards be farmed? {HANDS} hands with the real table and basic strategy, {TRIES} friends betting the maximum from {PURSE} shells, and two schemes that lean on the Walrus's help."),
        findings,
        charts: vec![chart("What the village makes in an hour", "Card winnings never grow with it.", Shape::Bars, "Day", "Shells an hour", true, series)],
        tables: vec![
            table(format!("{TRY_HANDS} hands at the top bet from {PURSE} shells"), &["Middle purse after", "Unlucky (1 in 20)", "Lucky (1 in 20)", "Ran out"], big),
            table(format!("A year from an empty purse, up to {DAY_HANDS} hands a day"), &["Scheme", "Middle end purse", "Unlucky (1 in 20)", "Lucky (1 in 20)", "Average", "Times the Walrus helped"], help),
            table("Cards against the village, shells an hour", &["Day", "Village", "Cards at the top bet"], rows),
        ],
    }
}

//! What the year of play says, as report sections. Each asks one thing of the
//! players' days (`players::Day`); a new measure is one more function in
//! `sections`.

use banada_core::{shells::Shells, village::Decor};
use banada_ui::{finish::MOST, Item};

use super::{
    headline::Number,
    log10, percent,
    players::{flat_amounts, Player, Source, Year, PAY_DAYS, PROFILES},
    ratio,
    report::{Chart, Finding, Section, Series, Shape, Table, Weight},
    DRY_EARLY, DRY_LATER, EARLY_DAYS, PAY_CLIMB, STEP_JUMP, YEAR,
};
use crate::{
    games::{
        bricks, economy,
        finishes::{self, Thing},
        levels, market,
        save::IglooSave,
        village,
    },
    shell::buddy::unlocks::GAMES_DAY,
};

/// The players drawn together in one chart (at most eight).
const MAIN: [&str; 8] = [
    "regular",
    "few-minutes",
    "grinder",
    "weekly",
    "checker",
    "weekends",
    "cards",
    "bricks-only",
];
/// The two a new friend is followed day by day.
const NEW_FRIENDS: [&str; 2] = ["few-minutes", "regular"];

pub(super) fn finding(weight: Weight, words: impl Into<String>) -> Finding {
    Finding {
        weight,
        words: words.into(),
    }
}

pub(super) fn table(title: impl Into<String>, head: &[&str], rows: Vec<Vec<String>>) -> Table {
    Table {
        title: title.into(),
        head: head.iter().map(|h| (*h).to_owned()).collect(),
        rows,
    }
}

pub(super) fn chart(
    title: &str,
    note: &str,
    shape: Shape,
    x: &str,
    y: &str,
    log: bool,
    series: Vec<Series>,
) -> Chart {
    Chart {
        title: title.into(),
        note: note.into(),
        shape,
        x: x.into(),
        y: y.into(),
        log,
        series,
    }
}

pub(super) fn day_or(day: Option<u32>) -> String {
    day.map_or_else(|| "not yet".to_owned(), |d| d.to_string())
}

/// A year of one number, a point for each day.
fn by_day(p: &Player, name: &str, of: impl Fn(&super::players::Day) -> f64) -> Series {
    Series {
        name: name.into(),
        points: p
            .lines
            .iter()
            .take(YEAR as usize)
            .map(|d| (f64::from(d.day), of(d)))
            .collect(),
    }
}

fn main_series(year: &Year, of: impl Fn(&super::players::Day) -> f64 + Copy) -> Vec<Series> {
    MAIN.iter()
        .map(|id| year.player(id))
        .map(|p| by_day(p, p.habit.name, of))
        .collect()
}

fn who(year: &Year) -> Section {
    let mut findings = Vec::new();
    for p in &year.now {
        if let Some(wrong) = &p.wrong {
            findings.push(finding(
                Weight::Broken,
                format!("The books don't add up for \"{}\", {wrong}.", p.habit.name),
            ));
        }
    }
    findings.extend(year.tastes.iter().filter_map(|p| {
        p.wrong.as_ref().map(|w| {
            finding(
                Weight::Broken,
                format!(
                    "The books don't add up for \"{}\" spending as {:?}, {w}.",
                    p.habit.name, p.taste
                ),
            )
        })
    }));
    if findings.is_empty() {
        findings.push(finding(Weight::Fine, "Every player, every day: shells earned less shells spent is exactly what is in the purse."));
    }
    for p in &year.now {
        if let Some(day) = p.full {
            findings.push(finding(Weight::Look, format!("{}: the purse is completely full on day {day}. Nothing more can be earned until something is spent.", p.habit.name)));
        }
    }

    let end = |p: &Player| {
        let d = p.at(YEAR).cloned().unwrap_or_default();
        vec![
            p.habit.name.to_owned(),
            p.lines
                .iter()
                .take(YEAR as usize)
                .filter(|d| d.played)
                .count()
                .to_string(),
            d.purse.short(),
            d.earned.short(),
            d.spent.short(),
            d.levels.to_string(),
            d.prestige.to_string(),
            d.pages.to_string(),
            day_or(p.thaw),
        ]
    };
    let head = [
        "Player",
        "Days played",
        "Purse",
        "Earned",
        "Spent",
        "Levels",
        "Prestige",
        "Ledger pages",
        "First Thaw (day)",
    ];
    let mut tables = vec![table(
        "Where everyone is after a year",
        &head,
        year.now.iter().map(end).collect(),
    )];
    let names = year.now.iter().map(|p| {
        let mut row = vec![p.habit.name.to_owned()];
        row.extend((0..8).map(|i| day_or(p.names.get(i).copied())));
        row.push(p.names.len().to_string());
        row
    });
    let number_names: Vec<String> = (1..=8)
        .map(|i| {
            Shells::pow10(3 * i)
                .words()
                .trim_start_matches("1 ")
                .to_owned()
        })
        .collect();
    let mut head: Vec<&str> = vec!["Player"];
    head.extend(number_names.iter().map(String::as_str));
    head.push("Number names seen");
    tables.push(table(
        "The day each new number name first shows on the counter",
        &head,
        names.collect(),
    ));

    Section {
        id: "players",
        title: "The players and their year".into(),
        lead: format!("{} kinds of friend play a year as the app is: Brick by Brick from day 1, Levels, Polar Pulse and solo Hold'em from day {GAMES_DAY}. Everybody takes Mr. Walrus's tour on day 1. Held back games open one at a time, every two weeks from day 10 (Cold Bluff first).", PROFILES.len()),
        findings,
        charts: vec![
            chart("Shells in the purse", "Each step up is ten times more.", Shape::Line, "Day", "Shells", true, main_series(year, |d| log10(d.purse))),
            chart("Levels bought", "All levels together, over every prestige.", Shape::Line, "Day", "Levels", false, main_series(year, |d| f64::from(d.levels))),
        ],
        tables,
    }
}

fn income(year: &Year) -> Section {
    let shares = |by: &[Shells; 9], total: Shells| {
        Source::ALL
            .iter()
            .map(|s| format!("{:.1}%", percent(by[*s as usize], total)))
            .collect::<Vec<_>>()
    };
    let mut head = vec!["Player"];
    head.extend(Source::ALL.iter().map(|s| s.label()));
    let whole = year.now.iter().map(|p| {
        let d = p.at(YEAR).cloned().unwrap_or_default();
        let mut row = vec![p.habit.name.to_owned()];
        row.extend(shares(&d.by, d.earned));
        row
    });
    let mut tables = vec![table(
        "Where a year's shells came from",
        &head,
        whole.collect(),
    )];
    head[0] = "Month";
    for id in NEW_FRIENDS {
        let p = year.player(id);
        let rows = (1..=12).map(|month| {
            let (from, to) = (
                p.at((month - 1) * 30).cloned().unwrap_or_default(),
                p.at(month * 30).cloned().unwrap_or_default(),
            );
            let by: [Shells; 9] = std::array::from_fn(|i| to.by[i].saturating_sub(from.by[i]));
            let mut row = vec![month.to_string()];
            row.extend(shares(&by, to.earned.saturating_sub(from.earned)));
            row
        });
        tables.push(table(
            format!("{}: month by month (30 days each)", p.habit.name),
            &head,
            rows.collect(),
        ));
    }
    let watched = ["regular", "few-minutes", "grinder", "cards"];
    let mut head = vec!["A flat amount".to_owned(), "Shells".to_owned()];
    for id in watched {
        let name = year.player(id).habit.name;
        head.push(format!("{name}: under 1% on day"));
        head.push(format!("{name}: under 0.01% on day"));
    }
    let rows = flat_amounts()
        .into_iter()
        .enumerate()
        .map(|(i, (name, amount))| {
            let mut row = vec![name.to_owned(), amount.to_string()];
            for id in watched {
                let p = year.player(id);
                row.push(day_or(p.flat_1[i]));
                row.push(day_or(p.flat_001[i]));
            }
            row
        });
    tables.push(Table { title: "When a fixed price stops meaning anything (the day it is first under that share of the purse)".into(), head, rows: rows.collect() });

    let mut findings = Vec::new();
    let faded: Vec<u32> = year
        .player("regular")
        .flat_1
        .iter()
        .filter_map(|day| day.filter(|d| *d <= EARLY_DAYS))
        .collect();
    if let Some(last) = faded.iter().max() {
        findings.push(finding(Weight::Look, format!("{} of the {} fixed amounts (card stakes, smallest daily pay) are under 1% of a daily regular's purse by day {last}.", faded.len(), flat_amounts().len())));
    }
    let cards = year.player("cards");
    findings.push(finding(
        Weight::Fine,
        format!(
            "{}: over {} days Igloo 21 came to {:+} shells net (winnings less losses).",
            cards.habit.name,
            super::LONG,
            cards.cards_net
        ),
    ));
    let share = |id: &str, source: Source| {
        let d = year.player(id).at(YEAR).cloned().unwrap_or_default();
        percent(d.by[source as usize], d.earned)
    };
    for id in ["regular", "cards"] {
        findings.push(finding(
            Weight::Fine,
            format!(
                "{}: the village brought {:.1}% of the year's shells.",
                year.player(id).habit.name,
                share(id, Source::Village)
            ),
        ));
    }
    let series = ["regular", "few-minutes", "grinder", "weekly"]
        .iter()
        .map(|id| {
            let p = year.player(id);
            let points = (1..=12u32).map(|m| {
                let (from, to) = (
                    p.at((m - 1) * 30).cloned().unwrap_or_default(),
                    p.at(m * 30).cloned().unwrap_or_default(),
                );
                let v = Source::Village as usize;
                (
                    f64::from(m),
                    percent(
                        to.by[v].saturating_sub(from.by[v]),
                        to.earned.saturating_sub(from.earned),
                    ),
                )
            });
            Series {
                name: p.habit.name.into(),
                points: points.collect(),
            }
        });
    Section {
        id: "income",
        title: "Where the shells come from".into(),
        lead: "Which things pay, month by month (Igloo 21 counts every won hand; lost hands count as spending), and when the fixed prices (card stakes, smallest daily pay) stop mattering next to what the village makes.".into(),
        findings,
        charts: vec![chart("Share of the month's shells that the village made", "The rest is games, dailies and presents.", Shape::Line, "Month", "Percent", false, series.collect())],
        tables,
    }
}

fn affording(year: &Year) -> Section {
    let watched = ["regular", "few-minutes", "weekly", "grinder", "checker"];
    let players: Vec<&Player> = watched.iter().map(|id| year.player(id)).collect();
    let mut head = vec!["Thing", "Price"];
    head.extend(players.iter().map(|p| p.habit.name));
    let row = |name: String, price: String, of: &dyn Fn(&Player) -> Option<u32>| {
        let mut row = vec![name, price];
        row.extend(players.iter().map(|p| day_or(of(p))));
        row
    };
    let items = Item::ALL
        .iter()
        .enumerate()
        .map(|(i, item)| {
            row(
                item.label().into(),
                market::price(*item).to_string(),
                &|p| p.items[i],
            )
        })
        .collect();
    let decor = Decor::ALL
        .iter()
        .enumerate()
        .map(|(i, thing)| {
            row(
                thing.word().into(),
                village::price(*thing).to_string(),
                &|p| p.decor[i],
            )
        })
        .collect();
    let cheapest = Thing::all().map(Thing::price).min().unwrap_or(0);
    let tiers = (0..usize::from(MOST))
        .map(|n| {
            row(
                banada_ui::finish::name(n as u8 + 1).to_string(),
                finishes::finish_price(cheapest, n as u8 + 1).short(),
                &|p| p.tiers[n],
            )
        })
        .collect();
    let pages = [1u32, 10, 25, 50, 75, 100, 150, bricks::PAGES].map(|page| {
        let mut save = IglooSave::default();
        save.bricks.pages = page - 1;
        row(
            format!("Ledger page {page}"),
            bricks::page_price(&save.bricks).short(),
            &|p| p.pages.get(page as usize - 1).copied(),
        )
    });
    let mut findings = Vec::new();
    let (mut at_once, mut last_finish) = (Vec::new(), Vec::new());
    for p in &players {
        // The monthly things come later: these are there from the start.
        let there: Vec<Option<u32>> = Item::ALL
            .iter()
            .zip(&p.items)
            .filter(|(item, _)| item.arrives().is_none())
            .map(|(_, day)| *day)
            .collect();
        let all: Option<Vec<u32>> = there.iter().copied().collect();
        let first = there.iter().flatten().min();
        if let Some((all, first)) = all.and_then(|a| a.into_iter().max()).zip(first) {
            if all - first < DRY_LATER {
                at_once.push(all);
            }
        }
        if let Some(day) = p.tiers.last().copied().flatten() {
            last_finish.push((day, p.habit.name));
        }
    }
    if let (Some(first), Some(last)) = (at_once.iter().min(), at_once.iter().max()) {
        findings.push(finding(Weight::Look, format!("The whole Snow Market becomes affordable in one go (day {first} to {last}, depending on the player).")));
    }
    if let Some((day, name)) = last_finish.iter().min() {
        findings.push(finding(
            Weight::Look,
            format!("Even the dearest finish is affordable within a year ({name}: day {day})."),
        ));
    }
    Section {
        id: "affording",
        title: "How long things take to afford".into(),
        lead: "The first day each thing fits in the purse, counted from the friend's first day. The market has to be open for a thing to count.".into(),
        findings,
        charts: vec![chart(
            "Ledger pages signed",
            "A line that flattens means the next page is out of reach.",
            Shape::Line,
            "Day",
            "Pages",
            false,
            players.iter().map(|p| by_day(p, p.habit.name, |d| f64::from(d.pages))).collect(),
        )],
        tables: vec![
            table("Snow Market things", &head, items),
            table("Village decorations", &head, decor),
            table("Finishes (the cheapest thing in each finish)", &head, tiers),
            table("Ledger pages (the day each was signed)", &head, pages.into()),
        ],
    }
}

/// Days between one level and the next, and the ones that took more than
/// `STEP_JUMP` times the one before: (prestige, level, before, took).
fn jumps(p: &Player) -> Vec<(u32, u32, u32, u32)> {
    let steps: Vec<_> = p
        .climbed
        .windows(2)
        .map(|w| (w[1].0, w[1].1, w[1].2 - w[0].2))
        .collect();
    steps
        .windows(2)
        .filter(|w| w[0].2 >= 1 && w[1].2 >= 2 && f64::from(w[1].2) > f64::from(w[0].2) * STEP_JUMP)
        .map(|w| (w[1].0, w[1].1, w[0].2, w[1].2))
        .collect()
}

/// The day a player got to this level of this prestige.
fn reached(p: &Player, prestige: u32, level: u32) -> Option<u32> {
    p.climbed
        .iter()
        .find(|c| c.0 == prestige && c.1 == level)
        .map(|c| c.2)
}

fn climbing(year: &Year) -> Section {
    let watched = ["regular", "few-minutes", "grinder", "weekly", "weekends"];
    let mut players: Vec<(String, &Player)> = watched
        .iter()
        .map(|id| (year.player(id).habit.name.to_owned(), year.player(id)))
        .collect();
    players.extend(
        year.tastes
            .iter()
            .filter(|p| p.habit.id == "regular")
            .map(|p| (format!("Regular, {:?}", p.taste), p)),
    );
    let mut findings = Vec::new();
    let mut prestiges = Vec::new();
    let mut after = Vec::new();
    let mut steep = Vec::new();
    let mut slow = Vec::new();
    let mut finished = Vec::new();
    for (name, p) in &players {
        let mut row = vec![name.clone()];
        let mut from = p
            .climbed
            .first()
            .map(|c| c.2)
            .or_else(|| p.lines.iter().find(|d| d.levels > 0).map(|d| d.day));
        for n in 1..=levels::PRESTIGES {
            let at = reached(p, n, 1);
            row.push(at.zip(from).map_or_else(
                || "-".into(),
                |(at, from)| {
                    format!(
                        "day {at} ({} {})",
                        at - from,
                        if at - from == 1 { "day" } else { "days" }
                    )
                },
            ));
            from = at;
            if let Some(at) = at {
                let since = |level| {
                    reached(p, n, level).map_or_else(|| "-".into(), |d: u32| (d - at).to_string())
                };
                after.push(vec![
                    name.clone(),
                    n.to_string(),
                    since(2),
                    since(10),
                    since(25),
                    since(levels::TOP),
                ]);
            }
        }
        prestiges.push(row);
        let jumps = jumps(p);
        if let Some(worst) = jumps.iter().max_by_key(|j| j.3) {
            slow.push((worst.3, worst.2));
        }
        steep.extend(jumps.iter().take(15).map(|j| {
            vec![
                name.clone(),
                j.0.to_string(),
                j.1.to_string(),
                j.2.to_string(),
                j.3.to_string(),
            ]
        }));
        if let Some(day) = reached(p, levels::PRESTIGES, 1).filter(|d| *d <= YEAR) {
            finished.push((day, name.clone()));
        }
    }
    if let Some((day, name)) = finished.iter().min() {
        findings.push(finding(Weight::Look, format!("The last prestige can be done in under a year ({name}: day {day}); after that levels only count up.")));
    }
    if let Some((took, before)) = slow.iter().max() {
        findings.push(finding(Weight::Look, format!("Some levels suddenly take much longer than the one before (worst: {took} days after one that took {before}).")));
    }
    let first: Vec<Series> = players
        .iter()
        .take(watched.len())
        .map(|(name, p)| Series {
            name: name.clone(),
            points: p
                .climbed
                .iter()
                .filter(|c| c.0 == 0)
                .map(|c| (f64::from(c.1), f64::from(c.2)))
                .collect(),
        })
        .collect();
    let whole = players
        .iter()
        .take(watched.len())
        .map(|(name, p)| by_day(p, name, |d| f64::from(d.prestige)))
        .collect();
    let names: Vec<String> = (1..=levels::PRESTIGES)
        .map(|n| format!("Prestige {n}"))
        .collect();
    let mut head = vec!["Player"];
    head.extend(names.iter().map(String::as_str));
    Section {
        id: "levels",
        title: "Levels and prestige".into(),
        lead: "How fast the levels go by, how long each prestige takes, and where a level suddenly takes much longer than the last. Days are calendar days.".into(),
        findings,
        charts: vec![
            chart("First climb: the day each level was reached", "Before the first prestige.", Shape::Line, "Level", "Day", false, first),
            chart("Prestige over the year", "", Shape::Line, "Day", "Prestige", false, whole),
        ],
        tables: vec![
            table("When each prestige is reached (days it took)", &head, prestiges),
            table("Days from a prestige to its levels", &["Player", "Prestige", "Level 2", "Level 10", "Level 25", "Level 50"], after),
            table(format!("Levels that took over {STEP_JUMP} times as long as the one before (first 15 each)"), &["Player", "Prestige", "Level", "Days before", "Days this one"], steep),
        ],
    }
}

/// A run of days played without something big that is new.
struct Spell {
    /// Days played in it, and the first and last calendar day.
    long: u32,
    from: u32,
    to: u32,
    /// It began within the first `EARLY_DAYS` days played.
    early: bool,
}

fn spells(p: &Player) -> Vec<Spell> {
    let mut all: Vec<Spell> = Vec::new();
    let mut now: Option<Spell> = None;
    for (visit, d) in p
        .lines
        .iter()
        .take(YEAR as usize)
        .filter(|d| d.played)
        .enumerate()
    {
        if d.big.is_empty() {
            let spell = now.get_or_insert(Spell {
                long: 0,
                from: d.day,
                to: d.day,
                early: (visit as u32) < EARLY_DAYS,
            });
            (spell.long, spell.to) = (spell.long + 1, d.day);
        } else {
            all.extend(now.take());
        }
    }
    all.extend(now);
    all
}

/// The longest quiet early and later, and the spells past the limits.
fn dry(p: &Player) -> (u32, u32, usize) {
    let spells = spells(p);
    let longest = |early| {
        spells
            .iter()
            .filter(|s| s.early == early)
            .map(|s| s.long)
            .max()
            .unwrap_or(0)
    };
    (
        longest(true),
        longest(false),
        spells
            .iter()
            .filter(|s| s.long > if s.early { DRY_EARLY } else { DRY_LATER })
            .count(),
    )
}

fn something_new(year: &Year) -> Section {
    let mut findings = Vec::new();
    let mut rows = Vec::new();
    let mut listed = Vec::new();
    let mut quiet = Vec::new();
    for p in &year.now {
        let (early, later, over) = dry(p);
        let spells = spells(p);
        let played: Vec<_> = p
            .lines
            .iter()
            .take(YEAR as usize)
            .filter(|d| d.played)
            .collect();
        let nothing = played
            .iter()
            .filter(|d| d.big.is_empty() && d.small == 0)
            .count();
        let big = played.iter().filter(|d| !d.big.is_empty()).count();
        rows.push(vec![
            p.habit.name.into(),
            played.len().to_string(),
            big.to_string(),
            nothing.to_string(),
            early.to_string(),
            later.to_string(),
            over.to_string(),
        ]);
        if over > 0 {
            quiet.push((early.max(later), p.habit.name));
        }
        let mut worst: Vec<&Spell> = spells
            .iter()
            .filter(|s| s.long > if s.early { DRY_EARLY } else { DRY_LATER })
            .collect();
        worst.sort_by_key(|s| std::cmp::Reverse(s.long));
        listed.extend(worst.iter().take(5).map(|s| {
            vec![
                p.habit.name.into(),
                s.from.to_string(),
                s.to.to_string(),
                s.long.to_string(),
            ]
        }));
    }
    match quiet.iter().max() {
        None => findings.push(finding(Weight::Fine, "Nobody has a dry spell past the limits.")),
        Some((long, name)) => findings.push(finding(Weight::Look, format!("Quiet stretches: {} of {} players go too long with nothing big and new; the worst is {long} days played ({name}).", quiet.len(), year.now.len()))),
    }
    let series = ["regular", "few-minutes", "grinder", "weekly"]
        .iter()
        .map(|id| {
            let p = year.player(id);
            let mut since = 0;
            let points = p
                .lines
                .iter()
                .take(YEAR as usize)
                .filter(|d| d.played)
                .map(|d| {
                    since = if d.big.is_empty() { since + 1 } else { 0 };
                    (f64::from(d.day), f64::from(since))
                });
            Series {
                name: p.habit.name.into(),
                points: points.collect(),
            }
        });
    Section {
        id: "new-things",
        title: "Is there something new?".into(),
        lead: format!("Big news is a new kind of thing: something bought or built for the first time, a game opening, a new number name, a prestige, growing up, a first finish. A level or a ledger page is small news. A dry spell is more than {DRY_EARLY} days played without big news in the first {EARLY_DAYS}, or more than {DRY_LATER} later."),
        findings,
        charts: vec![chart("Days played since the last big news", "High means a long quiet stretch.", Shape::Line, "Day", "Days played", false, series.collect())],
        tables: vec![
            table("Big news over a year", &["Player", "Days played", "Days with big news", "Days with nothing at all", "Longest quiet, early", "Longest quiet, later", "Dry spells"], rows),
            table("Where the dry spells are (the five longest each)", &["Player", "From day", "To day", "Days played"], listed),
        ],
    }
}

fn first_weeks(year: &Year) -> Section {
    let mut tables = Vec::new();
    for id in NEW_FRIENDS {
        let p = year.player(id);
        let rows = (1..=14u32).filter_map(|day| {
            let d = p.at(day)?;
            let before = p.at(day - 1).map_or(Shells::ZERO, |b| b.earned);
            let fits =
                |list: &[Option<u32>]| list.iter().filter(|a| a.is_some_and(|a| a <= day)).count();
            Some(vec![
                day.to_string(),
                d.purse.short(),
                d.earned.saturating_sub(before).short(),
                d.open.into(),
                fits(&p.items).to_string(),
                fits(&p.decor).to_string(),
                d.levels.to_string(),
                d.big.join("; "),
            ])
        });
        tables.push(table(
            p.habit.name,
            &[
                "Day",
                "Purse",
                "Earned that day",
                "Open",
                "Market things affordable",
                "Decorations affordable",
                "Levels",
                "New that day",
            ],
            rows.collect(),
        ));
    }
    let series = NEW_FRIENDS.iter().map(|id| {
        let p = year.player(id);
        Series {
            name: p.habit.name.into(),
            points: p
                .lines
                .iter()
                .take(14)
                .map(|d| (f64::from(d.day), log10(d.purse)))
                .collect(),
        }
    });
    Section {
        id: "first-weeks",
        title: "The first two weeks, all games".into(),
        lead: "What a new friend who plays everything has, earns, can open and can afford, day by day.".into(),
        findings: vec![],
        charts: vec![chart("Purse in the first two weeks", "Each step up is ten times more.", Shape::Line, "Day", "Shells", true, series.collect())],
        tables,
    }
}

/// What each ten minutes of an hour pays, starting from this save on a new
/// day: the day's firsts, five replays, then the village working and tapped.
/// No shopping, and no cards (they lose on average). Also which ten minutes
/// the day's order in Brick by Brick landed in.
fn an_hour(start: &IglooSave, taps: u32) -> ([Shells; 6], Option<usize>) {
    let mut s = start.clone();
    let day = s.day + 1;
    let mut order = None;
    let pays = std::array::from_fn(|block| {
        let mut pay = Shells::ZERO;
        match block {
            0 => {
                pay += economy::opened(&mut s, day);
                let site_day = s.hands_paid + 1;
                pay += economy::hands(&mut s, site_day);
                pay += economy::solo_game(&mut s, u64::MAX, true);
                pay += economy::holdem::solo_prize(&mut s, 1).unwrap_or(Shells::ZERO);
                if let Some(wave) = bricks::wave(&mut s) {
                    pay += wave.made + wave.bonus;
                }
            }
            1 => {
                for _ in 0..economy::REPLAYS_A_DAY {
                    pay += economy::cleared(&mut s, 0, [false; 3], false).shells;
                }
            }
            _ => {}
        }
        for _ in 0..taps {
            let gain = bricks::tap(&mut s, 1);
            pay += gain.made + gain.bonus;
        }
        for _ in 0..10 {
            let gain = bricks::work(&mut s, 60_000, 0, 0);
            pay += gain.made + gain.bonus;
        }
        if s.today.brick_order && s.day == day {
            order.get_or_insert(block);
        }
        pay
    });
    (pays, order)
}

fn minutes(year: &Year) -> Section {
    let p = year.player("regular");
    let taps = p.habit.taps;
    let mut findings = Vec::new();
    let mut rows = Vec::new();
    let mut series = Vec::new();
    let mut late = Vec::new();
    let mut meant = Vec::new();
    for day in PAY_DAYS {
        let Some((_, save)) = p.snapshots.iter().find(|s| s.0 == *day) else {
            continue;
        };
        let (pay, order) = an_hour(save, taps);
        let mut row = vec![format!("Day {day}")];
        row.extend(pay.iter().map(|x| x.short()));
        rows.push(row);
        series.push(Series {
            name: format!("Day {day}"),
            points: pay
                .iter()
                .enumerate()
                .map(|(i, x)| ((i as f64 + 1.0) * 10.0, percent(*x, pay[0])))
                .collect(),
        });
        for (i, w) in pay
            .windows(2)
            .enumerate()
            .filter(|(_, w)| ratio(w[1], w[0]) > PAY_CLIMB)
        {
            let words = format!(
                "day {day}, minutes {} to {}: {:.1} times the ten before",
                i * 10 + 11,
                i * 10 + 20,
                ratio(w[1], w[0])
            );
            if order == Some(i + 1) {
                meant.push((*day, i * 10 + 11, ratio(w[1], w[0])))
            } else {
                late.push(words)
            }
        }
    }
    if let Some((day, minute, times)) = meant.first() {
        findings.push(finding(Weight::Fine, format!("The day's order in Brick by Brick lands part way through the hour, as meant (on day {day}, minutes {minute} to {} pay {times:.1} times the ten before).", minute + 9)));
    }
    findings.push(if late.is_empty() {
        finding(
            Weight::Fine,
            "Otherwise no later ten minutes pays much more than the ten before it.",
        )
    } else {
        finding(
            Weight::Look,
            format!(
                "Pay goes up late in the hour for no planned reason: {}.",
                late.join("; ")
            ),
        )
    });
    Section {
        id: "minutes",
        title: "What each extra ten minutes pays".into(),
        lead: "An hour of a daily regular's day, without spending anything: it should pay most at the start and not climb later.".into(),
        findings,
        charts: vec![chart("Pay of each ten minutes, next to the first ten", "100 is what minutes 1 to 10 paid.", Shape::Bars, "Minute (end of the ten)", "Percent", false, series)],
        tables: vec![table("Shells for each ten minutes", &["From", "1 to 10", "11 to 20", "21 to 30", "31 to 40", "41 to 50", "51 to 60"], rows)],
    }
}

fn coming_back(year: &Year) -> Section {
    let stayed = year.player("regular");
    let mut checks = Vec::new();
    let mut hauls = Vec::new();
    let mut findings = Vec::new();
    let mut behind = Vec::new();
    for id in ["holiday", "quits", "joins-late"] {
        let p = year.player(id);
        for day in [60, 90, 180, YEAR] {
            let (Some(a), Some(b)) = (p.at(day), stayed.at(day)) else {
                continue;
            };
            // The first day the one who never left had earned as much.
            let then = stayed
                .lines
                .iter()
                .find(|d| d.earned >= a.earned)
                .map_or(day, |d| d.day);
            checks.push(vec![
                p.habit.name.into(),
                day.to_string(),
                format!("{:.1}%", percent(a.purse, b.purse)),
                format!(
                    "{:.0}%",
                    f64::from(a.levels) * 100.0 / f64::from(b.levels.max(1))
                ),
                (day.saturating_sub(then)).to_string(),
            ]);
        }
        let Some((from, days)) = p.habit.away else {
            continue;
        };
        let back = from + days;
        let left = p.at(from - 1).cloned().unwrap_or_default();
        let there = stayed.at(back).cloned().unwrap_or_default();
        let caught = p
            .lines
            .iter()
            .find(|d| d.day >= back && d.earned >= there.earned && d.levels >= there.levels)
            .map(|d| d.day - back);
        if let Some((_, haul, hours)) = p.hauls.iter().find(|h| h.0 == back) {
            hauls.push(vec![
                p.habit.name.into(),
                days.to_string(),
                format!("{hours:.0}"),
                haul.short(),
                format!("{:.1}%", percent(*haul, left.purse)),
                caught.map_or_else(|| "not in the year".into(), |c| c.to_string()),
            ]);
        }
        let words = format!(
            "{days} days away take {} to make up",
            caught.map_or_else(|| "over a year".into(), |c| format!("{c} days"))
        );
        behind.push((caught.is_none_or(|c| c > days), words));
    }
    if !behind.is_empty() {
        let weight = if behind.iter().any(|b| b.0) {
            Weight::Look
        } else {
            Weight::Fine
        };
        let words: Vec<String> = behind.into_iter().map(|b| b.1).collect();
        findings.push(finding(
            weight,
            format!("Coming back after a break: {}.", words.join("; ")),
        ));
    }
    let series = ["regular", "holiday", "quits", "joins-late"]
        .iter()
        .map(|id| {
            let p = year.player(id);
            by_day(p, p.habit.name, |d| log10(d.earned))
        });
    Section {
        id: "coming-back",
        title: "Going away and coming back".into(),
        lead: "A friend who takes two weeks off, one who quits for a month and one who joins on day 60, next to one who never misses a day.".into(),
        findings,
        charts: vec![chart("Shells earned so far", "Each step up is ten times more.", Shape::Line, "Day", "Shells", true, series.collect())],
        tables: vec![
            table("The day they come back", &["Player", "Days away", "Hours the crew worked", "What was waiting", "Next to the purse they left", "Days to reach where the stayer was"], hauls),
            table("Next to the friend who never left", &["Player", "Day", "Purse", "Levels", "Days behind (by shells earned)"], checks),
        ],
    }
}

fn spending(year: &Year) -> Section {
    let mut everyone: Vec<&Player> = year.tastes.iter().collect();
    everyone.extend(
        ["grinder", "regular", "few-minutes"]
            .iter()
            .map(|id| year.player(id)),
    );
    everyone.sort_by_key(|p| p.habit.name);
    let rows = everyone.iter().map(|p| {
        let d = p.at(YEAR).cloned().unwrap_or_default();
        vec![
            p.habit.name.into(),
            format!("{:?}", p.taste),
            d.purse.short(),
            d.income.short(),
            d.levels.to_string(),
            d.prestige.to_string(),
            d.pages.to_string(),
            day_or(p.thaw),
            day_or(p.full),
        ]
    });
    let mut regular: Vec<Series> = year
        .tastes
        .iter()
        .filter(|p| p.habit.id == "regular")
        .map(|p| by_day(p, &format!("{:?}", p.taste), |d| log10(d.income)))
        .collect();
    regular.push(by_day(year.player("regular"), "Sensible", |d| {
        log10(d.income)
    }));
    Section {
        id: "spending",
        title: "Ways of spending".into(),
        lead: "Sensible: village and investments first, then shopping, a third on levels. Hoarder: never buys levels. Burner: half on levels. Buyer: shops first, a tenth on levels.".into(),
        findings: vec![],
        charts: vec![chart("What the village makes in a day, for a daily regular", "Each step up is ten times more.", Shape::Line, "Day", "Shells a day", true, regular)],
        tables: vec![table("A year, by how much they play and how they spend", &["Player", "Spends like", "Purse", "Village a day", "Levels", "Prestige", "Ledger pages", "First Thaw", "Purse full"], rows.collect())],
    }
}

/// The year's key numbers, for `headline.csv`.
pub(super) fn numbers(year: &Year) -> Vec<Number> {
    let mut all = Vec::new();
    for id in MAIN {
        let p = year.player(id);
        let name = p.habit.name;
        for (i, day) in (1..=8).zip(p.names.iter().map(Some).chain(std::iter::repeat(None))) {
            let word = Shells::pow10(3 * i).words();
            all.push(Number::day(
                format!("year.{id}.name{i}"),
                format!("{name}: day {} first shows", word.trim_start_matches("1 ")),
                day.copied(),
            ));
        }
        for n in 1..=levels::PRESTIGES {
            all.push(Number::day(
                format!("year.{id}.prestige{n}"),
                format!("{name}: day of prestige {n}"),
                reached(p, n, 1),
            ));
        }
        let (early, later, over) = dry(p);
        all.push(Number::day(
            format!("year.{id}.dry-early"),
            format!("{name}: longest quiet in the first {EARLY_DAYS} days played"),
            Some(early),
        ));
        all.push(Number::day(
            format!("year.{id}.dry-later"),
            format!("{name}: longest quiet later"),
            Some(later),
        ));
        all.push(Number::amount(
            format!("year.{id}.dry-spells"),
            format!("{name}: dry spells"),
            over as f64,
            over.to_string(),
        ));
        for day in [7, 30, 90, 180, YEAR] {
            let d = p.at(day).cloned().unwrap_or_default();
            all.push(Number::shells(
                format!("year.{id}.purse{day}"),
                format!("{name}: purse on day {day}"),
                d.purse,
            ));
            all.push(Number::shells(
                format!("year.{id}.income{day}"),
                format!("{name}: village a day, on day {day}"),
                d.income,
            ));
        }
        let finish = p
            .lines
            .iter()
            .find(|d| {
                d.big
                    .iter()
                    .any(|b| b.starts_with("First ") && b.ends_with(" finish"))
            })
            .map(|d| d.day);
        all.push(Number::day(
            format!("year.{id}.first-finish"),
            format!("{name}: day of the first finish bought"),
            finish,
        ));
    }
    all
}

pub(super) fn sections(year: &Year) -> Vec<Section> {
    [
        who,
        income,
        affording,
        climbing,
        something_new,
        first_weeks,
        minutes,
        coming_back,
        spending,
    ]
    .iter()
    .map(|part| part(year))
    .collect()
}

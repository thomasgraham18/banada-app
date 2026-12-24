//! A friend who starts late, beside the group of `group`: how far behind they
//! are, what "double shifts" would do (an idea that is NOT in the app: the
//! crew works harder while they are far behind), whether a second account
//! could pass that on, and what a share of a group building would cost.

use banada_core::shells::Shells;

use super::{
    group::{self, Kind, Today, FRIENDS, NEWCOMER},
    measures::{chart, finding, table},
    report::{Section, Series, Shape, Weight},
    stakes::{self, day_minutes, levels_of, middle, spread},
    Rng,
};
use crate::games::{bricks, economy, save::IglooSave};

// ---------------------------------------------------------------- Limits ---

/// The day the late friend joins, and how long after that they are followed.
const JOINS: u32 = 60;
const FOLLOWED: u32 = 365;
/// The days of their own at which the distance is told.
const AT: [u32; 3] = [30, 60, 120];
/// Double shifts start when more than this many pages behind the middle, and
/// run until level with it.
const BEHIND_PAGES: u32 = 5;
/// The friend who is away: from which calendar day, and for how long.
const AWAY_FROM: u32 = 61;
const AWAY_DAYS: u32 = 30;
const PRESTIGE_LEVELS: u32 = crate::games::levels::TOP - 1;
/// The second account: how many days after joining it is looked at.
const SPARE_AFTER: u32 = 90;
/// Group buildings: a share is this much village work, and never less than
/// these shells; the most one friend gives to a goal; and shares a goal needs
/// for each friend active in the last `ACTIVE_DAYS`.
const SHARE_MINUTES: u64 = 1_440;
const SHARE_LEAST: u32 = 100;
const MOST_EACH: u32 = 10;
const NEEDS_EACH: u32 = 5;
const ACTIVE_DAYS: u32 = 14;
const GOALS: u32 = 3;
/// The day shares are given, the earlier day tried, and the day it is judged.
const GIVES_ON: u32 = 90;
const EARLY_ON: u32 = 30;
const JUDGED_ON: u32 = 210;

// -------------------------------------------------------------- One friend ---

#[derive(Clone, Copy, Default)]
struct Point {
    pages: u32,
    levels: u32,
    /// Shells the village works in a day of being opened.
    work: f64,
}

fn point(save: &IglooSave, kind: &Kind) -> Point {
    Point {
        pages: save.bricks.pages,
        levels: levels_of(save),
        work: bricks::minutes_of_work(save, day_minutes(kind)).roughly(),
    }
}

/// Which calendar days a friend opens Banada: the same for every run of them.
fn opens(me: usize, day: u32) -> Option<Today> {
    let kind = &FRIENDS[me];
    let mut rng = Rng(u64::from(day) * 1_000 + me as u64);
    let weekend = matches!((day - 1) % 7, 1 | 2);
    let here = if weekend { kind.weekend } else { kind.weekday };
    let open = day >= kind.joins
        && (day == kind.joins || rng.below(100) < u64::from(kind.opens.max(here)));
    open.then(|| Today {
        won: rng.below(100) < u64::from(kind.skill),
        place: 1 + rng.below(4) as usize,
    })
}

/// The late friend's two habits.
fn habits() -> [(&'static str, Kind); 2] {
    let regular = Kind {
        joins: JOINS,
        ..FRIENDS[NEWCOMER]
    };
    [
        ("Daily regular", regular),
        (
            "A few minutes a day",
            Kind {
                open: 10,
                taps: 20,
                ..regular
            },
        ),
    ]
}

/// What double shifts add.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shifts {
    None,
    Income,
    Hours,
    Both,
}

/// The crew does `times - 1` days of work more: shells, the hours a page
/// waits for, or both.
fn extra_work(save: &mut IglooSave, kind: &Kind, shifts: Shifts, times: u64) {
    let ms = (times - 1) * day_minutes(kind) * 60_000;
    match shifts {
        Shifts::None => {}
        Shifts::Hours if save.bricks.has_crew() => {
            save.bricks.read_ms = save.bricks.read_ms.saturating_add(ms)
        }
        Shifts::Hours => {}
        Shifts::Income | Shifts::Both => {
            let read = save.bricks.read_ms;
            bricks::work(save, ms, 0, 0);
            if shifts == Shifts::Income {
                save.bricks.read_ms = read;
            }
        }
    }
}

struct Path {
    days: Vec<Point>,
    /// Days the double shifts ran.
    shifted: u32,
    /// The igloo `SPARE_AFTER` days after joining.
    spare: IglooSave,
}

/// A late or returning friend to `end`. `away`: from which day, how long.
/// `middle`: the group's middle friend each day, to know who is behind.
fn late(
    me: usize,
    kind: &Kind,
    away: Option<(u32, u32)>,
    shifts: Shifts,
    times: u64,
    middle: &[Point],
    end: u32,
) -> Path {
    let friends = group::neighbours(me);
    let mut save = IglooSave::default();
    let mut path = Path {
        days: Vec::new(),
        shifted: 0,
        spare: IglooSave::default(),
    };
    let (mut ages, mut on) = (0, false);
    for day in 1..=end {
        let gone = away.is_some_and(|(from, n)| day >= from && day < from + n);
        let mut rng = Rng(u64::from(day) * 77 + me as u64);
        if day >= kind.joins && !gone {
            ages += 1;
            if let Some(them) = day.checked_sub(2).map(|d| middle[d as usize]) {
                on = them.pages > save.bricks.pages + BEHIND_PAGES
                    || on && them.pages > save.bricks.pages;
            }
            if on && shifts != Shifts::None {
                path.shifted += 1;
                extra_work(&mut save, kind, shifts, times);
            }
            let today = Today {
                won: rng.below(100) < u64::from(kind.skill),
                place: 1 + rng.below(4) as usize,
            };
            group::earn_day(&mut save, kind, &friends, ages, day, today, true);
        }
        path.days.push(point(&save, kind));
        if day == kind.joins + SPARE_AFTER {
            path.spare = save.clone();
        }
    }
    path
}

/// The group without the late friend: each day the middle friend, and the
/// grinder's igloo on the day the second account is looked at.
fn veterans(end: u32) -> (Vec<Point>, IglooSave) {
    let runs = spread((0..NEWCOMER).collect(), |&me| {
        let friends = group::neighbours(me);
        let mut save = IglooSave::default();
        let mut then = IglooSave::default();
        let mut ages = 0;
        let days: Vec<Point> = (1..=end)
            .map(|day| {
                if let Some(today) = opens(me, day) {
                    ages += 1;
                    group::earn_day(&mut save, &FRIENDS[me], &friends, ages, day, today, true);
                }
                if day == JOINS + SPARE_AFTER {
                    then = save.clone();
                }
                point(&save, &FRIENDS[me])
            })
            .collect();
        (days, then)
    });
    let mid = (0..end as usize)
        .map(|d| {
            let of = |f: fn(&Point) -> f64| middle(runs.iter().map(|r| f(&r.0[d])).collect());
            Point {
                pages: of(|p| f64::from(p.pages)) as u32,
                levels: of(|p| f64::from(p.levels)) as u32,
                work: of(|p| p.work),
            }
        })
        .collect();
    (mid, runs.into_iter().next().expect("the grinder").1)
}

/// Days from `from` until level with the middle, from when on `of` says so.
fn until(path: &[Point], mid: &[Point], from: u32, of: fn(&Point) -> u32) -> Option<u32> {
    (from as usize..=path.len())
        .find(|&d| of(&path[d - 1]) >= of(&mid[d - 1]))
        .map(|d| d as u32 - from + 1)
}

/// How many days ago the middle friend was where `has` is now.
fn days_ago(mid: &[Point], day: u32, has: u32, of: fn(&Point) -> u32) -> u32 {
    let first = mid
        .iter()
        .position(|p| of(p) >= has)
        .map_or(day, |at| at as u32 + 1);
    day.saturating_sub(first)
}

fn in_days(d: Option<u32>) -> String {
    d.map_or_else(|| "not in a year".into(), |d| d.to_string())
}

// ------------------------------------------------------------ Late friends ---

/// A late or returning friend: what to call them, who they are in the group,
/// their habit, the days away, and the day they are followed from.
type Who = (&'static str, usize, Kind, Option<(u32, u32)>, u32);

struct Late {
    section: Section,
    second: Section,
}

fn late_sections() -> Late {
    let end = JOINS + FOLLOWED;
    let (mid, veteran) = veterans(end);
    let back = AWAY_FROM + AWAY_DAYS;
    let away = Some((AWAY_FROM, AWAY_DAYS));
    let who: [Who; 3] = {
        let [(a, regular), (b, few)] = habits();
        [
            (a, NEWCOMER, regular, None, JOINS),
            (b, NEWCOMER, few, None, JOINS),
            ("Regular back after 30 days away", 1, FRIENDS[1], away, back),
        ]
    };
    let tries: Vec<(Shifts, u64)> = std::iter::once((Shifts::None, 1))
        .chain(
            [Shifts::Income, Shifts::Hours, Shifts::Both]
                .into_iter()
                .flat_map(|s| [(s, 2), (s, 3)]),
        )
        .collect();
    let jobs: Vec<(usize, usize)> = (0..who.len())
        .flat_map(|w| (0..tries.len()).map(move |t| (w, t)))
        .collect();
    let paths = spread(jobs, |&(w, t)| {
        late(
            who[w].1, &who[w].2, who[w].3, tries[t].0, tries[t].1, &mid, end,
        )
    });
    let path = |w: usize, t: usize| &paths[w * tries.len() + t];

    let mut distance = table(
        "How far behind the group's middle friend, with no help",
        &[
            "Friend",
            "Days after joining or coming back",
            "Ledger pages behind",
            "Pages: the middle friend was there this many days ago",
            "Prestiges behind",
            "Levels behind",
            "Levels: that was this many days ago",
        ],
        vec![],
    );
    let mut catch = table(
        "Days until level with the middle friend",
        &[
            "Friend",
            "Double shifts",
            "Level in ledger pages",
            "Level in levels",
            "Days the shifts ran",
        ],
        vec![],
    );
    let mut first_gap = String::new();
    let mut away_gap = 0;
    for (w, &(name, _, _, _, from)) in who.iter().enumerate() {
        let base = &path(w, 0).days;
        if away.is_some() && w == 2 {
            away_gap = mid[from as usize - 1]
                .pages
                .saturating_sub(base[from as usize - 1].pages);
        }
        for n in AT {
            let day = from + n - 1;
            let (me, them) = (base[day as usize - 1], mid[day as usize - 1]);
            let behind = |a: u32, b: u32| a.saturating_sub(b);
            distance.rows.push(vec![
                name.to_owned(),
                n.to_string(),
                behind(them.pages, me.pages).to_string(),
                days_ago(&mid, day, me.pages, |p| p.pages).to_string(),
                (them.levels / PRESTIGE_LEVELS)
                    .saturating_sub(me.levels / PRESTIGE_LEVELS)
                    .to_string(),
                behind(them.levels, me.levels).to_string(),
                days_ago(&mid, day, me.levels, |p| p.levels).to_string(),
            ]);
            if w == 0 && n == AT[0] {
                first_gap = format!(
                    "{} ledger pages and {} levels",
                    behind(them.pages, me.pages),
                    behind(them.levels, me.levels)
                );
            }
        }
        for (t, &(shifts, times)) in tries.iter().enumerate() {
            let p = path(w, t);
            let what = match shifts {
                Shifts::None => "none".to_owned(),
                Shifts::Income => format!("{times}x income only"),
                Shifts::Hours => format!("{times}x work hours only"),
                Shifts::Both => format!("{times}x both"),
            };
            catch.rows.push(vec![
                name.to_owned(),
                what,
                in_days(until(&p.days, &mid, from, |p| p.pages)),
                in_days(until(&p.days, &mid, from, |p| p.levels)),
                p.shifted.to_string(),
            ]);
        }
    }
    let line = |name: &str, days: &[Point]| Series {
        name: name.into(),
        points: (1..=end)
            .map(|d| (f64::from(d), f64::from(days[d as usize - 1].pages)))
            .collect(),
    };
    let at = |t: usize| in_days(until(&path(0, t).days, &mid, JOINS, |p| p.pages));
    let three = |s: Shifts| tries.iter().position(|t| *t == (s, 3)).expect("a try");
    let section = Section {
        id: "latecomers",
        title: "A friend who joins late".into(),
        lead: format!("Joining on day {JOINS}, beside the eleven who were there. A friend back after {AWAY_DAYS} days away is {away_gap} pages behind on the day they return. Double shifts are an idea, NOT in the app: from more than {BEHIND_PAGES} pages behind the middle friend until level again, the crew does two or three days' work in one (shells, the hours a page waits for, or both)."),
        findings: vec![
            finding(Weight::Look, format!("A daily regular who joins late is {first_gap} behind after {} days.", AT[0])),
            finding(Weight::Fine, format!("Days until level in pages for that friend: with no help {}; three times income {}; three times work hours {}; both {} (idea).", at(0), at(three(Shifts::Income)), at(three(Shifts::Hours)), at(three(Shifts::Both)))),
        ],
        charts: vec![chart("Ledger pages", "The middle friend, and the late daily regular.", Shape::Line, "Day of the group", "Pages", false, vec![line("Middle friend", &mid), line("Late, no help", &path(0, 0).days), line("Late, 3x both (idea)", &path(0, three(Shifts::Both)).days)])],
        tables: vec![distance, catch],
    };

    // A second account on 3x shifts, thrown to the grinder.
    let ceiling = stakes::ceiling();
    let rate = stakes::a_minute(&veteran).max(f64::MIN_POSITIVE);
    let mut rows = Vec::new();
    let mut most = 0.0f64;
    for (w, &(name, _, kind, ..)) in who.iter().enumerate().take(2) {
        let spare = &path(w, three(Shifts::Both)).spare;
        let shells = bricks::minutes_of_work(spare, 3 * day_minutes(&kind)).roughly();
        let flat = shells / rate;
        most = most.max(flat);
        let timed = (ceiling * 60).min(3 * day_minutes(&kind)) as f64;
        rows.push(vec![
            name.to_owned(),
            Shells::from(shells.min(1e18) as u64).short(),
            stakes::span(flat),
            stakes::span(flat),
            stakes::span(timed),
        ]);
    }
    let second = Section {
        id: "second-account",
        title: "Could a second account on double shifts feed a veteran? (idea)".into(),
        lead: format!("The second account works three times as hard and loses it all to the grinder, {SPARE_AFTER} days after it was made. The most in one day, counted in the grinder's own village work, supposing the shifts still run."),
        findings: vec![
            finding(if most < 60.0 { Weight::Fine } else { Weight::Look }, format!("At the old flat stakes or shares of a purse it can hand over at most {} of the grinder's work a day.", stakes::span(most))),
            finding(Weight::Look, format!("With time stakes it is worth up to {ceiling} hours a day (the ceiling), because a stake is paid in the loser's own minutes and counted in the winner's.")),
        ],
        charts: vec![],
        tables: vec![table("The most one day can move", &["The second account's habit", "Its day of shells on 3x", "Flat 25, 50, 100 (before)", "1, 5, 20% of its purse (idea)", "Time stakes with the ceiling (idea)"], rows)],
    };
    Late { section, second }
}

// ------------------------------------------------------ Group buildings ---

fn share(save: &IglooSave) -> Shells {
    economy::worth(save, SHARE_MINUTES, SHARE_LEAST)
}

struct Given {
    days: Vec<Point>,
    /// Days of putting everything aside.
    saved: u32,
    /// The igloo at the end of the day it was asked for.
    then: IglooSave,
}

/// One friend to `JUDGED_ON`, giving `shares` from day `on`: they buy nothing
/// until the purse holds them.
fn giver(me: usize, on: u32, shares: u32) -> Given {
    let kind = &FRIENDS[me];
    let friends = group::neighbours(me);
    let mut save = IglooSave::default();
    let (mut ages, mut owes) = (0, None);
    let mut out = Given {
        days: Vec::new(),
        saved: 0,
        then: IglooSave::default(),
    };
    for day in 1..=JUDGED_ON {
        if day == on && shares > 0 {
            owes = Some(share(&save).times(u64::from(shares)));
        }
        if let Some(today) = opens(me, day) {
            ages += 1;
            if owes.is_some_and(|o| save.shells >= o) {
                save.shells = save.shells.saturating_sub(owes.take().unwrap_or_default());
            }
            group::earn_day(&mut save, kind, &friends, ages, day, today, owes.is_none());
        }
        out.saved += u32::from(owes.is_some());
        out.days.push(point(&save, kind));
        if day == on {
            out.then = save.clone();
        }
    }
    out
}

/// How many days behind their own path without giving somebody is.
fn behind(base: &Given, given: &Given) -> String {
    let at = *given.days.last().expect("days");
    let ago = |f: fn(&Point) -> f64| {
        let first = base
            .days
            .iter()
            .position(|p| f(p) >= f(&at))
            .map_or(JUDGED_ON, |d| d as u32 + 1);
        JUDGED_ON - first
    };
    format!(
        "{} / {} / {}",
        ago(|p| f64::from(p.pages)),
        ago(|p| f64::from(p.levels)),
        ago(|p| p.work)
    )
}

/// Days until `GOALS` goals are full, one after another, from `GIVES_ON`, each
/// friend giving at most a share every `every` days they open Banada.
fn goal_days(every: u32, must_save: bool) -> Vec<Option<u32>> {
    let seen = &stakes::seen()[0];
    let mut next = [GIVES_ON; 12];
    if must_save {
        for (i, k) in FRIENDS.iter().enumerate() {
            next[i] += SHARE_MINUTES.div_ceil(day_minutes(k)) as u32;
        }
    }
    let (mut goal, mut full, mut given) = (0, 0, [0u32; 12]);
    let mut done = vec![None; GOALS as usize];
    for day in GIVES_ON..=seen.len() as u32 {
        let active = (0..12)
            .filter(|&i| {
                (day.saturating_sub(ACTIVE_DAYS)..day).any(|d| seen[d as usize].today[i].is_some())
            })
            .count() as u32;
        for i in 0..12 {
            let here = seen[day as usize - 1].today[i].is_some();
            if goal < GOALS && here && day >= next[i] && given[i] < MOST_EACH {
                given[i] += 1;
                full += 1;
                let saving = if must_save {
                    SHARE_MINUTES.div_ceil(day_minutes(&FRIENDS[i])) as u32
                } else {
                    0
                };
                next[i] = day + every.max(saving);
                if full >= NEEDS_EACH * active {
                    done[goal as usize] = Some(day - GIVES_ON + 1);
                    goal += 1;
                    (full, given) = (0, [0; 12]);
                }
            }
        }
    }
    done
}

fn buildings_section() -> Section {
    // One of each kind of player.
    let types = [
        (0usize, "Grinder"),
        (1, "Regular"),
        (4, "A few minutes a day"),
        (7, "Weekends"),
        (10, "Quick check"),
        (NEWCOMER, "Day 60 joiner"),
    ];
    const CASES: [(u32, u32); 5] = [
        (GIVES_ON, 0),
        (GIVES_ON, 1),
        (GIVES_ON, 5),
        (GIVES_ON, 10),
        (EARLY_ON, 5),
    ];
    let jobs: Vec<(usize, usize)> = (0..types.len())
        .flat_map(|t| (0..CASES.len()).map(move |c| (t, c)))
        .collect();
    let runs = spread(jobs, |&(t, c)| {
        let (on, shares) = CASES[c];
        // The day 60 joiner can't give before they are there.
        giver(types[t].0, on.max(FRIENDS[types[t].0].joins), shares)
    });
    let at = |t: usize, c: usize| &runs[t * CASES.len() + c];
    let mut cost = table(format!("Giving shares on day {GIVES_ON}: how many days behind on day {JUDGED_ON} (ledger pages / levels / village income)"), &["Player", "One share is this many days of their village work", "1 share", "5 shares", "10 shares", "Days saving up for 1 / 5 / 10", &format!("5 shares given early (day {EARLY_ON}, joiner day {JOINS})")], vec![]);
    for (t, &(me, name)) in types.iter().enumerate() {
        let worth = share(&at(t, 0).then);
        let day = bricks::minutes_of_work(&at(t, 0).then, day_minutes(&FRIENDS[me])).roughly();
        let days = if day > 0.0 {
            format!("{:.1}", worth.roughly() / day)
        } else {
            "no village".into()
        };
        cost.rows.push(vec![
            name.to_owned(),
            days,
            behind(at(t, 0), at(t, 1)),
            behind(at(t, 0), at(t, 2)),
            behind(at(t, 0), at(t, 3)),
            format!(
                "{} / {} / {}",
                at(t, 1).saved,
                at(t, 2).saved,
                at(t, 3).saved
            ),
            behind(at(t, 0), at(t, 4)),
        ]);
    }

    let mut fair = table(
        "Is a share the same weight for a new friend?",
        &[
            "Who",
            "One share in shells",
            "In days of their own village work",
        ],
        vec![],
    );
    let newcomer = &at(types.len() - 1, 0);
    let mut first = IglooSave::default();
    group::earn_day(
        &mut first,
        &FRIENDS[1],
        &group::neighbours(1),
        1,
        1,
        Today {
            won: false,
            place: 4,
        },
        true,
    );
    let day_90 = &at(1, 0).then;
    for (who, save, kind) in [
        ("A friend on their first day", &first, 1),
        ("Day 60 joiner, on day 90", &newcomer.then, NEWCOMER),
        ("Regular from day 1, on day 90", day_90, 1),
    ] {
        let day = bricks::minutes_of_work(save, day_minutes(&FRIENDS[kind])).roughly();
        let days = if day > 0.0 {
            format!("{:.1}", share(save).roughly() / day)
        } else {
            format!("no village yet: the flat {SHARE_LEAST}")
        };
        fair.rows
            .push(vec![who.to_owned(), share(save).short(), days]);
    }

    let mut goals = table(
        format!("Days to fill goals one after another, from day {GIVES_ON}"),
        &[
            "Each friend gives at most one share every",
            "Shells ready",
            "Goal 1",
            "Goal 2",
            "Goal 3",
        ],
        vec![],
    );
    let mut weekly = String::new();
    for every in [1u32, 3, 7] {
        for must_save in [false, true] {
            let done = goal_days(every, must_save);
            let cell =
                |d: &Option<u32>| d.map_or_else(|| "not in 90 days".into(), |d| d.to_string());
            if every == 3 && must_save {
                weekly = cell(&done[0]);
            }
            goals.rows.push(
                std::iter::once(format!("{every} days"))
                    .chain([if must_save {
                        "must save them up first"
                    } else {
                        "already in the purse"
                    }
                    .to_owned()])
                    .chain(done.iter().map(cell))
                    .collect(),
            );
        }
    }
    let regular = SHARE_MINUTES as f64 / day_minutes(&FRIENDS[1]) as f64;
    Section {
        id: "group-buildings",
        title: "Group buildings: what a share costs (idea, not in the app)".into(),
        lead: format!("A share is a day and a night of the giver's village work ({} hours of it), never under {SHARE_LEAST} shells. A goal needs {NEEDS_EACH} shares for each friend active in the last {ACTIVE_DAYS} days, at most {MOST_EACH} from one friend.", SHARE_MINUTES / 60),
        findings: vec![
            finding(Weight::Fine, format!("Every friend pays the same in their own time: for a daily regular one share is {regular:.1} days of village work, for a day-90 veteran and a late joiner alike.")),
            finding(Weight::Look, format!("With one share every 3 days at most, and saving up first, the first goal is full after {weekly} days.")),
        ],
        charts: vec![],
        tables: vec![cost, fair, goals],
    }
}

// ----------------------------------------------------------------- All ---

pub(super) fn sections() -> Vec<Section> {
    let late = late_sections();
    vec![late.section, late.second, buildings_section()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_shifts_add_only_what_they_say_and_a_share_is_a_day_of_work() {
        let kind = habits()[0].1;
        let mut save = IglooSave::default();
        save.bricks.crew[0] = 10;
        assert_eq!(share(&save), bricks::minutes_of_work(&save, SHARE_MINUTES));
        for (shifts, shells, hours) in [
            (Shifts::Income, true, false),
            (Shifts::Hours, false, true),
            (Shifts::Both, true, true),
        ] {
            let mut s = save.clone();
            extra_work(&mut s, &kind, shifts, 3);
            assert_eq!(
                (s.shells > save.shells, s.bricks.read_ms > 0),
                (shells, hours)
            );
        }
    }
}

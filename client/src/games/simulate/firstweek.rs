//! Brick by Brick's first week: a new friend with a sensible first-timer's
//! habits, followed closely. What they have at set moments, what is waiting at
//! each visit, and whether that buys something. Only Brick by Brick and what
//! Banada gives by itself: no other games, no cards, no shopping elsewhere.

use banada_core::shells::Shells;

use super::{
    date,
    group::crew_price,
    headline::Number,
    log10,
    measures::{chart, finding, table},
    midnight,
    players::{Does, Habit, Player, Scenario, Taste},
    report::{Section, Series, Shape, Weight},
};
use crate::games::{
    bricks::{self, Crew, Flurry, Memory, Ready, Tool},
    economy,
    save::IglooSave,
};

// ---------------------------------------------------------------- Limits ---

/// A visit with nothing to buy, more often than this in percent, is a "Look".
const CHECK_IN_EMPTY_PERCENT: f64 = 10.0;
/// A wait with nothing affordable in the first ten minutes, in seconds.
const FIRST_MINUTES_WAIT: u64 = 120;

/// Tapping in the first ten minutes: taps a second, for this many seconds of
/// every minute.
const TAPS_A_SECOND: u64 = 3;
const TAP_BURST: u64 = 30;
const FIRST_MINUTES: u64 = 600;
/// How long they are followed: past the month of visits, for the milestones.
const FOLLOWED: u32 = 60;
/// Day 1 is when Banada is first opened, at this hour.
const INSTALL_HOUR: u64 = 18;

static NEW_FRIEND: Habit = Habit {
    id: "new-friend",
    name: "A new friend",
    week: [true; 7],
    start: 1,
    away: None,
    sessions: &[],
    taps: 0,
    does: Does {
        bricks: true,
        hands: false,
        games: false,
        pulse: None,
        dues: false,
        igloo21: 0,
    },
    doing: &[],
    taste: Taste::Village,
};

/// When somebody looks: (hour, minutes), on the first day and every day after.
struct Way {
    id: &'static str,
    name: &'static str,
    first: &'static [(u64, u64)],
    daily: &'static [(u64, u64)],
}

const WAYS: [Way; 3] = [
    Way {
        id: "once",
        name: "One 10 minute look a day",
        first: &[(INSTALL_HOUR, 10)],
        daily: &[(INSTALL_HOUR, 10)],
    },
    Way {
        id: "thrice",
        name: "Three 5 minute looks a day",
        first: &[(INSTALL_HOUR, 5), (22, 5)],
        daily: &[(8, 5), (13, 5), (20, 5)],
    },
    Way {
        id: "evening",
        name: "An evening of 90 minutes",
        first: &[(INSTALL_HOUR, 90)],
        daily: &[(INSTALL_HOUR, 90)],
    },
];

/// What the friend has at one moment.
#[derive(Clone, Copy, Default)]
struct Have {
    purse: Shells,
    earned: Shells,
    a_minute: Shells,
    helpers: u32,
    kinds: u32,
    landmarks: u32,
    pages: u32,
}

fn have(save: &IglooSave, earned: Shells) -> Have {
    let b = &save.bricks;
    Have {
        purse: save.shells,
        earned,
        a_minute: bricks::base_rate(save),
        helpers: b.crew.iter().sum(),
        kinds: b.crew.iter().filter(|n| **n > 0).count() as u32,
        landmarks: b.standing(),
        pages: b.pages,
    }
}

/// One visit after the very first.
struct Visit {
    day: u32,
    hour: u64,
    /// The purse when they left, and what was waiting.
    left: Shells,
    haul: Shells,
    bought: u32,
    new: bool,
}

/// Seconds after the first opening at which the counter first showed each.
#[derive(Default)]
struct Firsts {
    purchase: Option<u64>,
    /// 1,000, a million, a billion: on the counter, and earned in all.
    counter: [Option<u64>; 3],
    earned: [Option<u64>; 3],
    thaw: Option<u64>,
}

const MARKS: [(u32, &str); 3] = [(3, "1,000"), (6, "1 million"), (9, "1 billion")];

/// What the friend has bought so far, to tell what is new.
#[derive(Default)]
struct Seen {
    crew: [bool; 6],
    doublings: [u32; 6],
    tools: [u32; 2],
}

struct Friend {
    p: Player,
    installed: u64,
    seen: Seen,
    firsts: Firsts,
    visits: Vec<Visit>,
    /// Seconds into the first visit of each purchase there.
    buys: Vec<u64>,
    /// The moments looked at, and what was there.
    at: [u64; 6],
    had: [Option<Have>; 6],
}

impl Friend {
    /// Note what they have if a moment has come while Banada is open.
    fn moments(&mut self) {
        for (had, &at) in self.had.iter_mut().zip(&self.at) {
            if had.is_none() && self.p.now >= at {
                *had = Some(have(&self.p.save, self.p.earned));
            }
        }
    }

    fn since(&self) -> u64 {
        self.p.now - self.installed
    }

    /// What the counter shows, noted before anything is spent.
    fn notice(&mut self) {
        let at = self.since();
        for (i, (power, _)) in MARKS.iter().enumerate() {
            if self.p.save.shells >= Shells::pow10(*power) {
                self.firsts.counter[i].get_or_insert(at);
            }
            if self.p.earned >= Shells::pow10(*power) {
                self.firsts.earned[i].get_or_insert(at);
            }
        }
    }

    /// Buy while anything is affordable: a ledger page, the Thaw, a landmark,
    /// a kind of helper they don't have, a tool, then the helper that pays
    /// back soonest. Returns how many things, and whether one was new.
    fn shop(&mut self) -> (u32, bool) {
        self.notice();
        let (mut bought, mut new) = (0u32, false);
        for _ in 0..10_000 {
            let save = &mut self.p.save;
            if bricks::page_ready(save) == Ready::Yes && bricks::sign_page(save) {
                (bought, new) = (bought + 1, true);
                continue;
            }
            if bricks::can_thaw(&save.bricks)
                && bricks::next(&save.bricks, &self.p.friends).is_none()
            {
                let memory = [Memory::LongNights, Memory::WarmMittens, Memory::EarlyRisers]
                    .into_iter()
                    .find(|m| bricks::memories(&save.bricks).any(|o| o == *m));
                let day = self.p.store.get().buddy.days;
                if let Some(gain) = memory.and_then(|m| bricks::thaw(&mut self.p.save, m, day)) {
                    self.p.gain(gain);
                    let at = self.since();
                    self.firsts.thaw.get_or_insert(at);
                    new = true;
                    continue;
                }
            }
            let first_time =
                bricks::next(&self.p.save.bricks, &self.p.friends).map(|(l, _)| match l {
                    bricks::Landmark::Guests => {
                        self.p.save.bricks.guests.len() as u32 >= self.p.save.bricks.guests_paid
                    }
                    _ => !self.p.save.bricks.paid.contains(&l),
                });
            if bricks::build(&mut self.p.save, &self.p.friends).is_some() {
                (bought, new) = (bought + 1, new || first_time == Some(true));
                continue;
            }
            if let Some(crew) = Crew::ALL.into_iter().rev().find(|c| {
                self.p.save.bricks.count(*c) == 0
                    && bricks::crew_shows(&self.p.save, *c)
                    && crew_price(&self.p.save, *c, 1) <= self.p.save.shells
            }) {
                new |= !self.seen.crew[crew as usize];
                if bricks::hire(&mut self.p.save, crew, 1, self.p.now) {
                    self.seen.crew[crew as usize] = true;
                    bought += 1;
                    continue;
                }
            }
            if let Some(tool) = Tool::ALL.into_iter().find(|t| {
                bricks::tool_price(&self.p.save, *t).is_some_and(|p| p <= self.p.save.shells)
            }) {
                if bricks::buy_tool(&mut self.p.save, tool) {
                    let level = self.p.save.bricks.level(tool);
                    new |= level > self.seen.tools[tool as usize];
                    self.seen.tools[tool as usize] = level.max(self.seen.tools[tool as usize]);
                    bought += 1;
                    continue;
                }
            }
            let Some((crew, k)) = best_crew(&mut self.p.save) else {
                break;
            };
            if !bricks::hire(&mut self.p.save, crew, k, self.p.now) {
                break;
            }
            let i = crew as usize;
            let doubled = bricks::doublings(self.p.save.bricks.crew[i]);
            new |= doubled > self.seen.doublings[i];
            self.seen.doublings[i] = self.seen.doublings[i].max(doubled);
            bought += k;
        }
        if bought > 0 {
            let at = self.since();
            self.firsts.purchase.get_or_insert(at);
        }
        (bought, new)
    }

    /// Banada in front for one visit of `minutes`. The first ten minutes of
    /// the first visit are tapped, second by second.
    fn visit(&mut self, day: u32, hour: u64, minutes: u64) {
        let first = day == 1 && hour == INSTALL_HOUR;
        self.p.day = day;
        self.p.now = midnight(day) + hour * 3600;
        let left = self.p.save.shells;
        let away = self.p.opening(&date(day));
        self.notice();
        let (bought, new) = self.shop();
        if !first {
            let haul = away.map_or(Shells::ZERO, |a| a.gain.made + a.gain.bonus);
            self.visits.push(Visit {
                day,
                hour,
                left,
                haul,
                bought,
                new,
            });
        } else if bought > 0 {
            self.buys.push(0);
        }
        let seconds = minutes * 60;
        let mut at = 0;
        if first {
            let stage = 0;
            let mut flurry = Flurry::default();
            while at < seconds.min(FIRST_MINUTES) {
                if at % 60 < TAP_BURST {
                    for k in 0..TAPS_A_SECOND {
                        if flurry.tap(
                            at * 1_000 + k * 1_000 / TAPS_A_SECOND,
                            bricks::flurry_ms(&self.p.save.bricks),
                        ) {
                            let gain = bricks::tap(&mut self.p.save, stage);
                            self.p.gain(gain);
                        }
                    }
                }
                let double = flurry.pass(1_000);
                let gain = bricks::work(&mut self.p.save, 1_000, double, 0);
                self.p.gain(gain);
                at += 1;
                self.p.now += 1;
                bricks::seen(&mut self.p.save.bricks, self.p.now);
                if self.shop().0 > 0 {
                    self.buys.push(at);
                }
                self.moments();
            }
        }
        while at < seconds {
            let step = (seconds - at).min(60);
            let gain = bricks::work(&mut self.p.save, step * 1_000, 0, 0);
            self.p.gain(gain);
            at += step;
            self.p.now += step;
            bricks::seen(&mut self.p.save.bricks, self.p.now);
            self.shop();
            self.moments();
        }
    }

    /// What they would see if they opened Banada at `when`, buying nothing.
    fn peek(&self, when: u64) -> Have {
        let mut save = self.p.save.clone();
        let mut earned = self.p.earned;
        let days = (when - midnight(1)) / super::DAY + 1;
        if days > u64::from(self.p.day) {
            earned += economy::opened(&mut save, self.p.days() + 1);
        }
        if let Some(away) = bricks::back(&mut save, when) {
            earned += away.gain.made + away.gain.bonus;
        }
        have(&save, earned)
    }
}

/// The helper, and how many (one, or up to the next doubling), that pays back
/// soonest of those the purse affords.
fn best_crew(save: &mut IglooSave) -> Option<(Crew, u32)> {
    let had = bricks::base_rate(save).roughly();
    let mut best: Option<(f64, Crew, u32)> = None;
    for crew in Crew::ALL {
        if !bricks::crew_shows(save, crew) {
            continue;
        }
        for k in [1, bricks::to_next_doubling(&save.bricks, crew)] {
            let price = crew_price(save, crew, k);
            if price > save.shells || price == Shells::MAX {
                continue;
            }
            save.bricks.crew[crew as usize] += k;
            let gain = bricks::base_rate(save).roughly() - had;
            save.bricks.crew[crew as usize] -= k;
            let back = price.roughly() / gain.max(f64::MIN_POSITIVE);
            if best.is_none_or(|b| back < b.0) {
                best = Some((back, crew, k));
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

/// The moments looked at, in the order of the tables.
const MOMENTS: [&str; 6] = [
    "10 minutes in",
    "1 hour in",
    "First night away (9 h)",
    "24 hours in",
    "3 days in",
    "7 days in",
];

struct Outcome {
    way: &'static Way,
    have: [Have; 6],
    visits: Vec<Visit>,
    firsts: Firsts,
    /// The longest wait with nothing affordable in the first ten minutes.
    wait: u64,
}

fn follow(way: &'static Way, days: u32) -> Outcome {
    let installed = midnight(1) + INSTALL_HOUR * 3600;
    let p = Player::new(&NEW_FRIEND, Taste::Village, Scenario::AS_IS);
    let first_ends = installed + way.first[0].1 * 60;
    let at = [
        installed + 600,
        installed + 3600,
        first_ends + 9 * 3600,
        installed + super::DAY,
        installed + 3 * super::DAY,
        installed + 7 * super::DAY,
    ];
    let mut f = Friend {
        p,
        installed,
        seen: Seen::default(),
        firsts: Firsts::default(),
        visits: Vec::new(),
        buys: Vec::new(),
        at,
        had: [None; 6],
    };
    for day in 1..=days {
        for &(hour, minutes) in if day == 1 { way.first } else { way.daily } {
            // Moments while Banada was closed, or just as it is opened again,
            // show what would be there on opening it.
            let opens = midnight(day) + hour * 3600;
            for (i, &when) in at.iter().enumerate() {
                if f.had[i].is_none() && when <= opens {
                    f.had[i] = Some(f.peek(when));
                }
            }
            f.visit(day, hour, minutes);
        }
    }
    let window = (way.first[0].1 * 60).min(FIRST_MINUTES);
    let mut moments = vec![0];
    moments.extend(f.buys.iter().copied().filter(|t| *t <= window));
    moments.push(window);
    let wait = moments.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0);
    Outcome {
        way,
        have: f.had.map(Option::unwrap_or_default),
        visits: f.visits,
        firsts: f.firsts,
        wait,
    }
}

/// A time after the first opening, in words.
fn after(seconds: Option<u64>) -> String {
    match seconds {
        None => format!("not in {FOLLOWED} days"),
        Some(0) => "at once".into(),
        Some(s) if s < 60 => format!("{s} seconds"),
        Some(s) if s < 3600 => format!("{} minutes", s / 60),
        Some(s) if s < super::DAY => format!("{:.1} hours", s as f64 / 3600.0),
        Some(s) => format!("{:.1} days", s as f64 / super::DAY as f64),
    }
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn middle_shells(mut v: Vec<Shells>) -> Shells {
    v.sort();
    v.get(v.len() / 2).copied().unwrap_or_default()
}

/// A multiple in words.
fn times(n: f64) -> String {
    match () {
        _ if n < 10.0 => format!("{n:.1} times"),
        _ if n < 1e6 => format!("{n:.0} times"),
        _ => "over a million times".into(),
    }
}

/// The visits of the first `days` days.
struct Window {
    count: usize,
    haul: Shells,
    times: f64,
    with_something: f64,
    with_new: f64,
    things: f64,
}

fn window(o: &Outcome, days: u32) -> Window {
    let v: Vec<&Visit> = o.visits.iter().filter(|v| v.day <= days).collect();
    let share = |n: usize| n as f64 * 100.0 / v.len().max(1) as f64;
    Window {
        count: v.len(),
        haul: middle_shells(v.iter().map(|v| v.haul).collect()),
        times: middle(
            v.iter()
                .filter(|v| !v.left.is_zero())
                .map(|v| v.haul.roughly() / v.left.roughly())
                .collect(),
        ),
        with_something: share(v.iter().filter(|v| v.bought > 0).count()),
        with_new: share(v.iter().filter(|v| v.new).count()),
        things: v.iter().map(|v| f64::from(v.bought)).sum::<f64>() / v.len().max(1) as f64,
    }
}

pub(super) fn section() -> (Section, Vec<Number>) {
    let done: Vec<Outcome> = std::thread::scope(|scope| {
        let running: Vec<_> = WAYS
            .iter()
            .map(|way| scope.spawn(move || follow(way, FOLLOWED)))
            .collect();
        running
            .into_iter()
            .map(|t| t.join().expect("a new friend"))
            .collect()
    });
    let mut findings = Vec::new();
    let mut numbers = Vec::new();
    let mut tables = Vec::new();

    for o in &done {
        let rows = MOMENTS.iter().zip(&o.have).map(|(when, h)| {
            vec![
                (*when).to_owned(),
                h.purse.short(),
                h.earned.short(),
                h.a_minute.short(),
                format!("{} ({} kinds)", h.helpers, h.kinds),
                h.landmarks.to_string(),
                h.pages.to_string(),
            ]
        });
        tables.push(table(
            format!("What they have: {}", o.way.name.to_lowercase()),
            &[
                "When",
                "Purse",
                "Earned so far",
                "A minute",
                "Helpers",
                "Landmarks",
                "Ledger pages",
            ],
            rows.collect(),
        ));
        for (i, (when, h)) in MOMENTS.iter().zip(&o.have).enumerate() {
            let name = o.way.name;
            let key = format!("first.{}.{i}", o.way.id);
            let label = |what: &str| {
                format!(
                    "New friend, {}, {}: {what}",
                    name.to_lowercase(),
                    when.to_lowercase()
                )
            };
            numbers.push(Number::shells(
                format!("{key}.purse"),
                label("purse"),
                h.purse,
            ));
            numbers.push(Number::shells(
                format!("{key}.earned"),
                label("earned so far"),
                h.earned,
            ));
            numbers.push(Number::shells(
                format!("{key}.rate"),
                label("income a minute"),
                h.a_minute,
            ));
            numbers.push(Number::amount(
                format!("{key}.helpers"),
                label("helpers"),
                f64::from(h.helpers),
                h.helpers.to_string(),
            ));
            numbers.push(Number::amount(
                format!("{key}.landmarks"),
                label("landmarks"),
                f64::from(h.landmarks),
                h.landmarks.to_string(),
            ));
            numbers.push(Number::amount(
                format!("{key}.pages"),
                label("ledger pages"),
                f64::from(h.pages),
                h.pages.to_string(),
            ));
        }
    }

    let mut rows = Vec::new();
    for o in &done {
        for days in [7, 30] {
            let w = window(o, days);
            rows.push(vec![
                o.way.name.into(),
                days.to_string(),
                w.count.to_string(),
                w.haul.short(),
                times(w.times),
                format!("{:.0}%", w.with_something),
                format!("{:.0}%", w.with_new),
                format!("{:.0}", w.things),
            ]);
            let key = format!("first.{}.visits{days}", o.way.id);
            let label = |what: &str| {
                format!(
                    "New friend, {}, first {days} days: {what}",
                    o.way.name.to_lowercase()
                )
            };
            numbers.push(Number::shells(
                format!("{key}.haul"),
                label("middle haul waiting"),
                w.haul,
            ));
            numbers.push(Number::amount(
                format!("{key}.times"),
                label("haul next to the purse left"),
                w.times,
                times(w.times),
            ));
            numbers.push(Number::amount(
                format!("{key}.something"),
                label("visits with something to buy"),
                w.with_something,
                format!("{:.0}%", w.with_something),
            ));
            numbers.push(Number::amount(
                format!("{key}.new"),
                label("visits with something of a new kind"),
                w.with_new,
                format!("{:.0}%", w.with_new),
            ));
            numbers.push(Number::amount(
                format!("{key}.things"),
                label("things bought a visit"),
                w.things,
                format!("{:.1}", w.things),
            ));
        }
    }
    tables.push(table(
        "Coming back: what is waiting, and what it buys",
        &[
            "Habit",
            "First days",
            "Visits",
            "Middle haul",
            "Next to the purse they left",
            "Something to buy",
            "Something of a new kind",
            "Things bought a visit",
        ],
        rows,
    ));

    let empty: Vec<Vec<String>> = done
        .iter()
        .flat_map(|o| {
            o.visits
                .iter()
                .filter(|v| v.day <= 30 && v.bought == 0)
                .map(|v| {
                    vec![
                        o.way.name.into(),
                        v.day.to_string(),
                        format!("{:02}:00", v.hour),
                        v.haul.short(),
                        v.left.short(),
                    ]
                })
        })
        .collect();
    let none = empty.is_empty();
    let shown = if none {
        vec![vec![
            "None".into(),
            "-".into(),
            "-".into(),
            "-".into(),
            "-".into(),
        ]]
    } else {
        empty
    };
    tables.push(table(
        "Visits with nothing to buy (first 30 days)",
        &["Habit", "Day", "Time", "What was waiting", "Purse left"],
        shown,
    ));

    let mut rows = Vec::new();
    for o in &done {
        let f = &o.firsts;
        let mut row = vec![o.way.name.to_owned(), after(f.purchase)];
        row.extend(f.counter.iter().map(|t| after(*t)));
        row.extend(f.earned.iter().map(|t| after(*t)));
        row.push(after(f.thaw));
        rows.push(row);
        let named = [
            ("purchase", "first purchase", f.purchase),
            ("thaw", "first Thaw", f.thaw),
        ]
        .into_iter()
        .map(|(k, w, t)| (k.to_owned(), w.to_owned(), t));
        let marks = MARKS.iter().enumerate().flat_map(|(i, (_, word))| {
            [
                (
                    format!("counter{i}"),
                    format!("{word} on the counter"),
                    f.counter[i],
                ),
                (
                    format!("earned{i}"),
                    format!("{word} earned in all"),
                    f.earned[i],
                ),
            ]
        });
        for (key, what, t) in named.chain(marks) {
            let minutes = t.map(|s| s as f64 / 60.0);
            let mut n = Number::amount(
                format!("first.{}.{key}", o.way.id),
                format!("New friend, {}: time to {what}", o.way.name.to_lowercase()),
                0.0,
                after(t),
            );
            n.value = minutes;
            numbers.push(n);
        }
    }
    let mut head = vec!["Habit".to_owned(), "First purchase".to_owned()];
    head.extend(MARKS.iter().map(|m| format!("{} on the counter", m.1)));
    head.extend(MARKS.iter().map(|m| format!("{} earned in all", m.1)));
    head.push("First Thaw".into());
    let head: Vec<&str> = head.iter().map(String::as_str).collect();
    tables.push(table(
        "How long until (from the first opening)",
        &head,
        rows,
    ));

    // What matters: empty visits, the first ten minutes, and the pull.
    let once = window(&done[0], 7);
    findings.push(finding(Weight::Fine, format!("Looking once a day in the first week, typically {} shells are waiting, {} what was left behind after shopping.", once.haul.short(), times(once.times))));
    for o in &done {
        let w = window(o, 30);
        let empty = 100.0 - w.with_something;
        if empty > CHECK_IN_EMPTY_PERCENT {
            findings.push(finding(
                Weight::Look,
                format!(
                    "{}: {empty:.0}% of visits in the first month have nothing to buy.",
                    o.way.name
                ),
            ));
        }
    }
    if !done
        .iter()
        .any(|o| 100.0 - window(o, 30).with_something > CHECK_IN_EMPTY_PERCENT)
    {
        findings.push(finding(
            Weight::Fine,
            "In the first month, nearly every visit has something to buy, whichever way they play.",
        ));
    }
    let waited = done.iter().map(|o| o.wait).max().unwrap_or(0);
    let words = format!(
        "In the first ten minutes, the longest wait with nothing to buy is {}.",
        after(Some(waited))
    );
    findings.push(finding(
        if waited > FIRST_MINUTES_WAIT {
            Weight::Look
        } else {
            Weight::Fine
        },
        words,
    ));
    for o in &done {
        numbers.push(Number::amount(
            format!("first.{}.wait", o.way.id),
            format!(
                "New friend, {}: longest wait in the first ten minutes (seconds)",
                o.way.name.to_lowercase()
            ),
            o.wait as f64,
            after(Some(o.wait)),
        ));
    }

    let series = done.iter().map(|o| Series {
        name: o.way.name.into(),
        points: o
            .visits
            .iter()
            .filter(|v| v.day <= 30)
            .map(|v| (f64::from(v.day) + v.hour as f64 / 24.0, log10(v.haul)))
            .collect(),
    });
    let note = "Each step up is ten times more. The dips in the three looks line are the short gaps between visits.";
    let section = Section {
        id: "first-week",
        title: "Brick by Brick: the first week".into(),
        lead: format!("A brand new friend: {} welcome shells and Mr. Walrus's tour and head start, then only Brick by Brick. They buy everything they can afford whenever they look, and tap {TAPS_A_SECOND} times a second in {TAP_BURST} second bursts for the first ten minutes. They first open Banada at {INSTALL_HOUR}:00.", economy::WELCOME),
        findings,
        charts: vec![chart("What was waiting at each visit", note, Shape::Line, "Day", "Shells", true, series.collect())],
        tables,
    };
    (section, numbers)
}

#[test]
fn a_new_friend_buys_at_once_and_comes_back_to_more() {
    let o = follow(&WAYS[0], 3);
    assert_eq!(o.firsts.purchase, Some(0));
    assert_eq!(o.visits.len(), 2);
    assert!(
        o.visits.iter().all(|v| v.haul > v.left),
        "coming back beats what was left"
    );
    assert!(o.have[0].helpers > 0 && o.have[3].earned > o.have[0].earned);
}

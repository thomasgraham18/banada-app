//! "What should friends play for?" The group of `group` plays the same pots,
//! with the same winners, and they are paid out under several rules. Only the
//! time stakes are in the app now (`economy::pot`), with a ceiling on winnings
//! alone of 4 hours or 400 shells; the rules here are its own models, to
//! compare. Then what each could be farmed for, a daily ceiling for the time
//! stakes, and Igloo 21 with bigger bets.

use std::sync::OnceLock;

use banada_core::{
    blackjack,
    odds::{by_the_book, twentyone_math, Move},
    pot,
    shells::Shells,
};

use super::{
    group::{self, Kind, Seen, FRIENDS, NEWCOMER, START},
    measures::{chart, finding, table},
    report::{Chart, Section, Series, Shape, Table, Weight},
    Rng,
};
use crate::games::{bricks, economy, save::IglooSave};

// ---------------------------------------------------------------- Limits ---

const DAYS: u32 = group::DAYS;
/// Tries of the group for the seatings, and how many of them are paid out
/// again in shells under each rule.
const SEEN_SEEDS: u64 = 4;
const PAID_SEEDS: u64 = 2;
/// The ideas' stakes, in the places of the app's 25, 50 and 100.
const SHARES: [u64; 3] = [1, 5, 20];
const MINUTES: [u64; 3] = [10, 60, 240];
/// Smaller time stakes, to see what the ceiling would have to be then.
const SMALL_MINUTES: [u64; 3] = [10, 30, 60];
/// Daily ceilings tried, in hours of one's own income.
const CEILINGS: [u64; 6] = [1, 2, 4, 8, 12, 24];
/// An honest friend may hit the ceiling on fewer than this share of play days.
const HIT_MOST_PERCENT: f64 = 5.0;
/// How long the farmer farms, and how far the honest twin is followed.
const FARM_DAYS: u32 = 90;
const TWIN_DAYS: u32 = 450;
/// Minutes a thrown game takes, and how long "all evening" is.
const GAME_MINUTES: [u64; 3] = [1, 2, 4];
const EVENING_HOURS: u64 = 4;
/// The veteran whose shells the farm is told in, and on which day.
const FARM_VETERAN: usize = 0;
const FARM_ON_DAY: u32 = 90;
/// "Only the first K games a day against the same friend pay in full."
const FIRST_GAMES: [usize; 3] = [1, 3, 5];
/// "Nothing from a village younger than N days, or under X% of the winner's."
const YOUNG_DAYS: [u32; 3] = [7, 14, 30];
const SMALL_PERCENT: [f64; 2] = [1.0, 10.0];
/// Days the "does it still matter" table looks at, and how far around them.
const LOOKS: [u32; 4] = [7, 30, 90, 180];
const AROUND: u32 = 14;
/// The friend in the middle: a regular who is there most evenings.
const MIDDLE_FRIEND: usize = 2;
/// Igloo 21 with big bets: hands drawn from the real table, friends tried,
/// and the bet as a part of the purse.
const POOL_HANDS: u32 = 400_000;
const WALKS: u32 = 4_000;
const BET_PART: f64 = 0.10;

// ------------------------------------------------------------- Seatings ---

/// The group's days, the same for everybody who asks.
pub(super) fn seen() -> &'static [Vec<Seen>] {
    static SEEN: OnceLock<Vec<Vec<Seen>>> = OnceLock::new();
    SEEN.get_or_init(|| spread((1..=SEEN_SEEDS).collect(), |&seed| group::seen(seed, DAYS)))
}

/// One thread for each of `jobs`.
pub(super) fn spread<J: Sync, T: Send>(jobs: Vec<J>, one: impl Fn(&J) -> T + Sync) -> Vec<T> {
    std::thread::scope(|scope| {
        let one = &one;
        let running: Vec<_> = jobs.iter().map(|j| scope.spawn(move || one(j))).collect();
        running
            .into_iter()
            .map(|t| t.join().expect("a job"))
            .collect()
    })
}

/// What a kind of friend's village works in a day of being opened: the time
/// Banada is open and the most it works while away.
pub(super) fn day_minutes(kind: &Kind) -> u64 {
    bricks::AWAY_CAP / 60 + kind.open
}

/// Shells a minute of the village's work.
pub(super) fn a_minute(save: &IglooSave) -> f64 {
    bricks::minutes_of_work(save, 1_000).roughly() / 1_000.0
}

/// Each seat's part of the pot, in hundredths of one stake. `split`: the
/// app's own rule (65 and 35 from four players); else the winner takes all.
fn parts(n: usize, places: &[Vec<usize>], split: bool) -> Vec<u32> {
    let mut of = vec![0; n];
    if split {
        for (seat, _, hundredths) in pot::pays(100, n, places) {
            of[seat] = hundredths;
        }
    } else if let Some(first) = places.iter().find(|p| !p.is_empty()) {
        for &seat in first {
            of[seat] = (100 * n / first.len()) as u32;
        }
    }
    of
}

fn tier(stake: u32) -> usize {
    pot::BUY_INS.iter().position(|s| *s == stake).unwrap_or(0)
}

// ----------------------------------------------------------------- Rules ---

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rule {
    NoPots,
    Flat,
    Share,
    /// Time stakes; winner takes all, or the app's split; a ceiling in hours.
    Time {
        split: bool,
        ceiling: Option<u64>,
    },
}

const WINNER: Rule = Rule::Time {
    split: false,
    ceiling: None,
};

/// One seat of one game, as it was paid.
struct Rec {
    day: u32,
    game: u32,
    who: usize,
    tier: usize,
    /// Shells back less shells put down.
    net: f64,
    /// Own shells a minute then, and the buddy's days.
    rate: f64,
    age: u32,
    /// Won the game, and had less in the purse than the stake.
    won: bool,
    short: bool,
}

#[derive(Clone, Copy, Default)]
struct Point {
    pages: u32,
    levels: u32,
    /// Shells the village makes in a day of being opened.
    work: f64,
}

struct World {
    recs: Vec<Rec>,
    /// Per friend, the end of each calendar day.
    days: Vec<[Point; 12]>,
    /// Shells the villages made, and shells pots made less shells they lost.
    village: f64,
    made: f64,
    /// Saves of everybody at the end of `FARM_ON_DAY`.
    at_farm: Vec<IglooSave>,
}

pub(super) fn levels_of(save: &IglooSave) -> u32 {
    save.rank.prestige() * (crate::games::levels::TOP - 1) + save.rank.level() - 1
}

fn replay(seen: &[Seen], rule: Rule) -> World {
    let mut saves: Vec<IglooSave> = vec![IglooSave::default(); 12];
    let mut ages = [0u32; 12];
    let friends: Vec<_> = (0..12).map(group::neighbours).collect();
    let mut world = World {
        recs: Vec::new(),
        days: Vec::new(),
        village: 0.0,
        made: 0.0,
        at_farm: Vec::new(),
    };
    let mut game = 0;
    for (day, seen) in (1..).zip(seen) {
        for (i, kind) in FRIENDS.iter().enumerate() {
            if let Some(today) = seen.today[i] {
                ages[i] += 1;
                group::earn_day(&mut saves[i], kind, &friends[i], ages[i], day, today, true);
                world.village += bricks::minutes_of_work(&saves[i], day_minutes(kind)).roughly();
            }
        }
        // Net winnings today, in own minutes.
        let mut up = [0.0f64; 12];
        for sat in seen.tables.iter().filter(|_| rule != Rule::NoPots) {
            game += 1;
            let n = sat.seats.len();
            let t = tier(sat.stake);
            let poorest = sat
                .seats
                .iter()
                .map(|&i| saves[i].total())
                .min()
                .unwrap_or_default();
            let stakes: Vec<Shells> = sat
                .seats
                .iter()
                .map(|&i| match rule {
                    Rule::Share => poorest.part(SHARES[t], 100),
                    Rule::Time { .. } => economy::worth(&saves[i], MINUTES[t], sat.stake),
                    Rule::Flat | Rule::NoPots => sat.stake.into(),
                })
                .collect();
            let of = parts(
                n,
                &sat.places,
                !matches!(rule, Rule::Time { split: false, .. }),
            );
            for (seat, &i) in sat.seats.iter().enumerate() {
                let (stake, of) = (stakes[seat], of[seat]);
                let save = &mut saves[i];
                let short = stake > save.shells;
                let paid = stake.min(save.shells);
                // A seat that is up gets back what it put down and the rest
                // of its own stake: with time stakes Mr. Walrus is the bank.
                let mut back = if of <= 100 {
                    paid.part(of.into(), 100)
                } else {
                    paid + stake.part(u64::from(of - 100), 100)
                };
                let rate = a_minute(save);
                if let Rule::Time {
                    ceiling: Some(hours),
                    ..
                } = rule
                {
                    let room = ((hours * 60) as f64 - up[i]).max(0.0) * rate;
                    let gain = back.roughly() - paid.roughly();
                    if rate > 0.0 && gain > room {
                        back = back.saturating_sub(Shells::from((gain - room) as u64));
                    }
                }
                let net = back.roughly() - paid.roughly();
                up[i] += if rate > 0.0 { net / rate } else { 0.0 };
                world.made += net;
                save.shells = save.shells.saturating_sub(paid) + back;
                world.recs.push(Rec {
                    day,
                    game,
                    who: i,
                    tier: t,
                    net,
                    rate,
                    age: ages[i],
                    won: of > 100,
                    short,
                });
            }
        }
        world.days.push(std::array::from_fn(|i| {
            let s = &saves[i];
            Point {
                pages: s.bricks.pages,
                levels: levels_of(s),
                work: bricks::minutes_of_work(s, day_minutes(&FRIENDS[i])).roughly(),
            }
        }));
        if day == FARM_ON_DAY {
            world.at_farm = saves.clone();
        }
    }
    world
}

// ------------------------------------------------------- Plain numbers ---

pub(super) fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Minutes of village work in plain words.
pub(super) fn span(minutes: f64) -> String {
    match () {
        _ if minutes == 0.0 => "0".into(),
        _ if minutes < 1.0 => "under 1 min".into(),
        _ if minutes < 120.0 => format!("{minutes:.0} min"),
        _ if minutes < 2_880.0 => format!("{:.1} h", minutes / 60.0),
        _ => format!("{} days", count(minutes / 1_440.0)),
    }
}

/// `times` the middle one of these losses, if there were any.
fn lost_span(lost: &[f64], times: f64) -> String {
    if lost.is_empty() {
        "no game".into()
    } else {
        span(middle(lost.to_vec()) * times)
    }
}

fn count(n: f64) -> String {
    if n < 10.0 {
        format!("{n:.1}")
    } else {
        Shells::from(n.min(1e18) as u64).short()
    }
}

// ------------------------------------------------------------ The rules ---

/// The veteran who plays most, a friend in the middle, and the one who joins
/// on day 60.
const THREE: [(usize, &str); 3] = [
    (FARM_VETERAN, "Veteran (grinder)"),
    (MIDDLE_FRIEND, "Middle friend"),
    (NEWCOMER, "Day 60 joiner"),
];

/// A friend's net for each day they sat at a pot: shells, and in own minutes.
fn by_day(world: &World, who: usize) -> Vec<(u32, f64, f64)> {
    let mut days: Vec<(u32, f64, f64)> = Vec::new();
    for r in world.recs.iter().filter(|r| r.who == who && r.rate > 0.0) {
        if days.last().is_none_or(|d| d.0 != r.day) {
            days.push((r.day, 0.0, 0.0));
        }
        let d = days.last_mut().expect("just put there");
        d.1 += r.net;
        d.2 += r.net / r.rate;
    }
    days
}

fn rules_section(worlds: &[Vec<World>], rules: &[(Rule, &str)]) -> Section {
    let mut costs = table(
        "What losing one game costs, in minutes of your own village's work (middle case)",
        &[
            "Rules",
            "Who",
            "Small table",
            "Middle table",
            "Big table",
            "Seats that could not cover the stake",
        ],
        vec![],
    );
    let mut days = table(
        "Pots against a day's village work, for each friend who sat down",
        &[
            "Rules",
            "Who",
            "Usual day: won or lost, of a day's work",
            "Worst day",
            "Worst day, of a day's work",
            "A session of 3 lost games, middle tables",
        ],
        vec![],
    );
    let mut matters = table(
        "Does a lost middle-size game still matter? Minutes of your own work",
        &["Rules", "Who", "Day 7", "Day 30", "Day 90", "Day 180"],
        vec![],
    );
    let mut flat_at_end = 0.0;
    for (w, (rule, name)) in rules.iter().enumerate() {
        if *rule == Rule::NoPots {
            continue;
        }
        let runs: Vec<&World> = worlds.iter().map(|s| &s[w]).collect();
        for (i, label) in THREE {
            let recs = || {
                runs.iter()
                    .flat_map(|r| &r.recs)
                    .filter(move |r| r.who == i && r.rate > 0.0)
            };
            let lost = |t: usize, from: u32, to: u32| -> Vec<f64> {
                recs()
                    .filter(|r| r.tier == t && r.net < 0.0 && r.day >= from && r.day <= to)
                    .map(|r| -r.net / r.rate)
                    .collect()
            };
            let short =
                recs().filter(|r| r.short).count() as f64 * 100.0 / recs().count().max(1) as f64;
            let mut row = vec![(*name).to_owned(), label.to_owned()];
            row.extend((0..3).map(|t| lost_span(&lost(t, 1, DAYS), 1.0)));
            row.push(format!("{short:.0}%"));
            costs.rows.push(row);

            let mut shares = Vec::new();
            let (mut worst, mut worst_share) = (0.0f64, 0.0f64);
            for r in &runs {
                for (day, shells, minutes) in by_day(r, i) {
                    let work = r.days[day as usize - 1][i].work.max(1.0);
                    shares.push(shells.abs() * 100.0 / work);
                    worst = worst.max(-minutes);
                    worst_share = worst_share.max(-shells * 100.0 / work);
                }
            }
            days.rows.push(vec![
                (*name).to_owned(),
                label.to_owned(),
                format!("{:.1}%", middle(shares)),
                span(worst),
                format!("{worst_share:.0}%"),
                lost_span(&lost(1, 1, DAYS), 3.0),
            ]);

            let mut row = vec![(*name).to_owned(), label.to_owned()];
            for day in LOOKS {
                let v = lost(1, day.saturating_sub(AROUND), day + AROUND);
                if *rule == Rule::Flat && i == FARM_VETERAN && day == LOOKS[2] {
                    flat_at_end = middle(v.clone());
                }
                row.push(lost_span(&v, 1.0));
            }
            matters.rows.push(row);
        }
    }
    let findings = vec![
        finding(if flat_at_end < 1.0 { Weight::Look } else { Weight::Fine }, format!("Today's stakes: by day {} a lost 50-shell game costs the veteran {} of village work.", LOOKS[2], span(flat_at_end))),
        finding(Weight::Fine, "Time stakes (idea, not in the app) keep the same weight on every day and for every friend, as long as the purse holds them."),
    ];
    Section {
        id: "stakes",
        title: "What should friends play for?".into(),
        lead: format!("The same {DAYS} days, the same tables and the same winners, paid five ways. Only the first is in the app. Small, middle and big tables are 25/50/100 shells today, {}/{}/{}% of the poorest purse, or {}/{}/{} minutes of each player's own village work. A day's work is what the village makes while open plus {} hours away.", SHARES[0], SHARES[1], SHARES[2], MINUTES[0], MINUTES[1], MINUTES[2], bricks::AWAY_CAP / 3600),
        findings,
        charts: vec![],
        tables: vec![costs, days, matters],
    }
}

// --------------------------------------------------------------- Ceiling ---

/// One honest friend's day at the tables: each game's gain or loss in own
/// minutes, and who they beat.
struct Evening {
    who: usize,
    games: Vec<(f64, Vec<usize>)>,
}

fn evenings(minutes: [u64; 3], split: bool) -> Vec<Evening> {
    let mut all = Vec::new();
    for seen in seen() {
        for day in seen {
            let mut at: [Vec<(f64, Vec<usize>)>; 12] = Default::default();
            for sat in &day.tables {
                let m = minutes[tier(sat.stake)] as f64;
                let of = parts(sat.seats.len(), &sat.places, split);
                for (seat, &i) in sat.seats.iter().enumerate() {
                    let others = sat
                        .seats
                        .iter()
                        .enumerate()
                        .filter(|&(o, _)| o != seat && of[o] < of[seat])
                        .map(|(_, &j)| j)
                        .collect();
                    at[i].push((m * (f64::from(of[seat]) - 100.0) / 100.0, others));
                }
            }
            all.extend(
                at.into_iter()
                    .enumerate()
                    .filter(|(_, g)| !g.is_empty())
                    .map(|(who, games)| Evening { who, games }),
            );
        }
    }
    all
}

/// The minutes a ceiling takes off one evening. `gross`: only winnings count
/// towards it; else a loss gives room back.
fn cut(e: &Evening, hours: u64, gross: bool) -> f64 {
    let ceiling = (hours * 60) as f64;
    let (mut up, mut cut) = (0.0f64, 0.0);
    for &(net, _) in &e.games {
        up += if gross { net.max(0.0) } else { net };
        if up > ceiling {
            cut += up - ceiling;
            up = ceiling;
        }
    }
    cut
}

struct Hits {
    /// Of play days, and of days that ended ahead, in percent.
    play: f64,
    winning: f64,
    largest: f64,
}

fn hits(all: &[Evening], hours: u64, gross: bool, who: impl Fn(usize) -> bool) -> Hits {
    let mine: Vec<&Evening> = all.iter().filter(|e| who(e.who)).collect();
    let cuts: Vec<f64> = mine.iter().map(|e| cut(e, hours, gross)).collect();
    let hit = cuts.iter().filter(|c| **c > 0.0).count() as f64;
    let ahead = mine
        .iter()
        .filter(|e| e.games.iter().map(|g| g.0).sum::<f64>() > 0.0)
        .count();
    let ahead_hit = mine
        .iter()
        .zip(&cuts)
        .filter(|(e, c)| **c > 0.0 && e.games.iter().map(|g| g.0).sum::<f64>() > 0.0)
        .count() as f64;
    Hits {
        play: hit * 100.0 / mine.len().max(1) as f64,
        winning: ahead_hit * 100.0 / ahead.max(1) as f64,
        largest: cuts.iter().fold(0.0, |a, b| a.max(*b)),
    }
}

/// The smallest ceiling honest friends hit on few enough of their play days.
fn smallest(all: &[Evening]) -> Option<u64> {
    CEILINGS
        .into_iter()
        .find(|&h| hits(all, h, false, |_| true).play < HIT_MOST_PERCENT)
}

/// The ceiling for the app's three table sizes (the largest tried if none
/// stays under the limit).
pub(super) fn ceiling() -> u64 {
    static CEILING: OnceLock<u64> = OnceLock::new();
    *CEILING
        .get_or_init(|| smallest(&evenings(MINUTES, false)).unwrap_or(CEILINGS[CEILINGS.len() - 1]))
}

/// A friend who is on every day, `bonus` hours of their own work coming in
/// from thrown games and spent as they spend everything.
fn farmer(me: usize, bonus: u64, days: u32) -> Vec<Point> {
    let kind = &FRIENDS[me];
    let friends = group::neighbours(me);
    let mut save = IglooSave::default();
    (1..=days)
        .map(|day| {
            let today = group::Today {
                won: day % 2 == 0,
                place: 1 + day as usize % 4,
            };
            group::earn_day(&mut save, kind, &friends, day, day, today, true);
            if bonus > 0 {
                let won = bricks::minutes_of_work(&save, bonus * 60);
                economy::earn(&mut save, won);
                group::shop(
                    &mut save,
                    &friends,
                    day,
                    START + u64::from(day - 1) * 86_400,
                    group::open_to(day),
                );
            }
            Point {
                pages: save.bricks.pages,
                levels: levels_of(&save),
                work: bricks::minutes_of_work(&save, day_minutes(kind)).roughly(),
            }
        })
        .collect()
}

/// How many days ahead of `twin` somebody is who has `has` on `day`.
fn ahead(twin: &[Point], day: u32, has: f64, of: fn(&Point) -> f64) -> String {
    match twin.iter().position(|p| of(p) >= has) {
        Some(at) => format!("{}", at as i64 + 1 - i64::from(day)),
        None => format!("over {}", twin.len() as u32 - day),
    }
}

fn number_name(n: f64) -> String {
    let steps = (n.max(1.0).log10() / 3.0) as u32;
    if steps == 0 {
        "under a thousand".into()
    } else {
        Shells::pow10(3 * steps)
            .words()
            .trim_start_matches("1 ")
            .to_owned()
    }
}

fn farmer_table() -> (Table, Chart, String) {
    let who = [(1usize, "Daily regular"), (FARM_VETERAN, "Grinder")];
    let jobs: Vec<(usize, u64)> = who
        .iter()
        .flat_map(|w| std::iter::once(0).chain(CEILINGS).map(move |c| (w.0, c)))
        .collect();
    let runs = spread(jobs, |&(me, hours)| {
        farmer(me, hours, if hours == 0 { TWIN_DAYS } else { FARM_DAYS })
    });
    let mut rows = Vec::new();
    let mut series = Vec::new();
    let mut said = String::new();
    let day = FARM_DAYS;
    for (w, &(_, name)) in who.iter().enumerate() {
        let mine = &runs[w * (CEILINGS.len() + 1)..][..CEILINGS.len() + 1];
        let twin = &mine[0];
        let mut points = Vec::new();
        for (c, hours) in CEILINGS.into_iter().enumerate() {
            let end = mine[c + 1][day as usize - 1];
            let levels = ahead(twin, day, f64::from(end.levels), |p| f64::from(p.levels));
            let pages = ahead(twin, day, f64::from(end.pages), |p| f64::from(p.pages));
            let work = ahead(twin, day, end.work, |p| p.work);
            let honest = twin[day as usize - 1];
            rows.push(vec![
                name.to_owned(),
                format!("{hours} h"),
                format!("{} against {}", end.pages, honest.pages),
                pages.clone(),
                format!("{} against {}", end.levels / 49, honest.levels / 49),
                levels.clone(),
                format!(
                    "{} against {}",
                    number_name(end.work),
                    number_name(honest.work)
                ),
                work.clone(),
            ]);
            points.push((
                hours as f64,
                levels
                    .trim_start_matches("over ")
                    .parse::<f64>()
                    .unwrap_or(0.0)
                    .max(0.0),
            ));
            if w == 0 && hours == ceiling() {
                said = format!("A daily regular who farms the whole {hours}-hour ceiling for {day} days ends {pages} days ahead in ledger pages, {levels} in levels and {work} in village income.");
            }
        }
        series.push(Series {
            name: name.into(),
            points,
        });
    }
    (
        table(format!("A farmer who hits the ceiling every day for {day} days, against the same friend not playing"), &["Friend", "Ceiling", "Ledger pages", "Days ahead in pages", "Prestiges", "Days ahead in levels", "A day's village work", "Days ahead in income"], rows),
        chart("How far ahead a farmer gets", "Days ahead in levels after 90 days.", Shape::Bars, "Ceiling, hours a day", "Days ahead", false, series),
        said,
    )
}

fn kind_of(i: usize) -> usize {
    match FRIENDS[i].skill {
        0..=40 => 0,
        41..=60 => 1,
        _ => 2,
    }
}

const SKILLS: [&str; 3] = [
    "Weaker players (skill 40 or less)",
    "Average players",
    "Strong players (over 60)",
];

fn ceiling_section(timed: &[&World]) -> Section {
    let all = evenings(MINUTES, false);
    let small = evenings(SMALL_MINUTES, false);
    let split = evenings(MINUTES, true);
    let pick = ceiling();
    let mut honest = table(
        "How often an honest friend hits the ceiling",
        &[
            "Ceiling",
            "Play days (all)",
            "Weaker",
            "Average",
            "Strong",
            "Winning days (all)",
            "Largest cut in one day",
        ],
        vec![],
    );
    let mut other = table(
        "Other shapes of the rule: share of honest play days that hit it",
        &[
            "Ceiling",
            "Net: losses give room back",
            "Gross: only wins count",
            "Net, with the 65/35 split",
            &format!(
                "Net, tables of {}/{}/{} min",
                SMALL_MINUTES[0], SMALL_MINUTES[1], SMALL_MINUTES[2]
            ),
        ],
        vec![],
    );
    for hours in CEILINGS {
        let every = hits(&all, hours, false, |_| true);
        let mut row = vec![format!("{hours} h"), format!("{:.1}%", every.play)];
        row.extend(
            (0..3).map(|k| format!("{:.1}%", hits(&all, hours, false, |i| kind_of(i) == k).play)),
        );
        row.extend([format!("{:.1}%", every.winning), span(every.largest)]);
        honest.rows.push(row);
        other.rows.push(
            std::iter::once(format!("{hours} h"))
                .chain(
                    [
                        (&all, false),
                        (&all, true),
                        (&split, false),
                        (&small, false),
                    ]
                    .map(|(a, gross)| format!("{:.1}%", hits(a, hours, gross, |_| true).play)),
                )
                .collect(),
        );
    }

    // "Only the first K games against the same friend pay."
    let mut first = table(
        "Only the first few games a day against the same friend pay",
        &[
            "Games that pay",
            "Honest winnings no longer paid",
            "Honest winning days cut",
            "Farmer's most a day with 1 spare account, big table",
            "With 5 spare accounts at one table",
        ],
        vec![],
    );
    for k in FIRST_GAMES {
        let (mut won, mut lost_pay, mut days, mut days_cut) = (0.0, 0.0, 0, 0);
        for e in &all {
            let mut met = [0usize; 12];
            let mut cut_today = false;
            let mut any = false;
            for (net, beaten) in &e.games {
                if *net > 0.0 {
                    any = true;
                    won += net;
                    let paid = beaten.iter().filter(|&&j| met[j] < k).count();
                    let part = net * (1.0 - paid as f64 / beaten.len().max(1) as f64);
                    lost_pay += part;
                    cut_today |= part > 0.0;
                }
                beaten.iter().for_each(|&j| met[j] += 1);
            }
            days += u32::from(any);
            days_cut += u32::from(cut_today);
        }
        let farm = |spares: u64| span((k as u64 * spares * MINUTES[2]) as f64);
        first.rows.push(vec![
            k.to_string(),
            format!("{:.1}%", lost_pay * 100.0 / f64::max(won, 1.0)),
            format!(
                "{:.1}%",
                f64::from(days_cut) * 100.0 / f64::from(days.max(1))
            ),
            farm(1),
            farm(5),
        ]);
    }

    // "Nothing from a young or tiny village."
    let mut young = table(
        "No pay for beating a young or a much smaller village: honest wins it would touch",
        &[
            "Rule",
            "Wins touched",
            "Of them on the day 60 joiner's stake",
        ],
        vec![],
    );
    let games: Vec<Vec<&Rec>> = timed
        .iter()
        .flat_map(|w| {
            w.recs
                .chunk_by(|a, b| a.game == b.game)
                .map(|g| g.iter().collect())
        })
        .collect();
    let mut blocked = |name: String, no: &dyn Fn(&Rec, &Rec) -> bool| {
        let (mut wins, mut touched, mut joiner) = (0, 0, 0);
        for g in &games {
            for w in g.iter().filter(|r| r.won) {
                wins += 1;
                let hit: Vec<_> = g.iter().filter(|l| !l.won && no(w, l)).collect();
                touched += u32::from(!hit.is_empty());
                joiner += u32::from(hit.iter().any(|l| l.who == NEWCOMER));
            }
        }
        let share = |n: u32| format!("{:.1}%", f64::from(n) * 100.0 / f64::from(wins.max(1)));
        young.rows.push(vec![name, share(touched), share(joiner)]);
    };
    for n in YOUNG_DAYS {
        blocked(format!("Loser's village under {n} days old"), &|_, l| {
            l.age < n
        });
    }
    for x in SMALL_PERCENT {
        blocked(
            format!("Loser's income under {x}% of the winner's"),
            &|w, l| l.rate < w.rate * x / 100.0,
        );
    }

    let (farm, farm_chart, said) = farmer_table();
    let at = hits(&all, pick, false, |_| true);
    let worst = (0..3)
        .map(|k| hits(&all, pick, false, |i| kind_of(i) == k).play)
        .fold(0.0, f64::max);
    let verdict = if at.play < HIT_MOST_PERCENT {
        let strict = CEILINGS
            .into_iter()
            .find(|&h| {
                (0..3).all(|k| hits(&all, h, false, |i| kind_of(i) == k).play < HIT_MOST_PERCENT)
            })
            .unwrap_or(pick);
        format!("The smallest ceiling honest friends hit on fewer than {HIT_MOST_PERCENT}% of play days is {pick} hours of their own income ({:.1}% overall, {worst:.1}% for the worst type). To stay under it for every type: {strict} hours.", at.play)
    } else {
        format!("No ceiling tried keeps honest friends under {HIT_MOST_PERCENT}% of play days: {pick} hours still stops {:.1}%.", at.play)
    };
    Section {
        id: "ceiling",
        title: "A daily ceiling for time stakes (compared; the app's is 4 hours of winnings)".into(),
        lead: "A limit on what one friend can win from pots in a day, counted in hours of their own village's work. Winner takes all unless a column says otherwise.".into(),
        findings: vec![finding(Weight::Look, verdict), finding(Weight::Look, said)],
        charts: vec![farm_chart],
        tables: vec![honest, farm, other, first, young],
    }
}

// -------------------------------------------------------------- The farm ---

fn farm_section(base: &World) -> Section {
    let veteran = &base.at_farm[FARM_VETERAN];
    let rate = a_minute(veteran).max(f64::MIN_POSITIVE);
    let day = day_minutes(&FRIENDS[FARM_VETERAN]);
    let regular = day_minutes(&FRIENDS[1]) as f64;
    let feeder = MIDDLE_FRIEND;
    let mut timed = table("Time stakes (idea): a veteran beating throwaway accounts, in hours of own income for each hour of play", &["Table", "Seats", "1 min a game", "2 min a game", "4 min a game", &format!("Shells an hour at 2 min, day {FARM_ON_DAY}"), "Most in a day if each spare account pays every stake out of its own village"], vec![]);
    let mut series = Vec::new();
    for m in MINUTES {
        let mut points = Vec::new();
        for seats in 2..=6u64 {
            let an_hour = |game: u64| ((seats - 1) * m) as f64 / game as f64;
            // A spare account earns its own minutes: a day of them buys that
            // many of its own stakes, and each is one of the veteran's.
            let paid = (seats - 1) * regular as u64 / m * m;
            let shells = economy::worth(veteran, ((seats - 1) * m) * 30, 0);
            timed.rows.push(vec![
                span(m as f64),
                seats.to_string(),
                format!("{:.0} h", an_hour(1)),
                format!("{:.0} h", an_hour(2)),
                format!("{:.0} h", an_hour(4)),
                shells.short(),
                span(paid as f64),
            ]);
            points.push((seats as f64, an_hour(2)));
        }
        series.push(Series {
            name: format!("{} table", span(m as f64)),
            points,
        });
    }

    // Shells rules: what an evening moves, in the veteran's minutes.
    let games = |g: u64| EVENING_HOURS * 60 / g;
    let friend_purse = base.at_farm[feeder].total().roughly();
    let spare = IglooSave {
        shells: 1_000u32.into(),
        ..IglooSave::default()
    };
    let mut other = table(format!("Today's stakes and share-of-purse stakes: {EVENING_HOURS} hours of thrown games, in the veteran's village work"), &["Who loses", "Seats", "Game length", "100 shells a game (the app)", "20% of the poorest (idea)"], vec![]);
    let mut flat_most = 0.0f64;
    for (name, purse) in [
        (
            "Throwaway accounts holding 1,000 shells",
            spare.total().roughly(),
        ),
        ("Real friends with a middle friend's purse", friend_purse),
    ] {
        for seats in [2u64, 6] {
            for g in GAME_MINUTES {
                let n = games(g);
                // Flat: each loser pays 100 while they have it.
                let flat = ((seats - 1) as f64 * (n as f64 * 100.0).min(purse)) / rate;
                // Share: a fifth of the poorest purse, which shrinks.
                let share =
                    (seats - 1) as f64 * purse * (1.0 - 0.8f64.powi(n.min(10_000) as i32)) / rate;
                flat_most = flat_most.max(flat);
                let both = |minutes: f64| {
                    format!(
                        "{} shells, {}",
                        Shells::from((minutes * rate) as u64).short(),
                        span(minutes)
                    )
                };
                other.rows.push(vec![
                    name.into(),
                    seats.to_string(),
                    format!("{g} min"),
                    both(flat),
                    both(share),
                ]);
            }
        }
    }
    let feed = table(
        format!("Two real friends, {EVENING_HOURS} hours of 2-minute games, time stakes (idea), before any ceiling"),
        &["How they play", "Middle table: one gains, in own village work", "The other loses, in own village work", "Together"],
        vec![
            vec!["One always loses, purse never runs short".into(), span((games(2) * MINUTES[1]) as f64), span((games(2) * MINUTES[1]) as f64), "0 minutes of work, but the shells are not the same number".into()],
            vec!["They take turns".into(), "0".into(), "0".into(), "0".into()],
        ],
    );
    // One game at a full big table, in minutes.
    let worst = 5.0 * MINUTES[2] as f64;
    Section {
        id: "farm",
        title: "Can pots be farmed?".into(),
        lead: format!("Honest village work is 1 hour of income an hour, about {} a day for the grinder and {} for a daily regular. Throwing games needs a second account or a friend who agrees. The veteran here is the grinder on day {FARM_ON_DAY}.", span(day as f64), span(regular)),
        findings: vec![
            finding(Weight::Look, format!("Time stakes with no ceiling and no check on the loser are a money machine: one game at a full 4-hour table can win {:.0} hours of income, {worst:.0} hours in an hour of 1-minute games.", worst / 60.0)),
            finding(Weight::Fine, format!("Today's flat stakes are nearly useless to farm by day {FARM_ON_DAY}: at most {} of the veteran's work in an evening.", span(flat_most))),
            finding(Weight::Look, format!("Even where the loser pays every stake out of their own village, one spare account is worth up to {} of income a day, a daily regular's whole day.", span(regular))),
        ],
        charts: vec![chart("Farming time stakes, 2 minutes a game", "Hours of own income for each hour of play.", Shape::Bars, "Seats", "Hours of income an hour", false, series)],
        tables: vec![timed, other, feed],
    }
}

// ---------------------------------------------------------------- Growth ---

fn growth_section(worlds: &[Vec<World>], rules: &[(Rule, &str)]) -> Section {
    let at = |rule: Rule| rules.iter().position(|r| r.0 == rule).expect("a world");
    let (none, win, split, capped) = (
        at(Rule::NoPots),
        at(WINNER),
        at(Rule::Time {
            split: true,
            ceiling: None,
        }),
        at(Rule::Time {
            split: false,
            ceiling: Some(ceiling()),
        }),
    );
    let mean = |v: Vec<f64>| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let mut types = table(
        format!(
            "Time stakes (idea): what {DAYS} days of pots did, against the same days with no pots"
        ),
        &[
            "Players",
            "Rule",
            "Won less lost, in days of own village work",
            "Levels at the end",
            "Ledger pages at the end",
            "Village income at the end",
        ],
        vec![],
    );
    let names = [
        (win, "Winner takes all".to_owned()),
        (split, "65/35 from four".to_owned()),
        (capped, format!("Winner takes all, {} h ceiling", ceiling())),
    ];
    for (k, skill) in SKILLS.iter().enumerate() {
        for (w, name) in &names {
            let (mut days, mut levels, mut pages, mut income) = (vec![], vec![], vec![], vec![]);
            for s in worlds {
                for i in (0..NEWCOMER + 1).filter(|&i| kind_of(i) == k) {
                    let minutes: f64 = s[*w]
                        .recs
                        .iter()
                        .filter(|r| r.who == i && r.rate > 0.0)
                        .map(|r| r.net / r.rate)
                        .sum();
                    days.push(minutes / day_minutes(&FRIENDS[i]) as f64);
                    let (a, b) = (
                        s[*w].days[DAYS as usize - 1][i],
                        s[none].days[DAYS as usize - 1][i],
                    );
                    levels.push(f64::from(a.levels) - f64::from(b.levels));
                    pages.push(f64::from(a.pages) - f64::from(b.pages));
                    income.push((a.work.max(1.0) / b.work.max(1.0)).log10());
                }
            }
            types.rows.push(vec![
                (*skill).into(),
                name.clone(),
                format!("{:+.1}", mean(days)),
                format!("{:+.1}", mean(levels)),
                format!("{:+.1}", mean(pages)),
                format!("{:.2} times", 10f64.powf(mean(income))),
            ]);
        }
    }
    let mut group_table = table(
        "The group as a whole",
        &[
            "Rule",
            "Minutes won less minutes lost, all friends",
            "Shells pots made (less destroyed), of all the village ever made",
            "Levels, all friends together",
        ],
        vec![],
    );
    let mut minutes_win = 0.0;
    let mut made_win = 0.0;
    for (w, name) in rules
        .iter()
        .enumerate()
        .filter(|(_, r)| r.0 != Rule::NoPots)
    {
        let minutes = mean(
            worlds
                .iter()
                .map(|s| {
                    s[w].recs
                        .iter()
                        .filter(|r| r.rate > 0.0)
                        .map(|r| r.net / r.rate)
                        .sum()
                })
                .collect(),
        );
        let made = mean(
            worlds
                .iter()
                .map(|s| s[w].made * 100.0 / s[w].village.max(1.0))
                .collect(),
        );
        let levels = mean(
            worlds
                .iter()
                .map(|s| {
                    s[w].days[DAYS as usize - 1]
                        .iter()
                        .map(|p| f64::from(p.levels))
                        .sum::<f64>()
                        - s[none].days[DAYS as usize - 1]
                            .iter()
                            .map(|p| f64::from(p.levels))
                            .sum::<f64>()
                })
                .collect(),
        );
        if w == win {
            (minutes_win, made_win) = (minutes, made);
        }
        group_table.rows.push(vec![
            name.1.to_owned(),
            format!("{:+.0}", minutes),
            format!("{made:+.2}%"),
            format!("{levels:+.0}"),
        ]);
    }
    let seats = || worlds.iter().flat_map(|s| &s[win].recs);
    let short = seats().filter(|r| r.short).count() as f64 * 100.0 / seats().count().max(1) as f64;
    Section {
        id: "stakes-growth",
        title: "Do time stakes make the group richer? (idea, not in the app)".into(),
        lead: format!("A winner gets as many of their own stakes as the losers lose of theirs, so minutes of work only stay the same if every loser can pay in full. {short:.1}% of seats could not, and Mr. Walrus paid the winner anyway. Shells are not kept the same either: a rich winner is paid more than a poor loser paid."),
        findings: vec![finding(Weight::Fine, format!("Winner takes all over {DAYS} days: {:+.0} minutes of work in all, and pots added {made_win:+.2}% to the shells the villages made. It moves time from weaker players to stronger ones.", minutes_win))],
        charts: vec![],
        tables: vec![types, group_table],
    }
}

// ------------------------------------------------------- Bigger Igloo 21 ---

/// A purse in small units, so a tenth of it can be bet at the real table.
struct BigBank {
    table: blackjack::Table,
    purse: u64,
}

impl blackjack::Bank for BigBank {
    fn table(&self) -> &blackjack::Table {
        &self.table
    }
    fn table_mut(&mut self) -> &mut blackjack::Table {
        &mut self.table
    }
    fn affords(&self, stake: blackjack::Stake) -> bool {
        matches!(stake, blackjack::Stake::Shells(n) if self.purse >= u64::from(n))
    }
    fn take(&mut self, stake: blackjack::Stake) {
        if let blackjack::Stake::Shells(n) = stake {
            self.purse -= u64::from(n);
        }
    }
    fn give(&mut self, stake: blackjack::Stake, times: u32) {
        if let blackjack::Stake::Shells(n) = stake {
            self.purse += u64::from(n) * u64::from(times);
        }
    }
    fn limits(&self) -> (u32, u32) {
        (1, u32::MAX)
    }
}

/// Hands of the real table played by the book: what each brought, in bets.
fn pool(hands: u32, rng: &mut Rng) -> Vec<f64> {
    const BET: u32 = 1_000;
    let mut bank = BigBank {
        table: blackjack::Table::default(),
        purse: 0,
    };
    (0..hands)
        .map(|_| {
            bank.purse = u64::from(BET) * 100;
            blackjack::deal(&mut bank, blackjack::Stake::Shells(BET), || rng.next())
                .expect("a bet");
            blackjack::decline(&mut bank);
            while let Some(round) = bank.table.round.as_ref().filter(|r| !r.over()) {
                let cards = &round.hands[round.active().expect("a hand")].cards;
                match by_the_book(
                    cards,
                    round.dealer[0],
                    blackjack::can_double(&bank),
                    blackjack::can_split(&bank),
                    blackjack::can_surrender(&bank),
                ) {
                    Move::Hit => blackjack::hit(&mut bank),
                    Move::Stand => blackjack::stand(&mut bank),
                    Move::Double => blackjack::double(&mut bank),
                    Move::Split => blackjack::split(&mut bank),
                    Move::Surrender => blackjack::surrender(&mut bank),
                }
            }
            bank.table.round.as_ref().map_or(0, |r| r.gain().shells) as f64 / f64::from(BET)
        })
        .collect()
}

/// `WALKS` friends playing `hands`: (end purses sorted, share that ever fell
/// to half), from a purse of `start`. `bet` says what goes down.
fn walks(
    pool: &[f64],
    hands: u32,
    start: f64,
    bet: impl Fn(f64) -> f64,
    rng: &mut Rng,
) -> (Vec<f64>, f64) {
    let mut fell = 0;
    let mut ends: Vec<f64> = (0..WALKS)
        .map(|_| {
            let mut purse = start;
            let mut low = start;
            for _ in 0..hands {
                purse += bet(purse) * pool[rng.below(pool.len() as u64) as usize];
                purse = purse.max(0.0);
                low = low.min(purse);
            }
            fell += u32::from(low <= start / 2.0);
            purse
        })
        .collect();
    ends.sort_by(f64::total_cmp);
    (ends, f64::from(fell) * 100.0 / f64::from(WALKS))
}

fn big_bets_section() -> Section {
    let pool = pool(POOL_HANDS, &mut Rng(2_100));
    let edge = pool.iter().sum::<f64>() * 100.0 / pool.len() as f64;
    let growth =
        pool.iter().map(|x| (1.0 + BET_PART * x).ln()).sum::<f64>() * 100.0 / pool.len() as f64;
    // A daily regular's day of village work, in hours.
    let day = day_minutes(&FRIENDS[1]) as f64 / 60.0;
    let mut rows = Vec::new();
    let mut rng = Rng(77);
    let mut series = Vec::new();
    let mut half_at_100 = 0.0;
    for (name, start_days, by_hour) in [
        ("10% of the purse", 1.0, false),
        ("One hour of income", 1.0, true),
        ("One hour of income", 7.0, true),
    ] {
        let start = start_days * day;
        let mut points = Vec::new();
        for hands in [100u32, 1_000] {
            let (ends, fell) = walks(
                &pool,
                hands,
                start,
                |p| if by_hour { p.min(1.0) } else { p * BET_PART },
                &mut rng,
            );
            let at = |part: f64| ends[((ends.len() - 1) as f64 * part) as usize] / day;
            let ends_below = ends.iter().filter(|e| **e <= start / 2.0).count() as f64 * 100.0
                / ends.len() as f64;
            if !by_hour && hands == 100 {
                half_at_100 = at(0.5) / start_days;
            }
            rows.push(vec![
                name.to_owned(),
                format!("{start_days:.0}"),
                hands.to_string(),
                format!("{:.2}", at(0.5)),
                format!("{:.2}", at(0.05)),
                format!("{:.2}", at(0.95)),
                format!("{ends_below:.0}%"),
                format!("{fell:.0}%"),
            ]);
            points.push((f64::from(hands), at(0.5) / start_days * 100.0));
        }
        series.push(Series {
            name: format!("{name}, start {start_days:.0} days"),
            points,
        });
    }
    Section {
        id: "big-bets",
        title: "Igloo 21 with bigger top bets (idea, not in the app)".into(),
        lead: format!("The real table and basic strategy: {POOL_HANDS} hands dealt, then {WALKS} friends for each line. A day of income is a daily regular's {day:.1} hours of village work. The app's top bet is an hour of village work, at least 200 shells."),
        findings: vec![
            finding(Weight::Fine, format!("The house keeps {:.2}% of every shell staked (the app's own exact figure), and {:.2}% of the first bet in the hands dealt here.", (1.0 - twentyone_math().back) * 100.0, -edge)),
            finding(Weight::Look, format!("Betting 10% of the purse every hand loses {:.2}% of it a hand in the long-run sense, so the middle player has {:.0}% left after 100 hands.", -growth, half_at_100 * 100.0)),
        ],
        charts: vec![chart("Middle purse left", "Percent of the starting purse.", Shape::Bars, "Hands", "Percent left", false, series)],
        tables: vec![table("Purse after playing, in days of village income", &["Top bet", "Start, days of income", "Hands", "Middle", "Unlucky (1 in 20)", "Lucky (1 in 20)", "Ends at half or less", "Ever fell to half"], rows)],
    }
}

// ----------------------------------------------------------------- All ---

pub(super) fn sections() -> Vec<Section> {
    let rules: [(Rule, &str); 6] = [
        (Rule::NoPots, "No pots"),
        (Rule::Flat, "Before: flat 25, 50, 100"),
        (Rule::Share, "Idea: 1, 5, 20% of the poorest"),
        (WINNER, "Idea: time stakes, winner takes all"),
        (
            Rule::Time {
                split: true,
                ceiling: None,
            },
            "Idea: time stakes, 65/35 from four",
        ),
        (
            Rule::Time {
                split: false,
                ceiling: Some(ceiling()),
            },
            "Idea: time stakes with the ceiling",
        ),
    ];
    let jobs: Vec<(usize, usize)> = (0..PAID_SEEDS as usize)
        .flat_map(|s| (0..rules.len()).map(move |r| (s, r)))
        .collect();
    let mut runs = spread(jobs, |&(s, r)| replay(&seen()[s], rules[r].0)).into_iter();
    let worlds: Vec<Vec<World>> = (0..PAID_SEEDS)
        .map(|_| runs.by_ref().take(rules.len()).collect())
        .collect();
    let timed: Vec<&World> = worlds.iter().map(|s| &s[3]).collect();
    vec![
        rules_section(&worlds, &rules),
        farm_section(&worlds[0][0]),
        ceiling_section(&timed),
        growth_section(&worlds, &rules),
        big_bets_section(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_stakes_move_minutes_and_a_ceiling_holds_them() {
        // Winner takes all: as many stakes come in as go out.
        assert_eq!(
            parts(4, &[vec![2], vec![0], vec![1], vec![3]], false),
            [0, 0, 400, 0]
        );
        assert_eq!(
            parts(4, &[vec![2], vec![0], vec![1], vec![3]], true),
            [140, 0, 260, 0]
        );
        let seen = group::seen(1, 6);
        for split in [false, true] {
            let world = replay(
                &seen,
                Rule::Time {
                    split,
                    ceiling: None,
                },
            );
            assert!(!world.recs.is_empty(), "they played");
        }
        let e = Evening {
            who: 0,
            games: vec![(240.0, vec![1]), (-60.0, vec![]), (240.0, vec![1])],
        };
        assert_eq!(
            (cut(&e, 4, false), cut(&e, 4, true), cut(&e, 24, true)),
            (180.0, 240.0, 0.0)
        );
        // The real table takes a bet the app's own limit would not.
        assert!(pool(200, &mut Rng(1)).iter().all(|x| x.abs() <= 8.0));
    }
}

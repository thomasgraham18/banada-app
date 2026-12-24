//! A group of friends for half a year: each earns by the app's own functions,
//! and in the evenings those who are on together play each other for shells
//! (`tables`). Besides the app's stakes, the same games are also paid out under
//! an idea that is NOT in the app: stakes as a part of the poorest purse.

use std::{cell::RefCell, collections::HashMap};

use banada_admin::gamenight::Book;
use banada_core::{
    buddy::{Buddy, Card, Friend, Stage},
    gamenight::{NightAsk, Rsvp},
    gamenight_result::{Finished, NightGame},
    holdem::Rng,
    pc::days_since_1970,
    pot,
    shells::Shells,
    village::Decor,
};
use banada_ui::Item;

use super::{
    report::{Chart, Finding, Section, Series, Shape, Table, Weight},
    tables::{self, below, chance, Sitter},
};
use crate::{
    games::{
        bricks::{self, Crew, Landmark, Memory, Ready, Tool},
        economy, levels, market,
        save::IglooSave,
        village,
    },
    services::settings::BuddySave,
    shell::{buddy::Opened, games::room::board::Village, Page},
};

pub(super) const DAYS: u32 = 180;
const SEEDS: u64 = 4;
/// 18:00 on 2027-01-01, a Friday, is in the first day.
pub(super) const START: u64 = 1_798_761_600;
const FIRST_DATE: &str = "2027-01-01";
const DAY: u64 = 86_400;
/// An investment is made when it pays for itself within this many minutes.
const PAYS_BACK: f64 = 10.0 * 24.0 * 60.0;
/// The app's stakes, then the idea's: percent of the poorest seated purse.
const IDEA: [u64; 3] = [1, 5, 20];
const WORLDS: usize = 1 + IDEA.len();
const GAMES_NAMES: [&str; WORLDS] = [
    "The app: 25, 50 or 100",
    "Idea: 1% of the poorest",
    "Idea: 5% of the poorest",
    "Idea: 20% of the poorest",
];
/// Minutes a pot game takes.
const IGLOO21_MINUTES: u64 = 10;
const HOLDEM_MINUTES: u64 = 25;
/// Of tables with a free choice, this many in a hundred play Hold'em.
const HOLDEM_PICKED: u32 = 30;

// Past these a finding says "look".
/// Days with pots that end behind, in percent.
const LOOK_NEGATIVE_PERCENT: u32 = 65;
/// One day's pot losses, in percent of the purse.
const LOOK_WORST_DAY_PERCENT: u32 = 50;
/// Friends who lose five or more pots in a row, in percent.
const LOOK_STREAK_PERCENT: u32 = 50;
/// Friend-evenings without the smallest buy-in, in percent.
const LOOK_BROKE_PERCENT: u32 = 5;
/// A veteran's purse over the newcomer's, at the end.
const LOOK_RICH_RATIO: f64 = 1_000.0;
/// Days the top of a board never changes.
const LOOK_STUCK_DAYS: u32 = 45;
/// A buy-in under this many millionths of the middle purse no longer matters.
const LOOK_STAKE_MILLIONTHS: f64 = 1_000.0;

/// One friend, as data.
#[derive(Clone, Copy)]
pub(super) struct Kind {
    pub(super) name: &'static str,
    /// How well they play, 0 to 100.
    pub(super) skill: u32,
    /// Opens Banada: percent of days.
    pub(super) opens: u32,
    /// On in the evening: percent of weekdays and of weekend days.
    pub(super) weekday: u32,
    pub(super) weekend: u32,
    /// How long an evening lasts, in minutes.
    pub(super) stays: (u64, u64),
    /// Joins a pot when asked: percent.
    pub(super) keen: u32,
    /// Minutes of the day the village works with Banada open.
    pub(super) open: u64,
    pub(super) taps: u32,
    /// The day they first open Banada.
    pub(super) joins: u32,
}

#[rustfmt::skip]
pub(super) const FRIENDS: [Kind; 12] = [
    Kind { name: "Grinder",       skill: 80, opens: 100, weekday: 90, weekend: 90, stays: (45, 60), keen: 70, open: 600, taps: 300, joins: 1 },
    Kind { name: "Regular Ana",   skill: 60, opens: 100, weekday: 70, weekend: 75, stays: (30, 60), keen: 60, open: 90,  taps: 100, joins: 1 },
    Kind { name: "Regular Ben",   skill: 50, opens: 100, weekday: 65, weekend: 70, stays: (30, 60), keen: 60, open: 90,  taps: 100, joins: 1 },
    Kind { name: "Regular Cas",   skill: 40, opens: 100, weekday: 65, weekend: 70, stays: (30, 60), keen: 50, open: 60,  taps: 60,  joins: 1 },
    Kind { name: "Quick Dee",     skill: 50, opens: 90,  weekday: 30, weekend: 40, stays: (20, 25), keen: 40, open: 10,  taps: 30,  joins: 1 },
    Kind { name: "Quick Eli",     skill: 30, opens: 90,  weekday: 30, weekend: 40, stays: (20, 25), keen: 40, open: 10,  taps: 30,  joins: 1 },
    Kind { name: "Quick Fay",     skill: 60, opens: 80,  weekday: 25, weekend: 40, stays: (20, 25), keen: 30, open: 10,  taps: 20,  joins: 1 },
    Kind { name: "Weekend Gus",   skill: 50, opens: 15,  weekday: 10, weekend: 85, stays: (45, 60), keen: 70, open: 180, taps: 150, joins: 1 },
    Kind { name: "Weekend Hal",   skill: 30, opens: 15,  weekday: 10, weekend: 85, stays: (45, 60), keen: 60, open: 120, taps: 80,  joins: 1 },
    Kind { name: "Card player",   skill: 90, opens: 95,  weekday: 75, weekend: 85, stays: (40, 60), keen: 95, open: 15,  taps: 10,  joins: 1 },
    Kind { name: "Checker",       skill: 20, opens: 100, weekday: 15, weekend: 20, stays: (20, 20), keen: 30, open: 2,   taps: 5,   joins: 1 },
    Kind { name: "Day 60 joiner", skill: 40, opens: 100, weekday: 70, weekend: 75, stays: (30, 60), keen: 60, open: 90,  taps: 100, joins: 60 },
];
pub(super) const NEWCOMER: usize = 11;

/// What the day brings one friend, drawn once so that every world's igloo
/// gets the same.
#[derive(Clone, Copy)]
pub(super) struct Today {
    pub(super) won: bool,
    pub(super) place: usize,
}

/// A pot game as it was seated and how it ended.
pub(super) struct Sat {
    pub(super) seats: Vec<usize>,
    /// The app's buy-in the table picked: 25, 50 or 100.
    pub(super) stake: u32,
    /// The seats (not friends) from the winner down.
    pub(super) places: tables::Places,
}

/// One day of the group: who opened Banada and with what luck, and the pots.
#[derive(Default)]
pub(super) struct Seen {
    pub(super) today: [Option<Today>; 12],
    pub(super) tables: Vec<Sat>,
}

/// The same seatings and results for anybody who wants to pay them out
/// another way (`stakes`): the app's way only is played.
pub(super) fn seen(seed: u64, days: u32) -> Vec<Seen> {
    run_group(seed, days, 1).seen
}

fn float(n: Shells) -> f64 {
    n.roughly()
}

fn power(n: Shells) -> f64 {
    float(n).max(1.0).log10()
}

/// The date of day `day` (from 1), and the week the stall is in.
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

fn weekend(day: u32) -> bool {
    // Day 1 is a Friday.
    matches!((day - 1) % 7, 1 | 2)
}

/// What a buddy of this many days has open, by the app's own rule.
pub(super) fn open_to(days: u32) -> Opened {
    let buddy = BuddySave {
        name: "Pal".into(),
        days,
        extra: days * 5,
        gradual: Some(true),
        ..BuddySave::default()
    };
    Opened::of(&buddy)
}

pub(super) fn neighbours(me: usize) -> Vec<Friend> {
    FRIENDS
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != me)
        .map(|(_, k)| {
            let name = k.name.to_owned();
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

thread_local! {
    /// The app's crew prices, remembered: by how many are there and how many
    /// more are asked for, which is all they depend on.
    static PRICES: RefCell<HashMap<(usize, u32, u32), Shells>> = RefCell::default();
}

pub(super) fn crew_price(save: &IglooSave, crew: Crew, k: u32) -> Shells {
    let key = (crew as usize, save.bricks.count(crew), k);
    PRICES.with_borrow_mut(|known| {
        *known
            .entry(key)
            .or_insert_with(|| bricks::crew_price_for(&save.bricks, crew, k))
    })
}

/// Crew and ledger pages, the best payback first, while one pays back.
pub(super) fn invest(save: &mut IglooSave, now: u64) {
    // Far more steps than a visit needs: only a guard.
    for _ in 0..200 {
        let had_rate = float(bricks::base_rate(save));
        // Minutes to pay back, and what: a crew and how many, or a page.
        let mut best: Option<(f64, Option<(Crew, u32)>)> = None;
        for crew in Crew::ALL {
            if !bricks::crew_shows(save, crew) {
                continue;
            }
            for k in [1, bricks::to_next_doubling(&save.bricks, crew)] {
                let price = crew_price(save, crew, k);
                if price > save.shells || price == Shells::MAX {
                    continue;
                }
                // What the village would make with them, then as it was.
                save.bricks.crew[crew as usize] += k;
                let gain = float(bricks::base_rate(save)) - had_rate;
                save.bricks.crew[crew as usize] -= k;
                let back = float(price) / gain;
                if gain > 0.0 && best.is_none_or(|b| back < b.0) {
                    best = Some((back, Some((crew, k))));
                }
            }
        }
        if bricks::page_ready(save) == Ready::Yes {
            save.bricks.pages += 1;
            let gain = float(bricks::base_rate(save)) - had_rate;
            save.bricks.pages -= 1;
            let back = float(bricks::page_price(&save.bricks)) / gain;
            if gain > 0.0 && best.is_none_or(|b| back < b.0) {
                best = Some((back, None));
            }
        }
        let bought = match best.filter(|b| b.0 < PAYS_BACK) {
            Some((_, Some((crew, k)))) => bricks::hire(save, crew, k, now),
            Some((_, None)) => bricks::sign_page(save),
            None => false,
        };
        if !bought {
            break;
        }
    }
}

/// Landmarks, tools, crew, then levels with a third of the purse.
pub(super) fn shop(save: &mut IglooSave, friends: &[Friend], day: u32, now: u64, open: Opened) {
    if open.has(Page::Bricks) {
        while let Some((_, price)) = bricks::next(&save.bricks, friends) {
            if save.shells < price.part(3, 2) || bricks::build(save, friends).is_none() {
                break;
            }
        }
        if bricks::can_thaw(&save.bricks) && bricks::next(&save.bricks, friends).is_none() {
            let memory = [Memory::LongNights, Memory::WarmMittens, Memory::EarlyRisers]
                .into_iter()
                .find(|m| bricks::memories(&save.bricks).any(|o| o == *m));
            if let Some(memory) = memory {
                bricks::thaw(save, memory, day);
            }
        }
        let most = save.shells.part(1, 20);
        for tool in Tool::ALL {
            if bricks::tool_price(save, tool).is_some_and(|p| p <= most) {
                bricks::buy_tool(save, tool);
            }
        }
        invest(save, now);
    }
    if open.has(Page::SnowMarket) {
        // One new thing when it costs a tenth of the purse or less.
        let (today, week) = date(day);
        let most = save.shells.part(1, 10);
        let item = Item::ALL.iter().copied().find(|i| {
            !save.owned.contains(i)
                && Shells::from(market::price(*i)) <= most
                && market::on_the_stall(*i, week, &today)
        });
        if let Some(item) = item {
            market::buy(save, item, week, &today);
        } else if let Some(thing) = Decor::ALL
            .iter()
            .copied()
            .find(|d| !save.village.owned.contains(d) && Shells::from(village::price(*d)) <= most)
        {
            village::buy(save, thing, week);
        }
    }
    if open.has(Page::Levels) {
        let mut budget = save.shells.part(1, 3);
        loop {
            if levels::prestige(save) {
                continue;
            }
            let mut within = save.clone();
            within.shells = budget;
            let k = levels::most(&within);
            let Some(price) = levels::price_for(save, k).filter(|_| k > 0) else {
                break;
            };
            if !levels::buy(save, k) {
                break;
            }
            budget = budget.saturating_sub(price);
        }
    }
}

/// One day's opening of Banada, from the evening_purse to before the evening.
/// `shops`: false for somebody who puts everything aside that day.
pub(super) fn earn_day(
    save: &mut IglooSave,
    kind: &Kind,
    friends: &[Friend],
    days: u32,
    day: u32,
    today: Today,
    shops: bool,
) {
    let now = START - 10 * 3600 + u64::from(day - 1) * DAY;
    let open = open_to(days);
    economy::opened(save, days);
    let hut = save.bricks.has(Landmark::Hut);
    economy::hut_sardine(save, hut);
    bricks::head_start(save, now);
    bricks::back(save, now);
    economy::hands(save, day);
    let stage = Stage::of(days, days * 5);
    economy::grew_up(save, stage);
    if kind.open >= 10 {
        economy::solo_game(save, u64::from(day), today.won);
        if open.solo_holdem() {
            economy::holdem::solo_prize(save, today.place);
        }
    }
    if open.has(Page::Bricks) {
        for _ in 0..kind.taps {
            bricks::tap(save, stage as u32);
        }
        if shops {
            shop(save, friends, day, now, open);
        }
        // In two goes, shopping after each.
        for half in 1..=2 {
            bricks::work(save, kind.open * 60_000 / 2, 0, 0);
            let at = now + half * kind.open * 60 / 2;
            bricks::seen(&mut save.bricks, at);
            if shops {
                shop(save, friends, day, at, open);
            }
        }
    } else {
        if shops {
            shop(save, friends, day, now, open);
        }
    }
    economy::walrus(save);
}

/// One friend in one seed.
struct Person {
    saves: [IglooSave; WORLDS],
    days: u32,
    friends: Vec<Friend>,
    /// Per world: pot shells won less lost, ever and today.
    net: [f64; WORLDS],
    today_net: [f64; WORLDS],
    evening_purse: [Shells; WORLDS],
    played: [bool; WORLDS],
    play_days: [u32; WORLDS],
    behind_days: [u32; WORLDS],
    worst_percent: [f64; WORLDS],
    streak: [u32; WORLDS],
    longest: [u32; WORLDS],
    won: f64,
    lost: f64,
    pots: u32,
}

/// What one seed came to.
struct Run {
    people: Vec<Person>,
    /// Each day: every friend's purse in every world (`None`: not here yet).
    purses: Vec<[[Option<Shells>; 12]; WORLDS]>,
    /// Each day: what every friend's village makes a minute.
    rates: Vec<[Option<Shells>; 12]>,
    pots: [u32; 2],
    dues: u32,
    nights: u32,
    /// Friend-days here, without the smallest buy-in, and helped by the Walrus.
    here: u32,
    broke: u32,
    walrus: u32,
    /// Per board: ranks passed a week, and the longest one top stayed.
    swaps: [f64; 3],
    stuck: [u32; 3],
    broken: Vec<String>,
    /// How many of the worlds are played (the app's way is the first).
    worlds: usize,
    seen: Vec<Seen>,
}

/// Settle one table that has sat down: the app's way in world 0, the idea's
/// stakes in the others.
fn play(
    run: &mut Run,
    seats: &[usize],
    holdem: bool,
    stake: u32,
    id: u64,
    now: u64,
    rng: &mut Rng,
) {
    let sitters: Vec<Sitter> = seats
        .iter()
        .map(|&i| Sitter {
            key: FRIENDS[i].name.to_owned(),
            skill: FRIENDS[i].skill,
        })
        .collect();
    let before: Vec<Shells> = seats
        .iter()
        .map(|&i| run.people[i].saves[0].total())
        .collect();
    let poorest: Vec<Shells> = (1..WORLDS)
        .map(|w| {
            seats
                .iter()
                .map(|&i| run.people[i].saves[w].total())
                .min()
                .unwrap_or_default()
        })
        .collect();
    let mut chosen: Vec<(usize, &mut Person)> = run
        .people
        .iter_mut()
        .enumerate()
        .filter(|(i, _)| seats.contains(i))
        .collect();
    chosen.sort_by_key(|(i, _)| seats.iter().position(|s| s == i));
    let mut saves: Vec<&mut IglooSave> = chosen.iter_mut().map(|(_, p)| &mut p.saves[0]).collect();
    // Each friend's own bet and room under today's limit, as they sit down.
    let own: Vec<(Shells, Shells, Shells)> = saves
        .iter()
        .map(|s| {
            (
                economy::pot::price(s, stake),
                economy::pot::terms(s, stake).0,
                economy::pot::room_left(s),
            )
        })
        .collect();
    let (pays, places) = tables::pot_game(holdem, &sitters, &mut saves, stake, id, now, rng);
    drop(chosen);
    if let Some(seen) = run.seen.last_mut() {
        seen.tables.push(Sat {
            seats: seats.to_vec(),
            stake,
            places: places.clone(),
        });
    }

    // The site's chips come out even, and each friend's purse moves by their
    // own bet and winnings, inside the day's limit.
    let n = seats.len();
    if pays.iter().sum::<u32>() != stake * n as u32 {
        run.broken.push(format!(
            "game {id}: {n} paid {stake} each and got {pays:?} back"
        ));
    }
    let after: Vec<Shells> = seats
        .iter()
        .map(|&i| run.people[i].saves[0].total())
        .collect();
    let mut back = Vec::with_capacity(n);
    for (seat, &(bet, unit, room)) in own.iter().enumerate() {
        let full = if bet.is_zero() {
            Shells::ZERO
        } else {
            banada_core::blackjack::in_shells(pays[seat].into(), unit)
        };
        let paid = if full > bet {
            bet + full.saturating_sub(bet).min(room)
        } else {
            full
        };
        let want = (before[seat] + paid).checked_sub(bet);
        if want != Some(after[seat]) {
            run.broken.push(format!(
                "game {id}: a friend who had {} bet {bet}, was due {paid} and has {}",
                before[seat], after[seat]
            ));
        }
        back.push((bet.roughly(), paid.roughly()));
    }
    run.pots[usize::from(holdem)] += 1;

    let note = |p: &mut Person, world: usize, staked: f64, back: f64| {
        let net = back - staked;
        p.net[world] += net;
        p.today_net[world] += net;
        p.played[world] = true;
        p.streak[world] = if back < staked {
            p.streak[world] + 1
        } else {
            0
        };
        p.longest[world] = p.longest[world].max(p.streak[world]);
    };
    for (seat, &i) in seats.iter().enumerate() {
        let p = &mut run.people[i];
        let (bet, paid) = back[seat];
        note(p, 0, bet, paid);
        p.pots += 1;
        let net = paid - bet;
        if net > 0.0 {
            p.won += net;
        } else {
            p.lost -= net;
        }
    }
    // The idea: the same result, paid by the pot's own rule on a buy-in of
    // 100, then taken as parts of the stake.
    let parts = pot::pays(100, n, &places);
    for (w, percent) in IDEA.iter().enumerate().take(run.worlds - 1) {
        let world = w + 1;
        let stake = poorest[w].part(*percent, 100);
        let mut left = stake.times(n as u64);
        let mut back = vec![Shells::ZERO; n];
        for &(seat, _, of_100) in &parts {
            back[seat] = stake.part(u64::from(of_100), 100);
            left = left.saturating_sub(back[seat]);
        }
        // What rounding left is the winner's.
        if let Some(&(first, ..)) = parts.first() {
            back[first] += left;
        }
        for (seat, &i) in seats.iter().enumerate() {
            let p = &mut run.people[i];
            assert!(p.saves[world].shells.pay(stake), "the poorest can pay it");
            p.saves[world].shells += back[seat];
            note(p, world, float(stake), float(back[seat]));
        }
    }
}

/// The evening: who is on when, and the tables that form.
fn evening(
    run: &mut Run,
    day: u32,
    on: &[(usize, u64, u64)],
    next_id: &mut u64,
    rng: &mut Rng,
    hopes: &mut [u32; 12],
) {
    let six = START + u64::from(day - 1) * DAY;
    // Busy until this minute of the evening.
    let mut busy = [0u64; 12];
    for minute in (0..360).step_by(5) {
        let free: Vec<usize> = on
            .iter()
            .filter(|&&(i, from, to)| {
                from <= minute && busy[i] <= minute && minute + IGLOO21_MINUTES <= to
            })
            .map(|&(i, ..)| i)
            .collect();
        if free.len() < 2 {
            continue;
        }
        // Who wants to, asked again only for those still free. Wanting wanes
        // with each game of the evening.
        let mut want: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&i| chance(rng, hopes[i]))
            .collect();
        if want.len() < 2 {
            continue;
        }
        let host = below(rng, want.len() as u64) as usize;
        want.swap(0, host);
        let stake = pot::BUY_INS[below(rng, pot::BUY_INS.len() as u64) as usize];
        let holdem_fits = on
            .iter()
            .filter(|&&(i, _, to)| want.contains(&i) && minute + HOLDEM_MINUTES <= to)
            .count()
            == want.len();
        let holdem = holdem_fits && (want.len() > 5 || chance(rng, HOLDEM_PICKED));
        want.truncate(if holdem { 6 } else { 5 });
        // Sitting takes the buy-in, and the app's own say.
        let seated: Vec<usize> = want
            .iter()
            .copied()
            .filter(|&i| economy::pot::can_pay(&run.people[i].saves[0], stake))
            .collect();
        if seated.len() < 2 {
            continue;
        }
        *next_id += 1;
        play(
            run,
            &seated,
            holdem,
            stake,
            *next_id,
            six + minute * 60,
            rng,
        );
        for &i in &seated {
            busy[i] = minute
                + if holdem {
                    HOLDEM_MINUTES
                } else {
                    IGLOO21_MINUTES
                };
            hopes[i] = hopes[i] * 2 / 5;
        }
    }
}

fn site_day(at: u64) -> u64 {
    at / DAY
}

/// The site pays out what it owes each friend: `economy::room_due`, then `Got`.
fn collect(run: &mut Run, book: &mut Book, now: u64) {
    for (i, p) in run.people.iter_mut().enumerate() {
        if p.days == 0 {
            continue;
        }
        let key = FRIENDS[i].name;
        let (state, _) = book.state(key, "pc", now, str::to_owned);
        if state.dues.is_empty() {
            continue;
        }
        for save in &mut p.saves {
            for due in &state.dues {
                economy::room_due(save, due);
            }
        }
        run.dues += state.dues.len() as u32;
        let got = state.dues.iter().map(|d| d.id).collect();
        book.ask(key, NightAsk::Got { dues: got }, now, site_day);
    }
}

fn finished(players: &[usize], game: NightGame, started: u64, rng: &mut Rng) -> Finished {
    // Skill counts, luck too.
    let winner = players
        .iter()
        .copied()
        .map(|i| (u64::from(FRIENDS[i].skill) + below(rng, 100), i))
        .max()
        .map_or(0, |w| w.1);
    let names = players
        .iter()
        .map(|&i| FRIENDS[i].name.to_owned())
        .collect();
    Finished {
        game,
        started,
        ended: started + 900,
        players: names,
        winners: vec![FRIENDS[winner].name.to_owned()],
        moment: None,
        pot: false,
    }
}

/// Saturday's Game Night, by the site's own book.
fn game_night(run: &mut Run, book: &mut Book, day: u32, on: &[(usize, u64, u64)], rng: &mut Rng) {
    let seated: Vec<usize> = on.iter().map(|o| o.0).collect();
    if seated.len() < 2 {
        return;
    }
    let at = START + u64::from(day - 1) * DAY + 2 * 3600;
    let called = at - 3600;
    let key = |i: usize| FRIENDS[i].name;
    if !book.ask(key(seated[0]), NightAsk::Call { at }, called, site_day) {
        return;
    }
    for &i in &seated {
        book.ask(
            key(i),
            NightAsk::Rsvp { answer: Rsvp::In },
            called + 60,
            site_day,
        );
    }
    for &i in &seated {
        book.ask(key(i), NightAsk::Seat, at + 30, site_day);
        book.ask(
            key(i),
            NightAsk::Vote {
                games: vec![NightGame::Holdem],
            },
            at + 40,
            site_day,
        );
    }
    book.tick(at + 60, |_| Some((2, 12)), site_day, &mut |n| {
        below(rng, u64::from(n)) as u32
    });
    let done = finished(&seated, NightGame::Holdem, at + 120, rng);
    book.report(&done, false, at + 1_100, site_day);
    run.nights += 1;
    collect(run, book, at + 1_200);
}

/// The boards' places: who is above whom, by the app's own order.
fn above(run: &Run, board: Village, i: usize, j: usize) -> std::cmp::Ordering {
    let score = |i: usize| board.score(&levels::standing(&run.people[i].saves[0]));
    score(i).cmp(&score(j))
}

fn simulate(seed: u64, days: u32) -> Run {
    run_group(seed, days, WORLDS)
}

fn run_group(seed: u64, days: u32, worlds: usize) -> Run {
    let mut rng = Rng::new(seed);
    let people = (0..12)
        .map(|i| Person {
            saves: Default::default(),
            days: 0,
            friends: neighbours(i),
            net: [0.0; WORLDS],
            today_net: [0.0; WORLDS],
            evening_purse: Default::default(),
            played: [false; WORLDS],
            play_days: [0; WORLDS],
            behind_days: [0; WORLDS],
            worst_percent: [0.0; WORLDS],
            streak: [0; WORLDS],
            longest: [0; WORLDS],
            won: 0.0,
            lost: 0.0,
            pots: 0,
        })
        .collect();
    let mut run = Run {
        people,
        purses: Vec::new(),
        rates: Vec::new(),
        pots: [0; 2],
        dues: 0,
        nights: 0,
        here: 0,
        broke: 0,
        walrus: 0,
        swaps: [0.0; 3],
        stuck: [0; 3],
        broken: Vec::new(),
        worlds,
        seen: Vec::new(),
    };
    let mut book = Book::default();
    let mut next_id = 0;
    let mut orders: Option<Vec<[[std::cmp::Ordering; 12]; 12]>> = None;
    let mut tops: [(usize, u32); 3] = [(0, 0); 3];
    let mut weeks = 0;
    for day in 1..=days {
        let mut on = Vec::new();
        run.seen.push(Seen::default());
        for (i, kind) in FRIENDS.iter().enumerate() {
            if day < kind.joins {
                continue;
            }
            let here = if weekend(day) {
                kind.weekend
            } else {
                kind.weekday
            };
            let comes = chance(&mut rng, here);
            let stays = kind.stays.0 + below(&mut rng, kind.stays.1 - kind.stays.0 + 1);
            let from = below(&mut rng, 360 - stays + 1);
            let opens = comes || chance(&mut rng, kind.opens) || day == kind.joins;
            let today = Today {
                won: chance(&mut rng, kind.skill),
                place: 1 + below(&mut rng, 4) as usize,
            };
            if !opens {
                continue;
            }
            let p = &mut run.people[i];
            p.days += 1;
            let (days, friends) = (p.days, std::mem::take(&mut p.friends));
            if let Some(seen) = run.seen.last_mut() {
                seen.today[i] = Some(today);
            }
            for save in p.saves.iter_mut().take(run.worlds) {
                earn_day(save, kind, &friends, days, day, today, true);
            }
            p.friends = friends;
            run.walrus += u32::from(p.saves[0].today.walrus);
            if comes {
                on.push((i, from, from + stays));
            }
        }
        if weekend(day) && (day - 1) % 7 == 1 {
            game_night(&mut run, &mut book, day, &on, &mut rng);
        }
        for p in &mut run.people {
            p.evening_purse = std::array::from_fn(|w| p.saves[w].total());
            (p.today_net, p.played) = ([0.0; WORLDS], [false; WORLDS]);
            if p.days > 0 {
                run.here += 1;
                run.broke += u32::from(!economy::pot::can_pay(&p.saves[0], pot::BUY_INS[0]));
            }
        }
        let mut hopes: [u32; 12] = std::array::from_fn(|i| FRIENDS[i].keen);
        evening(&mut run, day, &on, &mut next_id, &mut rng, &mut hopes);
        // A game for fun among those on: the site pays a little for it.
        if on.len() >= 2 && chance(&mut rng, 50) {
            let players: Vec<usize> = on.iter().take(4).map(|o| o.0).collect();
            let at = START + u64::from(day - 1) * DAY + 5 * 3600;
            let done = finished(&players, NightGame::Dice, at, &mut rng);
            book.report(&done, true, at + 900, site_day);
            collect(&mut run, &mut book, at + 1_000);
        }

        for p in &mut run.people {
            for w in 0..WORLDS {
                if !p.played[w] {
                    continue;
                }
                p.play_days[w] += 1;
                if p.today_net[w] < 0.0 {
                    p.behind_days[w] += 1;
                    p.worst_percent[w] = p.worst_percent[w]
                        .max(-p.today_net[w] * 100.0 / float(p.evening_purse[w]).max(1.0));
                }
            }
        }
        let purse =
            |w: usize, i: usize| (run.people[i].days > 0).then(|| run.people[i].saves[w].total());
        run.purses.push(std::array::from_fn(|w| {
            std::array::from_fn(|i| purse(w, i))
        }));
        run.rates.push(std::array::from_fn(|i| {
            (run.people[i].days > 0).then(|| bricks::minutes_of_work(&run.people[i].saves[0], 1))
        }));

        let here: Vec<usize> = (0..12).filter(|&i| run.people[i].days > 0).collect();
        for (b, board) in Village::ALL.into_iter().enumerate() {
            // Level with the top already: it stays the top.
            let best = here
                .iter()
                .copied()
                .max_by(|&a, &c| above(&run, board, a, c))
                .unwrap_or(0);
            let (top, held) = &mut tops[b];
            if day > 1 && here.contains(top) && above(&run, board, *top, best).is_eq() {
                *held += 1;
            } else {
                (*top, *held) = (best, 1);
            }
            run.stuck[b] = run.stuck[b].max(*held);
        }
        if day % 7 == 0 {
            let now: Vec<[[std::cmp::Ordering; 12]; 12]> = Village::ALL
                .into_iter()
                .map(|board| {
                    std::array::from_fn(|i| std::array::from_fn(|j| above(&run, board, i, j)))
                })
                .collect();
            if let Some(before) = &orders {
                weeks += 1;
                for b in 0..3 {
                    for i in 0..12 {
                        for j in i + 1..12 {
                            let (was, is) = (before[b][i][j], now[b][i][j]);
                            let both = run.people[i].days > 0 && run.people[j].days > 0;
                            run.swaps[b] +=
                                f64::from(both && was != is && was.is_ne() && is.is_ne());
                        }
                    }
                }
            }
            orders = Some(now);
        }
    }
    run.swaps = run.swaps.map(|s| s / f64::from(weeks.max(1)));
    run
}

// ------------------------------------------------------------ The report ---

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn sorted(purses: &[Option<Shells>; 12]) -> Vec<Shells> {
    let mut v: Vec<Shells> = purses.iter().flatten().copied().collect();
    v.sort();
    v
}

fn percent(part: f64) -> String {
    match () {
        _ if part == 0.0 => "0%".into(),
        _ if part < 0.001 => "under 0.001%".into(),
        _ if part < 1.0 => format!("{part:.3}%"),
        _ if part < 10.0 => format!("{part:.1}%"),
        _ => format!("{part:.0}%"),
    }
}

/// A big multiple in plain words.
fn times(ratio: f64) -> String {
    match () {
        _ if ratio < 10.0 => format!("{ratio:.1} times"),
        _ if ratio < 1e18 => format!("{} times", Shells::from(ratio as u64).words()),
        // Past what a whole number holds: the same words, roughly.
        _ => format!(
            "about {} times",
            Shells::pow10(ratio.log10() as u32).words()
        ),
    }
}

fn row<const N: usize>(cells: [String; N]) -> Vec<String> {
    cells.into()
}

fn money_section(runs: &[Run]) -> Section {
    let mut table = Table {
        title: "Pots, per friend over 180 days (middle of the tries)".into(),
        head: [
            "Friend",
            "Skill of 100",
            "Pots played",
            "Won from friends",
            "Lost to friends",
            "In the end",
        ]
        .map(String::from)
        .to_vec(),
        rows: vec![],
    };
    let mut points = Vec::new();
    for (i, kind) in FRIENDS.iter().enumerate() {
        let of = |f: fn(&Person) -> f64| middle(runs.iter().map(|r| f(&r.people[i])).collect());
        let net = of(|p| p.net[0]);
        let words = |n: f64| Shells::from(n.abs() as u64).words();
        table.rows.push(row([
            kind.name.into(),
            kind.skill.to_string(),
            format!("{:.0}", of(|p| f64::from(p.pots))),
            words(of(|p| p.won)),
            words(of(|p| p.lost)),
            format!("{}{}", if net < 0.0 { "down " } else { "up " }, words(net)),
        ]));
        points.push((i as f64 + 1.0, net));
    }
    let broken: Vec<String> = runs
        .iter()
        .enumerate()
        .flat_map(|(s, r)| r.broken.iter().map(move |b| format!("Try {}, {b}.", s + 1)))
        .collect();
    let games: u32 = runs.iter().map(|r| r.pots[0] + r.pots[1]).sum();
    let findings = if broken.is_empty() {
        vec![Finding { weight: Weight::Fine, words: format!("In all {games} pot games every friend's purse moved by exactly their own bet and winnings, inside the day's limit. The group's shells no longer come out even: each bets a piece of their own income.") }]
    } else {
        broken
            .into_iter()
            .take(5)
            .map(|words| Finding {
                weight: Weight::Broken,
                words,
            })
            .collect()
    };
    let n = runs.len() as u32;
    let avg = |f: fn(&Run) -> u32| runs.iter().map(f).sum::<u32>() / n.max(1);
    Section {
        id: "pots",
        title: "Who wins shells from whom".into(),
        lead: format!("Twelve friends for half a year, each earning and spending with the app's own rules. Each try had about {} Igloo 21 pots, {} Hold'em pots, {} game nights and {} small payments for playing.", avg(|r| r.pots[0]), avg(|r| r.pots[1]), avg(|r| r.nights), avg(|r| r.dues)),
        findings,
        charts: vec![Chart { title: "Shells up or down from pots".into(), note: "Friends are numbered in the order of the table.".into(), shape: Shape::Bars, x: "Friend".into(), y: "Shells".into(), log: false, series: vec![Series { name: "End of day 180".into(), points }] }],
        tables: vec![table],
    }
}

/// Losing measures for one world, over all tries.
struct Pain {
    behind: f64,
    worst: f64,
    streak_share: f64,
    longest: u32,
}

fn pain(runs: &[Run], w: usize) -> Pain {
    let people = || runs.iter().flat_map(|r| &r.people);
    let days: u32 = people().map(|p| p.play_days[w]).sum();
    let behind: u32 = people().map(|p| p.behind_days[w]).sum();
    let streaks = people().filter(|p| p.longest[w] >= 5).count();
    Pain {
        behind: f64::from(behind) * 100.0 / f64::from(days.max(1)),
        worst: people().map(|p| p.worst_percent[w]).fold(0.0, f64::max),
        streak_share: streaks as f64 * 100.0 / people().count().max(1) as f64,
        longest: people().map(|p| p.longest[w]).max().unwrap_or(0),
    }
}

fn hurt_section(runs: &[Run]) -> Section {
    let all: Vec<Pain> = (0..WORLDS).map(|w| pain(runs, w)).collect();
    let mut table = Table {
        title: "How losing feels".into(),
        head: [
            "Stakes",
            "Days with pots that end behind",
            "Worst single day, of the purse",
            "Friends who lose 5 or more in a row",
            "Longest losing run",
        ]
        .map(String::from)
        .to_vec(),
        rows: vec![],
    };
    for (w, p) in all.iter().enumerate() {
        let name = if w == 0 {
            GAMES_NAMES[w].to_owned()
        } else {
            format!("{} (not in the app)", GAMES_NAMES[w])
        };
        table.rows.push(vec![
            name,
            format!("{:.0}%", p.behind),
            percent(p.worst),
            format!("{:.0}%", p.streak_share),
            p.longest.to_string(),
        ]);
    }
    let here: u32 = runs.iter().map(|r| r.here).sum();
    let broke = runs.iter().map(|r| r.broke).sum::<u32>();
    let walrus = runs.iter().map(|r| r.walrus).sum::<u32>();
    let share = |n: u32| f64::from(n) * 100.0 / f64::from(here.max(1));
    let app = &all[0];
    let mut findings = Vec::new();
    let mut look = |bad: bool, words: String| {
        if bad {
            findings.push(Finding {
                weight: Weight::Look,
                words,
            });
        }
    };
    look(
        app.behind > f64::from(LOOK_NEGATIVE_PERCENT),
        format!("{:.0}% of the days with pots end behind.", app.behind),
    );
    look(
        app.worst > f64::from(LOOK_WORST_DAY_PERCENT),
        format!(
            "Somebody lost {} of their purse to pots in one day.",
            percent(app.worst)
        ),
    );
    look(
        app.streak_share > f64::from(LOOK_STREAK_PERCENT),
        format!(
            "{:.0}% of friends had a run of 5 or more lost pots. The longest was {}.",
            app.streak_share, app.longest
        ),
    );
    look(
        share(broke) > f64::from(LOOK_BROKE_PERCENT),
        format!(
            "On {} of friend-days somebody could not pay the smallest buy-in of {}.",
            percent(share(broke)),
            pot::BUY_INS[0]
        ),
    );
    if findings.is_empty() {
        findings.push(Finding {
            weight: Weight::Fine,
            words: "Pot losses stay small next to what people earn.".into(),
        });
    }
    Section {
        id: "losing",
        title: "Losing, and running out".into(),
        lead: format!("Could not pay the smallest buy-in: {} of friend-days. Helped by Mr. Walrus: {}. The other rows of the table are an idea that is NOT in the app, to compare: buy-ins that grow with the poorest player's purse.", percent(share(broke)), percent(share(walrus))),
        findings,
        charts: vec![],
        tables: vec![table],
    }
}

fn rich_section(runs: &[Run], days: u32) -> Section {
    let joins = FRIENDS[NEWCOMER].joins;
    // The middle try's purse of one friend on one day in one world.
    let power_of = |w: usize, day: u32, i: usize| {
        middle(
            runs.iter()
                .filter_map(|r| r.purses[day as usize - 1][w][i].map(power))
                .collect(),
        )
    };
    // One of each kind of friend: more lines than colours can't be told apart.
    let ratios: Vec<Series> = [0, 1, 4, 7, 9, 10]
        .into_iter()
        .map(|i| Series {
            name: FRIENDS[i].name.into(),
            points: (joins..=days)
                .map(|d| (f64::from(d), power_of(0, d, i) - power_of(0, d, NEWCOMER)))
                .collect(),
        })
        .collect();
    let of_group = |d: u32, pick: fn(&[Shells]) -> Shells| {
        middle(
            runs.iter()
                .map(|r| power(pick(&sorted(&r.purses[d as usize - 1][0]))))
                .collect(),
        )
    };
    let group = vec![
        Series {
            name: "Middle purse".into(),
            points: (1..=days)
                .map(|d| {
                    (
                        f64::from(d),
                        of_group(d, |v| v.get(v.len() / 2).copied().unwrap_or_default()),
                    )
                })
                .collect(),
        },
        Series {
            name: "Richest".into(),
            points: (1..=days)
                .map(|d| {
                    (
                        f64::from(d),
                        of_group(d, |v| v.last().copied().unwrap_or_default()),
                    )
                })
                .collect(),
        },
        Series {
            name: "Newcomer".into(),
            points: (joins..=days)
                .map(|d| (f64::from(d), power_of(0, d, NEWCOMER)))
                .collect(),
        },
    ];
    let mut table = Table {
        title: "A veteran's purse next to the newcomer's (the middle veteran)".into(),
        head: ["Stakes", "Day 61", "Day 90", "Day 180"]
            .map(String::from)
            .to_vec(),
        rows: vec![],
    };
    let at = [joins + 1, 90, days].map(|d| d.min(days));
    for (w, name) in GAMES_NAMES.iter().enumerate() {
        let cells = at.map(|d| {
            times(
                10f64.powf(middle(
                    (0..NEWCOMER)
                        .map(|i| power_of(w, d, i) - power_of(w, d, NEWCOMER))
                        .collect(),
                )),
            )
        });
        table
            .rows
            .push(std::iter::once((*name).to_owned()).chain(cells).collect());
    }
    let mut stakes = Table {
        title: "What a buy-in of 100 means".into(),
        head: [
            "Day",
            "Who",
            "Purse",
            "100 is this much of it",
            "Minutes of their village to make 100",
        ]
        .map(String::from)
        .to_vec(),
        rows: vec![],
    };
    let mut stopped_mattering = None;
    for d in [1, 7, 30, 60, 90, 180].into_iter().filter(|&d| d <= days) {
        let run = &runs[0];
        let purses = &run.purses[d as usize - 1][0];
        let mut order: Vec<usize> = (0..12).filter(|&i| purses[i].is_some()).collect();
        order.sort_by_key(|&i| purses[i]);
        let mut who = vec![
            ("Poorest", order[0]),
            ("Middle", order[order.len() / 2]),
            ("Richest", order[order.len() - 1]),
        ];
        if d >= joins {
            who.push(("Newcomer", NEWCOMER));
        }
        for (label, i) in who {
            let purse = purses[i].unwrap_or_default();
            let rate = run.rates[d as usize - 1][i].unwrap_or_default();
            let part = 10_000.0 / float(purse).max(1.0);
            let minutes = match () {
                _ if rate.is_zero() => "no village yet".to_owned(),
                _ if float(rate) >= 100.0 => "under 1".to_owned(),
                _ => format!("{:.0}", 100.0 / float(rate)),
            };
            if label == "Middle"
                && part * 10_000.0 < LOOK_STAKE_MILLIONTHS
                && stopped_mattering.is_none()
            {
                stopped_mattering = Some(d);
            }
            stakes.rows.push(row([
                d.to_string(),
                format!("{label} ({})", FRIENDS[i].name),
                purse.short(),
                percent(part),
                minutes,
            ]));
        }
    }
    let end = 10f64.powf(middle(
        (0..NEWCOMER)
            .map(|i| power_of(0, days, i) - power_of(0, days, NEWCOMER))
            .collect(),
    ));
    let mut findings = Vec::new();
    if end > LOOK_RICH_RATIO {
        findings.push(Finding { weight: Weight::Look, words: format!("At the end the middle veteran has {} as many shells as the friend who joined on day {joins}.", times(end)) });
    }
    if let Some(day) = stopped_mattering {
        findings.push(Finding { weight: Weight::Look, words: format!("By day {day} a buy-in of 100 is under a thousandth of the middle purse: the stakes stop meaning anything.") });
    }
    if findings.is_empty() {
        findings.push(Finding {
            weight: Weight::Fine,
            words: "The newcomer is not far behind, and the stakes still matter.".into(),
        });
    }
    Section {
        id: "rich-and-new",
        title: "The rich and the new".into(),
        lead: format!("How far ahead are those who started on day 1 of one who joins on day {joins}, and does a buy-in of 25 to 100 matter to them? Rows marked Idea are NOT in the app."),
        findings,
        charts: vec![
            Chart { title: "Purses in the group".into(), note: "Each step up is ten times more.".into(), shape: Shape::Line, x: "Day".into(), y: "Shells".into(), log: true, series: group },
            Chart { title: "Each veteran's purse, in newcomer's purses".into(), note: "Each step up is ten times more. 0 means the same.".into(), shape: Shape::Line, x: "Day".into(), y: "Times the newcomer".into(), log: true, series: ratios },
        ],
        tables: vec![table, stakes],
    }
}

fn boards_section(runs: &[Run]) -> Section {
    let mut table = Table {
        title: "The village boards".into(),
        head: [
            "Board",
            "Places passed a week (middle try)",
            "Longest one stayed on top, in days (middle try)",
        ]
        .map(String::from)
        .to_vec(),
        rows: vec![],
    };
    let mut findings = Vec::new();
    let mut held = Vec::new();
    for (b, board) in Village::ALL.into_iter().enumerate() {
        let swaps = middle(runs.iter().map(|r| r.swaps[b]).collect());
        let stuck = middle(runs.iter().map(|r| f64::from(r.stuck[b])).collect());
        table.rows.push(vec![
            board.name().into(),
            format!("{swaps:.1}"),
            format!("{stuck:.0}"),
        ]);
        if stuck > f64::from(LOOK_STUCK_DAYS) {
            held.push(stuck);
        }
    }
    if let Some(most) = held.iter().copied().max_by(f64::total_cmp) {
        findings.push(Finding { weight: Weight::Look, words: format!("On {} of the village boards the same friend stays on top for months (up to {most:.0} days).", held.len()) });
    }
    if findings.is_empty() {
        findings.push(Finding {
            weight: Weight::Fine,
            words: "Every board's top changes now and then.".into(),
        });
    }
    Section {
        id: "boards",
        title: "Do the boards move?".into(),
        lead: "The three village boards, ordered as the app orders them.".into(),
        findings,
        charts: vec![],
        tables: vec![table],
    }
}

/// The village's work a day for the middle friend, on a few days.
fn work_a_day(run: &Run, days: u32) -> Vec<(u32, Shells)> {
    [1, 3, 4, 5, 7, 30, 90, 180]
        .into_iter()
        .filter(|&d| d <= days)
        .map(|d| {
            let rates = sorted(&run.rates[d as usize - 1]);
            (
                d,
                rates
                    .get(rates.len() / 2)
                    .copied()
                    .unwrap_or_default()
                    .times(24 * 60),
            )
        })
        .collect()
}

fn of_group(seeds: u64, days: u32) -> Vec<Section> {
    let runs: Vec<Run> = std::thread::scope(|scope| {
        let running: Vec<_> = (1..=seeds)
            .map(|seed| scope.spawn(move || simulate(seed, days)))
            .collect();
        running
            .into_iter()
            .map(|t| t.join().expect("a group"))
            .collect()
    });
    vec![
        money_section(&runs),
        hurt_section(&runs),
        rich_section(&runs, days),
        boards_section(&runs),
        tables::passing_section(&work_a_day(&runs[0], days)),
        tables::odds_section(),
    ]
}

/// The group of friends: pots, losing, rich and new, passing shells on, the
/// boards, and who is on.
pub(super) fn sections() -> Vec<Section> {
    of_group(SEEDS, DAYS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_days_of_friends_pay_and_win_their_own_bets() {
        let run = simulate(7, 10);
        assert_eq!(run.broken, Vec::<String>::new());
        assert!(run.pots[0] + run.pots[1] > 0 && run.dues > 0, "they played");
        // Held shells don't stay behind.
        assert!(run.people.iter().all(|p| p.saves[0].poker.hold.is_none()));
    }

    #[test]
    #[ignore = "half a year of friends: run by hand, or by the suite"]
    fn half_a_year_of_friends() {
        let start = std::time::Instant::now();
        for s in sections() {
            println!("\n== {} ==\n{}", s.title, s.lead);
            for f in &s.findings {
                println!("  {:?}: {}", f.weight, f.words);
            }
            for t in &s.tables {
                println!("  [{}]\n    {}", t.title, t.head.join(" | "));
                for r in &t.rows {
                    println!("    {}", r.join(" | "));
                }
            }
        }
        println!("took {:?}", start.elapsed());
    }
}

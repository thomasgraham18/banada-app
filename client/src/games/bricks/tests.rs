use banada_core::buddy::{Buddy, Card};

use super::*;

fn friend(name: &str, here: bool) -> Friend {
    let card = Card { name: "Pip".into(), buddy: Buddy::of(name), days: 3, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
    Friend { key: format!("key-{name}"), owner: name.into(), card, here, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None }
}

fn friends(n: usize) -> Vec<Friend> {
    (0..n).map(|i| friend(&format!("F{i}"), false)).collect()
}

fn with_crew(crew: Crew, n: u32) -> IglooSave {
    let mut s = IglooSave::default();
    s.bricks.crew[crew as usize] = n;
    s.bricks.last = NOW;
    economy::opened(&mut s, 1);
    s.shells = 0u32.into();
    s
}

const NOW: u64 = 1_800_000_000;

fn sh(n: u64) -> Shells {
    Shells::from(n)
}

/// Build everything there is this Night, for free: the purse ends as it was.
fn build_all(s: &mut IglooSave, friends: &[Friend]) {
    while let Some((_, price)) = next(&s.bricks, friends) {
        s.shells += price;
        build(s, friends).unwrap();
    }
}

/// The prices as main worked them out, in bricks.
fn old_grown(base: u64, up: u128, n: u32) -> u64 {
    const SCALE: u128 = 1_000_000_000_000_000;
    let top = u128::from(u64::MAX) * SCALE;
    let mut x = u128::from(base) * SCALE;
    for _ in 0..n {
        x = x * up / 100;
        if x >= top {
            return u64::MAX;
        }
    }
    u64::try_from(x.div_ceil(SCALE)).unwrap_or(u64::MAX)
}

#[test]
fn prices_rise_by_fifteen_in_a_hundred_rounded_up() {
    let mut s = BrickSave::default();
    let prices: Vec<Shells> = (0..5)
        .map(|n| {
            s.crew[0] = n;
            crew_price(&s, Crew::Snowman)
        })
        .collect();
    assert_eq!(prices, [15, 18, 20, 23, 27].map(sh));
    s.crew = [0, 1, 0, 0, 0, 0];
    assert_eq!(crew_price(&s, Crew::Lemmings), sh(138), "exactly, not a shell more");
    s.crew = [u32::MAX; 6];
    assert_eq!(crew_price(&s, Crew::Kiln), Shells::MAX);
}

#[test]
fn prices_are_the_old_ones_and_go_on_past_them() {
    let ladders = Crew::ALL.iter().map(|c| (c.base(), 115)).chain([(Landmark::Guests.base(), 160)]);
    for (base, up) in ladders {
        let mut last = Shells::ZERO;
        let mut compared = 0;
        for n in 0..3_000 {
            let price = grown(base, up, n, 0);
            assert!(price >= last, "{base} {up} {n}");
            let old = old_grown(base, u128::from(up), n);
            if old < u64::MAX {
                assert_eq!(price, sh(old), "{base} {up} {n}");
                compared += 1;
            }
            last = price;
        }
        assert!(compared > 50 && last == Shells::MAX);
    }
    // Past the old top it is still 1.15 a step, to fifteen digits.
    let (a, b) = (grown(15, 115, 900, 0), grown(15, 115, 901, 0));
    assert_eq!(b.part(10_000, 1).div_rem(10_000).0, b);
    assert!(a.part(114_999, 100_000) < b && b < a.part(115_001, 100_000));
    assert_eq!(grown(1_000, 132, 0, 70), Shells::pow10(73));
}

#[test]
fn crews_double_at_25_50_100_and_every_hundred_more() {
    let got = [0, 24, 25, 49, 50, 99, 100, 199, 200, 299, 300, 1_000].map(doublings);
    assert_eq!(got, [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 12]);
    let mut s = with_crew(Crew::Snowman, 24);
    assert_eq!((base_rate(&s), to_next_doubling(&s.bricks, Crew::Snowman)), (sh(144), 1));
    s.bricks.crew[0] = 25;
    assert_eq!((base_rate(&s), to_next_doubling(&s.bricks, Crew::Snowman)), (sh(300), 25));
    s.bricks.crew[0] = 100;
    assert_eq!((base_rate(&s), to_next_doubling(&s.bricks, Crew::Snowman)), (sh(4_800), 100));
    s.bricks.crew[0] = 230;
    assert_eq!(to_next_doubling(&s.bricks, Crew::Snowman), 70);
}

#[test]
fn many_cost_what_they_cost_one_by_one() {
    let mut s = with_crew(Crew::Sled, 3);
    let k = 40;
    let price = crew_price_for(&s.bricks, Crew::Sled, k);
    let mut one = s.bricks.clone();
    let summed: Shells = (0..k)
        .map(|_| {
            let p = crew_price(&one, Crew::Sled);
            one.crew[2] += 1;
            p
        })
        .sum();
    assert_eq!(price, summed);
    s.shells = price.checked_sub(1u32).unwrap();
    assert_eq!(most(&s, Crew::Sled), k - 1);
    assert!(!hire(&mut s, Crew::Sled, k, NOW), "all or none");
    s.shells += 1;
    assert_eq!(most(&s, Crew::Sled), k);
    assert!(hire(&mut s, Crew::Sled, k, NOW));
    assert_eq!((s.shells, s.bricks.count(Crew::Sled)), (Shells::ZERO, 43));
    // However full the purse, a price past counting is never paid.
    s.shells = Shells::MAX;
    let n = most(&s, Crew::Sled);
    assert!((500..3_000).contains(&n), "{n}");
    assert_eq!(crew_price_for(&s.bricks, Crew::Sled, u32::MAX), Shells::MAX);
    assert!(!hire(&mut s, Crew::Sled, u32::MAX, NOW) && !hire(&mut s, Crew::Sled, 0, NOW));
}

#[test]
fn a_kind_of_crew_shows_once_the_one_before_is_in_reach() {
    let mut s = IglooSave::default();
    assert!(crew_shows(&s, Crew::Snowman) && !crew_shows(&s, Crew::Lemmings));
    s.shells = 14u32.into();
    assert!(!crew_shows(&s, Crew::Lemmings));
    assert_eq!(most(&s, Crew::Lemmings), 0);
    s.shells = 15u32.into();
    assert!(crew_shows(&s, Crew::Lemmings) && !crew_shows(&s, Crew::Sled));
    assert!(!hire(&mut s, Crew::Lemmings, 1, NOW), "shown, not affordable");
    assert!(hire(&mut s, Crew::Snowman, 1, NOW));
    assert_eq!((s.shells, s.bricks.count(Crew::Snowman), s.bricks.last), (Shells::ZERO, 1, NOW));
    assert!(crew_shows(&s, Crew::Lemmings));
}

#[test]
fn mittens_make_taps_half_as_strong_again_each_level() {
    let mut s = IglooSave { shells: 1_000_000u32.into(), ..Default::default() };
    assert_eq!([0, 3, 99].map(|stage| tap_power(&s, stage)), [1, 4, 4].map(sh));
    let mut taps = Vec::new();
    for _ in 0..3 {
        assert!(buy_tool(&mut s, Tool::Mittens));
        taps.push(tap_power(&s, 3));
    }
    assert!(!buy_tool(&mut s, Tool::Mittens), "three levels");
    assert_eq!(taps, [6, 8, 10].map(sh));
    // With no village they cost the floors, today's old prices.
    assert_eq!(s.shells, sh(1_000_000 - 5_550));
    s.bricks.warm_mittens = true;
    assert_eq!(tap_power(&s, 3), sh(20));
    // A big village: a two-thousandth of a minute's work, mittens on top.
    s.bricks.crew[Crew::Kiln as usize] = 10;
    assert_eq!(tap_power(&s, 1), sh(200_000 / 2_000 * 2 * 5 / 2));
    s.bricks.tools = [u32::MAX; 2];
    s.bricks.crew = [0; 6];
    assert_eq!(tap_power(&s, 3), sh(4 * 2 * 5 / 2));
}

/// With a baby buddy a tap is one shell, and half of that is lost in rounding.
#[test]
fn no_pair_of_mittens_does_nothing() {
    for (stage, warm) in (0..4).flat_map(|s| [(s, false), (s, true)]) {
        let mut s = IglooSave { shells: 1_000_000u32.into(), ..Default::default() };
        s.bricks.warm_mittens = warm;
        for _ in 0..TOOL_LEVELS {
            let before = tap_power(&s, stage);
            assert!(buy_tool(&mut s, Tool::Mittens));
            assert!(tap_power(&s, stage) > before, "stage {stage}");
        }
    }
}

#[test]
fn tool_prices_follow_the_village_and_the_ice_pick_lengthens_the_flurry() {
    let mut s = with_crew(Crew::Kiln, 10);
    let minute = base_rate(&s);
    assert_eq!(minute, sh(200_000));
    assert_eq!(tool_price(&s, Tool::Mittens), Some(sh(400_000)));
    assert_eq!(tool_price(&s, Tool::IcePick), Some(sh(1_000_000)));
    assert_eq!(flurry_ms(&s.bricks), 60_000);
    s.shells = Shells::MAX;
    for _ in 0..3 {
        assert!(buy_tool(&mut s, Tool::IcePick));
    }
    assert_eq!((tool_price(&s, Tool::IcePick), flurry_ms(&s.bricks)), (None, 120_000));
    let mut f = Flurry::default();
    for i in 0..u64::from(FLURRY_TAPS) {
        f.tap(i * 200, flurry_ms(&s.bricks));
    }
    assert_eq!(f.left, 120_000);
}

#[test]
fn eight_taps_a_second_count() {
    let mut f = Flurry::default();
    assert_eq!((0..20).filter(|i| f.tap(i * 10, FLURRY_MS)).count(), 8);
    assert!(!f.tap(999, FLURRY_MS));
    assert!(f.tap(1_000, FLURRY_MS), "the first tap is a second old");
}

#[test]
fn the_flurry_fills_drains_and_runs_out() {
    let mut f = Flurry::default();
    for i in 0..5 {
        f.tap(i * 200, FLURRY_MS);
    }
    f.pass(3_999);
    assert_eq!(f.meter, 4);
    f.pass(1);
    assert_eq!(f.meter, 3);
    f.pass(60_000);
    assert_eq!(f.meter, 0);
    for i in 0..19 {
        f.tap(100_000 + i * 200, FLURRY_MS);
    }
    assert!(!f.on());
    f.tap(200_000, FLURRY_MS);
    assert!(f.on() && f.meter == FLURRY_TAPS);
    f.tap(200_500, FLURRY_MS);
    assert_eq!((f.pass(45_000), f.on()), (45_000, true));
    assert_eq!((f.pass(45_000), f.on(), f.meter), (15_000, false, 0));
}

#[test]
fn the_crew_works_with_stars_visitors_pages_and_flurries() {
    let mut s = with_crew(Crew::Snowman, 10);
    assert_eq!(rate(&s, 0, false), sh(60));
    s.bricks.stars = 2;
    assert_eq!((base_rate(&s), rate(&s, 2, false), rate(&s, 2, true)), (sh(72), sh(78), sh(156)));
    s.bricks.pages = 3;
    assert_eq!(base_rate(&s), sh(72 * 8));
    (s.bricks.stars, s.bricks.pages) = (0, 0);
    // A second at a shell a second, in pieces: nothing is lost.
    for _ in 0..1000 {
        work(&mut s, 1, 0, 0);
    }
    assert_eq!(s.shells, sh(1));
    assert_eq!(work(&mut s, 60_000, 30_000, 0).made, sh(90));
    assert_eq!(work(&mut s, 60_000, 0, 2).made, sh(66));
}

#[test]
fn how_often_it_ticks_changes_nothing() {
    const EIGHT_HOURS: u64 = 8 * HOUR * 1_000;
    let mut start = with_crew(Crew::Snowman, 27);
    start.bricks.crew[2] = 3;
    (start.bricks.stars, start.bricks.pages, start.bricks.carry) = (7, 2, 1_234_567);
    let run = |steps: &mut dyn FnMut() -> u64| {
        let mut s = start.clone();
        let mut left = EIGHT_HOURS;
        while left > 0 {
            let ms = steps().clamp(1, left);
            work(&mut s, ms, 0, 3);
            left -= ms;
        }
        (s.shells, s.bricks.carry, s.bricks.read_ms, s.today.loads, s.today.load_made)
    };
    let one = run(&mut || EIGHT_HOURS);
    assert!(one.0 > Shells::from(1_000_000u32) && one.1 > 0);
    assert_eq!(run(&mut || 1_000), one);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for most in [3, 997, 40_000, 3_000_000] {
        let mut random = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            1 + x % most
        };
        // The smallest pieces would take 14 million steps: enough are a run
        // of them and the rest at once.
        let mut steps = 0u32;
        assert_eq!(run(&mut || { steps += 1; if steps > 200_000 { EIGHT_HOURS } else { random() } }), one, "{most}");
    }
}

#[test]
fn a_day_of_work_at_the_top_does_not_overflow() {
    let mut s = with_crew(Crew::Kiln, 1_000);
    (s.bricks.pages, s.bricks.stars) = (PAGES, 100_000);
    s.today.loads = LOADS;
    s.today.brick_order = true;
    let day = minutes_of_work(&s, 24 * 60);
    assert!(day > Shells::pow10(75) && day < Shells::pow10(77), "{day}");
    assert_eq!(work(&mut s, 24 * HOUR * 1_000, 0, 0).made, Shells::PURSE, "a purse stops there");
    // A little below, the day is exact.
    (s.bricks.stars, s.shells) = (10_000, Shells::ZERO);
    let day = minutes_of_work(&s, 24 * 60);
    assert!(day > Shells::pow10(74) && day < Shells::PURSE, "{day}");
    assert_eq!(work(&mut s, 24 * HOUR * 1_000, 0, 0).made, day);
    assert_eq!(s.bricks.carry, 0);
}

#[test]
fn away_is_capped_and_a_day_holds_only_a_day() {
    let mut s = with_crew(Crew::Snowman, 1);
    let mut now = NOW + 30 * HOUR;
    let away = back(&mut s, now).unwrap();
    assert_eq!((away.seconds, away.gain.made), (24 * HOUR, sh(6 * 60 * 24)));
    assert!(away.gain.bonus >= sh(u64::from(economy::BRICKS_DAY)));
    // Looking often loses nothing, after a whole day away too.
    for _ in 0..23 {
        now += HOUR;
        assert_eq!(back(&mut s, now).unwrap().seconds, HOUR);
    }
    // No real day holds more than that: 47 hours are paid, one is left.
    now += 20 * HOUR;
    assert_eq!(back(&mut s, now).unwrap().seconds, HOUR);
    now += HOUR;
    assert_eq!(back(&mut s, now), None);
    // The next day pays again, and Long nights make the longest gap longer.
    economy::opened(&mut s, 2);
    assert_eq!(back(&mut s, now + 600).unwrap().gain.made, sh(60));
    s.bricks.long_nights = 9;
    assert_eq!(away_cap(&s.bricks), 28 * HOUR);
    assert_eq!(back(&mut s, now + 40 * HOUR).unwrap().seconds, 28 * HOUR);
}

#[test]
fn a_day_away_is_paid_whole_every_day() {
    // At six each evening, and once more at eleven: every hour is paid.
    let mut s = with_crew(Crew::Snowman, 1);
    for day in 1..60u32 {
        let six = NOW + u64::from(day) * 24 * HOUR;
        economy::opened(&mut s, day + 1);
        assert_eq!(back(&mut s, six).unwrap().seconds, if day == 1 { 24 } else { 19 } * HOUR, "day {day}");
        assert_eq!(back(&mut s, six + 5 * HOUR).unwrap().seconds, 5 * HOUR, "day {day}");
    }
}

#[test]
fn turning_the_clock_back_and_forward_never_pays_over_a_day() {
    let mut s = with_crew(Crew::Snowman, 1);
    let mut paid = back(&mut s, NOW + 10 * HOUR).unwrap().seconds;
    for _ in 0..5 {
        assert_eq!(back(&mut s, NOW - 62 * HOUR), None, "three days back");
        paid += back(&mut s, NOW + 10 * HOUR).map_or(0, |a| a.seconds);
    }
    assert_eq!(paid, 24 * HOUR);
    // An honest day away first: the trick then pays nothing at all.
    economy::opened(&mut s, 2);
    assert_eq!(back(&mut s, NOW + 34 * HOUR).unwrap().seconds, 24 * HOUR);
    assert_eq!(back(&mut s, NOW - 38 * HOUR), None);
    assert_eq!(back(&mut s, NOW + 34 * HOUR), None);
    // Two days back is no such thing: that time was simply paid already.
    let mut s = with_crew(Crew::Snowman, 1);
    back(&mut s, NOW + 10 * HOUR);
    assert_eq!((back(&mut s, NOW - 30 * HOUR), back(&mut s, NOW + 10 * HOUR), s.bricks.forgot), (None, None, 0));
}

#[test]
fn a_clock_turned_back_overnight_pays_no_second_day() {
    // Back three days just before midnight, right again just after.
    let mut s = with_crew(Crew::Snowman, 1);
    for day in 0..10u64 {
        let midnight = NOW + (day + 1) * 24 * HOUR;
        economy::opened(&mut s, day as u32 + 2);
        let paid = [midnight + 60, midnight + 23 * HOUR].map(|t| back(&mut s, t).map_or(0, |a| a.seconds));
        assert!(paid.iter().sum::<u64>() <= 24 * HOUR || day == 0, "day {day}: {paid:?}");
        assert_eq!(back(&mut s, midnight + 23 * HOUR - 72 * HOUR), None);
    }
    // Left alone, the clock is trusted again once it is two days past that.
    let now = NOW + 14 * 24 * HOUR;
    economy::opened(&mut s, 20);
    assert_eq!(back(&mut s, now).unwrap().seconds, 24 * HOUR);
    assert_eq!(back(&mut s, now + 5 * HOUR).unwrap().seconds, 5 * HOUR);
}

#[test]
fn a_short_gap_is_only_work() {
    let mut s = with_crew(Crew::Snowman, 10);
    assert_eq!(back(&mut s, NOW + 59), None);
    assert_eq!((s.shells, s.today.away), (sh(59), 0));
}

#[test]
fn a_clock_turned_back_pays_nothing() {
    let mut s = with_crew(Crew::Snowman, 10);
    assert_eq!(back(&mut s, NOW - 5 * HOUR), None);
    // And turning it forward again only pays from where it was.
    assert_eq!(back(&mut s, NOW + 90).unwrap().seconds, 90);
    // A clock that was far ahead is forgotten, without paying.
    s.bricks.last = NOW + 400 * 24 * HOUR;
    assert_eq!(back(&mut s, NOW + 100), None);
    assert_eq!(s.bricks.last, NOW + 100);
    // An absurd gap counts as nothing.
    assert_eq!(back(&mut s, NOW + 100 + 500 * 24 * HOUR), None);
    let mut idle = IglooSave::default();
    assert_eq!((back(&mut idle, NOW), back(&mut idle, NOW + HOUR)), (None, None), "no crew, no haul");
}

#[test]
fn landmarks_go_up_in_order_and_cost_more_each_night() {
    let mut s = IglooSave::default();
    let two = friends(2);
    let mut order = Vec::new();
    while let Some((l, price)) = next(&s.bricks, &two) {
        assert_eq!(build(&mut s, &two), None, "not for free");
        s.shells = price;
        build(&mut s, &two).unwrap();
        order.push((l, price));
        s.shells = Shells::ZERO;
    }
    use Landmark::*;
    assert_eq!(
        order,
        [(Igloo, 200), (Lanterns, 2_000), (Hut, 15_000), (Guests, 25_000), (Guests, 40_000), (Depot, 250_000), (Cocoa, 1_500_000), (Lighthouse, 10_000_000), (Tower, 100_000_000)].map(|(l, p)| (l, sh(p)))
    );
    s.bricks.night = 2;
    s.bricks.built.clear();
    assert_eq!(price(&s.bricks, Igloo), sh(200_000));
    assert_eq!(price(&s.bricks, Guests), sh(64_000_000));
    s.bricks.built = vec![Igloo, Lanterns, Hut, Depot, Cocoa];
    assert_eq!(next(&s.bricks, &two), Some((Rink, sh(4_000_000_000))));
    s.bricks.night = 3;
    s.bricks.built = vec![Igloo, Lanterns, Hut, Depot, Cocoa, Rink, Lighthouse];
    assert_eq!(next(&s.bricks, &two), Some((HotSpring, sh(40_000_000_000_000))));
    // From the dearest Night on it stays there.
    s.bricks.night = DEAREST_NIGHT;
    let dearest = price(&s.bricks, Tower);
    s.bricks.night = u32::MAX;
    assert_eq!(price(&s.bricks, Tower), dearest);
}

#[test]
fn guest_igloos_are_for_up_to_ten_friends_and_never_block() {
    let mut s = IglooSave::default();
    build_all(&mut s, &[]);
    assert!(can_thaw(&s.bricks) && s.bricks.guests.is_empty());
    let shells = s.shells;
    // Friends who turn up later still get theirs.
    let many = friends(13);
    build_all(&mut s, &many);
    assert_eq!((s.bricks.guests.len(), s.shells), (10, shells));
    assert_eq!(s.bricks.guests[0], Guest { key: "key-F0".into(), name: "F0".into() });
    // Who signed in since keeps the same igloo.
    let mut signed = many.clone();
    signed[0].key = "account-F0".into();
    same_friends(&mut s.bricks, &signed);
    assert_eq!(s.bricks.guests[0].key, "account-F0");
    assert_eq!(s.bricks.guests[1].key, "key-F1");
}

#[test]
fn friends_with_an_igloo_who_are_in_are_visiting() {
    let mut s = with_crew(Crew::Snowman, 10);
    let list = vec![friend("Sam", true), friend("Jo", false), friend("Kim", true)];
    s.bricks.guests = vec![Guest { key: "key-Sam".into(), name: "Sam".into() }, Guest { key: "key-Jo".into(), name: "Jo".into() }];
    assert_eq!(visitors(&s, &list).iter().map(|f| f.owner.as_str()).collect::<Vec<_>>(), ["Sam"]);
    // Jo is out, but Jo's buddy is standing by the igloo: that counts.
    let card = list[1].card.clone();
    s.guests = vec![crate::games::visits::Guest { id: "v1".into(), from: "key-Jo".into(), who: "Jo".into(), card, minutes_left: 5 }];
    assert_eq!(visitors(&s, &list).iter().map(|f| f.owner.as_str()).collect::<Vec<_>>(), ["Sam", "Jo"]);
    s.guests.clear();
    assert_eq!(wave(&mut IglooSave::default()), None, "no crew yet: the wave is kept");
    // Ten minutes of the crew, with the guest igloos' ten percent.
    assert_eq!(wave(&mut s).unwrap().made, sh(660));
    assert_eq!(wave(&mut s), None, "once a day");
    economy::opened(&mut s, 2);
    assert!(wave(&mut s).is_some());
}

#[test]
fn a_landmark_speeds_the_crew_up_at_once_and_a_thaw_keeps_it() {
    let mut s = with_crew(Crew::Snowman, 10);
    s.shells = sh(200);
    assert_eq!(base_rate(&s), sh(60));
    build(&mut s, &[]).unwrap();
    assert_eq!((base_rate(&s), s.shells), (sh(66), Shells::ZERO), "no gift, ten percent");
    let two = friends(2);
    build_all(&mut s, &two);
    // Seven landmarks, and the two guest igloos as one.
    assert_eq!((s.bricks.boosts(), base_rate(&s)), (8, sh(108)));
    assert!(thaw(&mut s, Memory::WarmMittens, 30).unwrap().bonus >= sh(u64::from(economy::FIRST_THAW)));
    assert_eq!(s.bricks.boosts(), 8, "the same after the Thaw: the guest igloos aren't counted twice");
    build_all(&mut s, &two);
    assert_eq!(s.bricks.boosts(), 16, "eight stars, and eight built again");
    thaw(&mut s, Memory::LongNights, 60).unwrap();
    // The guest igloos get a star at every Thaw, as they always have.
    assert_eq!((s.bricks.stars, s.bricks.boosts()), (17, 17));
}

#[test]
fn a_save_from_before_has_its_bonus_and_no_guest_igloo_twice() {
    let old: BrickSave = serde_json::from_str(r#"{"crew":[10,0,0,0,0,0],"built":["igloo","lanterns"],"paid":["igloo","lanterns"],"guests":[{"key":"a","name":"A"}],"guests_paid":1}"#).unwrap();
    assert_eq!(old.boosts(), 3, "what stands in the first Winter counts at once");
    let settled = |night, stars, landmarks, guests: &[Guest]| {
        let mut b = BrickSave { night, stars, guests: guests.to_vec(), globes: vec![Globe { night: night - 1, landmarks, ..Globe::default() }], ..old.clone() };
        b.settle_guest_star();
        b.boosts() - u64::from(stars)
    };
    // Guest igloos that stood at the last Thaw have their star already.
    assert_eq!(settled(2, 8, 8, &old.guests), 2);
    // With none at that Thaw, the ones built since count at once.
    assert_eq!(settled(2, 7, 7, &old.guests), 3);
    assert_eq!(settled(3, 16, 8, &old.guests), 3, "the second Winter had the rink too");
    // And ones first built after updating.
    let mut b = BrickSave { night: 2, stars: 7, globes: vec![Globe { night: 1, landmarks: 7, ..Globe::default() }], ..BrickSave::default() };
    b.settle_guest_star();
    b.guests = old.guests.clone();
    assert_eq!(b.boosts(), 8);
}

#[test]
fn a_day_pays_fifteen_and_twenty_five_once() {
    let mut s = IglooSave::default();
    economy::opened(&mut s, 1);
    s.shells = 0u32.into();
    assert_eq!(tap(&mut s, 0), Gain { made: sh(1), bonus: sh(15) });
    assert_eq!(tap(&mut s, 0).bonus, Shells::ZERO);
    // With no crew a load is sixty shells: three of them by tapping.
    let paid: Shells = (0..200).map(|_| tap(&mut s, 0).bonus).sum();
    assert_eq!((paid, s.today.loads), (sh(25), 3));
    assert_eq!(order(&s), (3, 1.0));
    economy::opened(&mut s, 2);
    assert_eq!((s.today.loads, tap(&mut s, 0).bonus), (0, sh(15)));
}

#[test]
fn a_load_is_twenty_minutes_of_the_crew() {
    let mut s = with_crew(Crew::Lemmings, 2);
    assert_eq!(load(&s), sh(1_200));
    work(&mut s, 30 * 60_000, 0, 0);
    assert_eq!((s.today.loads, s.today.load_made), (1, sh(600)));
    // Half an hour of the crew.
    assert_eq!(work(&mut s, 30 * 60_000, 0, 0).bonus, sh(1_800));
}

#[test]
fn the_fishing_hut_brings_three_sardines_a_week() {
    let mut s = IglooSave::default();
    let got: Vec<bool> = (1..=9)
        .map(|day| {
            economy::opened(&mut s, day);
            let first = economy::hut_sardine(&mut s, true);
            assert!(!economy::hut_sardine(&mut s, true), "once a day");
            first
        })
        .collect();
    assert_eq!(got, [true, true, true, false, false, false, false, true, true]);
    assert_eq!(s.sardines, 5);
    // Without a hut at the day's first opening: nothing that day.
    economy::opened(&mut s, 10);
    assert!(!economy::hut_sardine(&mut s, false) && !economy::hut_sardine(&mut s, true));
}

#[test]
fn a_thaw_keeps_and_loses_the_right_things() {
    let mut s = IglooSave::default();
    assert_eq!(thaw(&mut s, Memory::EarlyRisers, 1), None, "not before the tower");
    let two = friends(2);
    build_all(&mut s, &two);
    (s.shells, s.bricks.tools, s.bricks.crew) = (999u32.into(), [2, 1], [7, 3, 0, 0, 0, 0]);
    (s.bricks.pages, s.bricks.read_ms) = (5, 1234);
    // A day of the village as it stood, before it melts.
    let reward = minutes_of_work(&s, 24 * 60);
    assert!(reward > sh(u64::from(economy::FIRST_THAW)));
    thaw(&mut s, Memory::EarlyRisers, 40).unwrap();
    let b = &s.bricks;
    // Seven landmarks and the two guest igloos as one.
    assert_eq!((b.stars, b.night, b.tools, b.crew), (8, 2, [0, 0], [5, 0, 0, 0, 0, 0]));
    assert_eq!((b.pages, b.read_ms), (5, 1234), "the ledger stays");
    assert!(b.built.is_empty() && b.guests.len() == 2);
    assert_eq!(b.globes, [Globe { night: 1, day: 40, landmarks: 8, friends: vec!["F0".into(), "F1".into()] }]);
    assert_eq!(s.shells, sh(999) + reward, "the purse stays");
    build_all(&mut s, &two);
    thaw(&mut s, Memory::EarlyRisers, 70).unwrap();
    assert_eq!((s.bricks.count(Crew::Snowman), s.bricks.stars), (10, 17), "they stack; the rink counts");
}

#[test]
fn the_ledger_wants_work_and_shells_and_doubles() {
    let mut s = with_crew(Crew::Snowman, 10);
    s.today.brick_order = true;
    let hours = |s: &mut IglooSave, h| work(s, h * HOUR * 1_000, 0, 0);
    assert_eq!(page_ready(&s), Ready::No { hours_left: 4, ms_left: 4 * HOUR * 1_000 });
    hours(&mut s, 3);
    // A flurry doesn't count double.
    work(&mut s, HOUR * 1_000 - 1, HOUR * 1_000, 0);
    assert_eq!(page_ready(&s), Ready::No { hours_left: 1, ms_left: 1 });
    work(&mut s, 1, 0, 0);
    assert_eq!(page_price(&s.bricks), sh(300_000_000));
    assert_eq!(page_ready(&s), Ready::Short(sh(300_000_000).checked_sub(s.shells).unwrap()));
    assert!(!sign_page(&mut s));
    s.shells = 300_000_001u32.into();
    assert!(page_ready(&s) == Ready::Yes && sign_page(&mut s));
    assert_eq!((s.shells, s.bricks.pages, s.bricks.read_ms, base_rate(&s)), (sh(1), 1, 0, sh(120)));
    assert_eq!(page_price(&s.bricks), sh(642_000_000));
    assert_eq!(page_ready(&s), Ready::No { hours_left: 6, ms_left: 11 * HOUR * 500 });
    s.bricks.pages = 100;
    assert_eq!(page_ready(&s), Ready::No { hours_left: 40, ms_left: 40 * HOUR * 1_000 });
    // Away work counts.
    s.bricks.read_ms = 0;
    back(&mut s, NOW + 30 * HOUR);
    assert_eq!(s.bricks.read_ms, 24 * HOUR * 1_000);
    s.bricks.pages = PAGES - 1;
    let last = page_price(&s.bricks);
    assert!(last > Shells::pow10(70) && last < Shells::PURSE, "{last}");
    (s.bricks.read_ms, s.shells) = (u64::MAX, last);
    assert!(sign_page(&mut s));
    (s.bricks.read_ms, s.shells) = (u64::MAX, Shells::MAX);
    assert!(page_ready(&s) == Ready::Full && !sign_page(&mut s));
    // No crew, no village: nothing is read.
    let mut idle = IglooSave::default();
    work(&mut idle, HOUR * 1_000, 0, 0);
    assert_eq!(idle.bricks.read_ms, 0);
}

#[test]
fn memories_have_their_limits() {
    let mut b = BrickSave::default();
    assert_eq!(memories(&b).count(), 3);
    (b.warm_mittens, b.long_nights) = (true, 1);
    assert_eq!(memories(&b).collect::<Vec<_>>(), [Memory::EarlyRisers, Memory::LongNights]);
    b.long_nights = 2;
    assert_eq!(memories(&b).collect::<Vec<_>>(), [Memory::EarlyRisers]);
    let mut s = IglooSave { bricks: b, ..Default::default() };
    s.bricks.built = vec![Landmark::Tower];
    assert_eq!(thaw(&mut s, Memory::WarmMittens, 1), None);
    assert!(can_thaw(&s.bricks), "nothing changed");
}

#[test]
fn only_the_last_twenty_four_globes_stay() {
    let mut s = IglooSave::default();
    for day in 0..30 {
        s.bricks.built = vec![Landmark::Tower];
        thaw(&mut s, Memory::EarlyRisers, day).unwrap();
    }
    assert_eq!(s.bricks.globes.len(), GLOBES);
    assert_eq!((s.bricks.globes[0].day, s.bricks.globes[23].day), (6, 29));
}

#[test]
fn edited_numbers_saturate() {
    let mut s = IglooSave::default();
    let b = &mut s.bricks;
    (b.carry, b.stars, b.night, b.last, b.pages, b.read_ms) = (u64::MAX, u32::MAX, u32::MAX, 1, u32::MAX, u64::MAX);
    (b.crew, b.tools, b.early_risers, b.long_nights, b.guests_paid) = ([u32::MAX; 6], [u32::MAX; 2], u32::MAX, u32::MAX, u32::MAX);
    b.built = vec![Landmark::Tower];
    (s.shells, s.today.load_made, s.today.loads, s.today.away) = (Shells::MAX, Shells::MAX, u32::MAX, 0);
    assert!(!rate(&s, usize::MAX, true).is_zero());
    work(&mut s, u64::MAX, u64::MAX, usize::MAX);
    tap(&mut s, u32::MAX);
    back(&mut s, 100_000);
    wave(&mut s);
    order(&s);
    next(&s.bricks, &friends(1));
    build(&mut s, &friends(1));
    hire(&mut s, Crew::Kiln, u32::MAX, 5);
    most(&s, Crew::Kiln);
    to_next_doubling(&s.bricks, Crew::Kiln);
    sign_page(&mut s);
    thaw(&mut s, Memory::EarlyRisers, u32::MAX).unwrap();
    // The wages and the landmark are paid for, and nothing wraps round.
    assert!(s.shells > Shells::PURSE);
    assert_eq!((s.bricks.night, s.bricks.stars), (u32::MAX, u32::MAX));
    let mut f = Flurry::default();
    f.tap(u64::MAX, FLURRY_MS);
    f.pass(u64::MAX);
}

#[test]
fn the_tower_always_fits_in_a_purse() {
    let mut s = BrickSave { night: 22, ..Default::default() };
    let before = price(&s, Landmark::Tower);
    s.night = 23;
    let dearest = price(&s, Landmark::Tower);
    assert_eq!((dearest, dearest < Shells::PURSE), (before.times(1_000), true));
    s.night = 500;
    assert_eq!(price(&s, Landmark::Tower), dearest);
}

#[test]
fn the_head_start_is_given_once_and_only_to_a_village_nobody_started() {
    let mut s = IglooSave::default();
    assert_eq!(head_start(&mut s, NOW), Some(sh(200)));
    assert_eq!((s.bricks.count(Crew::Snowman), s.shells, s.bricks.last), (1, sh(200), NOW));
    assert_eq!(head_start(&mut s, NOW), None);
    assert_eq!(buys(&s, &[]), Some(Buys::Enough { aim: Aim::Landmark(Landmark::Igloo), count: 1 }));
    for mut had in [with_crew(Crew::Snowman, 1), IglooSave::default()] {
        if !had.bricks.has_crew() {
            had.bricks.night = 2;
        }
        let before = had.clone();
        assert_eq!(head_start(&mut had, NOW), None);
        assert_eq!(had.shells, before.shells);
        assert_eq!(had.bricks, before.bricks);
    }
}

#[test]
fn there_is_always_a_next_thing_and_its_wait() {
    // One snowman, 6 a minute, nothing in the purse.
    let mut s = with_crew(Crew::Snowman, 1);
    assert_eq!(buys(&s, &[]), Some(Buys::Toward { aim: Aim::Crew(Crew::Snowman), percent: 0 }));
    assert_eq!([sh(18), sh(19), sh(0)].map(|price| wait(&s, price, 0)), [Some(3), Some(4), Some(0)]);
    assert_eq!(wait(&IglooSave::default(), sh(15), 0), None, "nobody is earning");
    s.shells = sh(40);
    assert_eq!(buys(&s, &[]), Some(Buys::Enough { aim: Aim::Crew(Crew::Snowman), count: 2 }));
}

#[test]
fn what_a_row_promises_is_what_hiring_adds() {
    let mut s = with_crew(Crew::Snowman, 24);
    (s.bricks.stars, s.bricks.pages, s.rank.prestige) = (3, 2, 1);
    for (crew, k) in [(Crew::Snowman, 1), (Crew::Snowman, 10), (Crew::Kiln, 3)] {
        let said = gain_of(&s, crew, k, 2);
        let mut after = s.clone();
        after.bricks.crew[crew as usize] += k;
        let real = rate(&after, 2, false).saturating_sub(rate(&s, 2, false));
        assert!(said <= real + sh(1) && real <= said + sh(1), "{said} for {real}");
    }
    assert_eq!(crew_made(&s), sh(24 * 6 * 4 * 11 / 10));
}

#[test]
fn a_new_number_name_is_written_down_once_and_old_ones_get_no_fuss() {
    let mut s = IglooSave { shells: Shells::pow10(6), ..Default::default() };
    assert!(names_due(&s));
    names_heard(&mut s, "2026-12-23");
    assert_eq!((s.bricks.named, s.bricks.cheered, s.bricks.names.len()), (1, 1, 0));
    assert!(!names_due(&s));
    s.shells = Shells::pow10(9);
    names_heard(&mut s, "2026-12-24");
    assert_eq!((s.bricks.named, s.bricks.cheered), (2, 1));
    assert_eq!(s.bricks.names, [Named { step: 2, day: "2026-12-24".into() }]);
    // Spent and earned again: not a second time.
    s.shells = 0u32.into();
    assert!(!names_due(&s));
    s.shells = Shells::pow10(9);
    assert!(!names_due(&s));
    assert_eq!(Shells::pow10(3 * 3).name().map(|n| n.1), Some("billion"));
}

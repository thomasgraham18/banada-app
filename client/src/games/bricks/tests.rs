use banada_core::buddy::{Buddy, Card};

use super::*;

fn friend(name: &str, here: bool) -> Friend {
    let card = Card { name: "Pip".into(), buddy: Buddy::of(name), days: 3, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, pulse: vec![] };
    Friend { key: format!("key-{name}"), owner: name.into(), card, here, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, holds: vec![], at: None }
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

/// Build everything there is this Night.
fn build_all(s: &mut IglooSave, friends: &[Friend]) -> u32 {
    let mut shells = 0;
    while let Some((_, price)) = next(&s.bricks, friends) {
        s.bricks.bricks = price;
        shells += build(s, friends).unwrap().1.shells;
    }
    shells
}

#[test]
fn prices_rise_by_fifteen_in_a_hundred_rounded_up() {
    let mut s = BrickSave::default();
    let prices: Vec<u64> = (0..5)
        .map(|n| {
            s.crew[0] = n;
            crew_price(&s, Crew::Snowman)
        })
        .collect();
    assert_eq!(prices, [15, 18, 20, 23, 27]);
    s.crew = [0, 1, 0, 0, 0, 0];
    assert_eq!(crew_price(&s, Crew::Lemmings), 138, "exactly, not a brick more");
    s.crew = [u32::MAX; 6];
    assert_eq!(crew_price(&s, Crew::Kiln), u64::MAX);
}

#[test]
fn a_kind_of_crew_shows_once_the_one_before_is_in_reach() {
    let mut s = BrickSave::default();
    assert!(crew_shows(&s, Crew::Snowman) && !crew_shows(&s, Crew::Lemmings));
    s.bricks = 14;
    assert!(!crew_shows(&s, Crew::Lemmings));
    s.bricks = 15;
    assert!(crew_shows(&s, Crew::Lemmings) && !crew_shows(&s, Crew::Sled));
    assert!(!hire(&mut s, Crew::Lemmings, NOW), "shown, not affordable");
    assert!(hire(&mut s, Crew::Snowman, NOW));
    assert_eq!((s.bricks, s.count(Crew::Snowman), s.last), (0, 1, NOW));
    assert!(crew_shows(&s, Crew::Lemmings));
}

#[test]
fn taps_grow_with_age_and_tools() {
    let mut s = BrickSave { bricks: 1_000_000, ..Default::default() };
    assert_eq!([tap_power(&s, 0), tap_power(&s, 3), tap_power(&s, 99)], [1, 4, 4]);
    for _ in 0..3 {
        assert!(buy_tool(&mut s, Tool::Mittens));
    }
    assert!(!buy_tool(&mut s, Tool::Mittens), "three levels");
    assert_eq!(s.bricks, 1_000_000 - 5_550);
    assert_eq!(tap_power(&s, 0), 15);
    assert!(buy_tool(&mut s, Tool::IcePick));
    assert_eq!(tap_power(&s, 1), 17);
    s.warm_mittens = true;
    assert_eq!(tap_power(&s, 1), 34);
    s.tools = [u32::MAX; 2];
    assert_eq!(tap_power(&s, 3), (4 + 28) * 2);
}

#[test]
fn eight_taps_a_second_count() {
    let mut f = Flurry::default();
    assert_eq!((0..20).filter(|i| f.tap(i * 10)).count(), 8);
    assert!(!f.tap(999));
    assert!(f.tap(1_000), "the first tap is a second old");
}

#[test]
fn the_flurry_fills_drains_and_runs_out() {
    let mut f = Flurry::default();
    for i in 0..5 {
        f.tap(i * 200);
    }
    f.pass(3_999);
    assert_eq!(f.meter, 4);
    f.pass(1);
    assert_eq!(f.meter, 3);
    f.pass(60_000);
    assert_eq!(f.meter, 0);
    for i in 0..19 {
        f.tap(100_000 + i * 200);
    }
    assert!(!f.on());
    f.tap(200_000);
    assert!(f.on() && f.meter == FLURRY_TAPS);
    f.tap(200_500);
    assert_eq!((f.pass(45_000), f.on()), (45_000, true));
    assert_eq!((f.pass(45_000), f.on(), f.meter), (15_000, false, 0));
}

#[test]
fn the_crew_works_with_stars_visitors_and_flurries() {
    let mut s = with_crew(Crew::Snowman, 10);
    assert_eq!(rate(&s.bricks, 0, false), 60);
    s.bricks.stars = 2;
    assert_eq!((base_rate(&s.bricks), rate(&s.bricks, 2, false), rate(&s.bricks, 2, true)), (72, 78, 156));
    s.bricks.stars = 0;
    // A second at a brick a second, in pieces: nothing is lost.
    for _ in 0..1000 {
        work(&mut s, 1, 0, 0);
    }
    assert_eq!(s.bricks.bricks, 1);
    s.bricks.bricks = 0;
    assert_eq!(work(&mut s, 60_000, 30_000, 0).bricks, 90);
    assert_eq!(work(&mut s, 60_000, 0, 2).bricks, 66);
}

#[test]
fn away_is_capped_and_a_day_holds_only_a_day() {
    let mut s = with_crew(Crew::Snowman, 1);
    let away = back(&mut s, NOW + 30 * HOUR).unwrap();
    assert_eq!((away.seconds, away.gain.bricks), (8 * HOUR, 6 * 60 * 8));
    assert!(away.gain.shells >= economy::BRICKS_DAY);
    // Looking often loses nothing.
    let mut now = NOW + 30 * HOUR;
    for _ in 0..10 {
        now += HOUR;
        assert_eq!(back(&mut s, now).unwrap().seconds, HOUR);
    }
    s.bricks.long_nights = 9;
    assert_eq!(away_cap(&s.bricks), 12 * HOUR);
    now += 20 * HOUR;
    // 18 hours are paid: 6 are left of the day, then nothing.
    assert_eq!(back(&mut s, now).unwrap().seconds, 6 * HOUR);
    now += HOUR;
    assert_eq!(back(&mut s, now), None);
    // The next day pays again.
    economy::opened(&mut s, 2);
    assert_eq!(back(&mut s, now + 600).unwrap().gain.bricks, 60);
}

#[test]
fn a_short_gap_is_only_work() {
    let mut s = with_crew(Crew::Snowman, 10);
    assert_eq!(back(&mut s, NOW + 59), None);
    assert_eq!((s.bricks.bricks, s.today.away), (59, 0));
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
        s.bricks.bricks = price;
        build(&mut s, &two).unwrap();
        order.push((l, price));
    }
    use Landmark::*;
    assert_eq!(
        order,
        [(Igloo, 200), (Lanterns, 2_000), (Hut, 15_000), (Guests, 25_000), (Guests, 40_000), (Depot, 250_000), (Cocoa, 1_500_000), (Lighthouse, 10_000_000), (Tower, 100_000_000)]
    );
    s.bricks.night = 2;
    s.bricks.built.clear();
    assert_eq!(price(&s.bricks, Igloo), 1_000);
    assert_eq!(price(&s.bricks, Guests), 320_000);
    s.bricks.built = vec![Igloo, Lanterns, Hut, Depot, Cocoa];
    assert_eq!(next(&s.bricks, &two), Some((Rink, 20_000_000)));
    s.bricks.night = 3;
    s.bricks.built = vec![Igloo, Lanterns, Hut, Depot, Cocoa, Rink, Lighthouse];
    assert_eq!(next(&s.bricks, &two), Some((HotSpring, 1_000_000_000)));
    s.bricks.night = u32::MAX;
    assert_eq!(price(&s.bricks, Tower), u64::MAX);
}

#[test]
fn guest_igloos_are_for_up_to_ten_friends_and_never_block() {
    let mut s = IglooSave::default();
    build_all(&mut s, &[]);
    assert!(can_thaw(&s.bricks) && s.bricks.guests.is_empty());
    let shells = s.shells;
    // Friends who turn up later still get theirs.
    let many = friends(13);
    assert_eq!(build_all(&mut s, &many), 10 * 20);
    assert_eq!((s.bricks.guests.len(), s.shells), (10, shells + 200));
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
    assert_eq!(wave(&mut s).unwrap().bricks, 600);
    assert_eq!(wave(&mut s), None, "once a day");
    economy::opened(&mut s, 2);
    assert!(wave(&mut s).is_some());
}

#[test]
fn shells_are_paid_once_even_after_a_thaw() {
    let mut s = IglooSave::default();
    let ten = friends(10);
    assert_eq!(build_all(&mut s, &ten), 25 + 50 + 75 + 200 + 100 + 150 + 250 + 400);
    assert_eq!(thaw(&mut s, Memory::WarmMittens, 30).unwrap().shells, economy::FIRST_THAW);
    assert_eq!(build_all(&mut s, &ten), 0, "the ice rink pays nothing either");
    assert_eq!(thaw(&mut s, Memory::LongNights, 60).unwrap().shells, 0);
}

#[test]
fn a_day_pays_fifteen_and_twenty_five_once() {
    let mut s = IglooSave::default();
    economy::opened(&mut s, 1);
    s.shells = 0u32.into();
    assert_eq!(tap(&mut s, 0), Gain { bricks: 1, shells: 15 });
    assert_eq!(tap(&mut s, 0).shells, 0);
    // With no crew a load is sixty bricks: three of them by tapping.
    let paid: u32 = (0..200).map(|_| tap(&mut s, 0).shells).sum();
    assert_eq!((paid, s.today.loads), (25, 3));
    assert_eq!(order(&s), (3, 1.0));
    economy::opened(&mut s, 2);
    assert_eq!((s.today.loads, tap(&mut s, 0).shells), (0, 15));
}

#[test]
fn a_load_is_twenty_minutes_of_the_crew() {
    let mut s = with_crew(Crew::Lemmings, 2);
    assert_eq!(load(&s.bricks), 1_200);
    work(&mut s, 30 * 60_000, 0, 0);
    assert_eq!((s.today.loads, s.today.load_made), (1, 600));
    assert_eq!(work(&mut s, 30 * 60_000, 0, 0).shells, economy::BRICKS_ORDER);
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
    (s.bricks.bricks, s.bricks.tools, s.bricks.crew) = (999, [2, 1], [7, 3, 0, 0, 0, 0]);
    let shells = s.shells;
    thaw(&mut s, Memory::EarlyRisers, 40).unwrap();
    let b = &s.bricks;
    // Seven landmarks and the two guest igloos as one.
    assert_eq!((b.stars, b.night, b.bricks, b.tools, b.crew), (8, 2, 0, [0, 0], [5, 0, 0, 0, 0, 0]));
    assert!(b.built.is_empty() && b.guests.len() == 2);
    assert_eq!(b.globes, [Globe { night: 1, day: 40, landmarks: 8, friends: vec!["F0".into(), "F1".into()] }]);
    assert_eq!(s.shells, shells + 200);
    build_all(&mut s, &two);
    thaw(&mut s, Memory::EarlyRisers, 70).unwrap();
    assert_eq!((s.bricks.count(Crew::Snowman), s.bricks.stars), (10, 17), "they stack; the rink counts");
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
    (b.bricks, b.carry, b.stars, b.night, b.last) = (u64::MAX, u64::MAX, u32::MAX, u32::MAX, 1);
    (b.crew, b.tools, b.early_risers, b.long_nights, b.guests_paid) = ([u32::MAX; 6], [u32::MAX; 2], u32::MAX, u32::MAX, u32::MAX);
    b.built = vec![Landmark::Tower];
    (s.shells, s.today.load_made, s.today.loads, s.today.away) = (u32::MAX.into(), u64::MAX, u32::MAX, 0);
    assert!(rate(&s.bricks, usize::MAX, true) > 0);
    work(&mut s, u64::MAX, u64::MAX, usize::MAX);
    tap(&mut s, u32::MAX);
    back(&mut s, 100_000);
    wave(&mut s);
    order(&s);
    next(&s.bricks, &friends(1));
    build(&mut s, &friends(1));
    hire(&mut s.bricks, Crew::Kiln, 5);
    thaw(&mut s, Memory::EarlyRisers, u32::MAX).unwrap();
    assert_eq!((s.shells.up_to_u32(), s.bricks.night, s.bricks.stars), (u32::MAX, u32::MAX, u32::MAX));
    let mut f = Flurry::default();
    f.tap(u64::MAX);
    f.pass(u64::MAX);
}

//! The count's times are the approved page's, to the millisecond.

use super::*;

const TOP: u32 = 200;

/// The page's `at`, in seconds after the first step.
fn page(n: usize, secs: f64) -> Vec<f64> {
    let w: Vec<f64> = (0..n).map(|i| 1.0 - 0.62 * (i as f64 / (n - 1) as f64).powf(0.8)).collect();
    let sum: f64 = w.iter().sum();
    let mut at = vec![0.0];
    for i in 1..n {
        at.push(at[i - 1] + w[i - 1] / sum * secs);
    }
    at
}

#[test]
fn the_tiers_begin_at_half_one_and_two_and_a_half_top_bets() {
    let got: Vec<u8> = [0, 99, 100, 199, 200, 499, 500, 5000].map(|g| tier(g, TOP)).to_vec();
    assert_eq!(got, [0, 0, 1, 1, 2, 2, 3, 3]);
}

#[test]
fn every_tier_keeps_the_pages_times() {
    for (gain, n, secs, breath, lead) in [(40, 5, 0.6, 0.0, 0.0), (100, 10, 1.1, 0.09, 0.3), (275, 15, 1.9, 0.17, 0.3), (600, 20, 2.9, 0.26, 0.3)] {
        let count = Count::new(0, gain, &[gain], TOP, 10.0, true);
        assert_eq!(count.steps.len(), n);
        for (step, want) in count.steps.iter().zip(page(n, secs)) {
            assert!((step.at - (10.0 + lead + want)).abs() < 1e-6, "{gain}: {} for {want}", step.at - 10.0);
        }
        let last = count.steps[n - 1].at;
        // (A small win's one flight may be a moment later than its last note.)
        let lands = if gain < 100 { last.max(10.0 + SMALL_FLIGHT) } else { last + breath };
        assert!((count.lands - lands).abs() < 1e-6, "{gain}: {}", count.lands - 10.0);
    }
    // The milliseconds themselves, for the biggest.
    let ms: Vec<i64> = Count::new(0, 600, &[600], TOP, 0.0, true).steps.iter().map(|s| (s.at * 1000.0).round() as i64).collect();
    assert_eq!(ms, [300, 521, 728, 926, 1115, 1297, 1470, 1636, 1795, 1947, 2093, 2231, 2364, 2489, 2609, 2722, 2830, 2931, 3027, 3116]);
}

#[test]
fn it_ends_exactly_on_what_is_paid_and_the_shares_add_up() {
    let mut random = 11u64;
    let mut roll = move |n: u64| {
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % n
    };
    for _ in 0..3000 {
        let piles: Vec<u64> = (0..roll(25)).map(|_| 1 + roll(900)).collect();
        let (from, to) = (roll(50), 50 + roll(3000));
        let count = Count::new(from, to, &piles, TOP, 5.0, roll(5) > 0);
        assert!(count.steps.len() >= piles.len().max(5));
        assert_eq!(count.steps.last().map(|s| s.shown), Some(to));
        assert!(count.steps.windows(2).all(|w| w[0].shown <= w[1].shown && w[0].at <= w[1].at));
        for (k, &gain) in piles.iter().enumerate() {
            let paid: u64 = count.steps.iter().filter_map(|s| s.pile).filter(|p| p.0 == k).map(|p| p.1).sum();
            assert_eq!(paid, gain, "{count:?}");
        }
        assert!(count.lands >= count.steps.last().map_or(0.0, |s| s.at));
        assert_eq!(count.shown(count.lands), to);
        assert!(count.lands > 5.0 || count.shown(5.0) == to);
    }
}

#[test]
fn a_skip_at_any_moment_ends_it_there() {
    for gain in [40, 150, 300, 800] {
        let whole = Count::new(0, gain, &[gain / 2, gain - gain / 2], TOP, 1.0, true);
        let mut now = 1.0;
        while now < whole.lands {
            let mut count = whole.clone();
            assert!(count.skip(now));
            assert_eq!((count.lands, count.shown(now), count.done(now)), (now, gain, count.steps.len()));
            assert!(count.steps.iter().all(|s| s.at <= now));
            assert!(!count.skip(now + 0.1));
            now += 0.05;
        }
    }
}

#[test]
fn a_small_win_is_as_quick_as_it_was_however_many_piles_it_pays() {
    for piles in 1..=12 {
        let count = Count::new(0, 90, &vec![7; piles], TOP, 0.0, true);
        assert!(count.lands <= 0.62 + 0.1, "{piles}: {}", count.lands);
    }
}

#[test]
fn it_burns_from_two_and_a_half_top_bets() {
    let count = Count::new(0, 600, &[600], TOP, 0.0, true);
    let at = count.burns_at().unwrap_or(f64::NAN);
    assert!(count.shown(at) >= 500 && count.shown(at - 0.001) < 500);
    assert_eq!(Count::new(0, 499, &[499], TOP, 0.0, true).burns_at(), None);
}

/// The slow turn: only a round still open, never two close together, uneven,
/// and about one round in fifteen to twenty, also for someone who always bets
/// the same big amount. His hidden card is not even handed to it.
#[test]
fn the_slow_turn_is_rare_and_only_for_an_open_round() {
    let mut roll = 0x2545_F491_4F6C_DD1Du64;
    let mut random = move || {
        roll ^= roll << 13;
        roll ^= roll >> 7;
        roll ^= roll << 17;
        roll
    };
    let card = |r: u64| Card((r % 52) as u8);
    // (name, hands, flat: false for a bet that wanders)
    for (name, places, flat) in [("max, one hand", 1, true), ("max, three hands", 3, true), ("wandering", 1, false)] {
        let mut reveal = Reveal::default();
        let (mut shown, rounds, mut last) = (0u64, 40_000u64, 0u64);
        let mut gaps = std::collections::BTreeSet::new();
        for n in 0..rounds {
            let up = card(random() >> 11);
            let bet = if flat { 200 } else { 5 + (random() >> 9) % 196 };
            let mut hands: Vec<(Vec<Card>, u64)> = (0..places).map(|_| (vec![card(random() >> 11), card(random() >> 11)], bet)).collect();
            for (cards, stake) in &mut hands {
                let (t, soft) = rules::total(cards);
                if !soft && (t == 10 || t == 11) {
                    *stake *= 2;
                    cards.push(card(random() >> 11));
                    continue;
                }
                loop {
                    let (t, soft) = rules::total(cards);
                    let low = up.value() <= 6 && up.rank() != 1;
                    if (soft && t >= 18) || (!soft && (t >= 17 || t >= 12 && low)) {
                        break;
                    }
                    cards.push(card(random() >> 11));
                }
            }
            let mine: Vec<Mine> = hands.iter().map(|(c, s)| (c.as_slice(), *s, false)).collect();
            if reveal.slow(n, up, &mine, random()) {
                assert!(hands.iter().any(|(c, _)| rules::total(c).0 <= 21), "nothing stands");
                if shown > 0 {
                    assert!(n - last >= 9, "{name}: {} apart", n - last);
                    gaps.insert(n - last);
                }
                (shown, last) = (shown + 1, n);
            }
        }
        let every = rounds as f64 / shown as f64;
        println!("{name}: one in {every:.1}");
        assert!((14.0..22.0).contains(&every) && gaps.len() > 10, "{name}: one in {every:.1}, {} gaps", gaps.len());
    }
    // A twenty against his six is as good as won: no drama.
    let twenty = [Card(9), Card(22)];
    let mut reveal = Reveal::default();
    assert!((0..300).all(|n| !reveal.slow(n, Card(5), &[(&twenty, 200, false)], n * 3)));
}

/// The look under his card comes about every other time it could, with its own
/// timing each time.
#[test]
fn his_look_keeps_no_count() {
    use super::super::habit;
    let rolls: Vec<u64> = (0..4000u64).map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15)).map(|r| r ^ (r >> 31)).collect();
    let looks = rolls.iter().filter(|&&r| habit(r).is_some()).count();
    assert!((1850..2150).contains(&looks), "{looks}");
    for (after, long) in rolls.iter().filter_map(|&r| habit(r)) {
        assert!((0.0..0.7).contains(&after) && (0.95..1.4).contains(&long), "{after} {long}");
    }
}

/// Poker's chips leave the pot and come to your stack one note at a time, and
/// none of them is lost on the way, however short the count is made.
#[test]
fn what_is_paid_leaves_flies_and_arrives() {
    for gain in [40u64, 150, 300, 800, 5000] {
        for secs in [f64::INFINITY, 1.6, 0.4] {
            let whole = Count::new(0, gain, &[gain], TOP, 1.0, true);
            let count = whole.clone().within(secs);
            assert!(count.lands - 1.0 <= secs + 1e-9 && count.lands <= whole.lands + 1e-9, "{gain} {secs}");
            assert!(count.steps.windows(2).all(|w| w[0].at <= w[1].at) && count.steps.iter().all(|s| s.at <= count.lands + 1e-9));
            assert_eq!((count.to_leave(count.lands), count.arrived(count.lands), count.shown(count.lands)), (0, gain, gain));
            let (mut now, mut before) = (1.0, (u64::MAX, 0));
            while now < count.lands {
                let at = (count.to_leave(now), count.arrived(now));
                assert!(at.0 + at.1 <= gain && at.0 <= before.0 && at.1 >= before.1, "{gain} at {now}: {at:?} after {before:?}");
                (before, now) = (at, now + 0.01);
            }
        }
    }
}

use super::*;

/// The open card of each column: 2 to 10, then the ace. As `Card`s by rank.
const OPEN: [u8; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 0];

/// Cards by rank (0 the ace, 9 the ten, 12 the king).
fn cards(ranks: &[u8]) -> Vec<blackjack::Card> {
    ranks.iter().map(|&r| blackjack::Card(r)).collect()
}

/// The moves against 2 3 4 5 6 7 8 9 10 A: H hit, S stand, D double, P split,
/// R surrender.
fn row(ranks: &[u8], double: bool, split: bool, surrender: bool) -> String {
    let hand = cards(ranks);
    OPEN.iter()
        .map(|&up| match by_the_book(&hand, blackjack::Card(up), double, split, surrender) {
            Move::Hit => 'H',
            Move::Stand => 'S',
            Move::Double => 'D',
            Move::Split => 'P',
            Move::Surrender => 'R',
        })
        .collect()
}

#[test]
fn the_book_for_hard_hands() {
    //                              2345678910A
    for (hand, first, later) in [
        (&[1, 2][..], "HHHHHHHHHH", "HHHHHHHHHH"), // 5
        (&[1, 3], "HHHHHHHHHH", "HHHHHHHHHH"),     // 6
        (&[1, 4], "HHHHHHHHHH", "HHHHHHHHHH"),     // 7
        (&[2, 4], "HHHHHHHHHH", "HHHHHHHHHH"),     // 8
        (&[2, 5], "HDDDDHHHHH", "HHHHHHHHHH"),     // 9
        (&[3, 5], "DDDDDDDDHH", "HHHHHHHHHH"),     // 10
        (&[4, 5], "DDDDDDDDDH", "HHHHHHHHHH"),     // 11
        (&[9, 1], "HHSSSHHHHH", "HHSSSHHHHH"),     // 12
        (&[9, 2], "SSSSSHHHHH", "SSSSSHHHHH"),     // 13
        (&[9, 3], "SSSSSHHHHH", "SSSSSHHHHH"),     // 14
        (&[9, 4], "SSSSSHHHRH", "SSSSSHHHHH"),     // 15
        (&[9, 5], "SSSSSHHRRR", "SSSSSHHHHH"),     // 16
        (&[9, 6], "SSSSSSSSSS", "SSSSSSSSSS"),     // 17
        (&[9, 7], "SSSSSSSSSS", "SSSSSSSSSS"),     // 18
        (&[9, 8], "SSSSSSSSSS", "SSSSSSSSSS"),     // 19
        (&[12, 10, 0], "SSSSSSSSSS", "SSSSSSSSSS"), // 21 of three
    ] {
        // Two cards with everything open, and with nothing open.
        assert_eq!(row(hand, true, true, true), first, "{hand:?}");
        assert_eq!(row(hand, false, false, false), later, "{hand:?}, nothing open");
    }
}

#[test]
fn the_book_for_soft_hands() {
    //                             2345678910A
    for (other, first, later) in [
        (1, "HHHDDHHHHH", "HHHHHHHHHH"), // A2
        (2, "HHHDDHHHHH", "HHHHHHHHHH"), // A3
        (3, "HHDDDHHHHH", "HHHHHHHHHH"), // A4
        (4, "HHDDDHHHHH", "HHHHHHHHHH"), // A5
        (5, "HDDDDHHHHH", "HHHHHHHHHH"), // A6
        (6, "SDDDDSSHHH", "SSSSSSSHHH"), // A7: stands where it can't double
        (7, "SSSSSSSSSS", "SSSSSSSSSS"), // A8
        (8, "SSSSSSSSSS", "SSSSSSSSSS"), // A9
    ] {
        assert_eq!(row(&[0, other], true, true, true), first, "A and {other}");
        assert_eq!(row(&[0, other], false, false, false), later, "A and {other}, nothing open");
    }
}

#[test]
fn the_book_for_pairs_and_what_it_falls_back_to() {
    //                            2345678910A
    for (rank, split, unsplit) in [
        (1, "PPPPPPHHHH", "HHHHHHHHHH"),  // 2,2
        (2, "PPPPPPHHHH", "HHHHHHHHHH"),  // 3,3
        (3, "HHHPPHHHHH", "HHHHHHHHHH"),  // 4,4
        (4, "DDDDDDDDHH", "DDDDDDDDHH"),  // 5,5
        (5, "PPPPPHHHHH", "HHSSSHHHHH"),  // 6,6: else 12
        (6, "PPPPPPHHHH", "SSSSSHHHRH"),  // 7,7: else 14, which hits the ten
        (7, "PPPPPPPPPP", "SSSSSHHRRR"),  // 8,8: else 16
        (8, "PPPPPSPPSS", "SSSSSSSSSS"),  // 9,9
        (9, "SSSSSSSSSS", "SSSSSSSSSS"),  // 10,10
        (0, "PPPPPPPPPP", "HHHHHHHHHH"),  // A,A: else a soft 12
    ] {
        // 7,7 is not given up: 14 never is.
        let unsplit = if rank == 6 { "SSSSSHHHHH" } else { unsplit };
        assert_eq!(row(&[rank, rank], true, true, true), split, "pair of {rank}");
        assert_eq!(row(&[rank, rank], true, false, true), unsplit, "pair of {rank}, no split");
    }
    // A ten and a king are a pair by their value.
    assert_eq!(row(&[9, 12], true, true, true), "SSSSSSSSSS");
    // 8,8 is split rather than given up, also where surrender is open; where
    // neither is, it hits the 9, the ten and the ace.
    assert_eq!(row(&[7, 7], false, true, true), "PPPPPPPPPP");
    assert_eq!(row(&[7, 7], false, false, false), "SSSSSHHHHH");
    // No surrender: 16 and 15 hit.
    assert_eq!(row(&[9, 5], true, true, false), "SSSSSHHHHH");
    assert_eq!(row(&[9, 4], true, true, false), "SSSSSHHHHH");
    // No double: soft 18 stands against 3 to 6, the others hit.
    assert_eq!(row(&[0, 6], false, true, true), "SSSSSSSHHH");
    assert_eq!(row(&[4, 5], false, true, true), "HHHHHHHHHH");
}

#[test]
fn playing_by_the_book_costs_about_half_a_percent() {
    // The real table: its shoe, its doubles, splits and surrender.
    let mut run = twentyone(2026);
    run.run(4_000_000);
    let t = run.tally();
    let cost = (t.put as f64 - t.back as f64) / (t.hands as f64 * f64::from(BET));
    println!("by the book costs {:.3} % of the bet", cost * 100.0);
    assert!((0.003..0.007).contains(&cost), "{cost}");
}

#[test]
fn the_math_hangs_together() {
    let m = twentyone_math();
    println!("{m:?}");
    assert!((m.won + m.lost + m.pushed + m.surrendered - 1.0).abs() < 1e-9);
    // A casino table with these rules keeps about a third of a percent of the bet.
    assert!(m.back > 0.994 && m.back < 0.999, "{}", m.back);
    assert!(m.per_round > 1.0 && m.per_round < 1.05);
    assert_eq!(HOLDEM_MADE.iter().sum::<u64>(), HOLDEM_TOTAL);
}

#[test]
fn the_same_number_gives_the_same_cards() {
    let (mut a, mut b) = (twentyone(7), twentyone(7));
    a.run(3000);
    for _ in 0..3 {
        b.run(1000);
    }
    assert_eq!(a.tally(), b.tally());
    assert_eq!(a.tally().hands, 3000);
    let t = a.tally();
    assert_eq!(t.won + t.lost + t.pushed + t.surrendered, t.played);
    let mut c = twentyone(8);
    c.run(3000);
    assert_ne!(a.tally(), c.tally());

    let (mut a, mut b) = (holdem(7), holdem(7));
    a.run(2000);
    b.run(1500);
    b.run(500);
    assert_eq!(a.tally(), b.tally());
    assert_eq!(a.tally().made.iter().sum::<u64>(), 2000);
}

/// `got` of `n` against a share `p`, in standard errors.
fn errors(got: u64, n: u64, p: f64) -> f64 {
    (got as f64 / n as f64 - p) / (p * (1.0 - p) / n as f64).sqrt()
}

#[track_caller]
fn near(name: &str, got: u64, n: u64, p: f64) {
    let z = errors(got, n, p);
    assert!(z.abs() < 4.0, "{name}: {got} of {n} is {}, the math says {p} ({z:.1} standard errors)", got as f64 / n as f64);
}

#[test]
fn igloo_21_played_out_agrees_with_the_math() {
    let m = twentyone_math();
    let mut run = twentyone(2026);
    // Sums for the spread of what a round returns beyond the math's share.
    let (mut sum, mut squares) = (0.0, 0.0);
    let rounds = 200_000u64;
    for _ in 0..rounds {
        let before = *run.tally();
        run.run(1);
        let (put, back) = (run.tally().put - before.put, run.tally().back - before.back);
        let over = back as f64 - m.back * put as f64;
        sum += over;
        squares += over * over;
    }
    let t = run.tally();
    near("won", t.won, t.played, m.won);
    near("lost", t.lost, t.played, m.lost);
    near("pushed", t.pushed, t.played, m.pushed);
    near("surrendered", t.surrendered, t.played, m.surrendered);
    near("naturals", t.naturals, t.hands, m.naturals);
    near("naturals paid", t.naturals_paid, t.hands, m.naturals_paid);
    near("walrus busts", t.dealer_busts, t.hands, m.walrus_busts);
    near("busts when he plays", t.dealer_busts, t.dealer_played, m.dealer_busts);
    for up in t.up {
        near("open card", up, t.hands, 1.0 / 13.0);
    }
    let n = rounds as f64;
    let mean = sum / n;
    let z = mean / ((squares / n - mean * mean) / n).sqrt();
    println!("return {} against {} ({z:.1} standard errors)", t.back as f64 / t.put as f64, m.back);
    assert!(z.abs() < 4.0, "return {z:.1}");
}

#[test]
fn holdem_played_out_agrees_with_the_math() {
    let mut run = holdem(2026);
    run.run(200_000);
    let t = run.tally();
    for (i, (got, of)) in t.made.iter().zip(HOLDEM_MADE).enumerate() {
        near(&format!("category {i}"), *got, t.hands, of as f64 / HOLDEM_TOTAL as f64);
    }
    near("pocket pairs", t.pocket_pairs, t.hands, 1.0 / 17.0);
}

/// The page's "simulated" column, played out again:
/// `cargo test --release -p banada-core odds -- --ignored --nocapture`
#[test]
#[ignore]
fn twenty_million_hands_of_each() {
    let each = (SIM_HANDS / SIM_LANES) as u32;
    let lanes: Vec<_> = (1..=SIM_LANES)
        .map(|seed| {
            std::thread::spawn(move || {
                let (mut a, mut b) = (twentyone(seed), holdem(seed));
                a.run(each);
                b.run(each);
                (*a.tally(), *b.tally())
            })
        })
        .collect();
    let (mut t, mut h) = (Twentyone::default(), Holdem::default());
    for lane in lanes {
        let (a, b) = lane.join().unwrap();
        t.add(&a);
        h.add(&b);
    }
    println!("{t:?}\n{h:?}");
    let m = twentyone_math();
    let row = |name: &str, got: u64, n: u64, p: f64| println!("{name:24} math {:10.5}%  simulated {:10.5}%  {:+.1} se", p * 100.0, got as f64 / n as f64 * 100.0, errors(got, n, p));
    row("won", t.won, t.played, m.won);
    row("lost", t.lost, t.played, m.lost);
    row("pushed", t.pushed, t.played, m.pushed);
    row("surrendered", t.surrendered, t.played, m.surrendered);
    row("naturals", t.naturals, t.hands, m.naturals);
    row("naturals paid", t.naturals_paid, t.hands, m.naturals_paid);
    row("walrus busts (rounds)", t.dealer_busts, t.hands, m.walrus_busts);
    row("walrus busts (played)", t.dealer_busts, t.dealer_played, m.dealer_busts);
    println!("return: math {:.5}  simulated {:.5}", m.back, t.back as f64 / t.put as f64);
    println!("hands a round: math {:.5}  simulated {:.5}", m.per_round, t.played as f64 / t.hands as f64);
    for (rank, got) in t.up.iter().enumerate() {
        row(&format!("open card {}", rank + 1), *got, t.hands, 1.0 / 13.0);
    }
    for (i, (got, of)) in h.made.iter().zip(HOLDEM_MADE).enumerate() {
        row(&format!("holdem category {i}"), *got, h.hands, of as f64 / HOLDEM_TOTAL as f64);
    }
    row("pocket pair", h.pocket_pairs, h.hands, 1.0 / 17.0);
    assert_eq!((t, h), (SIM_TWENTYONE, SIM_HOLDEM), "the page shows other numbers");
}

#[test]
fn plinko_adds_up() {
    let ways: Vec<u64> = (0..=12).map(plinko_ways).collect();
    assert_eq!(ways, [1, 12, 66, 220, 495, 792, 924, 792, 495, 220, 66, 12, 1]);
    assert_eq!(ways.iter().sum::<u64>(), 4096);
    assert_eq!(format!("{:.1} {:.1}", plinko_back() * 100.0, plinko_back_with_arch() * 100.0), "89.3 98.2");
}

#[test]
fn a_plinko_run_is_the_games_own_draw() {
    let (mut a, mut b) = (plinko(5), plinko(5));
    a.run(1_000);
    b.run(400);
    b.run(600);
    assert_eq!(a.tally(), b.tally());
    let t = a.tally();
    assert_eq!((t.drops, t.pours, t.slots.iter().sum::<u64>(), t.put), (1_000, 3, 1_000, 30_000));
    // The first chip is the draw's first path.
    let mut one = plinko(5);
    one.run(1);
    assert_eq!(one.tally().slots[crate::plinko::path(5, 1).count_ones() as usize], 1);
}

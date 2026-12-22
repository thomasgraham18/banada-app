use super::*;

#[test]
fn the_book_for_this_table() {
    use Move::*;
    // (total, soft, pair, up, the move on two cards, the move on more)
    for (total, soft, pair, up, two, more) in [
        (16, false, None, 10, Surrender, Hit),
        (16, false, None, 1, Surrender, Hit),
        (15, false, None, 10, Surrender, Hit),
        (15, false, None, 1, Hit, Hit),
        (16, false, Some(8), 10, Split, Hit),
        (12, true, Some(1), 1, Split, Hit),
        (20, false, Some(10), 6, Stand, Stand),
        (10, false, Some(5), 6, Double, Hit),
        (11, false, None, 10, Double, Hit),
        (11, false, None, 1, Hit, Hit),
        (18, true, None, 2, Stand, Stand),
        (18, true, None, 6, Double, Stand),
        (18, true, None, 9, Hit, Hit),
        (12, false, None, 3, Hit, Hit),
        (13, false, None, 2, Stand, Stand),
    ] {
        assert_eq!(basic(total, soft, pair, up, true, true, true), two, "{total} {soft} {pair:?} vs {up}");
        assert_eq!(basic(total, soft, None, up, false, false, false), more, "{total} {soft} vs {up}, later");
    }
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

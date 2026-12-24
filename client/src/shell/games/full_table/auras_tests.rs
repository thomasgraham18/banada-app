use super::*;

fn places() -> Places {
    Places::long(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(1240.0, 900.0)))
}

fn play(a: &mut Auras, read: Read) {
    for _ in 0..30 {
        a.begin(a.now + 1.0 / 60.0);
        for i in 0..5 {
            a.chip(pos2(200.0, 600.0 - i as f32 * 5.0), 60.0, 5.0);
        }
        a.bet(Kind::Main, pos2(620.0, 600.0), 50.0, 5.0);
        a.survey();
        a.step(&read, &places(), 1.0 / 60.0, false);
    }
}

fn read(phase: Phase, riding: u64, wins: u32, net: i64) -> Read {
    Read { phase, round: 1, riding, top: 200, drawn: 2, net, wins: Some(wins) }
}

#[test]
fn heat_goes_by_one_top_bet_and_by_wins_in_a_row() {
    assert_eq!([0, 195, 200, 395, 400, 600, 5000].map(|n| money(n, 200)), [0, 0, 1, 1, 2, 3, 3]);
    assert_eq!([0, 2, 3, 4, 5, 7, 8, 30].map(run), [0, 0, 1, 1, 2, 2, 3, 3]);
}

#[test]
fn a_huge_round_beats_only_while_he_draws_and_keeps_its_heat_while_it_is_paid() {
    let mut a = Auras::default();
    play(&mut a, read(Phase::Bet, 0, 0, 0));
    assert!(!a.live);
    play(&mut a, read(Phase::Play, 600, 0, 0));
    assert_eq!(a.was, Level { money: 3, run: 0, beat: false });
    assert!(a.tall > 1.0 && a.tops.len() == 1);
    play(&mut a, read(Phase::Walrus, 600, 0, 0));
    assert!(a.was.beat && a.dark > 0.5);
    play(&mut a, read(Phase::Result, 0, 1, 1));
    assert_eq!(a.was, Level { money: 3, run: 0, beat: false });
    assert!(!a.snuffed && a.puffs.is_empty());
    play(&mut a, read(Phase::Bet, 0, 1, 0));
    assert_eq!(a.was, Level::default());
}

#[test]
fn a_lost_run_goes_out_in_smoke_until_the_next_bets() {
    let mut a = Auras::default();
    play(&mut a, read(Phase::Play, 50, 5, 0));
    assert_eq!(a.was.run, 2);
    play(&mut a, read(Phase::Result, 50, 0, -1));
    assert!(a.snuffed && !a.puffs.is_empty() && a.was == Level::default());
    play(&mut a, read(Phase::Bet, 400, 0, 0));
    assert!(!a.snuffed && a.was.money == 2);
}

#[test]
fn a_small_loss_makes_no_smoke_and_without_a_history_wins_are_counted_here() {
    let mut a = Auras::default();
    for round in 1..=3 {
        play(&mut a, Read { round, wins: None, ..read(Phase::Play, 50, 0, 0) });
        play(&mut a, Read { round, wins: None, ..read(Phase::Result, 50, 0, 1) });
    }
    assert_eq!((a.wins, a.was.run), (3, 1));
    let mut a = Auras::default();
    play(&mut a, read(Phase::Play, 50, 0, 0));
    play(&mut a, read(Phase::Result, 50, 0, -1));
    assert!(a.puffs.is_empty() && !a.snuffed);
}

#[test]
fn the_mask_marks_what_burns_and_what_stays_clear() {
    let mut a = Auras::default();
    let p = places();
    a.chip(pos2(200.0, 600.0), 60.0, 5.0);
    a.bet(Kind::Main, pos2(620.0, 600.0), 50.0, 5.0);
    a.bet(Kind::Side, pos2(720.0, 600.0), 30.0, 5.0);
    a.bet(Kind::Theirs, pos2(900.0, 600.0), 30.0, 5.0);
    let at = |a: &Auras, x: f32| {
        let m = &a.mask;
        m.cells[(600.0 / 900.0 * m.size[1] as f32) as usize * m.size[0] + (x / 1240.0 * m.size[0] as f32) as usize]
    };
    a.mask(&p, true, &[]);
    assert_eq!([200.0, 620.0, 720.0, 900.0, 400.0].map(|x| at(&a, x)), [[255, 255, 0, 0], [255, 235, 255, 0], [255, 130, 160, 0], [0, 0, 255, 0], [0; 4]]);
    let first = a.mask.number;
    a.mask(&p, true, &[]);
    assert_eq!(a.mask.number, first, "nothing moved");
    a.mask(&p, false, &[]);
    assert_eq!(at(&a, 620.0), [0, 0, 255, 0]);
}

#[test]
#[ignore = "a measurement"]
fn the_time_it_takes() {
    let (mut a, p) = (Auras::default(), places());
    let start = std::time::Instant::now();
    for frame in 0..600 {
        a.begin(f64::from(frame) / 60.0);
        for i in 0..130 {
            // All of them on the move: the mask is new every frame.
            a.chip(pos2(80.0 + (i % 5) as f32 * 60.0 + frame as f32 * 0.6, 700.0 - (i / 5) as f32 * 6.0), 60.0, 5.0);
        }
        a.bet(Kind::Main, pos2(620.0, 600.0), 50.0, 5.0);
        a.survey();
        a.step(&read(Phase::Walrus, 600, 8, 0), &p, 1.0 / 60.0, false);
        a.mask(&p, true, &[]);
        a.frame(&p, 1.0 / 60.0);
    }
    println!("{:.2} ms a frame", start.elapsed().as_secs_f64() / 600.0 * 1000.0);
}

use serde_json::Value;

use super::*;
use crate::{
    buddy::Temper,
    rooms::{BotStyle, Rules},
};

/// Repeatable dice.
fn seeded(mut x: u64) -> impl FnMut(u32) -> u32 {
    move |n| {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((x >> 33) % u64::from(n)) as u32
    }
}

const TEMPERS: [Temper; 5] = [Temper::Sleepy, Temper::Nosy, Temper::Brave, Temper::Chatty, Temper::Gremlin];

#[test]
fn buddies_always_finish_a_game() {
    let mut caught = 0;
    for seed in 0..600 {
        let mut dice = seeded(seed * 7 + 1);
        let n = 2 + seed as usize % 5;
        let mut g = Game::new(n, &Value::Null, 0, &mut dice);
        let mut moves = 0;
        while Rules::winners(&g).is_none() {
            let seat = Rules::turn(&g)[0];
            let style = BotStyle { temper: TEMPERS[(seed as usize + seat) % 5], skill: (seed % 4) as u8 };
            let m = g.bot(seat, style, &mut dice);
            assert!(g.play(seat, m, 0, &mut dice), "seed {seed}: {m:?} refused in {:?}", g.phase);
            assert!(g.sock >= 0);
            moves += 1;
            assert!(moves < 2000, "seed {seed} never ends");
        }
        assert_eq!(g.round, rounds_for(n));
        let places = Rules::places(&g, n);
        assert_eq!((places.len(), &places[0]), (n, &Rules::winners(&g).unwrap()));
        let scores = g.scores();
        assert!(scores.iter().map(|s| s.sock).sum::<i32>() <= g.sock);
        caught += g.players.iter().map(|p| p.caught).sum::<u32>();
    }
    assert!(caught > 100, "buddies should catch him sometimes: {caught}");
}

#[test]
fn a_saved_game_reads_back() {
    let mut dice = seeded(3);
    let g = Game::new(4, &Value::Null, 0, &mut dice);
    let back: Game = serde_json::from_value(serde_json::to_value(&g).unwrap()).unwrap();
    assert_eq!(back.view_of(), g.view_of());
    let v: View = serde_json::from_value(serde_json::to_value(g.view_of()).unwrap()).unwrap();
    assert_eq!(v, g.view_of());
}

#[test]
fn neighbours_raise_the_rent() {
    let mut spots = [Spot::default(); SPOTS];
    spots[0].owner = Some(0);
    assert_eq!(rent(&spots, 0), 12);
    spots[1].owner = Some(0);
    assert_eq!(rent(&spots, 0), 18);
    // Spot 15 is spot 0's neighbour across the Hearth.
    spots[15].owner = Some(0);
    assert_eq!(rent(&spots, 0), 24);
    spots[0].level = 2;
    assert_eq!(rent(&spots, 0), 120);
    assert_eq!(longest_run(&spots, 0), 3);
}

#[test]
fn shouting_at_the_walrus() {
    let mut dice = seeded(1);
    let mut g = Game::new(3, &Value::Null, 0, &mut dice);
    g.players[0].cash = 200;
    // Make the first payment of the block the fiddled one.
    let mut zero = |_| 0;
    assert_eq!(g.bank(0, For::HotSpring, 40, &mut zero), 30);
    let id = g.receipts[0].id;
    assert!(g.play(2, Move::Hey { receipt: id }, 0, &mut dice), "off turn is fine");
    assert_eq!((g.players[0].cash, g.players[2].caught, g.sock), (240, 1, SOCK_START));
    assert!(!g.play(1, Move::Hey { receipt: id }, 0, &mut dice), "first shout wins");
    // An honest one costs the shouter.
    g.bank(0, For::HotSpring, 40, &mut zero);
    let before = g.players[1].cash;
    assert!(g.play(1, Move::Hey { receipt: g.receipts[1].id }, 0, &mut dice));
    assert_eq!((g.players[1].cash, g.sock), (before - PEBBLE, SOCK_START + PEBBLE));
}

#[test]
fn only_the_seat_to_move_may() {
    let mut dice = seeded(9);
    let mut g = Game::new(2, &Value::Null, 0, &mut dice);
    let other = (g.turn + 1) % 2;
    assert!(!g.play(other, Move::Roll, 0, &mut dice));
    assert!(!g.play(g.turn, Move::Buy, 0, &mut dice));
    assert!(g.play(g.turn, Move::Roll, 0, &mut dice));
}

#[test]
fn a_tab_counts_one_and_a_half_times() {
    let mut dice = seeded(2);
    let mut g = Game::new(2, &Value::Null, 0, &mut dice);
    g.players[0].cash = -41;
    assert_eq!(g.scores()[0].cash, -62);
}

#[test]
fn the_walrus_keeps_his_count_to_himself() {
    let mut dice = seeded(7);
    let mut game = Game::new(3, &serde_json::Value::Null, 0, &mut dice);
    for p in &mut game.players {
        (p.payments, p.fiddle) = (5, 2);
    }
    assert!(game.view_of().players.iter().all(|p| (p.payments, p.fiddle) == (0, 0)));
}

#[test]
fn what_mr_walrus_rules_on() {
    let mut dice = seeded(7);
    let mut game = Game::new(3, &serde_json::Value::Null, 0, &mut dice);
    assert!(Rules::moment(&game).is_none(), "nothing before the Thaw");
    game.phase = Phase::Over;
    game.players[0].cash = 900;
    assert!(Rules::moment(&game).is_none(), "everyone still has ground");
    for spot in &mut game.spots {
        spot.owner = spot.owner.filter(|&o| o != 1);
    }
    assert_eq!(Rules::moment(&game).map(|t| t.word), Some("no_ground"));
    game.players[0].skint = true;
    assert_eq!(Rules::moment(&game).map(|t| (t.word, t.about)), Some(("comeback", 0)));
    game.players[2].lodge_stays[1] = 3;
    assert_eq!(Rules::moment(&game).map(|t| (t.word, t.about, t.by, t.n)), Some(("lodge_again", 2, Some(1), 3)));
}

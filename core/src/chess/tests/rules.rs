use crate::chess::*;
use crate::holdem::Rng;

fn pos(fen: &str) -> Position {
    Position::from_fen(fen).unwrap()
}

fn mv(s: &str) -> Move {
    s.parse().unwrap()
}

fn sq(s: &str) -> Square {
    s.parse().unwrap()
}

fn perft(p: &Position, depth: u32) -> u64 {
    let mut list = Vec::with_capacity(64);
    p.legal(&mut list);
    if depth <= 1 {
        return list.len() as u64;
    }
    list.into_iter().map(|m| perft(&p.after(m), depth - 1)).sum()
}

const PERFT: [(&str, &[u64]); 12] = [
    ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", &[20, 400, 8902, 197281, 4865609]),
    ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", &[48, 2039, 97862, 4085603]),
    ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", &[14, 191, 2812, 43238, 674624]),
    ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", &[6, 264, 9467, 422333]),
    ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", &[44, 1486, 62379, 2103487]),
    ("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", &[46, 2079, 89890, 3894594]),
    ("3k4/3p4/8/K1P4r/8/8/8/8 b - - 0 1", &[18, 92, 1670, 10138, 185429, 1134888]),
    ("8/8/1k6/2b5/2pP4/8/5K2/8 b - d3 0 1", &[15, 126, 1928, 13931, 206379, 1440467]),
    ("5k2/8/8/8/8/8/8/4K2R w K - 0 1", &[15, 66, 1198, 6399, 120330, 661072]),
    ("r3k2r/1b4bq/8/8/8/8/7B/R3K2R w KQkq - 0 1", &[26, 1141, 27826, 1274206]),
    ("2K2r2/4P3/8/8/8/8/8/3k4 w - - 0 1", &[11, 133, 1442, 19174, 266199, 3821001]),
    ("8/k1P5/8/1K6/8/8/8/8 w - - 0 1", &[10, 25, 268, 926, 10857, 43261, 567584]),
];

fn run_perft(limit: u64) {
    for (fen, counts) in PERFT {
        let p = pos(fen);
        for (i, &n) in counts.iter().enumerate() {
            if n <= limit {
                assert_eq!(perft(&p, i as u32 + 1), n, "{fen} depth {}", i + 1);
            }
        }
    }
}

#[test]
fn perft_small() {
    run_perft(500_000);
}

#[test]
#[ignore = "slow: run with --release"]
fn perft_all() {
    let started = std::time::Instant::now();
    run_perft(u64::MAX);
    let total: u64 = PERFT.iter().flat_map(|p| p.1).sum();
    println!("perft: {total} leaf nodes in {:?}", started.elapsed());
}

#[test]
fn fen_goes_both_ways_and_bad_ones_are_refused() {
    for (fen, _) in PERFT {
        let p = pos(fen);
        assert_eq!(pos(&p.fen()), p, "{fen}");
    }
    assert_eq!(Position::start().fen(), PERFT[0].0);
    for bad in [
        "",
        "8/8/8/8/8/8/8/8 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K2 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K4 w - - 0 1",
        "4k3/8/8/8/8/8/8/3KK3 w - - 0 1",
        "P3k3/8/8/8/8/8/8/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 x - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w Z - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - e6 0 1",
        "4k3/4R3/8/8/8/8/8/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - - x 1",
    ] {
        assert!(Position::from_fen(bad).is_none(), "{bad}");
    }
}

#[test]
fn bad_moves_are_refused() {
    for bad in ["", "e2", "e2e9", "i2e4", "e7e8k", "e7e8p", "e2e4qq", "é2e4"] {
        assert!(bad.parse::<Move>().is_err(), "{bad}");
    }
    let mut g = Game::new();
    assert_eq!(g.play(mv("e3e4")), Err(Refused::Empty));
    assert_eq!(g.play(mv("e7e5")), Err(Refused::NotYours));
    assert_eq!(g.play(mv("e2e5")), Err(Refused::CantGoThere));
    assert_eq!(g.play(mv("e2e4q")), Err(Refused::CantGoThere));
    let mut g = Game::from_position(pos("4r1k1/8/8/8/8/8/4B3/4K3 w - - 0 1"));
    assert_eq!(g.play(mv("e2d3")), Err(Refused::InCheck));
    assert!(g.moves().is_empty());
}

fn play(g: &mut Game, moves: &str) -> Option<End> {
    for m in moves.split_whitespace() {
        g.play(mv(m)).unwrap_or_else(|e| panic!("{m}: {e:?}"));
    }
    g.end()
}

fn from(fen: &str, moves: &str) -> Game {
    let mut g = Game::from_position(pos(fen));
    play(&mut g, moves);
    g
}

#[test]
fn checkmate_and_stalemate() {
    let mut g = Game::new();
    assert_eq!(play(&mut g, "f2f3 e7e5 g2g4 d8h4"), Some(End::Won { by: Side::Black, how: How::Checkmate }));
    assert!(g.legal().is_empty());
    assert_eq!(g.play(mv("e2e4")), Err(Refused::Over));
    let g = from("7k/8/8/6Q1/8/8/8/K7 w - - 0 1", "g5g6");
    assert_eq!(g.end(), Some(End::Drawn(Draw::Stalemate)));
}

#[test]
fn threefold_counts_positions_not_moves() {
    let mut g = Game::new();
    let around = "g1f3 g8f6 f3g1 f6g8";
    assert_eq!(play(&mut g, around), None);
    assert_eq!(play(&mut g, around), Some(End::Drawn(Draw::Threefold)));
}

#[test]
fn castling_rights_split_positions() {
    let mut g = from("r3k3/8/8/8/8/8/8/4K2R w K - 0 1", "");
    // The first position could castle; the two after it cannot.
    let around = "h1h2 a8a7 h2h1 a7a8";
    assert_eq!(play(&mut g, around), None);
    assert_eq!(play(&mut g, around), None);
    assert_eq!(play(&mut g, "h1h2"), Some(End::Drawn(Draw::Threefold)));
}

#[test]
fn a_real_en_passant_splits_positions_and_a_phantom_one_does_not() {
    // Black can really take e3 once; later the same squares cannot.
    let mut g = from("4k1n1/8/8/8/3p4/8/4P3/4K1N1 w - - 0 1", "e2e4");
    assert_eq!(g.position().en_passant(), Some(sq("e3")));
    let around = "g8f6 g1f3 f6g8 f3g1";
    assert_eq!(play(&mut g, around), None);
    assert_eq!(play(&mut g, around), None);
    assert_eq!(play(&mut g, "g8f6"), Some(End::Drawn(Draw::Threefold)));
    // No pawn beside: no en passant square, so the first position counts.
    let mut g = from("4k1n1/8/8/8/8/8/4P3/4K1N1 w - - 0 1", "e2e4");
    assert_eq!(g.position().en_passant(), None);
    assert_eq!(play(&mut g, around), None);
    assert_eq!(play(&mut g, around), Some(End::Drawn(Draw::Threefold)));
    // Pinned: taking en passant would open the file, so it is not offered.
    let p = pos("4k3/8/8/8/4p3/8/3P4/4RK2 w - - 0 1").after(mv("d2d4"));
    assert_eq!(p.en_passant(), None);
}

#[test]
fn fifty_moves_and_mate_on_the_hundredth_half_move() {
    let g = from("4k3/8/8/8/8/8/R7/4K3 w - - 99 80", "a2a3");
    assert_eq!(g.end(), Some(End::Drawn(Draw::FiftyMoves)));
    let g = from("7k/8/6K1/8/8/8/R7/8 w - - 99 80", "a2a8");
    assert_eq!(g.end(), Some(End::Won { by: Side::White, how: How::Checkmate }));
}

#[test]
fn too_few_pieces() {
    let over = |fen| Game::from_position(pos(fen)).end() == Some(End::Drawn(Draw::TooFewPieces));
    assert!(over("4k3/8/8/8/8/8/8/4K3 w - - 0 1"));
    assert!(over("4k3/8/8/8/8/8/8/4KN2 w - - 0 1"));
    assert!(over("4kb2/8/8/8/8/8/8/4K3 w - - 0 1"));
    // f8 and c1 are both dark squares; c8 is light.
    assert!(over("4kb2/8/8/8/8/8/8/2B1K3 w - - 0 1"));
    assert!(!over("2b1k3/8/8/8/8/8/8/2B1K3 w - - 0 1"));
    assert!(!over("4k3/8/8/8/8/8/8/3NKN2 w - - 0 1"));
    assert!(!over("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1"));
}

#[test]
fn resigning_agreeing_and_time() {
    let mut g = Game::new();
    g.resign(Side::White);
    assert_eq!(g.end(), Some(End::Won { by: Side::Black, how: How::Resigned }));
    g.agree_draw();
    assert_eq!(g.end(), Some(End::Won { by: Side::Black, how: How::Resigned }), "the first end stands");
    let mut g = Game::new();
    g.agree_draw();
    assert_eq!(g.end(), Some(End::Drawn(Draw::Agreed)));
    let time = |fen, side| {
        let mut g = Game::from_position(pos(fen));
        g.out_of_time(side);
        g.end().unwrap()
    };
    let draw = End::Drawn(Draw::TimeButNoMate);
    assert_eq!(time("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", Side::White), draw, "a bare king cannot win");
    assert_eq!(time("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", Side::Black), End::Won { by: Side::White, how: How::Time });
    assert_eq!(time("4k3/4p3/8/8/8/8/4P3/4KN2 b - - 0 1", Side::Black), End::Won { by: Side::White, how: How::Time });
    let mut g = Game::new();
    g.left(Side::Black);
    assert_eq!(g.end(), Some(End::Won { by: Side::White, how: How::Left }));
}

#[test]
fn what_a_move_did() {
    let mut g = from("4k3/8/8/3pP3/8/8/8/4K2R w K d6 0 1", "");
    let played = g.play(mv("e5d6")).unwrap();
    assert_eq!(played.taken, Some((sq("d5"), Piece { side: Side::Black, kind: Kind::Pawn })));
    assert_eq!((g.taken(Side::White), g.lead(Side::White)), (vec![Kind::Pawn], 6));
    g.play(mv("e8d8")).unwrap();
    let played = g.play(mv("e1g1")).unwrap();
    assert_eq!(played.rook, Some((sq("h1"), sq("f1"))));
    assert!(!played.check);
}

#[test]
fn undo_across_castling_promotion_and_en_passant() {
    let start = pos("4k3/1P6/8/3pP3/8/8/8/4K2R w K d6 0 1");
    let mut g = Game::from_position(start);
    let mut seen = vec![start];
    for m in "e5d6 e8d7 e1g1 d7d6 b7b8q".split(' ') {
        g.play(mv(m)).unwrap();
        seen.push(*g.position());
    }
    for (i, p) in seen.iter().enumerate() {
        assert_eq!(g.at_ply(i), *p);
    }
    for left in (0..5).rev() {
        g.undo(1);
        assert_eq!(*g.position(), seen[left]);
        assert_eq!(g.moves().len(), left);
    }
    assert!(g.taken(Side::White).is_empty());
    g.undo(3);
    assert_eq!(*g.position(), start);
    let mut g = Game::new();
    play(&mut g, "f2f3 e7e5 g2g4 d8h4");
    g.undo(2);
    assert_eq!((g.end(), g.moves().len()), (None, 2));
}

fn random_games(n: u64) {
    for seed in 0..n {
        let mut rng = Rng::new(seed);
        let mut g = Game::new();
        while g.end().is_none() && g.moves().len() < 400 {
            let legal = g.legal();
            let m = legal[rng.below(legal.len() as u32) as usize];
            g.play(m).unwrap();
        }
        let again = Game::from_moves(g.moves()).unwrap();
        assert_eq!((again.position(), again.end()), (g.position(), g.end()), "seed {seed}");
        assert_eq!(pos(&g.position().fen()), *g.position(), "seed {seed}");
    }
}

#[test]
fn random_games_end_and_replay() {
    random_games(100);
}

#[test]
#[ignore = "slow: run with --release"]
fn many_random_games_end_and_replay() {
    random_games(2000);
}

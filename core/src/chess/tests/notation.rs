use crate::chess::*;
use crate::holdem::Rng;

fn pos(fen: &str) -> Position {
    Position::from_fen(fen).unwrap()
}

fn name(fen: &str, m: &str) -> String {
    let p = pos(fen);
    let m: Move = m.parse().unwrap();
    let s = san(&p, m);
    assert_eq!(read_san(&p, &s), Some(m), "{s}");
    s
}

#[test]
fn names() {
    let rooks = "4k3/8/8/8/8/8/8/R4RK1 w - - 0 1";
    assert_eq!(name(rooks, "a1d1"), "Rad1");
    assert_eq!(name("4k3/8/8/R7/8/8/8/R5K1 w - - 0 1", "a1a3"), "R1a3");
    assert_eq!(name("2k5/8/8/8/4Q2Q/8/8/K6Q w - - 0 1", "h4e1"), "Qh4e1");
    assert_eq!(name("3k4/8/8/8/8/8/8/R3K3 w Q - 0 1", "e1c1"), "O-O-O+");
    assert_eq!(name("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6"), "exd6");
    assert_eq!(name("7k/4P3/6K1/8/8/8/8/8 w - - 0 1", "e7e8q"), "e8=Q#");
    assert_eq!(name("4k3/8/8/8/8/8/8/4K2R w K - 0 1", "e1g1"), "O-O");
    let p = pos("4k3/8/8/8/8/8/8/4K2R w K - 0 1");
    assert_eq!(read_san(&p, "0-0!"), Some("e1g1".parse().unwrap()));
    for bad in ["", "Ke9", "Qd4", "O-O-O", "e4"] {
        assert_eq!(read_san(&p, bad), None, "{bad}");
    }
}

#[test]
fn every_move_of_random_games_goes_out_and_back() {
    for seed in 0..200 {
        let mut rng = Rng::new(seed);
        let mut g = Game::new();
        while g.end().is_none() && g.moves().len() < 60 {
            let legal = g.legal();
            let m = legal[rng.below(legal.len() as u32) as usize];
            let p = *g.position();
            assert_eq!(read_san(&p, &san(&p, m)), Some(m), "{p:?}");
            g.play(m).unwrap();
        }
    }
}

#[test]
fn pgn_wraps_and_escapes() {
    let mut g = Game::new();
    for _ in 0..2 {
        for m in "g1f3 g8f6 f3g1 f6g8".split(' ') {
            g.play(m.parse().unwrap()).unwrap();
        }
    }
    let text = pgn(&g, &[("White", "Pip \"the\" owl\\\n"), ("Black", "Mr. Walrus")]);
    assert!(text.contains("[White \"Pip \\\"the\\\" owl\\\\\"]\n"), "{text}");
    assert!(text.contains("[Result \"1/2-1/2\"]\n\n1. Nf3 Nf6"), "{text}");
    assert!(text.ends_with("1/2-1/2\n"));
    let mut long = Game::new();
    let mut rng = Rng::new(7);
    while long.end().is_none() && long.moves().len() < 120 {
        let legal = long.legal();
        long.play(legal[rng.below(legal.len() as u32) as usize]).unwrap();
    }
    let text = pgn(&long, &[]);
    assert!(text.lines().all(|l| l.len() < 80) && text.lines().count() > 5, "{text}");
    let mut black = Game::from_position(pos("4k3/8/8/8/8/8/4P3/4K3 b - - 0 7"));
    black.play("e8d7".parse().unwrap()).unwrap();
    assert!(pgn(&black, &[]).contains("[SetUp \"1\"]\n[FEN "));
    assert!(pgn(&black, &[]).contains("7... Kd7 *"));
}

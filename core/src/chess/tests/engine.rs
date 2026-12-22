use std::{sync::atomic::AtomicBool, time::Instant};

use crate::buddy::Temper;
use crate::chess::*;
use crate::holdem::Rng;

const TEMPERS: [Temper; 5] = [Temper::Sleepy, Temper::Nosy, Temper::Brave, Temper::Chatty, Temper::Gremlin];

fn ask(game: &Game, style: Style, seed: u64) -> Thought {
    think(game, &style, seed, &AtomicBool::new(false)).expect("a move")
}

fn at(fen: &str) -> Game {
    Game::from_position(Position::from_fen(fen).unwrap())
}

fn random_game(seed: u64, plies: u32) -> Game {
    let mut rng = Rng::new(seed);
    let mut g = Game::new();
    for _ in 0..plies {
        let legal = g.legal();
        if legal.is_empty() {
            break;
        }
        g.play(legal[rng.below(legal.len() as u32) as usize]).unwrap();
    }
    g
}

#[test]
fn the_same_question_gets_the_same_answer_and_it_is_legal() {
    for seed in 0..100u64 {
        let g = random_game(seed, 2 + (seed % 60) as u32);
        if g.end().is_some() {
            continue;
        }
        let level = (seed % 5) as u8;
        let style = Style { level, temper: (level < 4).then(|| TEMPERS[seed as usize / 5 % 5]), nodes: Some(1500) };
        let a = ask(&g, style, seed);
        assert_eq!(a, ask(&g, style, seed), "seed {seed}");
        assert!(g.legal().contains(&a.play), "seed {seed}");
    }
    assert!(think(&at("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1"), &Style::new(2, None), 0, &AtomicBool::new(false)).is_none());
    // Only one move to be had.
    let g = at("7k/8/8/8/8/8/6q1/7K w - - 0 1");
    for level in 0..5 {
        assert_eq!(ask(&g, Style::new(level, None), 1).play.to_string(), "h1g2");
    }
}

#[test]
fn every_book_line_is_legal() {
    for temper in TEMPERS.into_iter().map(Some).chain([None]) {
        for line in crate::chess::engine_lines(temper) {
            let mut p = Position::start();
            for word in line.split(' ') {
                let m = read_san(&p, word).unwrap_or_else(|| panic!("{temper:?}: {word} in {line}"));
                p = p.after(m);
            }
        }
    }
}

/// White forces mate within `n` moves: a full search, nothing pruned.
fn forces(p: &Position, n: u8) -> bool {
    let mut list = Vec::new();
    p.legal(&mut list);
    list.into_iter().any(|m| is_key(p, m, n))
}

fn is_key(p: &Position, m: Move, n: u8) -> bool {
    let after = p.after(m);
    let mut replies = Vec::new();
    after.legal(&mut replies);
    if replies.is_empty() {
        return after.in_check(after.turn());
    }
    n > 1 && replies.into_iter().all(|r| forces(&after.after(r), n - 1))
}

const MATES: [[&str; 10]; 3] = [
    [
        "1R1b4/K7/4n3/8/k7/8/8/4RR2",
        "1k6/8/1B6/8/8/1p6/3r4/R3K2Q",
        "1n6/8/8/2Q1Bp2/8/1K3n2/8/1k6",
        "4K3/8/k7/2Q1p1R1/8/b7/8/n6B",
        "5k2/3p4/8/3n2NQ/1p1q2B1/1K6/8/8",
        "6k1/1Q2R3/8/8/2bp4/8/8/3K4",
        "8/2P4B/3Kp3/3p4/4Q3/8/8/2k5",
        "8/3K4/b7/8/1R5n/6Q1/8/7k",
        "8/8/2K5/8/6p1/4pR2/6k1/R3Q3",
        "R5q1/3k4/3r2b1/8/2n1QK2/8/Qp6/8",
    ],
    [
        "2n5/4p2R/8/K7/7Q/4R2p/3k4/8",
        "3Q4/1Q6/n5n1/8/2K5/1Q6/n1n1k3/8",
        "4k3/8/8/5Kp1/6Q1/6Q1/8/2Rb4",
        "6n1/8/bK6/2Q5/Q7/8/Pk5b/8",
        "6n1/k1K5/6p1/8/3qR2N/5R2/5b2/1b6",
        "8/1RQ1P2K/k3p3/8/8/1r6/8/8",
        "8/5Q2/5R2/4K1p1/1R6/7k/3q4/8",
        "8/6Q1/5b2/6R1/8/8/7k/2Kb2N1",
        "8/6b1/8/3R4/1p6/4K1k1/2Q2p2/8",
        "8/7p/4K2k/B6p/p7/7Q/1pn5/7R",
    ],
    [
        "3k4/4p1b1/R6n/8/1KQ4P/1n6/6p1/8",
        "7n/4n3/3q4/1b4K1/1p6/1P6/Q6R/4k3",
        "8/1pR5/4K2k/1p6/4p3/4R1n1/2R5/n7",
        "8/3R2K1/8/3P2k1/8/1Q4r1/5p2/8",
        "8/5k2/7Q/1N6/7p/2n2b1K/4p3/3R4",
        "8/7R/2Q4n/1N2n3/4K2k/8/8/8",
        "8/8/8/R6p/2Q1n3/4k2N/7K/8",
        "8/8/NK5p/4B3/8/k3p3/1R6/8",
        "K3Q1r1/5p2/8/3p4/4p3/2Q5/3B2k1/8",
        "R7/n5R1/8/2B5/8/5Kp1/8/4k3",
    ],
];

#[test]
fn the_walrus_finds_mate_in_one_two_and_three() {
    for (i, set) in MATES.iter().enumerate() {
        let n = i as u8 + 1;
        for fen in set {
            let g = at(&format!("{fen} w - - 0 1"));
            let p = *g.position();
            assert!(forces(&p, n) && (n == 1 || !forces(&p, n - 1)), "{fen} is not mate in {n}");
            let thought = ask(&g, Style::new(4, None), 0);
            assert_eq!(thought.mate, Some(n as i8), "{fen}: {thought:?}");
            assert!(is_key(&p, thought.play, n), "{fen}: {thought:?}");
        }
    }
}

#[test]
fn only_the_youngest_ever_overlooks_a_mate_in_one() {
    let mut missed = 0;
    for (i, fen) in MATES[0].iter().enumerate() {
        let g = at(&format!("{fen} w - - 0 1"));
        for level in 1..4 {
            let m = ask(&g, Style::new(level, Some(TEMPERS[i % 5])), i as u64).play;
            assert!(is_key(g.position(), m, 1), "level {level}: {fen} {m}");
        }
        for seed in 0..4 {
            missed += u32::from(!is_key(g.position(), ask(&g, Style::new(0, Some(Temper::Sleepy)), seed).play, 1));
        }
    }
    assert!((8..=32).contains(&missed), "{missed} of 40");
}

#[test]
fn a_free_queen_is_taken() {
    let g = at("4k3/8/8/3q4/8/8/3R4/4K3 w - - 0 1");
    for level in 1..5 {
        for (seed, temper) in TEMPERS.into_iter().enumerate() {
            assert_eq!(ask(&g, Style::new(level, Some(temper)), seed as u64).play.to_string(), "d2d5", "level {level} {temper:?}");
        }
    }
}

#[test]
fn hurried_from_the_start_it_still_moves() {
    for level in 0..5 {
        let g = random_game(5, 12);
        let t = think(&g, &Style::new(level, None), 3, &AtomicBool::new(true)).unwrap();
        assert!(g.legal().contains(&t.play));
        assert!(t.depth <= 1);
    }
}

/// White, a king and one big piece, against a bare king that also plays well.
fn mates_the_bare_king(fen: &str, style: Style) {
    let mut g = at(fen);
    while g.end().is_none() {
        assert!(g.moves().len() < 100, "no mate: {}", g.position().fen());
        let m = ask(&g, style, g.moves().len() as u64).play;
        g.play(m).unwrap();
    }
    assert_eq!(g.end(), Some(End::Won { by: Side::White, how: How::Checkmate }), "{fen}");
}

#[test]
fn a_queen_or_a_rook_is_enough() {
    let style = Style { level: 4, temper: None, nodes: Some(20_000) };
    mates_the_bare_king("8/8/8/3k4/8/8/8/Q3K3 w - - 0 1", style);
    mates_the_bare_king("8/8/8/3k4/8/8/8/R3K3 w - - 0 1", style);
}

#[test]
fn draw_offers() {
    assert!(!takes_draw(-500, None, 29));
    assert!(takes_draw(60, Some(Temper::Sleepy), 30) && !takes_draw(61, Some(Temper::Sleepy), 30));
    assert!(takes_draw(-30, None, 30) && !takes_draw(-29, Some(Temper::Nosy), 30));
    assert!(takes_draw(-300, Some(Temper::Brave), 30) && !takes_draw(-299, Some(Temper::Brave), 30));
}

#[test]
fn warnings_for_beginners() {
    let warned = |fen: &str, m: &str| warn(&at(fen), m.parse().unwrap());
    let sq = |s: &str| Warning::Loose(s.parse().unwrap());
    // A queen to a square a pawn guards; a pawn taken with a queen.
    assert_eq!(warned("4k3/8/4p3/8/8/8/8/3QK3 w - - 0 1", "d1d5"), Some(sq("d5")));
    assert_eq!(warned("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1", "d1d5"), Some(sq("d5")));
    // Leaving a rook where the bishop sees it.
    assert_eq!(warned("4k3/6b1/8/8/8/8/1R6/4K3 w - - 0 1", "e1e2"), Some(sq("b2")));
    // Back rank.
    assert_eq!(warned("r3k3/8/8/8/8/8/5PPP/5K2 w - - 0 1", "f1g1"), Some(Warning::MateNext));
    // A fair swap and a quiet move are fine.
    assert_eq!(warned("4k3/8/4p3/3n4/8/2N5/8/4K3 w - - 0 1", "c3d5"), None);
    assert_eq!(warn(&Game::new(), "e2e4".parse().unwrap()), None);
}

#[test]
#[ignore = "timing: run with --release"]
fn speed() {
    let games = [Game::new(), random_game(3, 16), random_game(9, 24), random_game(4, 40), at("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"), at("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10")];
    for level in 0..5 {
        let (mut worst, mut total, mut nodes, mut depths) = (0.0f64, 0.0, 0u64, Vec::new());
        for g in &games {
            if g.end().is_some() {
                continue;
            }
            // No temper: no book, so the search is what is timed.
            let mut g = g.clone();
            while g.start_position() == &Position::start() && g.moves().len() < 8 {
                let m = g.legal()[0];
                g.play(m).unwrap();
            }
            let started = Instant::now();
            let t = ask(&g, Style::new(level, None), 1);
            let secs = started.elapsed().as_secs_f64();
            worst = worst.max(secs);
            total += secs;
            nodes += t.nodes;
            depths.push(t.depth);
        }
        println!("level {level}: worst {worst:.3} s, mean {:.3} s, {:.0} nodes/s, depths {depths:?}", total / depths.len() as f64, nodes as f64 / total);
    }
}

/// The score of `a` over `games`, colours swapped each time, and each side's
/// (queen trades, ply of castling summed, games castled).
fn matches(a: Style, b: Style, games: u64) -> (f64, [u32; 2], [(u64, u32); 2]) {
    let results: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|t| {
                scope.spawn(move || {
                    (0..games)
                        .filter(|i| i % 4 == t)
                        .map(|i| one(if i % 2 == 0 { [a, b] } else { [b, a] }, i, i % 2 == 1))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let mut sum = (0.0, [0; 2], [(0, 0); 2]);
    for (score, queens, castled) in results {
        sum.0 += score;
        for s in 0..2 {
            sum.1[s] += queens[s];
            if let Some(ply) = castled[s] {
                sum.2[s] = (sum.2[s].0 + ply, sum.2[s].1 + 1);
            }
        }
    }
    (sum.0 / games as f64, sum.1, sum.2)
}

/// One game; everything returned is (a, b), whichever colour a had.
fn one(styles: [Style; 2], game: u64, swapped: bool) -> (f64, [u32; 2], [Option<u64>; 2]) {
    let mut g = Game::new();
    let mut queens = [0; 2];
    let mut castled = [None; 2];
    while g.end().is_none() && g.moves().len() < 300 {
        let side = g.position().turn().index();
        let ply = g.moves().len() as u64;
        let m = ask(&g, styles[side], (game << 16) ^ ply.wrapping_mul(0x9e37_79b9)).play;
        let played = g.play(m).unwrap();
        if played.rook.is_some() {
            castled[side] = Some(ply);
        }
        if played.piece.kind == Kind::Queen && played.taken.is_some_and(|t| t.1.kind == Kind::Queen) {
            queens[side] += 1;
        }
    }
    let white = match g.end() {
        Some(End::Won { by: Side::White, .. }) => 1.0,
        Some(End::Won { .. }) => 0.0,
        Some(End::Drawn(_)) => 0.5,
        // Unfinished: whoever is well ahead.
        None => match g.lead(Side::White) {
            3.. => 1.0,
            ..=-3 => 0.0,
            _ => 0.5,
        },
    };
    if swapped {
        (1.0 - white, [queens[1], queens[0]], [castled[1], castled[0]])
    } else {
        (white, queens, castled)
    }
}

#[test]
#[ignore = "many games: run with --release"]
fn each_age_beats_the_one_below() {
    let mut weak = Vec::new();
    for level in 0..4u8 {
        let temper = Some(Temper::Sleepy);
        let higher = Style::new(level + 1, (level < 3).then_some(Temper::Sleepy));
        let started = Instant::now();
        let score = matches(higher, Style::new(level, temper), 60).0;
        println!("level {} against {level}: {:.0} % of 60 games ({:?})", level + 1, score * 100.0, started.elapsed());
        if score < 0.65 {
            weak.push((level, score));
        }
    }
    assert!(weak.is_empty(), "{weak:?}");
}

#[test]
#[ignore = "many games: run with --release"]
fn tempers_are_matched_and_differ() {
    let mut scores = [0.0; 5];
    let mut queens = [0; 5];
    let mut castled = [(0, 0); 5];
    for a in 0..5 {
        for b in a + 1..5 {
            let (score, q, c) = matches(Style::new(2, Some(TEMPERS[a])), Style::new(2, Some(TEMPERS[b])), 60);
            println!("{:?} against {:?}: {:.0} %", TEMPERS[a], TEMPERS[b], score * 100.0);
            scores[a] += score / 4.0;
            scores[b] += (1.0 - score) / 4.0;
            for (side, t) in [a, b].into_iter().enumerate() {
                queens[t] += q[side];
                castled[t] = (castled[t].0 + c[side].0, castled[t].1 + c[side].1);
            }
        }
    }
    for t in 0..5 {
        let castle = castled[t].0 as f64 / f64::from(castled[t].1.max(1));
        println!(
            "{:?}: scored {:.0} %, took queen with queen {} times, castled {} times at ply {castle:.1}",
            TEMPERS[t],
            scores[t] * 100.0,
            queens[t],
            castled[t].1
        );
    }
    assert!(scores.iter().all(|&s| (0.35..=0.65).contains(&s)), "{scores:?}");
}

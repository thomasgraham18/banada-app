//! How good a position looks, in centipawns. Our own numbers.

use crate::chess::{
    board::{Kind, Position, Side, Square},
    moves::{bits, ray, KNIGHT},
};

pub fn value(kind: Kind) -> i32 {
    [100, 310, 325, 500, 900, 0][kind.index()]
}

/// `side`'s material less the other's.
pub fn material(p: &Position, side: Side) -> i32 {
    Square::all().filter_map(|s| p.at(s)).map(|x| if x.side == side { value(x.kind) } else { -value(x.kind) }).sum()
}

/// Has `side` anything besides king and pawns?
pub fn has_pieces(p: &Position, side: Side) -> bool {
    Square::all().filter_map(|s| p.at(s)).any(|x| x.side == side && !matches!(x.kind, Kind::King | Kind::Pawn))
}

/// 0 on a corner to 6 on the four middle squares.
fn central(s: Square) -> i32 {
    let near = |x: u8| i32::from(x.min(7 - x));
    near(s.file()) + near(s.rank())
}

/// Steps from the middle to the edge, for driving a bare king there.
fn edge(s: Square) -> i32 {
    6 - central(s)
}

/// Where a piece likes to stand: (early on, at the end). `up` is its rank seen
/// from its own side.
fn place(kind: Kind, s: Square, up: i32) -> (i32, i32) {
    let file = i32::from(s.file());
    let middle = file.min(7 - file);
    match kind {
        Kind::Pawn => {
            let push = [0, 0, 4, 12, 24, 42, 70, 0][up as usize & 7];
            // The two middle pawns belong forward, not at home.
            let heart = if middle == 3 { [0, -12, 4, 18, 18, 10, 5, 0][up as usize & 7] } else { 0 };
            (push / 2 + heart + middle * 2, push * 2)
        }
        Kind::Knight => (central(s) * 10 - 32 - if up == 0 { 12 } else { 0 }, central(s) * 7 - 22),
        Kind::Bishop => (central(s) * 5 - 14 - if up == 0 { 14 } else { 0 }, central(s) * 4 - 12),
        Kind::Rook => {
            let seventh = if up == 6 { 18 } else { 0 };
            (seventh + if up == 0 { middle * 5 - 6 } else { 0 }, seventh)
        }
        Kind::Queen => (central(s) * 2 - 6, central(s) * 4 - 12),
        Kind::King => {
            let shelter = if up == 0 { [18, 30, 10, -8, -8, -8, 30, 18][file as usize] } else { -18 * up.min(4) };
            (shelter, central(s) * 10 - 30)
        }
    }
}

/// How much of the middle game is left, out of 24.
const PHASE: [i32; 6] = [0, 1, 1, 2, 4, 0];

/// The score for the side to move.
pub fn evaluate(p: &Position) -> i32 {
    let mut mg = [0i32; 2];
    let mut eg = [0i32; 2];
    let mut phase = 0;
    let mut bishops = [0; 2];
    let mut force = [0; 2];
    let mut men = [0; 2];
    // Pawns on each file: how many, the least and the most advanced rank.
    let mut files = [[(0u8, 8i8, -1i8); 8]; 2];
    for s in Square::all() {
        let Some(x) = p.at(s).filter(|x| x.kind == Kind::Pawn) else { continue };
        let f = &mut files[x.side.index()][usize::from(s.file())];
        let rank = s.rank() as i8;
        *f = (f.0 + 1, f.1.min(rank), f.2.max(rank));
    }
    for s in Square::all() {
        let Some(x) = p.at(s) else { continue };
        let us = x.side.index();
        let them = 1 - us;
        let up = if x.side == Side::White { i32::from(s.rank()) } else { 7 - i32::from(s.rank()) };
        let (a, b) = place(x.kind, s, up);
        mg[us] += value(x.kind) + a;
        eg[us] += value(x.kind) + b;
        phase += PHASE[x.kind.index()];
        if x.kind != Kind::King {
            force[us] += value(x.kind);
            men[us] += 1;
        }
        let at = s.index();
        let free = |i: usize| !p.squares[i].is_some_and(|o| o.side == x.side);
        let slide = |dirs: std::ops::Range<usize>| {
            let mut n = 0;
            for d in dirs {
                for i in ray(at, d) {
                    n += i32::from(free(i));
                    if p.squares[i].is_some() {
                        break;
                    }
                }
            }
            n
        };
        let mobility = match x.kind {
            Kind::Knight => (bits(KNIGHT[at]).filter(|&i| free(i)).count() as i32 - 4) * 4,
            Kind::Bishop => {
                bishops[us] += 1;
                (slide(4..8) - 6) * 4
            }
            Kind::Rook => {
                let f = usize::from(s.file());
                let open = match (files[us][f].0, files[them][f].0) {
                    (0, 0) => 22,
                    (0, _) => 11,
                    _ => 0,
                };
                (slide(0..4) - 7) * 2 + open
            }
            Kind::Queen => slide(0..8) - 13,
            Kind::Pawn => {
                let f = usize::from(s.file());
                let beside = |g: usize| files[us][g].0 > 0;
                if !(f > 0 && beside(f - 1) || f < 7 && beside(f + 1)) {
                    mg[us] -= 12;
                    eg[us] -= 14;
                }
                if files[us][f].0 > 1 {
                    mg[us] -= 7;
                    eg[us] -= 11;
                }
                let rank = s.rank() as i8;
                let passed = (f.saturating_sub(1)..=(f + 1).min(7)).all(|g| {
                    let other = files[them][g];
                    other.0 == 0 || if x.side == Side::White { other.2 <= rank } else { other.1 >= rank }
                });
                if passed {
                    mg[us] += up * up;
                    eg[us] += up * up * 3;
                }
                0
            }
            Kind::King => {
                let shield = [-1, 0, 1]
                    .into_iter()
                    .filter_map(|f| s.step(f, x.side.forward()))
                    .filter(|&q| p.at(q).is_some_and(|o| o.side == x.side && o.kind == Kind::Pawn))
                    .count() as i32;
                mg[us] += shield * 12;
                0
            }
        };
        mg[us] += mobility;
        eg[us] += mobility;
    }
    for us in 0..2 {
        if bishops[us] >= 2 {
            mg[us] += 30;
            eg[us] += 45;
        }
    }
    // Against a bare king: push it to the edge and bring our own up.
    for us in 0..2 {
        let them = 1 - us;
        if men[them] == 0 && force[us] >= 500 {
            let (a, b) = (p.kings[us], p.kings[them]);
            let apart = i32::from(a.file().abs_diff(b.file()) + a.rank().abs_diff(b.rank()));
            eg[us] += edge(b) * 22 + (14 - apart) * 10;
        }
    }
    let phase = phase.min(24);
    let white = ((mg[0] - mg[1]) * phase + (eg[0] - eg[1]) * (24 - phase)) / 24;
    if p.turn() == Side::White {
        white + 10
    } else {
        -white + 10
    }
}

//! A temper's taste: what tips the choice between moves of nearly equal worth.

use super::eval::value;
use crate::{
    buddy::Temper,
    chess::board::{castling_rook, Kind, Move, Position, Square},
};

fn distance(a: Square, b: Square) -> u8 {
    a.file().abs_diff(b.file()).max(a.rank().abs_diff(b.rank()))
}

/// Centipawns added to a legal move's score before choosing.
pub fn bonus(temper: Temper, p: &Position, m: Move, plies: usize) -> i32 {
    let Some(piece) = p.at(m.from) else { return 0 };
    let after = p.after(m);
    let taken = p.at(m.to).map(|x| x.kind);
    let early = plies < 24;
    match temper {
        Temper::Sleepy => {
            if castling_rook(piece, m).is_some() {
                25
            } else if taken.is_some_and(|t| value(t) / 100 == value(piece.kind) / 100) {
                20
            } else {
                0
            }
        }
        Temper::Nosy => {
            let pokes = piece.kind == Kind::Pawn
                && [-1, 1].into_iter().filter_map(|f| m.to.step(f, piece.side.forward())).any(|s| {
                    p.at(s).is_some_and(|x| x.side != piece.side && x.kind != Kind::Pawn)
                });
            if pokes || taken == Some(Kind::Pawn) {
                25
            } else if early && piece.kind == Kind::Queen {
                15
            } else {
                0
            }
        }
        Temper::Brave => {
            let enemy = p.king(piece.side.other());
            let gives = value(piece.kind) > taken.map_or(0, value) && after.attacked(m.to, after.turn());
            if gives && piece.kind != Kind::Pawn {
                60
            } else if taken == Some(Kind::Queen) && piece.kind == Kind::Queen {
                -25
            } else if piece.kind != Kind::King && distance(m.to, enemy) <= 2 {
                22
            } else {
                0
            }
        }
        // Her taste is in the book.
        Temper::Chatty => 0,
        Temper::Gremlin => {
            let rim = m.to.file() == 0 || m.to.file() == 7;
            match piece.kind {
                Kind::Knight if rim => 25,
                Kind::Pawn if early && (m.from.file() == 0 || m.from.file() == 7) => 25,
                _ => 0,
            }
        }
    }
}

/// The Gremlin takes a knight rather than a queen when it gives check, which
/// is when it costs least.
pub fn promotion(temper: Temper, p: &Position, m: Move) -> Move {
    if temper != Temper::Gremlin || m.promo != Some(Kind::Queen) {
        return m;
    }
    let knight = Move { promo: Some(Kind::Knight), ..m };
    let queen_mates = {
        let a = p.after(m);
        a.in_check(a.turn()) && !a.has_legal()
    };
    let a = p.after(knight);
    if !queen_mates && a.in_check(a.turn()) {
        knight
    } else {
        m
    }
}

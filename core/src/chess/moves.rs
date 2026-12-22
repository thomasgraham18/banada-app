//! Attacks and legal moves.

use super::board::{Kind, Move, Position, Side, Square, BLACK_LONG, BLACK_SHORT, WHITE_LONG, WHITE_SHORT};

/// Straight first, then diagonal.
const DIRS: [(i8, i8); 8] = [(0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (1, -1), (-1, -1), (-1, 1)];

const fn jumps(steps: [(i8, i8); 8]) -> [u64; 64] {
    let mut out = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        let mut i = 0;
        while i < 8 {
            let f = (sq % 8) as i8 + steps[i].0;
            let r = (sq / 8) as i8 + steps[i].1;
            if f >= 0 && f < 8 && r >= 0 && r < 8 {
                out[sq] |= 1u64 << (r * 8 + f);
            }
            i += 1;
        }
        sq += 1;
    }
    out
}

pub(super) const KNIGHT: [u64; 64] = jumps([(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)]);
pub(super) const KING: [u64; 64] = jumps(DIRS);

/// How far the edge is from each square in each of `DIRS`.
const fn reach() -> [[u8; 8]; 64] {
    let mut out = [[0u8; 8]; 64];
    let mut sq = 0;
    while sq < 64 {
        let mut d = 0;
        while d < 8 {
            let mut f = (sq % 8) as i8 + DIRS[d].0;
            let mut r = (sq / 8) as i8 + DIRS[d].1;
            while f >= 0 && f < 8 && r >= 0 && r < 8 {
                out[sq][d] += 1;
                f += DIRS[d].0;
                r += DIRS[d].1;
            }
            d += 1;
        }
        sq += 1;
    }
    out
}

const REACH: [[u8; 8]; 64] = reach();
const STEP: [i8; 8] = [8, 1, -8, -1, 9, -7, -9, 7];

/// The squares from `sq` towards `DIRS[d]`, nearest first.
pub(super) fn ray(sq: usize, d: usize) -> impl Iterator<Item = usize> {
    (1..=REACH[sq][d] as i8).map(move |n| (sq as i8).wrapping_add(n.wrapping_mul(STEP[d])) as u8 as usize & 63)
}

pub(super) fn bits(mut set: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (set != 0).then(|| {
            let i = set.trailing_zeros() as usize;
            set &= set - 1;
            i
        })
    })
}

impl Position {
    /// Is `sq` attacked by a piece of `by`?
    pub fn attacked(&self, sq: Square, by: Side) -> bool {
        let at = sq.index();
        let is = |i: usize, kind: Kind| self.squares[i].is_some_and(|p| p.side == by && p.kind == kind);
        if [-1, 1].into_iter().any(|f| sq.step(f, -by.forward()).is_some_and(|s| is(s.index(), Kind::Pawn))) {
            return true;
        }
        if bits(KNIGHT[at]).any(|i| is(i, Kind::Knight)) || bits(KING[at]).any(|i| is(i, Kind::King)) {
            return true;
        }
        (0..8).any(|d| {
            ray(at, d)
                .find_map(|i| self.squares[i])
                .is_some_and(|p| p.side == by && (p.kind == Kind::Queen || p.kind == if d < 4 { Kind::Rook } else { Kind::Bishop }))
        })
    }

    pub fn in_check(&self, side: Side) -> bool {
        self.attacked(self.king(side), side.other())
    }

    /// Every move by the rules of how pieces go, whether or not it leaves the
    /// mover's king attacked (castling is already fully checked).
    pub(super) fn pseudo(&self, out: &mut Vec<Move>) {
        let us = self.turn;
        for from in Square::all() {
            let Some(piece) = self.at(from).filter(|p| p.side == us) else { continue };
            let at = from.index();
            let mut add = |to: usize| out.push(Move::new(from, Square::at_index(to as u8)));
            let free = |i: usize| !self.squares[i].is_some_and(|p| p.side == us);
            match piece.kind {
                Kind::Pawn => self.pawn(from, out),
                Kind::Knight => bits(KNIGHT[at]).filter(|&i| free(i)).for_each(add),
                Kind::King => {
                    bits(KING[at]).filter(|&i| free(i)).for_each(&mut add);
                    self.castles(out);
                }
                kind => {
                    let dirs = match kind {
                        Kind::Rook => 0..4,
                        Kind::Bishop => 4..8,
                        _ => 0..8,
                    };
                    for d in dirs {
                        for i in ray(at, d) {
                            if free(i) {
                                add(i);
                            }
                            if self.squares[i].is_some() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    fn pawn(&self, from: Square, out: &mut Vec<Move>) {
        let us = self.turn;
        let mut add = |to: Square| {
            if to.rank() == us.other().home() {
                out.extend(Kind::PROMOTIONS.map(|k| Move { from, to, promo: Some(k) }));
            } else {
                out.push(Move::new(from, to));
            }
        };
        let empty = |s: &Square| self.at(*s).is_none();
        if let Some(one) = from.step(0, us.forward()).filter(empty) {
            add(one);
            let first = from.rank() as i8 == us.home() as i8 + us.forward();
            if let Some(two) = one.step(0, us.forward()).filter(|s| first && empty(s)) {
                add(two);
            }
        }
        for f in [-1, 1] {
            if let Some(to) = from.step(f, us.forward()) {
                if self.ep == Some(to) || self.at(to).is_some_and(|p| p.side != us) {
                    add(to);
                }
            }
        }
    }

    fn castles(&self, out: &mut Vec<Move>) {
        let us = self.turn;
        let (short, long) = if us == Side::White { (WHITE_SHORT, WHITE_LONG) } else { (BLACK_SHORT, BLACK_LONG) };
        if self.castling & (short | long) == 0 || self.in_check(us) {
            return;
        }
        let row = usize::from(us.home()) * 8;
        let square = |f: usize| Square::at_index((row + f) as u8);
        let clear = |files: &[usize]| files.iter().all(|&f| self.squares[row + f].is_none());
        let unseen = |files: &[usize]| files.iter().all(|&f| !self.attacked(square(f), us.other()));
        if self.castling & short != 0 && clear(&[5, 6]) && unseen(&[5, 6]) {
            out.push(Move::new(square(4), square(6)));
        }
        if self.castling & long != 0 && clear(&[1, 2, 3]) && unseen(&[2, 3]) {
            out.push(Move::new(square(4), square(2)));
        }
    }

    /// Every legal move, appended to `out`.
    pub fn legal(&self, out: &mut Vec<Move>) {
        let first = out.len();
        self.pseudo(out);
        let mut keep = first;
        for i in first..out.len() {
            if self.safe(out[i], self.ep) {
                out[keep] = out[i];
                keep += 1;
            }
        }
        out.truncate(keep);
    }

    pub fn has_legal(&self) -> bool {
        let mut list = Vec::with_capacity(48);
        self.pseudo(&mut list);
        list.into_iter().any(|m| self.safe(m, self.ep))
    }
}

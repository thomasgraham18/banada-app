//! Iterative-deepening alpha-beta.

use std::sync::atomic::{AtomicBool, Ordering};

use super::eval;
use crate::chess::{
    board::{Kind, Move, Position},
    game::too_few,
};

pub const MATE: i32 = 30_000;
/// A score at or beyond this is a mate.
pub const MATE_BOUND: i32 = MATE - 200;
const INFINITE: i32 = MATE + 1;
const MAX_PLY: usize = 64;
const TABLE: usize = 1 << 16;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quiesce {
    None,
    /// Only takes back on the square just moved to.
    Recaptures,
    Full,
}

#[derive(Clone, Copy)]
enum Bound {
    Exact,
    AtLeast,
    AtMost,
}

#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    play: Option<Move>,
    score: i32,
    depth: u8,
    bound: Bound,
}

pub struct Search<'a> {
    pub nodes: u64,
    cap: u64,
    hurry: &'a AtomicBool,
    stopped: bool,
    may_stop: bool,
    quiesce: Quiesce,
    extend: bool,
    prune: bool,
    /// The game's positions, then the line being looked at.
    seen: Vec<u64>,
    table: Vec<Option<Entry>>,
    killers: [[Option<Move>; 2]; MAX_PLY],
    history: Vec<i32>,
}

/// The piece a move takes.
fn victim(p: &Position, m: Move) -> Option<Kind> {
    match p.at(m.to) {
        Some(t) => Some(t.kind),
        None => (m.from.file() != m.to.file() && p.at(m.from).is_some_and(|x| x.kind == Kind::Pawn)).then_some(Kind::Pawn),
    }
}

/// Most valuable victim by the least valuable taker.
fn capture_rank(p: &Position, m: Move) -> Option<i32> {
    let promo = m.promo.map_or(0, eval::value);
    let taken = victim(p, m).map(eval::value);
    if taken.is_none() && promo == 0 {
        return None;
    }
    let taker = p.at(m.from).map_or(0, |x| x.kind.index() as i32);
    Some((taken.unwrap_or(0) + promo) * 10 - taker)
}

/// The child after a pseudo-legal move, if the move is legal.
fn child(p: &Position, m: Move) -> Option<Position> {
    let after = p.after(m);
    (!after.attacked(after.king(p.turn()), after.turn())).then_some(after)
}

/// Material only, for the side to move, once the taking is over. Used by the
/// beginner's warning.
pub fn exchanges(p: &Position, depth: u8, mut alpha: i32, beta: i32) -> i32 {
    let stand = eval::material(p, p.turn());
    if depth == 0 || stand >= beta {
        return stand;
    }
    alpha = alpha.max(stand);
    let mut list = Vec::with_capacity(48);
    p.pseudo(&mut list);
    let mut takes: Vec<(i32, Move)> = list.into_iter().filter_map(|m| capture_rank(p, m).map(|r| (r, m))).collect();
    takes.sort_by_key(|t| -t.0);
    for (_, m) in takes {
        let Some(next) = child(p, m) else { continue };
        let score = -exchanges(&next, depth - 1, -beta, -alpha);
        if score >= beta {
            return score;
        }
        alpha = alpha.max(score);
    }
    alpha
}

impl<'a> Search<'a> {
    pub fn new(seen: &[u64], cap: u64, hurry: &'a AtomicBool, quiesce: Quiesce, extend: bool, prune: bool) -> Search<'a> {
        Search {
            nodes: 0,
            cap,
            hurry,
            stopped: false,
            may_stop: false,
            quiesce,
            extend,
            prune,
            seen: seen.to_vec(),
            table: vec![None; TABLE],
            killers: [[None; 2]; MAX_PLY],
            history: vec![0; 64 * 64],
        }
    }

    /// Every root move with its score at the deepest finished depth. Moves
    /// more than `give` under the best only have an upper bound, which is
    /// also more than `give` under it. Depth 1 always finishes.
    pub fn root(&mut self, p: &Position, mut moves: Vec<Move>, deepest: u8, give: i32) -> (Vec<(Move, i32)>, u8) {
        moves.sort_by_key(|&m| -capture_rank(p, m).unwrap_or(0));
        let mut done: Vec<(Move, i32)> = Vec::new();
        let mut reached = 0;
        for depth in 1..=deepest {
            self.may_stop = depth > 1;
            if self.may_stop && (self.nodes >= self.cap || self.hurry.load(Ordering::Relaxed)) {
                break;
            }
            let mut scores = Vec::with_capacity(moves.len());
            let mut best = -INFINITE;
            for &m in &moves {
                let alpha = (best - give - 1).max(-INFINITE);
                let next = p.after(m);
                let score = if next.in_check(next.turn()) && !next.has_legal() {
                    MATE - 1
                } else if !next.has_legal() {
                    0
                } else {
                    self.seen.push(next.hash());
                    let extra = u8::from(self.extend && next.in_check(next.turn()));
                    let score = -self.negamax(&next, depth - 1 + extra, -INFINITE, -alpha, 1, m, true);
                    self.seen.pop();
                    score
                };
                if self.stopped {
                    return (done, reached);
                }
                best = best.max(score);
                // A failed-low score is only a bound: keep it clearly outside.
                scores.push((m, if score <= alpha { score.min(alpha - 1) } else { score }));
            }
            scores.sort_by_key(|s| -s.1);
            moves = scores.iter().map(|s| s.0).collect();
            done = scores;
            reached = depth;
            // A mate found is as good as it gets.
            if best >= MATE_BOUND && i32::from(depth) >= MATE - best {
                break;
            }
        }
        (done, reached)
    }

    fn count(&mut self) -> bool {
        self.nodes += 1;
        if self.may_stop && self.nodes.is_multiple_of(1024) && (self.nodes >= self.cap || self.hurry.load(Ordering::Relaxed)) {
            self.stopped = true;
        }
        self.stopped
    }

    /// Drawn by repetition, the fifty moves or too few pieces.
    fn drawn(&self, p: &Position) -> bool {
        let n = self.seen.len();
        let back = usize::from(p.halfmove()).min(n.saturating_sub(1));
        p.halfmove() >= 100 || self.seen[n - 1 - back..n - 1].contains(&p.hash()) || too_few(p)
    }

    #[allow(clippy::too_many_arguments)]
    fn negamax(&mut self, p: &Position, depth: u8, mut alpha: i32, beta: i32, ply: usize, last: Move, may_pass: bool) -> i32 {
        if self.drawn(p) {
            // Mate on the hundredth half-move is still mate.
            return if p.in_check(p.turn()) && !p.has_legal() { -MATE + ply as i32 } else { 0 };
        }
        if depth == 0 || ply >= MAX_PLY - 1 {
            if p.in_check(p.turn()) && !p.has_legal() {
                return -MATE + ply as i32;
            }
            return self.quiet(p, alpha, beta, ply, last);
        }
        if self.count() {
            return 0;
        }
        let slot = p.hash() as usize % TABLE;
        let mut first = None;
        if let Some(e) = self.table[slot].filter(|e| e.key == p.hash()) {
            first = e.play;
            let score = from_table(e.score, ply);
            let enough = match e.bound {
                Bound::Exact => true,
                Bound::AtLeast => score >= beta,
                Bound::AtMost => score <= alpha,
            };
            if e.depth >= depth && enough {
                return score;
            }
        }
        let checked = p.in_check(p.turn());
        if self.prune && may_pass && !checked && depth >= 3 && beta < MATE_BOUND && eval::has_pieces(p, p.turn()) && eval::evaluate(p) >= beta {
            let next = p.pass();
            self.seen.push(next.hash());
            let score = -self.negamax(&next, depth - 3, -beta, -beta + 1, ply + 1, last, false);
            self.seen.pop();
            if score >= beta && !self.stopped {
                return beta;
            }
        }
        let mut list = Vec::with_capacity(48);
        p.pseudo(&mut list);
        let mut ordered: Vec<(i32, Move)> = list.into_iter().map(|m| (self.order(p, m, first, ply), m)).collect();
        ordered.sort_by_key(|m| -m.0);
        let start = alpha;
        let mut best = -INFINITE;
        let mut play = None;
        let mut tried = 0;
        for (_, m) in ordered {
            let Some(next) = child(p, m) else { continue };
            let quiet = capture_rank(p, m).is_none();
            let checks = next.in_check(next.turn());
            let extra = u8::from(self.extend && checks && ply < 24);
            let full = depth - 1 + extra;
            self.seen.push(next.hash());
            let late = self.prune && tried >= 4 && depth >= 3 && quiet && !checked && !checks;
            let mut score = if late {
                -self.negamax(&next, full - 1, -alpha - 1, -alpha, ply + 1, m, true)
            } else {
                INFINITE
            };
            if score > alpha {
                score = -self.negamax(&next, full, -beta, -alpha, ply + 1, m, true);
            }
            self.seen.pop();
            tried += 1;
            if self.stopped {
                return 0;
            }
            if score > best {
                (best, play) = (score, Some(m));
            }
            alpha = alpha.max(score);
            if alpha >= beta {
                if quiet {
                    if self.killers[ply][0] != Some(m) {
                        self.killers[ply] = [Some(m), self.killers[ply][0]];
                    }
                    let h = &mut self.history[m.from.index() * 64 + m.to.index()];
                    *h = (*h + i32::from(depth) * i32::from(depth)).min(500_000);
                }
                break;
            }
        }
        if tried == 0 {
            return if checked { -MATE + ply as i32 } else { 0 };
        }
        let bound = if best >= beta {
            Bound::AtLeast
        } else if best <= start {
            Bound::AtMost
        } else {
            Bound::Exact
        };
        self.table[slot] = Some(Entry { key: p.hash(), play, score: to_table(best, ply), depth, bound });
        best
    }

    fn order(&self, p: &Position, m: Move, first: Option<Move>, ply: usize) -> i32 {
        if first == Some(m) {
            3_000_000
        } else if let Some(r) = capture_rank(p, m) {
            2_000_000 + r
        } else if self.killers[ply][0] == Some(m) {
            1_000_001
        } else if self.killers[ply][1] == Some(m) {
            1_000_000
        } else {
            self.history[m.from.index() * 64 + m.to.index()]
        }
    }

    /// Play out the captures before judging.
    fn quiet(&mut self, p: &Position, mut alpha: i32, beta: i32, ply: usize, last: Move) -> i32 {
        if self.count() {
            return 0;
        }
        let stand = eval::evaluate(p);
        if self.quiesce == Quiesce::None || stand >= beta || ply >= MAX_PLY - 1 {
            return stand;
        }
        alpha = alpha.max(stand);
        let mut list = Vec::with_capacity(48);
        p.pseudo(&mut list);
        let mut takes: Vec<(i32, Move)> = list
            .into_iter()
            .filter(|m| self.quiesce == Quiesce::Full || m.to == last.to)
            .filter_map(|m| capture_rank(p, m).map(|r| (r, m)))
            .collect();
        takes.sort_by_key(|t| -t.0);
        let mut best = stand;
        for (_, m) in takes {
            let Some(next) = child(p, m) else { continue };
            let score = -self.quiet(&next, -beta, -alpha, ply + 1, m);
            best = best.max(score);
            alpha = alpha.max(score);
            if alpha >= beta {
                break;
            }
        }
        best
    }
}

/// Mate scores are stored as counted from the position, not from the root.
fn to_table(score: i32, ply: usize) -> i32 {
    if score >= MATE_BOUND {
        score + ply as i32
    } else if score <= -MATE_BOUND {
        score - ply as i32
    } else {
        score
    }
}

fn from_table(score: i32, ply: usize) -> i32 {
    if score >= MATE_BOUND {
        score - ply as i32
    } else if score <= -MATE_BOUND {
        score + ply as i32
    } else {
        score
    }
}

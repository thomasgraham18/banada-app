//! Banada's own small engine: how a buddy (or Mr. Walrus) picks a move. It
//! counts nodes, never time, so the same game, style and seed give the same
//! move on any PC.

mod book;
mod eval;
mod search;
mod style;

use std::sync::atomic::AtomicBool;

#[cfg(test)]
pub(super) use book::lines;

use super::{
    board::{Move, Position, Square},
    game::Game,
};
use crate::{buddy::Temper, holdem::Rng};
use search::{Quiesce, Search, MATE, MATE_BOUND};

/// Mr. Walrus's level, for solo only.
pub const WALRUS_LEVEL: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// 0 (youngest) to 4 (Mr. Walrus).
    pub level: u8,
    /// `None`: Mr. Walrus.
    pub temper: Option<Temper>,
    /// A lower cap on nodes than the level's.
    pub nodes: Option<u64>,
}

impl Style {
    pub fn new(level: u8, temper: Option<Temper>) -> Style {
        Style { level, temper, nodes: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thought {
    pub play: Move,
    /// Centipawns, for the side that moves.
    pub score: i32,
    /// Moves to mate: positive to give it, negative to get it.
    pub mate: Option<i8>,
    pub depth: u8,
    pub nodes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warning {
    /// The piece on this square could be won.
    Loose(Square),
    /// The other side could mate at once.
    MateNext,
}

struct Level {
    depth: u8,
    quiesce: Quiesce,
    nodes: u64,
    noise: i32,
    give: i32,
    lesser: u32,
}

const LEVELS: [Level; 5] = [
    Level { depth: 1, quiesce: Quiesce::None, nodes: 5_000, noise: 110, give: 350, lesser: 35 },
    Level { depth: 2, quiesce: Quiesce::Recaptures, nodes: 20_000, noise: 60, give: 200, lesser: 20 },
    Level { depth: 3, quiesce: Quiesce::Full, nodes: 80_000, noise: 25, give: 100, lesser: 8 },
    Level { depth: 5, quiesce: Quiesce::Full, nodes: 250_000, noise: 8, give: 30, lesser: 2 },
    Level { depth: 12, quiesce: Quiesce::Full, nodes: 450_000, noise: 0, give: 0, lesser: 0 },
];

/// The move the style would make, or `None` if the game is over. `hurry`, once
/// set, ends the search with the deepest it has finished.
pub fn think(game: &Game, style: &Style, seed: u64, hurry: &AtomicBool) -> Option<Thought> {
    let mut legal = game.legal();
    if legal.is_empty() {
        return None;
    }
    let mut rng = Rng::new(seed);
    if let Some(play) = book::pick(game, style.temper, &mut rng) {
        return Some(Thought { play, score: 0, mate: None, depth: 0, nodes: 0 });
    }
    let n = usize::from(style.level.min(WALRUS_LEVEL));
    let level = &LEVELS[n];
    let cap = style.nodes.map_or(level.nodes, |c| c.min(level.nodes));
    let position = *game.position();
    // The youngest overlooks a mate in one half the time.
    if n == 0 && rng.below(2) == 0 {
        let mates = |m: Move| {
            let after = position.after(m);
            after.in_check(after.turn()) && !after.has_legal()
        };
        if legal.iter().any(|&m| !mates(m)) {
            legal.retain(|&m| !mates(m));
        }
    }
    let mut search = Search::new(game.hashes(), cap, hurry, level.quiesce, n >= 2, n >= 3);
    let (scored, depth) = search.root(&position, legal, level.depth, level.give);
    let best = scored.iter().copied().reduce(|a, b| if b.1 > a.1 { b } else { a })?;
    let mut chosen = best;
    // A mate is never traded for taste.
    if best.1 < MATE_BOUND {
        let near: Vec<(Move, i32)> = scored.into_iter().filter(|s| s.1 >= best.1 - level.give).collect();
        if near.len() > 1 {
            if rng.below(100) < level.lesser {
                chosen = near[rng.below(near.len() as u32) as usize];
            } else {
                let mut top = i32::MIN;
                for &(m, score) in &near {
                    let taste = style.temper.map_or(0, |t| style::bonus(t, &position, m, game.moves().len()));
                    let noise = rng.below(2 * level.noise as u32 + 1) as i32 - level.noise;
                    if score + taste + noise > top {
                        (top, chosen) = (score + taste + noise, (m, score));
                    }
                }
            }
        }
    }
    let (play, score) = chosen;
    let play = style.temper.map_or(play, |t| style::promotion(t, &position, play));
    let mate = (score.abs() >= MATE_BOUND).then(|| {
        let moves = ((MATE - score.abs() + 1) / 2).min(127) as i8;
        if score > 0 {
            moves
        } else {
            -moves
        }
    });
    Some(Thought { play, score, mate, depth, nodes: search.nodes })
}

/// What a beginner should hear before making `mv`, if anything.
pub fn warn(game: &Game, mv: Move) -> Option<Warning> {
    if !game.legal().contains(&mv) {
        return None;
    }
    let now = game.position();
    let mine = now.turn();
    let after = now.after(mv);
    let mut replies = Vec::new();
    after.legal(&mut replies);
    let mates = |p: &Position| p.in_check(p.turn()) && !p.has_legal();
    if replies.iter().any(|&r| mates(&after.after(r))) {
        return Some(Warning::MateNext);
    }
    // What the other side can win by taking, against what was had before.
    let before = eval::material(now, mine);
    let mut worst: Option<(i32, Square)> = None;
    for &r in &replies {
        let mut board = after;
        let Some((square, _)) = board.shift(r) else { continue };
        let left = search::exchanges(&after.after(r), 8, -MATE, MATE);
        let loss = before - left;
        if loss >= 200 && worst.is_none_or(|w| loss > w.0) {
            worst = Some((loss, square));
        }
    }
    worst.map(|w| Warning::Loose(w.1))
}

/// Would this player take an offered draw? `score` is its own view of the
/// position, `plies` how long the game has run.
pub fn takes_draw(score: i32, temper: Option<Temper>, plies: usize) -> bool {
    let at_most = match temper {
        Some(Temper::Sleepy) => 60,
        Some(Temper::Brave) => -300,
        _ => -30,
    };
    plies >= 30 && score <= at_most
}

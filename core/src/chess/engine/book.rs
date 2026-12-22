//! A few short openings for each temper, so that games do not all start alike.
//! Ordinary moves of chess, written out by us.

use crate::{
    buddy::Temper,
    chess::{
        board::{Move, Position},
        game::Game,
        notation::read_san,
    },
    holdem::Rng,
};

/// Eight lines each: the moves of both sides.
pub fn lines(temper: Option<Temper>) -> [&'static str; 8] {
    match temper {
        None => [
            "e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6",
            "e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6",
            "d4 d5 c4 e6 Nc3 Nf6 Nf3 Be7",
            "d4 Nf6 c4 g6 Nc3 Bg7 e4 d6",
            "Nf3 d5 g3 Nf6 Bg2 e6 O-O Be7",
            "c4 e5 Nc3 Nf6 Nf3 Nc6 g3 d5",
            "e4 e6 d4 d5 Nc3 Nf6 Bg5 Be7",
            "e4 c6 d4 d5 Nc3 dxe4 Nxe4 Bf5",
        ],
        Some(Temper::Sleepy) => [
            "Nf3 d5 g3 Nf6 Bg2 c6 O-O Bg4",
            "d4 d5 Nf3 Nf6 e3 e6 Bd3 c5",
            "e4 e5 Nf3 Nc6 Bc4 Bc5 d3 Nf6",
            "d4 Nf6 Nf3 e6 e3 Be7 Bd3 O-O",
            "e4 c6 d4 d5 exd5 cxd5 Bd3 Nc6",
            "c4 c6 Nf3 d5 e3 Nf6 Nc3 e6",
            "e4 e6 d4 d5 exd5 exd5 Nf3 Nf6",
            "d4 d5 Bf4 Nf6 e3 e6 Nf3 Bd6",
        ],
        Some(Temper::Nosy) => [
            "e4 e5 Qh5 Nc6 Bc4 g6 Qf3 Nf6",
            "e4 d5 exd5 Qxd5 Nc3 Qa5 d4 Nf6",
            "e4 e5 d4 exd4 Qxd4 Nc6 Qe3 Nf6",
            "d4 d5 c4 dxc4 e3 b5 a4 c6",
            "e4 c5 Nf3 Qa5 Nc3 Nc6 Bc4 e6",
            "e4 Nf6 e5 Nd5 d4 d6 c4 Nb6",
            "d4 e5 dxe5 Nc6 Nf3 Qe7 Bf4 Qb4",
            "c4 e5 g3 f5 Bg2 Nf6 Nc3 Bb4",
        ],
        Some(Temper::Brave) => [
            "e4 e5 f4 exf4 Nf3 g5 h4 g4",
            "e4 e5 Nf3 Nc6 Bc4 Bc5 b4 Bxb4",
            "e4 e5 d4 exd4 c3 dxc3 Bc4 cxb2",
            "d4 Nf6 c4 e5 dxe5 Ng4 Nf3 Nc6",
            "e4 c5 d4 cxd4 c3 dxc3 Nxc3 Nc6",
            "e4 e5 Nf3 f5 Nxe5 Qf6 d4 d6",
            "d4 d5 c4 e5 dxe5 d4 Nf3 Nc6",
            "e4 e5 Nc3 Nf6 f4 d5 fxe5 Nxe4",
        ],
        Some(Temper::Chatty) => [
            "e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6",
            "e4 e5 Nf3 Nc6 Bc4 Bc5 c3 Nf6",
            "d4 d5 c4 e6 Nc3 Nf6 Bg5 Be7",
            "d4 d5 c4 c6 Nf3 Nf6 Nc3 dxc4",
            "e4 c5 Nf3 Nc6 d4 cxd4 Nxd4 g6",
            "d4 Nf6 c4 e6 Nc3 Bb4 e3 O-O",
            "e4 e5 Nf3 Nf6 Nxe5 d6 Nf3 Nxe4",
            "c4 Nf6 Nc3 e6 e4 d5 e5 Ne4",
        ],
        Some(Temper::Gremlin) => [
            "h4 e5 Rh3 d5 Ra3 Bxa3",
            "Na3 e5 Nc4 Nc6 e4 Bc5",
            "b4 e5 Bb2 Bxb4 Bxe5 Nf6",
            "e4 g5 d4 h6 Nc3 Bg7",
            "g4 d5 Bg2 c6 h3 e5",
            "Nh3 d5 g3 e5 f4 Bxh3",
            "f4 e5 fxe5 d6 exd6 Bxd6",
            "e4 b6 d4 Bb7 Bd3 f5",
        ],
    }
}

fn plies(temper: Option<Temper>) -> usize {
    match temper {
        Some(Temper::Chatty) => 8,
        Some(Temper::Gremlin) => 4,
        _ => 6,
    }
}

/// A book move here, chosen by the seed among the lines the game still follows.
/// The Gremlin's first lines give things away, so it keeps only their start.
pub fn pick(game: &Game, temper: Option<Temper>, rng: &mut Rng) -> Option<Move> {
    let played = game.moves().len();
    if played >= plies(temper) || *game.start_position() != Position::start() {
        return None;
    }
    let mut next = Vec::new();
    'lines: for line in lines(temper) {
        let mut position = Position::start();
        let mut words = line.split(' ');
        for &m in game.moves() {
            if words.next().and_then(|w| read_san(&position, w)) != Some(m) {
                continue 'lines;
            }
            position = position.after(m);
        }
        if let Some(m) = words.next().and_then(|w| read_san(&position, w)) {
            next.push(m);
        }
    }
    (!next.is_empty()).then(|| next[rng.below(next.len() as u32) as usize])
}

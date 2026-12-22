//! A game: the moves so far, how it ended, what has been taken.

use serde::{Deserialize, Serialize};

use super::board::{castling_rook, Kind, Move, Piece, Position, Side, Square};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Won { by: Side, how: How },
    Drawn(Draw),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    Checkmate,
    Resigned,
    Time,
    Left,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Draw {
    Stalemate,
    Threefold,
    FiftyMoves,
    TooFewPieces,
    Agreed,
    TimeButNoMate,
}

/// What a move did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Played {
    pub piece: Piece,
    /// The square it stood on differs from the move's for en passant.
    pub taken: Option<(Square, Piece)>,
    /// The castling rook, from and to.
    pub rook: Option<(Square, Square)>,
    pub check: bool,
    pub end: Option<End>,
}

/// Why a move was not made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    Over,
    Empty,
    NotYours,
    CantGoThere,
    /// It would leave its own king attacked.
    InCheck,
}

#[derive(Clone, Debug)]
pub struct Game {
    start: Position,
    now: Position,
    moves: Vec<Move>,
    /// Of the start and of every position since.
    hashes: Vec<u64>,
    /// (who took it, what).
    taken: Vec<(Side, Kind)>,
    end: Option<End>,
}

impl Default for Game {
    fn default() -> Self {
        Game::new()
    }
}

impl Game {
    pub fn new() -> Game {
        Game::from_position(Position::start())
    }

    pub fn from_position(start: Position) -> Game {
        let mut g = Game { start, now: start, moves: Vec::new(), hashes: vec![start.hash()], taken: Vec::new(), end: None };
        g.end = g.judge();
        g
    }

    /// `None` if any of them is not a move of the game.
    pub fn from_moves(moves: &[Move]) -> Option<Game> {
        let mut g = Game::new();
        for &m in moves {
            g.play(m).ok()?;
        }
        Some(g)
    }

    pub fn play(&mut self, m: Move) -> Result<Played, Refused> {
        if self.end.is_some() {
            return Err(Refused::Over);
        }
        let piece = self.now.at(m.from).ok_or(Refused::Empty)?;
        if piece.side != self.now.turn() {
            return Err(Refused::NotYours);
        }
        if !self.legal().contains(&m) {
            let mut pseudo = Vec::new();
            self.now.pseudo(&mut pseudo);
            return Err(if pseudo.contains(&m) { Refused::InCheck } else { Refused::CantGoThere });
        }
        let taken = {
            let mut board = self.now;
            board.shift(m)
        };
        self.now = self.now.after(m);
        self.moves.push(m);
        self.hashes.push(self.now.hash());
        if let Some((_, t)) = taken {
            self.taken.push((piece.side, t.kind));
        }
        self.end = self.judge();
        Ok(Played { piece, taken, rook: castling_rook(piece, m), check: self.now.in_check(self.now.turn()), end: self.end })
    }

    /// The end the position itself makes, in the order the rules give.
    fn judge(&self) -> Option<End> {
        let p = &self.now;
        if !p.has_legal() {
            return Some(if p.in_check(p.turn()) {
                End::Won { by: p.turn().other(), how: How::Checkmate }
            } else {
                End::Drawn(Draw::Stalemate)
            });
        }
        if too_few(p) {
            return Some(End::Drawn(Draw::TooFewPieces));
        }
        if self.hashes.iter().filter(|&&h| h == p.hash()).count() >= 3 {
            return Some(End::Drawn(Draw::Threefold));
        }
        (p.halfmove() >= 100).then_some(End::Drawn(Draw::FiftyMoves))
    }

    /// Empty once the game is over.
    pub fn legal(&self) -> Vec<Move> {
        let mut out = Vec::with_capacity(48);
        if self.end.is_none() {
            self.now.legal(&mut out);
        }
        out
    }

    pub fn position(&self) -> &Position {
        &self.now
    }

    pub fn start_position(&self) -> &Position {
        &self.start
    }

    /// The position after so many half-moves (the latest, past the end).
    pub fn at_ply(&self, ply: usize) -> Position {
        self.moves.iter().take(ply).fold(self.start, |p, &m| p.after(m))
    }

    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    /// Of the start and every position since, the current one last.
    pub fn hashes(&self) -> &[u64] {
        &self.hashes
    }

    pub fn end(&self) -> Option<End> {
        self.end
    }

    /// What `side` has captured, in order.
    pub fn taken(&self, side: Side) -> Vec<Kind> {
        self.taken.iter().filter(|t| t.0 == side).map(|t| t.1).collect()
    }

    /// `side`'s material on the board less the other's.
    pub fn lead(&self, side: Side) -> i32 {
        Square::all().filter_map(|s| self.now.at(s)).map(|p| if p.side == side { p.kind.worth() } else { -p.kind.worth() }).sum()
    }

    /// Restore an end that the moves alone do not make.
    pub(super) fn set_end(&mut self, end: End) {
        self.end.get_or_insert(end);
    }

    pub fn resign(&mut self, side: Side) {
        self.end.get_or_insert(End::Won { by: side.other(), how: How::Resigned });
    }

    /// `side` left a game that leaving gives up.
    pub fn left(&mut self, side: Side) {
        self.end.get_or_insert(End::Won { by: side.other(), how: How::Left });
    }

    pub fn agree_draw(&mut self) {
        self.end.get_or_insert(End::Drawn(Draw::Agreed));
    }

    /// `side`'s clock ran out. A draw if the other could hardly mate: a bare
    /// king, or one knight or bishop against a bare king.
    pub fn out_of_time(&mut self, side: Side) {
        let count = |s: Side| {
            let others: Vec<Kind> =
                Square::all().filter_map(|q| self.now.at(q)).filter(|p| p.side == s && p.kind != Kind::King).map(|p| p.kind).collect();
            others
        };
        let theirs = count(side.other());
        let no_mate = theirs.is_empty() || (matches!(theirs[..], [Kind::Knight | Kind::Bishop]) && count(side).is_empty());
        self.end.get_or_insert(if no_mate { End::Drawn(Draw::TimeButNoMate) } else { End::Won { by: side.other(), how: How::Time } });
    }

    /// Take back half-moves; a finished game goes on.
    pub fn undo(&mut self, plies: usize) {
        let keep = self.moves.len().saturating_sub(plies);
        let moves = std::mem::take(&mut self.moves);
        *self = Game::from_position(self.start);
        for &m in &moves[..keep] {
            // These were all played before.
            let _ = self.play(m);
        }
    }
}

/// Neither side could ever mate: bare kings, one knight or bishop, or only
/// bishops that all stand on one colour.
pub(super) fn too_few(p: &Position) -> bool {
    let (mut knights, mut light, mut dark) = (0, 0, 0);
    for sq in Square::all() {
        match p.at(sq).map(|p| p.kind) {
            None | Some(Kind::King) => {}
            Some(Kind::Knight) => knights += 1,
            Some(Kind::Bishop) if sq.is_light() => light += 1,
            Some(Kind::Bishop) => dark += 1,
            Some(_) => return false,
        }
    }
    knights + light + dark <= 1 || (knights == 0 && (light == 0 || dark == 0))
}

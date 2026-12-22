//! Squares, pieces, moves and the position.

use std::{fmt, str::FromStr, sync::LazyLock};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::holdem::Rng;

/// 0 = a1, 1 = b1 .. 63 = h8. Reads and writes as "e4".
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Square(u8);

impl Square {
    /// `file` 0 (a) to 7 (h), `rank` 0 (first) to 7 (eighth).
    pub fn new(file: u8, rank: u8) -> Option<Square> {
        (file < 8 && rank < 8).then(|| Square(rank * 8 + file))
    }
    pub fn from_index(i: usize) -> Option<Square> {
        (i < 64).then_some(Square(i as u8))
    }
    /// For numbers known to be on the board.
    pub(super) const fn at_index(i: u8) -> Square {
        Square(i & 63)
    }
    pub fn all() -> impl Iterator<Item = Square> {
        (0..64).map(Square)
    }
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
    pub fn file(self) -> u8 {
        self.0 & 7
    }
    pub fn rank(self) -> u8 {
        self.0 >> 3
    }
    /// a1 is dark.
    pub fn is_light(self) -> bool {
        (self.file() + self.rank()) % 2 == 1
    }
    /// The square so many files and ranks away, if on the board.
    pub fn step(self, files: i8, ranks: i8) -> Option<Square> {
        let f = self.file() as i8 + files;
        let r = self.rank() as i8 + ranks;
        Square::new(u8::try_from(f).ok()?, u8::try_from(r).ok()?)
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", char::from(b'a' + self.file()), self.rank() + 1)
    }
}

impl fmt::Debug for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Square {
    type Err = BadText;
    fn from_str(s: &str) -> Result<Square, BadText> {
        match s.as_bytes() {
            [f @ b'a'..=b'h', r @ b'1'..=b'8'] => Ok(Square((r - b'1') * 8 + (f - b'a'))),
            _ => Err(BadText),
        }
    }
}

/// Text that is not a square or a move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadText;

impl fmt::Display for BadText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a chess square or move")
    }
}

impl std::error::Error for BadText {}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    White,
    Black,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::White => Side::Black,
            Side::Black => Side::White,
        }
    }
    pub fn index(self) -> usize {
        self as usize
    }
    /// Which way its pawns go, in ranks.
    pub fn forward(self) -> i8 {
        match self {
            Side::White => 1,
            Side::Black => -1,
        }
    }
    /// The rank its pieces start on (0 or 7).
    pub fn home(self) -> u8 {
        match self {
            Side::White => 0,
            Side::Black => 7,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Pawn, Kind::Knight, Kind::Bishop, Kind::Rook, Kind::Queen, Kind::King];
    /// What a pawn can become.
    pub const PROMOTIONS: [Kind; 4] = [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight];

    pub fn index(self) -> usize {
        self as usize
    }
    /// The usual count: pawn 1, knight and bishop 3, rook 5, queen 9, king 0.
    pub fn worth(self) -> i32 {
        [1, 3, 3, 5, 9, 0][self.index()]
    }
    /// The lower-case letter of FEN and of a move's text.
    pub fn letter(self) -> char {
        ['p', 'n', 'b', 'r', 'q', 'k'][self.index()]
    }
    pub fn from_letter(c: char) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.letter() == c.to_ascii_lowercase())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Piece {
    pub side: Side,
    pub kind: Kind,
}

/// From one square to another; castling is the king's two squares. Reads,
/// writes and serialises as "e2e4" or "e7e8q".
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Move {
    pub from: Square,
    pub to: Square,
    pub promo: Option<Kind>,
}

impl Move {
    pub fn new(from: Square, to: Square) -> Move {
        Move { from, to, promo: None }
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.from, self.to)?;
        match self.promo {
            Some(k) => write!(f, "{}", k.letter()),
            None => Ok(()),
        }
    }
}

impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Move {
    type Err = BadText;
    fn from_str(s: &str) -> Result<Move, BadText> {
        if !s.is_ascii() || !(4..=5).contains(&s.len()) {
            return Err(BadText);
        }
        let promo = match s[4..].chars().next() {
            Some(c) => Some(Kind::PROMOTIONS.into_iter().find(|k| k.letter() == c).ok_or(BadText)?),
            None => None,
        };
        Ok(Move { from: s[..2].parse()?, to: s[2..4].parse()?, promo })
    }
}

macro_rules! serde_as_text {
    ($t:ty) => {
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}
serde_as_text!(Square);
serde_as_text!(Move);

/// Castling rights: a bit each.
pub(super) const WHITE_SHORT: u8 = 1;
pub(super) const WHITE_LONG: u8 = 2;
pub(super) const BLACK_SHORT: u8 = 4;
pub(super) const BLACK_LONG: u8 = 8;

/// (right, side, the rook's home square).
const RIGHTS: [(u8, Side, u8); 4] =
    [(WHITE_SHORT, Side::White, 7), (WHITE_LONG, Side::White, 0), (BLACK_SHORT, Side::Black, 63), (BLACK_LONG, Side::Black, 56)];

/// The rights lost when a piece leaves, or lands on, this square.
fn lost_at(sq: Square) -> u8 {
    match sq.0 {
        0 => WHITE_LONG,
        4 => WHITE_SHORT | WHITE_LONG,
        7 => WHITE_SHORT,
        56 => BLACK_LONG,
        60 => BLACK_SHORT | BLACK_LONG,
        63 => BLACK_SHORT,
        _ => 0,
    }
}

struct Keys {
    piece: [[[u64; 64]; 6]; 2],
    black: u64,
    castling: [u64; 16],
    ep: [u64; 8],
}

static KEYS: LazyLock<Box<Keys>> = LazyLock::new(|| {
    let mut rng = Rng::new(0x4b69_6e67_7349_6365);
    let mut keys = Box::new(Keys { piece: [[[0; 64]; 6]; 2], black: 0, castling: [0; 16], ep: [0; 8] });
    keys.piece.iter_mut().flatten().flatten().for_each(|k| *k = rng.next_u64());
    keys.black = rng.next_u64();
    keys.castling.iter_mut().for_each(|k| *k = rng.next_u64());
    keys.ep.iter_mut().for_each(|k| *k = rng.next_u64());
    keys
});

fn key(keys: &Keys, p: Piece, sq: Square) -> u64 {
    keys.piece[p.side.index()][p.kind.index()][sq.index()]
}

/// The board and everything else the next move depends on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub(super) squares: [Option<Piece>; 64],
    pub(super) turn: Side,
    pub(super) castling: u8,
    /// Set only when a legal en passant capture exists.
    pub(super) ep: Option<Square>,
    pub(super) halfmove: u16,
    pub(super) fullmove: u16,
    pub(super) kings: [Square; 2],
    pub(super) hash: u64,
}

impl fmt::Debug for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.fen())
    }
}

impl Position {
    pub fn start() -> Position {
        const BACK: [Kind; 8] =
            [Kind::Rook, Kind::Knight, Kind::Bishop, Kind::Queen, Kind::King, Kind::Bishop, Kind::Knight, Kind::Rook];
        let mut squares = [None; 64];
        for (f, kind) in BACK.into_iter().enumerate() {
            squares[f] = Some(Piece { side: Side::White, kind });
            squares[8 + f] = Some(Piece { side: Side::White, kind: Kind::Pawn });
            squares[48 + f] = Some(Piece { side: Side::Black, kind: Kind::Pawn });
            squares[56 + f] = Some(Piece { side: Side::Black, kind });
        }
        let mut p = Position {
            squares,
            turn: Side::White,
            castling: WHITE_SHORT | WHITE_LONG | BLACK_SHORT | BLACK_LONG,
            ep: None,
            halfmove: 0,
            fullmove: 1,
            kings: [Square(4), Square(60)],
            hash: 0,
        };
        p.hash = p.full_hash();
        p
    }

    /// `None` if the text is not a position a game could be in.
    pub fn from_fen(text: &str) -> Option<Position> {
        if text.len() > 120 {
            return None;
        }
        let mut words = text.split_ascii_whitespace();
        let mut squares = [None; 64];
        let rows: Vec<&str> = words.next()?.split('/').collect();
        if rows.len() != 8 {
            return None;
        }
        let mut kings = [None; 2];
        let mut count = [0u8; 2];
        for (i, row) in rows.iter().enumerate() {
            let rank = 7 - i as u8;
            let mut file = 0u8;
            for c in row.chars() {
                if let Some(n @ 1..=8) = c.to_digit(10) {
                    file += n as u8;
                    if file > 8 {
                        return None;
                    }
                    continue;
                }
                let kind = Kind::from_letter(c)?;
                let side = if c.is_ascii_uppercase() { Side::White } else { Side::Black };
                let sq = Square::new(file, rank)?;
                if kind == Kind::Pawn && (rank == 0 || rank == 7) {
                    return None;
                }
                if kind == Kind::King && kings[side.index()].replace(sq).is_some() {
                    return None;
                }
                count[side.index()] += 1;
                squares[sq.index()] = Some(Piece { side, kind });
                file += 1;
            }
            if file != 8 {
                return None;
            }
        }
        if count.iter().any(|&n| n > 16) {
            return None;
        }
        let turn = match words.next()? {
            "w" => Side::White,
            "b" => Side::Black,
            _ => return None,
        };
        let mut castling = 0;
        let rights = words.next().unwrap_or("-");
        if rights != "-" {
            for c in rights.chars() {
                castling |= match c {
                    'K' => WHITE_SHORT,
                    'Q' => WHITE_LONG,
                    'k' => BLACK_SHORT,
                    'q' => BLACK_LONG,
                    _ => return None,
                };
            }
        }
        // A right without the king and rook at home is not one.
        for (right, side, rook) in RIGHTS {
            let king = Square(side.home() * 8 + 4);
            if squares[king.index()] != Some(Piece { side, kind: Kind::King })
                || squares[usize::from(rook)] != Some(Piece { side, kind: Kind::Rook })
            {
                castling &= !right;
            }
        }
        let ep = match words.next().unwrap_or("-") {
            "-" => None,
            s => Some(s.parse::<Square>().ok()?),
        };
        let halfmove = match words.next() {
            Some(n) => n.parse().ok()?,
            None => 0,
        };
        let fullmove = match words.next() {
            Some(n) => n.parse::<u16>().ok()?.max(1),
            None => 1,
        };
        if words.next().is_some() {
            return None;
        }
        let kings = [kings[0]?, kings[1]?];
        let mut p = Position { squares, turn, castling, ep: None, halfmove, fullmove, kings, hash: 0 };
        // The side that just moved cannot have left its king attacked.
        if p.in_check(turn.other()) {
            return None;
        }
        if let Some(ep) = ep {
            let them = turn.other();
            let rank = if turn == Side::White { 5 } else { 2 };
            let pawn = ep.step(0, them.forward())?;
            if ep.rank() != rank || squares[ep.index()].is_some() || squares[pawn.index()] != Some(Piece { side: them, kind: Kind::Pawn }) {
                return None;
            }
            if p.can_take_en_passant(ep) {
                p.ep = Some(ep);
            }
        }
        p.hash = p.full_hash();
        Some(p)
    }

    pub fn fen(&self) -> String {
        let mut s = String::new();
        for rank in (0..8u8).rev() {
            let mut gap = 0;
            for file in 0..8u8 {
                match self.squares[usize::from(rank * 8 + file)] {
                    None => gap += 1,
                    Some(p) => {
                        if gap > 0 {
                            s.push(char::from(b'0' + gap));
                            gap = 0;
                        }
                        let c = p.kind.letter();
                        s.push(if p.side == Side::White { c.to_ascii_uppercase() } else { c });
                    }
                }
            }
            if gap > 0 {
                s.push(char::from(b'0' + gap));
            }
            if rank > 0 {
                s.push('/');
            }
        }
        s.push_str(if self.turn == Side::White { " w " } else { " b " });
        if self.castling == 0 {
            s.push('-');
        }
        for (bit, c) in [(WHITE_SHORT, 'K'), (WHITE_LONG, 'Q'), (BLACK_SHORT, 'k'), (BLACK_LONG, 'q')] {
            if self.castling & bit != 0 {
                s.push(c);
            }
        }
        let ep = self.ep.map_or_else(|| "-".to_owned(), |e| e.to_string());
        format!("{s} {ep} {} {}", self.halfmove, self.fullmove)
    }

    pub fn at(&self, sq: Square) -> Option<Piece> {
        self.squares[sq.index()]
    }
    pub fn turn(&self) -> Side {
        self.turn
    }
    pub fn king(&self, side: Side) -> Square {
        self.kings[side.index()]
    }
    /// The square a pawn may take en passant on, if it really can.
    pub fn en_passant(&self) -> Option<Square> {
        self.ep
    }
    /// Half-moves since a pawn moved or something was taken.
    pub fn halfmove(&self) -> u16 {
        self.halfmove
    }
    pub fn fullmove(&self) -> u16 {
        self.fullmove
    }
    /// The same for the same pieces, turn, castling and en passant.
    pub fn hash(&self) -> u64 {
        self.hash
    }

    pub(super) fn full_hash(&self) -> u64 {
        let keys = &**KEYS;
        let mut h = keys.castling[usize::from(self.castling)];
        for sq in Square::all() {
            if let Some(p) = self.at(sq) {
                h ^= key(keys, p, sq);
            }
        }
        if self.turn == Side::Black {
            h ^= keys.black;
        }
        if let Some(ep) = self.ep {
            h ^= keys.ep[usize::from(ep.file())];
        }
        h
    }

    /// Move the pieces only: the capture, the castling rook and the promotion.
    /// Returns what was taken and where.
    pub(super) fn shift(&mut self, m: Move) -> Option<(Square, Piece)> {
        let piece = self.squares[m.from.index()]?;
        let mut taken = self.squares[m.to.index()].map(|p| (m.to, p));
        if piece.kind == Kind::Pawn && m.from.file() != m.to.file() && taken.is_none() {
            // En passant: the pawn beside.
            let sq = Square((m.from.0 & !7) | m.to.file());
            taken = self.squares[sq.index()].take().map(|p| (sq, p));
        }
        self.squares[m.from.index()] = None;
        self.squares[m.to.index()] = Some(Piece { side: piece.side, kind: m.promo.unwrap_or(piece.kind) });
        if piece.kind == Kind::King {
            self.kings[piece.side.index()] = m.to;
            if let Some((from, to)) = castling_rook(piece, m) {
                self.squares[to.index()] = self.squares[from.index()].take();
            }
        }
        taken
    }

    /// The position after a move. **Legal moves only.**
    pub fn after(&self, m: Move) -> Position {
        let mut p = *self;
        let keys = &**KEYS;
        let Some(piece) = self.at(m.from) else { return p };
        let taken = p.shift(m);
        p.hash ^= keys.black ^ key(keys, piece, m.from);
        if let Some(now) = p.at(m.to) {
            p.hash ^= key(keys, now, m.to);
        }
        if let Some((sq, t)) = taken {
            p.hash ^= key(keys, t, sq);
        }
        if let Some((from, to)) = castling_rook(piece, m) {
            let rook = Piece { side: piece.side, kind: Kind::Rook };
            p.hash ^= key(keys, rook, from) ^ key(keys, rook, to);
        }
        p.castling &= !(lost_at(m.from) | lost_at(m.to));
        p.hash ^= keys.castling[usize::from(self.castling)] ^ keys.castling[usize::from(p.castling)];
        if let Some(ep) = self.ep {
            p.hash ^= keys.ep[usize::from(ep.file())];
        }
        p.ep = None;
        p.turn = self.turn.other();
        p.halfmove = if piece.kind == Kind::Pawn || taken.is_some() { 0 } else { self.halfmove.saturating_add(1) };
        if self.turn == Side::Black {
            p.fullmove = self.fullmove.saturating_add(1);
        }
        if piece.kind == Kind::Pawn && m.from.rank().abs_diff(m.to.rank()) == 2 {
            let over = Square((m.from.0 + m.to.0) / 2);
            if p.can_take_en_passant(over) {
                p.ep = Some(over);
                p.hash ^= keys.ep[usize::from(over.file())];
            }
        }
        debug_assert_eq!(p.hash, p.full_hash(), "{m} from {self:?}");
        p
    }

    /// The same position with the other side to move (the engine's null move).
    pub(super) fn pass(&self) -> Position {
        let mut p = *self;
        if let Some(ep) = p.ep.take() {
            p.hash ^= KEYS.ep[usize::from(ep.file())];
        }
        p.hash ^= KEYS.black;
        p.turn = p.turn.other();
        p.halfmove = p.halfmove.saturating_add(1);
        p
    }

    /// Would a pawn of the side to move really be able to take on `ep`?
    fn can_take_en_passant(&self, ep: Square) -> bool {
        let us = self.turn;
        [-1, 1].into_iter().any(|side| {
            ep.step(side, -us.forward())
                .is_some_and(|from| self.at(from) == Some(Piece { side: us, kind: Kind::Pawn }) && self.safe(Move::new(from, ep), Some(ep)))
        })
    }

    /// Does this move leave the mover's own king unattacked? `ep` is the en
    /// passant square it may use.
    pub(super) fn safe(&self, m: Move, ep: Option<Square>) -> bool {
        let mut p = *self;
        p.ep = ep;
        p.shift(m);
        !p.in_check(self.turn)
    }
}

/// (from, to) of the rook, if this king's move is castling.
pub(super) fn castling_rook(piece: Piece, m: Move) -> Option<(Square, Square)> {
    if piece.kind != Kind::King || m.from.file() != 4 || m.from.rank() != m.to.rank() {
        return None;
    }
    let row = m.from.0 & !7;
    match m.to.file() {
        6 => Some((Square(row + 7), Square(row + 5))),
        2 => Some((Square(row), Square(row + 3))),
        _ => None,
    }
}

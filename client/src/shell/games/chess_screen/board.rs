//! What a press means, and the pieces and marks of one frame on the board. It
//! knows nothing about the room or the rest of the page.

use banada_core::chess::{End, Game, How, Kind, Move, Piece, Position, Refused, Side, Square};
use banada_ui::{
    self as kit,
    chess_art::{paint_capture, paint_piece, Moment, Set},
};
use eframe::egui::{vec2, Color32, Painter, Pos2, Shape, Stroke};

use super::layout::Layout;

/// What pressing a square does, for the side to move.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Select(Square),
    Clear,
    Move(Move),
    /// Ask what the pawn becomes.
    Promote(Square, Square),
    Refuse(Refused),
    Nothing,
}

/// The legal moves of the piece on `from`.
pub fn moves_from(game: &Game, from: Square) -> Vec<Move> {
    game.legal().into_iter().filter(|m| m.from == from).collect()
}

pub fn tap(game: &Game, selected: Option<Square>, at: Square) -> Tap {
    let mine = game.position().at(at).is_some_and(|p| p.side == game.position().turn());
    if selected == Some(at) {
        return Tap::Clear;
    }
    if let Some(from) = selected {
        let found: Vec<Move> = moves_from(game, from).into_iter().filter(|m| m.to == at).collect();
        if let Some(&first) = found.first() {
            return if first.promo.is_some() { Tap::Promote(from, at) } else { Tap::Move(first) };
        }
    }
    if mine {
        return Tap::Select(at);
    }
    match selected {
        Some(from) => {
            let promo = (game.position().at(from).is_some_and(|p| p.kind == Kind::Pawn) && matches!(at.rank(), 0 | 7)).then_some(Kind::Queen);
            match game.clone().play(Move { from, to: at, promo }) {
                Err(why) => Tap::Refuse(why),
                Ok(_) => Tap::Nothing,
            }
        }
        None => Tap::Nothing,
    }
}

/// The squares of the promotion picker, in `Kind::PROMOTIONS`' order: the
/// queen on the pawn's target, the rest running into the board.
pub fn picker(at: &Layout, to: Square) -> [Square; 4] {
    let (col, row) = at.cell(to);
    [0, 1, 2, 3].map(|i| at.seen(col, if row < 4 { row + i } else { row - i }).unwrap_or(to))
}

/// A castling king's rook: from and to.
pub fn castling(piece: Piece, m: Move) -> Option<(Square, Square)> {
    if piece.kind != Kind::King || m.from.file().abs_diff(m.to.file()) != 2 {
        return None;
    }
    let (from, to) = if m.to.file() == 6 { (7, 5) } else { (0, 3) };
    Some((Square::new(from, m.from.rank())?, Square::new(to, m.from.rank())?))
}

/// The piece a move takes, and the square it stood on.
pub fn taken_by(before: &Position, m: Move) -> Option<(Square, Piece)> {
    if let Some(p) = before.at(m.to) {
        return Some((m.to, p));
    }
    let pawn = before.at(m.from).is_some_and(|p| p.kind == Kind::Pawn);
    let square = Square::new(m.to.file(), m.from.rank())?;
    (pawn && m.from.file() != m.to.file()).then(|| before.at(square).map(|p| (square, p))).flatten()
}

/// One frame of the board.
pub struct Scene<'a> {
    pub game: &'a Game,
    /// The pieces' looks; their size is set square by square.
    pub set: Set<'a>,
    pub at: Layout,
    /// The move being shown (its index) and how far along, 0 to 1. The board
    /// is otherwise as after all moves.
    pub moving: Option<(usize, f32)>,
    pub selected: Option<Square>,
    /// The piece the buddy points at.
    pub hint: Option<Square>,
    /// The square under the pointer, if a press would do something.
    pub hovered: Option<Square>,
    /// A piece in the hand, at the pointer.
    pub drag: Option<(Square, Pos2)>,
    /// How far the king in check has shivered.
    pub check: f32,
    /// The end, and how far its little scene is.
    pub end: Option<(End, f32)>,
}

impl<'a> Scene<'a> {
    /// The board as it was before the move being shown.
    fn position(&self) -> Position {
        match self.moving {
            Some((ply, _)) => self.game.at_ply(ply),
            None => *self.game.position(),
        }
    }

    /// The set for a piece on `sq`.
    fn set_on(&self, sq: Square) -> Set<'a> {
        Set { square: self.at.piece(sq), ..self.set }
    }

    fn fill(&self, painter: &Painter, sq: Square, inset: f32, fill: Color32, edge: Stroke) {
        painter.add(Shape::convex_polygon(self.at.quad(sq, inset), fill, edge));
    }

    /// A round mark lying on a square, `r` of its width across each way.
    fn spot(&self, painter: &Painter, sq: Square, r: f32, fill: Color32, edge: Stroke) {
        let wide = self.at.width(sq) * r;
        let c = self.at.centre(sq);
        let points = (0..32).map(|i| c + vec2(wide, wide * 0.7) * eframe::egui::Vec2::angled(i as f32 / 32.0 * std::f32::consts::TAU)).collect();
        painter.add(Shape::convex_polygon(points, fill, edge));
    }

    /// The squares that mean something now, and where the picked piece may go.
    /// They lie on the ice, under the pieces.
    pub fn marks(&self, painter: &Painter) {
        let moves = self.game.moves();
        let tint = |c: Color32, a: u8| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a);
        let edge = |width: f32, c: Color32| Stroke::new(self.at.len(width), c);
        // The last move shown: the one moving, or the latest.
        let last = self.moving.map(|m| m.0).or_else(|| moves.len().checked_sub(1));
        if let Some(&m) = last.and_then(|i| moves.get(i)) {
            let amber = kit::pal::amber();
            for sq in [m.from, m.to] {
                self.fill(painter, sq, 0.0, tint(amber, 107), edge(2.0, amber));
            }
        }
        let position = self.position();
        if position.in_check(position.turn()) {
            let red = Color32::from_rgb(0xff, 0x5d, 0x7a);
            self.fill(painter, position.king(position.turn()), 0.03, tint(red, 115), edge(3.0, Color32::from_rgb(0xff, 0x8a, 0x9d)));
        }
        if let Some(sq) = self.selected {
            self.fill(painter, sq, 0.03, tint(kit::pal::cyan(), 102), edge(3.0, Color32::from_rgb(0xc4, 0xf8, 0xff)));
        }
        if let Some(sq) = self.hint {
            let mint = kit::pal::mint();
            self.fill(painter, sq, 0.03, tint(mint, 87), edge(3.0, mint));
        }
        if let Some(sq) = self.hovered {
            self.fill(painter, sq, 0.0, tint(kit::pal::cyan(), 48), Stroke::NONE);
        }
        let Some(from) = self.selected else { return };
        let warm = kit::pal::warm_white();
        for m in moves_from(self.game, from) {
            // One mark for the four promotions.
            if m.promo.is_some_and(|k| k != Kind::Queen) {
                continue;
            }
            if taken_by(self.game.position(), m).is_some() {
                self.spot(painter, m.to, 0.45, Color32::TRANSPARENT, edge(4.0, warm));
            } else {
                self.spot(painter, m.to, 0.15, tint(warm, 230), Stroke::NONE);
            }
        }
    }

    /// The two armies, the move on its way and the piece in the hand.
    pub fn pieces(&self, painter: &Painter) {
        let moves = self.game.moves();
        let position = self.position();
        let checked = position.in_check(position.turn()).then(|| position.king(position.turn()));

        // The movers are drawn by the move itself.
        let moving = self.moving.and_then(|(ply, t)| {
            let &m = moves.get(ply)?;
            Some((m, position.at(m.from)?, t))
        });
        let mut hidden: Vec<Square> = Vec::new();
        if let Some((m, piece, _)) = moving {
            hidden.push(m.from);
            hidden.extend(taken_by(&position, m).map(|t| t.0));
            hidden.extend(castling(piece, m).map(|r| r.0));
        }
        hidden.extend(self.drag.map(|d| d.0));

        // Back to front, so a tall piece overlaps the one behind.
        for row in 0..8 {
            for col in 0..8 {
                let Some(sq) = self.at.seen(col, row) else { continue };
                let Some(piece) = position.at(sq) else { continue };
                if hidden.contains(&sq) {
                    continue;
                }
                let moment = match self.end {
                    Some((end, t)) if self.moving.is_none() => end_moment(&position, end, t, sq, piece),
                    _ if checked == Some(sq) && self.check < 1.0 => Moment::Shiver(self.check),
                    _ => Moment::Stand,
                };
                // The picked one is lifted a little.
                let lift = if self.selected == Some(sq) { self.at.width(sq) * 0.1 } else { 0.0 };
                paint_piece(painter, &self.set_on(sq), piece, self.at.foot(sq) - vec2(0.0, lift), moment);
            }
        }

        if let Some((m, piece, t)) = moving {
            self.moving_piece(painter, &position, m, piece, t);
        }
        if let Some((from, pointer)) = self.drag {
            if let Some(piece) = position.at(from) {
                let set = self.set_on(from);
                paint_piece(painter, &set, piece, pointer + vec2(0.0, set.square * 0.5), Moment::Held);
            }
        }
    }

    /// `piece` slid `k` of the way from `from` to `to`, growing with its row.
    fn slide(&self, painter: &Painter, piece: Piece, from: Square, to: Square, k: f32, moment: Moment) {
        let k = ease(k);
        let set = self.set_on(to);
        let grow = self.at.piece(from) / set.square;
        let foot = self.at.foot(from) + (self.at.foot(to) - self.at.foot(from)) * k;
        paint_piece(painter, &Set { grow: grow + (1.0 - grow) * k, ..set }, piece, foot, moment);
    }

    fn moving_piece(&self, painter: &Painter, position: &Position, m: Move, piece: Piece, t: f32) {
        let promoted = m.promo.map(|kind| Piece { side: piece.side, kind });
        if let Some((square, taken)) = taken_by(position, m) {
            let set = self.set_on(square);
            let grow = self.at.piece(m.from) / set.square;
            paint_capture(painter, &set, piece, taken, self.at.foot(m.from), self.at.foot(square), grow, t);
            return;
        }
        if let Some((from, to)) = castling(piece, m) {
            if let Some(rook) = position.at(from) {
                self.slide(painter, rook, from, to, t, Moment::Stand);
            }
        }
        match promoted {
            // The pawn steps up, then stands up as its new piece.
            Some(new) if t >= 0.4 => paint_piece(painter, &self.set_on(m.to), new, self.at.foot(m.to), Moment::GrowUp((t - 0.4) / 0.6)),
            Some(_) => self.slide(painter, piece, m.from, m.to, t / 0.4, Moment::Stand),
            None => self.slide(painter, piece, m.from, m.to, t, Moment::Stand),
        }
    }

    /// The promotion picker, over the board.
    pub fn picking(&self, painter: &Painter, side: Side, cells: [Square; 4], hovered: Option<usize>) {
        let all = [(0.0, 0.0), (8.0, 0.0), (8.0, 8.0), (0.0, 8.0)].map(|(u, v)| self.at.at(u, v));
        painter.add(Shape::convex_polygon(all.to_vec(), Color32::from_black_alpha(110), Stroke::NONE));
        for (i, (sq, kind)) in cells.into_iter().zip(Kind::PROMOTIONS).enumerate() {
            let width = self.at.len(if hovered == Some(i) { 4.0 } else { 2.0 });
            self.fill(painter, sq, 0.02, kit::look().ground, Stroke::new(width, kit::accent()));
            paint_piece(painter, &self.set_on(sq), Piece { side, kind }, self.at.foot(sq), Moment::Stand);
        }
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Kings lie down, hop or wave; the winner's army hops in a wave outwards.
fn end_moment(position: &Position, end: End, t: f32, sq: Square, piece: Piece) -> Moment {
    match end {
        End::Won { by, how } => match piece.kind {
            Kind::King if piece.side != by => Moment::Sleep(t),
            Kind::King => Moment::Happy(t),
            _ if piece.side == by && how == How::Checkmate => {
                let king = position.king(by);
                let far = king.file().abs_diff(sq.file()).max(king.rank().abs_diff(sq.rank()));
                Moment::Happy((t * 1.6 - f32::from(far) * 0.08).clamp(0.0, 1.0))
            }
            _ => Moment::Stand,
        },
        End::Drawn(_) if piece.kind == Kind::King => Moment::Wave(t),
        End::Drawn(_) => Moment::Stand,
    }
}

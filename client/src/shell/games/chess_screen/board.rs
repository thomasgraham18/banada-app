//! The board: which square is where, what a press means, and the drawing of
//! one frame. It knows nothing about the room or the panel.

use banada_core::chess::{End, Game, How, Kind, Move, Piece, Position, Refused, Side, Square};
use banada_ui::{
    self as kit,
    chess_art::{self, paint_capture, paint_piece, Moment, Set},
    mono,
};
use eframe::egui::{
    pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};

/// Marks on the board are white edged in this, so they show on both squares.
const DARK: Color32 = Color32::from_rgb(0x12, 0x17, 0x30);

/// Where the board is on screen.
#[derive(Clone, Copy)]
pub struct Geometry {
    pub rect: Rect,
    pub square: f32,
    /// Black at the bottom.
    pub flip: bool,
}

impl Geometry {
    pub fn rect_of(&self, s: Square) -> Rect {
        let (col, row) = if self.flip {
            (7 - s.file(), s.rank())
        } else {
            (s.file(), 7 - s.rank())
        };
        Rect::from_min_size(
            self.rect.min + vec2(f32::from(col), f32::from(row)) * self.square,
            Vec2::splat(self.square),
        )
    }

    /// Where a piece on `s` stands.
    pub fn foot(&self, s: Square) -> Pos2 {
        self.rect_of(s).center_bottom()
    }

    pub fn square_at(&self, p: Pos2) -> Option<Square> {
        let at = (p - self.rect.min) / self.square;
        if !(0.0..8.0).contains(&at.x) || !(0.0..8.0).contains(&at.y) {
            return None;
        }
        let (col, row) = (at.x as u8, at.y as u8);
        if self.flip {
            Square::new(7 - col, row)
        } else {
            Square::new(col, 7 - row)
        }
    }
}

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
    game.legal()
        .into_iter()
        .filter(|m| m.from == from)
        .collect()
}

pub fn tap(game: &Game, selected: Option<Square>, at: Square) -> Tap {
    let mine = game
        .position()
        .at(at)
        .is_some_and(|p| p.side == game.position().turn());
    if selected == Some(at) {
        return Tap::Clear;
    }
    if let Some(from) = selected {
        let found: Vec<Move> = moves_from(game, from)
            .into_iter()
            .filter(|m| m.to == at)
            .collect();
        if let Some(&first) = found.first() {
            return if first.promo.is_some() {
                Tap::Promote(from, at)
            } else {
                Tap::Move(first)
            };
        }
    }
    if mine {
        return Tap::Select(at);
    }
    match selected {
        Some(from) => {
            let promo = (game
                .position()
                .at(from)
                .is_some_and(|p| p.kind == Kind::Pawn)
                && matches!(at.rank(), 0 | 7))
            .then_some(Kind::Queen);
            match game.clone().play(Move {
                from,
                to: at,
                promo,
            }) {
                Err(why) => Tap::Refuse(why),
                Ok(_) => Tap::Nothing,
            }
        }
        None => Tap::Nothing,
    }
}

/// The squares of the promotion picker, in `Kind::PROMOTIONS`' order: the
/// queen on the pawn's target, the rest running into the board.
pub fn picker(geo: &Geometry, to: Square) -> [Rect; 4] {
    let first = geo.rect_of(to);
    let down = if first.center().y < geo.rect.center().y {
        1.0
    } else {
        -1.0
    };
    [0.0, 1.0, 2.0, 3.0].map(|i| first.translate(vec2(0.0, down * i * geo.square)))
}

/// A castling king's rook: from and to.
pub fn castling(piece: Piece, m: Move) -> Option<(Square, Square)> {
    if piece.kind != Kind::King || m.from.file().abs_diff(m.to.file()) != 2 {
        return None;
    }
    let (from, to) = if m.to.file() == 6 { (7, 5) } else { (0, 3) };
    Some((
        Square::new(from, m.from.rank())?,
        Square::new(to, m.from.rank())?,
    ))
}

/// The piece a move takes, and the square it stood on.
pub fn taken_by(before: &Position, m: Move) -> Option<(Square, Piece)> {
    if let Some(p) = before.at(m.to) {
        return Some((m.to, p));
    }
    let pawn = before.at(m.from).is_some_and(|p| p.kind == Kind::Pawn);
    let square = Square::new(m.to.file(), m.from.rank())?;
    (pawn && m.from.file() != m.to.file())
        .then(|| before.at(square).map(|p| (square, p)))
        .flatten()
}

/// One frame of the board.
pub struct Scene<'a> {
    pub game: &'a Game,
    pub set: Set<'a>,
    pub geo: Geometry,
    /// The move being shown (its index) and how far along, 0 to 1. The board
    /// is otherwise as after all moves.
    pub moving: Option<(usize, f32)>,
    pub selected: Option<Square>,
    /// The piece the buddy points at.
    pub hint: Option<Square>,
    /// A piece in the hand, at the pointer.
    pub drag: Option<(Square, Pos2)>,
    /// How far the king in check has shivered.
    pub check: f32,
    /// The end, and how far its little scene is.
    pub end: Option<(End, f32)>,
}

pub fn paint(painter: &Painter, scene: &Scene) {
    let geo = &scene.geo;
    let [light, dark] = chess_art::squares();
    for sq in Square::all() {
        let r = geo.rect_of(sq);
        painter.rect_filled(r, 0.0, if sq.is_light() { light } else { dark });
    }
    let moves = scene.game.moves();
    // The last move shown is tinted: the one moving, or the latest.
    let last = scene
        .moving
        .map(|m| m.0)
        .or_else(|| moves.len().checked_sub(1));
    if let Some(&m) = last.and_then(|i| moves.get(i)) {
        for sq in [m.from, m.to] {
            painter.rect_filled(geo.rect_of(sq), 0.0, kit::pal::amber().gamma_multiply(0.42));
        }
    }
    if let Some(sq) = scene.selected {
        let r = geo.rect_of(sq);
        painter.rect_filled(r, 0.0, kit::accent().gamma_multiply(0.45));
        painter.rect_stroke(r, 0.0, Stroke::new(3.0, kit::accent()), StrokeKind::Inside);
    }
    if let Some(sq) = scene.hint {
        let r = geo.rect_of(sq);
        painter.rect_filled(r, 0.0, kit::pal::amber().gamma_multiply(0.45));
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(4.0, kit::pal::amber()),
            StrokeKind::Inside,
        );
    }
    let position = match scene.moving {
        Some((ply, _)) => scene.game.at_ply(ply),
        None => *scene.game.position(),
    };
    let side = position.turn();
    let checked = position.in_check(side).then(|| position.king(side));
    if let Some(sq) = checked {
        let r = geo.rect_of(sq);
        painter.rect_filled(r, 0.0, kit::pal::error().gamma_multiply(0.45));
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(3.0, kit::pal::error()),
            StrokeKind::Inside,
        );
    }
    letters(painter, geo, [light, dark]);

    // The movers are drawn by the move itself.
    let moving = scene.moving.and_then(|(ply, t)| {
        let &m = moves.get(ply)?;
        Some((m, position.at(m.from)?, t))
    });
    let mut hidden: Vec<Square> = Vec::new();
    if let Some((m, piece, _)) = moving {
        hidden.push(m.from);
        hidden.extend(taken_by(&position, m).map(|t| t.0));
        hidden.extend(castling(piece, m).map(|r| r.0));
    }
    hidden.extend(scene.drag.map(|d| d.0));

    // From the top of the screen down, so a tall piece overlaps the one behind.
    let mut order: Vec<Square> = Square::all().collect();
    order.sort_by(|a, b| geo.rect_of(*a).top().total_cmp(&geo.rect_of(*b).top()));
    for sq in order {
        let Some(piece) = position.at(sq) else {
            continue;
        };
        if hidden.contains(&sq) {
            continue;
        }
        let moment = match scene.end {
            Some((end, t)) if scene.moving.is_none() => end_moment(&position, end, t, sq, piece),
            _ if checked == Some(sq) && scene.check < 1.0 => Moment::Shiver(scene.check),
            _ => Moment::Stand,
        };
        paint_piece(painter, &scene.set, piece, geo.foot(sq), moment);
    }

    if let Some((m, piece, t)) = moving {
        paint_move(painter, scene, &position, m, piece, t);
    }
    if let Some(from) = scene.selected {
        targets(painter, scene, from);
    }
    if let Some((from, at)) = scene.drag {
        if let Some(piece) = position.at(from) {
            paint_piece(
                painter,
                &scene.set,
                piece,
                at + vec2(0.0, geo.square * 0.5),
                Moment::Held,
            );
        }
    }
}

fn paint_move(
    painter: &Painter,
    scene: &Scene,
    position: &Position,
    m: Move,
    piece: Piece,
    t: f32,
) {
    let geo = &scene.geo;
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    let slide = |from: Square, to: Square, k: f32| {
        geo.foot(from) + (geo.foot(to) - geo.foot(from)) * ease(k)
    };
    let promoted = m.promo.map(|kind| Piece {
        side: piece.side,
        kind,
    });
    if let Some((square, taken)) = taken_by(position, m) {
        paint_capture(
            painter,
            &scene.set,
            piece,
            taken,
            geo.foot(m.from),
            geo.foot(square),
            t,
        );
        return;
    }
    if let Some((from, to)) = castling(piece, m) {
        if let Some(rook) = position.at(from) {
            paint_piece(painter, &scene.set, rook, slide(from, to, t), Moment::Stand);
        }
    }
    match promoted {
        // The pawn steps up, then stands up as its new piece.
        Some(new) if t >= 0.4 => paint_piece(
            painter,
            &scene.set,
            new,
            geo.foot(m.to),
            Moment::GrowUp((t - 0.4) / 0.6),
        ),
        Some(_) => paint_piece(
            painter,
            &scene.set,
            piece,
            slide(m.from, m.to, t / 0.4),
            Moment::Stand,
        ),
        None => paint_piece(
            painter,
            &scene.set,
            piece,
            slide(m.from, m.to, t),
            Moment::Stand,
        ),
    }
}

/// Kings lie down, hop or wave; the winner's army hops in a wave outwards.
fn end_moment(position: &Position, end: End, t: f32, sq: Square, piece: Piece) -> Moment {
    match end {
        End::Won { by, how } => match piece.kind {
            Kind::King if piece.side != by => Moment::Sleep(t),
            Kind::King => Moment::Happy(t),
            _ if piece.side == by && how == How::Checkmate => {
                let king = position.king(by);
                let far = king
                    .file()
                    .abs_diff(sq.file())
                    .max(king.rank().abs_diff(sq.rank()));
                Moment::Happy((t * 1.6 - f32::from(far) * 0.08).clamp(0.0, 1.0))
            }
            _ => Moment::Stand,
        },
        End::Drawn(_) if piece.kind == Kind::King => Moment::Wave(t),
        End::Drawn(_) => Moment::Stand,
    }
}

/// Where the picked-up piece may go: a dot, or four corners round a piece that
/// would be taken.
fn targets(painter: &Painter, scene: &Scene, from: Square) {
    let s = scene.geo.square;
    for m in moves_from(scene.game, from) {
        // One mark for the four promotions.
        if m.promo.is_some_and(|k| k != Kind::Queen) {
            continue;
        }
        let r = scene.geo.rect_of(m.to);
        if taken_by(scene.game.position(), m).is_none() {
            painter.add(Shape::circle_filled(r.center(), s * 0.15, Color32::WHITE));
            painter.add(Shape::circle_stroke(
                r.center(),
                s * 0.15,
                Stroke::new(2.5, DARK),
            ));
            continue;
        }
        let k = s * 0.24;
        for (corner, x, y) in [
            (r.left_top(), 1.0, 1.0),
            (r.right_top(), -1.0, 1.0),
            (r.left_bottom(), 1.0, -1.0),
            (r.right_bottom(), -1.0, -1.0),
        ] {
            let points = vec![corner, corner + vec2(x * k, 0.0), corner + vec2(0.0, y * k)];
            painter.add(Shape::convex_polygon(
                points,
                Color32::WHITE,
                Stroke::new(1.5, DARK),
            ));
        }
    }
}

/// a to h along the bottom, 1 to 8 up the left, inside the squares.
fn letters(painter: &Painter, geo: &Geometry, [light, dark]: [Color32; 2]) {
    let size = (geo.square * 0.18).clamp(9.0, 13.0);
    for i in 0..8u8 {
        let file = if geo.flip { 7 - i } else { i };
        let rank = if geo.flip { i } else { 7 - i };
        let bottom = Square::new(file, if geo.flip { 7 } else { 0 });
        let left = Square::new(if geo.flip { 7 } else { 0 }, rank);
        if let Some(sq) = bottom {
            let ink = if sq.is_light() { dark } else { light };
            let at = geo.rect_of(sq).right_bottom() - vec2(3.0, 1.0);
            painter.text(
                at,
                Align2::RIGHT_BOTTOM,
                char::from(b'a' + file),
                mono(size),
                ink,
            );
        }
        if let Some(sq) = left {
            let ink = if sq.is_light() { dark } else { light };
            painter.text(
                geo.rect_of(sq).left_top() + vec2(3.0, 1.0),
                Align2::LEFT_TOP,
                rank + 1,
                mono(size),
                ink,
            );
        }
    }
}

/// The promotion picker, over the board.
pub fn paint_picker(
    painter: &Painter,
    set: &Set,
    side: Side,
    cells: [Rect; 4],
    board: Rect,
    hovered: Option<usize>,
) {
    painter.rect_filled(board, 0.0, Color32::from_black_alpha(110));
    for (i, (cell, kind)) in cells.into_iter().zip(Kind::PROMOTIONS).enumerate() {
        painter.rect_filled(cell, 0.0, kit::look().ground);
        let width = if hovered == Some(i) { 4.0 } else { 2.0 };
        painter.rect_stroke(
            cell,
            0.0,
            Stroke::new(width, kit::accent()),
            StrokeKind::Inside,
        );
        paint_piece(
            painter,
            set,
            Piece { side, kind },
            pos2(cell.center().x, cell.bottom()),
            Moment::Stand,
        );
    }
}

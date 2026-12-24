//! How a chess piece looks. `paint_piece` is the only way one reaches the
//! screen (board, drag, snowbank, promotion picker, how-they-move card), so
//! what is inside can change and nothing else.
//!
//! A piece is, back to front: its creature (the buddies' 3D models), a low base, and on the base the
//! chess figurine that says which piece it is. The side shows in the base and
//! in the creature's outline: White is ivory with navy lines, Black is berry
//! red with a coral outline, so that neither sinks into the board. The plain
//! figurines (Classic) stay black and white. These colours are the pieces' own and are the same in every
//! theme, so they live here alone and are never `themed`. Kind and side never
//! depend on the creature: the figurine and the plinth carry them.

use banada_core::{
    buddy::{Buddy, Glow, Species, Stage},
    chess::{Kind, Piece, Side},
};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::{
    buddy::Dressed,
    buddy3d::{self, Mixed},
    signature::{self, Act, Frame, Placed},
    sprite::{self, hex, Play, Pose},
};

/// Who stands for a side's king.
#[derive(Clone, Copy)]
pub enum King<'a> {
    Buddy(&'a Dressed),
    Walrus,
}

/// What both sides' pieces are drawn from.
#[derive(Clone, Copy)]
pub struct Set<'a> {
    /// White's king, then Black's.
    pub kings: [King<'a>; 2],
    /// Plain figurines only, no creatures.
    pub classic: bool,
    /// A square's side, in points: the size the pieces' pictures are made at.
    pub square: f32,
    /// Drawn this much larger than made. A piece on its way between rows of a
    /// board seen in perspective grows without a new picture every frame.
    pub grow: f32,
}

impl<'a> Set<'a> {
    fn king(&self, side: Side) -> King<'a> {
        self.kings[match side {
            Side::White => 0,
            Side::Black => 1,
        }]
    }
}

/// What a piece is doing. The number is how far along, 0 to 1.
#[derive(Clone, Copy, Debug)]
pub enum Moment {
    Stand,
    /// Picked up.
    Held,
    /// Taking: the pose of its act. Where it is comes from `placed_foot`.
    Act(Act, f32),
    /// Being taken by that act.
    Taken(Act, f32),
    Shiver(f32),
    Happy(f32),
    /// Lies down and sleeps: the tipped king.
    Sleep(f32),
    Wave(f32),
    /// A promoted pawn standing up as its new piece.
    GrowUp(f32),
}

/// The creature that is a piece: the army's five, a king its own. `None` for
/// Mr. Walrus, who is no `Species`.
pub fn species_of(set: &Set, piece: Piece) -> Option<Species> {
    Some(match piece.kind {
        Kind::Pawn => Species::Sloth,
        Kind::Knight => Species::Fenrir,
        Kind::Bishop => Species::Phoenix,
        Kind::Rook => Species::Mammoth,
        Kind::Queen => Species::Kraken,
        Kind::King => match set.king(piece.side) {
            King::Buddy(d) => d.buddy.species,
            King::Walrus => return None,
        },
    })
}

/// How a piece captures.
pub fn act_of(set: &Set, piece: Piece) -> Act {
    species_of(set, piece).map_or(Act::Hop, Act::of)
}

/// How far through its capture `taker` lands (`paint_capture`'s `t`).
pub fn capture_hit(set: &Set, taker: Piece) -> f32 {
    act_of(set, taker).hit()
}

/// The two squares of the board of ice, light then dark, each from its far
/// left corner to its near right one. Ice is ice: the same in every theme.
pub const ICE: [[Color32; 3]; 2] = [
    [Color32::from_rgb(0x86, 0xa9, 0xe4), Color32::from_rgb(0x73, 0x9a, 0xd9), Color32::from_rgb(0x63, 0x89, 0xcb)],
    [Color32::from_rgb(0x23, 0x40, 0x7f), Color32::from_rgb(0x1d, 0x36, 0x70), Color32::from_rgb(0x18, 0x2e, 0x63)],
];

/// A side's colours.
struct Coat {
    /// The creature's and the plinth's fill.
    fill: Color32,
    /// The lines on the fill.
    line: Color32,
    /// The ring round the base.
    rim: Color32,
    /// The ring round the creature.
    edge: Color32,
}

const WHITE: Coat = Coat {
    fill: Color32::from_rgb(0xff, 0xfa, 0xf0),
    line: Color32::from_rgb(0x12, 0x17, 0x30),
    rim: Color32::from_rgb(0x12, 0x17, 0x30),
    edge: Color32::from_rgb(0x12, 0x17, 0x30),
};

const BLACK: Coat = Coat {
    fill: Color32::from_rgb(0x9e, 0x0f, 0x37),
    line: Color32::from_rgb(0xff, 0xff, 0xff),
    rim: Color32::from_rgb(0xff, 0xf0, 0xf3),
    edge: Color32::from_rgb(0xff, 0x45, 0x66),
};

/// Black's plain figurine.
const PLAIN_BLACK: Coat = Coat {
    fill: Color32::from_rgb(0x17, 0x1c, 0x36),
    line: Color32::from_rgb(0xdc, 0xe6, 0xff),
    rim: Color32::from_rgb(0xdc, 0xe6, 0xff),
    edge: Color32::from_rgb(0xdc, 0xe6, 0xff),
};

fn coat(side: Side) -> &'static Coat {
    match side {
        Side::White => &WHITE,
        Side::Black => &BLACK,
    }
}

// A piece is drawn on a square 100 units wide; its foot is the middle of the
// bottom edge.

/// The base's top. It is low, so that the creature gets the square.
const PLINTH_TOP: f32 = 76.0;
const PLINTH_BOTTOM: f32 = 98.0;
/// The figurine's height. It stands a little out of its base.
const MARK: f32 = 26.0;
/// How high up the square a piece reaches: its top, in units from the top.
fn top_of(kind: Kind) -> f32 {
    match kind {
        Kind::Pawn => 16.0,
        Kind::Knight | Kind::Bishop => 3.0,
        Kind::Rook => 1.0,
        Kind::Queen => 0.0,
        Kind::King => 0.0,
    }
}

/// The plinth's half width.
fn plinth_half(kind: Kind) -> f32 {
    match kind {
        Kind::Pawn => 27.0,
        Kind::King => 36.0,
        _ => 31.0,
    }
}

/// The chess figurines, our own drawings: solid shapes in a box 100 units
/// square, standing on y = 94, their top at y = 6.
fn mark_shape(kind: Kind) -> &'static str {
    match kind {
        Kind::Pawn => r##"<circle cx="50" cy="25" r="18"/><path d="M33 40 H67 V50 H60 Q62 68 76 80 H24 Q38 68 40 50 H33 Z"/><path d="M20 80 H80 V94 H20 Z"/>"##,
        Kind::Rook => r##"<path d="M20 8 H34 V20 H43 V8 H57 V20 H66 V8 H80 V36 H70 L74 80 H26 L30 36 H20 Z"/><path d="M16 80 H84 V94 H16 Z"/>"##,
        Kind::Knight => r##"<path d="M30 80 Q30 66 40 56 Q46 50 47 44 L32 53 Q24 58 17 53 L13 45 Q22 34 32 24 L38 16 L40 4 L51 14 Q72 17 79 36 Q86 56 77 80 Z"/><path d="M22 80 H84 V94 H22 Z"/>"##,
        Kind::Bishop => r##"<circle cx="50" cy="12" r="8"/><path d="M50 20 Q78 38 72 58 Q68 68 60 70 H40 Q32 68 28 58 Q22 38 50 20 Z"/><path d="M34 70 H66 L70 80 H30 Z"/><path d="M14 80 H86 V94 H14 Z"/>"##,
        Kind::Queen => r##"<path d="M24 80 L9 26 L30 50 L31 15 L44 47 L50 9 L56 47 L69 15 L70 50 L91 26 L76 80 Z"/><circle cx="9" cy="24" r="7"/><circle cx="31" cy="13" r="7"/><circle cx="50" cy="8" r="7"/><circle cx="69" cy="13" r="7"/><circle cx="91" cy="24" r="7"/><path d="M20 80 H80 V94 H20 Z"/>"##,
        Kind::King => r##"<path d="M43 2 H57 V12 H68 V25 H57 V36 H43 V25 H32 V12 H43 Z"/><path d="M26 80 Q4 56 14 41 Q27 27 50 44 Q73 27 86 41 Q96 56 74 80 Z"/><path d="M20 80 H80 V94 H20 Z"/>"##,
    }
}

/// The figurine `tall` units high, its middle at (`x`, `y`). The bishop gets
/// its slit in `cut`.
fn mark(kind: Kind, x: f32, y: f32, tall: f32, fill: Color32, edge: Option<(Color32, f32)>, cut: Color32) -> String {
    let k = tall / 90.0;
    let edge = edge.map_or_else(String::new, |(c, w)| format!(r#"stroke="{}" stroke-width="{:.2}" stroke-linejoin="round" paint-order="stroke""#, hex(c), 2.0 * w / k));
    let slit = if kind == Kind::Bishop {
        format!(r##"<path d="M58 34 L44 52" fill="none" stroke="{}" stroke-width="7" stroke-linecap="round"/>"##, hex(cut))
    } else {
        String::new()
    };
    format!(
        r##"<g transform="translate({x} {y}) scale({k:.4}) translate(-50 -50)"><g fill="{}" {edge}>{}</g>{slit}</g>"##,
        hex(fill),
        mark_shape(kind)
    )
}

/// The plinth with its figurine: always drawn last, so nothing hides it.
fn plinth(piece: Piece) -> String {
    let c = coat(piece.side);
    let w = plinth_half(piece.kind);
    let (l, r, t, b) = (50.0 - w, 50.0 + w, PLINTH_TOP, PLINTH_BOTTOM);
    let shape = format!("M{l} {} Q{l} {t} {} {t} H{} Q{r} {t} {r} {} V{} Q{r} {b} {} {b} H{} Q{l} {b} {l} {} Z", t + 9.0, l + 9.0, r - 9.0, t + 9.0, b - 6.0, r - 6.0, l + 6.0, b - 6.0);
    // A king's plinth has a second line, in gold.
    let crest = if piece.kind == Kind::King {
        format!(r##"<path d="M{} {t} H{}" fill="none" stroke="#ffb36b" stroke-width="3.2" stroke-linecap="round"/>"##, l + 9.0, r - 9.0)
    } else {
        String::new()
    };
    let y = (PLINTH_TOP + PLINTH_BOTTOM) / 2.0 - 1.5;
    format!(
        r##"<path d="{shape}" fill="{}" stroke="{}" stroke-width="2.6" stroke-linejoin="round"/>{crest}{}"##,
        hex(c.fill),
        hex(c.rim),
        mark(piece.kind, 50.0, y, MARK, c.line, Some((c.fill, 2.5)), c.fill)
    )
}

/// Where a king's foot goes on the square: down behind the plinth.
const SUNK: f32 = 86.0;
/// The army's stand a little higher: they are small, and more of them shows.
const STOOD: f32 = 82.0;

/// Whose model a piece is: `None` for Mr. Walrus.
fn creature(set: &Set, piece: Piece) -> Option<Dressed> {
    match (piece.kind, set.king(piece.side)) {
        // No crown, no stars: chess already has its own signs for a king.
        (Kind::King, King::Buddy(d)) => Some(Dressed { night: false, crown: false, ..*d }),
        (Kind::King, King::Walrus) => None,
        _ => {
            let plain = Dressed::plain(Buddy { species: species_of(set, piece)?, glow: Glow::Cyan, accent: Glow::Amber, ..Buddy::of("chess") });
            // Pawns are the little ones.
            Some(if piece.kind == Kind::Pawn { Dressed { stage: Stage::Hatchling, ..plain } } else { plain })
        }
    }
}

/// How the creature stands on a `size` pixel picture of a square with `pad`
/// units around it, its own colours drawn towards its side's coat.
fn fit(piece: Piece, size: [u32; 2], pad: f32) -> buddy3d::Fit {
    let c = coat(piece.side);
    let unit = size[1] as f32 / (100.0 + 2.0 * pad);
    let ground = if piece.kind == Kind::King { SUNK } else { STOOD };
    // A king keeps more of himself: he is somebody.
    let mix = match (piece.side, piece.kind) {
        (Side::White, Kind::King) => 0.1,
        (Side::White, _) => 0.18,
        (Side::Black, Kind::King) => 0.2,
        (Side::Black, _) => 0.32,
    };
    buddy3d::Fit {
        size,
        foot: [size[0] as f32 / 2.0, (ground + pad) * unit],
        tall: (ground - top_of(piece.kind)) * unit,
        wide: 98.0 * unit,
        rim: [c.edge.r(), c.edge.g(), c.edge.b()],
        tint: ([c.fill.r(), c.fill.g(), c.fill.b()], mix),
    }
}

/// A buddy's line colour on a side's coat.
fn hue(glow: Glow, side: Side) -> Color32 {
    let [bright, inked] = match glow {
        Glow::Cyan => [(0x7f, 0xf0, 0xff), (0x00, 0x62, 0x7a)],
        Glow::Mint => [(0x5e, 0xf2, 0xc2), (0x0a, 0x6b, 0x4a)],
        Glow::Amber => [(0xff, 0xb3, 0x6b), (0x8c, 0x4c, 0x00)],
        Glow::Violet => [(0xb4, 0x9c, 0xff), (0x55, 0x38, 0xb8)],
    };
    let (r, g, b) = match side {
        Side::White => inked,
        Side::Black => bright,
    };
    Color32::from_rgb(r, g, b)
}

/// A king's pennant, in the player's accent colour (the Walrus's violet).
fn pennant(set: &Set, side: Side) -> String {
    let glow = match set.king(side) {
        King::Buddy(d) => d.buddy.accent,
        King::Walrus => Glow::Violet,
    };
    let flag = hex(hue(glow, Side::Black));
    let rim = hex(WHITE.rim);
    format!(
        r##"<path d="M84 {PLINTH_TOP} V7" fill="none" stroke="{rim}" stroke-width="6" stroke-linecap="round"/><path d="M84 {PLINTH_TOP} V7" fill="none" stroke="#dce6ff" stroke-width="2.4" stroke-linecap="round"/><path d="M84 7 L99 14 L84 23 Z" fill="{flag}" stroke="{rim}" stroke-width="2" stroke-linejoin="round"/>"##
    )
}

/// What is drawn over the creature, or the whole piece in the plain set, on a
/// 100 unit square.
fn drawing(set: &Set, piece: Piece) -> String {
    if set.classic {
        let c = if piece.side == Side::White { &WHITE } else { &PLAIN_BLACK };
        let tall = match piece.kind {
            Kind::Pawn => 58.0,
            Kind::Knight | Kind::Bishop | Kind::Rook => 70.0,
            Kind::Queen => 76.0,
            Kind::King => 82.0,
        };
        return mark(piece.kind, 50.0, 92.0 - tall / 2.0, tall, c.fill, Some((c.rim, 3.0)), c.line);
    }
    let pennant = if piece.kind == Kind::King { pennant(set, piece.side) } else { String::new() };
    format!("{pennant}{}", plinth(piece))
}

/// What `drawing` gives as pixels, with `pad` units around the square.
fn over(set: &Set, piece: Piece, size: [u32; 2], pad: f32) -> Option<Vec<u8>> {
    sprite::render([-pad, -pad, 100.0 + 2.0 * pad, 100.0 + 2.0 * pad], &drawing(set, piece), size)
}

/// The whole piece as pixels, with `pad` units around its square.
fn picture(set: &Set, piece: Piece, size: [u32; 2], pad: f32, play: Option<Mixed>) -> Option<Vec<u8>> {
    let over = over(set, piece, size, pad)?;
    if set.classic {
        return Some(over);
    }
    let mut out = buddy3d::fitted(creature(set, piece).as_ref(), &fit(piece, size, pad), play)?;
    for (to, from) in out.as_chunks_mut::<4>().0.iter_mut().zip(over.as_chunks::<4>().0) {
        for (t, f) in to.iter_mut().zip(from) {
            *t = f.saturating_add((u16::from(*t) * u16::from(255 - from[3]) / 255) as u8);
        }
    }
    Some(out)
}

/// Everything the picture depends on.
fn key(set: &Set, piece: Piece) -> String {
    let king = match (piece.kind, set.king(piece.side)) {
        (Kind::King, King::Buddy(d)) if !set.classic => buddy3d::who(d),
        (Kind::King, King::Walrus) => "walrus".to_owned(),
        _ => String::new(),
    };
    format!("chess/{:?}/{:?}/{}/{king}", piece.side, piece.kind, set.classic)
}

/// Seconds of a capturing piece's own move that are shown, however fast the
/// capture goes.
const SHOWN: f64 = 1.5;

/// Where in its Special the best part starts.
fn best_from(set: &Set, piece: Piece) -> f64 {
    match (piece.kind, set.king(piece.side)) {
        (Kind::Pawn, _) => 1.4,
        (Kind::Knight | Kind::Bishop, _) => 0.6,
        (Kind::Rook, _) => 1.1,
        (Kind::Queen, _) => 1.4,
        // A king is anybody: the middle of his.
        (Kind::King, King::Buddy(d)) => ((buddy3d::length(d, Play::Special) - SHOWN) / 2.0).max(0.0),
        (Kind::King, King::Walrus) => 0.0,
    }
}

/// The move a piece's model makes, softly from standing and back to it.
/// `None`, standing still, is most of them.
fn play_of(set: &Set, piece: Piece, moment: Moment) -> Option<Mixed> {
    // Sixteen moving models are too much for the processor.
    let king = piece.kind == Kind::King || crate::gpu::in_use();
    let t = |t: f32| t.clamp(0.0, 1.0);
    // In over the first tenth of it, and out again over the last.
    let soft = |at: f32| (1.0 - at.min(1.0 - at) * 10.0).max(0.0);
    let play = |play, from: f64, at: f32, seconds: f64| Some((play, from + f64::from(at) * seconds, soft(at)));
    match moment {
        // The phoenix's Special burns it down to its ash, so it flaps instead.
        Moment::Act(_, at) if at < 1.0 && piece.kind == Kind::Bishop => play(Play::Happy, 0.0, t(at), SHOWN),
        Moment::Act(_, at) if at < 1.0 => play(Play::Special, best_from(set, piece), t(at), SHOWN),
        Moment::Taken(_, at) if at < 0.6 => play(Play::Shiver, 0.0, t(at), SHOWN),
        Moment::Shiver(at) if king => play(Play::Shiver, 0.0, t(at), 1.0),
        Moment::Happy(at) if king => play(Play::Happy, 0.0, t(at), 2.0),
        // It stays asleep.
        Moment::Sleep(at) => Some((Play::Sleep, f64::from(t(at)) * 2.0, (1.0 - t(at) * 4.0).max(0.0))),
        _ => None,
    }
}

/// Room round the square for a model that moves, in units of 100.
const MOVING_PAD: f32 = 45.0;

/// Draw a piece whose square's bottom edge has its middle at `foot`.
pub fn paint_piece(painter: &Painter, set: &Set, piece: Piece, foot: Pos2, moment: Moment) {
    let s = set.square;
    let mut pose = Pose::default();
    let mut at = foot;
    let bump = |t: f32| (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin();
    let mut zzz = None;
    match moment {
        Moment::Stand => {}
        Moment::Held => {
            pose.scale = Vec2::splat(1.1);
            at.y -= 0.08 * s;
        }
        Moment::Act(act, t) => pose = signature::frame(act, t).taker.pose,
        Moment::Taken(act, t) => pose = signature::frame(act, t).taken.pose,
        Moment::Shiver(t) => {
            let shake = (t * 38.0).sin() * (1.0 - t.clamp(0.0, 1.0));
            at.x += 0.06 * s * shake;
            pose.angle = 0.06 * shake;
        }
        Moment::Happy(t) => {
            at.y -= 0.22 * s * bump((t * 2.0).fract());
        }
        Moment::Sleep(t) => {
            let down = (t * 2.0).clamp(0.0, 1.0);
            pose.angle = -1.45 * down * down;
            // It turns round its foot: lifted and moved over to stay on its
            // square.
            at.x += 0.42 * s * down;
            at.y -= 0.28 * s * down;
            pose.scale = Vec2::splat(1.0 - 0.15 * down);
            zzz = (t > 0.5).then_some((t - 0.5) * 2.0);
        }
        Moment::Wave(t) => pose.angle = 0.22 * (t * std::f32::consts::TAU * 2.0).sin() * bump(t),
        Moment::GrowUp(t) => {
            let t = t.clamp(0.0, 1.0);
            let grown = 0.35 + 0.65 * t + 0.18 * bump(t);
            pose.scale = Vec2::splat(grown);
        }
    }
    pose.scale *= set.grow;
    let rect = Rect::from_min_size(pos2(at.x - s / 2.0, at.y - s), Vec2::splat(s));
    let play = if set.classic { None } else { play_of(set, piece, moment) };
    // The graphics card draws the creature, and what is over it lies on top.
    let pad = s * MOVING_PAD / 100.0;
    let who = if set.classic { None } else { creature(set, piece) };
    if !set.classic && buddy3d::paint_fitted(painter, &key(set, piece), who.as_ref(), pad, rect, pose, play, |size| fit(piece, size, MOVING_PAD)) {
        sprite::paint_pixels(painter, &format!("{}/over", key(set, piece)), pad, rect, pose, |size| over(set, piece, size, MOVING_PAD));
    } else {
        match play {
            None => sprite::paint_pixels(painter, &key(set, piece), 2.0, rect, pose, |size| picture(set, piece, size, 200.0 / s, None)),
            Some((what, seconds, left)) => {
                // Twelve pictures a second, each drawn once.
                let step = (seconds * 12.0) as u64;
                let play = Some((what, step as f64 / 12.0, left));
                sprite::paint_moving(painter, &key(set, piece), &format!("{what:?}{step}"), pad, rect, pose, |size| picture(set, piece, size, MOVING_PAD, play));
            }
        }
    }
    if let Some(t) = zzz {
        paint_zzz(painter, foot - vec2(-0.1 * s, 0.6 * s), s, t);
    }
}

/// Where a piece's foot is when `placed` says so, on the way from the square
/// whose foot is `from` to the one at `to`.
pub fn placed_foot(from: Pos2, to: Pos2, placed: &Placed, square: f32) -> Pos2 {
    let way = to - from;
    let on = if way.length() > 0.0 { way.normalized() } else { vec2(0.0, -1.0) };
    from + way * placed.along + on * (placed.push * square) + vec2(placed.side, -placed.lift) * square
}

/// One moment of `taker` capturing `taken`: both pieces and the act's
/// effects. `from` and `to` are the two squares' feet (for en passant, `to`
/// is the square of the pawn that is taken; the caller slides on from there).
/// `set` is sized for `to`; the taker begins `from_grow` times that.
/// The board draws every other piece itself.
#[allow(clippy::too_many_arguments)]
pub fn paint_capture(painter: &Painter, set: &Set, taker: Piece, taken: Piece, from: Pos2, to: Pos2, from_grow: f32, t: f32) {
    let s = set.square;
    let act = act_of(set, taker);
    let f: Frame = signature::frame(act, t);
    let middle = to - vec2(0.0, 0.4 * s);
    let taken_at = placed_foot(from, to, &f.taken, s);
    // What is dragged under goes down a fishing hole and is gone below its
    // middle.
    let hole = to - vec2(0.0, 0.14 * s);
    let open = if act == Act::Drag { (t / 0.3).min((1.0 - t) / 0.12).clamp(0.0, 1.0) } else { 0.0 };
    if open > 0.0 {
        let size = vec2(0.47, 0.17) * s * open;
        painter.add(Shape::ellipse_filled(hole, size, Color32::from_rgb(0x06, 0x14, 0x2e)));
        painter.add(Shape::ellipse_stroke(hole, size, Stroke::new(s * 0.045, WHITE.fill)));
    }
    let under = if act == Act::Drag && t > 0.4 {
        let mut clip = painter.clip_rect();
        clip.max.y = clip.max.y.min(hole.y);
        painter.with_clip_rect(clip)
    } else {
        painter.clone()
    };
    paint_piece(&under, set, taken, taken_at, Moment::Taken(act, t));
    // The near lip of the hole, and rings on the water.
    if open > 0.0 && t > 0.4 {
        let lip: Vec<Pos2> = (0..=16).map(|i| hole + vec2(0.47, 0.17) * s * open * Vec2::angled(std::f32::consts::PI * i as f32 / 16.0)).collect();
        painter.add(Shape::line(lip, Stroke::new(s * 0.07, WHITE.fill)));
        let ring = ((t - 0.4) * 3.0).fract();
        let size = vec2(0.47, 0.17) * s * open * (0.4 + 0.5 * ring);
        painter.add(Shape::ellipse_stroke(hole, size, Stroke::new(s * 0.02, WHITE.fill.gamma_multiply(1.0 - ring))));
    }
    let taker_at = placed_foot(from, to, &f.taker, s);
    if let Some(t) = f.streak {
        paint_streak(painter, taker_at - vec2(0.0, 0.35 * s), (to - from).normalized(), s, t);
    }
    let grown = Set { grow: from_grow + (1.0 - from_grow) * f.taker.along.clamp(0.0, 1.0), ..*set };
    paint_piece(painter, &grown, taker, taker_at, Moment::Act(act, t));
    if let Some(t) = f.puff {
        paint_puff(painter, middle + vec2(0.0, 0.25 * s), s, t);
    }
    if let Some(t) = f.zzz {
        paint_zzz(painter, taker_at - vec2(-0.2 * s, 0.75 * s), s, t);
    }
}

/// A puff of snow round `at`, spreading and thinning.
fn paint_puff(painter: &Painter, at: Pos2, s: f32, t: f32) {
    let alpha = (1.0 - t).clamp(0.0, 1.0);
    for i in 0..9 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU + 0.3;
        let reach = s * (0.2 + 0.45 * t.sqrt()) * if i % 2 == 0 { 1.0 } else { 0.75 };
        let p = at + vec2(a.cos() * reach, a.sin() * reach * 0.6);
        let r = s * (0.09 - 0.04 * t) * if i % 3 == 0 { 1.3 } else { 1.0 };
        painter.add(Shape::circle_filled(p, r, WHITE.fill.gamma_multiply(alpha)));
        painter.add(Shape::circle_stroke(p, r, Stroke::new(1.0, WHITE.rim.gamma_multiply(alpha * 0.6))));
    }
}

/// Speed lines behind something going towards `way`.
fn paint_streak(painter: &Painter, at: Pos2, way: Vec2, s: f32, t: f32) {
    let alpha = (std::f32::consts::PI * t).sin();
    let across = vec2(-way.y, way.x);
    for (i, long) in [(-1.0, 0.35), (0.0, 0.55), (1.0, 0.35)] {
        let start = at - way * (0.35 * s) + across * (i * 0.2 * s);
        let line = [start, start - way * (long * s)];
        painter.line_segment(line, Stroke::new(s * 0.06, WHITE.rim.gamma_multiply(alpha)));
        painter.line_segment(line, Stroke::new(s * 0.03, WHITE.fill.gamma_multiply(alpha)));
    }
}

/// "z z z" rising from `at`.
fn paint_zzz(painter: &Painter, at: Pos2, s: f32, t: f32) {
    for i in 0..3 {
        let shown = (t * 4.0 - i as f32).clamp(0.0, 1.0);
        if shown <= 0.0 {
            continue;
        }
        let size = s * (0.11 + 0.035 * i as f32);
        let p = at + vec2(s * 0.14 * i as f32, -s * (0.16 * i as f32 + 0.08 * t));
        let z = vec![p, p + vec2(size, 0.0), p + vec2(0.0, size), p + vec2(size, size)];
        painter.add(Shape::line(z.clone(), Stroke::new(s * 0.07, WHITE.rim.gamma_multiply(shown))));
        painter.add(Shape::line(z, Stroke::new(s * 0.035, WHITE.fill.gamma_multiply(shown))));
    }
}

#[cfg(test)]
mod tests;

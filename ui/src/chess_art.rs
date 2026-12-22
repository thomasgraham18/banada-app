//! How a chess piece looks. `paint_piece` is the only way one reaches the
//! screen (board, drag, snowbank, promotion picker, how-they-move card), so a
//! 3D renderer can later replace its inside and nothing else.
//!
//! A piece is, back to front: its creature, a plinth, and on the plinth the
//! chess figurine that says which piece it is. The side shows in the coat (a
//! white piece is pale with dark lines, a black one dark with pale lines) and
//! in the plinth. These colours are the pieces' own and are the same in every
//! theme, so they live here alone and are never `themed`. Kind and side never
//! depend on the creature: the figurine and the plinth carry them.

use banada_core::{
    buddy::Species,
    chess::{Kind, Piece, Side},
};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::{
    buddy::{self, Dressed},
    buddy_art,
    igloo_art::{self, Walrus},
    signature::{self, Act, Frame, Placed},
    sprite::{self, hex, Pose},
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
    /// A square's side, in points.
    pub square: f32,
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
        Kind::Pawn => Species::Seal,
        Kind::Knight => Species::Reindeer,
        Kind::Bishop => Species::Penguin,
        Kind::Rook => Species::Bear,
        Kind::Queen => Species::Owl,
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

/// The two square colours, light then dark: the theme's ground and line,
/// mixed so that both coats stand clear on both.
pub fn squares() -> [Color32; 2] {
    squares_in(crate::look())
}

fn squares_in(look: &crate::Look) -> [Color32; 2] {
    if look.light {
        [look.ground.lerp_to_gamma(look.line, 0.22), look.ground.lerp_to_gamma(look.line, 0.72)]
    } else {
        [look.line.lerp_to_gamma(look.text, 0.12), look.ground.lerp_to_gamma(look.line, 0.62)]
    }
}

/// A side's colours.
struct Coat {
    /// The creature's and the plinth's fill.
    fill: Color32,
    /// The lines on the fill.
    line: Color32,
    /// The ring round the whole silhouette.
    rim: Color32,
    /// Beak, nose, antlers.
    accent: Color32,
}

const WHITE: Coat = Coat {
    fill: Color32::from_rgb(0xff, 0xfa, 0xf0),
    line: Color32::from_rgb(0x12, 0x17, 0x30),
    rim: Color32::from_rgb(0x12, 0x17, 0x30),
    accent: Color32::from_rgb(0x9a, 0x50, 0x00),
};

const BLACK: Coat = Coat {
    fill: Color32::from_rgb(0x17, 0x1c, 0x36),
    line: Color32::from_rgb(0xdc, 0xe6, 0xff),
    rim: Color32::from_rgb(0xdc, 0xe6, 0xff),
    accent: Color32::from_rgb(0xff, 0xb3, 0x6b),
};

fn coat(side: Side) -> &'static Coat {
    match side {
        Side::White => &WHITE,
        Side::Black => &BLACK,
    }
}

// A piece is drawn on a square 100 units wide; its foot is the middle of the
// bottom edge.

/// The plinth's top.
const PLINTH_TOP: f32 = 63.0;
const PLINTH_BOTTOM: f32 = 97.5;
/// The figurine's height: 19 points on a 64 point square.
const MARK: f32 = 30.0;
/// The width of the rim around a creature.
const RIM: f32 = 3.0;

/// How high up the square a piece reaches: its top, in units from the top.
fn top_of(kind: Kind) -> f32 {
    match kind {
        Kind::Pawn => 34.0,
        Kind::Knight | Kind::Bishop => 20.0,
        Kind::Rook => 16.0,
        Kind::Queen => 9.0,
        Kind::King => 5.0,
    }
}

/// The plinth's half width.
fn plinth_half(kind: Kind) -> f32 {
    match kind {
        Kind::Pawn => 21.0,
        Kind::King => 28.0,
        _ => 24.0,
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
    let shape = format!("M{l} {} Q{l} {t} {} {t} H{} Q{r} {t} {r} {} V{} Q{r} {b} {} {b} H{} Q{l} {b} {l} {} Z", t + 10.0, l + 10.0, r - 10.0, t + 10.0, b - 6.0, r - 6.0, l + 6.0, b - 6.0);
    // A king's plinth has a second line, in gold.
    let crest = if piece.kind == Kind::King {
        format!(r##"<path d="M{} {t} H{}" fill="none" stroke="#ffb36b" stroke-width="3.2" stroke-linecap="round"/>"##, l + 9.0, r - 9.0)
    } else {
        String::new()
    };
    let y = (PLINTH_TOP + PLINTH_BOTTOM) / 2.0 + 0.2;
    format!(
        r##"<path d="{shape}" fill="{}" stroke="{}" stroke-width="2.6" stroke-linejoin="round"/>{crest}{}"##,
        hex(c.fill),
        hex(c.rim),
        mark(piece.kind, 50.0, y, MARK, c.line, None, c.fill)
    )
}

/// The shapes without their own colours and widths, so the group around them
/// decides. `fill="none"` stays: an open line stays a line.
fn bare(shapes: &str) -> String {
    let mut out = String::with_capacity(shapes.len());
    let mut rest = shapes;
    loop {
        let next = [" fill=\"", " stroke=\"", " stroke-width=\""].iter().filter_map(|a| rest.find(a).map(|at| (at, *a))).min();
        let Some((at, name)) = next else { break };
        let value = &rest[at + name.len()..];
        let end = value.find('"').map_or(value.len(), |e| e + 1);
        out.push_str(&rest[..at]);
        if name == " fill=\"" && value.starts_with("none\"") {
            out.push_str(" fill=\"none\"");
        }
        rest = &value[end..];
    }
    out.push_str(rest);
    out
}

/// A creature in a coat, as a sticker: the rim round everything, the fill on
/// that, the drawing's own lines on top. `shapes` are written with
/// `currentColor` for lines and `ACC` for the second colour; `k` is units of
/// the square per unit of the drawing.
fn sticker(shapes: &str, coat: &Coat, k: f32) -> String {
    // Detail lines, the thick bar under a line-only part (antlers, legs), and
    // the rim, in the drawing's own units.
    let (line, bar, rim) = (2.0 / k, 4.6 / k, RIM / k);
    let fill = hex(coat.fill);
    let plain = bare(shapes);
    let drawn = shapes.replace("currentColor", &hex(coat.line)).replace("ACC", &hex(coat.accent));
    format!(
        r##"<g stroke-linecap="round" stroke-linejoin="round"><g fill="{r}" stroke="{r}" stroke-width="{:.2}">{plain}</g><g fill="{fill}" stroke="{fill}" stroke-width="{bar:.2}">{plain}</g><g fill="{fill}" stroke="{l}" stroke-width="{line:.2}">{drawn}</g></g>"##,
        bar + 2.0 * rim,
        r = hex(coat.rim),
        l = hex(coat.line),
    )
}

/// A species' drawing: its middle (x), top, bottom and width, in its 120 box.
fn bounds(species: Species) -> (f32, f32, f32, f32) {
    use Species::*;
    match species {
        Puffin => (64.0, 24.0, 104.0, 68.0),
        Fox => (68.0, 20.0, 102.0, 68.0),
        Seal => (54.0, 29.0, 98.0, 96.0),
        Owl => (60.0, 28.0, 106.0, 58.0),
        Narwhal => (62.0, 40.0, 106.0, 108.0),
        Penguin => (60.0, 20.0, 107.0, 84.0),
        Bear => (60.0, 23.0, 104.0, 64.0),
        Hare => (62.0, 12.0, 104.0, 66.0),
        Reindeer => (60.0, 15.0, 104.0, 68.0),
        Lynx => (60.0, 11.0, 100.0, 66.0),
        Otter => (72.0, 27.0, 104.0, 70.0),
        Crab => (60.0, 24.0, 110.0, 100.0),
        // Out of the Ice: still drawn as a block of ice.
        _ => (60.0, 20.0, 104.0, 68.0),
    }
}

/// Where the drawing's foot goes on the square: down behind the plinth.
const SUNK: f32 = 84.0;

/// Fits a drawing's (middle, top, bottom, width) under `top`: the transform
/// and the scale.
fn fit((x, from, to, width): (f32, f32, f32, f32), top: f32, widest: f32) -> (String, f32) {
    let k = ((SUNK - top) / (to - from)).min(widest / width);
    (format!("translate(50 {SUNK}) scale({k:.4}) translate({} {})", -x, -to), k)
}

fn creature(set: &Set, piece: Piece) -> String {
    let c = coat(piece.side);
    let top = top_of(piece.kind);
    let (shapes, (place, k)) = match (piece.kind, set.king(piece.side)) {
        (Kind::King, King::Buddy(d)) => (dressed_shapes(d, piece.side), {
            let (x, mut from, to, width) = bounds(d.buddy.species);
            // A hat reaches higher than the bare head.
            from = from.min(buddy::crown_place(&Dressed { crown: false, ..*d }).1 + 4.0);
            fit((x, from, to, width), top, 90.0)
        }),
        (Kind::King, King::Walrus) => {
            let (shapes, _) = igloo_art::walrus_shapes(Walrus::Calm);
            // Its own few colours become the coat's.
            let shapes = shapes.replace("#b49cff", "currentColor").replace("#ffb36b", "ACC").replace("#fff3e0", "currentColor");
            (shapes, fit((120.0, 20.0, 188.0, 224.0), top, 98.0))
        }
        _ => {
            let species = species_of(set, piece).unwrap_or(Species::Seal);
            (army_shapes(species), fit(bounds(species), top, 90.0))
        }
    };
    format!(r#"<g transform="{place}">{}</g>"#, sticker(&shapes, c, k))
}

/// An army creature's shapes: the buddy's drawing. The penguin gets flippers
/// held out and a bigger beak, or it is a plain arch at this size.
fn army_shapes(species: Species) -> String {
    let drawn = buddy_art::species(species);
    if species != Species::Penguin {
        return drawn.to_owned();
    }
    format!(
        r##"<path d="M40 46 Q16 56 18 80 Q28 78 38 68 Z"/><path d="M80 46 Q104 56 102 80 Q92 78 82 68 Z"/>{drawn}<path d="M51 46 H69 L60 60 Z" fill="ACC" stroke="ACC"/>"##
    )
}

/// A buddy as it looks today, in the drawing's own 120 box. A king keeps his own hues: the bright ones on a
/// dark coat, the inked ones on a pale coat.
fn dressed_shapes(d: &Dressed, side: Side) -> String {
    // No crown, no stars: chess already has its own signs for a king.
    let plain = Dressed { night: false, crown: false, ..*d };
    let svg = buddy::svg(&plain, 0.0, 0.0, 120.0);
    let (glow, accent) = (hue(d.buddy.glow, side), hue(d.buddy.accent, side));
    let second = if d.stage == banada_core::buddy::Stage::Hatchling { glow } else { accent };
    let theme_glow = hex(buddy::glow_color(d.buddy.glow));
    let theme_accent = hex(buddy::glow_color(d.buddy.accent));
    let coat = coat(side);
    // The drawings' ground becomes the coat, the theme's two glows the king's
    // own hues, and what is left of the hats' amber the coat's accent.
    svg.replace("#070b1f", &hex(coat.fill))
        .replace("currentColor", &theme_glow)
        .replace(&theme_glow, &hex(glow))
        .replace(&theme_accent, &hex(second))
        .replace("#ffb36b", &hex(coat.accent))
}

/// A buddy's line colour on a side's coat.
fn hue(glow: banada_core::buddy::Glow, side: Side) -> Color32 {
    use banada_core::buddy::Glow;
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
        King::Walrus => banada_core::buddy::Glow::Violet,
    };
    let flag = hex(hue(glow, Side::Black));
    let rim = hex(WHITE.rim);
    format!(
        r##"<path d="M84 {PLINTH_TOP} V7" fill="none" stroke="{rim}" stroke-width="6" stroke-linecap="round"/><path d="M84 {PLINTH_TOP} V7" fill="none" stroke="#dce6ff" stroke-width="2.4" stroke-linecap="round"/><path d="M84 7 L99 14 L84 23 Z" fill="{flag}" stroke="{rim}" stroke-width="2" stroke-linejoin="round"/>"##
    )
}

/// The whole piece, on a 100 unit square.
fn drawing(set: &Set, piece: Piece) -> String {
    if set.classic {
        let c = coat(piece.side);
        let tall = match piece.kind {
            Kind::Pawn => 58.0,
            Kind::Knight | Kind::Bishop | Kind::Rook => 70.0,
            Kind::Queen => 76.0,
            Kind::King => 82.0,
        };
        return mark(piece.kind, 50.0, 92.0 - tall / 2.0, tall, c.fill, Some((c.rim, 3.0)), c.line);
    }
    let pennant = if piece.kind == Kind::King { pennant(set, piece.side) } else { String::new() };
    format!("{}{pennant}{}", creature(set, piece), plinth(piece))
}

/// Everything the picture depends on.
fn key(set: &Set, piece: Piece) -> String {
    let king = match (piece.kind, set.king(piece.side)) {
        (Kind::King, King::Buddy(d)) if !set.classic => format!("{}{:?}", buddy::key(d), d.stage),
        (Kind::King, King::Walrus) => "walrus".to_owned(),
        _ => String::new(),
    };
    format!("chess/{:?}/{:?}/{}/{king}", piece.side, piece.kind, set.classic)
}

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
    let rect = Rect::from_min_size(pos2(at.x - s / 2.0, at.y - s), Vec2::splat(s));
    sprite::paint_fixed(painter, &key(set, piece), [0.0, 0.0, 100.0, 100.0], 2.0, rect, pose, |_| drawing(set, piece));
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
/// The board draws every other piece itself.
pub fn paint_capture(painter: &Painter, set: &Set, taker: Piece, taken: Piece, from: Pos2, to: Pos2, t: f32) {
    let s = set.square;
    let act = act_of(set, taker);
    let f: Frame = signature::frame(act, t);
    let middle = to - vec2(0.0, 0.4 * s);
    let taken_at = placed_foot(from, to, &f.taken, s);
    paint_piece(painter, set, taken, taken_at, Moment::Taken(act, t));
    let taker_at = placed_foot(from, to, &f.taker, s);
    if let Some(t) = f.streak {
        paint_streak(painter, taker_at - vec2(0.0, 0.35 * s), (to - from).normalized(), s, t);
    }
    paint_piece(painter, set, taker, taker_at, Moment::Act(act, t));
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

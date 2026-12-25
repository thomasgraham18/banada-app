//! The village decorations. A thing is a 3D sticker (`sticker`); what is made
//! of light (the moon, flakes, paws, bunting, fireworks, sparks, notes, smoke)
//! is the approved board's SVG, drawn in the running theme's `Inks`: nothing
//! coral and no stars, and on a light ground no glow. Both are placed in the
//! board's box: 96 x 96 with the foot at y = 84, and for what sits on a little
//! igloo that igloo's own 84 x 44.
//!
//! What moves (smoke, the vane's fish, the bell, the bandstand's notes, flakes)
//! is a piece of its own, placed by `Pose` and by where it is painted.

use banada_core::village::{Decor, Goal, Once, Project};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect};

use crate::{
    buddy::{little_igloo_foot, neon},
    sprite::{self, hex, Pose},
    sticker::{self, Sticker},
    tokens::{look, Look},
};

/// The colours the drawings are made of. The one place they come from.
#[derive(Clone, Copy)]
pub struct Inks {
    pub accent: Color32,
    pub violet: Color32,
    pub mint: Color32,
    pub amber: Color32,
    pub white: Color32,
    /// A light ground: light doesn't show on it, so lit things are filled.
    pub light: bool,
}

impl Inks {
    pub fn now() -> Inks {
        Inks::of(look())
    }

    fn of(look: &Look) -> Inks {
        Inks { accent: look.accent, violet: look.violet, mint: look.mint, amber: look.amber, white: look.warm_white, light: look.light }
    }

    fn key(&self) -> String {
        [self.accent, self.violet, self.mint, self.amber, self.white].map(hex).concat()
    }
}

/// One drawing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piece {
    /// The twenty-seven as the market shows them.
    Decor(Decor),
    Project(Project),
    Once(Once),
    /// What the group raised together.
    Goal(Goal),
    // --- As they stand in the village, where part of one is apart ---
    /// The great spruce without its baubles: each friend hangs one.
    Tree,
    /// The gate without the line standing in for the village's name.
    Gate,
    /// The bell's frame, without the bell.
    BellFrame,
    Bell,
    /// The bandstand while nobody plays.
    Stand,
    Notes,
    // --- On a little igloo ---
    Pipe,
    Smoke,
    VanePost,
    Fish,
    Window { lit: bool },
    // --- In the sky and on the path ---
    Flake { violet: bool },
    Paw,
}

/// The dots of the great spruce in the art, then five more: where friends'
/// baubles hang, in the board's own box.
const BAUBLES: [(f32, f32); 12] = [
    (48.0, 28.0),
    (40.0, 44.0),
    (56.0, 46.0),
    (34.0, 66.0),
    (50.0, 62.0),
    (64.0, 68.0),
    (44.0, 54.0),
    (54.0, 32.0),
    (34.0, 52.0),
    (62.0, 52.0),
    (28.0, 73.0),
    (57.0, 73.0),
];

/// Box units to a unit of each project's model (a quarter unit of the board is
/// how the spruce and the gate were modelled, made a little smaller here so
/// that each keeps about the room it had).
const SPRUCE_UNIT: f32 = 3.6;
const GATE_UNIT: f32 = 3.7;
const BELL_UNIT: f32 = 3.5;

/// One sticker of a piece: its foot in the 96 box, and the box units to one of
/// its model's units.
struct Part {
    what: Sticker,
    foot: (f32, f32),
    unit: f32,
}

impl Part {
    /// With its picture's bottom at `bottom` and its middle at `middle`.
    fn standing(what: Sticker, middle: f32, bottom: f32, unit: f32) -> Part {
        let (size, from) = (what.units() * unit, what.from_foot() * unit);
        Part { what, foot: (middle - size.x / 2.0 + from.x, bottom - size.y + from.y), unit }
    }

    /// Joined `right` and `up` model units from another's foot.
    fn joined(&self, what: Sticker, right: f32, up: f32) -> Part {
        Part { what, foot: (self.foot.0 + right * self.unit, self.foot.1 - up * self.unit), unit: self.unit }
    }

    /// Where its picture is in the box.
    fn rect(&self) -> Rect {
        self.what.placed(pos2(self.foot.0, self.foot.1), self.unit)
    }
}

/// The stickers a piece is made of, back to front; none for what is drawn.
/// `flag`: the door flag's pennant, its owner's glow.
fn parts(piece: Piece, flag: Color32) -> Vec<Part> {
    // Its snow lies just over the line it stands on.
    let stands = |what, unit| Part::standing(what, 48.0, 86.0, unit);
    let decor = |d| match d {
        Decor::Flag => {
            let glows = [(look().cyan, Sticker::FlagCyan), (look().mint, Sticker::FlagMint), (look().violet, Sticker::FlagViolet)];
            let what = glows.iter().find(|g| g.0 == flag).map_or(Sticker::FlagAmber, |g| g.1);
            vec![stands(what, 3.9)]
        }
        Decor::Spruce => vec![stands(Sticker::Spruce, 4.0)],
        Decor::SnowLantern => vec![stands(Sticker::SnowLantern, 3.8)],
        Decor::Chimney => vec![stands(Sticker::Stovepipe, 14.0)],
        Decor::Vane => {
            let post = stands(Sticker::VanePost, 11.0);
            let fish = post.joined(Sticker::VaneFish, 0.0, 2.6);
            vec![post, fish]
        }
        Decor::Stones => vec![stands(Sticker::StoneStack, 3.6)],
        Decor::Chair => vec![stands(Sticker::DeckChair, 3.6)],
        Decor::FishRack => vec![stands(Sticker::FishRack, 3.3)],
        Decor::Window => vec![Part::standing(Sticker::IceWindow, 48.0, 82.0, 17.0)],
        Decor::Fort => vec![stands(Sticker::SnowFort, 3.2)],
        Decor::Balloon => vec![Part::standing(Sticker::Balloon, 48.0, 84.0, 3.8)],
        Decor::Terns => [(18.0, 58.0), (34.0, 46.0), (52.0, 38.0), (70.0, 44.0), (84.0, 56.0)]
            .map(|(x, y)| Part::standing(Sticker::Tern, x, y + 4.0, 0.8))
            .into(),
        Decor::Boardwalk => [-6.0, 6.0].map(|x| Part { what: Sticker::Boardwalk, foot: (48.0 + x * 3.6, 68.0), unit: 3.6 }).into(),
        Decor::Moon | Decor::Snowfall | Decor::Paws | Decor::Bunting => vec![],
    };
    let project = |p| match p {
        Project::Arch => vec![stands(Sticker::Gate, GATE_UNIT)],
        Project::GreatSpruce => vec![stands(Sticker::GreatSpruce, SPRUCE_UNIT)],
        Project::Bell => {
            let frame = stands(Sticker::BellFrame, BELL_UNIT);
            let bell = frame.joined(Sticker::Bell, 0.0, 14.6);
            vec![frame, bell]
        }
        Project::Bandstand => vec![stands(Sticker::Bandstand, 3.4)],
        Project::Walrus => vec![stands(Sticker::SnowWalrus, 3.0)],
        Project::Wish => vec![stands(Sticker::WishingHole, 3.3)],
    };
    match piece {
        Piece::Decor(d) => decor(d),
        Piece::Project(p) => project(p),
        Piece::Goal(Goal::Lighthouse) => vec![stands(Sticker::Lighthouse, 3.2)],
        Piece::Goal(Goal::LongTable) => vec![stands(Sticker::LongTable, 3.3)],
        Piece::Goal(Goal::Harbour) => vec![stands(Sticker::Harbour, 3.3)],
        Piece::Once(Once::SkyLantern) => vec![Part::standing(Sticker::SkyLantern, 48.0, 80.0, 3.75)],
        Piece::Once(Once::Cocoa) => vec![stands(Sticker::Cocoa, 3.4)],
        Piece::Tree => project(Project::GreatSpruce),
        Piece::Gate => project(Project::Arch),
        Piece::Stand => project(Project::Bandstand),
        Piece::BellFrame => project(Project::Bell).into_iter().take(1).collect(),
        Piece::Bell => project(Project::Bell).into_iter().skip(1).collect(),
        _ => vec![],
    }
}

/// How much of the box a piece of stickers takes up.
pub fn extent(piece: Piece) -> Rect {
    parts(piece, Color32::TRANSPARENT).iter().fold(Rect::NOTHING, |all, p| all.union(p.rect()))
}

/// Where the middle of the gate's board is in the box, for what is written there.
pub fn gate_board() -> (f32, f32) {
    let gate = &parts(Piece::Gate, Color32::TRANSPARENT)[0];
    (gate.foot.0 + 0.1 * gate.unit, gate.foot.1 - 8.56 * gate.unit)
}

/// Where each friend's bauble hangs on the great spruce, in the box.
pub fn baubles() -> [(f32, f32); 12] {
    let tree = &parts(Piece::Tree, Color32::TRANSPARENT)[0];
    // The model counts from the box's own foot, a quarter unit to each of its.
    BAUBLES.map(|(x, y)| (tree.foot.0 + (x - 48.0) / 4.0 * tree.unit, tree.foot.1 - (84.0 - y) / 4.0 * tree.unit))
}

/// The little igloo's view with the room its pipe and smoke need above it.
const MOUNTED: [f32; 4] = [0.0, -48.0, 84.0, 92.0];

/// The part of its own units a drawing is placed by.
fn view(piece: Piece) -> [f32; 4] {
    match piece {
        Piece::Smoke => MOUNTED,
        Piece::Flake { .. } | Piece::Paw => [0.0, 0.0, 24.0, 24.0],
        _ => [0.0, 0.0, 96.0, 96.0],
    }
}

/// A group of lines in one ink, as `g()` of the board: `FILL` is that ink at
/// 0.18, `SOLID` filled with no line.
fn g(ink: Color32, width: f32, inner: &str) -> String {
    let c = hex(ink);
    let inner = inner.replace("FILL", &format!(r#"fill="{c}" fill-opacity=".18""#)).replace("SOLID", &format!(r#"fill="{c}" stroke="none""#));
    format!(r#"<g stroke="{c}" stroke-width="{width}" fill="none" stroke-linecap="round" stroke-linejoin="round">{inner}</g>"#)
}

fn flake(x: f32, y: f32, r: f32) -> String {
    [0.0_f32, 60.0, 120.0]
        .map(|a| {
            let (s, c) = a.to_radians().sin_cos();
            let (dx, dy) = (r * c, r * s);
            format!(r#"<path d="M{:.1} {:.1} L{:.1} {:.1}"/>"#, x - dx, y - dy, x + dx, y + dy)
        })
        .concat()
}

fn rays(cx: f32, cy: f32, r0: f32, r1: f32, n: u32, off: f32) -> String {
    (0..n)
        .map(|i| {
            let (s, c) = (off + i as f32 * 360.0 / n as f32).to_radians().sin_cos();
            format!(r#"<path d="M{:.1} {:.1} L{:.1} {:.1}"/>"#, cx + r0 * c, cy + r0 * s, cx + r1 * c, cy + r1 * s)
        })
        .collect()
}

fn paw(x: f32, y: f32) -> String {
    format!(
        r#"<ellipse cx="{x}" cy="{y}" rx="4" ry="3.2"/><circle cx="{}" cy="{}" r="1.5"/><circle cx="{x}" cy="{}" r="1.5"/><circle cx="{}" cy="{}" r="1.5"/>"#,
        x - 4.5,
        y - 5.5,
        y - 7.5,
        x + 4.5,
        y - 5.5
    )
}

fn bunting(i: &Inks, (x0, y0): (f32, f32), (cx, cy): (f32, f32), (x1, y1): (f32, f32), n: u32, size: f32) -> String {
    let mut s = g(i.white, 1.2, &format!(r#"<path d="M{x0} {y0} Q{cx} {cy} {x1} {y1}"/>"#));
    let inks = [i.mint, i.amber, i.accent, i.violet];
    for n_i in 0..n {
        let t = (n_i + 1) as f32 / (n + 1) as f32;
        let at = |a: f32, b: f32, c: f32| (1.0 - t).powi(2) * a + 2.0 * (1.0 - t) * t * b + t * t * c;
        let (x, y) = (at(x0, cx, x1), at(y0, cy, y1));
        let flag = format!(r#"<path d="M{:.1} {y:.1} H{:.1} L{x:.1} {:.1} Z" FILL/>"#, x - size * 0.6, x + size * 0.6, y + size * 1.5);
        s += &g(inks[n_i as usize % 4], 1.5, &flag);
    }
    s
}

fn notes(i: &Inks) -> String {
    g(i.mint, 1.6, r#"<path d="M32 68 V56 L40 54 V66"/><circle cx="29.500" cy="68" r="2.5" SOLID/><circle cx="37.5" cy="66" r="2.5" SOLID/>"#)
        + &g(i.mint, 1.6, r#"<path d="M62 66 V55"/><circle cx="59.5" cy="66" r="2.5" SOLID/>"#)
}

/// The groups of what is drawn; nothing for a sticker.
fn body(piece: Piece, i: &Inks) -> String {
    let Inks { accent: a, violet: v, mint: m, amber: y, white: w, light } = *i;
    match piece {
        Piece::Decor(Decor::Moon) => g(w, 2.0, r#"<path d="M58 18 A28 28 0 1 0 78 62 A22 22 0 1 1 58 18 Z" FILL/>"#),
        Piece::Decor(Decor::Snowfall) => {
            g(a, 1.6, &(flake(22.0, 22.0, 7.0) + &flake(70.0, 34.0, 6.0) + &flake(44.0, 62.0, 7.0)))
                + &g(v, 1.6, &(flake(50.0, 18.0, 4.5) + &flake(20.0, 54.0, 5.0) + &flake(76.0, 68.0, 5.0)))
                + &g(w, 2.0, r#"<circle cx="34" cy="40" r="1.3" SOLID/><circle cx="62" cy="52" r="1.3" SOLID/><circle cx="84" cy="16" r="1.3" SOLID/><circle cx="14" cy="78" r="1.3" SOLID/>"#)
        }
        Piece::Decor(Decor::Paws) => {
            g(v, 2.0, r#"<path d="M4 84 H92"/>"#) + &g(a, 1.6, &(paw(16.0, 76.0) + &paw(38.0, 62.0) + &paw(60.0, 76.0) + &paw(82.0, 62.0)))
        }
        Piece::Decor(Decor::Bunting) => g(w, 2.0, r#"<path d="M10 84 V26 M86 84 V26"/>"#) + &bunting(i, (10.0, 28.0), (48.0, 62.0), (86.0, 28.0), 5, 7.0),
        Piece::Once(Once::Firework) => {
                let sparks: String = (0..360)
                    .step_by(45)
                    .map(|deg| {
                        let (s, c) = (deg as f32).to_radians().sin_cos();
                        format!(r#"<circle cx="{:.1}" cy="{:.1}" r="1.4" SOLID/>"#, 48.0 + 30.0 * c, 34.0 + 30.0 * s)
                    })
                    .collect();
                // The heart of it, where the dark themes have their glow.
                let heart = if light { g(y, 1.5, r#"<circle cx="48" cy="34" r="6" FILL/>"#) } else { String::new() };
                heart
                    + &g(y, 2.0, &rays(48.0, 34.0, 8.0, 24.0, 8, 0.0))
                    + &g(m, 1.6, &rays(48.0, 34.0, 12.0, 19.0, 8, 22.5))
                    + &g(v, 2.0, &sparks)
                    + &g(w, 1.5, r#"<path d="M48 86 Q43 70 48 58" stroke-dasharray="2 5"/>"#)
        }
        Piece::Once(Once::Sparkler) => {
            g(w, 2.0, r#"<path d="M28 86 L52 44"/>"#)
                + &g(y, 2.0, &rays(54.0, 38.0, 5.0, 15.0, 8, 10.0))
                + &g(y, 1.4, &rays(54.0, 38.0, 18.0, 22.0, 8, 32.5))
                + &g(m, 2.0, r#"<circle cx="76" cy="22" r="1.4" SOLID/><circle cx="34" cy="24" r="1.4" SOLID/><circle cx="78" cy="52" r="1.4" SOLID/>"#)
        }
        Piece::Notes => notes(i),
        Piece::Smoke => g(v, 1.6, r#"<path d="M62 -18 C57 -23 67 -27 62 -33 C59 -37 65 -40 63 -44"/>"#),
        Piece::Flake { violet } => g(if violet { v } else { a }, 1.6, &flake(12.0, 12.0, 7.0)),
        Piece::Paw => g(a, 1.6, &paw(12.0, 15.0)),
        _ => String::new(),
    }
}

/// A drawn piece, its view over `rect`.
fn paint_view(painter: &Painter, piece: Piece, rect: Rect, pose: Pose) {
    let inks = Inks::now();
    let view = view(piece);
    let key = format!("village {piece:?}{}", inks.key());
    sprite::paint(painter, &key, view, 10.0, rect, pose, |f| neon(f.unit, &body(piece, &inks)));
}

/// A sticker piece in the box whose (48, 84) is on `foot`, `k` points to its unit.
fn paint_parts(painter: &Painter, parts: &[Part], foot: Pos2, k: f32, pose: Pose) {
    for part in parts {
        let at = foot + vec2(part.foot.0 - 48.0, part.foot.1 - 84.0) * k;
        sticker::place(painter, at, part.unit * k, part.what, pose);
    }
}

/// Draw a piece of the 96 box `k` points to the unit, with its foot (48, 84)
/// on `foot`. The bell goes where it hangs in that box, and turns about there.
pub fn paint_at(painter: &Painter, piece: Piece, foot: Pos2, k: f32, flag: Color32, pose: Pose) {
    let parts = parts(piece, flag);
    if parts.is_empty() {
        let [x, y, w, h] = view(piece);
        let rect = Rect::from_min_size(foot + vec2(x - 48.0, y - 84.0) * k, vec2(w, h) * k);
        paint_view(painter, piece, rect, pose);
    } else {
        paint_parts(painter, &parts, foot, k, pose);
    }
}

/// The whole of it as large as fits in `rect`, in its middle.
pub fn paint_fit(painter: &Painter, piece: Piece, rect: Rect, flag: Color32) {
    let side = rect.width().min(rect.height());
    let parts = parts(piece, flag);
    if parts.is_empty() {
        paint_view(painter, piece, Rect::from_center_size(rect.center(), vec2(side, side)), Pose::default());
        return;
    }
    let mut all = extent(piece);
    // The pipe's smoke needs room in the box too.
    if piece == Piece::Decor(Decor::Chimney) {
        all.min.y -= 28.0;
    }
    // As much of the box as the board's lines filled.
    let k = (side * 0.84 / all.width().max(all.height())).min(side / 72.0);
    let foot = rect.center() - (all.center() - pos2(48.0, 84.0)) * k;
    paint_parts(painter, &parts, foot, k, Pose::default());
    match piece {
        Piece::Project(Project::GreatSpruce) => {
            let inks = Inks::now();
            let colors = [inks.amber, inks.accent, inks.violet, inks.white, inks.amber, inks.accent, inks.violet];
            for (color, (x, y)) in colors.into_iter().zip(baubles()) {
                painter.circle_filled(foot + vec2(x - 48.0, y - 84.0) * k, 2.6 * k, color);
            }
        }
        // A line stands for the village's name.
        Piece::Project(Project::Arch) => {
            let (x, y) = gate_board();
            let at = foot + vec2(x - 48.0, y - 84.0) * k;
            painter.hline(at.x - 11.0 * k..=at.x + 11.0 * k, at.y, eframe::egui::Stroke::new(2.4 * k, Inks::now().amber));
        }
        // It smokes here too.
        Piece::Decor(Decor::Chimney) => {
            let pipe = &parts[0];
            let top = foot + vec2(pipe.foot.0 - 48.0, pipe.rect().top() - 84.0) * k;
            paint_smoke(painter, top, k, Pose::default());
        }
        _ => {}
    }
}

/// The smoke rising from a pipe whose top is at `top`, `k` points to a unit of
/// the little igloo's view.
fn paint_smoke(painter: &Painter, top: Pos2, k: f32, pose: Pose) {
    let [x, y, w, h] = MOUNTED;
    // Its lower end, at (62, -18), starts just over the pipe.
    let rect = Rect::from_min_size(top + vec2(x - 62.0, y + 18.0) * k - vec2(0.0, k), vec2(w, h) * k);
    paint_view(painter, Piece::Smoke, rect, pose);
}

/// Draw one of the pieces that sit on a little igloo, over `igloo` (as given to
/// `buddy::paint_little_igloo`).
pub fn paint_mounted(painter: &Painter, piece: Piece, igloo: Rect, pose: Pose) {
    let (foot, unit) = little_igloo_foot(igloo);
    let put = |(what, right, up)| sticker::place(painter, sticker::join(foot, unit, right, up), unit, what, pose);
    if let Some(on) = mounted(piece) {
        return put(on);
    }
    match piece {
        Piece::Smoke => {
            let top = sticker::join(foot, unit, 2.6, 4.9 + Sticker::Stovepipe.from_foot().y);
            paint_smoke(painter, top, igloo.width() / 84.0, pose);
        }
        _ => {}
    }
}

/// The sticker a mounted piece is, and how far right and up of the igloo's
/// foot it stands, in its model units.
fn mounted(piece: Piece) -> Option<(Sticker, f32, f32)> {
    match piece {
        Piece::Pipe => Some((Sticker::Stovepipe, 2.6, 4.9)),
        Piece::VanePost => Some((Sticker::VanePost, 0.0, 6.71)),
        Piece::Fish => Some((Sticker::VaneFish, 0.0, 6.71 + 2.6)),
        Piece::Window { lit } => Some((if lit { Sticker::IceWindow } else { Sticker::IceWindowDark }, 1.7, 1.3)),
        _ => None,
    }
}

/// The highest a mounted piece's picture reaches over `igloo`, on screen.
pub fn mounted_top(piece: Piece, igloo: Rect) -> Option<f32> {
    let (foot, unit) = little_igloo_foot(igloo);
    mounted(piece).map(|(what, right, up)| what.placed(sticker::join(foot, unit, right, up), unit).top())
}

/// A snowflake or a paw print, `size` points square around `at`.
pub fn paint_small(painter: &Painter, piece: Piece, at: Pos2, size: f32, pose: Pose) {
    paint_view(painter, piece, Rect::from_center_size(at, vec2(size, size)), pose);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{Theme, AMBER, CORAL, CORAL_GLOW, CYAN, MINT, VIOLET, WARM_WHITE};

    #[test]
    fn every_village_thing_is_a_sticker_or_draw_in_every_theme_with_no_coral() {
        let pieces: Vec<Piece> = Decor::ALL
            .iter()
            .map(|d| Piece::Decor(*d))
            .chain(Project::ALL.iter().map(|p| Piece::Project(*p)))
            .chain(Goal::ALL.iter().map(|g| Piece::Goal(*g)))
            .chain(Once::ALL.iter().map(|o| Piece::Once(*o)))
            .collect();
        assert_eq!(pieces.len(), 30);
        let parted = [Piece::Tree, Piece::Gate, Piece::BellFrame, Piece::Bell, Piece::Stand, Piece::Notes, Piece::Smoke,
            Piece::Flake { violet: false }, Piece::Paw];
        for theme in Theme::ALL {
            let look = theme.look();
            let inks = Inks::of(look);
            for piece in pieces.iter().chain(&parted) {
                let body = body(*piece, &inks);
                assert_ne!(body.is_empty(), parts(*piece, look.mint).is_empty(), "{piece:?}");
                if body.is_empty() {
                    continue;
                }
                for coral in [CORAL, CORAL_GLOW, look.coral, look.coral_glow] {
                    assert!(!body.contains(&hex(coral)), "{theme:?} {piece:?}");
                }
                if look.light {
                    // Nothing keeps a colour made for the night.
                    for night in [CYAN, MINT, AMBER, VIOLET, WARM_WHITE] {
                        assert!(!body.contains(&hex(night)), "{theme:?} {piece:?} {night:?}");
                    }
                }
                assert!(!body.contains("FILL") && !body.contains("SOLID"), "{piece:?}");
                // With room around it, for what is drawn outside its view.
                let [x, y, w, h] = view(*piece);
                let region = [x - 48.0, y - 48.0, w + 96.0, h + 96.0];
                let size = [region[2] as u32, region[3] as u32];
                let pixels = sprite::render(region, &neon(1.0, &body), size).unwrap_or_else(|| panic!("{theme:?} {piece:?} doesn't parse"));
                let painted = pixels.chunks(4).filter(|p| p[3] > 0).count();
                assert!(painted > 40, "{theme:?} {piece:?}: {painted}");
            }
        }
    }

    #[test]
    fn what_hangs_on_a_project_is_on_it() {
        let gate = extent(Piece::Gate);
        let (x, y) = gate_board();
        assert!(gate.contains(pos2(x, y)));
        let tree = extent(Piece::Tree);
        assert!(baubles().iter().all(|(x, y)| tree.contains(pos2(*x, *y))));
    }
}

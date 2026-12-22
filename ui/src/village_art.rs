//! The village decorations' drawings, the approved board's SVG word for word
//! (`gen.py`, `art()` and `scene()`): a 96 x 96 box with the foot at y = 84,
//! and for what sits on a little igloo that igloo's own 84 x 44. Every colour
//! comes from `Inks`, which are the running theme's; nothing is coral and there
//! are no stars. On a light ground nothing is lit: `neon` draws no glow, and
//! what would shine has the soft fill.
//!
//! What moves (smoke, the vane's fish, the bell, the bandstand's notes, flakes)
//! is a drawing of its own, placed by `Pose` and by where it is painted.

use banada_core::village::{Decor, Goal, Once, Project};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect};

use crate::{
    buddy::neon,
    sprite::{self, hex, Pose},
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
/// baubles hang, in the 96 box.
pub const BAUBLES: [(f32, f32); 12] = [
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

/// The middle of the gate's board, in the 96 box.
pub const GATE_BOARD: (f32, f32) = (48.0, 46.5);

/// The little igloo's view with the room its pipe and smoke need above it.
const MOUNTED: [f32; 4] = [0.0, -48.0, 84.0, 92.0];

/// The part of its own units a drawing is placed by.
fn view(piece: Piece) -> [f32; 4] {
    match piece {
        // Its bottom edge's middle is where the bell hangs, which it swings from.
        Piece::Bell => [24.0, 0.0, 48.0, 36.0],
        Piece::Pipe | Piece::Smoke | Piece::VanePost | Piece::Fish | Piece::Window { .. } => MOUNTED,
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

const TREE: &str = "M48 12 L34 34 H42 L28 54 H40 L22 76 H74 L56 54 H68 L54 34 H62 Z";

fn tree(i: &Inks) -> String {
    g(i.mint, 2.0, &format!(r#"<path d="{TREE}"/>"#)) + &g(i.violet, 2.0, r#"<path d="M48 76 V84"/>"#)
}

fn gate(i: &Inks) -> String {
    g(i.accent, 2.0, r#"<path d="M18 84 V32 M78 84 V32 M12 32 Q48 4 84 32 M18 38 Q48 16 78 38"/>"#)
        + &g(i.white, 1.5, r#"<path d="M38 27 V40 M58 27 V40"/><rect x="30" y="40" width="36" height="13"/>"#)
}

fn bell_frame(i: &Inks) -> String {
    g(i.white, 2.0, r#"<path d="M22 84 V26 M74 84 V26 M16 26 H80 M48 26 V36"/>"#) + &g(i.accent, 2.0, r#"<path d="M12 26 L48 9 L84 26"/>"#)
}

fn bell(i: &Inks) -> String {
    g(i.amber, 2.0, r#"<path d="M36 62 C36 44 40 36 48 36 C56 36 60 44 60 62 Z" FILL/><path d="M32 62 H64"/><circle cx="48" cy="68" r="3" SOLID/>"#)
}

fn bandstand(i: &Inks) -> String {
    g(i.violet, 2.0, r#"<path d="M12 84 H84 M18 76 H78 M18 76 V84 M78 76 V84"/>"#)
        + &g(i.white, 2.0, r#"<path d="M22 76 V44 M48 76 V44 M74 76 V44"/>"#)
        + &g(i.accent, 2.0, r#"<path d="M12 44 L48 22 L84 44 Z"/>"#)
        + &g(i.amber, 1.6, r#"<circle cx="48" cy="17" r="3" FILL/>"#)
}

fn notes(i: &Inks) -> String {
    g(i.mint, 1.6, r#"<path d="M32 68 V56 L40 54 V66"/><circle cx="29.500" cy="68" r="2.5" SOLID/><circle cx="37.5" cy="66" r="2.5" SOLID/>"#)
        + &g(i.mint, 1.6, r#"<path d="M62 66 V55"/><circle cx="59.5" cy="66" r="2.5" SOLID/>"#)
}

/// The drawing's groups. `flag`: the door flag's pennant, its owner's glow.
fn body(piece: Piece, i: &Inks, flag: Color32) -> String {
    let Inks { accent: a, violet: v, mint: m, amber: y, white: w, light } = *i;
    match piece {
        Piece::Decor(d) => match d {
            Decor::Flag => {
                g(w, 2.0, r#"<path d="M30 84 V20 M24 84 H36"/>"#)
                    + &g(flag, 2.0, r#"<path d="M30 22 L68 31 L30 42 Z" FILL/>"#)
                    + &g(y, 2.0, r#"<circle cx="30" cy="17" r="2.5" SOLID/>"#)
            }
            Decor::Spruce => tree(i),
            Decor::SnowLantern => {
                let rows: [(u32, &[u32]); 5] = [(77, &[20, 34, 48, 62, 76]), (64, &[27, 41, 55, 69]), (51, &[34, 62]), (38, &[41, 55]), (25, &[48])];
                let balls: String = rows.iter().flat_map(|(cy, xs)| xs.iter().map(move |cx| format!(r#"<circle cx="{cx}" cy="{cy}" r="6.5"/>"#))).collect();
                g(a, 2.0, &balls) + &g(y, 2.0, r#"<circle cx="48" cy="51" r="6.5" FILL/><circle cx="48" cy="51" r="2.2" SOLID/>"#)
            }
            Decor::Chimney => {
                g(a, 2.0, r#"<path d="M14 84 A34 34 0 0 1 82 84"/>"#)
                    + &g(v, 2.0, r#"<path d="M40 84 V72 A8 8 0 0 1 56 72 V84"/>"#)
                    + &g(w, 2.0, r#"<path d="M60 52 V38 H70 V58 M57 38 H73"/>"#)
                    + &g(v, 1.6, r#"<path d="M65 31 C60 26 70 22 65 16 C62 12 68 9 66 4"/>"#)
            }
            Decor::Vane => {
                format!(r#"<g opacity="0.55">{}</g>"#, g(a, 2.0, r#"<path d="M20 84 A28 28 0 0 1 76 84"/>"#))
                    + &g(w, 2.0, r#"<path d="M48 56 V32 M40 46 H56"/>"#)
                    + &g(y, 2.0, r#"<path d="M40 24 C46 16 60 16 68 24 C60 32 46 32 40 24 Z" FILL/><path d="M40 24 L30 17 V31 Z"/><circle cx="60" cy="22" r="1.4" SOLID/>"#)
            }
            Decor::Stones => {
                g(v, 2.0, r#"<ellipse cx="48" cy="76" rx="22" ry="8"/><ellipse cx="50" cy="51" rx="11" ry="5"/><ellipse cx="48" cy="35" rx="4.5" ry="3"/>"#)
                    + &g(w, 2.0, r#"<ellipse cx="47" cy="63" rx="16" ry="6"/><ellipse cx="47" cy="42" rx="7.5" ry="4"/>"#)
            }
            Decor::Chair => {
                g(a, 2.0, r#"<path d="M24 84 L60 34 M68 84 L36 50 M20 84 H28 M64 84 H72"/>"#) + &g(y, 3.0, r#"<path d="M60 34 C52 50 46 66 31 75"/>"#)
            }
            Decor::FishRack => {
                let fish: String = [34, 48, 62]
                    .map(|x| format!(r#"<path d="M{x} 38 V44"/><ellipse cx="{x}" cy="55" rx="5" ry="11"/><path d="M{x} 66 L{} 74 H{} Z"/>"#, x - 5, x + 5))
                    .concat();
                g(w, 2.0, r#"<path d="M22 84 V32 M74 84 V32 M16 38 H80"/>"#) + &g(a, 1.8, &fish)
            }
            Decor::Window => {
                g(a, 2.0, r#"<path d="M14 84 A34 34 0 0 1 82 84"/>"#)
                    + &g(v, 2.0, r#"<path d="M32 84 V72 A8 8 0 0 1 48 72 V84"/>"#)
                    + &g(y, 1.6, r#"<circle cx="64" cy="70" r="7" FILL/><path d="M57 70 H71 M64 63 V77"/>"#)
            }
            Decor::Fort => {
                g(a, 2.0, r#"<path d="M12 84 V56 H24 V62 H36 V56 H48 V62 H60 V56 H72 V62 H84 V84"/>"#)
                    + &format!(
                        r#"<g opacity="0.5">{}</g>"#,
                        g(a, 1.2, r#"<path d="M12 73 H84 M30 73 V84 M54 73 V84 M72 73 V84 M42 62 V73 M66 62 V73 M18 62 V73"/>"#)
                    )
                    + &g(y, 1.6, r#"<path d="M42 56 V38 L54 42 L42 47" FILL/>"#)
            }
            Decor::Moon => g(w, 2.0, r#"<path d="M58 18 A28 28 0 1 0 78 62 A22 22 0 1 1 58 18 Z" FILL/>"#),
            Decor::Snowfall => {
                g(a, 1.6, &(flake(22.0, 22.0, 7.0) + &flake(70.0, 34.0, 6.0) + &flake(44.0, 62.0, 7.0)))
                    + &g(v, 1.6, &(flake(50.0, 18.0, 4.5) + &flake(20.0, 54.0, 5.0) + &flake(76.0, 68.0, 5.0)))
                    + &g(w, 2.0, r#"<circle cx="34" cy="40" r="1.3" SOLID/><circle cx="62" cy="52" r="1.3" SOLID/><circle cx="84" cy="16" r="1.3" SOLID/><circle cx="14" cy="78" r="1.3" SOLID/>"#)
            }
            Decor::Balloon => {
                g(a, 2.0, r#"<path d="M48 10 C28 10 22 28 26 41 C29 51 40 57 44 64 H52 C56 57 67 51 70 41 C74 28 68 10 48 10 Z"/>"#)
                    + &g(v, 1.4, r#"<path d="M48 10 C40 24 40 50 46 64 M48 10 C56 24 56 50 50 64"/>"#)
                    + &g(w, 1.2, r#"<path d="M44 64 V73 M52 64 V73"/>"#)
                    + &g(y, 2.0, r#"<rect x="42" y="73" width="12" height="9" FILL/>"#)
            }
            Decor::Terns => {
                let birds: String = [(18, 58), (34, 46), (52, 38), (70, 44), (84, 56)]
                    .map(|(x, y): (i32, i32)| format!(r#"<path d="M{} {} Q{} {} {x} {y} Q{} {} {} {}"/>"#, x - 8, y - 2, x - 3, y - 7, x + 3, y - 7, x + 8, y - 2))
                    .concat();
                g(w, 1.8, &birds)
            }
            Decor::Boardwalk => {
                let ties: String = (12..92).step_by(12).map(|x| format!(r#"<path d="M{x} 68 V77"/>"#)).collect();
                g(v, 2.0, &format!(r#"<path d="M4 68 H92 M4 77 H92"/>{ties}"#)) + &g(w, 1.6, r#"<path d="M18 77 V86 M48 77 V86 M78 77 V86"/>"#)
            }
            Decor::Paws => {
                g(v, 2.0, r#"<path d="M4 84 H92"/>"#) + &g(a, 1.6, &(paw(16.0, 76.0) + &paw(38.0, 62.0) + &paw(60.0, 76.0) + &paw(82.0, 62.0)))
            }
            Decor::Bunting => g(w, 2.0, r#"<path d="M10 84 V26 M86 84 V26"/>"#) + &bunting(i, (10.0, 28.0), (48.0, 62.0), (86.0, 28.0), 5, 7.0),
        },
        Piece::Project(p) => match p {
            Project::Arch => gate(i) + &g(y, 2.4, r#"<path d="M36 46.5 H60"/>"#),
            Project::GreatSpruce => {
                let inks = [y, a, v, w, y, a, v];
                let dots: String = inks.iter().zip(BAUBLES).map(|(c, (x, at))| g(*c, 2.0, &format!(r#"<circle cx="{x}" cy="{at}" r="2.6" SOLID/>"#))).collect();
                tree(i) + &dots + &g(y, 1.6, r#"<circle cx="48" cy="8" r="3" FILL/>"#)
            }
            Project::Bell => bell_frame(i) + &bell(i),
            Project::Bandstand => bandstand(i) + &notes(i),
            Project::Walrus => {
                g(v, 2.0, r#"<rect x="24" y="72" width="48" height="12"/>"#)
                    + &g(w, 2.0, r#"<path d="M30 72 C28 50 36 32 48 32 C60 32 68 50 66 72 Z"/><circle cx="43.5" cy="55" r="5"/><circle cx="52.5" cy="55" r="5"/>"#)
                    + &g(w, 2.0, r#"<circle cx="42" cy="44" r="1.5" SOLID/><circle cx="54" cy="44" r="1.5" SOLID/>"#)
                    + &g(y, 2.4, r#"<path d="M43.5 60 V70 M52.5 60 V70"/>"#)
            }
            Project::Wish => {
                g(a, 2.0, r#"<ellipse cx="50" cy="74" rx="32" ry="8"/>"#)
                    + &g(v, 2.0, r#"<ellipse cx="50" cy="74" rx="20" ry="4.5"/>"#)
                    + &g(w, 1.5, r#"<path d="M30 36 Q46 30 50 66" stroke-dasharray="2 5"/>"#)
                    + &g(w, 1.5, r#"<path d="M12 36 A9 9 0 0 1 30 36 L21 44 Z M21 44 L16 31 M21 44 V27.500 M21 44 L26 31"/>"#)
            }
        },
        Piece::Once(o) => match o {
            Once::Firework => {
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
            Once::SkyLantern => {
                g(y, 2.0, r#"<path d="M36 20 Q48 14 60 20 L64 52 Q48 58 32 52 Z" FILL/>"#)
                    + &g(w, 1.5, r#"<path d="M48 48 C44 44 48 41 48 36 C51 41 52 44 48 48 Z" FILL/>"#)
                    + &g(v, 1.5, r#"<path d="M48 64 V70 M48 76 V80 M34 62 V66 M62 62 V66"/>"#)
            }
            Once::Sparkler => {
                g(w, 2.0, r#"<path d="M28 86 L52 44"/>"#)
                    + &g(y, 2.0, &rays(54.0, 38.0, 5.0, 15.0, 8, 10.0))
                    + &g(y, 1.4, &rays(54.0, 38.0, 18.0, 22.0, 8, 32.5))
                    + &g(m, 2.0, r#"<circle cx="76" cy="22" r="1.4" SOLID/><circle cx="34" cy="24" r="1.4" SOLID/><circle cx="78" cy="52" r="1.4" SOLID/>"#)
            }
            Once::Cocoa => {
                g(w, 2.0, r#"<path d="M30 46 H62 V70 A8 8 0 0 1 54 78 H38 A8 8 0 0 1 30 70 Z M62 52 H67 A7 7 0 0 1 67 66 H62"/>"#)
                    + &g(y, 1.6, r#"<path d="M40 38 C36 32 44 28 40 22 M52 38 C48 32 56 28 52 22"/>"#)
                    + &g(v, 2.0, r#"<path d="M22 84 H72"/>"#)
            }
        },
        Piece::Goal(goal) => match goal {
            Goal::Lighthouse => {
                // Rocks, the tower with its bands, the lamp room and its light.
                g(v, 2.0, r#"<path d="M18 84 L26 76 L36 80 L44 74 H56 L64 80 L72 77 L80 84 Z"/>"#)
                    + &g(w, 2.0, r#"<path d="M38 74 L42 30 H54 L58 74 M36 30 H60 M41 18 V30 M55 18 V30 M39 18 Q48 4 57 18 Z M44 74 V64 A4 4 0 0 1 52 64 V74"/>"#)
                    + &g(a, 2.0, r#"<path d="M40 48 H56 M39 58 H57"/>"#)
                    + &g(y, 2.0, r#"<circle cx="48" cy="24" r="3.5" FILL/>"#)
                    + &g(y, 1.5, r#"<path d="M35 21 L14 15 M35 26 L14 32 M61 21 L82 15 M61 26 L82 32"/>"#)
            }
            Goal::LongTable => {
                // One long table, its benches, mugs and two lanterns.
                g(w, 2.0, r#"<path d="M6 60 H90 M10 66 H86 M6 60 L10 66 M90 60 L86 66 M18 66 L14 84 M78 66 L82 84 M48 66 V84"/>"#)
                    + &g(v, 2.0, r#"<path d="M2 74 H12 M84 74 H94 M22 76 H42 M54 76 H74 M24 76 V84 M40 76 V84 M56 76 V84 M72 76 V84"/>"#)
                    + &g(a, 1.8, r#"<path d="M20 52 H28 V60 H20 Z M28 54 Q33 56 28 58 M42 52 H50 V60 H42 Z M50 54 Q55 56 50 58 M66 52 H74 V60 H66 Z M74 54 Q79 56 74 58"/>"#)
                    + &g(y, 1.8, r#"<path d="M32 46 H38 V60 H32 Z M58 46 H64 V60 H58 Z M32 46 L35 42 L38 46 M58 46 L61 42 L64 46"/><circle cx="35" cy="53" r="2" SOLID/><circle cx="61" cy="53" r="2" SOLID/>"#)
            }
            Goal::Harbour => {
                // The old jetty with its lamp, a boat moored beside it, water.
                g(v, 2.0, r#"<path d="M2 64 H44 M2 70 H44 M8 70 V84 M24 70 V84 M40 64 V84"/>"#)
                    + &g(w, 2.0, r#"<path d="M12 64 V36 M12 36 H20 M20 36 V40"/>"#)
                    + &g(y, 2.0, r#"<rect x="16" y="40" width="8" height="9" FILL/>"#)
                    + &g(w, 2.0, r#"<path d="M50 70 H92 L84 80 H58 Z M70 70 V34 M70 36 L88 64 H70"/>"#)
                    + &g(y, 1.8, r#"<path d="M40 60 Q48 72 56 70"/>"#)
                    + &g(a, 1.6, r#"<path d="M46 84 Q52 81 58 84 T70 84 T82 84 T94 84"/>"#)
            }
        },
        Piece::Tree => tree(i) + &g(y, 1.6, r#"<circle cx="48" cy="8" r="3" FILL/>"#),
        Piece::Gate => gate(i),
        Piece::BellFrame => bell_frame(i),
        Piece::Bell => bell(i),
        Piece::Stand => bandstand(i),
        Piece::Notes => notes(i),
        Piece::Pipe => g(w, 2.0, r#"<path d="M56 6 V-10 H68 V11 M53 -10 H71"/>"#),
        Piece::Smoke => g(v, 1.6, r#"<path d="M62 -18 C57 -23 67 -27 62 -33 C59 -37 65 -40 63 -44"/>"#),
        Piece::VanePost => g(w, 1.6, r#"<path d="M42 4 V-14 M35 -4 H49"/>"#),
        Piece::Fish => g(y, 1.6, r#"<path d="M34 -22 C39 -29 50 -29 56 -22 C50 -15 39 -15 34 -22 Z" FILL/><path d="M34 -22 L26 -28 V-16 Z"/>"#),
        Piece::Window { lit } => {
            // The ground first (`sprite` puts the theme's in), over the igloo's bricks.
            let fill = if lit { "FILL" } else { "" };
            r##"<circle cx="20" cy="28" r="6" fill="#070b1f"/>"##.to_owned() + &g(y, 1.5, &format!(r#"<circle cx="20" cy="28" r="6" {fill}/><path d="M14 28 H26 M20 22 V34"/>"#))
        }
        Piece::Flake { violet } => g(if violet { v } else { a }, 1.6, &flake(12.0, 12.0, 7.0)),
        Piece::Paw => g(a, 1.6, &paw(12.0, 15.0)),
    }
}

/// Room around a drawing for what reaches out of its view, and its glow.
fn pad(piece: Piece, k: f32) -> f32 {
    match piece {
        // The bell hangs under its view.
        Piece::Bell => 40.0 * k + 8.0,
        _ => 10.0,
    }
}

fn paint_view(painter: &Painter, piece: Piece, rect: Rect, flag: Color32, pose: Pose) {
    let inks = Inks::now();
    let view = view(piece);
    let key = format!("village {piece:?}{}{}", inks.key(), hex(flag));
    let k = rect.width() / view[2];
    sprite::paint(painter, &key, view, pad(piece, k), rect, pose, |f| neon(f.unit, &body(piece, &inks, flag)));
}

/// Draw a piece of the 96 box `k` points to the unit, with its foot (48, 84)
/// on `foot`. The bell goes where it hangs in that box.
pub fn paint_at(painter: &Painter, piece: Piece, foot: Pos2, k: f32, flag: Color32, pose: Pose) {
    let [x, y, w, h] = view(piece);
    let rect = Rect::from_min_size(foot + vec2(x - 48.0, y - 84.0) * k, vec2(w, h) * k);
    paint_view(painter, piece, rect, flag, pose);
}

/// The whole drawing as large as fits in `rect`, in its middle.
pub fn paint_fit(painter: &Painter, piece: Piece, rect: Rect, flag: Color32) {
    let side = rect.width().min(rect.height());
    paint_view(painter, piece, Rect::from_center_size(rect.center(), vec2(side, side)), flag, Pose::default());
}

/// Draw one of the pieces that sit on a little igloo, over `igloo` (as given to
/// `buddy::paint_little_igloo`).
pub fn paint_mounted(painter: &Painter, piece: Piece, igloo: Rect, pose: Pose) {
    let k = igloo.width() / 84.0;
    let rect = Rect::from_min_size(pos2(igloo.left(), igloo.bottom() - 92.0 * k), vec2(84.0, 92.0) * k);
    paint_view(painter, piece, rect, Color32::TRANSPARENT, pose);
}

/// A snowflake or a paw print, `size` points square around `at`.
pub fn paint_small(painter: &Painter, piece: Piece, at: Pos2, size: f32, pose: Pose) {
    paint_view(painter, piece, Rect::from_center_size(at, vec2(size, size)), Color32::TRANSPARENT, pose);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{Theme, AMBER, CORAL, CORAL_GLOW, CYAN, MINT, VIOLET, WARM_WHITE};

    #[test]
    fn every_village_drawing_draws_in_every_theme_with_no_coral() {
        let pieces: Vec<Piece> = Decor::ALL
            .iter()
            .map(|d| Piece::Decor(*d))
            .chain(Project::ALL.iter().map(|p| Piece::Project(*p)))
            .chain(Goal::ALL.iter().map(|g| Piece::Goal(*g)))
            .chain(Once::ALL.iter().map(|o| Piece::Once(*o)))
            .collect();
        assert_eq!(pieces.len(), 30);
        let parts = [Piece::Tree, Piece::Gate, Piece::BellFrame, Piece::Bell, Piece::Stand, Piece::Notes, Piece::Pipe, Piece::Smoke,
            Piece::VanePost, Piece::Fish, Piece::Window { lit: true }, Piece::Window { lit: false }, Piece::Flake { violet: false }, Piece::Paw];
        for theme in Theme::ALL {
            let look = theme.look();
            let inks = Inks::of(look);
            for piece in pieces.iter().chain(&parts) {
                // A flag is its owner's glow, as the theme has it.
                for flag in [look.cyan, look.mint, look.amber, look.violet] {
                    let body = body(*piece, &inks, flag);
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
                }
                // With room around it, for what is drawn outside its view.
                let [x, y, w, h] = view(*piece);
                let region = [x - 48.0, y - 48.0, w + 96.0, h + 96.0];
                let size = [region[2] as u32, region[3] as u32];
                // On this theme's ground, as `sprite::themed` puts it there.
                let drawn = body(*piece, &inks, look.mint).replace("#070b1f", &hex(look.ground));
                let pixels = sprite::render(region, &neon(1.0, &drawn), size).unwrap_or_else(|| panic!("{theme:?} {piece:?} doesn't parse"));
                let painted = pixels.chunks(4).filter(|p| p[3] > 0).count();
                assert!(painted > 40, "{theme:?} {piece:?}: {painted}");
            }
        }
    }
}

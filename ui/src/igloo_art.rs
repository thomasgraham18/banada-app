//! What belongs to the buddy games, drawn like the buddies: treats, the
//! Snow Market's things, Mr. Walrus, the cards' suits and Polar Pulse's
//! pieces. All original; line colours are the tokens'.

use banada_core::buddy::{Glow, Moment};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Stroke, Vec2};

use crate::{
    buddy::{feet, paint_buddy, Dressed, BEAR_CX, BEAR_GROUND, BEAR_R},
    sprite::{self, hex, Pose},
    Item,
};

const GR: &str = "#070b1f";
const CY: &str = "#7ff0ff";
const CO: &str = "#ff8a7a";
const MI: &str = "#5ef2c2";
const AM: &str = "#ffb36b";
const VI: &str = "#b49cff";
const WW: &str = "#fff3e0";

/// A drawing in its own box, filled with the ground, with round line ends.
struct Drawing {
    key: &'static str,
    size: Vec2,
    /// The line's and the glow's colour.
    color: Color32,
    /// The line width in its own units.
    line: f32,
    svg: String,
}

impl Drawing {
    fn new(key: &'static str, size: Vec2, color: Color32, svg: impl Into<String>) -> Self {
        Drawing { key, size, color, line: 2.0, svg: svg.into() }
    }

    fn lines(&self) -> String {
        format!(
            r##"<g fill="{GR}" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">{}</g>"##,
            hex(self.color),
            self.line,
            self.svg
        )
    }

    /// As large as fits in `rect`, in its middle.
    fn paint(&self, painter: &Painter, rect: Rect, blur: f32, pose: Pose) {
        let k = (rect.width() / self.size.x).min(rect.height() / self.size.y);
        let rect = Rect::from_center_size(rect.center(), self.size * k);
        // The blur is part of the picture, so it's part of the key.
        let key = format!("{}~{blur}", self.key);
        sprite::paint(painter, &key, [0.0, 0.0, self.size.x, self.size.y], blur * 3.0 + 3.0, rect, pose, |f| {
            if blur > 0.0 { f.glow(blur, self.color, &self.lines()) } else { self.lines() }
        });
    }
}

// ---------------------------------------------------------------- Treats ---

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Food {
    Sardine,
    Salmon,
    Jelly,
}

fn food(food: Food) -> Drawing {
    let size = vec2(48.0, 48.0);
    match food {
        Food::Sardine => Drawing::new(
            "sardine",
            size,
            crate::pal::mint(),
            r##"<path d="M6 25 Q18 13 34 24 L43 17 V32 L34 26 Q18 36 6 25 Z"/><path d="M15 20 Q18 25 15 30" fill="none"/><path d="M21 23 H29 M23 27 H28" fill="none" stroke-width="1.4"/><circle cx="11" cy="23.5" r="1.3" fill="#5ef2c2" stroke="none"/>"##,
        ),
        Food::Salmon => Drawing::new(
            "salmon",
            size,
            crate::pal::amber(),
            r##"<path d="M3 26 Q8 14 22 12 L26 7 L30 13 Q36 16 38 21 L46 12 V37 L38 28 Q32 38 18 38 Q7 36 3 26 Z"/><path d="M14 17 Q19 26 14 34" fill="none"/><path d="M21 20 Q25 25 21 31 M28 19 Q32 25 28 31" fill="none" stroke-width="1.5"/><circle cx="9" cy="23" r="1.6" fill="#ffb36b" stroke="none"/>"##,
        ),
        Food::Jelly => Drawing::new(
            "jelly",
            size,
            crate::pal::violet(),
            format!(
                r##"<g fill="none"><path d="M14 27 Q10 34 14 38 T12 46" stroke="{MI}"/><path d="M20 28 Q24 34 20 39 T21 47"/><path d="M28 28 Q24 34 28 39 T27 47" stroke="{MI}"/><path d="M34 27 Q38 34 34 38 T36 46"/></g><path d="M8 25 Q8 4 24 4 Q40 4 40 25 Q36 30 32 25 Q28 30 24 25 Q20 30 16 25 Q12 30 8 25 Z"/><path d="M14 18 Q16 10 23 9" fill="none" stroke="{MI}" stroke-width="1.6"/>"##
            ),
        ),
    }
}

/// `have`: lit, else as something there is none of.
pub fn paint_food(painter: &Painter, rect: Rect, what: Food, have: bool) {
    let pose = Pose { alpha: if have { 1.0 } else { 0.35 }, ..Pose::default() };
    food(what).paint(painter, rect, if have { 5.0 } else { 0.0 }, pose);
}

fn shell() -> Drawing {
    Drawing::new(
        "scallop",
        vec2(28.0, 28.0),
        crate::pal::warm_white(),
        r##"<path d="M10 21 L3 14 Q2 4 14 3 Q26 4 25 14 L18 21 L20 25 H8 Z"/><path d="M14 21 V6 M12 21 L7 8 M16 21 L21 8" fill="none" stroke-width="1.5"/>"##,
    )
}

/// The money: a scallop.
pub fn paint_shell(painter: &Painter, rect: Rect) {
    shell().paint(painter, rect, 0.0, Pose::default());
}

// ------------------------------------------------------- The Snow Market ---

/// What a thing to wear looks like, 44 x 44 like the hats.
fn worn(item: Item) -> Option<Drawing> {
    let size = vec2(44.0, 44.0);
    Some(match item {
        Item::AuroraScarf => Drawing::new(
            "aurora-scarf",
            size,
            crate::pal::mint(),
            format!(
                r##"<linearGradient id="scarf" gradientUnits="userSpaceOnUse" x1="4" y1="12" x2="40" y2="42"><stop offset="0" stop-color="{MI}"/><stop offset=".55" stop-color="{CY}"/><stop offset="1" stop-color="{VI}"/></linearGradient><g stroke="url(#scarf)"><path d="M6 13 Q22 21 38 13 V22 Q22 30 6 22 Z"/><path d="M27 25 V42 H36 V22"/><path d="M27 36 H36 M12 17 V24" fill="none"/></g>"##
            ),
        ),
        Item::Earmuffs => Drawing::new(
            "earmuffs",
            size,
            crate::pal::violet(),
            r##"<path d="M7 28 Q7 6 22 6 Q37 6 37 28" fill="none"/><circle cx="7" cy="31" r="6.5"/><circle cx="37" cy="31" r="6.5"/>"##,
        ),
        Item::SnowShades => Drawing::new(
            "snow-shades",
            size,
            crate::pal::cyan(),
            r##"<path d="M4 16 H20 V22 Q18 29 12 29 Q5 29 4 21 Z"/><path d="M24 16 H40 V21 Q39 29 32 29 Q26 29 24 22 Z"/><path d="M20 18 H24 M4 17 L1 16 M40 17 L43 16" fill="none"/><path d="M8 25 L14 19 M28 25 L34 19" fill="none" stroke-width="1.4"/>"##,
        ),
        Item::BowTie => Drawing::new(
            "bow-tie",
            size,
            crate::pal::mint(),
            r##"<path d="M20 22 L6 13 Q3 22 6 31 Z"/><path d="M24 22 L38 13 Q41 22 38 31 Z"/><rect x="18" y="18" width="8" height="8"/>"##,
        ),
        _ => return None,
    })
}

/// Something worn, for the buddy's own drawing: its colour and its lines
/// (44 x 44, no group around them).
pub(crate) fn wear_lines(item: Item) -> Option<(Color32, String)> {
    worn(item).map(|d| (d.color, d.svg))
}

/// The things that stand by the igloo, in Home's 640 x 250 scene units.
fn corner(item: Item) -> Option<Drawing> {
    Some(match item {
        Item::Sled => Drawing::new(
            "sled",
            vec2(92.0, 44.0),
            crate::pal::amber(),
            format!(
                r##"<path d="M6 40 H70 Q88 40 86 24 Q85 16 78 18" fill="none"/><path d="M18 40 V24 M44 40 V24 M66 40 L70 24" fill="none"/><path d="M8 18 H76 V24 H8 Z"/><path d="M78 18 Q88 8 74 4" fill="none" stroke="{VI}" stroke-width="1.5"/>"##
            ),
        ),
        Item::Snowman => Drawing::new(
            "snowman",
            vec2(56.0, 66.0),
            crate::pal::cyan(),
            format!(
                r##"<circle cx="28" cy="48" r="15"/><circle cx="28" cy="25" r="10.5"/><path d="M42 44 L54 34 M50 37 L52 30 M14 44 L3 36" fill="none" stroke="{VI}"/><path d="M18 17 H38 M21 17 V5 H35 V17 Z" stroke="{VI}"/><path d="M28 26 L38 28 L28 29.5 Z" stroke="{AM}" stroke-width="1.6"/><g fill="{CY}" stroke="none"><circle cx="24.5" cy="22.5" r="1.5"/><circle cx="31.5" cy="22.5" r="1.5"/><circle cx="28" cy="43" r="1.5"/><circle cx="28" cy="50" r="1.5"/></g>"##
            ),
        ),
        Item::FishingHole => Drawing::new(
            "fishing-hole",
            vec2(96.0, 74.0),
            crate::pal::cyan(),
            format!(
                r##"<ellipse cx="34" cy="64" rx="30" ry="7"/><path d="M18 64 Q26 60 34 64 T50 64" fill="none" stroke-width="1.4"/><path d="M34 62 V12" fill="none" stroke="{WW}" stroke-width="1"/><path d="M34 12 L82 60" fill="none" stroke="{AM}" stroke-width="2.4"/><path d="M76 72 L82 58 L92 72" fill="none" stroke="{AM}"/><circle cx="34" cy="56" r="3" stroke="{MI}"/><circle cx="73" cy="51" r="4" stroke="{AM}"/>"##
            ),
        ),
        Item::PaperStar => Drawing::new(
            "paper-star",
            vec2(32.0, 40.0),
            crate::pal::amber(),
            format!(
                r##"<path d="M16 21 V39" fill="none"/><path d="M16 2 L19.3 10.5 L28.4 11 L21.3 16.7 L23.6 25.5 L16 20.6 L8.4 25.5 L10.7 16.7 L3.6 11 L12.7 10.5 Z"/><path d="M16 2 L19.3 10.5 L28.4 11 L21.3 16.7 L23.6 25.5 L16 20.6 L8.4 25.5 L10.7 16.7 L3.6 11 L12.7 10.5 Z" fill="{AM}" fill-opacity=".35" stroke="none"/><path d="M16 2 V20.6" fill="none" stroke-width="1"/>"##
            ),
        ),
        Item::IceRink => Drawing::new(
            "ice-rink",
            vec2(96.0, 24.0),
            crate::pal::cyan(),
            format!(
                r##"<ellipse cx="48" cy="12" rx="46" ry="10"/><ellipse cx="48" cy="12" rx="46" ry="10" fill="{CY}" fill-opacity=".12" stroke="none"/><path d="M20 14 Q34 3 58 9 M36 18 Q62 20 76 10" fill="none" stroke="{WW}" stroke-width="1.3"/>"##
            ),
        ),
        Item::Mailbox => Drawing::new(
            "mailbox",
            vec2(46.0, 58.0),
            crate::pal::violet(),
            format!(
                r##"<path d="M17 36 V56 M23 36 V56 M10 56 H31" fill="none"/><path d="M5 36 V20 Q5 8 20 8 Q35 8 35 20 V36 Z"/><path d="M12 20 H28" fill="none"/><path d="M35 28 H40 V6" fill="none" stroke="{AM}"/><path d="M40 6 H29 V14 H40" stroke="{AM}"/>"##
            ),
        ),
        Item::Kite => Drawing::new(
            "kite",
            vec2(44.0, 62.0),
            crate::pal::mint(),
            format!(
                r##"<path d="M22 3 L37 20 L22 42 L7 20 Z"/><path d="M22 3 V42 M7 20 H37" fill="none" stroke-width="1.2"/><g fill="none" stroke="{VI}" stroke-width="1.6"><path d="M22 42 Q14 48 22 52 T24 61"/><path d="M14 43 L20 48 V43 L14 48 Z M22 49 L28 55 V49 L22 55 Z M17 55 L23 61 V55 L17 61 Z"/></g>"##
            ),
        ),
        Item::Snowdrops => snowdrops(),
        Item::Campfire => campfire(false),
        _ => return lights(item),
    })
}

/// Snowdrops. On a light ground white would be inked like any line, so there
/// the heads are filled with a white that isn't, inside an inked edge.
fn snowdrops() -> Drawing {
    let head = if crate::look().light { "#ffffff" } else { WW };
    Drawing::new(
        "snowdrops",
        vec2(48.0, 40.0),
        crate::pal::mint(),
        format!(
            r##"<path d="M14 36 Q11 13 17 10 Q21 9 21 14 M24 36 Q22 6 31 5 Q36 4 36 10 M33 36 Q35 20 40 19 Q44 18 44 22" fill="none"/><path d="M24 34 Q20 26 17 25 M27 34 Q30 26 33 24" fill="none" stroke-width="1.5"/><g fill="{head}" stroke="{WW}" stroke-width="1"><path d="M21 13 Q15 17 16 25 Q19 24 19 21 Q21 27 23 21 Q23 24 26 25 Q27 17 21 13 Z"/><path d="M36 9 Q30 13 31 21 Q34 20 34 17 Q36 23 38 17 Q38 20 41 21 Q42 13 36 9 Z"/><path d="M44 21 Q39 24 40 31 Q42 30 42 28 Q44 33 46 28 Q46 30 48 31 Q49 24 44 21 Z"/></g><path d="M2 39 Q11 31 24 35 Q37 31 46 39" fill="none" stroke="{CY}"/>"##
        ),
    )
}

/// A set of lights for the igloo, in the box of `buddy::paint_igloo`
/// (404 x 190, from -12, which the drawings here start at 0).
fn lights(item: Item) -> Option<Drawing> {
    Some(match item {
        Item::StringLights => string_lights(),
        Item::LanternRow => lantern_row(),
        Item::AuroraLights => aurora_lights(),
        Item::IcicleLights => icicle_lights(),
        Item::PathLamps => path_lamps(),
        _ => return None,
    })
}

/// Three crossed logs and a flame of two curves; `other`: the flame's second
/// shape, for a flicker.
fn campfire(other: bool) -> Drawing {
    let (key, outer, inner) = if other {
        ("campfire-b", "M28 36 C16 33 17 22 22 15 C23 21 26 22 28 22 C26 14 31 8 33 5 C33 16 42 20 40 28 C39 34 34 36 28 36 Z", "M28 36 C22 33 23 28 27 23 C28 27 34 28 33 32 C32 35 30 36 28 36 Z")
    } else {
        ("campfire", "M28 36 C16 34 15 24 21 19 C22 23 24 24 25 24 C22 15 27 8 29 3 C31 13 41 17 41 27 C41 33 35 36 28 36 Z", "M28 36 C22 35 23 29 29 21 C29 27 35 29 33 33 C32 35 30 36 28 36 Z")
    };
    Drawing::new(
        key,
        vec2(56.0, 50.0),
        crate::pal::amber(),
        format!(
            r##"<path d="{outer}"/><path d="{inner}" stroke="{VI}"/><g stroke="{VI}"><rect x="7" y="37" width="42" height="6" rx="3" transform="rotate(13 28 40)"/><rect x="7" y="37" width="42" height="6" rx="3" transform="rotate(-13 28 40)"/><rect x="14" y="43" width="28" height="6" rx="3"/></g>"##
        ),
    )
}

/// The kite in the sky over Home, with its line down to a peg at the bottom
/// middle, so that it sways about the peg. Scene units: the peg is at 75 of
/// its 150, the kite 52 to the right of it.
fn kite_flying() -> Drawing {
    Drawing::new(
        "kite-flying",
        vec2(150.0, 228.0),
        crate::pal::mint(),
        format!(
            r##"<path d="M127 40 Q112 150 75 224" fill="none" stroke="{WW}" stroke-width="1"/><path d="M75 227 L77 217 M71 219 L83 222" fill="none" stroke="{VI}"/><path d="M127 4 L142 21 L127 44 L112 21 Z"/><path d="M127 4 V44 M112 21 H142" fill="none" stroke-width="1.2"/><g fill="none" stroke="{VI}" stroke-width="1.6"><path d="M127 44 Q139 52 132 60 T140 82"/><path d="M132 47 L138 55 L139 49 L131 53 Z M128 59 L136 63 V57 L128 65 Z M132 71 L140 77 L141 71 L132 77 Z"/></g>"##
        ),
    )
}

const LIGHTS: Vec2 = Vec2::new(404.0, 190.0);

/// A place on the dome: `along` goes 0 to 1 from its left foot over the top
/// to its right one, `inside` is how far in from the outer line.
fn on_dome(along: f32, inside: f32) -> (f32, f32) {
    let (s, c) = (std::f32::consts::PI * (1.0 - along)).sin_cos();
    let r = BEAR_R - inside;
    (BEAR_CX + 12.0 + r * c, BEAR_GROUND - r * s)
}

/// A string along the dome in `parts` sagging pieces, and where they meet.
fn strung(parts: usize, inside: f32, sag: f32) -> (String, Vec<(f32, f32)>) {
    let at: Vec<_> = (0..=parts).map(|i| on_dome(0.06 + 0.88 * i as f32 / parts as f32, inside)).collect();
    let wire = at
        .windows(2)
        .map(|two| {
            let ((ax, ay), (bx, by)) = (two[0], two[1]);
            let (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0 + sag);
            format!(r##"<path d="M{ax:.1} {ay:.1} Q{x:.1} {y:.1} {bx:.1} {by:.1}" fill="none" stroke="{WW}" stroke-width="1" opacity=".6"/>"##)
        })
        .collect();
    (wire, at)
}

/// A lamp hanging under the middle of each of `lamps` pieces of string.
fn string_of_lamps(lamps: usize, color: impl Fn(usize) -> String) -> String {
    let (wire, at) = strung(lamps, 9.0, 9.0);
    let hung: String = at
        .windows(2)
        .enumerate()
        .map(|(i, two)| {
            let ((ax, ay), (bx, by)) = (two[0], two[1]);
            let (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0 + 9.0);
            let color = color(i);
            format!(r##"<circle cx="{x:.1}" cy="{y:.1}" r="3.6" fill="{color}" fill-opacity=".45" stroke="{color}" stroke-width="1.6"/>"##)
        })
        .collect();
    wire + &hung
}

fn string_lights() -> Drawing {
    Drawing::new("string-lights", LIGHTS, crate::pal::amber(), string_of_lamps(14, |i| [AM, MI, VI, CY][i % 4].to_owned()))
}

/// Mint to cyan to violet, across the dome.
fn aurora(t: f32) -> String {
    hex(if t < 0.5 { crate::pal::mint().lerp_to_gamma(crate::pal::cyan(), t * 2.0) } else { crate::pal::cyan().lerp_to_gamma(crate::pal::violet(), t * 2.0 - 1.0) })
}

fn aurora_lights() -> Drawing {
    const LAMPS: usize = 14;
    Drawing::new("aurora-lights", LIGHTS, crate::pal::cyan(), string_of_lamps(LAMPS, |i| aurora(i as f32 / (LAMPS - 1) as f32)))
}

/// A paper lantern hanging from (x, y).
fn lantern(x: f32, y: f32) -> String {
    format!(
        r##"<g transform="translate({x:.1} {y:.1})" stroke="{AM}" stroke-width="1.6"><path d="M0 0 V3 M-4 3.5 H4 M-4 18.5 H4 M0 19 V22" fill="none"/><path d="M-4 3.5 Q-11 11 -4 18.5 H4 Q11 11 4 3.5 Z" fill="{AM}" fill-opacity=".4"/><path d="M0 4 V18" fill="none" stroke="{WW}" stroke-width="1" opacity=".7"/></g>"##
    )
}

fn lantern_row() -> Drawing {
    let (wire, at) = strung(8, 3.0, 5.0);
    let hung: String = at[1..8].iter().map(|(x, y)| lantern(*x, *y)).collect();
    Drawing::new("lantern-row", LIGHTS, crate::pal::amber(), wire + &hung)
}

fn icicle_lights() -> Drawing {
    const DROPS: usize = 17;
    let drops: String = (0..DROPS)
        .map(|i| {
            let (x, y) = on_dome(0.1 + 0.8 * i as f32 / (DROPS - 1) as f32, 2.0);
            let (long, color) = if i % 2 == 0 { (19.0, CY) } else { (10.0, WW) };
            let end = y + long;
            format!(
                r##"<path d="M{x:.1} {y:.1} V{end:.1}" fill="none" stroke="{color}" stroke-width="1.5" opacity=".75"/><circle cx="{x:.1}" cy="{end:.1}" r="2.1" fill="{WW}" stroke="{color}" stroke-width="1.2"/>"##
            )
        })
        .collect();
    Drawing::new("icicle-lights", LIGHTS, crate::pal::cyan(), drops)
}

/// A short stake with its lamp, standing on (x, y).
fn lamp_post(x: f32, y: f32) -> String {
    format!(
        r##"<g transform="translate({x:.1} {y:.1})" stroke="{AM}" stroke-width="1.8"><path d="M0 0 V-18 M-4 0 H4" fill="none"/><path d="M-5 -18 L-7 -30 H7 L5 -18 Z" fill="{AM}" fill-opacity=".4"/><path d="M-9 -30 L0 -36 L9 -30 Z" fill="{AM}" fill-opacity=".25"/><circle cx="0" cy="-24" r="1.8" fill="{WW}" stroke="none"/></g>"##
    )
}

/// One each side of the door, inside the dome's feet.
fn path_lamps() -> Drawing {
    let middle = BEAR_CX + 12.0;
    let both = [-66.0, 66.0].map(|x| lamp_post(middle + x, BEAR_GROUND - 1.5)).concat();
    Drawing::new("path-lamps", LIGHTS, crate::pal::amber(), both)
}

/// Something bought for the igloo's corner, standing with its bottom middle
/// on `foot`; `k` = how big a unit of the scene is.
pub fn paint_corner(painter: &Painter, item: Item, foot: Pos2, k: f32) {
    let Some(drawing) = corner(item) else { return };
    let size = drawing.size * k;
    drawing.paint(painter, Rect::from_min_size(foot - vec2(size.x / 2.0, size.y), size), 5.0, Pose::default());
}

/// The paper star on top of the dome of the igloo that `buddy::paint_igloo`
/// drew in this rect; `k` = how big a unit of the scene is.
pub fn paint_paper_star(painter: &Painter, igloo: Rect, k: f32) {
    let top = igloo.min + vec2((BEAR_CX + 12.0) / 404.0 * igloo.width(), (BEAR_GROUND - BEAR_R) / 190.0 * igloo.height());
    paint_corner(painter, Item::PaperStar, top + vec2(0.0, 2.0 * k), k);
}

/// The kite on its line, flown from the peg at `peg`, leaning by `angle`.
pub fn paint_kite(painter: &Painter, peg: Pos2, k: f32, angle: f32) {
    let drawing = kite_flying();
    let size = drawing.size * k;
    let rect = Rect::from_min_size(peg - vec2(size.x / 2.0, size.y), size);
    drawing.paint(painter, rect, 4.0, Pose { angle, ..Pose::default() });
}

/// The campfire, with its flame in one of its two shapes.
pub fn paint_campfire(painter: &Painter, foot: Pos2, k: f32, other: bool) {
    let drawing = campfire(other);
    let size = drawing.size * k;
    drawing.paint(painter, Rect::from_min_size(foot - vec2(size.x / 2.0, size.y), size), 5.0, Pose::default());
}

/// A set of lights on the igloo that `buddy::paint_igloo` drew in this rect.
/// Nothing for anything that isn't lights.
pub fn paint_lights(painter: &Painter, item: Item, igloo: Rect) {
    if let Some(drawing) = lights(item) {
        drawing.paint(painter, igloo, 5.0, Pose::default());
    }
}

/// The market's picture of a thing.
fn picture(item: Item) -> Drawing {
    let size = vec2(60.0, 44.0);
    match item {
        // A bit of them: whole they are an arch.
        Item::StringLights | Item::AuroraLights => {
            let (key, color, colors) = if item == Item::StringLights {
                ("lights-bit", crate::pal::amber(), [AM, MI, VI, CY].map(str::to_owned))
            } else {
                ("aurora-bit", crate::pal::cyan(), [0.0, 0.33, 0.67, 1.0].map(aurora))
            };
            let lamps: String = [(10, 20), (24, 26), (38, 26), (52, 20)]
                .iter()
                .zip(colors)
                .map(|((x, y), c)| format!(r##"<circle cx="{x}" cy="{y}" r="4" fill="{c}" fill-opacity=".45" stroke="{c}"/>"##))
                .collect();
            let svg = format!(r##"<path d="M2 8 Q31 30 60 8" fill="none" stroke="{WW}" stroke-width="1.4"/><path d="M10 13 V16 M24 18 V22 M38 18 V22 M52 13 V16" fill="none" stroke="{WW}" stroke-width="1.4"/>{lamps}"##);
            Drawing::new(key, vec2(62.0, 38.0), color, svg)
        }
        Item::LanternRow => {
            let hung = [(12.0, 9.0), (31.0, 13.0), (50.0, 9.0)].map(|(x, y)| lantern(x, y)).concat();
            let svg = format!(r##"<path d="M2 5 Q31 21 60 5" fill="none" stroke="{WW}" stroke-width="1.4"/>{hung}"##);
            Drawing::new("lantern-bit", vec2(62.0, 38.0), crate::pal::amber(), svg)
        }
        Item::IcicleLights => {
            let drops: String = [(8, 14, 34, CY), (19, 9, 20, WW), (30, 8, 31, CY), (41, 9, 20, WW), (52, 14, 34, CY)]
                .iter()
                .map(|(x, from, to, c)| format!(r##"<path d="M{x} {from} V{to}" fill="none" stroke="{c}" stroke-width="1.6"/><circle cx="{x}" cy="{to}" r="2.4" fill="{WW}" stroke="{c}" stroke-width="1.2"/>"##))
                .collect();
            let svg = format!(r##"<path d="M2 18 Q31 -2 60 18" fill="none" stroke="{CY}" stroke-width="2"/>{drops}"##);
            Drawing::new("icicle-bit", vec2(62.0, 40.0), crate::pal::cyan(), svg)
        }
        Item::PathLamps => {
            let posts = [14.0, 46.0].map(|x| lamp_post(x, 40.0)).concat();
            let svg = format!(r##"<path d="M2 40 H58" fill="none" stroke="{VI}"/>{posts}"##);
            Drawing::new("lamps-bit", size, crate::pal::amber(), svg)
        }
        Item::FloeColours => {
            let floes = [(3, 5, CY), (27, 14, MI), (3, 24, AM), (27, 33, VI)].map(|(x, y, c)| format!(r##"<path d="M{x} {y} h29 l-5 7 h-18 Z" stroke="{c}"/>"##));
            Drawing::new("floes", size, crate::pal::cyan(), floes.concat())
        }
        Item::CardBacks => Drawing::new(
            "card-backs",
            size,
            crate::pal::violet(),
            format!(r##"<g transform="rotate(-10 20 24)"><rect x="8" y="6" width="24" height="34"/></g><g transform="rotate(8 38 24)"><rect x="26" y="5" width="25" height="35"/><path d="M29 26 Q34 12 39 22 T48 16" fill="none" stroke="{MI}"/><path d="M29 33 Q35 19 40 29 T48 24" fill="none"/></g>"##),
        ),
        Item::RunTrail => Drawing::new(
            "run-trail",
            size,
            crate::pal::mint(),
            format!(r##"<path d="M3 36 Q16 36 22 26 T40 14" fill="none"/><path d="M3 41 Q19 42 26 32 T43 20" fill="none" stroke="{VI}"/><path d="M3 31 Q12 31 18 21 T36 8" fill="none" stroke="{CY}"/><circle cx="49" cy="13" r="6"/>"##),
        ),
        Item::TagFrame => Drawing::new(
            "tag-frame",
            size,
            crate::pal::violet(),
            format!(r##"<rect x="4" y="9" width="52" height="26"/><rect x="8" y="13" width="44" height="18" stroke="{MI}" stroke-width="1.3"/><path d="M15 22 H36 M41 22 H45" fill="none" stroke="{WW}"/>"##),
        ),
        Item::IceChips => {
            // One chip of a stack, `y` its top face.
            let chip = |x: f32, y: f32, c: &str| {
                format!(
                    r##"<g stroke="{c}"><path d="M{l} {y} v5 a13 4.5 0 0 0 26 0 v-5"/><ellipse cx="{x}" cy="{y}" rx="13" ry="4.5"/><path d="M{a} {b} v4 M{x} {d} v4 M{e} {b} v4" fill="none" stroke="{WW}" stroke-width="1.4"/></g>"##,
                    l = x - 13.0,
                    a = x - 7.0,
                    b = y + 4.0,
                    d = y + 5.0,
                    e = x + 7.0,
                )
            };
            // Each stack from the bottom up, so a chip covers the one below.
            let stacks: String = [(17.0, 34.0, CY), (17.0, 27.0, MI), (17.0, 20.0, CY), (17.0, 13.0, VI), (44.0, 34.0, VI), (44.0, 27.0, CY)]
                .map(|(x, y, c)| chip(x, y, c))
                .concat();
            let top = format!(r##"<g fill="none" stroke="{WW}" stroke-width="1.2"><ellipse cx="17" cy="13" rx="6" ry="1.8"/><ellipse cx="44" cy="27" rx="6" ry="1.8"/></g>"##);
            Drawing::new("ice-chips", size, crate::pal::cyan(), stacks + &top)
        }
        _ => worn(item).or_else(|| corner(item)).unwrap_or_else(shell),
    }
}

pub fn paint_item(painter: &Painter, rect: Rect, item: Item) {
    picture(item).paint(painter, rect, 5.0, Pose::default());
}

// ------------------------------------------------------- Moment keepsakes ---

/// What the buddy keeps of a moment, 60 x 44. `glow`: its own, for the flag.
fn keepsake(moment: Moment, glow: Glow) -> Drawing {
    let size = vec2(60.0, 44.0);
    match moment {
        Moment::Snowball => Drawing::new(
            "snowballs",
            size,
            crate::pal::cyan(),
            r##"<circle cx="21" cy="32" r="9"/><circle cx="39" cy="32" r="9"/><circle cx="30" cy="18.8" r="7"/><path d="M6 41 H54" fill="none"/>"##,
        ),
        Moment::Stargazer => Drawing::new(
            "spyglass",
            size,
            crate::pal::amber(),
            format!(
                r##"<path d="M28 26 L16 42 M28 26 V42 M28 26 L40 42" fill="none"/><g transform="rotate(-30 28 22)"><rect x="11" y="19.5" width="16" height="6"/><rect x="27" y="17.5" width="17" height="10"/><circle cx="47" cy="22.5" r="3" stroke="{MI}"/></g>"##
            ),
        ),
        Moment::SnowAngel => {
            let color = crate::buddy::glow_color(glow);
            let key = match glow {
                Glow::Cyan => "pennant-cyan",
                Glow::Mint => "pennant-mint",
                Glow::Amber => "pennant-amber",
                Glow::Violet => "pennant-violet",
            };
            // The look's main line colour: its card outlines are too faint.
            let pole = hex(crate::look().accent);
            Drawing::new(key, size, color, format!(r##"<path d="M18 42 V2 M10 42 H30" fill="none" stroke="{pole}"/><path d="M19 4 L47 11 L19 19 Z"/>"##))
        }
        // The buddy on it is painted on top (`paint_moment`).
        Moment::Sculptor => Drawing::new("plinth", size, crate::pal::cyan(), r##"<rect x="15" y="34" width="30" height="8"/>"##),
    }
}

/// A moment's keepsake in `rect` (60 x 44). The ice statue is of `d` itself.
pub fn paint_moment(painter: &Painter, rect: Rect, moment: Moment, d: &Dressed) {
    keepsake(moment, d.buddy.glow).paint(painter, rect, 4.0, Pose::default());
    if moment == Moment::Sculptor {
        let statue = Dressed { hat: None, wear: None, ..*d };
        let k = rect.height() / 44.0;
        let size = 34.0 * k;
        let foot = pos2(rect.center().x, rect.top() + 34.0 * k + feet(&statue, size));
        // Ice: seen through, but less so where ink on snow is faint already.
        let alpha = if crate::look().light { 0.8 } else { 0.55 };
        paint_buddy(painter, &statue, foot, size, Pose { alpha, ..Pose::default() });
    }
}

// -------------------------------------------------------- Mr. Walrus ---

/// The dealer's face.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Walrus {
    Calm,
    /// It lost, and doesn't mind.
    Pleased,
    /// A blackjack across the table.
    Surprised,
    /// It won, and winks: no hard feelings.
    Winking,
    /// It thinks while it draws.
    Thinking,
}

const WALRUS: Vec2 = Vec2::new(240.0, 190.0);

fn walrus_eyes(face: Walrus) -> (&'static str, &'static str) {
    match face {
        Walrus::Calm => ("walrus-calm", r##"<path d="M88 66 Q94 61 100 66 M140 66 Q146 61 152 66" fill="none"/><circle cx="94" cy="71" r="2.8" fill="#b49cff" stroke="none"/><circle cx="146" cy="71" r="2.8" fill="#b49cff" stroke="none"/>"##),
        Walrus::Pleased => ("walrus-pleased", r##"<path d="M86 73 Q94 64 102 73 M138 73 Q146 64 154 73" fill="none"/>"##),
        Walrus::Winking => ("walrus-winking", r##"<path d="M86 71 Q94 78 102 71 M138 58 Q147 51 156 59" fill="none"/><circle cx="147" cy="70" r="3.4" fill="#b49cff" stroke="none"/>"##),
        Walrus::Surprised => ("walrus-surprised", r##"<path d="M84 57 Q93 49 102 56 M138 56 Q147 49 156 57" fill="none"/><circle cx="94" cy="70" r="5.5"/><circle cx="146" cy="70" r="5.5"/><circle cx="94" cy="70" r="2.3" fill="#b49cff" stroke="none"/><circle cx="146" cy="70" r="2.3" fill="#b49cff" stroke="none"/>"##),
        Walrus::Thinking => ("walrus-thinking", r##"<path d="M86 65 H101 M138 59 Q146 54 154 60" fill="none"/><circle cx="96" cy="71" r="2.8" fill="#b49cff" stroke="none"/><circle cx="148" cy="70" r="2.8" fill="#b49cff" stroke="none"/>"##),
    }
}

/// The head: its rolls, eyes, tusks, whisker pads, nose and whiskers, the
/// whiskers `thin` wide. `tie` goes behind the tusks.
fn walrus_head(eyes: &str, tie: &str, thin: f32) -> String {
    let whiskers: String = [(-1.0f32, 98.0f32), (1.0, 142.0)]
        .iter()
        .map(|(side, x)| {
            let bristles: String = [(-7.0f32, 34.0f32), (1.0, 38.0), (9.0, 34.0)]
                .iter()
                .map(|(dy, len)| {
                    let (x, y) = (x + side * 19.0, 102.0 + dy);
                    format!(r##"<path d="M{x} {y} q{} {} {} {}" fill="none" stroke-width="{thin}"/>"##, side * len * 0.5, dy * 0.2 - 2.0, side * len, dy * 0.8 + 5.0)
                })
                .collect();
            let dots: String = [(-9.0, -4.0), (0.0, -7.0), (-3.0, 4.0), (7.0, 1.0)]
                .iter()
                .map(|(dx, dy)| format!(r##"<circle cx="{}" cy="{}" r="1.4" fill="{VI}" stroke="none"/>"##, x + dx * side, 103.0 + dy))
                .collect();
            bristles + &dots
        })
        .collect();
    format!(
        r##"<path d="M66 86 Q56 24 120 20 Q184 24 174 86 Q184 118 160 130 Q120 142 80 130 Q56 118 66 86 Z"/><path d="M104 40 Q120 34 136 40 M110 48 Q120 44 130 48" fill="none" stroke-width="1.5" opacity=".7"/>{eyes}{tie}<path d="M96 114 Q93 146 103 166 Q111 146 111 116 Z" stroke="{WW}"/><path d="M144 114 Q147 146 137 166 Q129 146 129 116 Z" stroke="{WW}"/><ellipse cx="98" cy="102" rx="24" ry="19"/><ellipse cx="142" cy="102" rx="24" ry="19"/><path d="M108 82 Q120 76 132 82 Q130 93 120 94 Q110 93 108 82 Z"/>{whiskers}"##
    )
}

fn walrus(face: Walrus) -> Drawing {
    let (key, eyes) = walrus_eyes(face);
    let tie = format!(r##"<path d="M120 154 L104 145 V164 Z M120 154 L136 145 V164 Z" stroke="{AM}"/><circle cx="120" cy="154" r="3.5" stroke="{AM}"/>"##);
    let head = walrus_head(eyes, &tie, 1.4);
    // Shoulders and waistcoat; the head and its bow tie; two flippers on the table.
    let svg = format!(
        r##"<path d="M22 188 Q20 120 66 104 H174 Q220 120 218 188 Z"/><path d="M92 132 L76 188 M148 132 L164 188" fill="none" stroke-width="1.5" opacity=".6"/>{head}<path d="M8 188 Q10 164 40 162 Q66 164 70 188 M26 188 V178 M40 188 V176 M54 188 V178"/><path d="M232 188 Q230 164 200 162 Q174 164 170 188 M214 188 V178 M200 188 V176 M186 188 V178"/>"##
    );
    Drawing { line: 2.4, ..Drawing::new(key, WALRUS, crate::pal::violet(), svg) }
}

/// Its head alone, with thicker lines, for a small picture.
fn walrus_face() -> Drawing {
    let (_, eyes) = walrus_eyes(Walrus::Calm);
    let svg = format!(r##"<g transform="translate(-38 -16)">{}</g>"##, walrus_head(eyes, "", 3.0));
    Drawing { line: 4.5, ..Drawing::new("walrus-face", vec2(164.0, 156.0), crate::pal::violet(), svg) }
}

/// Mr. Walrus's face, as large as fits in `rect`.
pub fn paint_walrus_face(painter: &Painter, rect: Rect, pose: Pose) {
    walrus_face().paint(painter, rect, 5.0, pose);
}

/// The Lucky Tusk: one walrus tusk in line style, `height` tall, its point
/// down and its middle above `foot`. The band at the root says it is a prize.
pub fn paint_tusk(painter: &Painter, foot: Pos2, height: f32) {
    let at = |x: f32, y: f32| foot + vec2((x - 0.36) * height * 0.9, (y - 1.0) * height);
    // Down the outer side to the point, and back up the inner one.
    let outline = [(0.08, 0.0), (0.05, 0.3), (0.13, 0.6), (0.32, 0.85), (0.72, 1.0), (0.55, 0.72), (0.48, 0.45), (0.50, 0.2), (0.52, 0.0), (0.08, 0.0)];
    let line = (height / 14.0).clamp(1.0, 2.0);
    crate::paint::neon_line(painter, outline.iter().map(|&(x, y)| at(x, y)).collect(), line, crate::pal::warm_white());
    painter.line_segment([at(0.06, 0.2), at(0.50, 0.2)], Stroke::new(line, crate::pal::amber()));
}

/// The Old Walrus's drawing for a picture made elsewhere (a chess king): its
/// shapes, and the box they are drawn in (width, height). Lines and fills are
/// the caller's to choose, where a shape doesn't name its own.
pub(crate) fn walrus_shapes(face: Walrus) -> (String, Vec2) {
    let drawing = walrus(face);
    (drawing.svg, drawing.size)
}

/// Mr. Walrus behind its table, whose edge is `foot`'s height.
pub fn paint_walrus(painter: &Painter, foot: Pos2, width: f32, face: Walrus, pose: Pose) {
    let size = WALRUS * (width / WALRUS.x);
    walrus(face).paint(painter, Rect::from_min_size(foot - vec2(size.x / 2.0, size.y), size), 7.0, pose);
}

// ----------------------------------------------------------------- Cards ---

fn suit(suit: u8) -> Drawing {
    let size = vec2(24.0, 24.0);
    match suit {
        0 => Drawing::new("suit-snow", size, crate::pal::cyan(), r##"<path d="M12 2 V22 M3.3 7 L20.7 17 M3.3 17 L20.7 7 M9 3.5 L12 6.5 L15 3.5 M9 20.5 L12 17.5 L15 20.5" fill="none"/>"##),
        1 => Drawing::new("suit-fish", size, crate::pal::mint(), r##"<path d="M2 12 Q9 4 16 12 L22 7 V17 L16 12 Q9 20 2 12 Z"/><circle cx="6.5" cy="11.5" r="1" fill="#5ef2c2" stroke="none"/>"##),
        2 => Drawing::new("suit-moon", size, crate::pal::violet(), r##"<path d="M15 3 Q5 5 5 13 Q6 21 14 21.5 Q19 21 20.5 17 Q12 18 11.5 11 Q11.5 6 15 3 Z"/>"##),
        _ => Drawing::new("suit-star", size, crate::pal::amber(), r##"<path d="M12 2.5 L14.8 9 L21.8 9.6 L16.5 14.2 L18.1 21 L12 17.4 L5.9 21 L7.5 14.2 L2.2 9.6 L9.2 9 Z"/>"##),
    }
}

/// Snowflake, fish, moon, star.
pub fn suit_color(s: u8) -> Color32 {
    suit(s).color
}

pub fn paint_suit(painter: &Painter, rect: Rect, s: u8) {
    suit(s).paint(painter, rect, 0.0, Pose::default());
}

/// A card's shape, width by height.
pub const CARD: Vec2 = Vec2::new(84.0, 118.0);

fn card_back(aurora: bool) -> Drawing {
    if aurora {
        Drawing::new(
            "back-aurora",
            CARD,
            crate::pal::violet(),
            format!(
                r##"<rect x="1" y="1" width="82" height="116"/><g fill="none"><path d="M9 52 Q26 14 44 40 T75 26" stroke="{MI}"/><path d="M9 66 Q28 28 46 54 T75 40"/><path d="M9 80 Q30 44 48 68 T75 54" stroke="{CY}"/><path d="M9 106 L28 86 L40 97 L54 80 L75 106" stroke-width="1.5"/></g><g fill="{WW}" stroke="none"><circle cx="18" cy="18" r="1.3"/><circle cx="60" cy="13" r="1.3"/><circle cx="38" cy="22" r="1"/></g>"##
            ),
        )
    } else {
        Drawing::new(
            "back-igloo",
            CARD,
            crate::pal::violet(),
            r##"<rect x="1" y="1" width="82" height="116"/><rect x="8" y="8" width="68" height="102" stroke-width="1" opacity=".6"/><g fill="none"><path d="M20 72 A22 22 0 0 1 64 72 Z"/><path d="M46 72 V65 A5 5 0 0 1 56 65 V72"/><path d="M16 78 H68" stroke-width="1.2"/></g>"##,
        )
    }
}

/// A card's back: a small igloo, or with `aurora` the bought one.
pub fn paint_card_back(painter: &Painter, rect: Rect, aurora: bool, pose: Pose) {
    card_back(aurora).paint(painter, rect, 3.0, pose);
}

// ----------------------------------------------------------- Polar Pulse ---

/// The floe under the buddy; `foot` is the middle of its top.
pub fn paint_floe(painter: &Painter, foot: Pos2, width: f32, color: Color32, pose: Pose) {
    let k = width / 104.0;
    let rect = Rect::from_min_size(foot - vec2(52.0, 3.0) * k, vec2(104.0, 30.0) * k);
    let c = hex(color);
    sprite::paint(painter, &format!("floe{c}"), [0.0, 0.0, 104.0, 30.0], 16.0, rect, pose, |f| {
        let floe = format!(r##"<g fill="{GR}" stroke="{c}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"><path d="M3 3 H101 L90 17 L74 15 L62 27 L44 20 L28 25 L14 16 Z"/><path d="M22 9 H50 M60 9 H78 M40 14 H56" fill="none" stroke-width="1.3" opacity=".6"/></g>"##);
        f.glow(5.0, color, &floe)
    });
}

/// A pearl; `have` = already brought home once.
pub fn paint_pearl(painter: &Painter, at: Pos2, radius: f32, have: bool) {
    let color = if have { crate::pal::muted() } else { crate::pal::warm_white() };
    let c = hex(color);
    let rect = Rect::from_center_size(at, Vec2::splat(radius * 2.0));
    sprite::paint(painter, &format!("pearl{have}"), [0.0, 0.0, 24.0, 24.0], 15.0, rect, Pose::default(), |f| {
        let pearl = format!(r##"<circle cx="12" cy="12" r="10" fill="{GR}" stroke="{c}" stroke-width="2"/><path d="M7 11 Q8 7 12 6.5" fill="none" stroke="{c}" stroke-width="1.8" stroke-linecap="round"/>"##);
        if have { pearl } else { f.glow(4.0, color, &pearl) }
    });
}

/// The practice checkpoint: a coral lantern on a pole.
pub fn paint_checkpoint(painter: &Painter, foot: Pos2, height: f32) {
    let k = height / 64.0;
    let rect = Rect::from_min_size(foot - vec2(14.0, 64.0) * k, vec2(28.0, 64.0) * k);
    sprite::paint(painter, "checkpoint", [0.0, 0.0, 28.0, 64.0], 18.0, rect, Pose::default(), |f| {
        f.glow(6.0, crate::pal::coral_glow(), &format!(r##"<g fill="{GR}" stroke="{CO}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 30 V63 M8 63 H20" fill="none"/><path d="M8 8 Q14 0 20 8" fill="none"/><rect x="6" y="8" width="16" height="22"/><path d="M14 13 Q10 20 14 25 Q18 20 14 13"/></g>"##))
    });
}

/// Two paws over its eyes; `eyes` is the middle between them.
pub fn paint_paws(painter: &Painter, eyes: Pos2, width: f32, color: Color32) {
    let k = width / 60.0;
    let rect = Rect::from_center_size(eyes + vec2(0.0, 4.0) * k, vec2(60.0, 34.0) * k);
    let c = hex(color);
    sprite::paint(painter, &format!("paws{c}"), [0.0, 0.0, 60.0, 34.0], 8.0, rect, Pose::default(), |_| {
        format!(r##"<g fill="{GR}" stroke="{c}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M2 32 Q2 6 16 4 Q29 5 27 18 Q25 28 14 33"/><path d="M58 32 Q58 6 44 4 Q31 5 33 18 Q35 28 46 33"/><path d="M13 5 V13 M21 6 V13 M39 6 V13 M47 5 V13" fill="none" stroke-width="1.8"/></g>"##)
    });
}

/// The treat jar, `full` 0 to 1. 72 x 96.
pub fn paint_jar(painter: &Painter, rect: Rect, full: f32) {
    // In steps, so it isn't drawn anew for every treat of a hundred.
    let step = (full.clamp(0.0, 1.0) * 24.0).ceil();
    let top = 88.0 - 62.0 * step / 24.0;
    let fill = if step > 0.0 {
        format!(r##"<path d="M13 {top} Q24 {} 36 {top} T59 {top} V84 Q59 90 53 90 H19 Q13 90 13 84 Z" fill="{MI}" fill-opacity=".16" stroke="{MI}" stroke-width="1.6"/>"##, top - 4.0)
    } else {
        String::new()
    };
    sprite::paint(painter, &format!("jar{step}"), [0.0, 0.0, 72.0, 96.0], 18.0, rect, Pose::default(), |f| {
        f.glow(5.0, crate::pal::cyan(), &format!(r##"<g fill="none" stroke="{CY}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"><path d="M18 6 H54 V14 H18 Z"/><path d="M20 14 Q8 18 8 30 V82 Q8 94 20 94 H52 Q64 94 64 82 V30 Q64 18 52 14"/><path d="M15 32 V50" stroke-width="1.6" opacity=".6"/></g>{fill}"##))
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn all() -> Vec<Drawing> {
        let mut all: Vec<_> = [Food::Sardine, Food::Salmon, Food::Jelly].map(food).into();
        all.push(shell());
        all.extend(Moment::ALL.map(|m| keepsake(m, Glow::Mint)));
        all.extend(Item::ALL.iter().map(|i| picture(*i)));
        all.extend(Item::ALL.iter().filter_map(|i| lights(*i)));
        all.extend([campfire(true), kite_flying()]);
        all.extend([card_back(false), card_back(true)]);
        all.extend([Walrus::Calm, Walrus::Pleased, Walrus::Winking, Walrus::Surprised, Walrus::Thinking].map(walrus));
        all.extend((0..4).map(suit));
        all.push(walrus_face());
        all
    }

    /// Side by side from (520, 10), for `buddy::tests::art_sheet`.
    pub(crate) fn sheet() -> String {
        let (mut x, mut y, mut out) = (520.0, 10.0, String::new());
        for d in all() {
            let k = if d.size.x < 100.0 { 1.7 } else { 1.0 };
            if x + d.size.x * k > 1290.0 {
                (x, y) = (520.0, y + 165.0);
            }
            out.push_str(&format!(r#"<g transform="translate({x} {y}) scale({k})">{}</g>"#, d.lines()));
            x += d.size.x * k + 14.0;
        }
        out
    }

    #[test]
    fn everything_draws() {
        let mut keys = std::collections::HashSet::new();
        for d in all() {
            assert!(keys.insert(d.key), "{} twice", d.key);
            let size = [d.size.x as u32, d.size.y as u32];
            let rgba = sprite::render([0.0, 0.0, d.size.x, d.size.y], &d.lines(), size).unwrap_or_else(|| panic!("{}: bad SVG", d.key));
            let lit = rgba.chunks(4).filter(|p| p[3] > 0).count();
            // Lights are a few small things over a whole igloo.
            let share = if d.size == LIGHTS { 200 } else { 60 };
            assert!(lit * share > rgba.len() / 4, "{}: {lit} pixels", d.key);
        }
    }

    #[test]
    fn worn_things_are_the_ones_with_a_place() {
        for item in Item::ALL {
            assert_eq!(item.is_worn(), wear_lines(*item).is_some(), "{item:?}");
        }
    }
}

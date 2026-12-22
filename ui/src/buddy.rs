//! Drawing the buddies and what belongs to them: the hatch's ice block, the
//! moods' props, the hats, the igloo they live beside and the Snow Run scene.
//! Everything is the approved boards' SVG (`buddy_art`, or the strings here).

use banada_core::buddy::{Buddy, Card, Feat, Glow, Species, Stage};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

use crate::{
    aura::paint_aura,
    buddy_art as art,
    sprite::{self, hex, Pose},
    tokens::*,
    Item,
};

// The boards' colours as SVG wants them (the same as the tokens).
const GROUND_HEX: &str = "#070b1f";
const CY: &str = "#7ff0ff";
const CO: &str = "#ff8a7a";
const MI: &str = "#5ef2c2";
const AM: &str = "#ffb36b";
const VI: &str = "#b49cff";
const WW: &str = "#fff3e0";

/// The room a buddy's 6 px glow needs around it.
const PAD: f32 = 20.0;

pub fn glow_color(glow: Glow) -> Color32 {
    match glow {
        Glow::Cyan => crate::pal::cyan(),
        Glow::Mint => crate::pal::mint(),
        Glow::Amber => crate::pal::amber(),
        Glow::Violet => crate::pal::violet(),
    }
}

/// Hats, earned by doing things. Never bought.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hat {
    Toque,
    Scarf,
    Goggles,
    Lantern,
    ChefHat,
    ExplorerCap,
    Visor,
}

impl Hat {
    pub const ALL: [Hat; 7] = [Hat::Toque, Hat::Scarf, Hat::Goggles, Hat::Lantern, Hat::ChefHat, Hat::ExplorerCap, Hat::Visor];

    pub fn label(self) -> &'static str {
        match self {
            Hat::Toque => "Toque",
            Hat::Scarf => "Scarf",
            Hat::Goggles => "Goggles",
            Hat::Lantern => "Lantern",
            Hat::ChefHat => "Chef hat",
            Hat::ExplorerCap => "Explorer cap",
            Hat::Visor => "Visor",
        }
    }

    /// The word used in files and in the lineup.
    pub fn word(self) -> &'static str {
        match self {
            Hat::Toque => "toque",
            Hat::Scarf => "scarf",
            Hat::Goggles => "goggles",
            Hat::Lantern => "lantern",
            Hat::ChefHat => "chef_hat",
            Hat::ExplorerCap => "explorer_cap",
            Hat::Visor => "visor",
        }
    }

    /// The achievement it comes with.
    pub fn feat(self) -> Feat {
        match self {
            Hat::Toque => Feat::Unpacked,
            Hat::Scarf => Feat::FullIgloo,
            Hat::Goggles => Feat::IceLegs,
            Hat::Lantern => Feat::NightWatch,
            Hat::ChefHat => Feat::OpenDoor,
            Hat::ExplorerCap => Feat::OutVisiting,
            Hat::Visor => Feat::CardShark,
        }
    }

    /// The hat an achievement comes with.
    pub fn of(feat: Feat) -> Option<Hat> {
        Hat::ALL.into_iter().find(|h| h.feat() == feat)
    }

    /// What it takes, as on the board.
    pub fn how(self) -> &'static str {
        self.feat().how()
    }

    fn art(self) -> &'static str {
        match self {
            Hat::Toque => art::TOQUE,
            Hat::Scarf => art::SCARF,
            Hat::Goggles => art::GOGGLES,
            Hat::Lantern => art::LAMP,
            Hat::ChefHat => art::CHEF_HAT,
            Hat::ExplorerCap => art::EXPLORER_CAP,
            Hat::Visor => art::VISOR,
        }
    }
}

/// A buddy as it looks today.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Dressed {
    pub buddy: Buddy,
    pub stage: Stage,
    pub hat: Option<Hat>,
    /// Something bought at the Snow Market. Friends don't see it.
    pub wear: Option<Item>,
    /// Starborn: drawn as its own constellation, an elder's size.
    pub night: bool,
    /// The crown of the hands of the day. No hat: it can't be put on, and
    /// only Home and the board show it.
    pub crown: bool,
    /// With `crown`: it is Game Night's, with a star on top.
    pub star: bool,
}

impl Dressed {
    /// Grown up, no hat: how it is shown on the drop.
    pub fn plain(buddy: Buddy) -> Self {
        Dressed { buddy, stage: Stage::Grown, hat: None, wear: None, night: false, crown: false, star: false }
    }

    /// A friend's, from the lineup.
    pub fn from_card(card: &Card) -> Self {
        let stage = card.stage();
        // A hat from a newer Banada is left off.
        let hat = card.hat.as_deref().and_then(|h| Hat::ALL.into_iter().find(|hat| hat.word() == h));
        Dressed { buddy: card.buddy, stage, hat: hat.filter(|_| stage > Stage::Hatchling), wear: None, night: card.night.is_some(), crown: false, star: false }
    }

    /// Its size next to a grown one (the "Growing up" board: 56, 84, 116, 132).
    pub fn relative_size(&self) -> f32 {
        match if self.night { Stage::Elder } else { self.stage } {
            // A touch bigger than the board's 56, to stay readable on Home.
            Stage::Hatchling => 0.58,
            Stage::Fledgling => 84.0 / 116.0,
            Stage::Grown => 1.0,
            Stage::Elder => 132.0 / 116.0,
        }
    }

    /// What people read for its age: "Grown fox", "Elder fox", "Starborn fox".
    pub fn age_name(&self) -> String {
        let species = self.buddy.species;
        if self.night {
            Stage::Elder.name(species).replacen("Elder", "Starborn", 1)
        } else {
            self.stage.name(species).to_owned()
        }
    }
}

/// Where a hat sits: a point of the 44 x 44 hat drawing, where that goes on
/// the 120 x 120 buddy, and how big.
fn hat_place(species: Species, hat: Hat) -> ((f32, f32), (f32, f32), f32) {
    use Species::*;
    match hat {
        // The middle of its brim, on the top of the head.
        Hat::Toque | Hat::ChefHat | Hat::ExplorerCap => {
            let (x, y, s) = match species {
                Puffin => (61.0, 29.0, 0.80),
                Fox => (60.0, 41.0, 0.66),
                Seal => (74.0, 34.0, 0.84),
                Owl => (60.0, 34.0, 0.92),
                Narwhal => (62.0, 49.0, 0.84),
                Penguin => (60.0, 27.0, 0.92),
                Bear => (60.0, 31.0, 0.84),
                Hare => (60.0, 49.0, 0.74),
                Reindeer => (60.0, 44.0, 0.70),
                Lynx => (60.0, 42.0, 0.66),
                Otter => (60.0, 31.0, 0.74),
                Crab => (60.0, 37.0, 0.66),
                // Out of the Ice: on the block it is still in.
                _ => (60.0, 30.0, 0.90),
            };
            // The cap's brim is a little higher in its drawing.
            ((22.0, if hat == Hat::ExplorerCap { 31.0 } else { 33.0 }), (x, y), s)
        }
        // The middle of the band, on the neck.
        Hat::Scarf => {
            let (x, y, s) = match species {
                Puffin => (58.0, 57.0, 1.00),
                Fox => (60.0, 80.0, 0.84),
                Seal => (72.0, 65.0, 0.96),
                Owl => (60.0, 73.0, 1.50),
                Narwhal => (62.0, 80.0, 1.15),
                Penguin => (60.0, 62.0, 1.50),
                Bear => (60.0, 74.0, 1.12),
                Hare => (60.0, 80.0, 0.90),
                Reindeer => (60.0, 83.0, 0.84),
                Lynx => (60.0, 80.0, 0.84),
                Otter => (60.0, 64.0, 0.86),
                Crab => (60.0, 88.0, 1.20),
                _ => (60.0, 78.0, 1.40),
            };
            ((22.0, 21.0), (x, y), s)
        }
        // Between the two glasses, on the eyes.
        Hat::Goggles => {
            let (x, y, s) = match species {
                Puffin => (62.0, 38.0, 0.72),
                Fox => (60.0, 52.0, 1.05),
                Seal => (74.0, 43.0, 0.72),
                Owl => (60.0, 50.0, 1.22),
                Narwhal => (80.0, 64.0, 0.72),
                Penguin => (60.0, 40.0, 1.00),
                Bear => (60.0, 44.0, 1.08),
                Hare => (60.0, 59.0, 0.90),
                Reindeer => (60.0, 58.0, 1.00),
                Lynx => (60.0, 52.0, 1.05),
                Otter => (60.0, 41.0, 0.90),
                Crab => (60.0, 41.0, 0.90),
                _ => (60.0, 58.0, 1.00),
            };
            ((22.0, 22.0), (x, y), s)
        }
        // Where the band meets the brim, on the forehead, the brim clear of
        // the eyes.
        Hat::Visor => {
            let (x, y, s) = match species {
                Puffin => (61.0, 25.0, 0.74),
                Fox => (60.0, 37.0, 0.82),
                Seal => (74.0, 29.0, 0.76),
                Owl => (60.0, 28.0, 0.96),
                Narwhal => (78.0, 50.0, 0.68),
                Penguin => (60.0, 25.0, 0.88),
                Bear => (60.0, 28.0, 0.94),
                Hare => (60.0, 45.0, 0.80),
                Reindeer => (60.0, 43.0, 0.82),
                Lynx => (60.0, 37.0, 0.82),
                Otter => (60.0, 27.0, 0.74),
                Crab => (60.0, 26.0, 0.80),
                _ => (60.0, 26.0, 0.90),
            };
            ((22.0, 22.0), (x, y), s)
        }
        // Held at its side, standing on the ground, clear of tail and legs.
        Hat::Lantern => {
            let x = match species {
                Narwhal => 30.0,
                Otter => 24.0,
                Crab => 110.0,
                _ => 102.0,
            };
            ((22.0, 36.0), (x, 104.0), 0.72)
        }
    }
}

/// The place of something from the market, as the hat that sits there.
fn wear_place(species: Species, item: Item) -> ((f32, f32), (f32, f32), f32) {
    match item {
        Item::AuroraScarf => hat_place(species, Hat::Scarf),
        Item::BowTie => {
            let (_, at, s) = hat_place(species, Hat::Scarf);
            ((22.0, 20.0), at, s * 0.62)
        }
        Item::SnowShades => {
            let ((x, _), at, s) = hat_place(species, Hat::Goggles);
            ((x, 21.0), at, s)
        }
        // The band over the top of the head, the muffs beside it.
        _ => {
            use Species::*;
            let (x, y, s) = match species {
                Puffin => (61.0, 22.0, 0.94),
                Fox => (60.0, 33.0, 1.30),
                Seal => (74.0, 27.0, 1.04),
                Owl => (60.0, 26.0, 1.56),
                Narwhal => (70.0, 44.0, 0.80),
                Penguin => (60.0, 18.0, 1.56),
                Bear => (60.0, 23.0, 1.46),
                Hare => (60.0, 43.0, 1.18),
                Reindeer => (60.0, 36.0, 1.24),
                Lynx => (60.0, 34.0, 1.30),
                Otter => (60.0, 23.0, 1.20),
                Crab => (60.0, 33.0, 1.10),
                _ => (60.0, 24.0, 1.40),
            };
            ((22.0, 6.0), (x, y), s)
        }
    }
}

/// Where the crown's lowest line goes on the 120 x 120 buddy: above whatever
/// is on its head (ears, antlers, a hat, earmuffs).
fn crown_place(d: &Dressed) -> (f32, f32) {
    use Species::*;
    // The head's middle, and the top of the bare animal there.
    let (x, bare) = match d.buddy.species {
        Puffin => (61.0, 24.0),
        Fox => (60.0, 20.0),
        Seal => (74.0, 29.0),
        Owl => (60.0, 22.0),
        Narwhal => (62.0, 48.0),
        Penguin => (60.0, 22.0),
        Bear => (60.0, 20.0),
        Hare => (60.0, 10.0),
        Reindeer => (60.0, 12.0),
        Lynx => (60.0, 14.0),
        Otter => (60.0, 26.0),
        Crab => (60.0, 30.0),
        _ => (60.0, 22.0),
    };
    // How far the hat or earmuffs reach up from where they sit.
    let above = |((_, hy), (_, y), s): ((f32, f32), (f32, f32), f32), top: f32| y - (hy - top) * s;
    let hat = d.hat.and_then(|hat| {
        let top = match hat {
            Hat::Toque => 2.0,
            Hat::ChefHat => 7.0,
            Hat::ExplorerCap => 5.0,
            Hat::Visor => 14.0,
            Hat::Scarf | Hat::Goggles | Hat::Lantern => return None,
        };
        Some(above(hat_place(d.buddy.species, hat), top))
    });
    let muffs = (d.wear == Some(Item::Earmuffs)).then(|| above(wear_place(d.buddy.species, Item::Earmuffs), 4.0));
    let top = [hat, muffs].into_iter().flatten().fold(bare, f32::min);
    (x, top - 4.0)
}

/// The crown: its band's underside at 0, 0.
const CROWN: &str = r##"<path d="M-12 -6 L-14 -20 L-6 -14 L0 -23 L6 -14 L14 -20 L12 -6 Z"/><path d="M-12 0 H12" fill="none"/>"##;

/// Where its eyes are on the drawing (0 to 1), and how far they reach.
pub fn eyes(d: &Dressed) -> (Vec2, f32) {
    let (_, (x, y), s) = hat_place(d.buddy.species, Hat::Goggles);
    (vec2(x, y) / 120.0, s * 40.0 / 120.0)
}

/// Only one of these two fits: they sit in the same place.
pub fn same_spot(hat: Hat, item: Item) -> bool {
    matches!(
        (hat, item),
        (Hat::Scarf, Item::AuroraScarf | Item::BowTie)
            | (Hat::Goggles, Item::SnowShades)
            | (Hat::Visor, Item::SnowShades | Item::Earmuffs)
            | (Hat::Toque | Hat::ChefHat | Hat::ExplorerCap, Item::Earmuffs)
    )
}

/// The stroke for a buddy shown `points` wide, in its own units: the
/// boards draw it thicker when small so it stays readable.
fn stroke_width(points: f32) -> f32 {
    (2.2 * 90.0 / points).clamp(2.2, 5.0)
}

/// The dotted look's colours, from the top left of the drawing to the bottom
/// right.
fn sky_colours() -> String {
    let stops: String = [(0.0, crate::pal::cyan()), (0.34, crate::pal::warm_white()), (0.67, crate::pal::mint()), (1.0, crate::pal::violet())]
        .map(|(at, c)| format!(r#"<stop offset="{at}" stop-color="{}"/>"#, hex(c)))
        .concat();
    format!(r#"<defs><linearGradient id="sky" gradientUnits="userSpaceOnUse" x1="22" y1="18" x2="100" y2="108">{stops}</linearGradient></defs>"#)
}

/// The same shapes with their lines as round dots. Still filled with the
/// ground, so later shapes hide the dots behind them; eyes stay solid.
fn dotted(species: Species, sw: f32) -> String {
    // Dots 3 across and 5.2 apart at full size; bigger and closer when shown
    // small, so the shape still reads.
    let dot = 3.0 + (sw - 2.2) * 1.6;
    let apart = 5.2 + (sw - 2.2) * 1.8;
    let fine = format!(r#"stroke-width="{:.2}" stroke-dasharray="0.1 {:.2}""#, dot * 0.62, apart * 0.66);
    let shapes = art::species(species)
        .replace(r#"fill="currentColor""#, &format!(r#"fill="{}""#, hex(crate::pal::warm_white())))
        .replace("currentColor", "url(#sky)")
        .replace(r#""ACC""#, r#""url(#sky)""#)
        .replace(r#"stroke-width="1.4""#, &fine)
        .replace(r#"stroke-width="1.6""#, &fine)
        .replace(r#" stroke-width="2.8""#, "");
    format!(
        r##"{}<g fill="{GROUND_HEX}" stroke="url(#sky)" stroke-width="{dot:.2}" stroke-dasharray="0.1 {apart:.2}" stroke-linecap="round" stroke-linejoin="round">{shapes}</g>"##,
        sky_colours()
    )
}

/// The buddy's shapes, coloured.
fn body(d: &Dressed, sw: f32) -> String {
    let glow = hex(glow_color(d.buddy.glow));
    let accent = hex(glow_color(d.buddy.accent));
    // A hatchling has one colour only.
    let second = if d.stage == Stage::Hatchling { &glow } else { &accent };
    let shapes = art::species(d.buddy.species).replace("ACC", second);
    let line = &glow;
    let shapes = shapes.replace("currentColor", line);
    let mut out = if d.night {
        dotted(d.buddy.species, sw)
    } else {
        format!(r##"<g fill="{GROUND_HEX}" stroke="{line}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-linejoin="round">{shapes}</g>"##)
    };
    if let Some(hat) = d.hat {
        let ((hx, hy), (x, y), s) = hat_place(d.buddy.species, hat);
        let fill = if hat == Hat::Goggles { "none" } else { GROUND_HEX };
        // The eyeshade lets a little light through, green as at any table.
        let tint = if hat == Hat::Visor { format!(r##"<path d="{}" fill="{MI}" fill-opacity=".3" stroke="none"/>"##, art::VISOR_BRIM) } else { String::new() };
        out.push_str(&format!(
            r##"<g transform="translate({x} {y}) scale({s}) translate(-{hx} -{hy})" fill="{fill}" stroke="{AM}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round">{}{tint}</g>"##,
            sw / s,
            hat.art()
        ));
    }
    if let Some((item, (color, lines))) = d.wear.and_then(|i| Some((i, crate::igloo_art::wear_lines(i)?))) {
        let ((hx, hy), (x, y), s) = wear_place(d.buddy.species, item);
        out.push_str(&format!(
            r##"<g transform="translate({x} {y}) scale({s}) translate(-{hx} -{hy})" fill="{GROUND_HEX}" stroke="{}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round">{lines}</g>"##,
            hex(color),
            sw / s,
        ));
    }
    if d.crown {
        let (x, y) = crown_place(d);
        out.push_str(&format!(
            r##"<g transform="translate({x} {y}) scale({CROWN_SCALE})" fill="{GROUND_HEX}" stroke="{AM}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round">{CROWN}</g>"##,
            sw / CROWN_SCALE,
        ));
        if d.star {
            out.push_str(&format!(
                r##"<g transform="translate({x} {y}) scale({CROWN_SCALE})" fill="{AM}" stroke="{AM}" stroke-width="{:.2}" stroke-linejoin="round"><path d="M0 -38 L2.4 -32 L8.5 -31.5 L3.8 -27.6 L5.3 -21.8 L0 -25 L-5.3 -21.8 L-3.8 -27.6 L-8.5 -31.5 L-2.4 -32 Z"/></g>"##,
                sw / CROWN_SCALE / 2.0,
            ));
        }
    }
    out
}

const CROWN_SCALE: f32 = 0.9;

/// The buddy as SVG, `size` units square with its top left at (`x`, `y`), for a
/// picture that egui doesn't paint (the postcard). Without its aura.
pub fn svg(d: &Dressed, x: f32, y: f32, size: f32) -> String {
    let around = if d.night { format!("{}{}{}", ribbon(), stars(0), stars(1)) } else { String::new() };
    format!(r#"<g transform="translate({x} {y}) scale({})">{around}{}</g>"#, size / 120.0, body(d, stroke_width(size)))
}

fn key(d: &Dressed) -> String {
    let b = &d.buddy;
    let one_colour = d.stage == Stage::Hatchling;
    format!("{}/{}/{}/{one_colour}/{:?}/{:?}/{}/{}{}", b.species.word(), b.glow.word(), b.accent.word(), d.hat, d.wear, d.night, d.crown, d.star)
}

/// A little star: its middle, reach, and where its line goes.
type Star = (f32, f32, f32, Option<[f32; 4]>);

/// Half of the little stars around a Starborn buddy (two halves, so they can
/// twinkle in turn), each with its faint line towards it.
fn stars(half: usize) -> String {
    const STARS: [[Star; 3]; 2] = [
        [(8.0, 34.0, 6.5, Some([16.0, 37.0, 32.0, 44.0])), (115.0, 72.0, 3.8, Some([108.0, 72.0, 94.0, 72.0])), (103.0, 110.0, 2.8, None)],
        [(111.0, 26.0, 5.8, Some([104.0, 30.0, 90.0, 37.0])), (-1.0, 66.0, 3.8, Some([5.0, 67.0, 17.0, 68.0])), (17.0, 110.0, 2.0, None)],
    ];
    let light = hex(crate::pal::warm_white());
    STARS[half]
        .iter()
        .map(|&(x, y, r, line)| {
            let line = line.map_or_else(String::new, |[a, b, c, d]| {
                format!(r#"<path d="M{a} {b} L{c} {d}" fill="none" stroke="{light}" stroke-width="0.9" stroke-linecap="round" opacity=".32"/>"#)
            });
            let (l, t, right, under) = (x - r, y - r, x + r, y + r);
            format!(r#"{line}<path d="M{x} {t} Q{x} {y} {right} {y} Q{x} {y} {x} {under} Q{x} {y} {l} {y} Q{x} {y} {x} {t} Z" fill="{light}"/>"#)
        })
        .collect()
}

/// The one ribbon of northern light above its head.
fn ribbon() -> String {
    let line = |down: f32, color: Color32, opacity: f32| {
        format!(
            r#"<path transform="translate(0 {down})" d="M-4 6 C14 -10 34 -12 56 -2 S96 8 124 -16" fill="none" stroke="{}" stroke-width="1.8" stroke-linecap="round" opacity="{opacity}"/>"#,
            hex(color)
        )
    };
    format!("{}{}", line(0.0, crate::pal::mint(), 0.6), line(8.0, crate::pal::violet(), 0.45))
}

/// What goes around a Starborn buddy, behind it. `time` makes the stars
/// twinkle, very slowly; `alpha` fades all of it, and `sweep` (0 to 1) is how
/// far across the ribbon has come.
fn paint_around(painter: &Painter, rect: Rect, pose: Pose, time: Option<f64>, alpha: f32, sweep: f32) {
    let view = [0.0, 0.0, 120.0, 120.0];
    let pad = rect.width() * 0.3;
    let around = Pose { flip: false, alpha: pose.alpha * alpha, ..pose };
    if sweep > 0.0 {
        let outer = rect.expand(pad);
        let shown = painter.with_clip_rect(outer.with_max_x(outer.left() + outer.width() * sweep.min(1.0)).intersect(painter.clip_rect()));
        sprite::paint(&shown, "night-ribbon", view, pad, rect, around, |f| f.glow(3.0, crate::pal::mint(), &ribbon()));
    }
    for (half, key) in ["night-stars-0", "night-stars-1"].into_iter().enumerate() {
        let light = time.map_or(1.0, |t| 0.78 + 0.22 * ((t * 0.9) as f32 + half as f32 * std::f32::consts::PI).sin());
        let pose = Pose { alpha: around.alpha * light, ..around };
        sprite::paint(painter, key, view, pad, rect, pose, |f| f.glow(3.0, crate::pal::warm_white(), &stars(half)));
    }
}

/// Draw the buddy `size` points square, standing on `foot` (the middle of
/// its bottom edge). Without its aura, and of its stage only the colours
/// show: see `paint_stage`.
pub fn paint_buddy(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose) {
    if d.night {
        paint_around(painter, square(foot, size), pose, None, 1.0, 1.0);
    }
    paint_body(painter, d, foot, size, pose);
}

fn square(foot: Pos2, size: f32) -> Rect {
    Rect::from_min_size(pos2(foot.x - size / 2.0, foot.y - size), Vec2::splat(size))
}

fn paint_body(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose) {
    let rect = square(foot, size);
    if crate::buddy3d::paint(painter, d, rect, pose) {
        return;
    }
    let (color, blur) = if d.night { (crate::pal::warm_white(), 4.0) } else { (glow_color(d.buddy.glow), 6.0) };
    let sw = stroke_width(size);
    let view = [0.0, 0.0, 120.0, 120.0];
    sprite::paint(painter, &key(d), view, PAD, rect, pose, |f| f.glow(blur, color, &body(d, sw)));
}

/// How far above its drawing's bottom edge its feet are, for a buddy of
/// `size`.
pub fn feet(d: &Dressed, size: f32) -> f32 {
    let feet = match d.buddy.species {
        Species::Seal | Species::Narwhal => 97.0,
        Species::Owl | Species::Penguin => 106.0,
        Species::Crab => 110.0,
        _ => 104.0,
    };
    size * (120.0 - feet) / 120.0
}

/// The buddy in its aura (an elder's is brighter). `size` is a grown one's; younger ones come out smaller. `time` moves
/// the aura, `None` keeps it still.
pub fn paint_stage(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose, time: Option<f64>) {
    let own = size * d.relative_size();
    if let Some(aura) = &d.buddy.aura {
        paint_aura(painter, aura, foot, own, pose.alpha, time, d.stage == Stage::Elder || d.night);
    }
    if d.night {
        paint_around(painter, square(foot, own), pose, time, 1.0, 1.0);
    }
    paint_body(painter, d, foot, own, pose);
}

/// The change into a Starborn, `t` from 0 to 1: the solid line fades while
/// the dots and stars come in, then the ribbon sweeps across once. `size` as
/// for `paint_stage`.
pub fn paint_reveal(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose, time: Option<f64>, t: f32) {
    let after = Dressed { night: true, ..*d };
    let own = size * after.relative_size();
    if let Some(aura) = &d.buddy.aura {
        paint_aura(painter, aura, foot, own, pose.alpha, time, true);
    }
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let fade = ease((t - 0.08) / 0.5);
    paint_around(painter, square(foot, own), pose, time, fade, ease((t - 0.45) / 0.45));
    let before = Dressed { night: false, ..*d };
    paint_body(painter, &before, foot, own, Pose { alpha: pose.alpha * (1.0 - fade), ..pose });
    paint_body(painter, &after, foot, own, Pose { alpha: pose.alpha * fade, ..pose });
}

/// The hatch's ice block after `taps` taps (0 to 3): it cracks further and
/// glows warmer each time.
pub fn paint_ice(painter: &Painter, rect: Rect, taps: u8, pose: Pose) {
    let taps = taps.min(3);
    let pad = 30.0;
    sprite::paint(painter, &format!("ice{taps}"), [0.0, 0.0, 100.0, 100.0], pad, rect, pose, |f| {
        let color = crate::pal::cyan().lerp_to_gamma(crate::pal::amber(), f32::from(taps) * 0.25);
        let cracks = match taps {
            0 => "",
            1 => r##"<path d="M50 14 L44 34 L56 46"/>"##,
            2 => r##"<path d="M50 14 L44 34 L56 46 L48 62 L58 78"/><path d="M56 46 L72 52"/>"##,
            _ => r##"<path d="M50 14 L44 34 L56 46 L48 62 L58 78"/><path d="M56 46 L72 52 L80 44 M44 34 L28 38 M48 62 L32 66 L26 58"/>"##,
        };
        let c = hex(color);
        let ice = format!(
            r##"<g fill="none" stroke="{c}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"><path d="M50 8 L86 28 V72 L50 92 L14 72 V28 Z"/><path d="M14 28 L50 48 L86 28 M50 48 V92" opacity=".5"/><g stroke="{AM}" stroke-width="2">{cracks}</g></g>"##
        );
        f.glow(6.0 + 1.5 * f32::from(taps), color, &ice)
    });
}

/// The rays and ring around the drop (300 x 300), `lit` 0 to 1.
pub fn paint_rays(painter: &Painter, rect: Rect, color: Color32, lit: f32) {
    let c = hex(color);
    sprite::paint(painter, &format!("rays{c}"), [0.0, 0.0, 300.0, 300.0], 2.0, rect, Pose { alpha: lit, ..Pose::default() }, |_| {
        let rays: String = (0..12)
            .map(|a| {
                let (s, k) = (a as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                let at = |r: f32| format!("{:.0} {:.0}", 150.0 + r * k, 150.0 + r * s);
                format!(r#"<path d="M{} L{}"/>"#, at(118.0), at(140.0))
            })
            .collect();
        format!(r##"<g fill="none" stroke="{c}" stroke-width="2" stroke-linecap="round" opacity=".55">{rays}</g><circle cx="150" cy="150" r="104" fill="none" stroke="{c}" stroke-width="1" opacity=".35"/>"##)
    });
}

/// The drawing's box, its ground, and the Sleepy Bear dome's middle and radius.
const BEAR_VIEW: [f32; 4] = [-12.0, 0.0, 404.0, 190.0];
pub(crate) const BEAR_CX: f32 = 190.0;
pub(crate) const BEAR_GROUND: f32 = 183.0;
pub(crate) const BEAR_R: f32 = 156.0;

/// The player's igloo, a Sleepy Bear, on its violet ground line (404 x 190):
/// round ears, a snow cap, and the door in the middle as its muzzle, the
/// nose its one coral thing. Awake while a friend is here.
pub fn paint_igloo(painter: &Painter, rect: Rect, awake: bool) {
    // The dome is filled with the ground, which the themes don't share.
    let ground = hex(look().ground);
    sprite::paint(painter, &format!("bear-igloo{awake}{ground}"), BEAR_VIEW, 26.0, rect, Pose::default(), |f| {
        neon(f.unit, &bear(awake, &ground))
    });
}

/// The sleeping bear's "Z z", over its right ear. `rect` as for `paint_igloo`.
pub fn paint_snooze(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "bear-snooze", BEAR_VIEW, 26.0, rect, Pose::default(), |f| {
        neon(f.unit, &format!(r##"<path d="M348 6 h22 l-22 22 h22 M376 38 h14 l-14 14 h14" fill="none" stroke="{MI}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>"##))
    });
}

/// The aurora that comes out while friends are here (640 x 70).
pub fn paint_aurora(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "home-aurora", [0.0, 0.0, 640.0, 70.0], 16.0, rect, Pose::default(), |f| {
        neon(f.unit, &format!(r##"<g fill="none" stroke="{MI}" stroke-linecap="round"><path d="M40 37 C115 9 175 54 265 29 S430 4 595 39" stroke-width="2.4" opacity=".85"/><path d="M85 53 C160 31 220 64 302 45 S445 27 550 55" stroke-width="1.6" opacity=".45"/></g>"##))
    });
}

/// A friend's little igloo (84 x 44, standing on the bottom edge), its door
/// in their buddy's glow.
pub fn paint_little_igloo(painter: &Painter, rect: Rect, door: Color32) {
    let (door, ground) = (hex(door), hex(look().ground));
    sprite::paint(painter, &format!("little-igloo{door}{ground}"), [0.0, 0.0, 84.0, 44.0], 12.0, rect, Pose::default(), |f| {
        neon(f.unit, &little_igloo(&door, &ground))
    });
}

fn little_igloo(door: &str, ground: &str) -> String {
    format!(
        r##"<g stroke-linecap="round" stroke-linejoin="round"><path d="M2 44 A40 40 0 0 1 82 44" fill="{ground}" stroke="{CY}" stroke-width="2.2"/><path d="M9 23 H75 M42 5 V23 M22 23 V44 M62 23 V44" fill="none" stroke="{CY}" stroke-width="1.2" opacity=".45"/><path d="M31 44 V29 A11 11 0 0 1 53 29 V44" fill="{ground}" stroke="{door}" stroke-width="2.2"/></g>"##
    )
}

/// Each line with a glow of its own colour around it (one blur of the whole
/// drawing, laid under it).
pub(crate) fn neon(unit: f32, inner: &str) -> String {
    if crate::look().glow <= 0.0 {
        return inner.to_owned();
    }
    format!(
        r##"<filter id="neon" filterUnits="userSpaceOnUse" x="-60" y="-60" width="760" height="320" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{}" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter><g filter="url(#neon)">{inner}</g>"##,
        3.5 * unit
    )
}

/// The big igloo's lines. Sizes are the approved drawing's, for a dome of
/// radius 172, scaled.
fn bear(awake: bool, ground: &str) -> String {
    let (cx, g, r) = (BEAR_CX, BEAR_GROUND, BEAR_R);
    let k = r / 172.0;
    let x = |v: f32| cx + v * k;
    let y = |v: f32| g - v * k;
    // Half the dome's width at this height above the ground.
    let half = |h: f32| (r * r - h * h).max(0.0).sqrt();

    // Bricks on the upper part only, above the eyes.
    let rows = [94.0 * k, 134.0 * k];
    let mut bricks = String::new();
    for h in rows {
        let w = half(h) - 1.0;
        bricks.push_str(&format!("M{} {} H{} ", cx - w, g - h, cx + w));
    }
    for (bottom, top, step, shift) in [(rows[0], rows[1], 61.0 * k, 0.5), (rows[1], r, 56.0 * k, 0.0)] {
        let w = half(bottom) - 1.0;
        let mut at = -(w / step).floor() * step - shift * step;
        while at < w {
            let top = top.min(half(at.abs()) - 1.0);
            if at.abs() < w - 8.0 && top > bottom + 4.0 {
                bricks.push_str(&format!("M{} {} V{} ", cx + at, g - bottom, g - top));
            }
            at += step;
        }
    }

    let ears = format!(
        "M{} {} A{e} {e} 0 1 1 {} {} M{} {} A{e} {e} 0 1 1 {} {}",
        x(-150.0), y(118.0), x(-82.0), y(170.0), x(82.0), y(170.0), x(150.0), y(118.0),
        e = 44.0 * k
    );
    let cap: String = [
        ('M', vec![(-78.0, 150.0)]),
        ('C', vec![(-50.0, 178.0), (50.0, 178.0), (78.0, 150.0)]),
        ('C', vec![(62.0, 136.0), (48.0, 150.0), (34.0, 138.0)]),
        ('C', vec![(18.0, 150.0), (6.0, 134.0), (-8.0, 142.0)]),
        ('C', vec![(-24.0, 130.0), (-40.0, 150.0), (-54.0, 138.0)]),
        ('C', vec![(-64.0, 148.0), (-70.0, 142.0), (-78.0, 150.0)]),
    ]
    .into_iter()
    .map(|(command, points)| {
        let points: String = points.iter().map(|(a, b)| format!("{} {} ", x(*a), y(*b))).collect();
        format!("{command}{points}")
    })
    .collect();
    let eyes = if awake {
        [-68.0, 68.0].map(|a| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="{WW}"/>"##, x(a), y(80.0), 7.0 * k)).concat()
    } else {
        format!(
            r##"<path d="M{} {} Q{} {} {} {} M{} {} Q{} {} {} {}" fill="none" stroke="{WW}" stroke-width="3"/>"##,
            x(-92.0), y(86.0), x(-68.0), y(68.0), x(-44.0), y(86.0), x(44.0), y(86.0), x(68.0), y(68.0), x(92.0), y(86.0)
        )
    };
    let (left, right, spring, arch) = (x(-52.0), x(52.0), y(30.0), 52.0 * k);
    let smile = if awake { 8.0 } else { 12.0 };
    format!(
        r##"<g stroke-linecap="round" stroke-linejoin="round"><path d="{ears}" fill="none" stroke="{CY}" stroke-width="3"/><path d="M{dl} {g} A{r} {r} 0 0 1 {dr} {g} Z" fill="{ground}"/><path d="{bricks}" fill="none" stroke="{CY}" stroke-width="1.4" opacity=".5"/><path d="M{dl} {g} A{r} {r} 0 0 1 {dr} {g}" fill="none" stroke="{CY}" stroke-width="3"/><path d="{cap}Z" fill="{WW}" fill-opacity=".12" stroke="{WW}" stroke-width="2.4"/>{eyes}<path d="M{left} {g} V{spring} A{arch} {arch} 0 0 1 {right} {spring} V{g}" fill="{ground}" stroke="{WW}" stroke-width="2.6"/><ellipse cx="{cx}" cy="{ny}" rx="{nx}" ry="{nh}" fill="{CO}"/><path d="M{cx} {m0} V{m1} M{s0} {s} Q{cx} {sq} {s1} {s}" fill="none" stroke="{WW}" stroke-width="2.2"/><path d="M-10 {line} H390" stroke="{VI}" stroke-width="3"/></g>"##,
        dl = cx - r,
        dr = cx + r,
        ny = y(50.0),
        nx = 17.0 * k,
        nh = 12.0 * k,
        m0 = y(38.0),
        m1 = y(26.0),
        s0 = x(-14.0),
        s1 = x(14.0),
        s = y(22.0),
        sq = y(smile),
        line = g,
    )
}

/// The parcel it carries while an update waits (40 x 40).
pub fn paint_parcel(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "parcel", [0.0, 0.0, 40.0, 40.0], 16.0, rect, Pose::default(), |f| {
        f.glow(5.0, crate::pal::amber(), &format!(r##"<g fill="{GROUND_HEX}" stroke="{AM}" stroke-width="2" stroke-linejoin="round"><rect x="6" y="12" width="28" height="22"/><path d="M6 20 H34 M20 12 V34"/></g>"##))
    });
}

/// The wrapped parcel by the door on Home, for Banada Wrapped.
pub fn paint_gift(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "gift", [0.0, 0.0, 60.0, 60.0], 20.0, rect, Pose::default(), |f| {
        f.glow(5.0, crate::pal::coral(), &format!(r##"<g fill="{GROUND_HEX}" stroke="{CO}" stroke-width="2.2" stroke-linejoin="round"><rect x="7" y="20" width="46" height="36"/><path d="M30 20 V56 M7 36 H53"/><path d="M30 20 Q17 2 11 14 Q15 22 30 20 Q45 22 49 14 Q43 2 30 20"/></g>"##))
    });
}

/// The round "Founding friend, winter 2026" stamp, the same for everyone.
pub fn paint_stamp(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "founding", [0.0, 0.0, 170.0, 170.0], 14.0, rect, Pose::default(), |f| {
        f.glow(4.0, crate::pal::amber(), &format!(r##"<g fill="none" stroke="{AM}" stroke-width="2"><circle cx="85" cy="85" r="78"/><circle cx="85" cy="85" r="49" stroke-dasharray="3 5"/><path d="M61 101 Q61 62 85 62 Q109 62 109 101 Z M78 101 V91 Q78 84 85 84 Q92 84 92 91 V101 M55 101 H115"/></g><path id="top" d="M22 85 A63 63 0 0 1 148 85" fill="none"/><path id="bottom" d="M13 85 A72 72 0 0 0 157 85" fill="none"/><g font-family="DM Mono" font-size="12" letter-spacing="2.5" fill="{AM}" text-anchor="middle"><text><textPath href="#top" startOffset="50%">FOUNDING FRIEND</textPath></text><text><textPath href="#bottom" startOffset="50%">WINTER 2026</textPath></text></g>"##))
    });
}

/// The lantern it holds while the server sleeps (34 x 48).
pub fn paint_lantern(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "lantern", [0.0, 0.0, 34.0, 48.0], 24.0, rect, Pose::default(), |f| {
        f.glow(8.0, crate::pal::amber(), &format!(r##"<g fill="none" stroke="{AM}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14 Q17 0 25 14"/><rect x="7" y="14" width="20" height="26"/><path d="M17 22 Q12 30 17 34 Q22 30 17 22"/><path d="M5 40 H29"/></g>"##))
    });
}

/// A music note `tall` points high around `at`: one, or (`pair`) two tied together.
pub fn paint_note(painter: &Painter, at: Pos2, tall: f32, pair: bool, color: Color32, pose: Pose) {
    let (w, lines) = if pair {
        (34.0, r##"<ellipse cx="8" cy="26" rx="5" ry="3.8" transform="rotate(-20 8 26)"/><ellipse cx="25" cy="23" rx="5" ry="3.8" transform="rotate(-20 25 23)"/><path d="M12.7 24.5 V7 L29.7 4 V21.5 M12.7 12 L29.7 9" fill="none"/>"##)
    } else {
        (24.0, r##"<ellipse cx="8" cy="26" rx="5" ry="3.8" transform="rotate(-20 8 26)"/><path d="M12.7 24.5 V3 Q13.5 9 18 11 Q21 13 18.5 18" fill="none"/>"##)
    };
    let rect = Rect::from_center_size(at, vec2(w, 32.0) * tall / 32.0);
    let c = hex(color);
    sprite::paint(painter, &format!("note{pair}{c}"), [0.0, 0.0, w, 32.0], 13.0, rect, pose, |f| {
        let width = 1.8 * f.unit;
        f.glow(4.0, color, &format!(r##"<g fill="{GROUND_HEX}" stroke="{c}" stroke-width="{width:.2}" stroke-linecap="round" stroke-linejoin="round">{lines}</g>"##))
    });
}

/// A hat on its own, for the list of hats; dim until earned.
pub fn paint_hat(painter: &Painter, rect: Rect, hat: Hat, earned: bool) {
    paint_feat(painter, rect, hat.feat(), earned);
}

/// An achievement's drawing (its hat, if it comes with one); dim until earned.
pub fn paint_feat(painter: &Painter, rect: Rect, feat: Feat, earned: bool) {
    let lines = Hat::of(feat).map_or_else(|| art::feat(feat), Hat::art);
    let color = if earned { crate::pal::amber() } else { crate::pal::muted() };
    let pose = Pose { alpha: if earned { 1.0 } else { 0.5 }, ..Pose::default() };
    sprite::paint(painter, &format!("feat{feat:?}{earned}"), [0.0, 0.0, 44.0, 44.0], 16.0, rect, pose, |f| {
        let lines = format!(
            r##"<g fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</g>"##,
            hex(color),
            lines
        );
        if earned { f.glow(5.0, color, &lines) } else { lines }
    });
}

/// The tray icon: the buddy's head, with an amber dot when it holds
/// something for you. Plain (not premultiplied) RGBA, `size` pixels square.
pub fn tray_icon(d: &Dressed, holding: bool, size: u32) -> Option<Vec<u8>> {
    let (x, y, w) = match d.buddy.species {
        Species::Puffin => (40.0, 10.0, 62.0),
        Species::Fox => (28.0, 18.0, 64.0),
        Species::Seal => (46.0, 18.0, 56.0),
        Species::Owl => (28.0, 24.0, 64.0),
        Species::Narwhal => (56.0, 28.0, 62.0),
        Species::Penguin => (30.0, 14.0, 60.0),
        Species::Bear => (30.0, 16.0, 60.0),
        Species::Hare => (24.0, 8.0, 74.0),
        Species::Reindeer => (23.0, 11.0, 74.0),
        Species::Lynx => (25.0, 9.0, 70.0),
        Species::Otter => (30.0, 16.0, 60.0),
        Species::Crab => (14.0, 14.0, 92.0),
        _ => (22.0, 18.0, 76.0),
    };
    // Only what is worn on the head shows.
    let hat = d.hat.filter(|h| matches!(h, Hat::Toque | Hat::Goggles | Hat::ChefHat | Hat::ExplorerCap | Hat::Visor));
    let wear = d.wear.filter(|i| matches!(i, Item::Earmuffs | Item::SnowShades));
    let mut svg = body(&Dressed { hat, wear, night: false, ..*d }, w / 12.0);
    if holding {
        svg.push_str(&format!(
            r##"<circle cx="{}" cy="{}" r="{}" fill="{AM}" stroke="{GROUND_HEX}" stroke-width="{}"/>"##,
            x + w * 0.83,
            y + w * 0.17,
            w * 0.15,
            w * 0.05
        ));
    }
    let mut rgba = sprite::render([x, y, w, w], &svg, [size, size])?;
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = (u32::from(*c) * 255).checked_div(a).unwrap_or(0).min(255) as u8;
        }
    }
    Some(rgba)
}

// --------------------------------------------------------------- Snow Run ---

/// The Snow Run scene is drawn on this grid; `Scene` puts it on screen.
pub const SCENE: Vec2 = Vec2::new(1184.0, 340.0);
/// Where the ice is.
pub const ICE_Y: f32 = 300.0;

/// Draws Snow Run's pieces at scene positions.
pub struct Scene<'a> {
    pub painter: &'a Painter,
    /// Where the whole scene goes (it has `SCENE`'s shape).
    pub rect: Rect,
}

impl Scene<'_> {
    pub fn scale(&self) -> f32 {
        self.rect.width() / SCENE.x
    }

    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y) * self.scale()
    }

    /// A piece at `[x, y, width, height]`, with a glow if given (its size and colour).
    fn piece(&self, key: &str, [x, y, w, h]: [f32; 4], glow: Option<(f32, Color32)>, body: impl FnOnce() -> String) {
        let rect = Rect::from_min_size(self.at(x, y), vec2(w, h) * self.scale());
        let blur = glow.map_or(0.0, |(b, _)| b);
        let pad = (blur * 3.0 + 3.0) * self.scale();
        sprite::paint(self.painter, key, [0.0, 0.0, w, h], pad, rect, Pose::default(), |f| match glow {
            // The scene's glows scale with it, as the board's do.
            Some((blur, color)) => f.glow(blur / f.unit, color, &body()),
            None => body(),
        });
    }

    /// The stars and two aurora lines.
    pub fn sky(&self) {
        // The board's own stars.
        const STARS: [(u16, u16); 22] = [(503, 91), (231, 115), (1000, 53), (204, 31), (60, 116), (1145, 88), (140, 70), (1085, 106), (586, 58), (237, 81), (459, 20), (553, 83), (416, 56), (654, 88), (782, 36), (711, 113), (1056, 77), (384, 77), (989, 85), (202, 90), (34, 88), (658, 144)];
        self.piece("run-sky", [0.0, 0.0, SCENE.x, 160.0], None, || {
            let stars: String = STARS
                .iter()
                .map(|(x, y)| format!(r##"<circle cx="{x}" cy="{y}" r="1.4" fill="#fff3e0" opacity=".8"/>"##))
                .collect();
            format!(r##"{stars}<g fill="none" stroke-linecap="round" opacity=".5"><path d="M40 96 Q200 30 380 84 T760 70 T1150 92" stroke="{MI}" stroke-width="2"/><path d="M40 116 Q220 56 400 106 T780 92 T1150 116" stroke="{VI}" stroke-width="2"/></g>"##)
        });
    }

    /// The board's mountains: the range, or (`peak`) the lone one.
    pub fn mountain(&self, x: f32, peak: bool) {
        let (key, w, d) = if peak {
            ("run-peak", 280.0, "M0 104 L140 16 L280 104")
        } else {
            ("run-range", 470.0, "M0 104 L160 0 L260 66 L340 20 L470 104")
        };
        self.piece(key, [x, ICE_Y - 104.0, w, 104.0], None, || {
            format!(r##"<path d="{d}" fill="none" stroke="{CY}" stroke-width="2" opacity=".35"/>"##)
        });
    }

    /// `n` ice spikes from `x`, 18 wide each, 38 and 50 high in turn.
    pub fn spikes(&self, x: f32, n: usize) {
        let w = 18.0 * n as f32;
        self.piece(&format!("run-spikes{n}"), [x, ICE_Y - 60.0, w, 60.0], Some((5.0, crate::pal::cyan())), || {
            (0..n)
                .map(|i| {
                    let (x, top) = (18 * i, if i % 2 == 1 { 10 } else { 22 });
                    format!(
                        r##"<path d="M{x} 60 L{} {top} L{} 60" fill="{GROUND_HEX}" stroke="{CY}" stroke-width="2" stroke-linejoin="round"/>"##,
                        x + 9,
                        x + 18
                    )
                })
                .collect()
        });
    }

    /// Three icicles from `x`; the longest hangs to `reach` (56 on the board).
    pub fn icicles(&self, x: f32, reach: f32) {
        self.piece(&format!("run-icicles{reach}"), [x, 0.0, 62.0, reach], Some((5.0, crate::pal::cyan())), || {
            let k = reach / 56.0;
            format!(
                r##"<path d="M0 0 L8 {} L16 0 M24 0 L30 {} L36 0 M44 0 L53 {reach} L62 0" fill="none" stroke="{CY}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"##,
                44.0 * k,
                30.0 * k
            )
        });
    }

    /// A fish with its nose at `x`, `y`.
    pub fn fish(&self, x: f32, y: f32) {
        self.piece("run-fish", [x, y - 9.0, 30.0, 18.0], Some((5.0, crate::pal::mint())), || {
            format!(r##"<path d="M0 9 Q10 0 22 9 Q10 18 0 9 Z M22 9 L30 3 V15 Z" fill="none" stroke="{MI}" stroke-width="2" stroke-linejoin="round"/>"##)
        });
    }

    /// The small igloo that ends a run, 124 wide.
    pub fn door(&self, x: f32) {
        self.piece("run-door", [x, ICE_Y - 68.0, 124.0, 68.0], None, || {
            format!(r##"<g fill="none" stroke-linecap="round"><path d="M0 68 A62 62 0 0 1 124 68" stroke="{CY}" stroke-width="2.5"/><path d="M76 68 V50 A13 13 0 0 1 102 50 V68" stroke="{CO}" stroke-width="2.5"/></g>"##)
        });
    }

    /// The violet ice.
    pub fn ice(&self) {
        self.piece("run-ice", [0.0, ICE_Y - 1.0, SCENE.x, 4.0], Some((6.0, crate::pal::violet())), || {
            format!(r##"<path d="M0 2 H1184" stroke="{VI}" stroke-width="3"/>"##)
        });
    }

    /// The speed lines behind a buddy whose left edge is `x`, `lift` above the ice.
    pub fn wind(&self, x: f32, lift: f32, color: Color32) {
        let c = hex(color);
        self.piece(&format!("run-wind{c}"), [x - 68.0, 260.0 - lift, 54.0, 32.0], None, || {
            format!(r##"<path d="M14 2 H50 M0 16 H44 M18 30 H54" fill="none" stroke="{c}" stroke-width="2" stroke-linecap="round" opacity=".6"/>"##)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_buddy_draws_in_every_hat() {
        for species in Species::ALL {
            for hat in [None, Some(Hat::Toque), Some(Hat::Scarf), Some(Hat::Goggles), Some(Hat::Lantern), Some(Hat::ChefHat), Some(Hat::ExplorerCap), Some(Hat::Visor)] {
                let mut d = Dressed::plain(Buddy::of("x"));
                d.buddy.species = *species;
                d.hat = hat;
                let rgba = sprite::render([0.0, 0.0, 120.0, 120.0], &body(&d, 2.2), [60, 60]).expect("valid SVG");
                assert!(rgba.chunks(4).filter(|p| p[3] > 0).count() > 400, "{species:?} {hat:?}");
            }
        }
    }

    /// Every buddy in everything it can wear, and all the games' drawings, on
    /// one sheet to look at: `BANADA_SHEET=<file.png> cargo test -p banada-ui
    /// art_sheet -- --ignored`.
    #[test]
    #[ignore = "writes a picture"]
    fn art_sheet() {
        let Ok(file) = std::env::var("BANADA_SHEET") else { return };
        let mut svg = format!(r#"<rect width="1300" height="1500" fill="{GROUND_HEX}"/>"#);
        for (row, species) in Species::ALL.iter().enumerate() {
            let mut d = Dressed::plain(Buddy::of("x"));
            d.buddy.species = *species;
            for (col, wear) in [Item::AuroraScarf, Item::Earmuffs, Item::SnowShades, Item::BowTie].into_iter().enumerate() {
                d.wear = Some(wear);
                svg.push_str(&format!(r#"<g transform="translate({} {})">{}</g>"#, col * 125, row * 125, body(&d, 2.4)));
            }
        }
        svg.push_str(&crate::igloo_art::tests::sheet());
        let rgba = sprite::render([0.0, 0.0, 1300.0, 1500.0], &svg, [1300, 1500]).unwrap();
        let mut png = png::Encoder::new(std::fs::File::create(file).unwrap(), 1300, 1500);
        png.set_color(png::ColorType::Rgba);
        png.write_header().unwrap().write_image_data(&rgba).unwrap();
    }

    /// Every buddy with its crown: bare, in the toque, in earmuffs, and
    /// Starborn. `BANADA_CROWN_SHEET=<file.png> cargo test -p banada-ui
    /// crown_sheet -- --ignored`.
    #[test]
    #[ignore = "writes a picture"]
    fn crown_sheet() {
        let Ok(file) = std::env::var("BANADA_CROWN_SHEET") else { return };
        let (w, h) = (1280.0, 170.0 * 12.0);
        let mut out = format!(r#"<rect width="{w}" height="{h}" fill="{GROUND_HEX}"/>"#);
        for (row, species) in Species::ALL.iter().enumerate() {
            let mut d = Dressed::plain(Buddy::of("x"));
            (d.buddy.species, d.crown) = (*species, true);
            let looks = [d, Dressed { hat: Some(Hat::Toque), ..d }, Dressed { wear: Some(Item::Earmuffs), ..d }, Dressed { night: true, ..d }];
            for (col, look) in looks.iter().enumerate() {
                out.push_str(&svg(look, col as f32 * 260.0 + 20.0, row as f32 * 170.0 + 40.0, 120.0));
            }
            out.push_str(&svg(&d, 1100.0, row as f32 * 170.0 + 90.0, 56.0));
        }
        let size = [w as u32, h as u32];
        let rgba = sprite::render([0.0, 0.0, w, h], &out, size).unwrap();
        let mut png = png::Encoder::new(std::fs::File::create(file).unwrap(), size[0], size[1]);
        png.set_color(png::ColorType::Rgba);
        png.write_header().unwrap().write_image_data(&rgba).unwrap();
    }

    #[test]
    fn every_buddy_draws_dotted() {
        for species in Species::ALL {
            let mut d = Dressed::plain(Buddy::of("x"));
            d.buddy.species = *species;
            let draw = |d: &Dressed| sprite::render([-20.0, -20.0, 160.0, 160.0], &svg(d, 0.0, 0.0, 120.0), [160, 160]).expect("valid SVG");
            let solid = draw(&d);
            let night = draw(&Dressed { night: true, ..d });
            assert_ne!(solid, night, "{species:?}");
            assert!(night.chunks(4).filter(|p| p[3] > 0).count() > 800, "{species:?}");
            assert_eq!(Dressed { night: true, ..d }.age_name(), Stage::Elder.name(*species).replace("Elder", "Starborn"));
        }
    }

    /// Every buddy as an elder next to its dotted look, large and as small as
    /// the sidebar draws it: `BANADA_NIGHT_SHEET=<file.png> cargo test -p
    /// banada-ui night_sheet -- --ignored`.
    #[test]
    #[ignore = "writes a picture"]
    fn night_sheet() {
        let Ok(file) = std::env::var("BANADA_NIGHT_SHEET") else { return };
        const CELL: (f32, f32) = (460.0, 200.0);
        let (w, h) = (CELL.0 * 3.0, CELL.1 * 4.0);
        let mut out = format!(r#"<rect width="{w}" height="{h}" fill="{GROUND_HEX}"/>"#);
        for (i, species) in Species::ALL.iter().enumerate() {
            let (x, y) = ((i % 3) as f32 * CELL.0, (i / 3) as f32 * CELL.1);
            let mut d = Dressed::plain(Buddy::of("x"));
            d.buddy.species = *species;
            d.stage = Stage::Elder;
            let night = Dressed { night: true, ..d };
            out.push_str(&svg(&d, x + 6.0, y + 36.0, 150.0));
            out.push_str(&svg(&night, x + 186.0, y + 36.0, 150.0));
            out.push_str(&svg(&night, x + 370.0, y + 40.0, 56.0));
            out.push_str(&svg(&Dressed { hat: Some(Hat::Toque), ..night }, x + 376.0, y + 120.0, 44.0));
        }
        let size = [w as u32, h as u32];
        let rgba = sprite::render([0.0, 0.0, w, h], &out, size).unwrap();
        let mut png = png::Encoder::new(std::fs::File::create(file).unwrap(), size[0], size[1]);
        png.set_color(png::ColorType::Rgba);
        png.write_header().unwrap().write_image_data(&rgba).unwrap();
    }

    #[test]
    fn everything_from_the_market_fits_everybody() {
        for species in Species::ALL {
            let mut d = Dressed::plain(Buddy::of("x"));
            d.buddy.species = *species;
            let draw = |d: &Dressed| sprite::render([0.0, 0.0, 120.0, 120.0], &body(d, 2.2), [60, 60]).expect("valid SVG");
            let plain = draw(&d);
            for item in Item::ALL.iter().filter(|i| i.is_worn()) {
                d.wear = Some(*item);
                assert_ne!(draw(&d), plain, "{species:?} {item:?}");
            }
        }
    }

    #[test]
    fn the_bear_and_the_little_igloos_draw() {
        let draw = |svg: String| sprite::render(BEAR_VIEW, &neon(1.0, &svg), [404, 190]).expect("valid SVG");
        let [asleep, awake] = [false, true].map(|a| draw(bear(a, GROUND_HEX)));
        assert_ne!(asleep, awake);
        // The nose: coral, in the middle of the dome.
        let at = ((BEAR_GROUND - 50.0 * BEAR_R / 172.0) as usize * 404 + (BEAR_CX - BEAR_VIEW[0]) as usize) * 4;
        for picture in [&asleep, &awake] {
            assert_eq!(&picture[at..at + 4], &[0xff, 0x8a, 0x7a, 0xff]);
        }
        let little = sprite::render([0.0, 0.0, 84.0, 44.0], &neon(1.0, &little_igloo(MI, GROUND_HEX)), [84, 44]).expect("valid SVG");
        assert!(little.chunks(4).filter(|p| p[3] > 0).count() > 400);
    }

    #[test]
    fn the_tray_icon_shows_what_it_holds() {
        let d = Dressed::plain(Buddy::of("x"));
        let (empty, holding) = (tray_icon(&d, false, 32).unwrap(), tray_icon(&d, true, 32).unwrap());
        assert_eq!(empty.len(), 32 * 32 * 4);
        // The dot, top right.
        let at = (5 * 32 + 26) * 4;
        assert_eq!(&holding[at..at + 4], &[0xff, 0xb3, 0x6b, 0xff]);
        assert_ne!(empty, holding);
    }

    /// The buddies' heads as Discord shows them, on the app's ground, into
    /// `assets/buddies/`: `cargo test -p banada-ui write_buddy_pictures -- --ignored`.
    /// Discord fetches them from the public repository's main branch.
    #[test]
    #[ignore = "writes assets/buddies"]
    fn write_buddy_pictures() {
        const SIZE: usize = 128;
        // Room around the head: Discord cuts the picture to a circle.
        const HEAD: usize = 88;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/buddies");
        std::fs::create_dir_all(&dir).unwrap();
        for &species in Species::BASIC {
            for &glow in Glow::ALL {
                for &accent in Glow::ALL {
                    let buddy = Buddy { species, glow, accent, ..Buddy::of("x") };
                    let head = tray_icon(&Dressed::plain(buddy), false, HEAD as u32).unwrap();
                    let ground = [crate::GROUND.r(), crate::GROUND.g(), crate::GROUND.b()];
                    let mut picture = ground.repeat(SIZE * SIZE);
                    for (i, p) in head.as_chunks::<4>().0.iter().enumerate() {
                        let edge = (SIZE - HEAD) / 2;
                        let at = ((i / HEAD + edge) * SIZE + i % HEAD + edge) * 3;
                        for c in 0..3 {
                            let (over, under, a) = (u32::from(p[c]), u32::from(ground[c]), u32::from(p[3]));
                            picture[at + c] = ((over * a + under * (255 - a)) / 255) as u8;
                        }
                    }
                    let name = format!("{}-{}-{}.png", species.word(), glow.word(), accent.word());
                    let file = std::fs::File::create(dir.join(name)).unwrap();
                    let mut png = png::Encoder::new(file, SIZE as u32, SIZE as u32);
                    png.set_color(png::ColorType::Rgb);
                    png.write_header().unwrap().write_image_data(&picture).unwrap();
                }
            }
        }
    }
}

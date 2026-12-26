//! Igloo 21's chips: the plain ones and the sets sold at the Snow Market. Each
//! value's face and side are finished pictures (`assets/chips/`, drawn and lit
//! once), which the tables lay out at their own angle. What moves is a picture
//! of its own laid on top as light: `pulse` breathes, `spin` goes round.
//! Each value keeps its colour in every set, and each set has its own big chip
//! (worth ten of the largest). The numbers are the table's own, on top.

use std::io::Cursor;

use eframe::egui::{epaint::Mesh, epaint::Vertex, pos2, vec2, Color32, ColorImage, Context, Id, Painter, Pos2, Shape, TextureFilter, TextureHandle, TextureId, TextureOptions};

use crate::{
    camos::{self, Camo, Part as CamoPart},
    decks::Deck,
    smooth, sprite,
};

mod files;

/// The sets, in the order they are sold: cheapest first. Each goes with a deck.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ChipSet {
    Campfire,
    EightBit,
    NightDrive,
    DragonKeep,
    HighRoller,
    BuddyCourt,
    Tactical,
}

/// The big chip's place after the five of the rack.
pub const BIG: usize = 5;

impl ChipSet {
    pub const ALL: [ChipSet; 7] = [ChipSet::Campfire, ChipSet::EightBit, ChipSet::NightDrive, ChipSet::DragonKeep, ChipSet::HighRoller, ChipSet::BuddyCourt, ChipSet::Tactical];

    /// The deck it goes with, whose name and price it shares.
    pub fn deck(self) -> Deck {
        match self {
            ChipSet::Campfire => Deck::Campfire,
            ChipSet::EightBit => Deck::EightBit,
            ChipSet::NightDrive => Deck::NightDrive,
            ChipSet::DragonKeep => Deck::DragonKeep,
            ChipSet::HighRoller => Deck::HighRoller,
            ChipSet::BuddyCourt => Deck::BuddyCourt,
            ChipSet::Tactical => Deck::Tactical,
        }
    }

    /// Its word in saved files. Never change one.
    pub fn word(self) -> &'static str {
        self.deck().word()
    }

    pub fn from_word(word: &str) -> Option<ChipSet> {
        ChipSet::ALL.into_iter().find(|s| s.word() == word)
    }

    pub fn label(self) -> &'static str {
        self.deck().label()
    }

    pub fn about(self) -> &'static str {
        match self {
            ChipSet::Campfire => "Hot coals round a log. Every value burns in its own colour.",
            ChipSet::EightBit => "Little blocks round an old screen, with loot on the rim.",
            ChipSet::NightDrive => "Neon tubes round a sunset. The big one is the car's wheel.",
            ChipSet::DragonKeep => "A dragon curled round every chip. The big one is its eye.",
            ChipSet::HighRoller => "Polished stone, gold and diamonds.",
            ChipSet::BuddyCourt => "Gold rope and a buddy on every value. Mr. Walrus gets the big one.",
            ChipSet::Tactical => "Matte black, machined and quiet.",
        }
    }
}

/// How the number on a chip is written.
pub struct Number {
    pub color: Color32,
    /// The dark line round it, where the picture under it is busy.
    pub edge: Option<Color32>,
    /// How far under the face's middle it sits, of the face's height.
    pub down: f32,
    /// Its size, of the chip's width.
    pub size: f32,
}

/// Drawn at any size without a flicker.
const SHARP: TextureOptions = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
/// Chips narrower than this many points get the calmer picture, where a set has one.
const SMALL: f32 = 76.0;

/// The number `words` on top of `chip` of `set`, on a chip `across` points wide.
pub fn number(set: Option<ChipSet>, chip: usize, words: &str, across: f32) -> Number {
    const DULL: [u32; 6] = [0x9dc48d, 0x82aed6, 0xd6ad6c, 0xd68a9f, 0xa797d0, 0xe0404f];
    let rgb = |n: u32| Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8);
    let big = chip >= BIG;
    let small = across < SMALL;
    // The colour, the line round it, how far down, and the room for it across.
    let (color, edge, down, room) = match set {
        None => (0xfff6e6, Some(0x070d28), 0.0, 0.58),
        Some(ChipSet::Campfire) if big => (0xfffdf2, Some(0x3a0a04), 0.02, 0.58),
        Some(ChipSet::Campfire) => (0xfff6e2, Some(0x2a130a), 0.0, 0.54),
        Some(ChipSet::EightBit) => (0xffffff, Some(0x05060f), 0.0, 0.58),
        Some(ChipSet::NightDrive) if big => (0xffffff, None, 0.0, 0.4),
        Some(ChipSet::NightDrive) => (0xffffff, Some(0x12062e), 0.0, 0.58),
        Some(ChipSet::DragonKeep) if big => (0xffe9a8, Some(0x07050a), 0.0, 0.54),
        Some(ChipSet::DragonKeep) => (0xfff0cc, Some(0x14121c), 0.0, 0.56),
        Some(ChipSet::HighRoller) if big => (0xffdf8a, Some(0x08080a), 0.0, 0.46),
        Some(ChipSet::HighRoller) => (0x1d1712, None, 0.0, 0.46),
        Some(ChipSet::BuddyCourt) => (0xfff6e2, Some(0x120e20), if small { 0.137 } else { 0.162 }, 0.56),
        Some(ChipSet::Tactical) => (DULL[chip.min(BIG)], Some(0x0c0d0f), 0.004, 0.54),
    };
    // A figure of DM Mono is 0.6 of its size wide.
    let wide = 0.6 * words.chars().count().max(1) as f32;
    let most = if set == Some(ChipSet::BuddyCourt) && !small { 0.24 } else if small { 0.31 } else { 0.28 };
    Number { color: rgb(color), edge: edge.map(rgb), down, size: (room / wide).min(most) }
}

/// One chip's pictures, as files.
struct Files {
    face: &'static [u8],
    /// The face where it is drawn small.
    small: Option<&'static [u8]>,
    side: &'static [u8],
    pulse: Option<&'static [u8]>,
    spin: Option<&'static [u8]>,
}

/// Opened, and halved until it is no more than twice `wide` pixels across.
fn open(webp: &[u8], wide: u32) -> Option<ColorImage> {
    let picture = image::ImageReader::with_format(Cursor::new(webp), image::ImageFormat::WebP).decode().ok()?.into_rgba8();
    let (mut w, mut h) = (picture.width() as usize, picture.height() as usize);
    let mut pixels: Vec<Color32> = picture.pixels().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
    while w as u32 >= 2 * wide.max(32) && h >= 4 {
        let (nw, nh) = (w / 2, h / 2);
        pixels = (0..nw * nh)
            .map(|i| {
                let at = i / nw * 2 * w + i % nw * 2;
                let four = [pixels[at], pixels[at + 1], pixels[at + w], pixels[at + w + 1]];
                let mean = |k: usize| (four.iter().map(|c| u32::from(c.to_array()[k])).sum::<u32>() / 4) as u8;
                Color32::from_rgba_premultiplied(mean(0), mean(1), mean(2), mean(3))
            })
            .collect();
        (w, h) = (nw, nh);
    }
    Some(ColorImage::new([w, h], pixels))
}

/// A picture of a chip.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Part {
    Face,
    Small,
    Side,
    Pulse,
    Spin,
}

impl Part {
    fn of(self, files: &Files) -> Option<&'static [u8]> {
        match self {
            Part::Face => Some(files.face),
            Part::Small => files.small,
            Part::Side => Some(files.side),
            Part::Pulse => files.pulse,
            Part::Spin => files.spin,
        }
    }
}

/// `part` of a chip as a texture, sharp at `wide` pixels across. `None`: this
/// chip has none. The first time, the whole set's are opened, all at once: one
/// by one they would hold up the picture.
fn texture(ctx: &Context, set: Option<ChipSet>, chip: usize, part: Part, wide: f32) -> Option<TextureId> {
    part.of(files::of(set, chip))?;
    // A few sizes only, so a moving window doesn't open them all again.
    let wide = (wide.max(1.0) as u32).next_power_of_two().clamp(32, 2048);
    let id = |chip: usize| Id::unique(("chip", set, chip, part, wide));
    let kept = || ctx.data(|d| d.get_temp::<TextureHandle>(id(chip))).map(|t| t.id());
    if let Some(kept) = kept() {
        return Some(kept);
    }
    let opened: Vec<Option<ColorImage>> = std::thread::scope(|s| {
        let all: Vec<_> = (0..=BIG).map(|chip| part.of(files::of(set, chip)).map(|webp| s.spawn(move || open(webp, wide)))).collect();
        all.into_iter().map(|one| one?.join().ok()?).collect()
    });
    for (chip, picture) in opened.into_iter().enumerate() {
        if let Some(picture) = picture {
            let made = ctx.load_texture(format!("chip-{part:?}"), picture, SHARP);
            ctx.data_mut(|d| d.insert_temp(id(chip), made));
        }
    }
    kept()
}

/// The matte black face of a Tactical chip that can't be afforded yet, the same
/// for every value, its middle at `c` and `r` out. `None` where no pictures are
/// drawn.
pub fn classified(painter: &Painter, c: Pos2, r: f32) -> Option<Shape> {
    let ctx = painter.ctx();
    if sprite::blank(ctx) {
        return None;
    }
    let wide = ((2.0 * r * ctx.pixels_per_point()).max(1.0) as u32).next_power_of_two().clamp(32, 512);
    let id = Id::unique(("chip-classified", wide));
    let kept = ctx.data(|d| d.get_temp::<TextureHandle>(id));
    let picture = match kept {
        Some(kept) => kept,
        None => {
            let made = ctx.load_texture("chip-classified", open(files::CLASSIFIED, wide)?, SHARP);
            ctx.data_mut(|d| d.insert_temp(id, made.clone()));
            made
        }
    };
    Some(oval(picture.id(), c, r, r, 0.0, Color32::WHITE))
}

/// A picture laid on an oval `turn`ed round its middle.
fn oval(texture: TextureId, c: Pos2, rx: f32, ry: f32, turn: f32, color: Color32) -> Shape {
    const STEPS: u32 = 48;
    let mut mesh = Mesh::with_texture(texture);
    mesh.vertices.push(Vertex { pos: c, uv: pos2(0.5, 0.5), color });
    for i in 0..=STEPS {
        let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        let ((s, co), (us, uc)) = (a.sin_cos(), (a - turn).sin_cos());
        mesh.vertices.push(Vertex { pos: c + vec2(co * rx, s * ry), uv: pos2(0.5 + uc * 0.5, 0.5 + us * 0.5), color });
    }
    for i in 0..STEPS {
        mesh.add_triangle(0, i + 1, i + 2);
    }
    Shape::mesh(mesh)
}

/// Light added to what is under it: a colour without alpha adds.
fn light(k: f32) -> Color32 {
    let k = (255.0 * k.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(k, k, k, 0)
}

/// The face of `chip` on an oval at `c`, `rx` and `ry` out, with what moves on
/// it. `None` where no pictures are drawn (layout tests).
pub fn face(painter: &Painter, set: Option<ChipSet>, chip: usize, c: Pos2, rx: f32, ry: f32) -> Option<Vec<Shape>> {
    let ctx = painter.ctx();
    if sprite::blank(ctx) {
        return None;
    }
    let chip = chip.min(BIG);
    // The player's camo: the black chip is all its own, on the others the rim.
    let camo = camos::chips(ctx);
    if let Some(camo) = camo.filter(|_| chip == BIG) {
        return camos::chip_face(ctx, camo, chip, c, rx, ry).map(|face| vec![face]);
    }
    let files = files::of(set, chip);
    let wide = 2.0 * rx * ctx.pixels_per_point();
    let part = if files.small.is_some() && 2.0 * rx < SMALL { Part::Small } else { Part::Face };
    let base = texture(ctx, set, chip, part, wide)?;
    // Still with the animations off: lit halfway, nothing passing.
    let moves = smooth::lively();
    let t = if moves { ctx.input(|i| i.time) } else { 0.0 };
    if moves && smooth::watched(ctx) && painter.clip_rect().expand(rx).contains(c) {
        smooth::next(ctx);
    }
    let turn = |per_second: f64| ((t * per_second + chip as f64) % std::f64::consts::TAU) as f32;
    let wave = |speed: f64, apart: f64| ((t * speed + chip as f64 * apart) % std::f64::consts::TAU).sin() as f32;
    // Night Drive's big chip is a wheel.
    let rolls = moves && set == Some(ChipSet::NightDrive) && chip == BIG;
    let mut out = vec![oval(base, c, rx, ry, if rolls { turn(0.9) } else { 0.0 }, Color32::WHITE)];
    if let Some(pulse) = texture(ctx, set, chip, Part::Pulse, wide) {
        let k = match set {
            _ if !moves => 0.4,
            Some(ChipSet::Campfire) => 0.5 + 0.28 * wave(2.1, 1.7) + 0.14 * wave(7.3, 1.0) + 0.08 * wave(13.0, 3.0),
            // Blocks go on and off, they don't fade.
            Some(ChipSet::EightBit) => if wave(5.0, 1.2) > 0.0 { 0.9 } else { 0.1 },
            Some(ChipSet::Tactical) => 0.16 + 0.16 * wave(1.1, 0.9),
            _ => 0.5 + 0.5 * wave(1.5, 0.9),
        };
        out.push(oval(pulse, c, rx, ry, 0.0, light(k)));
    }
    if let Some(spin) = texture(ctx, set, chip, Part::Spin, wide) {
        out.push(oval(spin, c, rx, ry, turn(0.8), light(0.9)));
    }
    out.extend(camo.and_then(|camo| camos::chip_face(ctx, camo, chip, c, rx, ry)));
    // A glint crosses one value after another; not on coals, nor on the big chip or a set that is matte black.
    let passes = ((t / 6.0 + chip as f64 * 0.137) % 1.0 * 6.0) as f32;
    if moves && passes < 1.0 && !matches!(set, Some(ChipSet::Campfire | ChipSet::Tactical)) && chip != BIG {
        out.push(glint(c, rx, ry, passes * 2.8 - 1.4));
    }
    Some(out)
}

/// A band of light over the face, its middle at `x` (-1 left, 1 right).
fn glint(c: Pos2, rx: f32, ry: f32, x: f32) -> Shape {
    const PARTS: u32 = 12;
    const HALF: f32 = 0.32;
    let mut mesh = Mesh::default();
    for i in 0..=PARTS {
        let u = i as f32 / PARTS as f32 * 2.0 - 1.0;
        let at = (x + u * HALF).clamp(-1.0, 1.0);
        let high = (1.0 - at * at).sqrt();
        let color = light(0.34 * (1.0 - u.abs()));
        mesh.colored_vertex(c + vec2(at * rx, -high * ry), color);
        mesh.colored_vertex(c + vec2(at * rx, high * ry), color);
    }
    for i in 0..PARTS {
        let k = 2 * i;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    Shape::mesh(mesh)
}

/// The side of `chip` as a strip once round it, on a chip `across` points
/// wide: 0 degrees at its left end, clockwise from the right as the screen has
/// it. `None` where no pictures are drawn.
pub fn side(ctx: &Context, set: Option<ChipSet>, chip: usize, across: f32) -> Option<TextureId> {
    if sprite::blank(ctx) {
        return None;
    }
    let chip = chip.min(BIG);
    if let Some(camo) = camos::chips(ctx) {
        return camos::chip_side(ctx, camo, chip);
    }
    texture(ctx, set, chip, Part::Side, 3.0 * across * ctx.pixels_per_point())
}

/// The face of `chip` and the strip round its side as pixels, the face no
/// finer than about `wide`: for a table that draws its own tumbling chips.
/// Those pictures don't move, so a `camo` on them is its still frame.
pub fn pictures(set: Option<ChipSet>, camo: Option<Camo>, chip: usize, wide: u32) -> Option<(ColorImage, ColorImage)> {
    let chip = chip.min(BIG);
    let files = files::of(set, chip);
    let (face, side) = (open(files.face, wide)?, open(files.side, 3 * wide)?);
    let Some(camo) = camo else { return Some((face, side)) };
    let across = face.size[0] as u32;
    if chip == BIG {
        return Some((camos::still(camo, CamoPart::Black, across)?, camos::still(camo, CamoPart::BlackSide, 0)?));
    }
    let rim = camos::still(camo, CamoPart::Rim(chip), across)?;
    let mut both = face;
    for (under, over) in both.pixels.iter_mut().zip(&rim.pixels) {
        let left = 255 - u32::from(over.a());
        let mix: [u8; 4] = std::array::from_fn(|k| (u32::from(over.to_array()[k]) + u32::from(under.to_array()[k]) * left / 255).min(255) as u8);
        *under = Color32::from_rgba_premultiplied(mix[0], mix[1], mix[2], mix[3]);
    }
    Some((both, camos::still(camo, CamoPart::Side(chip), 0)?))
}

#[cfg(test)]
mod tests;

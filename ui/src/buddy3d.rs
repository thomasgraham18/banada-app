//! The buddies as people see them: their 3D models (`model.rs`), in their own
//! two colours, with what they wear, at the moment of the move they are in.
//! Every picture is drawn once per size and kept, so a loop that goes round
//! again costs nothing.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
};

use banada_core::buddy::{Glow, Species, Stage};
use eframe::egui::{mutex::Mutex, vec2, Color32, Painter, Pos2, Rect};

use crate::{
    buddy::{Dressed, Hat},
    model::{Paint, Rgb, Stance},
    model_files::{self, Figure, Villager},
    sprite::{self, Play, Pose},
    Item,
};

/// Pictures a second. The moves are made for it, and it suits how they look.
pub const FRAMES: f64 = 12.0;
/// In the square of a drawing (0 to 1): where the feet are, from its top.
pub(crate) const FEET: f32 = 104.0 / 120.0;
/// Room around that square, in squares: for a jump, a horn, spread wings, and
/// more for a tall hat.
fn room(d: &Dressed) -> f32 {
    if d.crown || matches!(d.hat, Some(Hat::ChefHat | Hat::Toque | Hat::ExplorerCap)) { 0.6 } else { 0.4 }
}
/// How high a square is in the model's units, for a buddy of size 1.
const SQUARE: f32 = 21.5;

/// Border, soft fill, and its three steps, for one of the four colours.
fn shades(glow: Glow) -> (Rgb, Rgb, [Rgb; 3]) {
    match glow {
        Glow::Cyan => ([0x7f, 0xf0, 0xff], [0x7f, 0xd8, 0xf2], [[0x2f, 0x8f, 0xc4], [0x4f, 0xc7, 0xea], [0x7f, 0xd8, 0xf2]]),
        Glow::Mint => ([0x5e, 0xf2, 0xc2], [0x6f, 0xe3, 0xbd], [[0x24, 0x9a, 0x7d], [0x3f, 0xcf, 0x9f], [0x6f, 0xe3, 0xbd]]),
        Glow::Amber => ([0xff, 0xb3, 0x6b], [0xff, 0xc2, 0x85], [[0xd9, 0x60, 0x4f], [0xff, 0x8f, 0x52], [0xff, 0xc2, 0x85]]),
        Glow::Violet => ([0xb4, 0x9c, 0xff], [0xbb, 0xa6, 0xf7], [[0x6a, 0x50, 0xc0], [0x9a, 0x7d, 0xf0], [0xbb, 0xa6, 0xf7]]),
    }
}

pub(crate) fn paint_of(glow: Glow, accent: Glow) -> Paint {
    let (border, glow, _) = shades(glow);
    let (_, _, accent_steps) = shades(accent);
    Paint { border, glow, accent: accent_steps[1], accent_steps }
}

fn stage(d: &Dressed) -> Stage {
    if d.night { Stage::Elder } else { d.stage }
}

fn figure(d: &Dressed) -> Option<Arc<Figure>> {
    model_files::of(d.buddy.species, stage(d))
}

/// How big it is next to a young one of any species.
pub(crate) fn size(d: &Dressed) -> f32 {
    figure(d).map_or(1.0, |f| f.model.size)
}

/// What it wears: each thing's file, the place on it, and how much higher.
/// Then the places where its own things make room, and its own scarf's
/// colours: a scarf is worn as its own, which fits every neck.
#[derive(Default)]
struct Worn {
    on: Vec<(&'static str, &'static str, f32)>,
    without: Vec<&'static str>,
    scarf: Option<[[Rgb; 3]; 2]>,
}

const RED: [Rgb; 3] = [[0xb8, 0x43, 0x3f], [0xef, 0x6a, 0x5b], [0xff, 0x95, 0x83]];
const CREAM: [Rgb; 3] = [[0xc9, 0xbf, 0xd0], [0xff, 0xf3, 0xe0], [0xff, 0xff, 0xff]];

fn worn(d: &Dressed, f: &Figure) -> Worn {
    let mut w = Worn::default();
    // A crab has its eyes on top, and its neck underneath.
    let crab = d.buddy.species == Species::Crab;
    let (head, neck) = if crab { (6.0, 2.0) } else { (0.0, 0.0) };
    let mut put = |file, place, own, higher| {
        w.on.push((file, place, higher));
        w.without.push(own);
    };
    match d.hat {
        Some(Hat::Toque) => put("toque", "at_head", "head", head),
        Some(Hat::ChefHat) => put("chef_hat", "at_head", "head", head),
        Some(Hat::ExplorerCap) => put("explorer_cap", "at_head", "head", head),
        Some(Hat::Visor) => put("visor", "at_head", "head", head),
        Some(Hat::Goggles) => put("goggles", "at_eyes", "eyes", 0.0),
        Some(Hat::Lantern) => put("lantern", "at_hand_r", "hand", 0.0),
        Some(Hat::Scarf) if !f.model.wears("neck") => put("scarf", "at_neck", "neck", neck),
        Some(Hat::Scarf) | None => {}
    }
    match d.wear {
        Some(Item::BowTie) => put("bow_tie", "at_neck", "neck", neck),
        Some(Item::SnowShades) => put("shades", "at_eyes", "eyes", 0.0),
        Some(Item::Earmuffs) => put("earmuffs", "at_head", "head", head),
        Some(Item::AuroraScarf) if !f.model.wears("neck") => put("aurora_scarf", "at_neck", "neck", neck),
        _ => {}
    }
    if d.crown {
        // On top of whatever hat it has.
        let higher = match (d.hat, d.wear) {
            (Some(Hat::ChefHat), _) => 5.8,
            (Some(Hat::Toque), _) => 4.4,
            (Some(Hat::ExplorerCap), _) => 1.8,
            (_, Some(Item::Earmuffs)) => 1.2,
            _ => 0.0,
        };
        put(if d.star { "night_crown" } else { "crown" }, "at_head", "head", head + higher);
    }
    w.scarf = match (d.wear, d.hat) {
        (Some(Item::AuroraScarf), _) => Some([shades(Glow::Violet).2, shades(Glow::Mint).2]),
        (_, Some(Hat::Scarf)) => Some([RED, CREAM]),
        _ => None,
    };
    w
}

/// A move's picture at `t` seconds: which one, and the moment it shows. A
/// loop goes round; `wake` ends standing.
fn step(f: &Figure, play: Option<(Play, f64)>) -> (Play, u32) {
    let (play, t) = play.unwrap_or((Play::Idle, 0.0));
    let length = f.moves.length(play.clip()).map_or(1.0, f64::from);
    let last = (length * FRAMES).round().max(1.0) as u32;
    let n = (t.max(0.0) * FRAMES) as u64;
    (play, if play == Play::Wake { n.min(u64::from(last)) as u32 } else { (n % u64::from(last)) as u32 })
}

/// Seconds a move of this one takes.
pub fn length(d: &Dressed, play: Play) -> f64 {
    figure(d).and_then(|f| f.moves.length(play.clip())).map_or(1.0, f64::from)
}

pub(crate) fn who(d: &Dressed) -> String {
    let b = &d.buddy;
    format!("3d/{}/{}/{}/{}/{:?}/{:?}/{}{}", b.species.word(), stage(d) as u8, b.glow.word(), b.accent.word(), d.hat, d.wear, d.crown, d.star)
}

/// It, looking to the left as its model does, `scale` pixels to a unit of a size 1 model, its feet at `foot`.
fn draw(f: &Figure, d: &Dressed, at: (Play, u32), px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    // A little one has one colour only.
    let accent = if stage(d) == Stage::Hatchling { d.buddy.glow } else { d.buddy.accent };
    draw_in(f, d, &paint_of(d.buddy.glow, accent), at, px, scale, foot)
}

fn draw_in(f: &Figure, d: &Dressed, paint: &Paint, (play, step): (Play, u32), px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    let w = worn(d, f);
    let things: Vec<_> = w.on.iter().filter_map(|(file, place, higher)| Some((model_files::thing(file)?, *place, *higher))).collect();
    let stance = Stance {
        yaw: f.model.turn,
        clip: Some((&f.moves, play.clip(), (f64::from(step) / FRAMES) as f32)),
        without: &w.without,
        worn: things.iter().map(|(m, place, higher)| (&**m, *place, *higher)).collect(),
        scarf: w.scarf,
        ..Stance::default()
    };
    f.model.render(paint, &stance, px, scale / f.model.size, foot)
}

/// Draw it in the square `rect`. False: it has no model.
pub(crate) fn paint(painter: &Painter, d: &Dressed, rect: Rect, pose: Pose) -> bool {
    let Some(f) = figure(d) else { return false };
    let at = step(&f, pose.play);
    let pad = rect.width() * room(d);
    // Unless it's mirrored it looks to the right.
    let pose = Pose { flip: !pose.flip, ..pose };
    sprite::paint_moving(painter, &who(d), &format!("{:?}{}", at.0, at.1), pad, rect, pose, |[wide, high]| {
        let point = high as f32 / (rect.height() + 2.0 * pad);
        let foot = [wide as f32 / 2.0, (pad + rect.height() * FEET) * point];
        Some(draw(&f, d, at, [wide as usize, high as usize], rect.height() * point / SQUARE, foot))
    });
    true
}

/// One of the villagers, `scale` points to a unit of its model (a buddy is
/// about 17 high), looking straight ahead, its feet `under` units below `foot`,
/// `t` seconds into its move `clip`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_villager(painter: &Painter, who: Villager, clip: &str, t: f64, foot: Pos2, scale: f32, under: f32, pose: Pose) {
    let Some(f) = model_files::villager(who) else { return };
    let last = f.moves.length(clip).map_or(1, |l| (f64::from(l) * FRAMES).round().max(1.0) as u64);
    let step = (t.max(0.0) * FRAMES) as u64 % last;
    let (wide, high) = (34.0 * scale, 27.0 * scale);
    let ground = foot + vec2(0.0, under * scale);
    let rect = Rect::from_min_max(ground - vec2(wide / 2.0, high), ground + vec2(wide / 2.0, 2.0 * scale));
    sprite::paint_moving(painter, &format!("3d/{who:?}"), &format!("{clip}{step}"), 0.0, rect, pose, |[wide, high]| {
        let point = high as f32 / rect.height();
        // The cats have four legs: seen a little from the side, as their files say, and edged in cyan.
        let (yaw, glow) = match who {
            Villager::Ellie | Villager::Hunter => (f.model.turn, Glow::Cyan),
            _ => (Stance::default().yaw, Glow::Violet),
        };
        let stance = Stance { yaw, clip: Some((&f.moves, clip, (step as f64 / FRAMES) as f32)), ..Stance::default() };
        let feet = [wide as f32 / 2.0, (ground.y - rect.top()) * point];
        Some(f.model.render(&paint_of(glow, Glow::Amber), &stance, [wide as usize, high as usize], scale * point, feet))
    });
}

/// A buddy (or, with `None`, Mr. Walrus) standing on `foot` in a picture of
/// `size` pixels, as large as `tall` and `wide` let it be, its edge in `rim`.
/// With `play` it is at that moment of the move, as large as it stands idle.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fitted(d: Option<&Dressed>, size: [u32; 2], foot: [f32; 2], tall: f32, wide: f32, rim: Rgb, play: Option<(Play, f64)>) -> Option<Vec<u8>> {
    let f = match d {
        Some(d) => figure(d)?,
        None => model_files::villager(Villager::Walrus)?,
    };
    let render = |at: (Play, u32), px: [usize; 2], scale: f32, foot: [f32; 2]| match d {
        Some(d) => {
            let paint = Paint { border: rim, ..paint_of(d.buddy.glow, d.buddy.accent) };
            draw_in(&f, d, &paint, at, px, scale, foot)
        }
        None => {
            // A move the Walrus doesn't have leaves him standing.
            let stance = Stance { clip: Some((&f.moves, at.0.clip(), (f64::from(at.1) / FRAMES) as f32)), ..Stance::default() };
            f.model.render(&Paint { border: rim, ..paint_of(Glow::Violet, Glow::Amber) }, &stance, px, scale / f.model.size, foot)
        }
    };
    // Once small, to see how far it reaches from its foot.
    const SIDE: usize = 120;
    const AT: [f32; 2] = [60.0, 105.0];
    let small = render((Play::Idle, 0), [SIDE; 2], 3.0, AT);
    let (mut up, mut out) = (1.0f32, 1.0f32);
    for (i, p) in small.as_chunks::<4>().0.iter().enumerate() {
        if p[3] > 127 {
            up = up.max(AT[1] - (i / SIDE) as f32);
            out = out.max(((i % SIDE) as f32 + 0.5 - AT[0]).abs());
        }
    }
    let scale = 3.0 * (tall / up).min(wide / 2.0 / out);
    Some(render(step(&f, play), size.map(|v| v as usize), scale, foot))
}

/// How wide a `picture` is whose square is `square` pixels.
pub fn side(d: &Dressed, square: f32) -> u32 {
    (square * (1.0 + 2.0 * room(d))).round() as u32
}

/// A picture of it for outside the window: `side` pixels square, the square a
/// drawing fills in its middle with room around it, looking to the right or,
/// with `flip`, to the left. Premultiplied RGBA.
/// Gives how many pixels of `side` that square is, too.
pub fn picture(d: &Dressed, side: u32, flip: bool, play: Option<(Play, f64)>) -> Option<(Vec<u8>, f32)> {
    let f = figure(d)?;
    let square = side as f32 / (1.0 + 2.0 * room(d));
    let foot = [side as f32 / 2.0, square_foot(d, square)];
    let mut pixels = draw(&f, d, step(&f, play), [side as usize; 2], square / SQUARE, foot);
    if !flip {
        for row in pixels.chunks_exact_mut(side as usize * 4) {
            row.as_chunks_mut::<4>().0.reverse();
        }
    }
    Some((pixels, square))
}

/// Only its shape in the square `rect`, all in one colour: who it is stays a
/// guess.
pub fn paint_shape(painter: &Painter, d: &Dressed, rect: Rect, color: Color32, pose: Pose) {
    let key = format!("{}/shape/{}", who(d), sprite::hex(color));
    sprite::paint_pixels(painter, &key, rect.width() * room(d), rect, pose, |[side, _]| {
        let (mut rgba, _) = picture(d, side, false, None)?;
        for p in rgba.as_chunks_mut::<4>().0 {
            let a = u16::from(p[3]);
            *p = [color.r(), color.g(), color.b(), 255].map(|c| (u16::from(c) * a / 255) as u8);
        }
        Some(rgba)
    });
}

/// Its head in the square `rect`: where there is no room for all of it.
pub fn paint_head(painter: &Painter, d: &Dressed, rect: Rect, alpha: f32) {
    // Room for a hat, and so the face stays the same size with one.
    let pad = rect.width() * 0.3;
    sprite::paint_pixels(painter, &format!("{}/head", who(d)), pad, rect, Pose { flip: true, alpha, ..Pose::default() }, |[side, _]| {
        let mut pixels = head_in(d, side, 1.6)?;
        round_off(&mut pixels, side, shades(d.buddy.glow).0);
        Some(pixels)
    });
}

/// Its head filling `side` pixels square: for the tray, and Discord.
pub fn head(d: &Dressed, side: u32) -> Option<Vec<u8>> {
    head_in(d, side, 1.0)
}

/// The scale and the foot that put a head in the middle of `side` pixels.
fn head_place(f: &Figure, stance: &Stance, side: u32, room: f32) -> Option<(f32, [f32; 2])> {
    let ([ex, ey], [hx, hy]) = (f.model.spot("at_eyes", stance)?, f.model.spot("at_head", stance)?);
    let across = 15.5 * f.model.hat * room;
    let (x, y) = ((ex + hx) / 2.0, ey * 0.6 + hy * 0.4);
    let scale = side as f32 / across;
    Some((scale, [side as f32 / 2.0 - x * scale, side as f32 / 2.0 + y * scale]))
}

/// A villager's head in the square `rect`, cut round at the bottom.
pub(crate) fn paint_villager_head(painter: &Painter, who: Villager, rect: Rect, pose: Pose) {
    sprite::paint_pixels(painter, &format!("3d/{who:?}/head"), rect.width() * 0.3, rect, pose, |[side, _]| {
        let f = model_files::villager(who)?;
        let stance = Stance { clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
        let (scale, foot) = head_place(&f, &stance, side, 1.9)?;
        let mut pixels = f.model.render(&paint_of(Glow::Violet, Glow::Amber), &stance, [side as usize; 2], scale, foot);
        round_off(&mut pixels, side, shades(Glow::Violet).0);
        Some(pixels)
    });
}

/// What is under a head ends in a round edge of colour `edge`.
fn round_off(pixels: &mut [u8], side: u32, edge: Rgb) {
    let (middle, reach) = (side as f32 / 2.0, side as f32 / 3.2 * 1.12);
    for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % side) as f32 + 0.5 - middle, (i as u32 / side) as f32 + 0.5 - middle);
        if y <= 0.0 || p[3] == 0 {
            continue;
        }
        let far = x.hypot(y);
        let ring = (far - reach * 0.93 + 0.5).clamp(0.0, 1.0) * f32::from(p[3]) / 255.0;
        let inside = (reach + 0.5 - far).clamp(0.0, 1.0);
        for (to, c) in p.iter_mut().zip([edge[0], edge[1], edge[2], 255]) {
            *to = ((f32::from(*to) * (1.0 - ring) + f32::from(c) * ring) * inside) as u8;
        }
    }
}

/// Its head in the middle of `side` pixels, `room` times as wide as it needs.
fn head_in(d: &Dressed, side: u32, room: f32) -> Option<Vec<u8>> {
    let f = figure(d)?;
    let stance = Stance { yaw: f.model.turn, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
    let (scale, foot) = head_place(&f, &stance, side, room)?;
    Some(draw(&f, d, (Play::Idle, 0), [side as usize; 2], scale * f.model.size, foot))
}

/// Where the feet are in a `picture`, from its top.
fn square_foot(d: &Dressed, square: f32) -> f32 {
    square * (room(d) + FEET)
}

/// How far it reaches above its feet with all it wears, in squares.
pub fn tall(d: &Dressed) -> f32 {
    static KNOWN: LazyLock<Mutex<HashMap<String, f32>>> = LazyLock::new(Default::default);
    let who = who(d);
    if let Some(tall) = KNOWN.lock().get(&who) {
        return *tall;
    }
    const SIDE: u32 = 72;
    let tall = picture(d, SIDE, true, None).map_or(FEET, |(rgba, square)| {
        let top = rgba.as_chunks::<4>().0.iter().position(|p| p[3] > 127).unwrap_or(0) as u32 / SIDE;
        square_foot(d, square) / square - top as f32 / square
    });
    KNOWN.lock().insert(who, tall);
    tall
}

/// Where a place on it is in its square (0 to 1), standing still.
pub(crate) fn spot(d: &Dressed, name: &str) -> Option<[f32; 2]> {
    let f = figure(d)?;
    let stance = Stance { yaw: f.model.turn, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
    let [x, y] = f.model.spot(name, &stance)?;
    let k = 1.0 / (SQUARE * f.model.size);
    Some([0.5 - x * k, FEET - y * k])
}

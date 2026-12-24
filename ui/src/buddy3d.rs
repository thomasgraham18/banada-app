//! The buddies as people see them: their 3D models (`model.rs`), in their own
//! two colours, with what they wear, at the moment of the move they are in.
//! In the window the graphics card draws them, as often as the Graphics
//! setting says (`smooth`), going softly from one move into the next with
//! little motions of their own on top (`living.rs`). Where it can't, and for
//! pictures outside the window, the processor does.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
};

use banada_core::{
    aura::Aura,
    buddy::{Glow, Species, Stage},
};
use eframe::egui::{mutex::Mutex, vec2, Color32, Id, Painter, Pos2, Rect, Shape};

use crate::{
    aura::{self, Around},
    buddy::{Dressed, Hat},
    gpu::{self, Shot},
    lit, living,
    look::{self, LookAt},
    model::{Held, Model, Paint, Rgb, Stance},
    model_files::{self, Figure, Villager},
    smooth::{self, Graphics},
    sprite::{self, Play, Pose},
    Item,
};

/// Pictures a second where the processor draws what moves in the window.
const FRAMES: f64 = 12.0;
/// In the square of a drawing (0 to 1): where the feet are, from its top.
pub(crate) const FEET: f32 = 104.0 / 120.0;
/// Room around that square, in squares: for a jump, a horn, spread wings, and
/// more for a tall hat.
fn room(d: &Dressed) -> f32 {
    if d.crown || matches!(d.hat, Some(Hat::ChefHat | Hat::Toque | Hat::ExplorerCap)) { 0.6 } else { 0.4 }
}
/// Room around the square of one in its aura.
const AURA_ROOM: f32 = 0.74;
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

pub(crate) fn figure(d: &Dressed) -> Option<Arc<Figure>> {
    model_files::of(d.buddy.species, d.alien, stage(d))
}

/// How big it is next to a young one of any species.
pub(crate) fn size(d: &Dressed) -> f32 {
    figure(d).map_or(1.0, |f| f.model.size) * look::of(d).map_or(1.0, look::bigger)
}

/// Its other look, `seconds` into the look's own round.
fn painted(d: &Dressed, seconds: f64) -> Option<LookAt> {
    let look = look::of(d)?;
    let name = model_files::name(d.buddy.species, d.alien);
    Some(LookAt { look, t: (seconds / look::ROUND).rem_euclid(1.0) as f32, accent: shades(d.buddy.glow).0, name })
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
    format!("3d/{}/{}/{}/{}/{:?}/{:?}/{}{}/{:?}", model_files::name(b.species, d.alien), stage(d) as u8, b.glow.word(), b.accent.word(), d.hat, d.wear, d.crown, d.star, look::of(d))
}

/// What it does, and since how many seconds.
type At = (Play, f64);

/// The moment of a `step`.
fn moment((play, step): (Play, u32)) -> At {
    (play, f64::from(step) / FRAMES)
}

/// Its colours. A little one has one only.
fn own_paint(d: &Dressed) -> Paint {
    paint_of(d.buddy.glow, if stage(d) == Stage::Hatchling { d.buddy.glow } else { d.buddy.accent })
}

/// The files of what it wears, each with its place and how much higher.
fn things(w: &Worn) -> Vec<(Arc<Model>, &'static str, f32)> {
    w.on.iter().filter_map(|(file, place, higher)| Some((model_files::thing(file)?, *place, *higher))).collect()
}

/// It, looking to the left as its model does, `scale` pixels to a unit of a size 1 model, its feet at `foot`.
fn draw(f: &Figure, d: &Dressed, at: At, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    draw_in(f, d, &own_paint(d), at, None, None, None, px, scale, foot)
}

#[allow(clippy::too_many_arguments)]
fn draw_in(f: &Figure, d: &Dressed, paint: &Paint, (play, t): At, from: Option<(Held, f32)>, aura: Option<(&Around, f64)>, clock: Option<f64>, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    let w = worn(d, f);
    let aura = aura.map(|(a, time)| (a, a.at(time)));
    let things = things(&w);
    let stance = Stance {
        yaw: f.model.turn,
        clip: Some((&f.moves, play.clip(), t as f32)),
        from,
        without: &w.without,
        worn: things.iter().map(|(m, place, higher)| (&**m, *place, *higher)).collect(),
        scarf: w.scarf,
        around: aura.as_ref().map(|(a, held)| (&*a.model, held)),
        // Where nothing keeps time for it, the look goes by the move's.
        look: painted(d, clock.unwrap_or(t)),
        ..Stance::default()
    };
    f.model.render(paint, &stance, px, scale / f.model.size, foot)
}

/// One posed, for the graphics card: it and what it wears.
pub(crate) struct Picture {
    pub layers: Vec<(Arc<Model>, Vec<[f32; 4]>)>,
    pub border: Rgb,
    pub size: f32,
}

/// For `lit`, which lays it out in a scene itself.
pub(crate) fn picture_of(who: crate::lit::Who, f: &Figure, held: &Held, yaw: f32) -> Picture {
    let (paint, w) = match who {
        crate::lit::Who::Buddy(d) => (own_paint(d), worn(d, f)),
        crate::lit::Who::Villager(_) => (paint_of(Glow::Violet, Glow::Amber), Worn::default()),
    };
    let stance = Stance { yaw, without: &w.without, scarf: w.scarf, ..Stance::default() };
    Picture { layers: f.model.layers(&paint, &stance, held, &things(&w)), border: paint.border, size: f.model.size }
}

/// Can the graphics card draw it? Things in a finish are recoloured pixel by
/// pixel, on the processor.
fn live(painter: &Painter) -> bool {
    gpu::works() && crate::finish::current(painter.ctx()).is_none()
}

/// Its aura's moment at `time`; when it stops (`None`), the last one.
fn aura_moment(painter: &Painter, who: &str, side: f32, time: Option<f64>) -> f64 {
    let id = Id::unique(("banada-aura", who, side as u32));
    painter.ctx().data_mut(|data| match time {
        Some(t) => {
            data.insert_temp(id, t);
            t
        }
        None => data.get_temp(id).unwrap_or(aura::STILL),
    })
}

/// Draw it in the square `rect`. False: it has no model. `aura`: in its aura
/// too, that many seconds in (`None`: it keeps still).
pub(crate) fn paint(painter: &Painter, d: &Dressed, rect: Rect, pose: Pose, aura: Option<Option<f64>>) -> bool {
    let Some(f) = figure(d) else { return false };
    let aura = aura.zip(d.buddy.aura.as_ref());
    let pad = rect.width() * if aura.is_some() { room(d).max(AURA_ROOM) } else { room(d) };
    // Unless it's mirrored it looks to the right.
    let play = pose.play;
    let pose = Pose { flip: !pose.flip, ..pose };
    let who = who(d);
    // Its picture is turned round when it looks to the right; its aura isn't.
    let aura = aura.map(|(time, a)| (time, around(&f, a, pose.flip), format!("{who}/{a:?}{}", pose.flip)));
    let key = aura.as_ref().map_or(&who, |(_, _, key)| key);
    if live(painter) && look::of(d).is_none() {
        // In a scene's light, unless the player's Graphics setting goes without.
        let around = lit::take(painter.ctx()).filter(|_| smooth::graphics() != Graphics::Potato);
        let foot_at = rect.min + vec2(rect.width() / 2.0, rect.height() * FEET);
        let unit = rect.height() / SQUARE / f.model.size;
        let lit = around.map(|a| a.lit(foot_at, unit, pose.flip));
        let mut thrown = None;
        sprite::paint_live(painter, key, pad, rect, pose, |px, off| {
            let point = px[1] as f32 / (rect.height() + 2.0 * pad);
            let foot = [px[0] as f32 / 2.0 + off[0], (pad + rect.height() * FEET) * point + off[1]];
            let scale = rect.height() * point / SQUARE / f.model.size;
            let held = living::hold(painter.ctx(), &who, px, &f, play.map(|(play, t)| (play.clip(), t)), (Play::Idle.clip(), 0.0), Some(living::Spot { foot: rect.min + vec2(rect.width() / 2.0, rect.height() * FEET), scale: rect.height() / SQUARE / f.model.size * if pose.flip { -1.0 } else { 1.0 }, yaw: f.model.turn }));
            let w = worn(d, &f);
            let stance = Stance { yaw: f.model.turn, without: &w.without, scarf: w.scarf, ..Stance::default() };
            let paint = own_paint(d);
            let mut layers = f.model.layers(&paint, &stance, &held, &things(&w));
            // Its aura is light: it throws no shadow.
            let solid = layers.len();
            if let Some((time, around, _)) = &aura {
                layers.push(around.model.layer(&around.at(aura_moment(painter, &who, rect.width(), *time)), &paint));
            }
            let kind = match lit {
                Some(lit) => {
                    thrown = Some((layers[..solid].to_vec(), lit));
                    gpu::Kind::Lit { lit, shadows: (smooth::graphics() == Graphics::HighEnd).then(Vec::new), weightless: layers.len() - solid }
                }
                None => gpu::Kind::Plain,
            };
            Shot { layers, px, scale, foot, border: paint.border, tint: ([0; 3], 0.0), fine: gpu::fineness(px, scale * f.model.size), kind }
        });
        // Its shadow, under everything that stands.
        if let Some((around, (layers, lit))) = around.zip(thrown) {
            if let Some(fire) = lit.fire {
                let (lay, dark) = lit::lay(&fire);
                let ground = lit::ground_rect(foot_at, unit);
                let shadow = sprite::live_shapes(painter, &format!("{key}/ground/{}", foot_at.x as i32), 0.0, ground, Pose { flip: pose.flip, ..Pose::default() }, |px, off| {
                    let point = px[1] as f32 / ground.height();
                    let x = (foot_at.x - ground.left()) * point;
                    let foot = [if pose.flip { px[0] as f32 - x } else { x } + off[0], (foot_at.y - ground.top()) * point + off[1]];
                    let scale = unit * point;
                    Shot { layers, px, scale, foot, border: [0; 3], tint: ([0; 3], 0.0), fine: 1, kind: gpu::Kind::Ground { lay, dark } }
                });
                if let Some(shadow) = shadow {
                    let mut shadow = Shape::Vec(shadow.into());
                    shadow.translate(around.shift);
                    painter.set(around.slot, shadow);
                }
            }
        }
        return true;
    }
    let at = step(&f, play);
    // A look moves even where the buddy doesn't.
    let clock = look::of(d).map(|_| {
        painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(1.0 / FRAMES));
        let time = painter.ctx().input(|i| i.time);
        ((time * FRAMES) as u64 % (look::ROUND * FRAMES) as u64) as f64 / FRAMES
    });
    // Its aura keeps still here: only its own moves come round again and can be kept.
    sprite::paint_moving(painter, key, &format!("{:?}{}/{clock:?}", at.0, at.1), pad, rect, pose, |[wide, high]| {
        let point = high as f32 / (rect.height() + 2.0 * pad);
        let foot = [wide as f32 / 2.0, (pad + rect.height() * FEET) * point];
        let aura = aura.as_ref().map(|(_, around, _)| (&**around, clock.unwrap_or(aura::STILL)));
        Some(draw_in(&f, d, &own_paint(d), moment(at), None, aura, clock, [wide as usize, high as usize], rect.height() * point / SQUARE, foot))
    });
    true
}

/// Is this villager still in the middle of its move `clip`, `t` seconds in?
pub(crate) fn villager_plays(who: Villager, clip: &str, t: f64) -> bool {
    model_files::villager(who).is_some_and(|f| f.moves.length(clip).is_some_and(|l| t < f64::from(l)))
}

/// One of the villagers, `scale` points to a unit of its model (a buddy is
/// about 17 high), looking straight ahead, its feet `under` units below `foot`,
/// `t` seconds into its move `clip`. Unless `moves`, it stays at that moment.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_villager(painter: &Painter, who: Villager, clip: &str, t: f64, moves: bool, foot: Pos2, scale: f32, under: f32, pose: Pose) {
    let Some(f) = model_files::villager(who) else { return };
    let (wide, high) = (34.0 * scale, 27.0 * scale);
    let ground = foot + vec2(0.0, under * scale);
    let rect = Rect::from_min_max(ground - vec2(wide / 2.0, high), ground + vec2(wide / 2.0, 2.0 * scale));
    let key = format!("3d/{who:?}");
    // The cats have four legs: seen a little from the side, as their files say, and edged in cyan.
    let (yaw, glow) = match who {
        Villager::Ellie | Villager::Hunter => (f.model.turn, Glow::Cyan),
        _ => (Stance::default().yaw, Glow::Violet),
    };
    let paint = paint_of(glow, Glow::Amber);
    if live(painter) {
        sprite::paint_live(painter, &key, 0.0, rect, pose, |px, off| {
            let point = px[1] as f32 / rect.height();
            let foot = [px[0] as f32 / 2.0 + off[0], (ground.y - rect.top()) * point + off[1]];
            let held = living::hold(painter.ctx(), &key, px, &f, moves.then_some((clip, t)), (clip, t), Some(living::Spot { foot: ground, scale: scale * if pose.flip { -1.0 } else { 1.0 }, yaw }));
            let layers = f.model.layers(&paint, &Stance { yaw, ..Stance::default() }, &held, &[]);
            Shot { layers, px, scale: scale * point, foot, border: paint.border, tint: ([0; 3], 0.0), fine: gpu::fineness(px, scale * point * f.model.size), kind: gpu::Kind::Plain }
        });
        return;
    }
    let last = f.moves.length(clip).map_or(1, |l| (f64::from(l) * FRAMES).round().max(1.0) as u64);
    let step = (t.max(0.0) * FRAMES) as u64 % last;
    sprite::paint_moving(painter, &key, &format!("{clip}{step}"), 0.0, rect, pose, |[wide, high]| {
        let point = high as f32 / rect.height();
        let stance = Stance { yaw, clip: Some((&f.moves, clip, (step as f64 / FRAMES) as f32)), ..Stance::default() };
        let feet = [wide as f32 / 2.0, (ground.y - rect.top()) * point];
        Some(f.model.render(&paint, &stance, [wide as usize, high as usize], scale * point, feet))
    });
}

/// How a `fitted` one stands in its picture: `size` pixels, its foot, how high
/// and wide it may be; the colour of its edge; and all of it drawn towards a
/// colour, by how much.
pub(crate) struct Fit {
    pub size: [u32; 2],
    pub foot: [f32; 2],
    pub tall: f32,
    pub wide: f32,
    pub rim: Rgb,
    pub tint: (Rgb, f32),
}

/// A move, and how much of standing still is mixed in: 1 at its start and
/// end, so it comes out of standing and goes back into it.
pub(crate) type Mixed = (Play, f64, f32);

fn fitted_figure(d: Option<&Dressed>) -> Option<Arc<Figure>> {
    match d {
        Some(d) => figure(d),
        None => model_files::villager(Villager::Walrus),
    }
}

/// Its pose for `play`, a loop going round.
fn mixed(f: &Figure, yaw: f32, play: Option<Mixed>) -> Held {
    let still = f.model.hold(&Stance { yaw, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() });
    let Some((play, t, left)) = play else { return still };
    let t = living::within(f, play.clip(), t);
    f.model.hold(&Stance { yaw, clip: Some((&f.moves, play.clip(), t)), from: Some((still, left)), ..Stance::default() })
}

fn fitted_paint(d: Option<&Dressed>, rim: Rgb) -> Paint {
    let own = d.map_or(paint_of(Glow::Violet, Glow::Amber), |d| paint_of(d.buddy.glow, d.buddy.accent));
    Paint { border: rim, ..own }
}

/// Pixels to a unit of a size 1 model that make it as large as `fit` lets it be.
fn fitted_scale(d: Option<&Dressed>, f: &Figure, fit: &Fit) -> f32 {
    static KNOWN: LazyLock<Mutex<HashMap<String, (f32, f32)>>> = LazyLock::new(Default::default);
    let who = d.map_or_else(|| "walrus".to_owned(), who);
    let known = KNOWN.lock().get(&who).copied();
    let (up, out) = known.unwrap_or_else(|| {
        // Once small, to see how far it reaches from its foot.
        const SIDE: usize = 120;
        const AT: [f32; 2] = [60.0, 105.0];
        let small = fitted_pixels(d, f, &fitted_paint(d, fit.rim), None, [SIDE; 2], 3.0, AT);
        let (mut up, mut out) = (1.0f32, 1.0f32);
        for (i, p) in small.as_chunks::<4>().0.iter().enumerate() {
            if p[3] > 127 {
                up = up.max(AT[1] - (i / SIDE) as f32);
                out = out.max(((i % SIDE) as f32 + 0.5 - AT[0]).abs());
            }
        }
        KNOWN.lock().insert(who, (up, out));
        (up, out)
    });
    3.0 * (fit.tall / up).min(fit.wide / 2.0 / out)
}

fn fitted_pixels(d: Option<&Dressed>, f: &Figure, paint: &Paint, play: Option<Mixed>, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    let yaw = if d.is_some() { f.model.turn } else { 0.0 };
    // The pose whole, as `from` with nothing else left.
    let held = Some((mixed(f, yaw, play), 1.0));
    match d {
        Some(d) => draw_in(f, d, paint, (Play::Idle, 0.0), held, None, None, px, scale, foot),
        None => f.model.render(paint, &Stance { from: held, ..Stance::default() }, px, scale / f.model.size, foot),
    }
}

/// A buddy (or, with `None`, Mr. Walrus) standing in a picture as large as
/// `fit` lets it be. With `play` it is at that moment of the move, as large as
/// it stands idle.
pub(crate) fn fitted(d: Option<&Dressed>, fit: &Fit, play: Option<Mixed>) -> Option<Vec<u8>> {
    let f = fitted_figure(d)?;
    let mut rgba = fitted_pixels(d, &f, &fitted_paint(d, fit.rim), play, fit.size.map(|v| v as usize), fitted_scale(d, &f, fit), fit.foot);
    let (fill, mix) = fit.tint;
    for p in rgba.as_chunks_mut::<4>().0 {
        if p[3] == 255 && p[..3] == fit.rim {
            continue;
        }
        let a = f32::from(p[3]) / 255.0;
        for (to, c) in p.iter_mut().zip(fill) {
            *to = (f32::from(*to) * (1.0 - mix) + f32::from(c) * a * mix) as u8;
        }
    }
    Some(rgba)
}

/// `fitted`, drawn by the graphics card in `rect` with `pad` around it. False:
/// it can't, or there is no model.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_fitted(painter: &Painter, key: &str, d: Option<&Dressed>, pad: f32, rect: Rect, pose: Pose, play: Option<Mixed>, fit: impl FnOnce([u32; 2]) -> Fit) -> bool {
    let Some(f) = fitted_figure(d).filter(|_| live(painter) && d.is_none_or(|d| look::of(d).is_none())) else { return false };
    sprite::paint_live(painter, key, pad, rect, pose, |px, off| {
        let fit = fit(px);
        let scale = fitted_scale(d, &f, &fit) / f.model.size;
        let paint = fitted_paint(d, fit.rim);
        let yaw = if d.is_some() { f.model.turn } else { 0.0 };
        let held = mixed(&f, yaw, play);
        let w = d.map(|d| worn(d, &f)).unwrap_or_default();
        let stance = Stance { yaw, without: &w.without, scarf: w.scarf, ..Stance::default() };
        let layers = f.model.layers(&paint, &stance, &held, &things(&w));
        let foot = [fit.foot[0] + off[0], fit.foot[1] + off[1]];
        Shot { layers, px, scale, foot, border: fit.rim, tint: fit.tint, fine: gpu::fineness(px, scale * f.model.size), kind: gpu::Kind::Plain }
    });
    true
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
    picture_from(d, side, flip, play.unwrap_or((Play::Idle, 0.0)), None)
}

/// `picture`, still partly as it was at another moment, by how much (1 to 0).
pub fn picture_from(d: &Dressed, side: u32, flip: bool, (play, t): (Play, f64), from: Option<((Play, f64), f32)>) -> Option<(Vec<u8>, f32)> {
    let f = figure(d)?;
    let at = |play: Play, t: f64| (play, f64::from(living::within(&f, play.clip(), t)));
    let from = from.map(|((play, t), left)| {
        let clip = Some((&f.moves, play.clip(), at(play, t).1 as f32));
        (f.model.hold(&Stance { clip, ..Stance::default() }), left)
    });
    let square = side as f32 / (1.0 + 2.0 * room(d));
    let foot = [side as f32 / 2.0, square_foot(d, square)];
    let mut pixels = draw_in(&f, d, &own_paint(d), at(play, t), from, None, None, [side as usize; 2], square / SQUARE, foot);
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

/// What is under a head ends in a round edge of colour `edge`, and what the
/// picture's sides would cut is left out.
fn round_off(pixels: &mut [u8], side: u32, edge: Rgb) {
    let (middle, reach) = (side as f32 / 2.0, side as f32 / 3.2 * 1.12);
    let cut = [0, side - 1].map(|x| (0..side / 2).any(|y| pixels[((y * side + x) * 4 + 3) as usize] > 0));
    for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % side) as f32 + 0.5 - middle, (i as u32 / side) as f32 + 0.5 - middle);
        if p[3] == 0 {
            continue;
        }
        if y <= 0.0 {
            // A wing or a tail behind it that the picture's side would cut.
            if cut[usize::from(x > 0.0)] && x.abs() > reach {
                *p = [0; 4];
            }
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
    Some(draw(&f, d, (Play::Idle, 0.0), [side as usize; 2], scale * f.model.size, foot))
}

/// Where the feet are in a `picture`, from its top.
pub(crate) fn square_foot(d: &Dressed, square: f32) -> f32 {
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

/// Its aura, made to fit it. `mirrored`: for a picture shown the other way round.
fn around(f: &Figure, aura: &Aura, mirrored: bool) -> Arc<Around> {
    let aura = aura.tidy();
    Around::of(&aura, aura::steps(&aura), f.girth(), f.model.size, mirrored)
}

/// It in its aura, `time` seconds in, in a picture of `px` pixels, `scale`
/// pixels to a unit of a young one, its feet at `foot`, looking to the left:
/// drawn by the processor.
pub fn in_aura(d: &Dressed, play: Play, time: f64, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Option<Vec<u8>> {
    let f = figure(d)?;
    let around = d.buddy.aura.as_ref().map(|a| around(&f, a, false));
    let t = living::within(&f, play.clip(), time);
    Some(draw_in(&f, d, &own_paint(d), (play, f64::from(t)), None, around.as_ref().map(|a| (&**a, time)), None, px, scale, foot))
}

/// Whether any of it in its aura is cut off by the edge of its picture.
#[cfg(test)]
pub(crate) fn cut_off(d: &Dressed, time: f64) -> bool {
    let square = 48.0;
    let side = (square * (1.0 + 2.0 * AURA_ROOM)) as usize;
    let rgba = in_aura(d, Play::Idle, time, [side; 2], square / SQUARE, [side as f32 / 2.0, square * (AURA_ROOM + FEET)]).unwrap();
    rgba.as_chunks::<4>().0.iter().enumerate().any(|(i, p)| p[3] > 0 && (i < side || i >= side * (side - 1) || i % side == 0 || i % side == side - 1))
}

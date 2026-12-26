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
    aura::Signature,
    buddy::{Glow, Species, Stage},
};
use eframe::egui::{emath::{Rot2, TSTransform}, mutex::Mutex, pos2, vec2, Color32, Context, Id, LayerId, Painter, Pos2, Rect, Shape, Vec2};

use crate::{
    aura::{self, Edge, Stand},
    dance,
    emote::Emote,
    buddy::{Dressed, Hat},
    gpu::{self, Shot},
    lit, living,
    look::{self, LookAt},
    model::{Held, Lies, Model, Move, Paint, Put, Rgb, Stance, Stroke, BORDER},
    model_files::{self, Figure, Villager},
    smooth::{self, Graphics},
    sprite::{self, Play, Pose, Room},
    Item,
};

/// Pictures a second where the processor draws what moves in the window.
const FRAMES: f64 = 12.0;
/// In the square of a drawing (0 to 1): where the feet are, from its top.
pub(crate) const FEET: f32 = 104.0 / 120.0;
/// Room around that square, in squares: for a jump, a horn, spread wings, and
/// more for a tall hat. A tall one or one with wide wings needs more of it.
fn room(d: &Dressed) -> f32 {
    let hat = d.crown || matches!(d.hat, Some(Hat::ChefHat | Hat::Toque | Hat::ExplorerCap));
    let own = figure(d).map_or(0.0, |f| {
        let [left, _, right, top] = f.model.bounds.map(|v| v / (SQUARE * f.model.size));
        // Its hops, and its swinging about.
        (top - FEET + HOP).max(right.max(-left) - 0.5 + HOP / 2.0)
    });
    // A crown sits on top of the hat.
    let on_top = match (hat, d.crown && d.hat.is_some()) {
        (_, true) => 0.44,
        (true, _) => 0.26,
        _ => 0.0,
    };
    if hat { 0.6 } else { 0.4f32 }.max(own + on_top)
}
/// How high its liveliest move takes it, in squares.
const HOP: f32 = 0.3;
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

/// What it wears: each thing's file, and where it goes.
/// Then the places where its own things make room, and its own scarf's
/// colours: a scarf is worn as its own, which fits every neck.
#[derive(Default)]
struct Worn {
    on: Vec<(&'static str, Put)>,
    without: Vec<&'static str>,
    scarf: Option<[[Rgb; 3]; 2]>,
}

const RED: [Rgb; 3] = [[0xb8, 0x43, 0x3f], [0xef, 0x6a, 0x5b], [0xff, 0x95, 0x83]];
const CREAM: [Rgb; 3] = [[0xc9, 0xbf, 0xd0], [0xff, 0xf3, 0xe0], [0xff, 0xff, 0xff]];

/// The youngest megalodon lies on its ice: a whole scarf's end would be under it.
fn short_scarf(d: &Dressed) -> bool {
    d.buddy.species == Species::Megalodon && stage(d) == Stage::Hatchling
}

fn worn(d: &Dressed, f: &Figure) -> Worn {
    let mut w = Worn::default();
    // A crab has its eyes on top, and its neck underneath.
    let crab = d.buddy.species == Species::Crab && !f.model.fits("toque");
    let (head, neck) = if crab { (6.0, 2.0) } else { (0.0, 0.0) };
    let mut put = |file, place, own, higher| {
        w.on.push((file, Put { place, like: file, higher }));
        w.without.push(own);
    };
    match d.hat {
        Some(Hat::Toque) => put("toque", "at_head", "head", head),
        Some(Hat::ChefHat) => put("chef_hat", "at_head", "head", head),
        Some(Hat::ExplorerCap) => put("explorer_cap", "at_head", "head", head),
        Some(Hat::Visor) => put("visor", "at_head", "head", head),
        Some(Hat::Goggles) => {
            put("goggles", "at_eyes", "eyes", 0.0);
            put("goggles_strap", "at_eyes", "eyes", 0.0);
        }
        Some(Hat::Lantern) => put("lantern", "at_hand_r", "hand", 0.0),
        Some(Hat::Scarf) if !f.model.wears("neck") && !short_scarf(d) => put("scarf", "at_neck", "neck", neck),
        Some(Hat::Scarf) | None => {}
    }
    match d.wear {
        Some(Item::BowTie) => put("bow_tie", "at_neck", "neck", neck),
        Some(Item::SnowShades) => {
            put("shades", "at_eyes", "eyes", 0.0);
            put("shades_arms", "at_eyes", "eyes", 0.0);
        }
        Some(Item::Earmuffs) => put("earmuffs", "at_head", "head", head),
        Some(Item::AuroraScarf) if !f.model.wears("neck") && !short_scarf(d) => put("aurora_scarf", "at_neck", "neck", neck),
        _ => {}
    }
    if short_scarf(d) {
        // The same scarf with less of an end, fitted where the whole one would be.
        let file = match (d.hat, d.wear) {
            (_, Some(Item::AuroraScarf)) => Some(("aurora_scarf_short", "aurora_scarf")),
            (Some(Hat::Scarf), _) => Some(("scarf_short", "scarf")),
            _ => None,
        };
        if let Some((file, like)) = file {
            w.on.push((file, Put { place: "at_neck", like, higher: 0.0 }));
            w.without.push("neck");
        }
    }
    if d.crown {
        // On top of whatever hat it has, and as that sits.
        let (like, higher) = match (d.hat, d.wear) {
            (Some(Hat::ChefHat), _) => ("chef_hat", 5.8),
            (Some(Hat::Toque), _) => ("toque", 4.4),
            (Some(Hat::ExplorerCap), _) => ("explorer_cap", 1.8),
            (_, Some(Item::Earmuffs)) => ("earmuffs", 1.2),
            _ => ("crown", 0.0),
        };
        w.on.push((if d.star { "night_crown" } else { "crown" }, Put { place: "at_head", like, higher: head + higher }));
        w.without.push("head");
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

/// This buddy's emote in what it wears, once it is worked out.
fn emote_routine(d: &Dressed, f: &Arc<Figure>, emote: Emote) -> Option<Arc<crate::emote::Routine>> {
    let who = format!("{}/{}/{:?}/{:?}/{}{}", model_files::name(d.buddy.species, d.alien), stage(d) as u8, d.hat, d.wear, d.crown, d.star);
    crate::emote::routine(&who, f, || things(&worn(d, f)), emote)
}

/// This buddy's emote in what it wears, worked out here and now (a second or
/// two): for films and checks.
pub fn emote_make(d: &Dressed, emote: Emote) -> Option<crate::emote::Routine> {
    let f = figure(d)?;
    Some(crate::emote::Routine::make(&f, &things(&worn(d, &f)), emote))
}

/// Can this buddy do this emote right now? The first time it is asked, the
/// emote starts being worked out for it (a second or two): ask again.
pub fn emote_ready(d: &Dressed, emote: Emote) -> bool {
    figure(d).is_some_and(|f| emote_routine(d, &f, emote).is_some())
}

/// Does it stand on four legs? Then it hops where one on two pumps a fist.
pub fn four_legged(d: &Dressed) -> bool {
    figure(d).is_some_and(|f| f.model.has("neck"))
}

/// Start working out everything on the wheel for this buddy, and what it
/// does by itself at a table, so each plays at once.
pub fn emote_warm(d: &Dressed) {
    if let Some(f) = figure(d) {
        // The last asked for is made first.
        for emote in [Emote::Smile, Emote::Shrug, Emote::Hop].into_iter().chain(Emote::WHEEL.into_iter().rev()) {
            emote_routine(d, &f, emote);
        }
    }
}

/// How much room around its square a dancing one takes, in the square's widths.
const DANCE_ROOM: f32 = 0.5;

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
fn things(w: &Worn) -> Vec<(Arc<Model>, Put)> {
    w.on.iter().filter_map(|(file, put)| Some((model_files::thing(file)?, *put))).collect()
}

/// It, looking to the left as its model does, `scale` pixels to a unit of a size 1 model, its feet at `foot`.
fn draw(f: &Figure, d: &Dressed, at: At, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    draw_in(f, d, &own_paint(d), at, None, None, None, 0.0, px, scale, foot)
}

#[allow(clippy::too_many_arguments)]
fn draw_in(f: &Figure, d: &Dressed, paint: &Paint, at: At, from: Option<(Held, f32)>, clock: Option<f64>, edge: Option<Edge>, snow: f32, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    draw_laid(f, d, paint, at, from, Lies::default(), clock, edge, snow, px, scale, foot)
}

#[allow(clippy::too_many_arguments)]
fn draw_laid(f: &Figure, d: &Dressed, paint: &Paint, (play, t): At, from: Option<(Held, f32)>, lies: Lies, clock: Option<f64>, edge: Option<Edge>, snow: f32, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    #[cfg(test)]
    tests::PROCESSOR.with(|n| n.set(n.get() + 1));
    let w = worn(d, f);
    let things = things(&w);
    let stance = Stance {
        yaw: f.model.turn,
        lies,
        clip: Some((&f.moves, play.clip(), t as f32)),
        from,
        without: &w.without,
        worn: things.iter().map(|(m, put)| (&**m, *put)).collect(),
        scarf: w.scarf,
        // Where nothing keeps time for it, the look goes by the move's.
        look: painted(d, clock.unwrap_or(t)),
        edge,
        snow,
        ..Stance::default()
    };
    f.model.render(paint, &stance, px, scale / f.model.size, foot)
}

/// Pictures a second of an emote where the processor draws it. Films set it higher.
pub static EMOTE_RATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(FRAMES as u32);

/// It at one moment of an emote, where the processor draws it.
#[allow(clippy::too_many_arguments)]
fn draw_step(f: &Figure, d: &Dressed, paint: &Paint, step: &dance::Step, stood: f64, edge: Option<Edge>, snow: f32, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
    let w = worn(d, f);
    let things = things(&w);
    let stance = Stance {
        yaw: f.model.turn + step.turn,
        clip: Some((&f.moves, Play::Idle.clip(), stood as f32)),
        moves: step.moves.clone(),
        without: &w.without,
        worn: things.iter().map(|(m, put)| (&**m, *put)).collect(),
        scarf: w.scarf,
        look: painted(d, stood),
        edge,
        snow,
        ..Stance::default()
    };
    f.model.render(paint, &stance, px, scale / f.model.size, foot)
}

/// The moment of its idle at which an emote began: it stands like that under
/// the whole emote, so that it starts from where it was. `play`: what it was
/// doing, and the time now.
fn began(play: Option<(Play, f64)>, emote: Option<(Emote, f64)>) -> f64 {
    match (play, emote) {
        (Some((Play::Idle, now)), Some((_, t))) => (now - t).max(0.0),
        _ => 0.0,
    }
}

/// One posed, for the graphics card: it and what it wears.
pub(crate) struct Picture {
    pub layers: Vec<(Arc<Model>, Vec<[f32; 4]>)>,
    pub border: Rgb,
    pub size: f32,
    /// Its other look, and what `extras` needs for it.
    pub look: Option<LookAt>,
    pub yaw: f32,
    pub held: Held,
}

/// The soft shadow under card and table buddies, not yet approved by Thomas:
/// `false` takes it away.
const SOFT_UNDER: bool = true;

/// The soft shadow a buddy stands on where no scene lays one (the card, a
/// table): its feet at `ground`, `size` its square's side, `up` how far off the
/// ground it is held. The higher, the smaller and fainter.
pub fn paint_contact(painter: &Painter, ground: Pos2, size: f32, up: f32) {
    if !SOFT_UNDER || smooth::graphics() == Graphics::Potato {
        return;
    }
    let near = 1.0 / (1.0 + up.max(0.0) / size.max(1.0) * 1.5);
    let half = vec2(0.44, 0.095) * size * (0.6 + 0.4 * near);
    let dark = |share: f32| Color32::from_black_alpha((share * near * 255.0) as u8);
    const ROUND: u32 = 32;
    let mut mesh = eframe::egui::Mesh::default();
    mesh.colored_vertex(ground, dark(0.8));
    for (ring, (out, share)) in [(0.6, 0.6), (1.0, 0.0)].into_iter().enumerate() {
        for i in 0..ROUND {
            let (sin, cos) = (i as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(ground + vec2(cos * half.x, sin * half.y) * out, dark(share));
            let (a, b) = (1 + i, 1 + (i + 1) % ROUND);
            if ring == 0 {
                mesh.add_triangle(0, a, b);
            } else {
                mesh.add_triangle(a, a + ROUND, b + ROUND);
                mesh.add_triangle(a, b + ROUND, b);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// For `lit`, which lays it out in a scene itself.
pub(crate) fn picture_of(ctx: &Context, who: crate::lit::Who, f: &Figure, held: &Held, yaw: f32) -> Picture {
    let (paint, w) = match who {
        crate::lit::Who::Buddy(d) => (own_paint(d), worn(d, f)),
        crate::lit::Who::Villager(_) => (paint_of(Glow::Violet, Glow::Amber), Worn::default()),
    };
    let look = match who {
        crate::lit::Who::Buddy(d) => worn_look(ctx, d),
        crate::lit::Who::Villager(_) => None,
    };
    let stance = Stance { yaw, without: &w.without, scarf: w.scarf, look, ..Stance::default() };
    let border = if look.is_some() { LOOK_EDGE } else { paint.border };
    Picture { layers: f.model.layers(&paint, &stance, held, &things(&w)), border, size: f.model.size, look, yaw, held: held.clone() }
}

/// The outline of one in a look: white (the third's goes through the rainbow).
const LOOK_EDGE: Rgb = [255; 3];

/// Its look at this frame, for the graphics card. A look moves even where the
/// buddy doesn't, so this asks for the next frame.
fn worn_look(ctx: &Context, d: &Dressed) -> Option<LookAt> {
    look::of(d)?;
    if smooth::watched(ctx) {
        smooth::next(ctx);
    }
    painted(d, ctx.input(|i| i.time))
}

/// What the graphics card draws on a look besides its parts: the third one's
/// rainbow outline and its stars.
pub(crate) fn extras(model: &Model, look: Option<LookAt>, yaw: f32, lies: Lies, held: &Held, scale: f32, foot: [f32; 2]) -> (Option<f32>, Vec<Stroke>) {
    match look.filter(|l| l.look == 3) {
        Some(l) => (Some(l.t), model.stars(&l, yaw, lies, held, scale, foot)),
        None => (None, Vec::new()),
    }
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

fn snow_id() -> Id {
    Id::unique("banada-buddy-snow")
}

/// Draw what `draw` draws with this much snow settled on its buddies.
pub(crate) fn snowed(ctx: &eframe::egui::Context, amount: f32, draw: impl FnOnce()) {
    // In steps, so a picture is kept a while.
    ctx.data_mut(|d| d.insert_temp(snow_id(), (amount * 16.0).round() / 16.0));
    draw();
    ctx.data_mut(|d| d.insert_temp(snow_id(), 0.0f32));
}

/// The room round a square `wide` in which it dances or does an emote: at
/// least `DANCE_ROOM`, and whole pixels more than the `pad` it has at rest.
fn move_room(pad: f32, wide: f32, ppp: f32) -> f32 {
    pad + ((wide * DANCE_ROOM - pad).max(0.0) * ppp).ceil() / ppp
}

fn solid_id() -> Id {
    Id::unique("banada-buddy-solid-edge")
}

/// Draw what `draw` draws with the solid outline round its buddies, also in an
/// aura (whose light otherwise runs along the outline). The rest of the aura
/// stays.
pub fn solid_edge(ctx: &eframe::egui::Context, draw: impl FnOnce()) {
    ctx.data_mut(|d| d.insert_temp(solid_id(), true));
    draw();
    ctx.data_mut(|d| d.insert_temp(solid_id(), false));
}

/// How much wider and lower a landing makes it, at most.
const SQUASH: f32 = 0.12;

/// 0 to 1: how much it gives, having just landed, from a jump in its move or
/// from a fall out of the hand.
fn squash(ctx: &eframe::egui::Context, d: &Dressed, f: &Figure, rect: Rect, pose: &Pose) -> f32 {
    let jumped = pose.play.map_or(0.0, |(play, t)| f.moves.landing(play.clip(), t as f32));
    let id = Id::unique(("banada-buddy-landing", who(d), rect.width().round() as i32));
    let now = ctx.input(|i| i.time);
    // Whether it was off the ground, and when it last came down.
    let (up, landed): (bool, Option<f64>) = ctx.data(|data| data.get_temp(id)).unwrap_or_default();
    let in_air = pose.lifted || pose.up > 0.5;
    let landed = if up && !in_air { Some(now) } else { landed };
    let since = landed.map(|at| (now - at) as f32).filter(|since| (0.0..crate::model::LANDING).contains(since));
    if up != in_air || since.is_some() {
        ctx.data_mut(|data| data.insert_temp(id, (in_air, landed)));
    }
    if since.is_some() {
        ctx.request_repaint();
    }
    jumped.max(since.map_or(0.0, |since| (std::f32::consts::PI * since / crate::model::LANDING).sin()))
}

/// Draw it in the square `rect`. False: it has no model. `aura`: in its aura
/// too, that many seconds in (`None`: it keeps still).
pub(crate) fn paint(painter: &Painter, d: &Dressed, rect: Rect, mut pose: Pose, aura: Option<Option<f64>>) -> bool {
    let Some(f) = figure(d) else { return false };
    let give = squash(painter.ctx(), d, &f, rect, &pose);
    pose.scale = eframe::egui::vec2(pose.scale.x * (1.0 + SQUASH * give), pose.scale.y * (1.0 - SQUASH * give));
    let aura = aura.zip(d.buddy.aura.as_ref());
    let pad = rect.width() * if aura.is_some() { room(d).max(AURA_ROOM) } else { room(d) };
    // The room it has standing still.
    let rest_pad = pad;
    // It gets up on its hind legs and jumps.
    // The extra room is whole pixels, so that the picture keeps lying on the
    // pixels it lay on at rest: as sharp, and where it stood.
    let pad = if pose.dance.is_some() || pose.emote.is_some() { move_room(pad, rect.width(), painter.ctx().pixels_per_point()) } else { pad };
    // Unless it's mirrored it looks to the right.
    let play = pose.play;
    let pose = Pose { flip: !pose.flip, ..pose };
    let who = who(d);
    let lies = lies(pose);
    let lights = aura.map(|(time, a)| {
        let mut at = stand(&f, rect);
        let ring = a.tidy().shape.signature() == Signature::GroundMark;
        // Turned over in its room or lying down, its aura stays around its middle.
        if pose.room.is_some() || pose.lies > 0.0 {
            let (sin, cos) = pose.angle.sin_cos();
            at.foot += vec2(sin, if ring { 0.0 } else { 1.0 - cos }) * 0.45 * rect.width();
        }
        if ring {
            at.foot.y += pose.up;
        }
        let since = time.and_then(|_| aura::since(painter.ctx(), a));
        let time = aura_moment(painter, &who, rect.width(), time);
        aura::lights(a, at, time, since, pose.alpha, crate::look().light)
    });
    let solid = painter.ctx().data(|d| d.get_temp::<bool>(solid_id())).unwrap_or(false);
    let edge = aura.filter(|_| !solid).map(|(time, a)| aura::Edge::of(a, time.and_then(|_| aura::since(painter.ctx(), a))));
    let (behind, front) = lights.map_or_else(Default::default, |l| (l.behind, l.front));
    let glow = painter.add(Shape::Noop);
    let key = &who;
    let snow = painter.ctx().data(|d| d.get_temp::<f32>(snow_id())).unwrap_or(0.0);
    if live(painter) {
        // In a scene's light, unless the player's Graphics setting goes without.
        let around = lit::take(painter.ctx()).filter(|_| smooth::graphics() != Graphics::Potato);
        // On the snow, also while it is held in the air.
        let foot_at = rect.min + vec2(rect.width() / 2.0, rect.height() * FEET + pose.up);
        let unit = rect.height() / SQUARE / f.model.size;
        let lit = around.map(|a| a.lit(foot_at, unit, pose.flip));
        let mut thrown = None;
        let (mut aside, mut fits) = (Vec2::ZERO, 1.0);
        let shapes = sprite::live_shapes(painter, key, pad, rect, pose, |px, off| {
            let point = px[1] as f32 / (rect.height() + 2.0 * pad);
            let mut foot = [px[0] as f32 / 2.0 + off[0], (pad + rect.height() * FEET) * point + off[1]];
            let scale = rect.height() * point / SQUARE / f.model.size;
            // An emote that isn't worked out yet: it stands until it is.
            let emote = pose.emote.and_then(|(emote, t)| Some(emote_routine(d, &f, emote)?.at(t)));
            let emoting = emote.is_some();
            let step = emote.or_else(|| pose.dance.map(|beats| dance::of(&f, beats)));
            // Asked to keep calm: a step with nothing in it keeps its own small moves away.
            let step = step.or_else(|| pose.calm.then(dance::Step::default));
            // Under an emote it holds still, as it stood when the emote began:
            // a paw at its chin stays at its chin, and it starts from where it was.
            let play = if emoting { Some((Play::Idle, began(play, pose.emote))) } else { play };
            let yaw = f.model.turn + step.as_ref().map_or(0.0, |s| s.turn);
            let held = living::hold(painter.ctx(), &who, px, &f, play.map(|(play, t)| (play.clip(), t)), (Play::Idle.clip(), 0.0), Some(living::Spot { foot: rect.min + vec2(rect.width() / 2.0, rect.height() * FEET), scale: rect.height() / SQUARE / f.model.size * if pose.flip { -1.0 } else { 1.0 }, yaw, layer: painter.layer_id(), lifted: pose.lifted, busy: busy(pose), steady: pose.room.is_some() }), step.as_ref());
            let w = worn(d, &f);
            let look = worn_look(painter.ctx(), d);
            let stance = Stance { yaw, lies, without: &w.without, scarf: w.scarf, look, ..Stance::default() };
            let paint = own_paint(d);
            let layers = f.model.layers(&paint, &stance, &held, &things(&w));
            if let Some(room) = pose.room {
                let by;
                (by, fits) = kept_in(painter.ctx(), (&who, painter.layer_id()), room, &points_of(&f, &layers, rect, pose), border_of(rect, pose), rect.center_bottom());
                // Upright its picture moves by whole pixels, and the rest goes in it.
                let whole = if fits == 1.0 && pose.angle == 0.0 && pose.scale == Vec2::splat(1.0) { (by * point).round() } else { by * point };
                let rest = by * point - whole;
                foot = [foot[0] + if pose.flip { -rest.x } else { rest.x }, foot[1] + rest.y];
                aside = whole / point;
            }
            let kind = match lit {
                Some(lit) => {
                    // Its shadow is that of how it really lies.
                    let whole = |lies| f.model.layers(&paint, &Stance { lies, without: &w.without, scarf: w.scarf, look, yaw, ..Stance::default() }, &held, &things(&w));
                    thrown = Some((if lies.back == 0.0 { layers.clone() } else { whole(Lies { whole: true, ..lies }) }, lit));
                    gpu::Kind::Lit { lit, shadows: (smooth::graphics() == Graphics::HighEnd).then(Vec::new) }
                }
                None => gpu::Kind::Plain,
            };
            // A look has its own outline, not its aura's.
            let (border, edge) = if look.is_some() { (LOOK_EDGE, None) } else { (paint.border, edge) };
            let (rainbow, stars) = extras(&f.model, look, yaw, lies, &held, scale, foot);
            Shot { layers, px, scale, foot, border, tint: ([0; 3], 0.0), edge, snow, fine: gpu::fineness(px, scale * f.model.size), kind, rainbow, stars }
        });
        // A little smaller where it is too wide for its room.
        let foot = pos2(rect.center().x, rect.bottom()).to_vec2();
        let put = TSTransform::new(aside + foot * (1.0 - fits), fits);
        let moved = |mut shape: Shape| {
            shape.transform(put);
            shape
        };
        if let Some([made, picture]) = shapes {
            painter.add(made);
            painter.add(moved(picture));
        }
        painter.set(glow, moved(behind.into()));
        let front = moved(front.into());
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
                    Shot { layers, px, scale, foot, border: [0; 3], tint: ([0; 3], 0.0), edge: None, snow: 0.0, fine: 1, kind: gpu::Kind::Ground { lay, dark }, rainbow: None, stars: Vec::new() }
                });
                if let Some(shadow) = shadow {
                    let mut shadow = Shape::Vec(shadow.into());
                    shadow.translate(around.shift);
                    painter.set(around.slot, shadow);
                }
            }
        }
        painter.add(front);
        return true;
    }
    painter.set(glow, behind);
    let at = step(&f, play);
    // A look moves even where the buddy doesn't.
    let clock = look::of(d).map(|_| {
        painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(1.0 / FRAMES));
        let time = painter.ctx().input(|i| i.time);
        ((time * FRAMES) as u64 % (look::ROUND * FRAMES) as u64) as f64 / FRAMES
    });
    // An emote, picture by picture; one that isn't worked out yet stands.
    let emote = pose.emote.and_then(|(emote, t)| {
        let rate = f64::from(EMOTE_RATE.load(std::sync::atomic::Ordering::Relaxed));
        let t = (t * rate).floor() / rate;
        Some((emote, t, emote_routine(d, &f, emote)?.at(t)))
    });
    // The picture of its idle that it stood in as the emote began.
    let stood = moment(step(&f, Some((Play::Idle, began(play, pose.emote))))).1;
    let doing = emote.as_ref().map_or(String::new(), |(emote, t, _)| format!("{}{t:.2}/{stood:.2}", emote.word()));
    // Lying down it is drawn anew, in steps so a picture is kept a while.
    let step = |v: f32| (v * 10.0).round() / 10.0;
    let lies = if lies.back == 0.0 { Lies::default() } else { Lies { turn: step(lies.turn), back: step(lies.back), whole: false } };
    sprite::paint_moving(painter, key, &format!("{:?}{}{doing}/{}/{}/{clock:?}/{snow}/{}", at.0, at.1, lies.turn, lies.back, edge.map_or(String::new(), |e| format!("{:?}{:?}{:.0}", e.low, e.high, e.strength * 20.0))), pad, rect, pose, |[wide, high]| {
        let point = high as f32 / (rect.height() + 2.0 * pad);
        let foot = [wide as f32 / 2.0, (pad + rect.height() * FEET) * point];
        if let Some((_, _, step)) = &emote {
            // Drawn exactly as large as at rest and on the same part of a
            // pixel, only with more room round it: an emote's first picture
            // is the picture it stood in, pixel for pixel.
            let high_at_rest = ((rect.height() + 2.0 * rest_pad) * painter.ctx().pixels_per_point()).round().max(1.0);
            let point = high_at_rest / (rect.height() + 2.0 * rest_pad);
            let more = (high as f32 - high_at_rest) / 2.0;
            let foot = [wide as f32 / 2.0, (rest_pad + rect.height() * FEET) * point + more];
            return Some(draw_step(&f, d, &own_paint(d), step, stood, edge, snow, [wide as usize, high as usize], rect.height() * point / SQUARE, foot));
        }
        Some(draw_laid(&f, d, &own_paint(d), moment(at), None, lies, clock, edge, snow, [wide as usize, high as usize], rect.height() * point / SQUARE, foot))
    });
    painter.add(front);
    true
}

/// How it lies in its picture, for `pose` as it is drawn (mirrored or not).
fn lies(pose: Pose) -> Lies {
    Lies { turn: if pose.flip { -pose.angle } else { pose.angle }, back: pose.lies, whole: false }
}

/// Where it is while it lies turned over by `angle` and laid back by `back`
/// (`Pose::lies`), looking to the right: from the ground under its feet, in
/// squares, down being more.
pub fn lying(d: &Dressed, angle: f32, back: f32) -> Rect {
    static KNOWN: LazyLock<Mutex<HashMap<String, Rect>>> = LazyLock::new(Default::default);
    let key = format!("{}/{angle}/{back}", who(d));
    if let Some(at) = KNOWN.lock().get(&key) {
        return *at;
    }
    let at = figure(d).map_or(Rect::NOTHING, |f| {
        let pose = Pose { flip: true, angle, lies: back, ..Pose::default() };
        let w = worn(d, &f);
        let stance = Stance { yaw: f.model.turn, lies: lies(pose), without: &w.without, scarf: w.scarf, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
        let layers = f.model.layers(&own_paint(d), &stance, &f.model.hold(&stance), &things(&w));
        Rect::from_points(&points_of(&f, &layers, Rect::from_min_size(pos2(-0.5, -FEET), Vec2::splat(1.0)), pose))
    });
    KNOWN.lock().insert(key, at);
    at
}

/// Where its points are on the screen, drawn as `layers` in the square `rect`.
fn points_of(f: &Figure, layers: &[(Arc<Model>, Vec<[f32; 4]>)], rect: Rect, pose: Pose) -> Vec<Pos2> {
    let unit = rect.height() / SQUARE / f.model.size;
    let side = if pose.flip { -unit } else { unit };
    // As `sprite` places a picture: about the middle of its lower edge.
    let (turn, about) = (Rot2::from_angle(pose.angle), rect.center_bottom());
    let feet = rect.height() * (FEET - 1.0);
    let mut points = Vec::new();
    Model::each_point(layers, |[x, y]| points.push(about + turn * (vec2(x * side, feet - y * unit) * pose.scale)));
    points
}

/// Whether it is in the middle of a habit or a trick.
fn busy(pose: Pose) -> bool {
    pose.busy || pose.room.is_some_and(|_| pose.angle != 0.0 || pose.scale != Vec2::splat(1.0))
}

/// How wide its border is on the screen.
fn border_of(rect: Rect, pose: Pose) -> f32 {
    BORDER * rect.height() / SQUARE * pose.scale.abs().max_elem()
}

/// How far `who`, with these `points` and its border around them, is moved to
/// be in its room, clear of the walls and the buttons, and how much of its size
/// it keeps around its `foot`. At once as far as it takes; it comes back
/// slowly, so what swings doesn't shake it.
fn kept_in(ctx: &Context, who: (&str, LayerId), room: Room, points: &[Pos2], border: f32, foot: Pos2) -> (Vec2, f32) {
    /// Seconds.
    const BACK: f32 = 0.25;
    let id = Id::unique(("banada-kept-in", who));
    let now = ctx.input(|i| i.time);
    let (was, small, then) = ctx.data(|d| d.get_temp::<(Vec2, f32, f64)>(id)).filter(|(.., then)| (0.0..0.25).contains(&(now - then))).unwrap_or((Vec2::ZERO, 0.0, now));
    let left = (-(now - then) as f32 / BACK).exp();
    let (from, to) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x - border), b.max(p.x + border)));
    // How much smaller: only one too wide for the walls.
    let small = (small * left).max(1.0 - room.walls.span() / (to - from).max(1.0));
    let small = if small < 0.001 { 0.0 } else { small };
    let fits = 1.0 - small;
    let placed = |p: Pos2| foot + (p - foot) * fits;
    let mut by = if was.length() * left < 0.05 { Vec2::ZERO } else { was * left };
    by.x = by.x.max(room.walls.min - placed(pos2(from, 0.0)).x).min(room.walls.max - placed(pos2(to, 0.0)).x);
    if let Some((clear, key)) = room.keys {
        // It begins a little before the button, so it doesn't jump.
        let soft = 0.02 * room.walls.span();
        let under = points.iter().map(|p| placed(*p)).filter(|p| p.y + border > key).map(|p| {
            let x = p.x + by.x;
            let near = (clear.min - (x - border)).max(x + border - clear.max) / soft + 0.4;
            let much = near.clamp(0.0, 1.0);
            (p.y + border - key) * much * much * (3.0 - 2.0 * much)
        });
        by.y = -under.fold(-by.y, f32::max);
    }
    ctx.data_mut(|d| d.insert_temp(id, (by, small, now)));
    (by, fits)
}

/// Its points as they are right now, drawn like `paint` with `pose` in the
/// square `rect` and kept in its room, its border's width, and how far that moved it: for checks.
pub fn points_now(ctx: &Context, layer: LayerId, d: &Dressed, rect: Rect, pose: Pose) -> Option<(Vec<Pos2>, f32, Vec2)> {
    let f = figure(d)?;
    let pose = Pose { flip: !pose.flip, ..pose };
    let yaw = f.model.turn;
    let unit = rect.height() / SQUARE / f.model.size;
    let spot = living::Spot { foot: rect.min + vec2(rect.width() / 2.0, rect.height() * FEET), scale: if pose.flip { -unit } else { unit }, yaw, layer, lifted: false, busy: busy(pose), steady: pose.room.is_some() };
    let held = living::hold(ctx, &who(d), [rect.height().round() as u32; 2], &f, pose.play.map(|(play, t)| (play.clip(), t)), (Play::Idle.clip(), 0.0), Some(spot), None);
    let w = worn(d, &f);
    let stance = Stance { yaw, lies: lies(pose), without: &w.without, scarf: w.scarf, ..Stance::default() };
    let mut points = points_of(&f, &f.model.layers(&own_paint(d), &stance, &held, &things(&w)), rect, pose);
    let border = border_of(rect, pose);
    let foot = rect.center_bottom();
    let (by, fits) = pose.room.map_or((Vec2::ZERO, 1.0), |room| kept_in(ctx, (&who(d), layer), room, &points, border, foot));
    points.iter_mut().for_each(|p| *p = foot + (*p - foot) * fits + by);
    Some((points, border, by))
}

/// Where its aura goes, for a buddy drawn in the square `rect`.
fn stand(f: &Figure, rect: Rect) -> Stand {
    let [r, h] = f.girth();
    let unit = rect.height() / SQUARE;
    Stand { foot: pos2(rect.center().x, rect.top() + rect.height() * FEET), r: r.min(8.5) * unit, h: h.min(23.0) * unit }
}

/// Is this villager still in the middle of its move `clip`, `t` seconds in?
pub fn villager_plays(who: Villager, clip: &str, t: f64) -> bool {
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
            let held = living::hold(painter.ctx(), &key, px, &f, moves.then_some((clip, t)), (clip, t), Some(living::Spot { foot: ground, scale: scale * if pose.flip { -1.0 } else { 1.0 }, yaw, layer: painter.layer_id(), lifted: pose.lifted, busy: false, steady: false }), None);
            let layers = f.model.layers(&paint, &Stance { yaw, ..Stance::default() }, &held, &[]);
            Shot { layers, px, scale: scale * point, foot, border: paint.border, tint: ([0; 3], 0.0), edge: None, snow: 0.0, fine: gpu::fineness(px, scale * point * f.model.size), kind: gpu::Kind::Plain, rainbow: None, stars: Vec::new() }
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
        Some(d) => draw_in(f, d, paint, (Play::Idle, 0.0), held, None, None, 0.0, px, scale, foot),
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
    let Some(f) = fitted_figure(d).filter(|_| live(painter)) else { return false };
    sprite::paint_live(painter, key, pad, rect, pose, |px, off| {
        let fit = fit(px);
        let scale = fitted_scale(d, &f, &fit) / f.model.size;
        let paint = fitted_paint(d, fit.rim);
        let yaw = if d.is_some() { f.model.turn } else { 0.0 };
        let held = mixed(&f, yaw, play);
        let w = d.map(|d| worn(d, &f)).unwrap_or_default();
        let look = d.and_then(|d| worn_look(painter.ctx(), d));
        let stance = Stance { yaw, without: &w.without, scarf: w.scarf, look, ..Stance::default() };
        let layers = f.model.layers(&paint, &stance, &held, &things(&w));
        let foot = [fit.foot[0] + off[0], fit.foot[1] + off[1]];
        let border = if look.is_some() { LOOK_EDGE } else { fit.rim };
        let (rainbow, stars) = extras(&f.model, look, yaw, Lies::default(), &held, scale, foot);
        Shot { layers, px, scale, foot, border, tint: fit.tint, edge: None, snow: 0.0, fine: gpu::fineness(px, scale * f.model.size), kind: gpu::Kind::Plain, rainbow, stars }
    });
    true
}

/// A buddy with something in its arms, as the one that swaps the card box at
/// Igloo 21 has it: `height` points from its feet at `foot` to the top of it,
/// turned by `yaw` (0 faces you, less than 0 to the left), `t` seconds into
/// its `walk` or else standing, its arms `arms` of the way up (0 to 1).
#[allow(clippy::too_many_arguments)]
pub fn paint_carrier(painter: &Painter, d: &Dressed, foot: Pos2, height: f32, yaw: f32, walk: bool, t: f64, arms: f32) {
    let Some(f) = figure(d) else { return };
    let side = height / (f.model.bounds[3] / (SQUARE * f.model.size)).max(0.1);
    let rect = Rect::from_min_size(pos2(foot.x - side / 2.0, foot.y - side * FEET), Vec2::splat(side));
    let pad = side * room(d);
    let clip = if walk { Play::Walk } else { Play::Idle }.clip();
    // Twelfths are as fine as the eye tells them apart.
    let arms = (arms.clamp(0.0, 1.0) * 12.0).round() / 12.0;
    let w = worn(d, &f);
    let things = things(&w);
    let stance = |t: f32| {
        let mut moves = Vec::new();
        for (arm, fore, side) in [("arm_l", "arm_l_2", 1.0), ("arm_r", "arm_r_2", -1.0)] {
            moves.push((arm, Move { turn: [-1.25 * arms, 0.0, -0.25 * arms * side], ..Move::default() }));
            moves.push((fore, Move { turn: [-0.5 * arms, 0.0, 0.0], ..Move::default() }));
        }
        Stance { yaw, clip: Some((&f.moves, clip, t)), moves, without: &w.without, scarf: w.scarf, ..Stance::default() }
    };
    let paint = own_paint(d);
    let key = format!("{}/carrier", who(d));
    let length = f.moves.length(clip).map_or(1.0, f64::from);
    let t = t.max(0.0) % length;
    if live(painter) {
        sprite::paint_live(painter, &key, pad, rect, Pose::default(), |px, off| {
            let point = px[1] as f32 / (side + 2.0 * pad);
            let foot = [px[0] as f32 / 2.0 + off[0], (pad + side * FEET) * point + off[1]];
            let scale = side * point / SQUARE / f.model.size;
            let held = f.model.hold(&stance(t as f32));
            let layers = f.model.layers(&paint, &Stance { yaw, without: &w.without, scarf: w.scarf, ..Stance::default() }, &held, &things);
            Shot { layers, px, scale, foot, border: paint.border, tint: ([0; 3], 0.0), edge: None, snow: 0.0, fine: gpu::fineness(px, scale * f.model.size), kind: gpu::Kind::Plain, rainbow: None, stars: Vec::new() }
        });
        return;
    }
    let step = (t * FRAMES) as u32;
    sprite::paint_moving(painter, &key, &format!("{clip}{step}/{arms}/{yaw:.2}"), pad, rect, Pose::default(), |[wide, high]| {
        let point = high as f32 / (side + 2.0 * pad);
        let foot = [wide as f32 / 2.0, (pad + side * FEET) * point];
        let mut stance = stance((f64::from(step) / FRAMES) as f32);
        stance.worn = things.iter().map(|(m, put)| (&**m, *put)).collect();
        Some(f.model.render(&paint, &stance, [wide as usize, high as usize], side * point / SQUARE / f.model.size, foot))
    });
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

/// `d` standing, without the solid border (`dry`: nor its water), on a square
/// `side` pixels across.
pub(crate) fn bare_picture(d: &Dressed, side: u32, dry: bool) -> Option<Vec<u8>> {
    let f = figure(d)?;
    let square = side as f32 / (1.0 + 2.0 * room(d));
    let foot = [side as f32 / 2.0, square_foot(d, square)];
    let stance = Stance { yaw: f.model.turn, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), bare: true, dry, ..Stance::default() };
    Some(f.model.render(&own_paint(d), &stance, [side as usize; 2], square / SQUARE / f.model.size, foot))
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
    let mut pixels = draw_in(&f, d, &own_paint(d), at(play, t), from, None, None, 0.0, [side as usize; 2], square / SQUARE, foot);
    if !flip {
        for row in pixels.chunks_exact_mut(side as usize * 4) {
            row.as_chunks_mut::<4>().0.reverse();
        }
    }
    Some((pixels, square))
}

/// `picture` of each of the things it does now and then while it stands, at
/// `parts` moments, with its name and whether it reaches past where it stands:
/// for checks.
pub fn pastimes(d: &Dressed, side: u32, parts: u32) -> Vec<(&'static str, bool, Vec<u8>)> {
    let Some(f) = figure(d) else { return Vec::new() };
    let square = side as f32 / (1.0 + 2.0 * room(d));
    let foot = [side as f32 / 2.0, square_foot(d, square)];
    let mut all = Vec::new();
    for clip in living::PASTIMES {
        let Some(length) = f.moves.length(clip) else { continue };
        for part in 0..parts {
            let t = length * (part as f32 + 0.5) / parts as f32;
            let held = f.model.hold(&Stance { clip: Some((&f.moves, clip, t)), ..Stance::default() });
            let pixels = draw_in(&f, d, &own_paint(d), (Play::Idle, 0.0), Some((held, 1.0)), None, None, 0.0, [side as usize; 2], square / SQUARE, foot);
            all.push((clip, living::REACHES.contains(&clip), pixels));
        }
    }
    all
}

/// Whether it is at something that reaches past where it stands, of what it
/// does by itself now and then.
pub fn reaches(ctx: &eframe::egui::Context, d: &Dressed) -> bool {
    living::reaches(ctx, &who(d))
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
        head_whole(d, side)
    });
}

/// Its head for a sign: all of it, ears, horns and hat too, and round behind it
/// what there is of the rest. Where that takes more height than
/// there is, the head moves down, and then is drawn smaller.
fn head_whole(d: &Dressed, side: u32) -> Option<Vec<u8>> {
    let f = figure(d)?;
    let stance = Stance { yaw: f.model.turn, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
    let (side, pad) = (side as usize, side as usize / 2);
    let big = side + 2 * pad;
    let margin = (side / 24).max(1);
    // A crab is little more than its face, and its claws hang on below it: all
    // of it, as wide as the others' ears and horns.
    let crab = d.buddy.species == Species::Crab;
    let mut room = if crab { 2.2 } else { 1.6 };
    loop {
        // Drawn with room all round, to see how far it reaches.
        let (scale, foot) = head_place(&f, &stance, side as u32, room)?;
        let mut all = draw(&f, d, (Play::Idle, 0.0), [big; 2], scale * f.model.size, [foot[0] + pad as f32, foot[1] + pad as f32]);
        if !crab {
            let w = worn(d, &f);
            let things = things(&w);
            let stance = Stance { without: &w.without, worn: things.iter().map(|(m, put)| (&**m, *put)).collect(), look: painted(d, 0.0), head_only: true, ..stance.clone() };
            let head = f.model.render(&own_paint(d), &stance, [big; 2], scale, [foot[0] + pad as f32, foot[1] + pad as f32]);
            // The round edge keeps to the head, however small that is drawn.
            medallion(&mut all, &head, big, side as f32 / 3.2 * 1.12 * 1.6 / room, shades(d.buddy.glow).0);
            keep_joined(&mut all, big);
        }
        let [left, top, right, bottom] = solid(&all, big)?;
        if (right - left).max(bottom - top) > side - 2 * margin && room < 4.0 {
            room *= 1.12;
            continue;
        }
        // Where the picture is cut from it: as near the middle as holds it all.
        let from = |low: usize, high: usize| pad.min(low.saturating_sub(margin)).max((high + margin).saturating_sub(side)).min(2 * pad);
        // A crab's feet stand as high as the others' round edge ends.
        let y = if crab { (from(top, bottom) + side / 10).min(top.saturating_sub(margin)).max(from(top, bottom)) } else { from(top, bottom) };
        let x = from(left, right);
        return Some((y..y + side).flat_map(|row| all[(row * big + x) * 4..(row * big + x + side) * 4].iter().copied()).collect());
    }
}

/// The first and one past the last column and row with anything solid in them,
/// of a picture `wide` pixels across: left, top, right, bottom.
fn solid(rgba: &[u8], wide: usize) -> Option<[usize; 4]> {
    rgba.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 64).fold(None, |found, (i, _)| {
        let (x, y) = (i % wide, i / wide);
        let [l, t, r, b] = found.unwrap_or([x, y, x + 1, y + 1]);
        Some([l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)])
    })
}

/// How far its whole drawing reaches from its feet, wings and hat too, in
/// squares: to either side (the wider one, as it may face either way) and up.
pub fn reach(d: &Dressed) -> [f32; 2] {
    static KNOWN: LazyLock<Mutex<HashMap<String, [f32; 2]>>> = LazyLock::new(Default::default);
    let who = who(d);
    if let Some(reach) = KNOWN.lock().get(&who) {
        return *reach;
    }
    const SIDE: u32 = 72;
    let reach = picture(d, SIDE, true, None).and_then(|(rgba, square)| {
        let [left, top, right, _] = solid(&rgba, SIDE as usize)?;
        let middle = SIDE as f32 / 2.0;
        Some([(middle - left as f32).max(right as f32 - middle) / square, square_foot(d, square) / square - top as f32 / square])
    });
    let reach = reach.unwrap_or([0.5, 1.0]);
    KNOWN.lock().insert(who, reach);
    reach
}

/// Its head filling `side` pixels square: for Discord.
pub fn head(d: &Dressed, side: u32) -> Option<Vec<u8>> {
    head_in(d, side, 1.0)
}

/// `f` (of `d`'s kind) with what `d` wears, seen from `yaw`, its head and neck
/// filling `side` pixels or, `whole`, all of it; straight, or as it `moves`
/// when it stands idle: to check that things fit it
/// (`examples/worn.rs`).
pub fn try_on(f: &Figure, d: &Dressed, side: u32, yaw: f32, whole: bool, moves: bool) -> Option<Vec<u8>> {
    let w = worn(d, f);
    let things = things(&w);
    let stance = Stance { yaw, clip: moves.then_some((&f.moves, Play::Idle.clip(), 0.0)), without: &w.without, worn: things.iter().map(|(m, put)| (&**m, *put)).collect(), scarf: w.scarf, ..Stance::default() };
    let (scale, foot) = if whole { (side as f32 / (34.0 * f.model.size), [side as f32 / 2.0, side as f32 * 0.86]) } else { head_place(f, &stance, side, 1.45)? };
    Some(f.model.render(&own_paint(d), &stance, [side as usize; 2], scale, foot))
}

/// The scale and the foot that put a head in the middle of `side` pixels.
fn head_place(f: &Figure, stance: &Stance, side: u32, room: f32) -> Option<(f32, [f32; 2])> {
    let ([ex, ey], [hx, hy]) = (f.model.spot("at_eyes", stance)?, f.model.spot("at_head", stance)?);
    let across = 15.5 * f.model.hat * room;
    let (x, y) = ((ex + hx) / 2.0, ey * 0.6 + hy * 0.4);
    let scale = side as f32 / across;
    Some((scale, [side as f32 / 2.0 - x * scale, side as f32 / 2.0 + y * scale]))
}

/// Mr. Walrus standing, all of him, in `side` pixels square with room around
/// him. Premultiplied RGBA.
pub(crate) fn walrus_picture(side: u32) -> Option<Vec<u8>> {
    let f = model_files::villager(Villager::Walrus)?;
    let stance = Stance { clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
    // He is about 17 units high.
    let scale = side as f32 / 30.0;
    let foot = [side as f32 / 2.0, side as f32 * 0.85];
    Some(f.model.render(&paint_of(Glow::Violet, Glow::Amber), &stance, [side as usize; 2], scale, foot))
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

/// Leaves of `all`, `wide` across, a round piece that ends `reach` from the
/// middle in an edge of colour `edge`, and over that all of its `head`: under
/// its middle that ends in such an edge too, a wider one, so an ear may hang
/// beside it but no trunk below. What of the rest shows between its ears,
/// over its head, goes: the end of a tail there reads as a hat.
fn medallion(all: &mut [u8], head: &[u8], wide: usize, reach: f32, edge: Rgb) {
    let between = between_ears(head, wide);
    let middle = wide as f32 / 2.0;
    let edge = [edge[0], edge[1], edge[2], 255].map(f32::from);
    let cut = |p: [f32; 4], far: f32| {
        let ring = (far - reach * 0.93 + 0.5).clamp(0.0, 1.0) * p[3] / 255.0;
        let inside = (reach + 0.5 - far).clamp(0.0, 1.0);
        std::array::from_fn::<f32, 4, _>(|i| (p[i] * (1.0 - ring) + edge[i] * ring) * inside)
    };
    for (i, (p, head)) in all.as_chunks_mut::<4>().0.iter_mut().zip(head.as_chunks::<4>().0).enumerate() {
        let (x, y) = ((i % wide) as f32 + 0.5 - middle, (i / wide) as f32 + 0.5 - middle);
        let (whole, head) = (p.map(f32::from), head.map(f32::from));
        let (far, over) = (x.hypot(y), head[3] / 255.0);
        // Where both are, the whole one's: there its border isn't in the way.
        let inside = if between[i] { 0.0 } else { (reach + 0.5 - far).clamp(0.0, 1.0) };
        let head = std::array::from_fn(|i| head[i] * (1.0 - inside) + whole[i] * inside * over);
        let head = if y > 0.0 { cut(head, (x * 0.6).hypot(y)) } else { head };
        let round = if between[i] { [0.0; 4] } else { cut(whole, far) };
        *p = std::array::from_fn(|i| (head[i] + round[i] * (1.0 - head[3] / 255.0)) as u8);
    }
}

/// Which pixels of the upper half lie between two parts of `head` with none of
/// it over them, and a border's width around those.
fn between_ears(head: &[u8], wide: usize) -> Vec<bool> {
    let solid = |i: usize| head[i * 4 + 3] > 8;
    let mut covered = vec![false; wide];
    let mut open = vec![false; head.len() / 4];
    for row in 0..head.len() / 4 / wide / 2 {
        let at = |x: usize| row * wide + x;
        (0..wide).for_each(|x| covered[x] |= solid(at(x)));
        if let (Some(left), Some(right)) = ((0..wide).find(|&x| solid(at(x))), (0..wide).rfind(|&x| solid(at(x)))) {
            (left..right).for_each(|x| open[at(x)] = !covered[x]);
        }
    }
    let border = (wide / 48).max(1);
    // Sideways, then up and down.
    for (step, len) in [(1, wide), (wide, head.len() / 4 / wide)] {
        let was = open.clone();
        for i in (0..open.len()).filter(|&i| was[i]) {
            let along = i / step % len;
            for by in along.saturating_sub(border)..=(along + border).min(len - 1) {
                open[i - along * step + by * step] = true;
            }
        }
    }
    open
}

/// Leaves only what hangs together with the middle of the picture: the tip of a
/// tail far behind the head would float beside it.
fn keep_joined(rgba: &mut [u8], wide: usize) {
    let tall = rgba.len() / 4 / wide;
    let mut kept = vec![false; wide * tall];
    let mut next = vec![tall / 2 * wide + wide / 2];
    while let Some(i) = next.pop() {
        if kept[i] || rgba[i * 4 + 3] == 0 {
            continue;
        }
        kept[i] = true;
        let (x, y) = (i % wide, i / wide);
        next.extend([(x > 0).then(|| i - 1), (x + 1 < wide).then_some(i + 1), (y > 0).then(|| i - wide), (y + 1 < tall).then_some(i + wide)].into_iter().flatten());
    }
    for (p, _) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(&kept).filter(|(_, kept)| !**kept) {
        *p = [0; 4];
    }
}

/// Its head in the middle of `side` pixels, `room` times as wide as it needs.
pub(crate) fn head_in(d: &Dressed, side: u32, room: f32) -> Option<Vec<u8>> {
    let f = figure(d)?;
    let stance = Stance { yaw: f.model.turn, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
    let (scale, foot) = head_place(&f, &stance, side, room)?;
    Some(draw(&f, d, (Play::Idle, 0.0), [side as usize; 2], scale * f.model.size, foot))
}

/// Where the feet are in a `picture`, from its top.
pub fn square_foot(d: &Dressed, square: f32) -> f32 {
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

/// The middle between its eyes while it stands looking to the right: from its
/// feet, in squares, down being more.
pub fn eyes(d: &Dressed) -> Vec2 {
    let at = figure(d).and_then(|f| Some((f.model.gaze_from(&f.model.hold(&Stance { yaw: f.model.turn, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() }), f.model.turn)?, f.model.size)));
    at.map_or(vec2(0.14, -0.55), |([x, y], size)| vec2(-x, -y) / (SQUARE * size))
}

/// How far it reaches to the left and to the right of its feet, looking to the
/// right, with all it wears, in squares.
pub fn wide(d: &Dressed) -> (f32, f32) {
    static KNOWN: LazyLock<Mutex<HashMap<String, (f32, f32)>>> = LazyLock::new(Default::default);
    let who = who(d);
    if let Some(wide) = KNOWN.lock().get(&who) {
        return *wide;
    }
    const SIDE: u32 = 72;
    let wide = picture(d, SIDE, false, None).map_or((0.5, 0.5), |(rgba, square)| {
        let solid = rgba.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 60).map(|(i, _)| i as u32 % SIDE);
        let (first, last) = solid.fold((SIDE / 2, SIDE / 2), |(a, b), x| (a.min(x), b.max(x)));
        let middle = SIDE as f32 / 2.0;
        ((middle - first as f32) / square, (last as f32 + 1.0 - middle) / square)
    });
    KNOWN.lock().insert(who, wide);
    wide
}

/// Each row's height and reach.
type Skirt = Arc<[(f32, f32)]>;

/// How far it reaches to either side of its feet while it stands, sleeps or
/// walks on the spot, with all it wears: row by row,
/// how high over its feet the row's underside is and how far out it reaches, in
/// squares.
pub fn skirt(d: &Dressed) -> Skirt {
    static KNOWN: LazyLock<Mutex<HashMap<String, Skirt>>> = LazyLock::new(Default::default);
    let who = who(d);
    if let Some(skirt) = KNOWN.lock().get(&who) {
        return skirt.clone();
    }
    const SIDE: u32 = 72;
    let mut rows = vec![0.0f32; SIDE as usize];
    let mut made = None;
    let poses = [(Play::Idle, 0.0), (Play::Idle, 0.5), (Play::Sleep, 0.2), (Play::Sleep, 0.8), (Play::Walk, 0.25), (Play::Walk, 0.75)];
    for (play, part) in poses {
        let Some((rgba, square)) = picture(d, SIDE, false, Some((play, length(d, play) * part))) else { continue };
        for (i, _) in rgba.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 60) {
            let x = (i as u32 % SIDE) as f32 + 0.5 - SIDE as f32 / 2.0;
            let row = &mut rows[i / SIDE as usize];
            *row = row.max((x.abs() + 0.5) / square);
        }
        made = Some((square_foot(d, square), square));
    }
    let skirt: Skirt = made.map_or_else(Vec::new, |(feet, square)| {
        rows.iter().enumerate().filter(|(_, out)| **out > 0.0).map(|(y, out)| ((feet - y as f32 - 1.0) / square, *out)).collect()
    }).into();
    KNOWN.lock().insert(who, skirt.clone());
    skirt
}

/// How far to either side of its feet it reaches in any of its moves but
/// walking, at any age, in squares. Measured once: drawing them all takes too
/// long to do while somebody looks. The card's test holds it against them.
pub fn roams(d: &Dressed) -> f32 {
    use banada_core::buddy::Species::*;
    match d.buddy.species {
        Puffin => 0.54,
        Phoenix => 0.56,
        Otter => 0.58,
        Bear | Owl => 0.62,
        Hare => 0.64,
        Narwhal | Nessie | Penguin | Seal => 0.66,
        Lynx | Minotaur => 0.68,
        Trex => 0.72,
        Fenrir | Gremlin | Kraken | Megalodon | Yeti => 0.74,
        Cerberus | Dragon | Reindeer => 0.76,
        Mothman | Sabertooth => 0.78,
        Fox => 0.80,
        Crab | Mammoth => 0.82,
        Griffin | Sloth => 0.86,
    }
}

/// The outline of it standing, looking to the right, with all it wears: points
/// from its feet, in squares, down being more.
pub fn outline(d: &Dressed) -> Arc<[Vec2]> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Arc<[Vec2]>>>> = LazyLock::new(Default::default);
    let who = who(d);
    if let Some(outline) = KNOWN.lock().get(&who) {
        return outline.clone();
    }
    const SIDE: usize = 72;
    let outline: Arc<[Vec2]> = picture(d, SIDE as u32, false, None).map_or_else(Vec::new, |(rgba, square)| {
        let rgba = rgba.as_chunks::<4>().0;
        let solid = |x: usize, y: usize| rgba[y * SIDE + x][3] > 60;
        let at = |x: usize, y: usize| vec2(x as f32 + 0.5 - SIDE as f32 / 2.0, y as f32 + 0.5 - square_foot(d, square)) / square;
        // The first and the last of each row and of each column.
        (0..SIDE)
            .flat_map(|i| {
                let row = [(0..SIDE).find(|x| solid(*x, i)), (0..SIDE).rfind(|x| solid(*x, i))];
                let column = [(0..SIDE).find(|y| solid(i, *y)), (0..SIDE).rfind(|y| solid(i, *y))];
                row.into_iter().flatten().map(move |x| at(x, i)).chain(column.into_iter().flatten().map(move |y| at(i, y)))
            })
            .collect()
    }).into();
    KNOWN.lock().insert(who, outline.clone());
    outline
}

/// How far a move takes it from its feet, in squares.
#[derive(Clone, Copy, Default, Debug)]
pub struct Sweep {
    /// Looking to the right.
    pub left: f32,
    pub right: f32,
    pub up: f32,
}

/// How far `play` takes it, with all it wears. Drawn a few times when it is
/// first asked for.
pub fn sweep(d: &Dressed, play: Play) -> Sweep {
    static KNOWN: LazyLock<Mutex<HashMap<(String, Play), Sweep>>> = LazyLock::new(Default::default);
    let who = (who(d), play);
    if let Some(sweep) = KNOWN.lock().get(&who) {
        return *sweep;
    }
    const SIDE: u32 = 64;
    const LOOKS: u32 = 12;
    let mut sweep = Sweep::default();
    for look in 0..LOOKS {
        let t = length(d, play) * (f64::from(look) + 0.5) / f64::from(LOOKS);
        let Some((rgba, square)) = picture(d, SIDE, false, Some((play, t))) else { continue };
        let feet = square_foot(d, square);
        for (i, _) in rgba.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 60) {
            let x = (i as u32 % SIDE) as f32 - SIDE as f32 / 2.0;
            let up = feet - (i as u32 / SIDE) as f32;
            sweep = Sweep { left: sweep.left.max(-x / square), right: sweep.right.max((x + 1.0) / square), up: sweep.up.max(up / square) };
        }
    }
    // Between two of them it may be a little further still.
    sweep.up += 0.06;
    KNOWN.lock().insert(who, sweep);
    sweep
}

/// Where a place on it is in its square (0 to 1), standing still.
pub(crate) fn spot(d: &Dressed, name: &str) -> Option<[f32; 2]> {
    let f = figure(d)?;
    let stance = Stance { yaw: f.model.turn, clip: Some((&f.moves, Play::Idle.clip(), 0.0)), ..Stance::default() };
    let [x, y] = f.model.spot(name, &stance)?;
    let k = 1.0 / (SQUARE * f.model.size);
    Some([0.5 - x * k, FEET - y * k])
}

/// It in its aura, `time` seconds in and `since` seconds into a cheer, in a
/// picture of `px` pixels, `scale` pixels to a unit of a young one, its feet at
/// `foot`, looking to the left: drawn by the processor.
pub fn in_aura(d: &Dressed, play: Play, time: f64, since: Option<f64>, px: [usize; 2], scale: f32, foot: [f32; 2]) -> Option<Vec<u8>> {
    let f = figure(d)?;
    let square = scale * SQUARE;
    let at = stand(&f, Rect::from_min_size(pos2(foot[0] - square / 2.0, foot[1] - square * FEET), vec2(square, square)));
    let lights = d.buddy.aura.as_ref().map(|a| aura::lights(a, at, time, since, 1.0, false)).unwrap_or_default();
    let edge = d.buddy.aura.as_ref().map(|a| aura::Edge::of(a, since));
    let mut out = vec![0; px[0] * px[1] * 4];
    aura::draw_into(&mut out, px[0], &lights.behind);
    let t = living::within(&f, play.clip(), time);
    let body = draw_in(&f, d, &own_paint(d), (play, f64::from(t)), None, None, edge, 0.0, px, scale, foot);
    for (to, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(body.as_chunks::<4>().0) {
        let keep = 255 - u32::from(p[3]);
        *to = std::array::from_fn(|i| (u32::from(p[i]) + (u32::from(to[i]) * keep + 127) / 255).min(255) as u8);
    }
    aura::draw_into(&mut out, px[0], &lights.front);
    Some(out)
}

/// Whether any of its aura is cut off by the edge of the picture around it.
#[cfg(test)]
pub(crate) fn cut_off(d: &Dressed, time: f64) -> bool {
    let square = 48.0;
    let side = (square * (1.0 + 2.0 * AURA_ROOM)) as usize;
    let rgba = in_aura(d, Play::Idle, time, Some(1.0), [side; 2], square / SQUARE, [side as f32 / 2.0, square * (AURA_ROOM + FEET)]).unwrap();
    // The last faint skirt of a glow may reach the edge.
    rgba.as_chunks::<4>().0.iter().enumerate().any(|(i, p)| p[3] > 24 && (i < side || i >= side * (side - 1) || i % side == 0 || i % side == side - 1))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod move_room_tests {
    /// Under an emote it stands as it stood when the emote began, however
    /// long the emote has run: it doesn't snap to another moment of its idle.
    #[test]
    fn an_emote_starts_from_where_it_stood() {
        use super::{began, Emote, Play};
        for t in [0.0, 0.4, 1.7] {
            assert!((began(Some((Play::Idle, 31.25 + t)), Some((Emote::Pump, t))) - 31.25).abs() < 1e-9);
        }
        // Nothing to go by: a picture that keeps still.
        assert_eq!(began(None, Some((Emote::Pump, 0.5))), 0.0);
        assert_eq!(began(Some((Play::Idle, 3.0)), None), 0.0);
    }

    /// An emote's picture lies on the same pixels as the one at rest: a
    /// picture half a pixel off is blurred and seems to jump.
    #[test]
    fn the_room_for_a_move_is_whole_pixels_more_than_at_rest() {
        for ppp in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
            for wide in [38.0, 45.3, 61.7, 96.0, 126.0, 240.5] {
                for pad in [0.0, wide * 0.08, wide * 0.21, wide * 0.5, wide * 0.7] {
                    let room = super::move_room(pad, wide, ppp);
                    let more = (room - pad) * ppp;
                    assert!((more - more.round()).abs() < 1e-3, "{more} pixels at {ppp}, {wide}, {pad}");
                    assert!(room >= wide * super::DANCE_ROOM - 1e-3 && room >= pad);
                }
            }
        }
    }
}

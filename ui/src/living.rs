//! What makes the 3D buddies look alive between and on top of the moves made
//! in Blender: one move flows into the next, and while one just stands it
//! also looks around, blinks, twitches an ear and sways its tail, each in its
//! own time, so no two are in step and no loop is seen to come round.
//! One whose file asks for it also has a face that acts, eyes that follow you
//! and parts that swing (`model/alive.rs`).

use std::{
    collections::HashMap,
    f32::consts::TAU,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use eframe::egui::{mutex::Mutex, Context, Id, LayerId, Pos2, Vec2};

use crate::{
    dance::Step,
    model::{eased, Held, Mood, Move, Now, Spirit, Stance, Touch},
    model_files::Figure,
};

/// Seconds one move takes to become the next.
const BLEND: f64 = 0.25;
/// What one that just stands does now and then instead, where its file has it.
pub(crate) const PASTIMES: [&str; 5] = ["idle_look", "idle_stretch", "idle_scratch", "idle_shift", "idle_sniff"];
/// Those that take its head or a leg past where it stands.
pub(crate) const REACHES: [&str; 4] = ["idle_stretch", "idle_scratch", "idle_shift", "idle_sniff"];
/// Seconds in which it does at most one of them, and how often it does.
const EVERY: f64 = 14.0;
const OFTEN: f32 = 0.6;
/// One not seen for this long starts afresh.
const FORGET: f64 = 20.0;

/// One buddy on the screen, as it was last drawn.
struct Life {
    danced: bool,
    clip: String,
    t: f64,
    /// When that was.
    at: f64,
    held: Held,
    /// The same with its face and swing on top: how it stays when it stops moving.
    shown: Held,
    /// The pose it is leaving, and since when.
    from: Option<(Held, f64)>,
    spirit: Spirit,
    /// Where it stood.
    foot: Option<Pos2>,
}

#[derive(Default)]
struct Lives {
    /// How many with this key were drawn in this pass: the same buddy can be
    /// there twice.
    pass: u64,
    drawn: HashMap<(String, [u32; 2]), u32>,
    all: HashMap<(String, [u32; 2], u32), Life>,
    /// Who did one of the `PASTIMES`: when the last one began and was last seen,
    /// and which it is.
    stirred: HashMap<String, (f64, f64, &'static str)>,
}

fn all_lives(ctx: &Context) -> Arc<Mutex<Lives>> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Lives>>>(Id::unique("banada-lives")).clone())
}

/// How many seconds ago `who`, just standing there, began to stretch or look
/// about, and was last seen at it.
pub(crate) fn stirred(ctx: &Context, who: &str) -> Option<[f32; 2]> {
    let now = ctx.input(|i| i.time);
    all_lives(ctx).lock().stirred.get(who).map(|&(began, last, _)| [(now - began) as f32, (now - last) as f32])
}

/// Whether `who`, just standing there, is at a pastime that reaches past where
/// it stands.
pub(crate) fn reaches(ctx: &Context, who: &str) -> bool {
    let now = ctx.input(|i| i.time);
    all_lives(ctx).lock().stirred.get(who).is_some_and(|(_, last, clip)| now - last < 0.2 && REACHES.contains(clip))
}

/// Where one is on the screen, for its eyes: its feet, points to a unit of its
/// model (less than 0: drawn mirrored) and how far it is turned.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub foot: Pos2,
    pub scale: f32,
    pub yaw: f32,
    /// What it is drawn on: a mouse over something else on top of it doesn't touch it.
    pub layer: LayerId,
    /// It hangs from the hand.
    pub lifted: bool,
    /// It is in the middle of a trick: no time to stretch or look about.
    pub busy: bool,
    /// In a small room its steps swing its tail less.
    pub steady: bool,
}

/// The furthest it is moved at once, in units of its model: more, and it is
/// just somewhere else now. And the fastest it counts for, in a second.
const JUMP: f32 = 30.0;
const DASH: f32 = 110.0;
/// How much of a step a `steady` one feels.
const STEADY: f32 = 0.4;

/// Points between where it stood and stands, when it is drawn at another size.
const NEAR: f32 = 40.0;

/// Seconds the mouse keeps its eyes after it stops, and until it gets drowsy.
const NOTICE: f32 = 4.0;
const DROWSY: f32 = 90.0;

fn watched() -> Id {
    Id::unique("banada-watched")
}

/// Something is going on at `at`, such as a card being dealt: whoever can
/// looks there rather than at the mouse.
pub fn watch(ctx: &Context, at: Pos2) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(watched(), (at, now)));
}

/// Where in the clip `t` seconds are: it goes round, but for waking up, which
/// ends standing.
pub(crate) fn within(f: &Figure, clip: &str, t: f64) -> f32 {
    let length = f64::from(f.moves.length(clip).unwrap_or(1.0)).max(0.01);
    let t = t.max(0.0);
    (if clip == "wake" { t.min(length) } else { t % length }) as f32
}

/// The pose to draw for `who`, drawn this many pixels in `size`: `play` is the clip and how many seconds into it. `None`:
/// it doesn't move; it stays as it was last seen moving, or is as in `still`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hold(ctx: &Context, who: &str, size: [u32; 2], f: &Figure, play: Option<(&str, f64)>, still: (&str, f64), spot: Option<Spot>, dance: Option<&Step>) -> Held {
    let lives = all_lives(ctx);
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let mut lives = lives.lock();
    let lives = &mut *lives;
    if lives.pass != pass {
        lives.pass = pass;
        lives.drawn.clear();
        if lives.all.len() > 40 {
            lives.all.retain(|_, l| now - l.at < FORGET);
            lives.stirred.retain(|_, (_, last, _)| now - *last < 2.0 * FORGET);
        }
    }
    let n = lives.drawn.entry((who.to_owned(), size)).or_default();
    let key = (who.to_owned(), size, *n);
    *n += 1;
    let Some((clip, t)) = play else {
        return match lives.all.get_mut(&key).filter(|l| now - l.at < FORGET) {
            Some(life) => {
                life.at = now;
                life.shown.clone()
            }
            None => f.model.hold(&Stance { clip: Some((&f.moves, still.0, within(f, still.0, still.1))), ..Stance::default() }),
        };
    };
    // A move it doesn't have: it just stands.
    let clip = if f.moves.has(clip) { clip } else { "idle" };
    // Not by its size, which changes with the window's.
    let seed = seed(&(who, key.2));
    // What it does all the time, everyone does in their own time.
    let rests = matches!(clip, "idle" | "sleep");
    let t = if rests { t + f64::from(chance(seed, 0)) * 60.0 } else { t };
    let own = (clip == "idle" && dance.is_none() && !spot.is_some_and(|s| s.busy)).then(|| pastime(seed, now, &|clip| f.moves.length(clip))).flatten();
    if let Some((doing, _)) = own {
        let (began, last, which) = lives.stirred.entry(who.to_owned()).or_insert((now, now, doing));
        *which = doing;
        if now - *last > 1.0 {
            *began = now;
        }
        *last = now;
    }
    let (clip, t) = own.unwrap_or((clip, t));
    let length = f64::from(f.moves.length(clip).unwrap_or(1.0)).max(0.01);
    let mut from = None;
    let mut spirit = Spirit::default();
    let mut stood = None;
    // While it grows or shrinks each picture has another size: it is still the
    // same one, in the middle of the same move.
    if let Some(foot) = spot.map(|s| s.foot).filter(|_| lives.all.get(&key).is_none_or(|l| now - l.at > 0.1)) {
        let here = |l: &Life| l.at < now && now - l.at < 0.5 && l.foot.is_some_and(|f| f.distance(foot) < NEAR);
        let was = lives.all.iter().filter(|(k, l)| **k != key && k.0 == key.0 && k.2 == key.2 && here(l)).max_by(|a, b| a.1.at.total_cmp(&b.1.at)).map(|(k, _)| k.clone());
        if let Some(life) = was.and_then(|k| lives.all.remove(&k)) {
            lives.all.insert(key.clone(), life);
        }
    }
    if let Some(life) = lives.all.get_mut(&key) {
        from = life.from.take();
        spirit = std::mem::take(&mut life.spirit);
        stood = life.foot.map(|foot| (foot, now - life.at));
        let off = (t - life.t - (now - life.at)).abs();
        let off = if clip == "wake" { off } else { (off % length).min(length - off % length) };
        // Into the dance and out of it, one pose flows into the other.
        if life.clip != clip || off > 0.1 || life.danced != dance.is_some() {
            from = Some((life.held.clone(), now));
        }
    }
    from = from.filter(|(_, since)| now - since < BLEND);
    let left = from.as_ref().map(|(held, since)| (held.clone(), 1.0 - eased(((now - since) / BLEND) as f32)));
    let alive = f.model.is_alive();
    let mut moves = match dance {
        Some(step) => step.moves.clone(),
        None if clip == "idle" => little(seed, now, &f.model.joints()),
        None => Vec::new(),
    };
    if alive && dance.is_none() {
        // Its own are better.
        moves.retain(|(joint, _)| !matches!(*joint, "head" | "eye_l" | "eye_r"));
    }
    let mut held = f.model.hold(&Stance { clip: Some((&f.moves, clip, within(f, clip, t))), moves, from: left, ..Stance::default() });
    // What the next move starts from is the pose without the swing, which goes on by itself.
    let pose = held.clone();
    if alive {
        if let Some(mood) = dance.and_then(|step| step.mood) {
            spirit.feel(mood, now);
        }
        let (look, head) = gaze(ctx, seed, now, f, &held, clip, spot);
        let drowsy = clip == "idle" && ctx.input(|i| i.pointer.time_since_last_movement()) > DROWSY && now > f64::from(DROWSY);
        let blink = if matches!(clip, "sleep" | "wake" | "wink" | "nod") { 0.0 } else { blink(seed, now) };
        spirit.live(&f.model, &mut held, &Now { time: now, clip, look, head, blink, drowsy, touch: spot.map(|spot| touch(ctx, &spot, stood)).unwrap_or_default() });
    }
    lives.all.insert(key, Life { danced: dance.is_some(), clip: clip.to_owned(), t, at: now, held: pose, shown: held.clone(), from, spirit, foot: spot.map(|s| s.foot) });
    held
}

/// What the mouse does to the one at `spot`, that `stood` there so many seconds ago.
fn touch(ctx: &Context, spot: &Spot, stood: Option<(Pos2, f64)>) -> Touch {
    let units = |v: Vec2| [v.x / spot.scale, -v.y / spot.scale.abs()].map(|v| if v.is_finite() { v } else { 0.0 });
    let (mouse, went, pressed) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.delta(), i.pointer.primary_pressed()));
    let mouse = mouse.filter(|at| spot.lifted || ctx.layer_id_at(*at).is_none_or(|l| l == spot.layer));
    let moved = stood.map_or([0.0; 2], |(foot, since)| {
        let by = units(spot.foot - foot);
        let far = by[0].hypot(by[1]);
        let much = if spot.steady { STEADY } else { 1.0 };
        if far > JUMP { [0.0; 2] } else { by.map(|v| v * much * (DASH * since as f32 / far.max(1e-6)).min(1.0)) }
    });
    Touch { hand: mouse.map(|at| units(at - spot.foot)), stroked: units(went), poked: pressed, lifted: spot.lifted, moved, yaw: spot.yaw }
}

/// Where it looks (right and up, -1 to 1), and how much its head comes along.
fn gaze(ctx: &Context, seed: u64, now: f64, f: &Figure, held: &Held, clip: &str, spot: Option<Spot>) -> ([f32; 2], f32) {
    // In some moves it has something else to look at.
    let head = match clip {
        "idle" => 1.0,
        "sleep" | "wake" | "groan" | "idle_look" | "idle_scratch" | "count" | "surprised" => return ([0.0; 2], 0.0),
        _ => 0.35,
    };
    let own = || {
        let [side, up] = glance(seed, now);
        ([side * 2.2, -up * 2.5], head)
    };
    let going_on = ctx.data(|d| d.get_temp::<(Pos2, f64)>(watched())).filter(|(_, at)| now - at < 0.5).map(|(at, _)| at);
    let mouse = || ctx.input(|i| i.pointer.latest_pos().filter(|_| i.pointer.time_since_last_movement() < NOTICE));
    let (Some(spot), Some(to)) = (spot, going_on.or_else(mouse)) else { return own() };
    let Some([x, y]) = f.model.gaze_from(held, spot.yaw) else { return own() };
    let k = spot.scale.abs().max(0.01);
    let off = [(to.x - spot.foot.x) / spot.scale - x, (spot.foot.y - to.y) / k - y].map(|v| v / 14.0);
    // The mouse far across the window is nothing to it; what goes on at the
    // table (a card dealt, whoever won) is, however far off.
    if going_on.is_none() && off[0].hypot(off[1]) > 5.0 {
        return own();
    }
    (off.map(|v| v / (1.0 + v * v).sqrt()), head)
}

/// 1 in the middle of a blink: shut fast, opened slower, now and then twice.
fn blink(seed: u64, now: f64) -> f32 {
    let (n, t) = turn(seed ^ 0xb1, now, 3.4);
    let one = |t: f32| if t < 0.0 { 0.0 } else if t < 0.06 { eased(t / 0.06) } else { 1.0 - eased((t - 0.09) / 0.15) };
    let from = 0.2 + chance(seed, n * 2 + 1) * 2.4;
    let kind = chance(seed, n * 2);
    if kind > 0.8 { 0.0 } else { one(t - from).max(if kind < 0.15 { one(t - from - 0.3) } else { 0.0 }) }
}

/// One picture of a film.
#[derive(Clone, Default)]
pub struct Shot<'a> {
    pub now: f64,
    pub clip: &'a str,
    /// Seconds into it.
    pub t: f64,
    pub mood: Option<Mood>,
    /// Where the mouse is in the picture; it looks there.
    pub mouse: Option<[f32; 2]>,
    /// It is pressed just now, or holds it up.
    pub pressed: bool,
    pub lifted: bool,
    /// How far from its place its feet are, in pixels.
    pub away: [f32; 2],
    /// Joints moved on top of the move, and it all turned this much (`dance`).
    pub moves: Vec<(&'static str, Move)>,
    pub turn: f32,
    /// How much more than usual the picture takes in, in the model's units.
    pub room: f32,
}

/// Where a figure's feet are in a film's picture of `size` pixels a side, and how large it is there.
fn filmed(f: &Figure, size: u32) -> (f32, [f32; 2]) {
    (size as f32 / (33.0 * f.model.size), [size as f32 / 2.0, size as f32 * 0.88])
}

/// Where between its eyes is in a film's picture of `size` pixels a side.
pub fn face_in_film(f: &Figure, size: u32) -> [f32; 2] {
    let (scale, foot) = filmed(f, size);
    let [x, y] = f.model.gaze_from(&f.model.hold(&Stance::default()), f.model.turn).unwrap_or([0.0, 10.0]);
    [foot[0] + x * scale, foot[1] - y * scale]
}

/// A figure over time as the screen shows it, `size` pixels a side, without a
/// window.
/// For films of it (`examples/alive.rs`).
pub fn film(f: &Figure, size: u32, paint: &crate::model::Paint, frames: &[Shot], mut each: impl FnMut(Vec<u8>)) {
    let (ctx, yaw) = (Context::default(), f.model.turn);
    let (mut scale, foot) = filmed(f, size);
    scale *= 33.0 / (33.0 + frames.first().map_or(0.0, |shot| shot.room));
    let mut spirit = Spirit::default();
    let mut from: Option<(Held, f64)> = None;
    let mut last: Option<(String, Held)> = None;
    let mut before: Option<&Shot> = None;
    for shot in frames {
        let Shot { now, clip, t, mood, mouse: look, .. } = shot;
        let foot = [foot[0] + shot.away[0], foot[1] + shot.away[1]];
        if let Some((_, held)) = last.take().filter(|(was, _)| was != clip) {
            from = Some((held, *now));
        }
        let left = from.as_ref().filter(|(_, since)| now - since < BLEND).map(|(h, since)| (h.clone(), 1.0 - eased(((now - since) / BLEND) as f32)));
        let mut held = f.model.hold(&Stance { clip: Some((&f.moves, clip, within(f, clip, *t))), moves: shot.moves.clone(), from: left, ..Stance::default() });
        last = Some(((*clip).to_owned(), held.clone()));
        if let Some([x, y]) = look {
            watch(&ctx, Pos2::new(*x, *y));
        }
        let (own, head) = gaze(&ctx, 5, if look.is_some() { 0.0 } else { 1e6 + now }, f, &held, clip, Some(Spot { foot: foot.into(), scale, yaw, layer: LayerId::background(), lifted: shot.lifted, busy: false, steady: false }));
        if let Some(mood) = mood {
            spirit.feel(*mood, *now);
        }
        let blink = if matches!(*clip, "sleep" | "wake" | "wink" | "nod") { 0.0 } else { blink(5, *now) };
        let units = |a: [f32; 2], b: [f32; 2]| [(a[0] - b[0]) / scale, (b[1] - a[1]) / scale];
        let touch = Touch {
            hand: look.map(|at| units(at, foot)),
            stroked: before.and_then(|b| Some(units((*look)?, b.mouse?))).unwrap_or_default(),
            poked: shot.pressed,
            lifted: shot.lifted,
            moved: before.map_or([0.0; 2], |b| units(shot.away, b.away)),
            yaw,
        };
        before = Some(shot);
        spirit.live(&f.model, &mut held, &Now { time: *now, clip, look: own, head, blink, drowsy: false, touch });
        each(f.model.render(paint, &Stance { yaw: yaw + shot.turn, from: Some((held, 1.0)), ..Stance::default() }, [size as usize; 2], scale, foot));
    }
}

fn seed(of: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// A number from 0 to 1 that is always the same for `seed` and `n`.
fn chance(seed: u64, n: u64) -> f32 {
    // SplitMix64.
    let mut z = seed.wrapping_add((n + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Time cut in turns of about `every` seconds: which one, and how many seconds
/// into it.
fn turn(seed: u64, now: f64, every: f64) -> (u64, f32) {
    let now = now.max(0.0) + f64::from(chance(seed, 1)) * every * 7.0;
    ((now / every) as u64, (now % every) as f32)
}

/// What it does at `now` instead of just standing, and how many seconds into
/// it: one of the `PASTIMES` it has (`length`), not the same twice in a row.
fn pastime(seed: u64, now: f64, length: &dyn Fn(&str) -> Option<f32>) -> Option<(&'static str, f64)> {
    let has: Vec<(&'static str, f32)> = PASTIMES.iter().filter_map(|clip| Some((*clip, length(clip)?))).collect();
    let (n, t) = turn(seed ^ 0x1d1e, now, EVERY);
    let any = |n: u64| (chance(seed, n * 3 + 7) * has.len() as f32) as usize;
    if has.is_empty() || chance(seed, n * 3 + 8) > OFTEN {
        return None;
    }
    let mut which = any(n) % has.len();
    if n > 0 && which == any(n - 1) % has.len() {
        which = (which + 1) % has.len();
    }
    let (clip, long) = has[which];
    let from = chance(seed, n * 3 + 9) * (EVERY as f32 - long).max(0.0);
    (from..from + long).contains(&t).then(|| (clip, f64::from(t - from)))
}

/// Where it looks: now and then somewhere else (0 is ahead), getting there in
/// half a second.
fn glance(seed: u64, now: f64) -> [f32; 2] {
    let (n, t) = turn(seed, now, 2.7);
    let to = |n: u64| {
        let r = |k: u64| chance(seed, n * 4 + k) * 2.0 - 1.0;
        // Ahead, about every other time.
        if chance(seed, n * 4 + 3) < 0.45 { [0.0; 2] } else { [r(0) * 0.3, r(1) * 0.1] }
    };
    let (was, is) = (to(n), to(n + 1));
    // Not on the beat either.
    let f = eased((t - chance(seed, n ^ 0xbeef) * 1.5) / 0.5);
    std::array::from_fn(|i| was[i] + (is[i] - was[i]) * f)
}

/// 1 at the middle of a short moment, `long` seconds, that comes in some of
/// the turns; 0 else.
fn flick(seed: u64, now: f64, every: f64, often: f32, long: f32) -> f32 {
    let (n, t) = turn(seed, now, every);
    if chance(seed, n * 2) > often {
        return 0.0;
    }
    let from = chance(seed, n * 2 + 1) * (every as f32 - long);
    let f = (t - from) / long;
    if (0.0..1.0).contains(&f) { (f * std::f32::consts::PI).sin() } else { 0.0 }
}

/// The little motions at `now`, for a model with these joints.
fn little(seed: u64, now: f64, joints: &[&'static str]) -> Vec<(&'static str, Move)> {
    let mut out = Vec::new();
    let blink = 1.0 - 0.9 * flick(seed ^ 0xb1, now, 3.1, 0.6, 0.16);
    // Slow, never quite the same twice.
    let sway = |k: u64, slow: f32| {
        let (a, b) = (chance(seed, k + 900) * TAU, chance(seed, k + 901) * TAU);
        let t = (now % 100_000.0) as f32;
        (t * TAU / slow + a).sin() * 0.6 + (t * TAU / (slow * 1.618) + b).sin() * 0.4
    };
    for (n, joint) in joints.iter().enumerate() {
        let own = seed ^ (n as u64 + 1).wrapping_mul(0x51_7cc1);
        let turned = |turn: [f32; 3]| Move { turn, ..Move::default() };
        let by = match *joint {
            // All of a many-headed one's heads, each its own way.
            "head" | "head_l" | "head_r" => {
                let [side, up] = glance(if *joint == "head" { seed } else { own }, now);
                turned([up, side, sway(3, 5.3) * 0.025])
            }
            "eye_l" | "eye_r" if blink < 1.0 => Move { stretch: [1.0, blink, 1.0], ..Move::default() },
            "ear_l" | "ear_r" => {
                let side = if *joint == "ear_l" { -1.0 } else { 1.0 };
                turned([0.0, 0.0, side * 0.3 * flick(own, now, 4.3, 0.4, 0.22)])
            }
            "tail" => turned([0.0, sway(11, 3.1) * 0.1, 0.0]),
            "tail_2" => turned([0.0, sway(11, 3.1) * 0.07, 0.0]),
            "scarf_tail" => turned([0.0, 0.0, sway(13, 2.6) * 0.06]),
            _ => continue,
        };
        out.push((*joint, by));
    }
    out
}

#[cfg(test)]
mod tests {
    /// Thomas's: they notice whoever just won. A head turns to what goes on at
    /// the table however far off, and still not to a mouse across the window.
    #[test]
    fn heads_turn_to_the_table_however_far_off() {
        use banada_core::buddy::{Species, Stage};
        let f = crate::model_files::of(Species::ALL[0], false, Stage::Grown).unwrap();
        let held = f.model.hold(&crate::model::Stance::default());
        let spot = super::Spot { foot: super::Pos2::new(100.0, 400.0), scale: 2.0, yaw: f.model.turn, layer: super::LayerId::background(), lifted: false, busy: false, steady: false };
        let ctx = super::Context::default();
        let far = super::Pos2::new(900.0, 100.0);
        let own = |ctx: &super::Context| super::gaze(ctx, 5, 1e6, &f, &held, "idle", Some(spot)).0;
        let alone = own(&ctx);
        super::watch(&ctx, far);
        let watching = super::gaze(&ctx, 5, ctx.input(|i| i.time), &f, &held, "idle", Some(spot)).0;
        assert!(watching[0] > 0.6 && watching[1] > 0.2, "{watching:?} {alone:?}");
    }

    use super::*;

    const ALL: [&str; 9] = ["head", "eye_l", "eye_r", "ear_l", "ear_r", "tail", "tail_2", "scarf_tail", "body"];

    #[test]
    fn little_motions_stay_little_never_jump_and_differ() {
        let far = |a: &Move, b: &Move| a.turn.iter().zip(b.turn).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        for seed in [1, 77, u64::MAX] {
            let mut before = little(seed, 0.0, &ALL);
            for n in 1..20_000 {
                let is = little(seed, f64::from(n) / 120.0, &ALL);
                for (joint, m) in &is {
                    assert!(m.turn.iter().all(|t| t.abs() < 0.35) && (0.09..=1.0).contains(&m.stretch[1]), "{joint} {m:?}");
                    if let Some((_, was)) = before.iter().find(|(j, _)| j == joint) {
                        assert!(far(m, was) < 0.05, "{joint} jumps at {n}");
                    }
                }
                before = is;
            }
        }
        let at = |seed| little(seed, 9.0, &ALL)[0].1;
        assert_ne!(at(1), at(2));
    }

    #[test]
    fn now_and_then_it_does_something_else_that_it_has_and_does_it_whole() {
        let has = |clip: &str| match clip {
            "idle_look" => Some(4.0),
            "idle_sniff" => Some(3.0),
            _ => None,
        };
        let (mut before, mut done, mut busy): (Option<(&str, f64)>, _, _) = (None, Vec::new(), 0);
        for n in 0..60_000 {
            let is = pastime(5, f64::from(n) / 50.0, &has);
            busy += u32::from(is.is_some());
            match (before, is) {
                (Some((a, was)), Some((b, t))) => assert!(a == b && t > was),
                (None, Some((clip, t))) => {
                    assert!(n == 0 || t < 0.05, "{clip} from its start");
                    done.push(clip);
                }
                (Some((clip, t)), None) => assert!(f64::from(has(clip).unwrap()) - t < 0.05, "{clip} to its end"),
                _ => {}
            }
            before = is;
        }
        assert!(done.contains(&"idle_look") && done.contains(&"idle_sniff"));
        assert!((6_000..24_000).contains(&busy), "{busy} of 60000");
        assert_eq!(pastime(5, 3.0, &|_| None), None);
    }

    #[test]
    fn a_new_move_starts_from_the_pose_before_and_a_loop_is_no_new_move() {
        let ctx = Context::default();
        let f = crate::model_files::of(banada_core::buddy::Species::Fox, false, banada_core::buddy::Stage::Grown).unwrap();
        let frame = |now: f64, play: Option<(&str, f64)>| {
            let mut out = None;
            let input = eframe::egui::RawInput { time: Some(now), ..Default::default() };
            ctx.run_ui(input, |ui| out = Some(hold(ui.ctx(), "fox", [64; 2], &f, play, ("idle", 0.0), None, None))).textures_delta.clear();
            out.unwrap()
        };
        let mut before = frame(10.0, Some(("walk", 0.0)));
        let mut most = 0.0f32;
        for n in 1..900 {
            let t = f64::from(n) / 100.0;
            // Walking, then happy in the middle of a step, then standing.
            let play = if t < 3.13 { ("walk", t) } else if t < 4.0 { ("happy", t - 3.13) } else { ("idle", 10.0 + t) };
            let is = frame(10.0 + t, Some(play));
            most = most.max(is.apart(&before));
            before = is;
        }
        assert!(most < 0.45, "no joint turns {most} in a hundredth of a second");
        // Nothing moves any more: it stays as it was, but for rounding.
        assert!(frame(19.1, None).apart(&before) < 0.005);
    }

    #[test]
    fn growing_and_shrinking_it_stays_the_same_one() {
        let ctx = Context::default();
        let f = crate::model_files::of(banada_core::buddy::Species::Fox, false, banada_core::buddy::Stage::Grown).unwrap();
        let mut before: Option<Held> = None;
        // Down to 40 and back to 64, asleep and then standing.
        for n in 0..96u32 {
            let side = 40 + (n % 48).abs_diff(24);
            let play = if n < 40 { "sleep" } else { "idle" };
            let mut out = None;
            let input = eframe::egui::RawInput { time: Some(10.0 + f64::from(n) / 100.0), ..Default::default() };
            ctx.run_ui(input, |ui| {
                let spot = Spot { foot: Pos2::new(100.0, 100.0 + side as f32 * 0.3), scale: side as f32 / 64.0, yaw: 0.0, layer: ui.layer_id(), lifted: false, busy: false, steady: false };
                out = Some(hold(ui.ctx(), "fox", [side; 2], &f, Some((play, f64::from(n) / 100.0)), ("idle", 0.0), Some(spot), None));
            })
            .textures_delta
            .clear();
            let is = out.unwrap();
            if let Some(before) = &before {
                assert!(is.apart(before) < 0.45, "{n}: a joint turns {}", is.apart(before));
            }
            before = Some(is);
        }
    }
}

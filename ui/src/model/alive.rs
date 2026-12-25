//! A face that acts and parts that swing, on top of any move, for the models
//! whose file asks for it (`alive`). Nothing here is animated by hand: it goes
//! by the names of the joints, so whoever has them gets it.
//!
//! Swing: the end of an ear, tail or scarf is a weight on a spring that chases
//! where the move wants it; the joint turns by how far behind it is. A belly
//! is shifted and squashed instead.
//!
//! Face: moods, blinks and where it looks are small changes to `eye_`, `lid_`,
//! `brow_` and `stache_`. A nearly closed eye gives way to its `shut_`, a
//! curved line (`_l` is the model's own left, which is right on the
//! screen). Mr. Walrus has real ones instead: `ball_`, which turns to where
//! `eye_` would have gone, and the lids `upper_` and `lower_` over it (`lids`).

use super::cloth::{sub, Cloth};
use super::touch::{Felt, Touch};
use super::{at, dot, turn_by, turned, unit, Held, Mat, Model, Quat, V3};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mood {
    #[default]
    Calm,
    Happy,
    Smug,
    Worried,
    Sleepy,
}

impl Mood {
    pub const ALL: [Mood; 5] = [Mood::Calm, Mood::Happy, Mood::Smug, Mood::Worried, Mood::Sleepy];

    /// What a move leaves behind on its face.
    pub(crate) fn after(clip: &str) -> Option<Mood> {
        Some(match clip {
            "pleased" | "happy" | "special" => Mood::Happy,
            "wink" | "nod" => Mood::Smug,
            "groan" | "shiver" => Mood::Worried,
            "sleep" | "wake" | "idle_stretch" => Mood::Sleepy,
            _ => return None,
        })
    }

    /// Brows (both up, the outer ends up, the left one more), how open the
    /// eyes are, lids down, and how far the ends of a moustache are up.
    fn face(self) -> [f32; 6] {
        match self {
            Mood::Calm => [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            Mood::Happy => [0.3, 0.1, 0.0, 0.76, 0.0, 0.28],
            Mood::Smug => [-0.22, 0.1, 0.62, 0.56, 0.3, 0.16],
            Mood::Worried => [0.16, -0.42, 0.0, 1.12, 0.0, -0.22],
            Mood::Sleepy => [-0.1, -0.14, 0.0, 0.36, 0.42, -0.1],
        }
    }
}

/// How a joint swings: how many times a second, how soon it stops (1: at
/// once), and how far it may go (radians, or units for a belly).
fn spring(joint: &str) -> Option<(f32, f32, f32)> {
    let is = |name: &str| joint == name || joint.strip_prefix(name).is_some_and(|r| r.starts_with('_'));
    Some(if is("ear") {
        (3.0, 0.25, 0.6)
    } else if matches!(joint, "tail" | "tail_l" | "tail_r") {
        (1.7, 0.35, 0.3)
    } else if is("tail") {
        // Less than the root: these add up along a long tail.
        (1.5, 0.3, 0.24)
    } else if is("scarf_tail") {
        (1.8, 0.22, 0.7)
    } else if is("stache") {
        (2.6, 0.22, 0.42)
    } else if joint == "bow" {
        (3.2, 0.25, 0.1)
    } else if joint == "belly" {
        (2.3, 0.2, 0.6)
    } else {
        return None;
    })
}

/// The fastest one swings on top of its move (radians a second).
const FASTEST: f32 = 16.0;

struct Swing {
    node: usize,
    /// Where its weight is, from the joint, standing still.
    tip: V3,
    spring: (f32, f32, f32),
    belly: bool,
    /// Where the weight is now, and how fast it goes.
    now: V3,
    speed: V3,
    /// How it is turned by that now, on top of the move.
    bent: V3,
}

/// Squash and stretch: all of it is a little soft, so it gives when it lands
/// and is drawn out when it leaves the ground. By its own weight, whatever the
/// move: nobody has to put it in a clip.
#[derive(Default)]
struct Bounce {
    /// How high its body was, and how fast that went.
    high: Option<f32>,
    fast: f32,
    /// How much longer it is than usual (below 0: shorter), and how fast that goes.
    much: f32,
    speed: f32,
}

impl Bounce {
    /// How many times a second it would wobble, how soon that stops, how soft it is and the most it gives.
    const OFTEN: f32 = 3.4;
    const STOP: f32 = 0.34;
    const SOFT: f32 = 0.075;
    const MOST: f32 = 0.13;

    /// `high`: how high its body is now, in a young one's units. Gives how many times as high as usual to draw it.
    fn on(&mut self, high: f32, passed: Option<f32>) -> f32 {
        let Some(passed) = passed.filter(|p| *p > 1e-4) else {
            (self.high, self.fast) = (Some(high), 0.0);
            return 1.0 + Self::MOST * (self.much / Self::MOST).tanh();
        };
        let fast = (high - self.high.unwrap_or(high)) / passed;
        // Being stopped by the ground presses it together.
        self.speed -= ((fast - self.fast) * Self::SOFT).clamp(-2.5, 2.5);
        (self.high, self.fast) = (Some(high), fast);
        let steps = (passed * 240.0).ceil().max(1.0);
        let (dt, w) = (passed / steps, Self::OFTEN * std::f32::consts::TAU);
        for _ in 0..steps as u32 {
            self.speed += (-self.much * w * w - 2.0 * Self::STOP * w * self.speed) * dt;
            self.much += self.speed * dt;
        }
        1.0 + Self::MOST * (self.much / Self::MOST).tanh()
    }
}

/// What one of them is up to; goes on from frame to frame.
#[derive(Default)]
pub(crate) struct Spirit {
    swings: Option<Vec<Swing>>,
    cloths: Option<Vec<Cloth>>,
    bounce: Bounce,
    felt: Felt,
    /// How high it is held, and until when that counts.
    lifted: (f32, f64),
    then: Option<f64>,
    face: Option<[f32; 6]>,
    mood: Mood,
    /// When the mood was last fed.
    fed: f64,
    eyes: [f32; 2],
    head: [f32; 2],
}

/// Seconds a mood lasts after its move.
const LINGER: f64 = 5.0;

/// How it is this frame.
pub(crate) struct Now<'a> {
    pub time: f64,
    pub clip: &'a str,
    /// Where it looks, right and up as seen, -1 to 1. The head comes along by `head` (0 to 1).
    pub look: [f32; 2],
    pub head: f32,
    /// 0: eyes open, 1: in the middle of a blink.
    pub blink: f32,
    /// Nobody has touched anything for long.
    pub drowsy: bool,
    /// What the mouse does to it.
    pub touch: Touch,
}

impl Spirit {
    pub(crate) fn feel(&mut self, mood: Mood, time: f64) {
        (self.mood, self.fed) = (mood, time);
    }

    /// `held` is the pose of the move; it comes back alive.
    pub(crate) fn live(&mut self, model: &Model, held: &mut Held, now: &Now) {
        if let Some(mood) = Mood::after(now.clip) {
            self.feel(mood, now.time);
        } else if self.fed + LINGER < now.time {
            self.mood = if now.drowsy { Mood::Sleepy } else { Mood::Calm };
        }
        // Not seen for a while, or time went back: it starts still.
        let passed = self.then.map(|then| now.time - then).filter(|p| (0.0..0.25).contains(p)).map(|p| p as f32);
        self.then = Some(now.time);
        let near = |slow: f32| passed.map_or(1.0, |p| 1.0 - (-p / slow).exp());
        let to = self.mood.face();
        let face = self.face.get_or_insert(to);
        for (v, to) in face.iter_mut().zip(to) {
            *v += (to - *v) * near(0.16);
        }
        // The eyes are there first; the head follows.
        for i in 0..2 {
            self.eyes[i] += (now.look[i] - self.eyes[i]) * near(0.05);
            self.head[i] += (now.look[i] * now.head - self.head[i]) * near(0.22);
        }
        // Stroked for a moment, it is happy.
        if self.felt.stroke > 0.45 {
            self.feel(Mood::Happy, now.time);
        } else if now.touch.lifted {
            self.feel(Mood::Worried, now.time - LINGER + 0.8);
        }
        held.1 |= self.mood == Mood::Happy;
        self.act(model, held, now);
        self.bounce.speed -= 0.9 * self.felt.feel(model, held, &now.touch, passed);
        self.stretch(model, held, now, passed);
        let moved = now.touch.own(now.touch.moved);
        self.swing(model, held, moved, passed);
        // Cloth last: it hangs from where all the rest is.
        let cloths = self.cloths.get_or_insert_with(|| model.cloths());
        if !cloths.is_empty() {
            let places = model.placed(held);
            for cloth in cloths {
                cloth.hang(model, held, &places, moved, passed);
            }
        }
    }

    fn stretch(&mut self, model: &Model, held: &mut Held, now: &Now, passed: Option<f32>) {
        let find = |name: &str| model.nodes.iter().position(|n| n.name == name);
        let (Some(root), Some(body)) = (find("root"), find("body")) else { return };
        // Lifted by the hand and dropped again counts; a page that scrolls doesn't.
        if now.touch.lifted {
            self.lifted.1 = now.time + 2.0;
        }
        if now.time < self.lifted.1 {
            self.lifted.0 += now.touch.moved[1];
        }
        let high = (at(&model.placed(held)[body], [0.0; 3])[1] + self.lifted.0) / model.size;
        let tall = self.bounce.on(high, passed);
        let wide = 1.0 / tall.sqrt();
        let place = &mut held.0[root];
        place.stretch = [place.stretch[0] * wide, place.stretch[1] * tall, place.stretch[2] * wide];
    }

    fn act(&self, model: &Model, held: &mut Held, now: &Now) {
        // A move that acts with the face itself gets less on top.
        let much = if Mood::after(now.clip).is_some() { 0.35 } else { 1.0 };
        let Some(face) = self.face else { return };
        let [brows, tilt, one, open, lids, ends] = std::array::from_fn(|i| if i == 3 { 1.0 + (face[3] - 1.0) * much } else { face[i] * much });
        // Small eyes go less far.
        let k = model.eyes;
        let shut = (1.0 - now.blink).clamp(0.08, 1.0);
        for (node, place) in model.nodes.iter().zip(&mut held.0) {
            let (stem, side) = match node.name.as_str() {
                n if n.ends_with("_l") => (&n[..n.len() - 2], 1.0),
                n if n.ends_with("_r") => (&n[..n.len() - 2], -1.0),
                n => (n, 0.0),
            };
            let turn = |place: &mut super::Place, turn: V3| place.turn = turn_by(super::turn_of(turn), place.turn);
            match stem {
                "eye" if side != 0.0 => {
                    place.at[0] += k * 0.34 * self.eyes[0];
                    place.at[1] += k * (0.24 * self.eyes[1] - 0.12 * now.blink);
                    // Its eyes close as it is stroked.
                    place.stretch[1] *= (open * shut * (1.0 - 0.9 * self.felt.stroke)).max(0.08);
                }
                "lid" if side != 0.0 => place.at[1] += k * (0.2 * self.eyes[1] - lids - 0.5 * now.blink),
                "brow" if side != 0.0 => {
                    place.at[1] += k * (brows + one * if side > 0.0 { 0.8 } else { -0.1 } + 0.16 * self.eyes[1].max(0.0) - 0.16 * now.blink);
                    place.at[0] += k * 0.08 * self.eyes[0];
                    // The forehead slopes: out of it as they go up or tilt.
                    place.at[2] += k * (0.5 * (brows + one * if side > 0.0 { 0.8 } else { 0.0 }).max(0.0) + 0.5 * tilt.abs());
                    turn(place, [0.0, 0.0, side * tilt]);
                }
                "stache" if side != 0.0 => turn(place, [0.0, 0.0, side * ends + if side > 0.0 { 0.1 * one * much } else { 0.0 }]),
                "head" if side == 0.0 => turn(place, [-if self.head[1] > 0.0 { 0.24 } else { 0.15 } * self.head[1], 0.42 * self.head[0], -0.05 * self.head[0]]),
                _ => {}
            }
        }
    }

    fn swing(&mut self, model: &Model, held: &mut Held, moved: V3, passed: Option<f32>) {
        let places = model.placed(held);
        let swings = self.swings.get_or_insert_with(|| model.swings());
        for s in swings {
            let (joint, to) = (at(&places[s.node], [0.0; 3]), at(&places[s.node], s.tip));
            let (often, stop, far) = s.spring;
            let Some(passed) = passed else {
                (s.now, s.speed, s.bent) = (to, [0.0; 3], [0.0; 3]);
                continue;
            };
            s.now = sub(s.now, moved);
            // Short steps, so that a slow frame doesn't throw it.
            let steps = (passed * 240.0).ceil().max(1.0);
            let (dt, w) = (passed / steps, often * std::f32::consts::TAU);
            for _ in 0..steps as u32 {
                for ((now, speed), to) in s.now.iter_mut().zip(&mut s.speed).zip(to) {
                    *speed += ((to - *now) * w * w - 2.0 * stop * w * *speed) * dt;
                    *now += *speed * dt;
                }
            }
            let parent = model.nodes[s.node].parent.map(|p| back_of(&places[p]));
            let own = |v: V3| parent.map_or(v, |m| std::array::from_fn(|i| dot(m[i], v)));
            let place = &mut held.0[s.node];
            if s.belly {
                let by = own(std::array::from_fn(|i| s.now[i] - to[i]));
                let l = dot(by, by).sqrt().max(1e-6);
                // Softly towards the most it may go.
                let k = far * (l / far).tanh() / l;
                for (at, by) in place.at.iter_mut().zip(by) {
                    *at += by * k;
                }
                let squash = (by[1] * k * 0.16).clamp(-0.1, 0.1);
                place.stretch = [place.stretch[0] * (1.0 - squash * 0.6), place.stretch[1] * (1.0 + squash), place.stretch[2] * (1.0 - squash * 0.6)];
            } else {
                let (from, to) = (own(std::array::from_fn(|i| to[i] - joint[i])), own(std::array::from_fn(|i| s.now[i] - joint[i])));
                // In a fast hop the weight goes from one side to the other within
                // a frame or two; the ear takes a little longer.
                let aim = towards(from, to, far);
                let step: V3 = std::array::from_fn(|i| aim[i] - s.bent[i]);
                let most = (FASTEST * passed / dot(step, step).sqrt().max(1e-6)).min(1.0);
                for (bent, by) in s.bent.iter_mut().zip(step) {
                    *bent += by * most;
                }
                place.turn = turn_by(turned_about(s.bent), place.turn);
            }
        }
    }
}

/// The turn that takes `from` towards `to`, softly never more than `far`: the
/// way it turns about, as long as the angle. Only how far aside `to` is counts,
/// so a weight left behind on the other side of the joint doesn't flip it over.
fn towards(from: V3, to: V3, far: f32) -> V3 {
    let l = dot(from, from).sqrt().max(1e-6);
    let axis = super::cross(unit(from), to.map(|v| v / l));
    let angle = dot(axis, axis).sqrt().max(1e-6);
    axis.map(|v| v / angle * far * (angle / far).tanh())
}

/// A turn written as the way it turns about, as long as the angle.
fn turned_about(by: V3) -> Quat {
    let angle = dot(by, by).sqrt().max(1e-6);
    let (sin, cos) = (angle / 2.0).sin_cos();
    [by[0] / angle * sin, by[1] / angle * sin, by[2] / angle * sin, cos]
}

/// The way back from a place's directions, as rows.
fn back_of(m: &Mat) -> [V3; 3] {
    let c = super::normals(m);
    let size = dot([m[0][0], m[0][1], m[0][2]], c[0]);
    c.map(|row| row.map(|v| v / if size.abs() < 1e-9 { 1.0 } else { size }))
}

/// Where real lids meet, plainly and laughing, and how far each goes from the
/// middle of the eye when it is open (radians, down being more).
const MEET: [f32; 2] = [0.30, -0.12];
const OPEN: [f32; 2] = [0.86, 0.86];

/// An eye less open than this is shut.
const SHUT: f32 = 0.3;

impl Model {
    /// The place of node `i`, if it is an eye or a closed one that now isn't
    /// as in `held`: only one of the two shows.
    pub(super) fn shut(&self, i: usize, held: &Held) -> Option<super::Place> {
        let (name, own) = (self.nodes[i].name.as_str(), held.0[i]);
        let find = |name: &str| self.nodes.iter().position(|n| n.name == name);
        let open = |eye: usize| held.0[eye].stretch[1] / self.nodes[eye].rest.stretch[1].max(1e-6) >= SHUT;
        match name {
            "eye_l" | "eye_r" => {
                find(if name == "eye_l" { "shut_l" } else { "shut_r" })?;
                (!open(i)).then_some(super::Place { stretch: [0.01; 3], ..own })
            }
            "shut_l" | "shut_r" => {
                let eye = find(if name == "shut_l" { "eye_l" } else { "eye_r" })?;
                if open(eye) {
                    return Some(super::Place { stretch: [0.01; 3], ..own });
                }
                let mut at: V3 = std::array::from_fn(|k| own.at[k] + held.0[eye].at[k] - self.nodes[eye].rest.at[k]);
                // Clear of the cheek and the lid.
                let [x, z] = self.outwards.get_or_init(|| (0..self.nodes.len()).filter(|n| self.nodes[*n].name.starts_with("shut_")).map(|n| (n, self.outwards(n))).collect()).get(&i).copied().unwrap_or([0.0, 1.0]);
                at[0] += x * 0.22 * self.eyes;
                at[2] += z * 0.22 * self.eyes;
                // Laughing it is upside down; turned round instead, its outer end would sink into the cheek.
                let mut stretch = own.stretch;
                if held.1 {
                    stretch[1] = -stretch[1];
                }
                Some(super::Place { at, stretch, ..own })
            }
            // The lid has nothing left to cover.
            "lid_l" | "lid_r" => {
                find(if name == "lid_l" { "shut_l" } else { "shut_r" })?;
                let eye = find(if name == "lid_l" { "eye_l" } else { "eye_r" })?;
                (!open(eye)).then_some(super::Place { stretch: [0.01; 3], ..own })
            }
            _ => self.lids(i, held),
        }
    }

    /// The place of node `i`, if it is a ball that turns in its socket or a lid
    /// over one. The moves and the face only know eyes that shift and get
    /// flatter; this makes of that what a real eye does.
    fn lids(&self, i: usize, held: &Held) -> Option<super::Place> {
        let (what, side) = self.nodes[i].name.split_once('_')?;
        matches!(what, "ball" | "upper" | "lower").then_some(())?;
        let find = |stem: &str| self.nodes.iter().position(|n| n.name.strip_prefix(stem).is_some_and(|r| r == side));
        let (eye, own) = (find("eye_")?, held.0[i]);
        let (now, rest) = (held.0[eye], self.nodes[eye].rest);
        let shift: V3 = std::array::from_fn(|k| now.at[k] - rest.at[k]);
        let look = [(-shift[1] * 0.8).clamp(-0.35, 0.35), (shift[0] * 0.8).clamp(-0.45, 0.45)];
        let turn = |x: f32, y: f32| Some(super::Place { turn: turn_by(super::turn_of([x, y, 0.0]), own.turn), ..own });
        if what == "ball" {
            return turn(look[0], look[1]);
        }
        let open = (now.stretch[1] / rest.stretch[1].max(1e-6) - 0.1) / 0.9;
        // A lid that hangs of itself takes some of it, once it is low enough to meet the eye.
        let hangs = find("lid_").map_or(0.0, |l| (self.nodes[l].rest.at[1] - held.0[l].at[1] + shift[1]).max(0.0));
        let open = (open.max(0.0).powf(0.75) - 0.9 * (hangs - 0.3).max(0.0)).clamp(0.0, 1.15);
        // Laughing, the cheeks push the lower ones up to meet the others.
        let meet = if held.1 { MEET[1] } else { MEET[0] };
        let to = if what == "upper" { -OPEN[0] + 0.3 * look[0] } else { OPEN[1] + 0.2 * look[0] };
        turn(meet + (to - meet) * open, 0.0)
    }

    /// Which way the closed eye on joint `i` looks (right and front): square to
    /// the line between its ends. A head can stand turned on its body.
    fn outwards(&self, i: usize) -> [f32; 2] {
        let mut ends: Option<(&V3, &V3)> = None;
        for part in &self.nodes {
            // A part's skin names every joint there is: the points say which they follow.
            let Some(k) = part.skin.iter().position(|(j, _)| *j == i) else { continue };
            for mesh in &part.meshes {
                for (p, (joints, weights)) in mesh.points.iter().zip(&mesh.pulls) {
                    if usize::from(joints[0]) == k && weights[0] > 0.5 {
                        let (a, b) = ends.unwrap_or((p, p));
                        ends = Some((if p[0] < a[0] { p } else { a }, if p[0] > b[0] { p } else { b }));
                    }
                }
            }
        }
        let Some((a, b)) = ends else { return [0.0, 1.0] };
        let (x, z) = (b[0] - a[0], b[2] - a[2]);
        let long = x.hypot(z);
        if long < 1e-6 { [0.0, 1.0] } else { [-z / long, x / long] }
    }

    /// Its joints that swing, with the middle of what hangs on each.
    fn swings(&self) -> Vec<Swing> {
        let cloth = self.cloths();
        let mut out = Vec::new();
        for (n, node) in self.nodes.iter().enumerate() {
            let Some(spring) = spring(&node.name).filter(|_| !cloth.iter().any(|c| c.has(n))) else { continue };
            let (mut sum, mut many) = ([0.0f32; 3], 0.0f32);
            let mut add = |p: V3, w: f32| {
                (0..3).for_each(|i| sum[i] += p[i] * w);
                many += w;
            };
            for part in &self.nodes {
                for (k, (_, back)) in part.skin.iter().enumerate().filter(|(_, (j, _))| *j == n) {
                    for mesh in &part.meshes {
                        for (p, (joints, weights)) in mesh.points.iter().zip(&mesh.pulls) {
                            (0..4).filter(|i| usize::from(joints[*i]) == k && weights[*i] > 0.0).for_each(|i| add(at(back, *p), weights[i]));
                        }
                    }
                }
            }
            node.meshes.iter().filter(|m| m.pulls.is_empty()).flat_map(|m| &m.points).for_each(|p| add(*p, 1.0));
            if many < 1e-3 {
                continue;
            }
            // A bit further out than the middle: it is the end that swings.
            let belly = node.name == "belly";
            let tip = sum.map(|v| v / many * if belly { 1.0 } else { 1.5 });
            if belly || dot(tip, tip) > 0.05 {
                out.push(Swing { node: n, tip, spring, belly, now: [0.0; 3], speed: [0.0; 3], bent: [0.0; 3] });
            }
        }
        out
    }

    /// Does it act and swing?
    pub(crate) fn is_alive(&self) -> bool {
        self.alive
    }

    /// Where its eyes are for a pose, right and up from its feet as seen.
    pub(crate) fn gaze_from(&self, held: &Held, yaw: f32) -> Option<[f32; 2]> {
        let i = self.nodes.iter().position(|n| n.name == "at_eyes")?;
        let m = self.placed(held)[i];
        let [x, y, _] = at(&super::mul(&turned([super::TILT, 0.0, 0.0]), &turned([0.0, yaw, 0.0])), [m[3][0], m[3][1], m[3][2]]);
        Some([x, y])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Moves, Stance};

    fn walrus() -> std::sync::Arc<crate::model_files::Figure> {
        crate::model_files::villager(crate::model_files::Villager::Walrus).unwrap()
    }

    fn still(clip: &str, time: f64) -> Now<'_> {
        Now { time, clip, look: [0.0; 2], head: 1.0, blink: 0.0, drowsy: false, touch: Touch::default() }
    }

    #[test]
    fn standing_still_nothing_swings_and_a_jump_settles() {
        let f = walrus();
        let rest = |_: &Moves| f.model.hold(&Stance::default());
        let mut s = Spirit::default();
        for n in 0..120 {
            let mut h = rest(&f.moves);
            s.live(&f.model, &mut h, &still("idle", f64::from(n) / 60.0));
            assert!(h.apart(&rest(&f.moves)) < 0.01, "{n}");
        }
        // Thrown up by five units and held there: it swings, and is still again in the end.
        let (mut most, mut last) = (0.0f32, 0.0);
        for n in 120..600 {
            let mut h = rest(&f.moves);
            h.0[f.model.nodes.iter().position(|n| n.name == "body").unwrap()].at[1] += 5.0;
            let was = h.clone();
            s.live(&f.model, &mut h, &still("idle", f64::from(n) / 60.0));
            last = h.apart(&was);
            most = most.max(last);
        }
        assert!((0.1..0.75).contains(&most) && last < 0.02, "{most} {last}");
    }

    #[test]
    fn slow_frames_and_jumps_in_time_never_throw_it() {
        let f = walrus();
        let mut s = Spirit::default();
        for (n, time) in [0.0, 0.2, 0.21, 0.45, 9.0, 3.0, 3.2, 3.4, 3.6].into_iter().enumerate() {
            let mut h = f.model.hold(&Stance { clip: Some((&f.moves, "happy", n as f32 * 0.13)), ..Stance::default() });
            let was = h.clone();
            s.live(&f.model, &mut h, &still("happy", time));
            assert!(h.0.iter().all(|p| p.at.iter().chain(&p.turn).all(|v| v.is_finite())) && h.apart(&was) < 0.9);
        }
    }

    #[test]
    fn it_looks_where_it_is_told_and_each_mood_has_its_own_face() {
        let f = walrus();
        let i = f.model.nodes.iter().position(|n| n.name == "eye_l").unwrap();
        let eye = |mood, look| {
            let (mut s, mut h) = (Spirit::default(), f.model.hold(&Stance::default()));
            s.feel(mood, 0.0);
            s.live(&f.model, &mut h, &Now { look, ..still("idle", 0.0) });
            (h.0[i].at[0], h.0[i].stretch[1])
        };
        assert!(eye(Mood::Calm, [1.0, 0.0]).0 > eye(Mood::Calm, [-1.0, 0.0]).0 + 0.5);
        let mut open = Mood::ALL.map(|m| (eye(m, [0.0; 2]).1 * 100.0) as i32).to_vec();
        open.sort_unstable();
        open.dedup();
        assert_eq!(open.len(), 5);
    }
}

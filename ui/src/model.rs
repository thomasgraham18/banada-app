//! The 3D buddies: GLB files from Blender, where their joints are at a moment,
//! and pixels made of that on the processor (`render`), for the desktop buddy,
//! the tray, Discord and all that stands still. In the window the graphics
//! card draws them: `gpu.rs`, from what `layers` gives, by the same rules.
//! Change how one looks and the other has to follow.
//!
//! A model is parts hung on named joints (`body`, `head`, `arm_l`...); the
//! parts that bend (arms, tails) follow several joints at once. `Moves` are
//! the clips made in Blender (`wave`, `walk`...), kept by joint name as
//! changes from how the joint rests, so one species' clips do for all its
//! ages, and for another species that has none of its own yet.
//! The model's file says which parts get a dark line and count for the coloured
//! border (`line`, `border` on the part), and each material's flat colour
//! steps (`ramp`) and job (`slot`). The buddy's own two colours are put in
//! here, so one file does for every friend. Newer models are drawn with more
//! than flat steps: `drawn.rs`. Mr. Walrus has pictures of his own, no dark
//! line and no border: `real.rs`.

use crate::aura::Edge;
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, OnceLock},
};

mod alive;
mod cloth;
pub mod solid;
mod touch;

pub use alive::Mood;
pub(crate) use alive::{Now, Spirit};
pub(crate) use touch::Touch;

use crate::{
    drawn::{self, Drawn, Own, Spot},
    look::{self, LookAt},
    real::{self, Real},
};

/// A colour, 0 to 255.
pub type Rgb = [u8; 3];

/// What changes from friend to friend.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    /// The border.
    pub border: Rgb,
    /// Paw pads and inner ears.
    pub glow: Rgb,
    /// The nose.
    pub accent: Rgb,
    /// Beaks and webbed feet: the second colour in shade, plain and in light.
    pub accent_steps: [Rgb; 3],
}

/// A joint moved from how it was modelled: turned (radians, around the
/// model's own right, up and front), stretched, and lifted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub turn: [f32; 3],
    pub stretch: [f32; 3],
    pub lift: f32,
}

impl Default for Move {
    fn default() -> Self {
        Move { turn: [0.0; 3], stretch: [1.0; 3], lift: 0.0 }
    }
}

/// Where every joint of a model is in its parent, at one moment.
#[derive(Clone)]
///
/// And whether it laughs: then its closed eyes are arches.
pub struct Held(Vec<Place>, bool);

impl Held {

    /// The most any joint is turned against another pose.
    #[cfg(test)]
    pub(crate) fn apart(&self, other: &Held) -> f32 {
        let turn = |(a, b): (&Place, &Place)| 2.0 * a.turn.iter().zip(b.turn).map(|(a, b)| a * b).sum::<f32>().abs().min(1.0).acos();
        self.0.iter().zip(&other.0).map(turn).fold(0.0, f32::max)
    }
}

/// Where something worn goes.
#[derive(Clone, Copy, Debug)]
pub struct Put {
    /// "at_head", "at_eyes", "at_neck" or "at_hand_r".
    pub place: &'static str,
    /// The thing whose fit on this model it takes. A crown on top of a hat takes the hat's.
    pub like: &'static str,
    /// How much higher, on top of another thing.
    pub higher: f32,
}

/// On the ground: turned over in the picture by `turn` (clockwise, radians), it
/// is laid back `back` around its feet, its top away from you. The picture is
/// drawn before it is turned over, so only the laying is in it, unless `whole`.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Lies {
    pub turn: f32,
    pub back: f32,
    pub whole: bool,
}

/// How it stands: which way it faces and what its joints do.
#[derive(Clone, Default)]
pub struct Stance<'a> {
    /// Turned to its left (radians); 0 looks straight at you.
    pub yaw: f32,
    /// It lies down, seen from above (`Lies`).
    pub lies: Lies,
    /// A clip and how many seconds into it. One the moves don't have is left out.
    pub clip: Option<(&'a Moves, &'a str, f32)>,
    /// On top of the clip.
    pub moves: Vec<(&'static str, Move)>,
    /// How it stood before, and how much of that is left (1 to 0): so it goes
    /// from one move into another without a jump.
    pub from: Option<(Held, f32)>,
    /// The model's own accessories left out, by where they sit ("neck",
    /// "hand", "head", "eyes"): something else is worn there.
    pub without: &'a [&'static str],
    /// Put on it: a model of its own, and where.
    pub worn: Vec<(&'a Model, Put)>,
    /// Its own scarf in other colours, each in shade, plain and in light: the
    /// wool, then the stripes and the fringe.
    pub scarf: Option<[[Rgb; 3]; 2]>,
    /// Painted over in one of the other looks: only itself, not what it wears.
    pub look: Option<LookAt>,
    /// An aura's light along the outline, where the solid border would be.
    pub edge: Option<Edge>,
    /// Snow settled on what faces the sky, 0 (none) to 1.
    pub snow: f32,
    /// Only its head and what is on it. In `render` alone.
    pub head_only: bool,
    /// Without the solid border round it (the camos' cards). In `render` alone.
    pub bare: bool,
    /// Without the water it swims in. In `render` alone.
    pub dry: bool,
}

/// Columns, as in glTF.
pub(crate) type Mat = [[f32; 4]; 4];
type V3 = [f32; 3];

const ONE: Mat = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
/// Does snow lie here? `facing`: as seen; `at`: on the model standing still,
/// so the edge of a patch stays where it is on a moving one. The card has its
/// own copy (`gpu`).
fn snowy(facing: V3, at: V3, amount: f32) -> bool {
    facing[1] + 0.09 * (at[0] * 2.3 + at[2]).sin() * (at[2] * 1.9 - at[1]).sin() > 1.0 - 0.45 * amount
}

fn snow_colour(light: f32) -> Rgb {
    if light > 0.6 { SNOW[0] } else { SNOW[1] }
}

/// Settled snow, in the light and out of it.
pub(crate) const SNOW: [Rgb; 2] = [[236, 246, 255], [190, 214, 246]];

/// Where the drawn light comes from. It stays put when a buddy turns.
pub(crate) const LIGHT: V3 = [-0.451, 0.661, 0.601];
/// Seen from a little above.
const TILT: f32 = 0.13;
pub(crate) const INK: Rgb = [0x1d, 0x2c, 0x66];
/// The border's width in the model's units (a buddy is about 20 tall).
pub(crate) const BORDER: f32 = 0.8;
/// The dark line never gets thinner than this many pixels, nor the border
/// than twice that, so a small one still reads.
pub(crate) const THINNEST: f32 = 0.7;

/// Pixels are worked out this much finer each way, then averaged. Big
/// pictures need it less, and it is most of what they cost.
fn fineness(scale: f32) -> usize {
    if scale > 7.0 {
        2
    } else {
        3
    }
}

fn mul(a: &Mat, b: &Mat) -> Mat {
    std::array::from_fn(|c| std::array::from_fn(|r| (0..4).map(|k| a[k][r] * b[c][k]).sum()))
}

fn at(m: &Mat, p: V3) -> V3 {
    std::array::from_fn(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r])
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-9);
    a.map(|v| v / l)
}

fn turned([x, y, z]: V3) -> Mat {
    let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
    let rx = [[1.0, 0.0, 0.0, 0.0], [0.0, cx, sx, 0.0], [0.0, -sx, cx, 0.0], ONE[3]];
    let ry = [[cy, 0.0, -sy, 0.0], ONE[1], [sy, 0.0, cy, 0.0], ONE[3]];
    let rz = [[cz, sz, 0.0, 0.0], [-sz, cz, 0.0, 0.0], ONE[2], ONE[3]];
    mul(&rz, &mul(&ry, &rx))
}

/// Normals go by the inverse transpose; its cofactors do, as length is fixed after.
fn normals(m: &Mat) -> [V3; 3] {
    let c = |i: usize| [m[i][0], m[i][1], m[i][2]];
    [cross(c(1), c(2)), cross(c(2), c(0)), cross(c(0), c(1))]
}

/// Quaternions, x y z w.
type Quat = [f32; 4];

fn turn_by([ax, ay, az, aw]: Quat, [bx, by, bz, bw]: Quat) -> Quat {
    [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}

fn back([x, y, z, w]: Quat) -> Quat {
    [-x, -y, -z, w]
}

/// Around the model's own right, then up, then front.
fn turn_of(turn: V3) -> Quat {
    let half = |i: usize| (turn[i] / 2.0).sin_cos();
    let ((sx, cx), (sy, cy), (sz, cz)) = (half(0), half(1), half(2));
    turn_by([0.0, 0.0, sz, cz], turn_by([0.0, sy, 0.0, cy], [sx, 0.0, 0.0, cx]))
}

/// Between two turns, the short way.
fn between(a: Quat, b: Quat, t: f32) -> Quat {
    let same: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    let side = if same < 0.0 { -1.0 } else { 1.0 };
    let q: Quat = std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * side * t);
    let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    q.map(|v| v / l)
}

/// Where a joint is in its parent: moved, turned, stretched.
#[derive(Clone, Copy, Debug)]
struct Place {
    at: V3,
    turn: Quat,
    stretch: V3,
}

impl Place {
    fn of(node: &gltf::Node) -> Place {
        let (at, turn, stretch) = node.transform().decomposed();
        Place { at, turn, stretch }
    }

    fn matrix(&self) -> Mat {
        let [x, y, z, w] = self.turn;
        let [sx, sy, sz] = self.stretch;
        [
            [(1.0 - 2.0 * (y * y + z * z)) * sx, 2.0 * (x * y + z * w) * sx, 2.0 * (x * z - y * w) * sx, 0.0],
            [2.0 * (x * y - z * w) * sy, (1.0 - 2.0 * (x * x + z * z)) * sy, 2.0 * (y * z + x * w) * sy, 0.0],
            [2.0 * (x * z + y * w) * sz, 2.0 * (y * z - x * w) * sz, (1.0 - 2.0 * (x * x + y * y)) * sz, 0.0],
            [self.at[0], self.at[1], self.at[2], 1.0],
        ]
    }
}

/// One joint's part in a clip: values at moments, as changes from its rest.
/// The clips have twelve moments a second; what is between them is a smooth
/// line through them, which never goes past the values it was given.
struct Track<const N: usize> {
    times: Vec<f32>,
    values: Vec<[f32; N]>,
    /// It goes round: the end runs on into the start.
    round: bool,
}

impl<const N: usize> Track<N> {
    fn at(&self, t: f32) -> [f32; N] {
        let next = self.times.partition_point(|at| *at <= t);
        if next == 0 {
            return self.values[0];
        }
        let count = self.times.len();
        if next == count {
            return self.values[next - 1];
        }
        let (a, b) = (self.times[next - 1], self.times[next]);
        let f = (t - a) / (b - a).max(1e-6);
        let (p, q) = (self.values[next - 1], self.values[next]);
        // The ones on either side; at an end that doesn't go round, a stop.
        let before = if next >= 2 { self.values[next - 2] } else if self.round && count > 2 { self.values[count - 2] } else { p };
        let after = if next + 1 < count { self.values[next + 1] } else if self.round && count > 2 { self.values[1] } else { q };
        // How fast it goes through a value: not at all where it turns back.
        let speed = |a: f32, b: f32| if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) };
        std::array::from_fn(|i| {
            let (own, m0) = (q[i] - p[i], speed(p[i] - before[i], q[i] - p[i]));
            let m1 = speed(own, after[i] - q[i]);
            let (f2, f3) = (f * f, f * f * f);
            p[i] + own * (3.0 * f2 - 2.0 * f3) + m0 * (f3 - 2.0 * f2 + f) + m1 * (f3 - f2)
        })
    }

    /// Bring its end round to its start, over the last moments of it.
    fn close(&mut self, length: f32) {
        const OVER: f32 = 0.4;
        let (first, over) = (self.values[0], OVER.min(length / 2.0));
        for (at, v) in self.times.iter().zip(&mut self.values) {
            let f = eased((at - (length - over)) / over);
            for (v, to) in v.iter_mut().zip(first) {
                *v += (to - *v) * f;
            }
        }
        self.round = true;
    }
}

/// 0 to 1, slow at both ends.
pub(crate) fn eased(f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

fn length_one(q: Quat) -> Quat {
    let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    q.map(|v| v / l)
}

#[derive(Default)]
struct Change {
    at: Option<Track<3>>,
    turn: Option<Track<4>>,
    stretch: Option<Track<3>>,
}

struct Clip {
    length: f32,
    joints: HashMap<String, Change>,
}

/// The most a buddy's body and head get longer or flatter in a move.
const FIRM: f32 = 0.03;

/// Seconds the squash of a landing takes.
pub(crate) const LANDING: f32 = 0.2;
/// How high (in a model's units) is a jump, not a step or a breath.
const OFF_THE_GROUND: f32 = 0.8;

/// A species' clips, by name.
#[derive(Default)]
pub struct Moves(HashMap<String, Clip>);

impl Moves {
    /// The clips in a GLB file. `None`: it isn't one.
    pub fn read(glb: &[u8]) -> Option<Moves> {
        let file = gltf::Gltf::from_slice(glb).ok()?;
        let blob = file.blob.as_deref()?;
        let mut clips = HashMap::new();
        for a in file.animations() {
            let mut clip = Clip { length: 0.0, joints: HashMap::new() };
            for c in a.channels() {
                let (node, reader) = (c.target().node(), c.reader(|b| (b.index() == 0).then_some(blob)));
                let rest = Place::of(&node);
                let times: Vec<f32> = reader.read_inputs()?.collect();
                clip.length = clip.length.max(*times.last()?);
                let change = clip.joints.entry(node.name()?.to_owned()).or_default();
                let sound = |n: usize| (n == times.len()).then_some(());
                use gltf::animation::util::ReadOutputs;
                match reader.read_outputs()? {
                    ReadOutputs::Translations(v) => {
                        let values: Vec<V3> = v.map(|v| std::array::from_fn(|i| v[i] - rest.at[i])).collect();
                        sound(values.len())?;
                        change.at = Some(Track { times, values, round: false });
                    }
                    ReadOutputs::Rotations(v) => {
                        let mut values: Vec<Quat> = v.into_f32().map(|q| turn_by(back(rest.turn), q)).collect();
                        // A turn has two ways of being written: the same one all along.
                        for i in 1..values.len() {
                            if values[i].iter().zip(values[i - 1]).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
                                values[i] = values[i].map(|v| -v);
                            }
                        }
                        sound(values.len())?;
                        change.turn = Some(Track { times, values, round: false });
                    }
                    ReadOutputs::Scales(v) => {
                        let values: Vec<V3> = v.map(|v| std::array::from_fn(|i| v[i] / rest.stretch[i].max(1e-6))).collect();
                        sound(values.len())?;
                        change.stretch = Some(Track { times, values, round: false });
                    }
                    ReadOutputs::MorphTargetWeights(_) => {}
                }
            }
            let name = a.name()?.to_owned();
            // All but waking up end where they began, or nearly: made exact.
            if name != "wake" {
                for change in clip.joints.values_mut() {
                    change.at.iter_mut().for_each(|t| t.close(clip.length));
                    change.turn.iter_mut().for_each(|t| t.close(clip.length));
                    change.stretch.iter_mut().for_each(|t| t.close(clip.length));
                }
            }
            clips.insert(name, clip);
        }
        Some(Moves(clips))
    }

    /// With hardly any squash and stretch of the body and the head: a buddy hops,
    /// it doesn't go up and down like an accordion. All of it growing or
    /// shrinking stays, and so does how it settles down to sleep.
    pub(crate) fn firm(mut self) -> Moves {
        let clips = self.0.iter_mut().filter(|(name, _)| !matches!(name.as_str(), "sleep" | "wake"));
        for (joint, change) in clips.flat_map(|(_, clip)| clip.joints.iter_mut()) {
            if matches!(joint.as_str(), "root" | "body" | "head") {
                for by in change.stretch.iter_mut().flat_map(|t| t.values.iter_mut()) {
                    let whole = by.iter().product::<f32>().max(1e-6).cbrt();
                    *by = by.map(|v| whole * (v / whole).clamp(1.0 - FIRM, 1.0 + FIRM));
                }
            }
        }
        self
    }

    /// How squashed it is `t` seconds into `clip` for having just come down
    /// from a jump in it: 0, up to 1, and back to 0 within `LANDING`.
    pub(crate) fn landing(&self, clip: &str, t: f32) -> f32 {
        let Some(clip) = self.0.get(clip) else { return 0.0 };
        let Some(at) = clip.joints.get("root").and_then(|c| c.at.as_ref()) else { return 0.0 };
        let high = |t: f32| at.at(t.rem_euclid(clip.length.max(1e-3)))[1];
        if t < LANDING || high(t) > OFF_THE_GROUND {
            return 0.0;
        }
        const STEPS: u8 = 12;
        let since = (1..=STEPS).map(|i| LANDING * f32::from(i) / f32::from(STEPS)).find(|back| high(t - back) > OFF_THE_GROUND);
        since.map_or(0.0, |since| (std::f32::consts::PI * since / LANDING).sin())
    }

    /// Has it this clip?
    pub fn has(&self, clip: &str) -> bool {
        self.0.contains_key(clip)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// How long a clip takes, in seconds. `None`: these moves lack it.
    pub fn length(&self, clip: &str) -> Option<f32> {
        self.0.get(clip).map(|c| c.length)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Own,
    Glow,
    Accent,
    AccentSteps,
}

struct Material {
    name: String,
    slot: Slot,
    /// From where on the light scale (0 dark, 1 light) each colour counts.
    ramp: Vec<(f32, Rgb)>,
    drawn: Option<Drawn>,
    real: Option<Real>,
}

/// How wet or polished a material is, by its name: a lit scene puts a glint
/// of the fire on it (`lit`).
fn shine(material: &str) -> f32 {
    match material.split('.').next().unwrap_or_default() {
        "eye" => 1.0,
        // The catchlight drawn in an eye: it moves instead.
        "glint" | "glint2" => -1.0,
        "nose" | "ivory" | "claw" | "gold" | "horn" | "beak" => 0.7,
        _ => 0.0,
    }
}

struct Mesh {
    material: usize,
    points: Vec<V3>,
    normals: Vec<V3>,
    /// Each point's tint and shade. Empty: none has any.
    own: Vec<Own>,
    /// Where each point is on the model's pictures (`real.rs`), up being up. Empty: nowhere.
    sheet: Vec<[f32; 2]>,
    faces: Vec<[u32; 3]>,
    /// For a part that bends: which joints (of its node's `skin`) pull each
    /// point, and how much. Empty: the whole part goes with its node.
    pulls: Vec<([u16; 4], [f32; 4])>,
}

impl Mesh {
    /// Where point `n` goes, given its node's `Model::pulled`.
    fn pull(&self, n: usize, pulled: &[Mat]) -> Mat {
        let Some((joints, weights)) = self.pulls.get(n) else {
            return pulled[0];
        };
        // Most points follow one joint.
        if weights[0] >= 0.999 {
            return pulled[1 + usize::from(joints[0])];
        }
        let mut m = [[0.0; 4]; 4];
        for (j, w) in joints.iter().zip(weights).filter(|(_, w)| **w > 0.0) {
            for (to, from) in m.iter_mut().flatten().zip(pulled[1 + usize::from(*j)].iter().flatten()) {
                *to += from * w;
            }
        }
        m
    }
}

struct Node {
    name: String,
    parent: Option<usize>,
    rest: Place,
    meshes: Vec<Mesh>,
    /// Its dark line's width; 0 for none. Below 0: it is a hair this thin, and
    /// is never drawn thinner than can be seen.
    line: f32,
    border: bool,
    /// The place it is worn, if it is an accessory of the model's own.
    base: Option<String>,
    /// The joints its parts bend with, and the way back from each one's rest.
    skin: Vec<(usize, Mat)>,
}

pub struct Model {
    materials: Vec<Material>,
    /// Parents come before their children.
    nodes: Vec<Node>,
    /// The box around it standing straight: left, bottom, right, top, seen from the front.
    pub bounds: [f32; 4],
    /// How far round it stands when nothing else is said: one on all fours shows its side.
    pub turn: f32,
    /// How big it is next to a young one (1). Its line and border go by it.
    pub size: f32,
    /// How big its head is next to a young one's: what it wears goes by it.
    pub hat: f32,
    /// Where on its place each thing goes and how big it is there, for a head
    /// of its own shape (`scripts/fit_worn.py`). The others grow with `hat`.
    fits: HashMap<String, Mat>,
    /// Its dark line's colour.
    ink: Rgb,
    /// How big its eyes are next to a young fox's: how far they and the lids go.
    eyes: f32,
    /// Its face acts and its loose parts swing.
    alive: bool,
    baked: OnceLock<Baked>,
    /// Which way each closed eye looks, by its joint.
    outwards: OnceLock<HashMap<usize, [f32; 2]>>,
}

/// The most colour steps a material has.
pub(crate) const STEPS: usize = 4;
/// The rows of numbers a coat takes.
pub(crate) const COAT: usize = STEPS + drawn::ROWS;

/// A model as the graphics card keeps it: everything in one list, each corner
/// with the slots that pull it.
#[derive(Default)]
pub(crate) struct Baked {
    pub corners: Vec<Corner>,
    pub faces: Vec<u32>,
    /// A node, and the way back from its rest.
    pub slots: Vec<(usize, Mat)>,
    pub coats: Vec<Coat>,
    /// Has any of it a dark line; does any count for the border; has any pictures?
    pub lined: bool,
    pub bordered: bool,
    pub pictured: bool,
}

/// One after the other as `gpu.rs` tells the card: numbers with a point, then four bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Corner {
    pub at: V3,
    pub facing: V3,
    pub joints: [f32; 4],
    pub weights: [f32; 4],
    pub coat: f32,
    pub line: f32,
    pub border: f32,
    pub own: Own,
    pub sheet: [f32; 2],
}

/// Parts that always have the same colours.
#[derive(PartialEq)]
pub(crate) struct Coat {
    material: usize,
    base: Option<String>,
    trim: bool,
    /// What a look paints it as (`look.rs`).
    kind: look::Kind,
}

/// A line of the third look's, or a part of one of its stars: from `a` to `b`
/// in the picture's pixels, `half` as wide on each side, with round ends.
#[derive(Clone, Copy)]
pub(crate) struct Stroke {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub half: f32,
    pub colour: Rgb,
}

fn colour(word: &str) -> Option<Rgb> {
    let n = u32::from_str_radix(word.strip_prefix('#')?, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// One thing's fit as a file has it: `toque:x y z wide high deep lean aside tilt`, from its place and in
/// the model's units; then, in radians, how far it leans back, looks to its left and tips over.
fn fit(word: &str) -> Option<(String, Mat)> {
    let (name, numbers) = word.split_once(':')?;
    let n: Vec<f32> = numbers.split_whitespace().map(|v| v.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
    let &[x, y, z, wide, high, deep, lean, aside, tilt] = n.as_slice() else { return None };
    let mut m = turned([-lean, aside, tilt]);
    for (row, by) in m.iter_mut().zip([wide, high, deep]) {
        *row = row.map(|v| v * by.clamp(0.05, 10.0));
    }
    m[3] = [x, y, z, 1.0];
    Some((name.trim().to_owned(), m))
}

type Extras = HashMap<String, serde_json::Value>;

fn extras(raw: &gltf::json::Extras) -> Extras {
    raw.as_ref().and_then(|e| serde_json::from_str(e.get()).ok()).unwrap_or_default()
}

impl Model {
    /// Read a GLB file. `None` if it isn't one, or has no parts.
    pub fn read(glb: &[u8]) -> Option<Model> {
        let file = gltf::Gltf::from_slice(glb).ok()?;
        let blob = file.blob.as_deref()?;
        let materials = file
            .materials()
            .map(|m| {
                let e = extras(m.extras());
                let word = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or_default();
                let mut ramp: Vec<(f32, Rgb)> = word("ramp")
                    .split(' ')
                    .filter_map(|step| {
                        let (from, c) = step.split_once(':')?;
                        Some((from.parse().ok()?, colour(c)?))
                    })
                    .collect();
                if ramp.is_empty() {
                    let c = m.pbr_metallic_roughness().base_color_factor();
                    let s = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                    ramp.push((0.0, [0, 1, 2].map(|i| (s(c[i]) * 255.0).round() as u8)));
                }
                let slot = match word("slot") {
                    "glow" => Slot::Glow,
                    "accent" => Slot::Accent,
                    "accent_steps" => Slot::AccentSteps,
                    _ => Slot::Own,
                };
                let drawn = Drawn::read(word("drawn"), colour(word("weave")));
                Material { name: m.name().unwrap_or_default().to_owned(), slot, ramp, drawn, real: Real::read(word("real")) }
            })
            .collect();
        let mut turn = -0.2;
        let (mut size, mut hat, mut eyes, mut ink, mut alive) = (1.0, 1.0, 1.0, INK, false);
        let mut fits = HashMap::new();
        let mut nodes: Vec<Node> = Vec::new();
        // Where each of the file's nodes went, and the skins until all are known.
        let mut spots: HashMap<usize, usize> = HashMap::new();
        let mut skins: Vec<(usize, Vec<usize>, Vec<Mat>)> = Vec::new();
        let scene = file.default_scene().or_else(|| file.scenes().next())?;
        let mut todo: Vec<(gltf::Node, Option<usize>)> = scene.nodes().map(|n| (n, None)).collect();
        while let Some((node, parent)) = todo.pop() {
            let e = extras(node.extras());
            let number = |k: &str| e.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            if e.contains_key("turn") {
                turn = number("turn");
            }
            if e.contains_key("size") {
                size = number("size").clamp(0.1, 10.0);
            }
            if e.contains_key("hat") {
                hat = number("hat").clamp(0.1, 10.0);
            }
            if e.contains_key("eyes") {
                eyes = number("eyes").clamp(0.1, 4.0);
            }
            alive |= number("alive") > 0.0;
            if let Some(all) = e.get("fits").and_then(|v| v.as_str()) {
                fits.extend(all.split(';').filter_map(fit));
            }
            if let Some(c) = e.get("ink").and_then(|v| colour(v.as_str()?)) {
                ink = c;
            }
            let mut meshes = Vec::new();
            for p in node.mesh().iter().flat_map(|m| m.primitives()) {
                let reader = p.reader(|b| (b.index() == 0).then_some(blob));
                let points: Vec<V3> = reader.read_positions()?.collect();
                let faces: Vec<u32> = reader.read_indices()?.into_u32().collect();
                if faces.iter().any(|&i| i as usize >= points.len()) {
                    return None;
                }
                let normals: Vec<V3> = reader.read_normals()?.collect();
                (normals.len() == points.len()).then_some(())?;
                let joints = node.skin().map_or(0, |s| s.joints().count());
                let pulls: Vec<([u16; 4], [f32; 4])> = match (reader.read_joints(0), reader.read_weights(0)) {
                    (Some(j), Some(w)) if joints > 0 => j.into_u16().zip(w.into_f32()).collect(),
                    _ => Vec::new(),
                };
                let sound = |(j, w): &([u16; 4], [f32; 4])| j.iter().zip(w).all(|(j, w)| *w == 0.0 || usize::from(*j) < joints);
                if !(pulls.is_empty() || pulls.len() == points.len() && pulls.iter().all(sound)) {
                    return None;
                }
                let own: Vec<Own> = reader.read_colors(0).map(|c| c.into_rgba_u8().collect()).unwrap_or_default();
                (own.is_empty() || own.len() == points.len()).then_some(())?;
                let sheet: Vec<[f32; 2]> = reader.read_tex_coords(0).map(|c| c.into_f32().collect()).unwrap_or_default();
                (sheet.is_empty() || sheet.len() == points.len()).then_some(())?;
                meshes.push(Mesh { own, sheet, pulls, material: p.material().index()?, points, normals, faces: faces.as_chunks::<3>().0.to_vec() });
            }
            let own = nodes.len();
            spots.insert(node.index(), own);
            if let Some(skin) = node.skin() {
                let back: Vec<Mat> = skin.reader(|b| (b.index() == 0).then_some(blob)).read_inverse_bind_matrices()?.collect();
                let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
                (back.len() == joints.len()).then_some(())?;
                skins.push((own, joints, back));
            }
            nodes.push(Node {
                skin: Vec::new(),
                name: node.name().unwrap_or_default().to_owned(),
                parent,
                rest: Place::of(&node),
                meshes,
                line: number("line"),
                border: number("border") > 0.0,
                base: e.get("base").and_then(|v| v.as_str()).map(str::to_owned),
            });
            todo.extend(node.children().map(|c| (c, Some(own))));
        }
        for (own, joints, back) in skins {
            nodes[own].skin = joints.iter().map(|j| spots.get(j).copied()).zip(back).map(|(j, b)| Some((j?, b))).collect::<Option<_>>()?;
        }
        let mut model = Model { materials, nodes, bounds: [0.0; 4], turn, size, hat, eyes, fits, ink, alive, baked: OnceLock::new(), outwards: OnceLock::new() };
        let places = model.places(&Stance::default());
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (i, node) in model.nodes.iter().enumerate() {
            let pulled = model.pulled(i, &places, &ONE);
            for (mesh, n) in node.meshes.iter().flat_map(|m| (0..m.points.len()).map(move |n| (m, n))) {
                let [x, y, _] = at(&mesh.pull(n, &pulled), mesh.points[n]);
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        (b[0] < b[2]).then_some(())?;
        model.bounds = b;
        Some(model)
    }

    /// Has it a joint (or a place for a hat, `at_head`) of this name?
    pub fn has(&self, name: &str) -> bool {
        self.nodes.iter().any(|n| n.name == name)
    }

    /// Those of its joints that move a little by themselves (`living.rs`).
    pub(crate) fn joints(&self) -> Vec<&'static str> {
        const OWN: [&str; 10] = ["head", "head_l", "head_r", "eye_l", "eye_r", "ear_l", "ear_r", "tail", "tail_2", "scarf_tail"];
        OWN.into_iter().filter(|j| self.has(j)).collect()
    }

    /// Has it an accessory of its own there ("neck", "hand")?
    pub fn wears(&self, base: &str) -> bool {
        self.nodes.iter().any(|n| n.base.as_deref() == Some(base))
    }

    /// How far it stands out from its middle, and how high it is: most of it, in its own units.
    pub(crate) fn girth(&self, stance: &Stance) -> [f32; 2] {
        let (view, places) = (turned([0.0, stance.yaw, 0.0]), self.places(stance));
        let (mut out, mut high) = (Vec::new(), 0.0f32);
        for (i, node) in self.nodes.iter().enumerate() {
            let pulled = self.pulled(i, &places, &view);
            for (mesh, n) in node.meshes.iter().flat_map(|m| (0..m.points.len()).map(move |n| (m, n))) {
                let [x, y, z] = at(&mesh.pull(n, &pulled), mesh.points[n]);
                out.push(x.hypot(z));
                high = high.max(y);
            }
        }
        out.sort_by(f32::total_cmp);
        [out.get(out.len() * 9 / 10).copied().unwrap_or(1.0), high]
    }

    pub fn triangles(&self) -> usize {
        self.nodes.iter().flat_map(|n| &n.meshes).map(|m| m.faces.len()).sum()
    }

    /// Where every joint is in its parent, for a stance: what `Stance::from` takes.
    pub fn hold(&self, stance: &Stance) -> Held {
        let clip = stance.clip.and_then(|(moves, name, t)| Some((moves.0.get(name)?, t)));
        let from = stance.from.as_ref().filter(|(held, left)| held.0.len() == self.nodes.len() && *left > 0.0);
        let mix = |a: V3, b: V3, t: f32| std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t);
        let place = |(i, node): (usize, &Node)| {
            let mut place = node.rest;
            if let Some((change, t)) = clip.and_then(|(c, t)| Some((c.joints.get(&node.name)?, t))) {
                if let Some(by) = change.at.as_ref().map(|c| c.at(t)) {
                    place.at = std::array::from_fn(|i| place.at[i] + by[i]);
                }
                if let Some(by) = change.turn.as_ref().map(|c| c.at(t)) {
                    place.turn = turn_by(place.turn, length_one(by));
                }
                if let Some(by) = change.stretch.as_ref().map(|c| c.at(t)) {
                    place.stretch = std::array::from_fn(|i| place.stretch[i] * by[i]);
                }
            }
            // Something it holds in some moves only (`prop_`): away in the others.
            if node.name.starts_with("prop_") && !clip.is_some_and(|(c, _)| c.joints.get(&node.name).is_some_and(|j| j.stretch.is_some())) {
                place.stretch = [0.01; 3];
            }
            for (_, m) in stance.moves.iter().filter(|(name, _)| *name == node.name) {
                // Turned around the joint in its parent's directions, on top of how it rests.
                place.turn = turn_by(turn_of(m.turn), place.turn);
                place.stretch = std::array::from_fn(|i| place.stretch[i] * m.stretch[i]);
                place.at[1] += m.lift;
            }
            if let Some((held, left)) = from {
                let was = held.0[i];
                place = Place { at: mix(place.at, was.at, *left), turn: between(place.turn, was.turn, *left), stretch: mix(place.stretch, was.stretch, *left) };
            }
            place
        };
        let laughs = stance.clip.is_some_and(|(_, name, _)| matches!(name, "happy" | "pleased")) || from.is_some_and(|(held, left)| held.1 && *left > 0.5);
        Held(self.nodes.iter().enumerate().map(place).collect(), laughs)
    }

    /// Where every part is, for a stance.
    fn places(&self, stance: &Stance) -> Vec<Mat> {
        self.placed(&self.hold(stance))
    }

    fn placed(&self, held: &Held) -> Vec<Mat> {
        let mut out: Vec<Mat> = Vec::with_capacity(self.nodes.len());
        for (i, (node, place)) in self.nodes.iter().zip(&held.0).enumerate() {
            let own = self.shut(i, held).unwrap_or(*place).matrix();
            out.push(node.parent.map_or(own, |p| mul(&out[p], &own)));
        }
        out
    }

    /// For node `i`: its own matrix, then one for each joint its parts bend with.
    fn pulled(&self, i: usize, places: &[Mat], view: &Mat) -> Vec<Mat> {
        std::iter::once(mul(view, &places[i])).chain(self.nodes[i].skin.iter().map(|(j, back)| mul(view, &mul(&places[*j], back)))).collect()
    }

    fn colours(&self, material: &Material, paint: &Paint) -> Vec<(f32, Rgb)> {
        match material.slot {
            Slot::Own => material.ramp.clone(),
            Slot::Glow => vec![(0.0, paint.glow)],
            Slot::Accent => vec![(0.0, paint.accent)],
            Slot::AccentSteps => [0.0, 0.42, 0.78].into_iter().zip(paint.accent_steps).collect(),
        }
    }

    fn view(yaw: f32, lies: Lies) -> Mat {
        let view = mul(&turned([TILT, 0.0, 0.0]), &turned([0.0, yaw, 0.0]));
        if lies.back == 0.0 {
            return view;
        }
        let laid = mul(&turned([-lies.back, 0.0, 0.0]), &mul(&turned([0.0, 0.0, -lies.turn]), &view));
        if lies.whole { laid } else { mul(&turned([0.0, 0.0, lies.turn]), &laid) }
    }

    /// Where a joint or place of this name is, in the model's units from its
    /// feet: right and up, as seen.
    pub fn spot(&self, name: &str, stance: &Stance) -> Option<[f32; 2]> {
        let i = self.nodes.iter().position(|n| n.name == name)?;
        let [x, y, _] = at(&Self::view(stance.yaw, stance.lies), {
            let m = self.places(stance)[i];
            [m[3][0], m[3][1], m[3][2]]
        });
        Some([x, y])
    }

    /// Draw it `wide` by `high` pixels, `scale` pixels to a unit of the
    /// model, with its feet's middle at `foot`: premultiplied RGBA, row by row.
    pub fn render(&self, paint: &Paint, stance: &Stance, [wide, high]: [usize; 2], scale: f32, foot: [f32; 2]) -> Vec<u8> {
        let fine = fineness(scale);
        let (w, h) = (wide * fine, high * fine);
        let mut canvas = Canvas { fine, w, h, depth: vec![f32::MIN; w * h], colour: vec![[0; 4]; w * h], border: vec![false; w * h] };
        let (view, places) = (Self::view(stance.yaw, stance.lies), self.places(stance));
        let screen = Screen { k: scale * fine as f32, foot: foot.map(|v| v * fine as f32), fat: self.size };
        self.draw(&mut canvas, paint, &screen, &view, &places, stance);
        for (thing, put) in stance.worn.iter().filter(|(_, put)| !stance.head_only || matches!(put.place, "at_head" | "at_eyes")) {
            let Some(m) = self.wearing(&places, *put) else { continue };
            thing.draw(&mut canvas, paint, &screen, &mul(&view, &m), &thing.places(&Stance::default()), &Stance { snow: stance.snow, ..Stance::default() });
        }
        if let Some(look) = stance.look {
            self.points(&mut canvas, &look, &screen, &view, &places);
        }
        let reach = (BORDER * self.size * scale).max(2.0 * THINNEST);
        match stance.look {
            Some(look) => canvas.finish(wide, high, |x, y| look.border((x as f32 - foot[0]) / scale, (foot[1] - y as f32) / scale), |far| (reach + 0.5 - far).clamp(0.0, 1.0)),
            None => match stance.edge {
                Some(edge) => canvas.finish(wide, high, |_, y| mix_rgb(edge.high, edge.low, (y as f32 + 0.5) / high as f32), |far| edge.at(far, reach)),
                None => canvas.finish(wide, high, |_, _| paint.border, |far| if stance.bare { 0.0 } else { (reach + 0.5 - far).clamp(0.0, 1.0) }),
            },
        }
    }

    /// The third look's points and the lines between them, which go on top of it all.
    fn points(&self, canvas: &mut Canvas, look: &LookAt, to: &Screen, view: &Mat, places: &[Mat]) {
        for s in self.strokes(look, to, canvas.fine as f32, view, places) {
            canvas.stroke(s.a, s.b, s.half, s.colour);
        }
    }

    /// `points` for the graphics card: in the picture's own pixels, for it in
    /// `held`, `scale` pixels to a unit, its feet at `foot`.
    pub(crate) fn stars(&self, look: &LookAt, yaw: f32, lies: Lies, held: &Held, scale: f32, foot: [f32; 2]) -> Vec<Stroke> {
        let screen = Screen { k: scale, foot, fat: self.size };
        self.strokes(look, &screen, 1.0, &Self::view(yaw, lies), &self.placed(held))
    }

    /// Which vertex (of which part and mesh) each point goes with: the nearest
    /// of its own part, or of any. Worked out once: models are kept as long as
    /// the program runs, so where one is names it.
    fn anchors(&self, points: &look::Points) -> Arc<Vec<Option<(usize, usize, usize)>>> {
        type Kept = HashMap<(usize, usize), Arc<Vec<Option<(usize, usize, usize)>>>>;
        static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);
        let key = (self as *const Model as usize, points as *const look::Points as usize);
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        kept.entry(key)
            .or_insert_with(|| {
                Arc::new(
                    points
                        .p
                        .iter()
                        .map(|(part, x, up, front, ..)| {
                            let rest = [x * self.size, up * self.size, front * self.size];
                            let mut near: Option<(bool, f32, (usize, usize, usize))> = None;
                            for (i, node) in self.nodes.iter().enumerate() {
                                let own = node.name.split('.').next().unwrap_or_default().starts_with(part.as_str());
                                for (m, mesh) in node.meshes.iter().enumerate() {
                                    for (n, p) in mesh.points.iter().enumerate() {
                                        let far: f32 = p.iter().zip(rest).map(|(a, b)| (a - b) * (a - b)).sum();
                                        if near.is_none_or(|(was, d, _)| (own && !was) || (own == was && far < d)) {
                                            near = Some((own, far, (i, m, n)));
                                        }
                                    }
                                }
                            }
                            near.map(|near| near.2)
                        })
                        .collect(),
                )
            })
            .clone()
    }

    fn strokes(&self, look: &LookAt, to: &Screen, fine: f32, view: &Mat, places: &[Mat]) -> Vec<Stroke> {
        let mut out = Vec::new();
        let Some(points) = look.points() else { return out };
        let anchors = self.anchors(points);
        let mut pulls: HashMap<usize, Vec<Mat>> = HashMap::new();
        let held: Vec<(V3, bool, f32)> = points
            .p
            .iter()
            .zip(anchors.iter())
            .map(|((_, x, up, front, way, head), near)| {
                let rest = [x * self.size, up * self.size, front * self.size];
                let p = near.map_or(rest, |(i, m, n)| {
                    let pulled = pulls.entry(i).or_insert_with(|| self.pulled(i, places, view));
                    at(&self.nodes[i].meshes[m].pull(n, pulled), rest)
                });
                ([to.foot[0] + p[0] * to.k, to.foot[1] - p[1] * to.k, p[2] * to.k], *head == 1, *way)
            })
            .collect();
        let unit = to.k * self.size;
        let face = self.nodes.iter().position(|n| n.name == "at_eyes").map(|i| {
            let m = places[i];
            let p = at(view, [m[3][0], m[3][1], m[3][2]]);
            [to.foot[0] + p[0] * to.k, to.foot[1] - p[1] * to.k]
        });
        let thick = (0.09 * unit).max(0.45 * fine);
        for &[a, b] in &points.l {
            let (Some(&(p, ph, pw)), Some(&(q, qh, qw))) = (held.get(a), held.get(b)) else { continue };
            // Nothing of the body's is drawn across the face.
            let across = face.filter(|_| !ph && !qh).is_some_and(|f| from_line(f, [p[0], p[1]], [q[0], q[1]]) < 3.0 * unit);
            if !across {
                out.push(Stroke { a: [p[0], p[1]], b: [q[0], q[1]], half: thick, colour: look.star((pw + qw) / 2.0).0 });
            }
        }
        for &(p, _, way) in &held {
            let (colour, size) = look.star(way);
            let long = (size * unit).max(1.6 * fine);
            let at = [p[0], p[1]];
            out.push(Stroke { a: [at[0] - long, at[1]], b: [at[0] + long, at[1]], half: thick, colour });
            out.push(Stroke { a: [at[0], at[1] - long], b: [at[0], at[1] + long], half: thick, colour });
            out.push(Stroke { a: at, b: at, half: long * 0.3, colour });
        }
        out
    }

    /// Has it been fitted for this thing?
    pub fn fits(&self, thing: &str) -> bool {
        self.fits.contains_key(thing)
    }

    /// Where something worn goes: upright as its head is, however the joint
    /// itself is stretched.
    fn wearing(&self, places: &[Mat], Put { place, like, higher }: Put) -> Option<Mat> {
        let mut m = places[self.nodes.iter().position(|n| n.name == place)?];
        let fit = self.fits.get(like);
        let by = if fit.is_some() { 1.0 } else { self.hat };
        for c in &mut m[..3] {
            let to = unit([c[0], c[1], c[2]]);
            *c = [to[0] * by, to[1] * by, to[2] * by, 0.0];
        }
        if let Some(fit) = fit {
            m = mul(&m, fit);
        }
        let up = m[1];
        for (to, up) in m[3].iter_mut().zip(up) {
            *to += up * higher;
        }
        Some(m)
    }

    /// Its shape as the graphics card keeps it, worked out once.
    pub(crate) fn baked(&self) -> &Baked {
        self.baked.get_or_init(|| {
            let mut out = Baked::default();
            for (i, node) in self.nodes.iter().enumerate() {
                for mesh in &node.meshes {
                    out.lined |= node.line > 0.0;
                    out.bordered |= node.border;
                    out.pictured |= self.materials[mesh.material].real.is_some();
                    let kind = look::kind(&node.name, &self.materials[mesh.material].name, node.base.as_deref() == Some("neck"));
                    let coat = Coat { material: mesh.material, base: node.base.clone(), trim: node.base.is_some() && ["stripe", "fringe"].iter().any(|n| node.name.starts_with(n)), kind };
                    let coat = out.coats.iter().position(|c| *c == coat).unwrap_or_else(|| {
                        out.coats.push(coat);
                        out.coats.len() - 1
                    }) as f32;
                    let mut slot = |joint: usize, back: Mat| {
                        out.slots.iter().position(|s| *s == (joint, back)).unwrap_or_else(|| {
                            out.slots.push((joint, back));
                            out.slots.len() - 1
                        }) as f32
                    };
                    let first = out.corners.len() as u32;
                    for (n, (at, facing)) in mesh.points.iter().zip(&mesh.normals).enumerate() {
                        let (joints, weights) = match mesh.pulls.get(n) {
                            None => ([slot(i, ONE); 4], [1.0, 0.0, 0.0, 0.0]),
                            Some((joints, weights)) => {
                                let one = |k: usize| if weights[k] > 0.0 { let (j, back) = node.skin[usize::from(joints[k])]; slot(j, back) } else { 0.0 };
                                (std::array::from_fn(one), if weights[0] >= 0.999 { [1.0, 0.0, 0.0, 0.0] } else { *weights })
                            }
                        };
                        out.corners.push(Corner { at: *at, facing: *facing, joints, weights, coat, line: node.line, border: if node.border { 1.0 } else { 0.0 }, own: mesh.own.get(n).copied().unwrap_or(drawn::PLAIN), sheet: mesh.sheet.get(n).copied().unwrap_or_default() });
                    }
                    out.faces.extend(mesh.faces.iter().flatten().map(|v| v + first));
                }
            }
            out
        })
    }

    /// The numbers a model's shape is drawn with, for `gpu.rs`: three rows for
    /// each of its slots, then `COAT` for each of its coats: `STEPS` colours (red,
    /// green, blue and from which light on; below 0, it is left out).
    fn numbers(&self, paint: &Paint, view: &Mat, places: &[Mat], stance: &Stance) -> Vec<[f32; 4]> {
        let baked = self.baked();
        let mut out = Vec::with_capacity(baked.slots.len() * 3 + baked.coats.len() * COAT);
        for (joint, back) in &baked.slots {
            let m = mul(view, &mul(&places[*joint], back));
            out.extend((0..3).map(|r| [m[0][r], m[1][r], m[2][r], m[3][r]]));
        }
        for coat in &baked.coats {
            if coat.base.as_deref().is_some_and(|b| stance.without.contains(&b)) || (stance.look.is_some() && coat.kind == look::Kind::Gone) {
                out.extend([[0.0, 0.0, 0.0, -1.0]; COAT]);
                continue;
            }
            let ramp = self.ramp(coat.material, coat.base.as_deref(), coat.trim, paint, stance);
            // More steps than it has: the last one again, never reached.
            out.extend((0..STEPS).map(|i| ramp.get(i).map_or([0.0, 0.0, 0.0, 9.0], |(from, c)| [f32::from(c[0]) / 255.0, f32::from(c[1]) / 255.0, f32::from(c[2]) / 255.0, from.max(0.0)])));
            let mut rows = match stance.look {
                Some(look) => look.rows(coat.kind),
                None => match &self.materials[coat.material].real {
                    Some(real) => real.rows(),
                    None => Drawn::rows(self.materials[coat.material].drawn.as_ref(), self.ink),
                },
            };
            rows[3][2] = shine(&self.materials[coat.material].name);
            out.extend(rows);
        }
        out
    }

    /// All of `render`'s picture for the graphics card: it and what it wears,
    /// each with its numbers, for `held` (from `hold`).
    pub(crate) fn layers(self: &Arc<Self>, paint: &Paint, stance: &Stance, held: &Held, worn: &[(Arc<Model>, Put)]) -> Vec<(Arc<Model>, Vec<[f32; 4]>)> {
        let (view, places) = (Self::view(stance.yaw, stance.lies), self.placed(held));
        let mut out = vec![(self.clone(), self.numbers(paint, &view, &places, stance))];
        for (thing, put) in worn {
            if let Some(m) = self.wearing(&places, *put) {
                let plain = Stance::default();
                out.push((thing.clone(), thing.numbers(paint, &mul(&view, &m), &thing.places(&plain), &plain)));
            }
        }
        out
    }

    /// Each point of a picture made of these `layers`: how far right of and up
    /// from its feet it is, in the model's units.
    pub(crate) fn each_point(layers: &[(Arc<Model>, Vec<[f32; 4]>)], mut each: impl FnMut([f32; 2])) {
        for (model, numbers) in layers {
            let baked = model.baked();
            let coats = &numbers[baked.slots.len() * 3..];
            for corner in &baked.corners {
                // Left out: a hat's place without the hat.
                if coats[corner.coat as usize * COAT][3] < 0.0 {
                    continue;
                }
                let mut at = [0.0f32; 2];
                for (joint, weight) in corner.joints.iter().zip(corner.weights).filter(|(_, w)| *w > 0.0) {
                    for (at, m) in at.iter_mut().zip(&numbers[*joint as usize * 3..]) {
                        *at += weight * (m[0] * corner.at[0] + m[1] * corner.at[1] + m[2] * corner.at[2] + m[3]);
                    }
                }
                each(at);
            }
        }
    }

    /// A material's colours, on a part worn at `base`.
    fn ramp(&self, material: usize, base: Option<&str>, trim: bool, paint: &Paint, stance: &Stance) -> Vec<(f32, Rgb)> {
        match stance.scarf {
            Some([wool, trims]) if base == Some("neck") => [0.0, 0.42, 0.78].into_iter().zip(if trim { trims } else { wool }).collect(),
            _ => self.colours(&self.materials[material], paint),
        }
    }

    /// Does part `i` hang on the head, by the joint that pulls most of it?
    fn on_head(&self, i: usize) -> bool {
        let node = &self.nodes[i];
        let mut pulls = vec![0.0; node.skin.len()];
        for (joints, weights) in node.meshes.iter().flat_map(|m| &m.pulls) {
            joints.iter().zip(weights).for_each(|(j, w)| if *w > 0.0 { pulls[usize::from(*j)] += w });
        }
        let most = (0..pulls.len()).max_by(|a, b| pulls[*a].total_cmp(&pulls[*b])).map_or(i, |j| node.skin[j].0);
        std::iter::successors(Some(most), |at| self.nodes[*at].parent).any(|at| self.nodes[at].name == "head")
    }

    fn draw(&self, canvas: &mut Canvas, paint: &Paint, to: &Screen, view: &Mat, places: &[Mat], stance: &Stance) {
        let (k, fine) = (to.k, canvas.fine as f32);
        let screen = |p: V3| [to.foot[0] + p[0] * k, to.foot[1] - p[1] * k, p[2] * k];
        let mut points: Vec<V3> = Vec::new();
        let mut facings: Vec<V3> = Vec::new();
        let mut shades: Vec<f32> = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            if node.base.as_deref().is_some_and(|b| stance.without.contains(&b)) || stance.head_only && !self.on_head(i) || stance.dry && (node.name.starts_with("water") || node.name.starts_with("ripple")) {
                continue;
            }
            let pulled = self.pulled(i, places, view);
            let neck = node.base.as_deref() == Some("neck");
            let facing = |m: &Mat, v: V3| {
                let n = normals(m);
                unit(std::array::from_fn(|r| n[0][r] * v[0] + n[1][r] * v[1] + n[2][r] * v[2]))
            };
            for mesh in &node.meshes {
                let kind = stance.look.map(|_| look::kind(&node.name, &self.materials[mesh.material].name, neck));
                if kind == Some(look::Kind::Gone) {
                    continue;
                }
                points.clear();
                facings.clear();
                for (n, (p, v)) in mesh.points.iter().zip(&mesh.normals).enumerate() {
                    let m = mesh.pull(n, &pulled);
                    points.push(screen(at(&m, *p)));
                    facings.push(facing(&m, *v));
                }
                shades.clear();
                shades.extend(facings.iter().map(|v| dot(*v, LIGHT) * 0.5 + 0.5));
                let trim = ["stripe", "fringe"].iter().any(|n| node.name.starts_with(n));
                let ramp = self.ramp(mesh.material, node.base.as_deref(), trim, paint, stance);
                let (drawn, sharp) = (self.materials[mesh.material].drawn.as_ref(), k / fine);
                // None stays on an eye.
                let wet = shine(&self.materials[mesh.material].name) > 0.0;
                if let (Some(real), Some(sheets), None, false) = (&self.materials[mesh.material].real, real::sheets(), stance.look, mesh.sheet.is_empty()) {
                    let snow = if wet { 0.0 } else { stance.snow };
                    let fat = if node.line < 0.0 { (THINNEST * 0.85 * fine + node.line * to.fat * k).max(0.0) } else { 0.0 };
                    for (p, [x, y, z]) in points.iter_mut().zip(&facings) {
                        *p = [p[0] + x * fat, p[1] - y * fat, p[2] + z * fat];
                    }
                    self.pictured(canvas, real, sheets, mesh, (&points, &facings), node.border, snow);
                    continue;
                }
                for &[a, b, c] in &mesh.faces {
                    let (a, b, c) = (a as usize, b as usize, c as usize);
                    canvas.fill([points[a], points[b], points[c]], true, node.border, |[u, v, w]| {
                        let light = shades[a] * u + shades[b] * v + shades[c] * w;
                        let between = |of: &[V3]| std::array::from_fn(|i| of[a][i] * u + of[b][i] * v + of[c][i] * w);
                        if stance.snow > 0.0 && !wet && snowy(between(&facings), between(&mesh.points), stance.snow) {
                            return snow_colour(light);
                        }
                        let own = |i: usize| mesh.own.get(i).copied().unwrap_or(drawn::PLAIN).map(|v| f32::from(v) / 255.0);
                        if let (Some(d), None) = (drawn, stance.look) {
                            let mix = |of: &[V3]| std::array::from_fn(|i| of[a][i] * u + of[b][i] * v + of[c][i] * w);
                            let (oa, ob, oc) = (own(a), own(b), own(c));
                            let own = std::array::from_fn(|i| oa[i] * u + ob[i] * v + oc[i] * w);
                            return d.fill(&ramp, &Spot { facing: mix(&facings), lit: light, at: mix(&mesh.points), own }, LIGHT, sharp);
                        }
                        let plain = ramp.iter().rev().find(|(from, _)| light >= *from).unwrap_or(&ramp[0]).1;
                        let Some((look, kind)) = stance.look.zip(kind) else {
                            if mesh.own.is_empty() {
                                return plain;
                            }
                            let (oa, ob, oc) = (own(a), own(b), own(c));
                            return std::array::from_fn(|i| (f32::from(plain[i]) * (oa[i] * u + ob[i] * v + oc[i] * w)).round() as u8);
                        };
                        look.fill(kind, plain, light, between(&facings), between(&mesh.points))
                    });
                }
                // The dark line: the far side of a slightly fatter copy.
                if node.line > 0.0 {
                    let fat = (node.line * to.fat * k).max(THINNEST * fine * (node.line / 0.25).min(1.0));
                    for (p, [x, y, z]) in points.iter_mut().zip(&facings) {
                        *p = [p[0] + x * fat, p[1] - y * fat, p[2] + z * fat];
                    }
                    for &[a, b, c] in &mesh.faces {
                        let [a, b, c] = [a as usize, b as usize, c as usize];
                        canvas.fill([points[a], points[b], points[c]], false, node.border, |[u, v, w]| match stance.look {
                            Some(look) => look.line(std::array::from_fn(|i| mesh.points[a][i] * u + mesh.points[b][i] * v + mesh.points[c][i] * w)),
                            None => self.ink,
                        });
                    }
                }
            }
        }
    }
}

impl Model {
    /// One part with pictures of its own (`real.rs`); `points` and `facings` as seen.
    #[allow(clippy::too_many_arguments)]
    fn pictured(&self, canvas: &mut Canvas, real: &Real, sheets: &real::Sheets, mesh: &Mesh, (points, facings): (&[V3], &[V3]), border: bool, snow: f32) {
        for &[a, b, c] in &mesh.faces {
            let [a, b, c] = [a as usize, b as usize, c as usize];
            let (pa, pb, pc) = (points[a], points[b], points[c]);
            let (ta, tb, tc) = (mesh.sheet[a], mesh.sheet[b], mesh.sheet[c]);
            // Two of its sides, on the picture with up being up, and on the sheet.
            let side = |to: V3| [to[0] - pa[0], pa[1] - to[1], to[2] - pa[2]];
            let sides = [side(pb), side(pc)];
            let on = [[tb[0] - ta[0], tb[1] - ta[1]], [tc[0] - ta[0], tc[1] - ta[1]]];
            let twice = |p: [f32; 2], q: [f32; 2]| (p[0] * q[1] - p[1] * q[0]).abs();
            let area = twice([sides[0][0], sides[0][1]], [sides[1][0], sides[1][1]]);
            let level = sheets.level((twice(on[0], on[1]) / area.max(1e-6)).sqrt());
            canvas.fill([pa, pb, pc], true, border, |[u, v, w]| {
                let shape = unit(std::array::from_fn(|i| facings[a][i] * u + facings[b][i] * v + facings[c][i] * w));
                let own = sheets.at(level, std::array::from_fn(|i| ta[i] * u + tb[i] * v + tc[i] * w));
                let facing = real::tilted(shape, sides, on, own.tilt);
                let at = std::array::from_fn(|i| mesh.points[a][i] * u + mesh.points[b][i] * v + mesh.points[c][i] * w);
                let snow = if snow > 0.0 { snow_on(shape, at, snow) } else { 0.0 };
                real.fill(&real::Spot { shape, facing, snow, own }, LIGHT)
            });
        }
    }
}

/// How much of the snow that settles lies here: `snowy`, with a soft edge.
fn snow_on(facing: V3, at: V3, amount: f32) -> f32 {
    let over = facing[1] + 0.09 * (at[0] * 2.3 + at[2]).sin() * (at[2] * 1.9 - at[1]).sin() - (1.0 - 0.45 * amount);
    eased(over / 0.06 + 0.5)
}

/// Where the model's units go in the fine picture.
struct Screen {
    k: f32,
    foot: [f32; 2],
    /// How much wider its dark line is.
    fat: f32,
}

struct Canvas {
    fine: usize,
    w: usize,
    h: usize,
    depth: Vec<f32>,
    colour: Vec<[u8; 4]>,
    /// Does what is here count for the border's shape?
    border: Vec<bool>,
}

impl Canvas {
    /// One triangle, `front`: only if it faces us, else only if it doesn't.
    fn fill(&mut self, [a, b, c]: [V3; 3], front: bool, border: bool, colour: impl Fn([f32; 3]) -> Rgb) {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        // The screen's y goes down, so what is modelled counter-clockwise comes out negative.
        if area.abs() < 1e-6 || (area < 0.0) != front {
            return;
        }
        let low = |i: usize| a[i].min(b[i]).min(c[i]).floor().max(0.0) as usize;
        let high = |i: usize, end: usize| (a[i].max(b[i]).max(c[i]).ceil().max(0.0) as usize).min(end);
        let (x0, x1, y0, y1) = (low(0), high(0, self.w), low(1), high(1, self.h));
        // All of it past an edge, as in a jump out of the picture.
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        // Each corner's share at a pixel is a flat slope: worked out once, then stepped along a row.
        let slope = |p: V3, q: V3| [-(q[1] - p[1]) / area, (q[0] - p[0]) / area];
        let share = |p: V3, [sx, sy]: [f32; 2], x: f32, y: f32| (y - p[1]) * sy + (x - p[0]) * sx;
        let (su, sv) = (slope(b, c), slope(c, a));
        let sw = [-su[0] - sv[0], -su[1] - sv[1]];
        for y in y0..y1 {
            let (px, py) = (x0 as f32 + 0.5, y as f32 + 0.5);
            let (u0, v0) = (share(b, su, px, py), share(c, sv, px, py));
            let w0 = 1.0 - u0 - v0;
            // Where on this row all three are positive.
            let (mut from, mut to) = (0.0f32, (x1 - x0) as f32);
            for (start, step) in [(u0, su[0]), (v0, sv[0]), (w0, sw[0])] {
                if step > 0.0 {
                    from = from.max((-start / step).ceil());
                } else if step < 0.0 {
                    to = to.min((start / -step).floor() + 1.0);
                } else if start < 0.0 {
                    to = 0.0;
                }
            }
            if from >= to {
                continue;
            }
            let row = y * self.w + x0;
            let (first, last) = (from as usize, (to as usize).min(x1 - x0));
            if border {
                self.border[row + first..row + last].fill(true);
            }
            for x in first..last {
                let (u, v) = (u0 + su[0] * x as f32, v0 + sv[0] * x as f32);
                let w = 1.0 - u - v;
                let z = a[2] * u + b[2] * v + c[2] * w;
                if z > self.depth[row + x] {
                    self.depth[row + x] = z;
                    let [r, g, b] = colour([u, v, w]);
                    self.colour[row + x] = [r, g, b, 255];
                }
            }
        }
    }

    /// A round-ended line over all that is there.
    fn stroke(&mut self, a: [f32; 2], b: [f32; 2], half: f32, [r, g, bl]: Rgb) {
        let x0 = (a[0].min(b[0]) - half).floor().max(0.0) as usize;
        let x1 = ((a[0].max(b[0]) + half).ceil().max(0.0) as usize).min(self.w);
        let y0 = (a[1].min(b[1]) - half).floor().max(0.0) as usize;
        let y1 = ((a[1].max(b[1]) + half).ceil().max(0.0) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                if from_line([x as f32 + 0.5, y as f32 + 0.5], a, b) <= half {
                    self.colour[y * self.w + x] = [r, g, bl, 255];
                }
            }
        }
    }

    /// Down to real pixels, with the border around it.
    fn finish(&self, wide: usize, high: usize, border: impl Fn(usize, usize) -> Rgb, strong: impl Fn(f32) -> f32) -> Vec<u8> {
        let mut out = vec![0u8; wide * high * 4];
        let mut shape = vec![0f32; wide * high];
        let fine = self.fine;
        let all = (fine * fine) as u32;
        for y in 0..high {
            for x in 0..wide {
                let (mut sum, mut count) = ([0u32; 4], 0u32);
                for fy in 0..fine {
                    let row = (y * fine + fy) * self.w + x * fine;
                    for i in row..row + fine {
                        for (s, c) in sum.iter_mut().zip(self.colour[i]) {
                            *s += u32::from(c);
                        }
                        count += u32::from(self.border[i]);
                    }
                }
                let o = y * wide + x;
                shape[o] = count as f32 / all as f32;
                for (to, s) in out[o * 4..o * 4 + 4].iter_mut().zip(sum) {
                    *to = ((s + all / 2) / all) as u8;
                }
            }
        }
        // How far each pixel is from the shape, a part-covered one being part of a pixel nearer.
        let far = distances(&shape, wide, high);
        for (i, (pixel, far)) in out.as_chunks_mut::<4>().0.iter_mut().zip(far).enumerate() {
            let border = border(i % wide, i / wide);
            let under = strong(far) * (1.0 - f32::from(pixel[3]) / 255.0);
            for (to, c) in pixel.iter_mut().zip([border[0], border[1], border[2], 255]) {
                *to = (f32::from(*to) + f32::from(c) * under).round().min(255.0) as u8;
            }
        }
        out
    }
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8)
}

/// How far `p` is from the line from `a` to `b`.
fn from_line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
    (ap[0] - ab[0] * t).hypot(ap[1] - ab[1] * t)
}

/// The distance from every pixel to the nearest covered one (Felzenszwalb's
/// two passes: down the columns, then along the rows).
fn distances(shape: &[f32], wide: usize, high: usize) -> Vec<f32> {
    const FAR: f32 = 1e9;
    let mut d: Vec<f32> = shape.iter().map(|&s| if s <= 0.0 { FAR } else { (1.0 - s) * (1.0 - s) }).collect();
    let n = wide.max(high);
    let (mut line, mut from, mut edge) = (vec![0f32; n], vec![0usize; n], vec![0f32; n + 1]);
    let mut pass = |d: &mut [f32], start: usize, step: usize, len: usize| {
        for (i, l) in line[..len].iter_mut().enumerate() {
            *l = d[start + i * step];
        }
        let (mut k, mut any) = (0, false);
        for q in 0..len {
            if line[q] >= FAR {
                continue;
            }
            if !any {
                (from[0], edge[0], edge[1], any) = (q, f32::MIN, f32::MAX, true);
                continue;
            }
            let meet = |p: usize| ((line[q] + (q * q) as f32) - (line[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
            while k > 0 && meet(from[k]) <= edge[k] {
                k -= 1;
            }
            let s = meet(from[k]);
            k += 1;
            (from[k], edge[k], edge[k + 1]) = (q, s, f32::MAX);
        }
        if !any {
            return;
        }
        let mut k = 0;
        for q in 0..len {
            while edge[k + 1] < q as f32 {
                k += 1;
            }
            let by = q as f32 - from[k] as f32;
            d[start + q * step] = by * by + line[from[k]];
        }
    };
    for x in 0..wide {
        pass(&mut d, x, wide, high);
    }
    for y in 0..high {
        pass(&mut d, y * wide, 1, wide);
    }
    d.iter().map(|v| v.sqrt()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::model_files::glb;

    fn bear() -> Model {
        Model::read(&glb("bear", 0).unwrap()).unwrap()
    }
    const PAINT: Paint = Paint { border: [0, 255, 255], glow: [1, 2, 3], accent: [250, 0, 0], accent_steps: [[9; 3]; 3] };

    fn draw(stance: &Stance, size: usize) -> Vec<u8> {
        bear().render(&PAINT, stance, [size, size], size as f32 / 26.0, [size as f32 / 2.0, size as f32 * 0.93])
    }

    #[test]
    fn every_model_has_what_the_app_moves_and_the_places_for_hats() {
        for (name, _) in crate::model_files::FILES {
            for age in 0..4 {
                let Some(file) = glb(name, age) else {
                    assert!(["walrus", "muskox", "lemming", "tern", "ellie", "hunter"].contains(name), "{name} {age}");
                    continue;
                };
                let (m, moves) = (Model::read(&file).unwrap(), Moves::read(&file).unwrap());
                for spot in ["root", "body", "head", "at_head", "at_eyes", "at_neck"] {
                    assert!(m.has(spot), "{name} {age} {spot}");
                }
                // Mr. Walrus is the best looking of all, and has the finest shape.
                assert!(m.triangles() <= if *name == "walrus" { 46_000 } else { 10_000 }, "{name} {age}");
                for clip in ["idle", "sleep", "wake", "walk", "wave", "happy", "shiver", "special"] {
                    assert!(moves.length(clip).is_some_and(|l| l > 0.2), "{name} {age} {clip}");
                }
                // Moves for now and then, where it has them (`living.rs`).
                for clip in moves.names().filter(|c| c.starts_with("idle_")) {
                    assert!(crate::living::PASTIMES.contains(&clip) && (1.5..10.0).contains(&moves.length(clip).unwrap()), "{name} {age} {clip}");
                }
            }
        }
    }

    #[test]
    fn a_friends_own_colours_are_in_the_picture() {
        let px = draw(&Stance::default(), 128);
        let px = px.as_chunks::<4>().0;
        for c in [PAINT.border, PAINT.glow] {
            assert!(px.contains(&[c[0], c[1], c[2], 255]), "{c:?}");
        }
        assert_eq!(px[0], [0; 4], "the corner is see-through");
        assert!(px.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
    }

    #[test]
    fn moving_a_joint_changes_only_what_hangs_on_it() {
        let up = Stance { moves: vec![("arm_l", Move { turn: [0.0, 0.0, 1.8], ..Move::default() })], ..Stance::default() };
        let (still, up) = (draw(&Stance::default(), 128), draw(&up, 128));
        let half = |px: &[u8], right: bool| px.chunks(4).enumerate().filter(|(i, _)| (i % 128 >= 64) == right).flat_map(|(_, p)| p.to_vec()).collect::<Vec<_>>();
        assert_eq!(half(&still, false), half(&up, false));
        assert_ne!(half(&still, true), half(&up, true));
    }

    fn play(model: &Model, moves: &Moves, clip: &str, t: f32) -> Vec<u8> {
        let stance = Stance { clip: Some((moves, clip, t)), ..Stance::default() };
        model.render(&PAINT, &stance, [96, 96], 3.2, [48.0, 88.0])
    }

    #[test]
    fn every_move_moves_and_ends_where_it_began() {
        for (name, age) in [("otter", 0), ("crab", 0), ("reindeer", 2), ("kraken", 3)] {
            let file = glb(name, age).unwrap();
            let (model, moves) = (Model::read(&file).unwrap(), Moves::read(&file).unwrap());
            for clip in ["idle", "wave", "happy", "walk", "special"] {
                let length = moves.length(clip).expect(clip);
                let start = play(&model, &moves, clip, 0.0);
                assert_ne!(start, play(&model, &moves, clip, length * 0.3), "{clip}");
                let end = play(&model, &moves, clip, length * 0.9999);
                let off = start.iter().zip(&end).filter(|(a, b)| a.abs_diff(**b) > 40).count();
                assert!(off < start.len() / 50, "{clip}: {off}");
            }
        }
    }

    #[test]
    fn a_move_made_for_one_works_on_another_and_an_unknown_one_does_nothing() {
        let moves = Moves::read(&glb("otter", 0).unwrap()).unwrap();
        let still = draw(&Stance::default(), 96);
        let mid = moves.length("wave").unwrap() / 2.0;
        let on_bear = |clip| draw(&Stance { clip: Some((&moves, clip, mid)), ..Stance::default() }, 96);
        assert_ne!(on_bear("wave"), still);
        assert_eq!(on_bear("no such move"), still);
    }

    #[test]
    fn its_own_accessory_makes_room_for_a_worn_one() {
        let m = Model::read(&glb("otter", 0).unwrap()).unwrap();
        let with = |without| m.render(&PAINT, &Stance { without, ..Stance::default() }, [96, 96], 3.2, [48.0, 88.0]);
        assert_ne!(with(&[]), with(&["hand"]));
        assert_ne!(with(&["hand"]), with(&["hand", "neck"]));
        assert_eq!(with(&[]), with(&["eyes"]));
    }

    #[test]
    fn a_bigger_one_seen_from_further_away_has_the_same_border() {
        let mut m = bear();
        let wide = |m: &Model| m.render(&PAINT, &Stance::default(), [96, 96], 3.2, [48.0, 88.0]).as_chunks::<4>().0.iter().filter(|p| p[..3] == PAINT.border).count();
        let young = wide(&m);
        m.size = 2.0;
        assert!(wide(&m) > young * 3 / 2);
    }

    #[test]
    fn a_jump_past_the_edge_of_the_picture_is_just_cut_off() {
        let m = bear();
        for foot in [[-400.0, 88.0], [400.0, 88.0], [48.0, -400.0], [48.0, 900.0], [0.0, 0.0]] {
            assert_eq!(m.render(&PAINT, &Stance::default(), [96, 96], 3.2, foot).len(), 96 * 96 * 4);
        }
    }

    #[test]
    fn what_is_no_model_is_refused() {
        assert!(Model::read(b"").is_none());
        assert!(Model::read(b"glTF not really").is_none());
        let bear = glb("bear", 0).unwrap();
        for cut in [20, 1000, bear.len() / 2, bear.len() - 4] {
            assert!(Model::read(&bear[..cut]).is_none(), "{cut}");
        }
    }

    #[test]
    fn distances_are_true() {
        let mut shape = vec![0.0; 7 * 5];
        shape[2 * 7 + 3] = 1.0;
        let d = distances(&shape, 7, 5);
        for y in 0..5i32 {
            for x in 0..7i32 {
                let want = (((x - 3).pow(2) + (y - 2).pow(2)) as f32).sqrt();
                assert!((d[(y * 7 + x) as usize] - want).abs() < 1e-3);
            }
        }
    }
}

#[cfg(test)]
mod landing_tests {
    use banada_core::buddy::{Species, Stage};

    /// Thomas's: they squash when they jump and land, and only then.
    #[test]
    fn a_jump_ends_in_a_squash_and_standing_does_not() {
        let f = crate::model_files::of(Species::ALL[0], false, Stage::Grown).unwrap();
        let most = |clip: &str| (0..300).map(|i| f.moves.landing(clip, i as f32 / 100.0)).fold(0.0, f32::max);
        for species in Species::ALL {
            let f = crate::model_files::of(*species, false, Stage::Grown).unwrap();
            let jumps = f.moves.names().filter(|clip| (0..300).any(|i| f.moves.landing(clip, i as f32 / 100.0) > 0.5)).collect::<Vec<_>>();
            eprintln!("JUMPS {species:?} {jumps:?}");
        }
        assert!(most("happy") > 0.9, "{}", most("happy"));
        assert!(most("idle") == 0.0 && most("walk") == 0.0);
    }
}

#[cfg(test)]
mod firm_tests {
    use banada_core::buddy::{Species, Stage};

    /// No buddy's body goes up and down like an accordion in any move of it.
    #[test]
    fn no_buddy_squashes_or_stretches_much() {
        for &species in Species::ALL {
            for stage in Stage::ALL {
                let Some(f) = crate::model_files::of(species, false, stage) else { continue };
                for (clip, joints) in f.moves.0.iter().map(|(name, c)| (name.as_str(), &c.joints)).filter(|(name, _)| !matches!(*name, "sleep" | "wake")) {
                    for joint in ["root", "body", "head"] {
                        for [x, y, z] in joints.get(joint).and_then(|c| c.stretch.as_ref()).iter().flat_map(|t| &t.values) {
                            let longer = y / (x * z).sqrt();
                            assert!((0.93..1.07).contains(&longer), "{species:?} {stage:?} {clip} {joint}: {longer}");
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod worn_tests {
    use super::*;
    use crate::model_files::{glb, thing, FILES};

    /// Every point of a model standing still, its own things of `without` left out, and its eyes too.
    fn points(m: &Model, by: &Mat, without: &str, eyes: bool) -> Vec<V3> {
        let places = m.places(&Stance::default());
        let mut out = Vec::new();
        for (i, node) in m.nodes.iter().enumerate() {
            let eye = ["eye", "red eye", "lid", "shut", "glint"].iter().any(|w| node.name.starts_with(w));
            if node.base.as_deref() == Some(without) || (eyes && eye) {
                continue;
            }
            let pulled = m.pulled(i, &places, by);
            out.extend(node.meshes.iter().flat_map(|mesh| (0..mesh.points.len()).map(|n| at(&mesh.pull(n, &pulled), mesh.points[n])).collect::<Vec<_>>()));
        }
        out
    }

    /// How near a worn thing comes to the body, and how wide it is beside it, both as a share of the buddy's own size.
    fn sits(m: &Model, body: &[V3], worn: &[V3]) -> [f32; 2] {
        let far = |w: &V3| body.iter().map(|b| (0..3).map(|i| (w[i] - b[i]) * (w[i] - b[i])).sum::<f32>()).fold(f32::MAX, f32::min);
        let wide = |p: &[V3]| p.iter().fold(0.0f32, |w, p| w.max(p[0].abs()));
        [worn.iter().map(far).fold(f32::MAX, f32::min).sqrt() / m.size, wide(worn) / wide(body)]
    }

    /// Thomas's rule: hats and glasses fit every buddy at every age. A hat touches the buddy itself (a crab's eyes on their stalks don't count:
    /// a hat on those hangs in the air over the crab), and nothing on a megalodon is as wide as a hoop round its head or so narrow that it is inside
    /// it. A narwhal's horn goes through its hats. `scripts/refit.py` fits them again.
    #[test]
    fn worn_things_sit_on_every_buddy_at_every_age() {
        let mut wrong = Vec::new();
        for (name, _) in FILES {
            if ["walrus", "muskox", "lemming", "tern", "ellie", "hunter"].contains(name) {
                continue;
            }
            for age in 0..4 {
                let m = Model::read(&glb(name, age).unwrap()).unwrap();
                let places = m.places(&Stance::default());
                let on = |t: &'static str, place: &'static str| m.wearing(&places, Put { place, like: t, higher: 0.0 }).map(|to| points(&thing(t).unwrap(), &to, "", false));
                for t in ["toque", "chef_hat", "explorer_cap", "visor", "crown"] {
                    let worn = on(t, "at_head").unwrap();
                    let [near, _] = sits(&m, &points(&m, &ONE, "head", true), &worn);
                    if near > 0.15 {
                        wrong.push(format!("{name} {age}: {t} floats {near:.2} off"));
                    }
                }
                if *name == "megalodon" {
                    for (t, place) in [("goggles", "at_eyes"), ("shades", "at_eyes"), ("scarf", "at_neck"), ("aurora_scarf", "at_neck")] {
                        let [_, wide] = sits(&m, &points(&m, &ONE, "", false), &on(t, place).unwrap());
                        if wide > if place == "at_eyes" { 0.95 } else { 0.72 } {
                            wrong.push(format!("{name} {age}: {t} is a hoop, {wide:.2} of its width"));
                        }
                        // Its eyes are on the sides of a long head: lenses narrower than this are inside it.
                        if place == "at_eyes" && wide < 0.62 {
                            wrong.push(format!("{name} {age}: {t} is inside its head, {wide:.2} of its width"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// A scarf's hanging end stays above the ground it stands on, at every age.
    #[test]
    fn scarf_ends_stay_above_the_ground() {
        let mut under = Vec::new();
        for (name, _) in FILES {
            if ["walrus", "muskox", "lemming", "tern", "ellie", "hunter"].contains(name) {
                continue;
            }
            for age in 0..4 {
                let m = Model::read(&glb(name, age).unwrap()).unwrap();
                if m.wears("neck") {
                    continue;
                }
                let places = m.places(&Stance::default());
                let low = |p: &[V3]| p.iter().fold(f32::MAX, |w, p| w.min(p[1]));
                let ground = low(&points(&m, &ONE, "", false));
                for t in ["scarf", "aurora_scarf"] {
                    let to = m.wearing(&places, Put { place: "at_neck", like: t, higher: 0.0 }).unwrap();
                    let short = *name == "megalodon" && age == 0;
                    let file = match (short, t) {
                        (true, "scarf") => "scarf_short",
                        (true, _) => "aurora_scarf_short",
                        _ => t,
                    };
                    let end = low(&points(&thing(file).unwrap(), &to, "", false));
                    if end < ground {
                        under.push(format!("{name} {age}: {t} ends {:.2} under the ground", ground - end));
                    }
                }
            }
        }
        assert!(under.is_empty(), "{}", under.join("\n"));
    }
}

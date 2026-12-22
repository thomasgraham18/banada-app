//! The 3D buddies: GLB files from Blender, turned into pixels on the
//! processor, never the graphics card. So a buddy looks the same on every PC,
//! and the same code makes the picture for the app, the desktop buddy, the
//! tray and Discord.
//!
//! A model is parts hung on named joints (`body`, `head`, `arm_l`...); the
//! parts that bend (arms, tails) follow several joints at once. `Moves` are
//! the clips made in Blender (`wave`, `walk`...), kept by joint name as
//! changes from how the joint rests, so one species' clips do for all its
//! ages, and for another species that has none of its own yet.
//! The model's file says which parts get a dark line and count for the coloured
//! border (`line`, `border` on the part), and each material's flat colour
//! steps (`ramp`) and job (`slot`). The buddy's own two colours are put in
//! here, so one file does for every friend.

use std::collections::HashMap;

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

/// How it stands: which way it faces and what its joints do.
#[derive(Clone, Default)]
pub struct Stance<'a> {
    /// Turned to its left (radians); 0 looks straight at you.
    pub yaw: f32,
    /// A clip and how many seconds into it. One the moves don't have is left out.
    pub clip: Option<(&'a Moves, &'a str, f32)>,
    /// On top of the clip.
    pub moves: Vec<(&'static str, Move)>,
    /// The model's own accessories left out, by where they sit ("neck",
    /// "hand", "head", "eyes"): something else is worn there.
    pub without: &'a [&'a str],
    /// Put on it: a model of its own and the place it goes ("at_head",
    /// "at_eyes", "at_neck", "at_hand_r"), growing with the head; and how much
    /// higher, on top of another thing.
    pub worn: Vec<(&'a Model, &'a str, f32)>,
    /// Its own scarf in other colours, each in shade, plain and in light: the
    /// wool, then the stripes and the fringe.
    pub scarf: Option<[[Rgb; 3]; 2]>,
}

/// Columns, as in glTF.
type Mat = [[f32; 4]; 4];
type V3 = [f32; 3];

const ONE: Mat = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
/// Where the drawn light comes from. It stays put when a buddy turns.
const LIGHT: V3 = [-0.451, 0.661, 0.601];
/// Seen from a little above.
const TILT: f32 = 0.13;
const INK: Rgb = [0x1d, 0x2c, 0x66];
/// The border's width in the model's units (a buddy is about 20 tall).
const BORDER: f32 = 0.8;
/// The dark line never gets thinner than this many pixels, nor the border
/// than twice that, so a small one still reads.
const THINNEST: f32 = 0.7;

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
struct Track<T> {
    times: Vec<f32>,
    values: Vec<T>,
}

impl<T: Copy> Track<T> {
    fn at(&self, t: f32, mix: impl Fn(T, T, f32) -> T) -> T {
        let next = self.times.partition_point(|at| *at <= t);
        if next == 0 {
            return self.values[0];
        }
        if next == self.times.len() {
            return self.values[next - 1];
        }
        let (a, b) = (self.times[next - 1], self.times[next]);
        mix(self.values[next - 1], self.values[next], (t - a) / (b - a).max(1e-6))
    }
}

#[derive(Default)]
struct Change {
    at: Option<Track<V3>>,
    turn: Option<Track<Quat>>,
    stretch: Option<Track<V3>>,
}

struct Clip {
    length: f32,
    joints: HashMap<String, Change>,
}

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
                        change.at = Some(Track { times, values });
                    }
                    ReadOutputs::Rotations(v) => {
                        let values: Vec<Quat> = v.into_f32().map(|q| turn_by(back(rest.turn), q)).collect();
                        sound(values.len())?;
                        change.turn = Some(Track { times, values });
                    }
                    ReadOutputs::Scales(v) => {
                        let values: Vec<V3> = v.map(|v| std::array::from_fn(|i| v[i] / rest.stretch[i].max(1e-6))).collect();
                        sound(values.len())?;
                        change.stretch = Some(Track { times, values });
                    }
                    ReadOutputs::MorphTargetWeights(_) => {}
                }
            }
            clips.insert(a.name()?.to_owned(), clip);
        }
        Some(Moves(clips))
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
    slot: Slot,
    /// From where on the light scale (0 dark, 1 light) each colour counts.
    ramp: Vec<(f32, Rgb)>,
}

struct Mesh {
    material: usize,
    points: Vec<V3>,
    normals: Vec<V3>,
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
    /// Its dark line's width; 0 for none.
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
}

fn colour(word: &str) -> Option<Rgb> {
    let n = u32::from_str_radix(word.strip_prefix('#')?, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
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
                Material { slot, ramp }
            })
            .collect();
        let mut turn = -0.2;
        let (mut size, mut hat) = (1.0, 1.0);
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
                meshes.push(Mesh { pulls, material: p.material().index()?, points, normals, faces: faces.as_chunks::<3>().0.to_vec() });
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
        let mut model = Model { materials, nodes, bounds: [0.0; 4], turn, size, hat };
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

    /// Has it an accessory of its own there ("neck", "hand")?
    pub fn wears(&self, base: &str) -> bool {
        self.nodes.iter().any(|n| n.base.as_deref() == Some(base))
    }

    pub fn triangles(&self) -> usize {
        self.nodes.iter().flat_map(|n| &n.meshes).map(|m| m.faces.len()).sum()
    }

    /// Where every part is, for a stance.
    fn places(&self, stance: &Stance) -> Vec<Mat> {
        let clip = stance.clip.and_then(|(moves, name, t)| Some((moves.0.get(name)?, t)));
        let mut out: Vec<Mat> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let mut place = node.rest;
            if let Some((change, t)) = clip.and_then(|(c, t)| Some((c.joints.get(&node.name)?, t))) {
                let mix = |a: V3, b: V3, t: f32| std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t);
                if let Some(by) = change.at.as_ref().map(|c| c.at(t, mix)) {
                    place.at = std::array::from_fn(|i| place.at[i] + by[i]);
                }
                if let Some(by) = change.turn.as_ref().map(|c| c.at(t, between)) {
                    place.turn = turn_by(place.turn, by);
                }
                if let Some(by) = change.stretch.as_ref().map(|c| c.at(t, mix)) {
                    place.stretch = std::array::from_fn(|i| place.stretch[i] * by[i]);
                }
            }
            let mut own = place.matrix();
            if let Some((_, m)) = stance.moves.iter().find(|(name, _)| *name == node.name) {
                // Turned around the joint in its parent's directions, on top of how it rests.
                let (at, [sx, sy, sz]) = (own[3], m.stretch);
                own[3] = ONE[3];
                own = mul(&turned(m.turn), &own);
                own = mul(&own, &[[sx, 0.0, 0.0, 0.0], [0.0, sy, 0.0, 0.0], [0.0, 0.0, sz, 0.0], ONE[3]]);
                own[3] = [at[0], at[1] + m.lift, at[2], 1.0];
            }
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

    fn view(yaw: f32) -> Mat {
        mul(&turned([TILT, 0.0, 0.0]), &turned([0.0, yaw, 0.0]))
    }

    /// Where a joint or place of this name is, in the model's units from its
    /// feet: right and up, as seen.
    pub fn spot(&self, name: &str, stance: &Stance) -> Option<[f32; 2]> {
        let i = self.nodes.iter().position(|n| n.name == name)?;
        let [x, y, _] = at(&Self::view(stance.yaw), {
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
        let (view, places) = (Self::view(stance.yaw), self.places(stance));
        let screen = Screen { k: scale * fine as f32, foot: foot.map(|v| v * fine as f32), fat: self.size };
        self.draw(&mut canvas, paint, &screen, &view, &places, stance);
        for (thing, spot, higher) in &stance.worn {
            let Some(i) = self.nodes.iter().position(|n| n.name == *spot) else { continue };
            // Upright as its head is, however the joint itself is stretched.
            let mut m = places[i];
            for c in &mut m[..3] {
                let to = unit([c[0], c[1], c[2]]);
                *c = [to[0] * self.hat, to[1] * self.hat, to[2] * self.hat, 0.0];
            }
            let up = m[1];
            for (to, up) in m[3].iter_mut().zip(up) {
                *to += up * higher;
            }
            thing.draw(&mut canvas, paint, &screen, &mul(&view, &m), &thing.places(&Stance::default()), &Stance::default());
        }
        canvas.finish(wide, high, paint.border, (BORDER * self.size * scale).max(2.0 * THINNEST))
    }

    fn draw(&self, canvas: &mut Canvas, paint: &Paint, to: &Screen, view: &Mat, places: &[Mat], stance: &Stance) {
        let (k, fine) = (to.k, canvas.fine as f32);
        let screen = |p: V3| [to.foot[0] + p[0] * k, to.foot[1] - p[1] * k, p[2] * k];
        let mut points: Vec<V3> = Vec::new();
        let mut facings: Vec<V3> = Vec::new();
        let mut shades: Vec<f32> = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            if node.base.as_deref().is_some_and(|b| stance.without.contains(&b)) {
                continue;
            }
            let pulled = self.pulled(i, places, view);
            let facing = |m: &Mat, v: V3| {
                let n = normals(m);
                unit(std::array::from_fn(|r| n[0][r] * v[0] + n[1][r] * v[1] + n[2][r] * v[2]))
            };
            for mesh in &node.meshes {
                points.clear();
                facings.clear();
                for (n, (p, v)) in mesh.points.iter().zip(&mesh.normals).enumerate() {
                    let m = mesh.pull(n, &pulled);
                    points.push(screen(at(&m, *p)));
                    facings.push(facing(&m, *v));
                }
                shades.clear();
                shades.extend(facings.iter().map(|v| dot(*v, LIGHT) * 0.5 + 0.5));
                let ramp = match stance.scarf {
                    Some([wool, trim]) if node.base.as_deref() == Some("neck") => {
                        let trims = ["stripe", "fringe"].iter().any(|n| node.name.starts_with(n));
                        [0.0, 0.42, 0.78].into_iter().zip(if trims { trim } else { wool }).collect()
                    }
                    _ => self.colours(&self.materials[mesh.material], paint),
                };
                for &[a, b, c] in &mesh.faces {
                    let (a, b, c) = (a as usize, b as usize, c as usize);
                    canvas.fill([points[a], points[b], points[c]], true, node.border, |[u, v, w]| {
                        let light = shades[a] * u + shades[b] * v + shades[c] * w;
                        ramp.iter().rev().find(|(from, _)| light >= *from).unwrap_or(&ramp[0]).1
                    });
                }
                // The dark line: the far side of a slightly fatter copy.
                if node.line > 0.0 {
                    let fat = (node.line * to.fat * k).max(THINNEST * fine * (node.line / 0.25).min(1.0));
                    for (p, [x, y, z]) in points.iter_mut().zip(&facings) {
                        *p = [p[0] + x * fat, p[1] - y * fat, p[2] + z * fat];
                    }
                    for &[a, b, c] in &mesh.faces {
                        canvas.fill([points[a as usize], points[b as usize], points[c as usize]], false, node.border, |_| INK);
                    }
                }
            }
        }
    }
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

    /// Down to real pixels, with the border around it.
    fn finish(&self, wide: usize, high: usize, border: Rgb, reach: f32) -> Vec<u8> {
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
        for (pixel, far) in out.as_chunks_mut::<4>().0.iter_mut().zip(far) {
            let under = (reach + 0.5 - far).clamp(0.0, 1.0) * (1.0 - f32::from(pixel[3]) / 255.0);
            for (to, c) in pixel.iter_mut().zip([border[0], border[1], border[2], 255]) {
                *to = (f32::from(*to) + f32::from(c) * under).round().min(255.0) as u8;
            }
        }
        out
    }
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
                assert!(m.triangles() <= 10_000);
                for clip in ["idle", "sleep", "wake", "walk", "wave", "happy", "shiver", "special"] {
                    assert!(moves.length(clip).is_some_and(|l| l > 0.2), "{name} {age} {clip}");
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

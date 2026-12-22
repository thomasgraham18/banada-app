//! The auras as solid things around a 3D buddy: flames, waves over the ground,
//! lightning, a snow storm, each with three small charms going round. They are
//! a model of their own (`model.rs`) in the buddy's scene, so parts pass
//! behind it and in front of it, in the same flat colour steps and dark line.
//! Built once for each aura and buddy; from then on only its joints move.
//!
//! Lengths are in the units of a young buddy (about 17 high), its feet at 0,
//! +z towards us. Angles go round from the front (0) over its left.

use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    sync::{Arc, LazyLock, Mutex},
};

use banada_core::aura::{Aura, Charm, Colours, Motion, Shape};

use eframe::egui::{epaint::Vertex, pos2, vec2, Color32, Mesh, Painter, Pos2, Shape as Drawing};

use crate::model::{Held, Model, Part, Rgb, Solid};

type V3 = [f32; 3];

/// The four coats: the first colour and the second, each plain and as the hot
/// inside of something.
const FIRST: usize = 0;
const SECOND: usize = 1;
const HOT: usize = 2;

/// The dark line around its parts, as thick as a buddy's.
const LINE: f32 = 0.2;

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn add(a: V3, b: V3, by: f32) -> V3 {
    std::array::from_fn(|i| a[i] + b[i] * by)
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: V3) -> V3 {
    let l = a.iter().map(|v| v * v).sum::<f32>().sqrt();
    if l < 1e-9 { [0.0, 1.0, 0.0] } else { a.map(|v| v / l) }
}

/// Soft from 0 to 1.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 to 1 that belongs to `n`, always the same.
fn chance(aura: &Aura, n: usize) -> f32 {
    ((f32::from(aura.phase) * 0.731 + n as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0)
}

// ---- Shapes ----

impl Solid {
    fn coat(mut self, coat: usize) -> Solid {
        self.coat = coat;
        self
    }

    /// As in a mirror.
    fn mirrored(mut self) -> Solid {
        self.points.iter_mut().chain(&mut self.normals).for_each(|p| p[0] = -p[0]);
        self.faces.iter_mut().for_each(|f| f.swap(1, 2));
        self
    }

    fn moved(mut self, by: V3) -> Solid {
        self.points.iter_mut().for_each(|p| *p = add(*p, by, 1.0));
        self
    }

    /// Round all over: corners in one place face the same way.
    fn smooth(mut self) -> Solid {
        let key = |p: V3| p.map(|v| (v * 500.0).round() as i32);
        let mut sums: HashMap<[i32; 3], V3> = HashMap::new();
        for &[a, b, c] in &self.faces {
            let [a, b, c] = [a, b, c].map(|i| self.points[i as usize]);
            let n = cross(sub(b, a), sub(c, a));
            for p in [a, b, c] {
                let sum = sums.entry(key(p)).or_default();
                *sum = add(*sum, n, 1.0);
            }
        }
        self.normals = self.points.iter().map(|p| unit(sums.get(&key(*p)).copied().unwrap_or_default())).collect();
        self
    }
}

/// A tube along `path`: each place with how thick it is to the side and to
/// the front. Ends close to a point.
fn tube(path: &[(V3, f32, f32)], sides: usize) -> Solid {
    rings(path, sides, false)
}

/// The same; `level`: its rings lie flat, whichever way it bends.
fn rings(path: &[(V3, f32, f32)], sides: usize, level: bool) -> Solid {
    let mut s = Solid::default();
    let last = path.len() - 1;
    for (i, (at, wide, deep)) in path.iter().enumerate() {
        let along = if level { [0.0, 1.0, 0.0] } else { unit(sub(path[(i + 1).min(last)].0, path[i.saturating_sub(1)].0)) };
        // To the side as seen from the front, unless it runs towards us.
        let front = if along[2].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let side = unit(cross(along, front));
        let front = cross(side, along);
        for k in 0..sides {
            let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
            s.points.push(add(add(*at, side, cos * wide), front, sin * deep));
        }
    }
    let n = sides as u32;
    for i in 0..last as u32 {
        for k in 0..n {
            let (a, b, c, d) = (i * n + k, i * n + (k + 1) % n, (i + 1) * n + k, (i + 1) * n + (k + 1) % n);
            s.faces.extend([[a, c, b], [b, c, d]]);
        }
    }
    for (row, end) in [(0, true), (last as u32, false)] {
        for k in 1..n - 1 {
            let (a, b, c) = (row * n, row * n + k, row * n + k + 1);
            s.faces.push(if end { [a, b, c] } else { [a, c, b] });
        }
    }
    s.smooth()
}

/// Three corners of a flat outline that make a part of its inside, all over.
fn cut(outline: &[[f32; 2]]) -> Vec<[u32; 3]> {
    let side = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut out = Vec::new();
    while left.len() > 2 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let [pa, pb, pc] = [a, b, c].map(|i| outline[i]);
            side(pa, pb, pc) > 0.0 && left.iter().filter(|j| ![a, b, c].contains(j)).all(|&j| {
                let p = outline[j];
                side(pa, pb, p) < 0.0 || side(pb, pc, p) < 0.0 || side(pc, pa, p) < 0.0
            })
        });
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n] as u32, left[i] as u32, left[(i + 1) % n] as u32]);
        left.remove(i);
    }
    out
}

/// A flat outline (counter-clockwise) made solid, `deep` to the front and the
/// back, its edges cut off by `edge`.
fn slab(outline: &[[f32; 2]], deep: f32, edge: f32) -> Solid {
    let n = outline.len();
    let inner = (0..n).map(|i| {
        let [a, b, c] = [(i + n - 1) % n, i, (i + 1) % n].map(|i| outline[i]);
        let out = |a: [f32; 2], b: [f32; 2]| {
            let (x, y) = (b[1] - a[1], a[0] - b[0]);
            let l = x.hypot(y).max(1e-6);
            [x / l, y / l]
        };
        let (u, v) = (out(a, b), out(b, c));
        let by = edge / (1.0 + u[0] * v[0] + u[1] * v[1]).max(0.35);
        [b[0] - (u[0] + v[0]) * by, b[1] - (u[1] + v[1]) * by]
    });
    let inner: Vec<[f32; 2]> = inner.collect();
    let mut s = Solid::default();
    s.points.extend(outline.iter().map(|p| [p[0], p[1], 0.0]));
    s.points.extend(inner.iter().map(|p| [p[0], p[1], deep]));
    s.points.extend(inner.iter().map(|p| [p[0], p[1], -deep]));
    let n = n as u32;
    for [a, b, c] in cut(&inner) {
        s.faces.extend([[n + a, n + b, n + c], [2 * n + a, 2 * n + c, 2 * n + b]]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        s.faces.extend([[i, j, n + j], [i, n + j, n + i], [j, i, 2 * n + i], [j, 2 * n + i, 2 * n + j]]);
    }
    s.smooth()
}

/// Without a joint to bend it.
fn still(mut s: Solid) -> Solid {
    s.pulls.clear();
    s
}

fn ball(r: f32) -> Solid {
    let path = (0..=4).map(|i| {
        let (sin, cos) = (i as f32 / 4.0 * PI).sin_cos();
        ([0.0, -r * cos, 0.0], r * sin, r * sin)
    });
    tube(&path.collect::<Vec<_>>(), 7)
}

/// A flame `high` tall, `wide` from its middle at the belly and `deep` to the
/// front, its tip curling to the side by `curl`.
fn tongue(high: f32, wide: f32, deep: f32, curl: f32) -> Solid {
    let many = if wide > 2.0 { 10 } else { 7 };
    let path: Vec<_> = (0..=many)
        .map(|i| {
            let t = i as f32 / many as f32;
            // Round below, hollow towards the tip.
            let w = (PI * t.powf(0.52)).sin().max(0.0) * (1.0 - 0.38 * t);
            // One soft S, its tip pointing up again.
            ([curl * (0.9 * t * t - 0.42 * (t * TAU * 0.95).sin()), high * t, 0.0], wide * w, deep * w)
        })
        .collect();
    let mut s = rings(&path, if wide > 2.0 { 10 } else { 7 }, true);
    s.pulls = s.points.iter().map(|p| (1, ease(p[1] / high))).collect();
    s
}

/// A crystal, both ends sharp.
fn shard(high: f32, wide: f32) -> Solid {
    tube(&[([0.0, -high, 0.0], 0.0, 0.0), ([0.0, -high * 0.35, 0.0], wide, wide), ([0.0, high * 0.25, 0.0], wide * 0.9, wide * 0.9), ([0.0, high, 0.0], 0.0, 0.0)], 5)
}

/// A wave going out over the ground: a circle of radius 1 whose inner and
/// outer foot follow a joint each, so it can grow and thin out.
fn wave(crests: f32, phase: f32, thick: f32) -> Solid {
    const ROUND: u32 = 72;
    // Which joint, and how high: inner foot, the crest leaning out, outer foot, underneath.
    let mut s = Solid::default();
    for i in 0..ROUND {
        let a = i as f32 / ROUND as f32 * TAU;
        let (sin, cos) = a.sin_cos();
        let up = 1.0 + 0.3 * (crests * a + phase).sin();
        for (w, y) in [(0.0, 0.0), (0.45, thick * 0.8 * up), (0.75, thick * up), (1.0, thick * 0.2), (0.5, -thick * 0.25)] {
            s.points.push([sin, y, cos]);
            s.pulls.push((1, w));
        }
    }
    for i in 0..ROUND {
        let j = (i + 1) % ROUND;
        for k in 0..5 {
            let l = (k + 1) % 5;
            let (a, b, c, d) = (i * 5 + k, i * 5 + l, j * 5 + k, j * 5 + l);
            s.faces.extend([[a, b, c], [b, d, c]]);
        }
    }
    // Which way it faces, as it looks about half way out.
    let flat = s.points.clone();
    for (p, (_, w)) in s.points.iter_mut().zip(&s.pulls) {
        *p = [p[0] * (0.82 + 0.18 * w), p[1], p[2] * (0.82 + 0.18 * w)];
    }
    let mut s = s.smooth();
    s.points = flat;
    s
}

/// A streak of wind: part of a circle of radius `r`, thin at both ends.
fn streak(r: f32, long: f32, thick: f32, rise: f32) -> Solid {
    let path: Vec<_> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            let a = (t - 0.5) * long;
            let w = (t * PI).sin().max(0.0).powf(0.7) * (0.55 + 0.45 * t);
            ([r * a.sin(), rise * (t - 0.5), r * a.cos()], w * thick, w * thick)
        })
        .collect();
    tube(&path, 6)
}

/// Lightning from the ground up to `high`, in knees, sharp at both ends.
fn bolt(high: f32, wide: f32, way: f32, knees: [f32; 2]) -> Solid {
    let [a, b] = knees;
    let path = [(0.0, 0.0, 0.0), (1.5, 0.30 + a, 0.62), (-0.15, 0.37 + a, 0.8), (1.75, 0.63 + b, 0.85), (0.2, 0.70 + b, 0.7), (2.3, 1.0, 0.0)];
    tube(&path.map(|(x, y, w)| ([x * wide * way, y * high, 0.0], w * wide, w * wide * 0.7)), 6)
}

/// Lightning around the buddy: a jagged part of a circle.
fn arc(r: f32, long: f32, thick: f32, seed: impl Fn(usize) -> f32) -> Solid {
    const KNEES: usize = 11;
    let path: Vec<_> = (0..=KNEES)
        .map(|i| {
            let t = i as f32 / KNEES as f32;
            let a = (t - 0.5) * long;
            let zig = if i % 2 == 0 { 1.0 } else { -1.0 } * (0.75 + 0.6 * seed(i));
            let r = r + 0.5 * zig;
            let w = if i == 0 || i == KNEES { 0.0 } else { thick * (0.6 + 0.5 * (t * PI).sin()) };
            ([r * a.sin(), zig, r * a.cos()], w, w)
        })
        .collect();
    tube(&path, 5)
}

/// A charm around the origin, about 4 across, and its hot inside.
fn charm(charm: Charm, coat: usize) -> Vec<Solid> {
    match charm {
        Charm::Embers => vec![still(tongue(4.6, 1.5, 1.1, 0.55)).moved([0.0, -2.0, 0.0]).coat(coat), still(tongue(2.5, 0.85, 0.6, 0.3)).moved([0.0, -1.7, 0.85]).coat(HOT + coat)],
        Charm::Stars => {
            let star: Vec<_> = (0..8)
                .map(|i| {
                    let r = if i % 2 == 0 { 2.7 } else { 0.85 };
                    let (sin, cos) = (i as f32 / 8.0 * TAU).sin_cos();
                    [r * cos, r * sin]
                })
                .collect();
            vec![slab(&star, 0.8, 0.45).coat(coat)]
        }
        Charm::Fish => {
            let body = [(-2.5, 0.12), (-1.9, 0.75), (-0.8, 1.3), (0.4, 1.15), (1.4, 0.5), (1.75, 0.3)].map(|(x, r)| ([x, 0.0, 0.0], r, r * 0.6));
            let tail = [[1.3, 0.0], [2.9, -1.35], [2.5, 0.0], [2.9, 1.35]];
            let fin = [[-0.6, 1.0], [1.0, 0.9], [0.9, 1.95]];
            vec![tube(&body, 8).coat(coat), slab(&tail, 0.32, 0.12).coat(coat), slab(&fin, 0.25, 0.1).coat(coat), ball(0.3).moved([-1.45, 0.3, 0.62]).coat(HOT + coat)]
        }
        Charm::Steam => [(-1.0, 0.0), (1.0, 0.7)]
            .map(|(x, up)| {
                let path: Vec<_> = (0..=10)
                    .map(|i| {
                        let t = i as f32 / 10.0;
                        ([x + 0.75 * (t * TAU).sin(), up - 2.4 + 4.6 * t, 0.0], 0.55 * (0.12 + (t * PI).sin()).min(1.0), 0.55 * (0.12 + (t * PI).sin()).min(1.0))
                    })
                    .collect();
                tube(&path, 6).coat(coat)
            })
            .into(),
        Charm::Snowflakes => (0..6)
            .flat_map(|i| {
                let (sin, cos) = (i as f32 / 6.0 * TAU).sin_cos();
                let at = |along: f32, side: f32| [along * sin + side * cos, along * cos - side * sin, 0.0];
                let bar = |a: V3, b: V3, r: f32| tube(&[(a, r, r), (b, r * 0.8, r * 0.8)], 5).coat(coat);
                [bar(at(0.0, 0.0), at(2.7, 0.0), 0.36), bar(at(1.35, 0.0), at(2.2, 0.85), 0.27), bar(at(1.35, 0.0), at(2.2, -0.85), 0.27)]
            })
            .collect(),
    }
}

// ---- Which joints there are, and what each does ----

/// What a joint does as time goes by.
#[derive(Clone, Copy)]
enum Job {
    /// All of it.
    Root,
    /// What lies on the ground, turned a little more to us.
    Ground,
    Fire { at: [f32; 2], n: usize },
    /// The upper part of the flame before it.
    Lick { high: f32, n: usize },
    Spark { x: f32, from: f32, n: usize },
    /// A wave's inner foot and its outer one.
    Wave { n: usize, outer: bool, from: f32, to: f32 },
    /// A crystal thrown up by the waves.
    Shard { at: f32, r: f32, y: f32, n: usize },
    Bolt { at: f32, r: f32, n: usize },
    Arc { y: f32, n: usize },
    Streak { y: f32, lean: f32, back: bool, n: usize },
    /// `face`: at the height of its face, so only seen beside and behind it.
    Flake { r: f32, y: f32, face: bool, n: usize },
    Charm { r: f32, y: f32, dip: f32, n: usize },
}

/// An aura around one buddy: its model and what its joints do.
pub(crate) struct Around {
    pub model: Arc<Model>,
    aura: Aura,
    jobs: Vec<Job>,
    size: f32,
    mirrored: bool,
}

#[derive(Default)]
struct Builder {
    parts: Vec<Part>,
    jobs: Vec<Job>,
}

impl Builder {
    fn put(&mut self, parent: usize, job: Job, solids: Vec<Solid>) -> usize {
        self.parts.push(Part { parent: (!self.parts.is_empty()).then_some(parent), line: LINE, solids, bends: Vec::new() });
        self.jobs.push(job);
        self.parts.len() - 1
    }

    /// A flame standing at `at` (to the side, to us).
    fn flame(&mut self, at: [f32; 2], high: f32, wide: f32, curl: f32, coat: usize, n: usize) {
        let base = self.put(0, Job::Fire { at, n }, vec![tongue(high, wide, wide.min(1.3) * 0.75, curl).moved([0.0, -0.3, 0.0]).coat(coat)]);
        let lick = self.put(base, Job::Lick { high, n }, Vec::new());
        self.parts[base].bends = vec![(base, 0.0), (lick, 0.0)];
    }
}

/// `r`: how far the buddy stands out from its middle; `h`: how high it is.
fn build(aura: &Aura, r: f32, h: f32) -> Builder {
    let mut b = Builder::default();
    b.put(0, Job::Root, Vec::new());
    let (r, h) = (r.min(8.5), h.min(23.0));
    let phase = f32::from(aura.phase) / 256.0 * TAU;
    let n = usize::from(aura.strands);
    match aura.shape {
        Shape::Flare => {
            // One fire behind it, in three layers: each colour, then the hot heart. A layer's flames
            // stand level, so they melt into one shape with one line around it.
            let many = 5 + (n - 7) / 2;
            for (layer, (across, near, tall, coat)) in [(r + 3.6, -4.4, 1.0, FIRST), (r + 2.6, -2.6, 0.72, SECOND), (r + 1.9, -0.8, 0.33, HOT)].into_iter().enumerate() {
                for i in 0..many {
                    let t = 2.0 * i as f32 / (many - 1) as f32 - 1.0;
                    let up = 1.0 - t * t;
                    let k = 20 * layer + i;
                    // Highest over its head, and the tips blown outward.
                    let high = (9.5 + (h + 1.0) * up.powf(0.8) + 4.0 * (chance(aura, k) - 0.5)).min(h + 6.0).min(27.0) * tall;
                    let wide = 0.95 * across / (many as f32 * 0.5) * (0.85 + 0.35 * up) * if layer == 0 { 1.0 } else { 0.92 };
                    let way = if t.abs() < 0.05 { if (layer + usize::from(aura.phase)) % 2 == 0 { 1.0 } else { -1.0 } } else { t.signum() };
                    b.flame([t * (across - 0.6 * wide), near], high, wide, way * wide * (0.45 + 0.35 * chance(aura, k + 7)), coat, k);
                }
            }
            // Sparks that let go of it.
            for i in 0..7 {
                let x = (i as f32 / 6.0 * 2.0 - 1.0) * (r + 4.5);
                let from = 7.0 + 0.75 * h * (1.0 - (x / (r + 5.5)).powi(2)).max(0.0);
                b.put(0, Job::Spark { x, from, n: i }, vec![still(tongue(2.6, 0.75, 0.6, 0.4)).coat(if i % 3 == 2 { HOT } else { i % 2 })]);
            }
            // And low ones in front, beside its feet.
            for (i, (x, high)) in [(-1.0f32, 5.6), (-0.72, 3.6), (0.74, 3.8), (1.02, 5.4)].into_iter().enumerate() {
                let high = high + 1.2 * chance(aura, 70 + i);
                let at = [x * (r + 1.6), r * (1.0 - 0.45 * x.abs())];
                b.flame(at, high, high * 0.33, x.signum() * high * 0.13, i % 2, 60 + i);
                b.flame([at[0], at[1] + 1.2], high * 0.55, high * 0.19, x.signum() * high * 0.07, HOT + i % 2, 66 + i);
            }
        }
        Shape::Shockwave => {
            let ground = b.put(0, Job::Ground, Vec::new());
            for i in 0..3 {
                let (from, to) = (r * 0.75, r + 9.5);
                let own = b.put(ground, Job::Wave { n: i, outer: false, from, to }, vec![wave(5.0 + i as f32, phase + i as f32, 0.17).coat(i % 2)]);
                let outer = b.put(ground, Job::Wave { n: i, outer: true, from, to }, Vec::new());
                b.parts[own].bends = vec![(own, 0.0), (outer, 0.0)];
            }
            for i in 0..8 {
                let at = (i as f32 + 0.5 + 0.5 * (chance(aura, i) - 0.5)) / 8.0 * TAU;
                let y = 3.5 + 0.55 * h * chance(aura, 9 + i) + if at.cos() > 0.5 { -1.5 } else { 3.0 };
                let tall = 1.5 + 1.3 * chance(aura, 19 + i);
                b.put(0, Job::Shard { at, r: r + 3.0 + 2.5 * chance(aura, 29 + i), y, n: i }, vec![shard(tall, tall * 0.42).coat(i % 2)]);
            }
        }
        Shape::Bolts => {
            for (i, (at, high, wide)) in [(1.75f32, h + 2.0, 1.75), (-1.85, h, 1.7), (2.5, h + 6.5, 1.6), (-2.55, h + 7.5, 1.6), (1.0, 7.0, 1.05), (-1.05, 8.0, 1.05)].into_iter().enumerate() {
                let way = at.sin().signum();
                let knees = [chance(aura, i) - 0.5, chance(aura, 7 + i) - 0.5].map(|v| 0.09 * v);
                let burst: Vec<Solid> = (0..5)
                    .map(|k| {
                        let a = (k as f32 / 4.0 - 0.5) * 2.6;
                        tube(&[([0.0, 0.0, 0.3], 0.5, 0.5), ([a.sin() * 1.9, 0.3 + a.cos() * 1.5, 0.6], 0.0, 0.0)], 4).coat(HOT + i % 2)
                    })
                    .collect();
                let mut solids = vec![bolt(high, wide, way, knees).coat(i % 2)];
                solids.extend(burst);
                b.put(0, Job::Bolt { at, r: r + 1.8, n: i }, solids);
            }
            for i in 0..2 {
                b.put(0, Job::Arc { y: 1.3 + i as f32 * 0.13 * h, n: i }, vec![arc(r + 2.4 - i as f32 * 0.4, 2.7, 0.46, |k| chance(aura, 50 + 20 * i + k)).coat(HOT + i)]);
            }
        }
        Shape::Blizzard => {
            for i in 0..n + 2 {
                let t = i as f32 / (n + 1) as f32;
                // Low ones, those over its head, and between them some that only show behind it.
                let y = match i % 3 { 0 => 0.8 + 0.24 * h * t, 1 => h * (1.13 + 0.26 * t), _ => h * (0.4 + 0.4 * t) };
                let wide = r + 2.2 + 3.2 * chance(aura, i) + if i % 2 == 0 { 1.2 } else { 0.0 };
                let lean = 0.10 + 0.12 * chance(aura, 11 + i);
                b.put(0, Job::Streak { y, lean, back: i % 3 == 2, n: i }, vec![streak(wide, if i % 3 == 2 { 1.5 } else { 1.5 + 1.0 * chance(aura, 31 + i) }, 0.62 + 0.3 * chance(aura, 41 + i), 1.4).coat(i % 2)]);
            }
            for i in 0..14 {
                let flake = ball(0.45 + 0.45 * chance(aura, 61 + i)).coat(if i % 3 == 0 { HOT + i % 2 } else { i % 2 });
                let y = 1.0 + (h + 6.0) * (i as f32 + 0.5) / 14.0;
                b.put(0, Job::Flake { r: r + 1.8 + 5.0 * chance(aura, 81 + i), y, face: (0.2 * h..1.15 * h).contains(&y), n: i }, vec![flake]);
            }
        }
    }
    for i in 0..3 {
        b.put(0, Job::Charm { r: r + 5.6, y: h * 0.66, dip: h * 0.44, n: i }, charm(aura.charm, (i + 1) % 2));
    }
    b
}

impl Around {
    /// The aura around a buddy that stands `r` out from its middle and is `h`
    /// high (both of a young one's size) and `size` times as big. `mirrored`: for
    /// a picture shown the other way round, so the aura stays as it is when the
    /// buddy turns.
    pub(crate) fn of(aura: &Aura, colours: [[Rgb; 3]; 2], [r, h]: [f32; 2], size: f32, mirrored: bool) -> Arc<Around> {
        type Built = HashMap<(Aura, [[Rgb; 3]; 2], [u32; 3], bool), Arc<Around>>;
        static BUILT: LazyLock<Mutex<Built>> = LazyLock::new(Mutex::default);
        let mut built = BUILT.lock().unwrap_or_else(|e| e.into_inner());
        let key = (*aura, colours, [r, h, size].map(f32::to_bits), mirrored);
        built
            .entry(key)
            .or_insert_with(|| {
                let mut b = build(aura, r, h);
                if mirrored {
                    b.parts.iter_mut().flat_map(|p| &mut p.solids).for_each(|s| *s = std::mem::take(s).mirrored());
                }
                let plain = |c: [Rgb; 3]| [0.0, 0.42, 0.78].into_iter().zip(c).collect::<Vec<_>>();
                let hot = |c: [Rgb; 3]| {
                    let white = |c: Rgb, by: f32| c.map(|v| (f32::from(v) + (255.0 - f32::from(v)) * by) as u8);
                    vec![(0.0, white(c[2], 0.2)), (0.6, white(c[2], 0.45))]
                };
                let ramps = vec![plain(colours[0]), plain(colours[1]), hot(colours[0]), hot(colours[1])];
                Arc::new(Around { model: Arc::new(Model::built(ramps, b.parts)), aura: *aura, jobs: b.jobs, size, mirrored })
            })
            .clone()
    }

    /// Where its joints are after `time` seconds.
    pub(crate) fn at(&self, time: f64) -> Held {
        let aura = &self.aura;
        let pace = f32::from(aura.pace);
        // Counted in turns, so a PC that has been on for weeks still moves smoothly.
        let turns = |per_second: f32, more: f32| ((time * f64::from(per_second)).fract() as f32 + f32::from(aura.phase) / 256.0 + more).rem_euclid(1.0);
        let swing = |per_second: f32, more: f32| (turns(per_second, more) * TAU).sin();
        let speed = 1.0 + 0.2 * pace;
        // Its own way to move, on top of what the shape does: how high a piece
        // is lifted, and how big it is.
        let own = |n: usize, coat: usize| -> (f32, f32) {
            let more = n as f32 * 0.11;
            match aura.motion {
                Motion::Bounce => {
                    let hop = swing(0.35 + 0.1 * pace, more * 0.35).abs();
                    (2.2 * hop, 0.92 + 0.16 * hop)
                }
                // One colour swells while the other goes down.
                Motion::Drift => (0.0, 1.0 + 0.13 * if coat == 0 { 1.0 } else { -1.0 } * swing(0.3 + 0.1 * pace, 0.0)),
                Motion::Shimmer => (0.0, 1.0 + 0.1 * swing(0.25, more)),
            }
        };
        let round = |a: f32, r: f32, y: f32| [r * a.sin(), y, r * a.cos()];
        let tilt = f32::from(aura.tilt).to_radians();
        Held::of(self.jobs.iter().map(|job| match *job {
            Job::Root => [[0.0; 3], [0.0; 3], [self.size; 3]],
            Job::Ground => [[0.0, 0.15, 0.0], [0.12, 0.0, 0.0], [1.0; 3]],
            Job::Fire { at, n } => {
                let (hop, big) = own(n, n / 20 % 2);
                [[at[0], 0.0, at[1]], [0.0, 0.0, -tilt * 0.3], [1.0, big.sqrt() + 0.03 * hop, 1.0]]
            }
            Job::Lick { high, n } => {
                let up = 1.0 + 0.1 * swing(0.9 * speed, n as f32 * 0.37) + 0.06 * swing(1.7 * speed, n as f32 * 0.61);
                let sway = 0.05 * swing(0.7 * speed, n as f32 * 0.29);
                [[sway * high, 0.0, 0.0], [0.0, 0.0, -0.8 * sway], [1.0, up, 1.0]]
            }
            Job::Spark { x, from, n } => {
                let t = turns(0.45 * speed, n as f32 * 0.618);
                let seen = (ease(t / 0.25) * ease((1.0 - t) / 0.6)).max(0.001) * own(n, n % 2).1;
                [[x * (1.0 + 0.12 * t) + 0.5 * swing(0.7, n as f32 * 0.3), from + 8.0 * t, -3.0], [0.0, 0.0, 0.25 * swing(0.9, n as f32 * 0.3)], [seen; 3]]
            }
            Job::Wave { n, outer, from, to } => {
                let t = turns(0.22 * speed, n as f32 / 3.0);
                let (lift, big) = own(n, n % 2);
                let far = from + (to - from) * (1.0 - (1.0 - t) * (1.0 - t));
                // It comes up at the start and thins out at the end.
                let thick = (ease(t / 0.18) * ease((1.0 - t) / 0.55)).max(0.001) * big;
                let at = if outer { far } else { far - 2.9 * thick };
                // Too thin for more than its dark line: gone.
                let at = if thick < 0.12 { 0.0001 } else { at };
                [[0.0, 0.12 * lift, 0.0], [0.0; 3], [at, at * thick, at]]
            }
            Job::Shard { at, r, y, n } => {
                let (hop, big) = own(n, n % 2);
                let up = 1.1 * swing(0.3 * speed, n as f32 * 0.23);
                [round(at, r, y + up + hop), [0.15 * swing(0.2, n as f32 * 0.4), turns(0.12 * speed, n as f32 * 0.3) * TAU, 0.22 * swing(0.17, n as f32 * 0.7)], [big; 3]]
            }
            Job::Bolt { at, r, n } => {
                let (hop, big) = own(n, n % 2);
                // It strikes, stays with a flicker, and thins out.
                let t = turns(0.38 * speed, n as f32 * 0.382);
                let down = ease(t / 0.05);
                let seen = down * ease((0.86 - t) / 0.12);
                let flicker = 1.0 + 0.12 * swing(5.0, n as f32 * 0.21);
                let wide = (seen * flicker * big).max(0.001);
                [round(at, r, 0.0), [0.0, 0.0, -tilt * 0.4], [wide, seen.max(0.001) * (1.0 + 0.03 * hop), wide]]
            }
            Job::Arc { y, n } => {
                let (hop, big) = own(n, n % 2);
                let way = if n == 0 { 1.0 } else { -1.0 };
                let a = way * turns(0.3 * speed, n as f32 * 0.5) * TAU;
                [[0.0, y + 0.4 * hop, 0.0], [0.14 * way, a, 0.1 * way], [1.0, big * (1.0 + 0.25 * swing(3.0, n as f32 * 0.3)), 1.0]]
            }
            Job::Streak { y, lean, back, n } => {
                let (hop, big) = own(n, n % 2);
                // Those behind it blow back and forth, never over its face.
                let a = if back { PI + 0.55 * swing(0.16 * speed, n as f32 * 0.381) } else { turns((0.2 + 0.05 * (n % 3) as f32) * speed, n as f32 * 0.381) * TAU };
                [[0.0, y + 0.3 * hop, if back { -3.0 } else { 0.0 }], [lean, a, tilt * 0.6], [1.0, big, 1.0]]
            }
            Job::Flake { r, y, face, n } => {
                let (hop, big) = own(n, n % 2);
                let a = turns((0.24 + 0.07 * (n % 4) as f32) * speed, n as f32 * 0.618) * TAU;
                [round(a, r, y + 0.8 * swing(0.5, n as f32 * 0.31) + 0.5 * hop), [0.0; 3], [if face { big * ease((0.35 - a.cos()) / 0.3).max(0.001) } else { big }; 3]]
            }
            Job::Charm { r, y, dip, n } => {
                let (hop, big) = own(n, 1 - n % 2);
                let a = turns(0.055, n as f32 / 3.0 - f32::from(aura.phase) / 256.0 + 0.2) * TAU;
                // Low where it passes in front of the buddy, high behind it.
                let up = y - dip * a.cos() + 0.7 * swing(0.27, n as f32 * 0.4) + 0.7 * hop;
                let turn = match aura.charm {
                    // Swims the way it goes.
                    Charm::Fish => [0.0, a, 0.12 * swing(0.8, n as f32 * 0.3)],
                    Charm::Embers | Charm::Steam => [0.0, 0.0, 0.14 * swing(0.6, n as f32 * 0.3)],
                    Charm::Stars | Charm::Snowflakes => [0.0, 0.7 * swing(0.2, n as f32 * 0.3), turns(0.07, n as f32 * 0.4) * TAU],
                };
                [round(a, r, up), turn, [big; 3]]
            }
        }).map(|[[x, y, z], [a, b, c], stretch]| if self.mirrored { [[-x, y, z], [a, -b, -c], stretch] } else { [[x, y, z], [a, b, c], stretch] }))
    }
}

/// The three steps of each of an aura's colours: in shade, plain, in light.
pub(crate) fn steps(aura: &Aura) -> [[Rgb; 3]; 2] {
    const CYAN: [Rgb; 3] = [[0x2f, 0x8f, 0xc4], [0x4f, 0xc7, 0xea], [0x7f, 0xf0, 0xff]];
    const MINT: [Rgb; 3] = [[0x24, 0x9a, 0x7d], [0x3f, 0xcf, 0x9f], [0x5e, 0xf2, 0xc2]];
    const AMBER: [Rgb; 3] = [[0xd9, 0x7a, 0x3f], [0xff, 0x9c, 0x4a], [0xff, 0xc2, 0x70]];
    const VIOLET: [Rgb; 3] = [[0x6a, 0x50, 0xc0], [0x9a, 0x7d, 0xf0], [0xb4, 0x9c, 0xff]];
    const CORAL: [Rgb; 3] = [[0xb8, 0x43, 0x4f], [0xef, 0x6a, 0x5b], [0xff, 0x95, 0x83]];
    const WHITE: [Rgb; 3] = [[0xc9, 0xbf, 0xd0], [0xff, 0xf0, 0xd8], [0xff, 0xff, 0xf6]];
    let (a, b) = match aura.colours {
        Colours::CyanViolet => (CYAN, VIOLET),
        Colours::CyanMint => (CYAN, MINT),
        Colours::MintAmber => (MINT, AMBER),
        Colours::MintCyan => (MINT, CYAN),
        Colours::AmberCoral => (AMBER, CORAL),
        Colours::AmberWhite => (AMBER, WHITE),
        Colours::VioletMint => (VIOLET, MINT),
        Colours::VioletCoral => (VIOLET, CORAL),
    };
    let lean = f32::from(aura.shade) / 100.0;
    let mix = |a: [Rgb; 3], b: [Rgb; 3]| std::array::from_fn(|i| std::array::from_fn(|c| (f32::from(a[i][c]) * (1.0 - lean) + f32::from(b[i][c]) * lean) as u8));
    [mix(a, b), mix(b, a)]
}

/// An aura's moment when nothing moves.
pub(crate) const STILL: f64 = 12.0;

/// Its soft light behind a buddy `size` points square standing on `foot`.
/// `bright`: an elder's.
pub(crate) fn paint_glow(painter: &Painter, aura: &Aura, foot: Pos2, size: f32, alpha: f32, bright: bool) {
    let [r, g, b] = steps(aura)[0][1];
    let strength = alpha * if bright { 0.42 } else { 0.28 } * if crate::look().light { 0.6 } else { 1.0 };
    let (middle, reach) = (foot - vec2(0.0, 0.5 * size), 0.98 * size);
    const ROUND: u32 = 40;
    const RINGS: u32 = 7;
    let mut mesh = Mesh::default();
    let mut put = |at: Pos2, light: f32| {
        let color = Color32::from_rgb(r, g, b).gamma_multiply(light);
        mesh.vertices.push(Vertex { pos: at, uv: eframe::egui::epaint::WHITE_UV, color });
    };
    put(middle, strength);
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        for k in 0..ROUND {
            let (sin, cos) = (k as f32 / ROUND as f32 * TAU).sin_cos();
            put(pos2(middle.x + reach * t * cos, middle.y + reach * t * sin), strength * (1.0 - t) * ease(1.0 - t));
        }
    }
    let at = |ring: u32, k: u32| 1 + (ring - 1) * ROUND + k % ROUND;
    for k in 0..ROUND {
        mesh.add_triangle(0, at(1, k), at(1, k + 1));
        for ring in 1..RINGS {
            mesh.add_triangle(at(ring, k), at(ring + 1, k), at(ring + 1, k + 1));
            mesh.add_triangle(at(ring, k), at(ring + 1, k + 1), at(ring, k + 1));
        }
    }
    painter.add(Drawing::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(aura: &Aura, mirrored: bool) -> Arc<Around> {
        Around::of(aura, steps(aura), [8.0, 18.0], 1.0, mirrored)
    }

    #[test]
    fn every_shape_and_charm_is_whole_and_light_enough() {
        for &shape in Shape::ALL {
            for &charm in Charm::ALL {
                let a = around(&Aura { shape, charm, ..Aura::of("x") }.tidy(), false);
                let many = a.model.triangles();
                assert!((200..6000).contains(&many), "{shape:?} {charm:?}: {many} triangles");
            }
        }
    }

    #[test]
    fn it_moves_even_after_weeks_and_never_jumps() {
        for &motion in Motion::ALL {
            for &shape in Shape::ALL {
                let a = around(&Aura { motion, shape, pace: 3, ..Aura::of("x") }.tidy(), false);
                for from in [0.0, 1.0e7] {
                    assert!(a.at(from).apart(&a.at(from + 1.0)) > 0.0, "{motion:?} {shape:?} stands still");
                    // A sixtieth of a second later nothing has turned far.
                    for i in 0..300 {
                        let t = from + f64::from(i) / 60.0;
                        let turned = a.at(t).apart(&a.at(t + 1.0 / 60.0));
                        assert!(turned < 0.3, "{motion:?} {shape:?} jumps by {turned} at {t}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_fingerprint_shows() {
        let of = |id| Aura { colours: Colours::VioletMint, charm: Charm::Stars, motion: Motion::Drift, ..Aura::of(id) }.tidy();
        for &shape in Shape::ALL {
            let draw = |id| {
                let a = around(&Aura { shape, ..of(id) }.tidy(), false);
                a.model.alone(&a.at(STILL), [120, 120], 2.5, [60.0, 100.0])
            };
            let (one, two) = (draw("one"), draw("two"));
            let changed = one.chunks(4).zip(two.chunks(4)).filter(|(a, b)| a != b).count();
            assert!(changed > 200, "{shape:?}: only {changed} pixels differ");
        }
    }

    #[test]
    fn in_a_mirror_it_is_the_same_the_other_way_round() {
        for &shape in Shape::ALL {
            let aura = Aura { shape, ..Aura::of("x") }.tidy();
            let draw = |mirrored| {
                let a = around(&aura, mirrored);
                a.model.alone(&a.at(STILL), [120, 120], 2.5, [60.0, 100.0]).chunks(4).map(|p| p[3] > 127).collect::<Vec<_>>()
            };
            let (one, two) = (draw(false), draw(true));
            let off = (0..120 * 120).filter(|i| one[*i] != two[i / 120 * 120 + 119 - i % 120]).count();
            assert!(off < 60, "{shape:?}: {off} pixels off");
        }
    }

    #[test]
    fn it_fits_in_the_picture_around_every_buddy() {
        use banada_core::buddy::{Buddy, Species, Stage};
        let (mut n, mut cut) = (0, Vec::new());
        for &species in Species::ALL {
            for &shape in Shape::ALL {
                for stage in [Stage::Hatchling, Stage::Grown, Stage::Elder] {
                    n += 1;
                    let aura = Aura { shape, ..Aura::of(&n.to_string()) }.tidy();
                    let mut d = crate::buddy::Dressed::plain(Buddy { species, aura: Some(aura), ..Buddy::of("x") });
                    d.stage = stage;
                    let time = f64::from(n) * 1.37;
                    if crate::buddy3d::cut_off(&d, time) {
                        cut.push(format!("{species:?} {stage:?} {shape:?} {:?}", aura.charm));
                    }
                }
            }
        }
        assert!(cut.is_empty(), "{cut:#?}");
    }
}

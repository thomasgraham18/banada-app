//! Cloth that hangs: a scarf's end, a cape. A short chain of joints whose ends
//! are weights. When the buddy moves they drag behind, sway and settle; then
//! it hangs still, just as it was made. Nothing blows it about, and what a clip
//! does with these joints is left out.
//!
//! `X`, `X_2`, `X_3` are one piece, for an X that begins with one of `NAMES`.
//! It never goes into the body: each weight stays on the outside of a ball that
//! lies behind its place, about as round as a body. The ball goes along with
//! what the cloth hangs from, and there is another that goes along with the body.

use super::{at, dot, mul, Held, Mat, Model, V3};

const NAMES: [&str; 3] = ["scarf_tail", "cape", "cloth"];
/// How many times a second it would swing, and how soon that stops (1: at once).
const OFTEN: f32 = 1.55;
const STOP: f32 = 0.42;
/// How much it hangs down however its buddy leans; the rest goes along with the body.
const HANGS: f32 = 0.7;
/// How round the body behind it is, in a young one's units, and how far cloth gives into it.
const ROUND: f32 = 3.2;
const GIVES: f32 = 0.06;
/// The furthest one piece turns from its place, as a share of its length.
const FAR: f32 = 0.8;
/// How much of the bend of one piece the next one takes over.
const STIFF: f32 = 0.7;
/// The fastest a piece turns, in radians a second, seen from what it hangs from: a very quick move doesn't make it snap.
const FASTEST: f32 = 14.0;

/// How much a wide sheet (a cape, a skirt: anything but a scarf's end) goes round with a body that turns, as its neighbours pull it along.
/// Without that its strips stay behind each by itself and wind round the body. The faster the turn, the more it flares.
const ALONG: f32 = 0.9;
/// How much of that throws it outwards.
const FLARES: f32 = 0.4;

/// One piece, from where it hangs to its end.
pub(super) struct Cloth {
    joints: Vec<usize>,
    /// The body's joint, and which way it faced last time, for a wide sheet.
    round: Option<(usize, f32)>,
    /// The end of each joint's part, in that joint, standing still, and how long it is.
    ends: Vec<(V3, f32)>,
    /// The middle of the ball behind each end: seen from the joint the first one hangs in, and from the body's.
    behind: Vec<[(usize, V3); 2]>,
    now: Vec<V3>,
    speed: Vec<V3>,
    /// Which way each piece went last time, in the space the first one hangs in.
    went: Vec<V3>,
}

pub(super) fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(super) fn plus(a: V3, b: V3, by: f32) -> V3 {
    std::array::from_fn(|i| a[i] + b[i] * by)
}

fn long(a: V3) -> f32 {
    dot(a, a).sqrt().max(1e-6)
}

/// A direction (not a place) into or out of a matrix's space.
pub(super) fn way(m: &Mat, v: V3) -> V3 {
    sub(at(m, v), at(m, [0.0; 3]))
}

pub(super) fn back(m: &Mat, v: V3) -> V3 {
    let own = super::normals(m);
    let whole = dot([m[0][0], m[0][1], m[0][2]], own[0]);
    own.map(|row| dot(row, v) / if whole.abs() < 1e-9 { 1.0 } else { whole })
}

/// The turn from one direction to another.
pub(super) fn between(a: V3, b: V3) -> super::Quat {
    let (a, b) = (a.map(|v| v / long(a)), b.map(|v| v / long(b)));
    let [x, y, z] = super::cross(a, b);
    let w = 1.0 + dot(a, b);
    let l = (x * x + y * y + z * z + w * w).sqrt().max(1e-6);
    [x / l, y / l, z / l, w / l]
}

impl Model {
    /// Its pieces of cloth, as they were made.
    pub(super) fn cloths(&self) -> Vec<Cloth> {
        let still = Held(self.nodes.iter().map(|n| n.rest).collect(), false);
        let places = self.placed(&still);
        let find = |name: &str| self.nodes.iter().position(|n| n.name == name);
        let Some(body) = find("body") else { return Vec::new() };
        let middle = at(&places[body], [0.0; 3]);
        let mut all = Vec::new();
        for (first, node) in self.nodes.iter().enumerate() {
            if !NAMES.iter().any(|n| node.name.starts_with(n)) || node.name.ends_with("_2") || node.name.ends_with("_3") || node.name.ends_with("_4") {
                continue;
            }
            let Some(parent) = node.parent else { continue };
            let joints: Vec<usize> = std::iter::once(first).chain((2..5).map_while(|k| find(&format!("{}_{k}", node.name)))).collect();
            if joints.len() < 2 {
                continue;
            }
            let mut ends: Vec<V3> = joints[1..].iter().map(|j| self.nodes[*j].rest.at).collect();
            // The last one ends where its parts do.
            let last = joints[joints.len() - 1];
            let way_on = ends[ends.len() - 1];
            let reach = self.hung(last).iter().map(|p| dot(*p, way_on) / long(way_on)).fold(0.3 * long(way_on), f32::max);
            ends.push(way_on.map(|v| v / long(way_on) * reach));
            let behind = joints
                .iter()
                .zip(&ends)
                .map(|(j, end)| {
                    let to = sub(at(&places[*j], *end), middle);
                    // Around the body, not up or down it.
                    let flat = [to[0], 0.0, to[2]];
                    let core = plus(at(&places[*j], *end), flat, -ROUND * self.size / long(flat));
                    [parent, body].map(|n| (n, back(&places[n], sub(core, at(&places[n], [0.0; 3])))))
                })
                .collect();
            let count = joints.len();
            all.push(Cloth { ends: ends.into_iter().map(|e| (e, long(e))).collect(), behind, round: (!node.name.starts_with("scarf_tail")).then_some((body, 0.0)), joints, now: vec![[0.0; 3]; count], speed: vec![[0.0; 3]; count], went: vec![[0.0; 3]; count] });
        }
        all
    }

    /// The points that go with a joint, in its own space.
    pub(super) fn hung(&self, joint: usize) -> Vec<V3> {
        let mut out = Vec::new();
        for part in &self.nodes {
            for (k, (_, back)) in part.skin.iter().enumerate().filter(|(_, (j, _))| *j == joint) {
                for mesh in &part.meshes {
                    out.extend(mesh.points.iter().zip(&mesh.pulls).filter(|(_, (joints, weights))| (0..4).any(|i| usize::from(joints[i]) == k && weights[i] > 0.5)).map(|(p, _)| at(back, *p)));
                }
            }
        }
        out
    }
}

impl Cloth {
    pub(super) fn has(&self, joint: usize) -> bool {
        self.joints.contains(&joint)
    }

    /// Let it hang from `held` as it is now, `passed` seconds after the last time (`None`: it starts still).
    /// `moved`: how far its buddy went across the screen since then.
    pub(super) fn hang(&mut self, model: &Model, held: &mut Held, places: &[Mat], moved: V3, passed: Option<f32>) {
        for j in &self.joints {
            held.0[*j] = model.nodes[*j].rest;
        }
        let parent = &places[model.nodes[self.joints[0]].parent.unwrap_or(0)];
        // Which way each piece would go if it were stiff, and which way it hangs.
        let mut stiff = Vec::with_capacity(self.joints.len());
        let mut m = *parent;
        let mut upright = super::ONE;
        for (j, (end, _)) in self.joints.iter().zip(&self.ends) {
            let own = model.nodes[*j].rest.matrix();
            (m, upright) = (mul(&m, &own), mul(&upright, &own));
            stiff.push((way(&m, *end), way(&upright, *end)));
        }
        let cores: Vec<[V3; 2]> = self.behind.iter().map(|two| two.map(|(n, v)| at(&places[n], v))).collect();
        let top = at(parent, model.nodes[self.joints[0]].rest.at);
        let size = long(way(parent, [0.0, 1.0, 0.0]));
        let aims: Vec<V3> = stiff
            .iter()
            .map(|(along, down)| {
                let (along, down) = (along.map(|v| v / long(*along)), down.map(|v| v / long(*down)));
                let to = plus(along.map(|v| v * (1.0 - HANGS)), down, HANGS);
                to.map(|v| v / long(to))
            })
            .collect();
        let steps = passed.map_or(0.0, |p| (p * 240.0).ceil().max(1.0));
        let (dt, w) = (passed.unwrap_or(0.0) / steps.max(1.0), OFTEN * std::f32::consts::TAU);
        if passed.is_none() {
            // It starts as it hangs.
            let mut from = top;
            for (i, (_, l)) in self.ends.iter().enumerate() {
                from = plus(from, aims[i], l * size);
                (self.now[i], self.speed[i]) = (from, [0.0; 3]);
            }
        }
        for now in &mut self.now {
            *now = sub(*now, moved);
        }
        // How fast its body turns, and around where.
        let mut flare = None;
        if let Some((body, faced)) = &mut self.round {
            let place = &places[*body];
            let [x, _, z] = way(place, [0.0, 0.0, 1.0]);
            let faces = x.atan2(z);
            if let Some(passed) = passed.filter(|p| *p > 0.0) {
                use std::f32::consts::{PI, TAU};
                let turned = (faces - *faced + PI).rem_euclid(TAU) - PI;
                let middle = at(place, [0.0; 3]);
                let (sin, cos) = (turned * ALONG).sin_cos();
                let along = |v: V3| [v[0] * cos + v[2] * sin, v[1], v[2] * cos - v[0] * sin];
                for (now, speed) in self.now.iter_mut().zip(&mut self.speed) {
                    *now = plus(middle, along(sub(*now, middle)), 1.0);
                    *speed = along(*speed);
                }
                let fast = (turned * ALONG / passed).abs().min(9.0);
                flare = Some((middle, FLARES * fast * fast));
            }
            *faced = faces;
        }
        for step in 0..(steps as u32).max(1) {
            let (mut from, mut bent) = (top, [0.0; 3]);
            for (i, (_, l)) in self.ends.iter().enumerate() {
                let l = l * size;
                // It bends softly: a piece goes along a little with the one before.
                let aim = plus(aims[i], bent, STIFF);
                let to = plus(from, aim, l / long(aim));
                if step < steps as u32 {
                    // The further from where it hangs, the lighter and looser.
                    let w = w * (1.0 - 0.12 * i as f32);
                    let pull = sub(to, self.now[i]);
                    let was = self.speed[i];
                    self.speed[i] = std::array::from_fn(|k| was[k] + (pull[k] * w * w - 2.0 * STOP * w * was[k]) * dt);
                    if let Some((middle, much)) = flare {
                        let out = sub(self.now[i], middle);
                        self.speed[i] = plus(self.speed[i], [out[0], 0.0, out[2]], much * dt);
                    }
                    self.now[i] = plus(self.now[i], self.speed[i], dt);
                }
                let free = self.now[i];
                // Not too far from its place, always as long as it is, and never in the body.
                let off = sub(free, to);
                let mut p = plus(to, off, (FAR * l / long(off)).min(1.0));
                let least = (ROUND - GIVES) * model.size;
                for _ in 0..3 {
                    let along = sub(p, from);
                    p = plus(from, along, l / long(along));
                    for core in &cores[i] {
                        let apart = sub(p, *core);
                        if long(apart) < least {
                            p = plus(*core, apart, least / long(apart));
                        }
                    }
                    // Nor through the ground.
                    p[1] = p[1].max(0.2 * model.size);
                }
                if dt > 0.0 {
                    // What was in its way takes its speed.
                    let push = sub(p, free);
                    if long(push) > 1e-4 {
                        let against = push.map(|v| v / long(push));
                        let speed = dot(self.speed[i], against).min(0.0);
                        self.speed[i] = plus(self.speed[i], against, -speed);
                    }
                }
                let went = sub(p, from);
                bent = sub(went.map(|v| v / long(went)), aims[i]);
                self.now[i] = p;
                from = p;
            }
        }
        let mut from = top;
        for i in 0..self.joints.len() {
            let l = self.ends[i].1 * size;
            let mut to = back(parent, sub(self.now[i], from));
            to = to.map(|v| v / long(to));
            if let Some(passed) = passed {
                let was = self.went[i];
                let (far, most) = (dot(was, to).clamp(-1.0, 1.0).acos(), FASTEST * passed);
                if far > most {
                    let side = plus(to, was, -dot(was, to));
                    to = plus(was.map(|v| v * most.cos()), side, most.sin() / long(side));
                }
            }
            self.went[i] = to;
            let to = way(parent, to);
            from = plus(from, to, l / long(to));
            self.now[i] = from;
        }
        // Turn each joint towards its end.
        let (mut m, mut from) = (*parent, top);
        for (i, j) in self.joints.iter().enumerate() {
            let place = &mut held.0[*j];
            let was = way(&place.matrix(), self.ends[i].0);
            let to = back(&m, sub(self.now[i], from));
            place.turn = super::turn_by(between(was, to), place.turn);
            m = mul(&m, &place.matrix());
            from = at(&m, self.ends[i].0);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::{alive::Now, Spirit, Stance, Touch};
    use banada_core::buddy::{Species, Stage};

    #[test]
    fn a_scarf_hangs_still_drags_behind_and_hangs_still_again() {
        for stage in [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder] {
            let f = crate::model_files::of(Species::Fox, false, stage).unwrap();
            let m = &f.model;
            assert_eq!(m.cloths().len(), 1, "{stage:?}");
            let ends = m.cloths().remove(0).joints;
            let body = m.nodes.iter().position(|n| n.name == "body").unwrap();
            let mut s = Spirit::default();
            let (mut most, mut before) = (0.0f32, None);
            for n in 0..600 {
                let time = f64::from(n) / 60.0;
                let mut h = m.hold(&Stance::default());
                // Two seconds of nothing, then a quick step to the side.
                h.0[body].at[0] += ((time - 2.0) / 0.3).clamp(0.0, 1.0) as f32 * 6.0 * m.size;
                let was = h.clone();
                s.live(m, &mut h, &Now { time, clip: "idle", look: [0.0; 2], head: 0.0, blink: 0.0, drowsy: false, touch: Touch::default() });
                let off = ends.iter().map(|j| 2.0 * h.0[*j].turn.iter().zip(was.0[*j].turn).map(|(a, b)| a * b).sum::<f32>().abs().min(1.0).acos()).fold(0.0, f32::max);
                match n {
                    0..120 => assert!(off < 0.02, "{stage:?} {n}: it hangs as it was made, not {off}"),
                    120..300 => most = most.max(off),
                    540.. => {
                        assert!(off < 0.02, "{stage:?} {n}: it hangs still again, not {off}");
                        let is: Vec<_> = ends.iter().map(|j| h.0[*j].turn).collect();
                        if let Some(before) = before.replace(is.clone()) {
                            assert!(before.iter().zip(&is).all(|(a, b)| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)), "{stage:?} {n}");
                        }
                    }
                    _ => {}
                }
            }
            println!("{stage:?} {most}");
            assert!((0.15..1.3).contains(&most), "{stage:?} drags {most}");
        }
    }

    /// `cargo test --release -p banada-ui --lib -- cost --ignored --nocapture`
    #[test]
    #[ignore = "measures"]
    fn cost_of_being_alive() {
        let f = crate::model_files::of(Species::Fox, false, Stage::Elder).unwrap();
        let mut s = Spirit::default();
        let start = std::time::Instant::now();
        for n in 0..2000 {
            let mut h = f.model.hold(&Stance::default());
            s.live(&f.model, &mut h, &Now { time: f64::from(n) / 60.0, clip: "idle", look: [0.0; 2], head: 0.0, blink: 0.0, drowsy: false, touch: Touch::default() });
        }
        println!("{:.3} ms a frame for one", start.elapsed().as_secs_f64() / 2.0);
    }
}

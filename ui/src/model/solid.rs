//! What is solid about a buddy, so a move made in code (`dance`, an emote)
//! can't put a paw through its own belly or head.
//!
//! The models are only shapes to draw. Here each part gets a rough solid: an
//! egg round the points that follow one joint. The forearms, paws, shins and feet
//! are balls along theirs. `settle` then turns the arms and legs, as little as it takes, until no
//! ball is inside an egg, and smooths that over time so nothing twitches.

use std::sync::Arc;

use super::{at, mul, Mat, Model, Move, Moves, Put, Stance, V3};

/// An egg round one part, in its joint's own directions.
struct Egg {
    joint: usize,
    /// The arm or leg it is part of, which it can't be in the way of.
    limb: Option<usize>,
    middle: V3,
    radii: V3,
}

/// A ball on a forearm or paw, in its joint's own directions.
struct Ball {
    joint: usize,
    middle: V3,
    radius: f32,
    /// How deep it is in each egg when the buddy just stands: that much is how it is built.
    built: Vec<f32>,
}

pub struct Solids {
    eggs: Vec<Egg>,
    /// For each of `LIMBS`.
    balls: [Vec<Ball>; 4],
}

/// The arms' and legs' joints: the upper one turns three ways, the lower one bends.
const LIMBS: [[&str; 2]; 4] = [["arm_l", "arm_l_2"], ["arm_r", "arm_r_2"], ["leg_l", "leg_l_2"], ["leg_r", "leg_r_2"]];
/// Eggs are this much smaller than the part, so touching it is fine.
const INSIDE: f32 = 0.88;

/// The way back from a place.
fn back(m: &Mat) -> Mat {
    let c = |i: usize| [m[i][0], m[i][1], m[i][2]];
    let (a, b, d) = (c(0), c(1), c(2));
    let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let det = dot(a, cross(b, d));
    let det = if det.abs() < 1e-12 { 1e-12 } else { det };
    let rows = [cross(b, d), cross(d, a), cross(a, b)].map(|r| r.map(|v| v / det));
    let t = c(3);
    let mut out = [[0.0; 4]; 4];
    for col in 0..3 {
        for row in 0..3 {
            out[col][row] = rows[row][col];
        }
    }
    for row in 0..3 {
        out[3][row] = -dot(rows[row], t);
    }
    out[3][3] = 1.0;
    out
}

impl Solids {
    pub fn of(model: &Model) -> Solids {
        let names: Vec<&str> = model.nodes.iter().map(|n| n.name.as_str()).collect();
        // Which arm a part belongs to, going up to its joint: 0 or 1, upper or forearm.
        let arm_of = |mut i: usize| loop {
            for (side, arm) in LIMBS.iter().enumerate() {
                if let Some(part) = arm.iter().position(|n| *n == names[i]) {
                    return Some((side, part));
                }
            }
            match model.nodes[i].parent {
                Some(p) => i = p,
                None => return None,
            }
        };
        let tall = (model.bounds[3] - model.bounds[1]).max(1.0);
        // The points that follow each joint, in its directions, by the part they belong to.
        let mut groups: Vec<((usize, usize, usize), Vec<V3>)> = Vec::new();
        for (i, node) in model.nodes.iter().enumerate() {
            if node.base.is_some() || node.name.starts_with("prop_") || node.name.starts_with("ear") || node.name.starts_with("lid") || node.name.starts_with("shut") {
                continue;
            }
            for (m, mesh) in node.meshes.iter().enumerate() {
                for (n, p) in mesh.points.iter().enumerate() {
                    let (joint, local) = match mesh.pulls.get(n) {
                        None => (i, *p),
                        Some((joints, weights)) => {
                            let most = (0..4).max_by(|a, b| weights[*a].total_cmp(&weights[*b])).unwrap_or(0);
                            let (joint, way) = node.skin[usize::from(joints[most])];
                            (joint, at(&way, *p))
                        }
                    };
                    match groups.iter_mut().find(|(key, _)| *key == (joint, i, m)) {
                        Some((_, points)) => points.push(local),
                        None => groups.push(((joint, i, m), vec![local])),
                    }
                }
            }
        }
        let mut eggs = Vec::new();
        let mut balls: [Vec<Ball>; 4] = Default::default();
        for ((joint, _, _), points) in groups {
            if points.len() < 12 {
                continue;
            }
            let count = points.len() as f32;
            let middle: V3 = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f32>() / count);
            // Points on the skin of an egg: its radius each way is the spread times root three.
            let radii: V3 = std::array::from_fn(|k| (3.0 * points.iter().map(|p| (p[k] - middle[k]).powi(2)).sum::<f32>() / count).sqrt());
            let widest = radii.iter().fold(0.0_f32, |a, b| a.max(*b));
            match arm_of(joint) {
                // The upper part starts inside the shoulder or hip: in the others' way only.
                Some((side, 0)) => {
                    if widest >= 0.06 * tall {
                        eggs.push(Egg { joint, limb: Some(side), middle, radii: radii.map(|r| (r * INSIDE).max(0.01 * tall)) });
                    }
                }
                Some((side, _)) => {
                    if widest < 0.02 * tall {
                        continue;
                    }
                    if widest >= 0.06 * tall {
                        eggs.push(Egg { joint, limb: Some(side), middle, radii: radii.map(|r| (r * INSIDE).max(0.01 * tall)) });
                    }
                    let long = (0..3).max_by(|a, b| radii[*a].total_cmp(&radii[*b])).unwrap_or(1);
                    let thick = (radii.iter().sum::<f32>() - radii[long]) / 2.0;
                    for along in [-0.7, 0.0, 0.7] {
                        let mut spot = middle;
                        spot[long] += along * (radii[long] - thick).max(0.0);
                        balls[side].push(Ball { joint, middle: spot, radius: thick * 0.75, built: Vec::new() });
                    }
                }
                None => {
                    if widest >= 0.06 * tall {
                        eggs.push(Egg { joint, limb: None, middle, radii: radii.map(|r| (r * INSIDE).max(0.01 * tall)) });
                    }
                }
            }
        }
        let mut out = Solids { eggs, balls };
        out.stand(model);
        out
    }

    /// How deep each ball is in each egg when the buddy just stands.
    fn stand(&mut self, model: &Model) {
        let places = model.placed(&model.hold(&Stance::default()));
        let built: Vec<Vec<Vec<f32>>> = self.balls.iter().map(|side| side.iter().map(|ball| self.eggs.iter().map(|egg| self.deep(ball, egg, &places, 0.0)).collect()).collect()).collect();
        for (side, depths) in self.balls.iter_mut().zip(built) {
            for (ball, depths) in side.iter_mut().zip(depths) {
                ball.built = depths;
            }
        }
    }

    /// The same buddy in what it wears: an egg round each hat, pair of glasses
    /// or scarf, where it sits, going along with the place it is worn at.
    pub fn wearing(mut self, model: &Model, worn: &[(Arc<Model>, Put)]) -> Solids {
        let places = model.placed(&model.hold(&Stance::default()));
        let tall = (model.bounds[3] - model.bounds[1]).max(1.0);
        for (thing, put) in worn {
            let (Some(joint), Some(sits)) = (model.nodes.iter().position(|n| n.name == put.place), model.wearing(&places, *put)) else { continue };
            // From the thing's own directions into those of the place it is worn at.
            let way = mul(&back(&places[joint]), &sits);
            let own = thing.places(&Stance::default());
            let mut points: Vec<V3> = Vec::new();
            for (i, node) in thing.nodes.iter().enumerate() {
                for mesh in &node.meshes {
                    for (n, p) in mesh.points.iter().enumerate() {
                        let there = match mesh.pulls.get(n) {
                            None => at(&own[i], *p),
                            Some((joints, weights)) => {
                                let most = (0..4).max_by(|a, b| weights[*a].total_cmp(&weights[*b])).unwrap_or(0);
                                let (joint, skin) = node.skin[usize::from(joints[most])];
                                at(&own[joint], at(&skin, *p))
                            }
                        };
                        points.push(at(&way, there));
                    }
                }
            }
            if points.len() < 12 {
                continue;
            }
            let count = points.len() as f32;
            let middle: V3 = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f32>() / count);
            let radii: V3 = std::array::from_fn(|k| (3.0 * points.iter().map(|p| (p[k] - middle[k]).powi(2)).sum::<f32>() / count).sqrt());
            // What a paw holds is that arm's own.
            let limb = LIMBS.iter().position(|l| put.place == format!("at_hand{}", &l[0][3..]));
            self.eggs.push(Egg { joint, limb, middle, radii: radii.map(|r| (r * INSIDE).max(0.01 * tall)) });
        }
        self.stand(model);
        self
    }

    /// How far inside an egg a ball is, in the model's units; 0 outside.
    fn deep(&self, ball: &Ball, egg: &Egg, places: &[Mat], built: f32) -> f32 {
        let here = at(&mul(&back(&places[egg.joint]), &places[ball.joint]), ball.middle);
        let reach: V3 = std::array::from_fn(|k| egg.radii[k] + ball.radius);
        let far = (0..3).map(|k| ((here[k] - egg.middle[k]) / reach[k]).powi(2)).sum::<f32>().sqrt();
        if far >= 1.0 {
            return 0.0;
        }
        let thin = reach.iter().fold(f32::MAX, |a, b| a.min(*b));
        ((1.0 - far) * thin - built).max(0.0)
    }

    /// A limb's balls with each egg that can be in their way, and how deep each is.
    fn inside<'a>(&'a self, side: usize, places: &'a [Mat]) -> impl Iterator<Item = (f32, &'a Egg)> + 'a {
        self.balls[side].iter().flat_map(move |ball| self.eggs.iter().zip(&ball.built).filter(move |(egg, _)| egg.limb != Some(side)).map(move |(egg, built)| (self.deep(ball, egg, places, *built), egg)))
    }

    /// How deep each limb is in the rest of the body, the deepest ball.
    fn depths(&self, places: &[Mat]) -> [f32; 4] {
        std::array::from_fn(|side| self.inside(side, places).map(|(deep, _)| deep).fold(0.0, f32::max))
    }

    /// The same, with every ball counted: what `settle` makes small.
    fn cost(&self, side: usize, places: &[Mat]) -> f32 {
        self.inside(side, places).map(|(deep, _)| deep * deep).sum()
    }

    /// What is deepest in what, by the joints' names, for a stance: to find out why.
    pub fn deepest(&self, model: &Model, stance: &Stance) -> Option<(f32, &'static str, String)> {
        let places = model.places(stance);
        let mut most: Option<(f32, &'static str, String)> = None;
        for (side, limb) in LIMBS.iter().enumerate() {
            for (deep, egg) in self.inside(side, &places) {
                if deep > most.as_ref().map_or(0.0, |m| m.0) {
                    most = Some((deep, limb[0], model.nodes[egg.joint].name.clone()));
                }
            }
        }
        most
    }

    /// How sharply a paw changes speed or direction anywhere in a move: the most
    /// its place differs from the middle of where it was a frame before and is a
    /// frame after, in the model's units. For telling a twitch from a move.
    pub fn sharpest(&self, model: &Model, clip: Option<(&Moves, &str, f32)>, frames: &[Vec<(&'static str, Move)>]) -> f32 {
        let paws: Vec<Vec<V3>> = frames
            .iter()
            .map(|moves| {
                let places = model.places(&Stance { clip, moves: moves.clone(), ..Stance::default() });
                self.balls.iter().filter_map(|side| side.last()).map(|ball| at(&places[ball.joint], ball.middle)).collect()
            })
            .collect();
        paws.windows(3)
            .flat_map(|w| (0..w[1].len()).map(move |k| (0..3).map(|i| (w[1][k][i] - (w[0][k][i] + w[2][k][i]) / 2.0).powi(2)).sum::<f32>().sqrt()))
            .fold(0.0, f32::max)
    }

    /// `settle`, held more firmly until no paw turns much more sharply than the
    /// move as written does. Returns how deep before and after, how sharp before
    /// and after, and whether it still twitches.
    pub fn calmly(&self, model: &Model, clip: Option<(&Moves, &str, f32)>, frames: &mut Vec<Vec<(&'static str, Move)>>) -> ([f32; 2], [f32; 2], bool) {
        let written = frames.clone();
        let calm = self.sharpest(model, clip, &written);
        let mut out = ([0.0; 2], [calm; 2], false);
        for firm in [1.0, 5.0, 25.0, 125.0] {
            *frames = written.clone();
            let deep = self.settle(model, clip, frames, firm);
            let sharp = self.sharpest(model, clip, frames);
            out = (deep, [calm, sharp], sharp > 1.6 * calm + 0.15);
            if !out.2 {
                break;
            }
        }
        out
    }

    /// How deep each arm goes in a stance.
    pub fn check(&self, model: &Model, stance: &Stance) -> [f32; 4] {
        self.depths(&model.places(stance))
    }

    /// Turns the arms out of the body in every frame of a move: `frames` are the
    /// joints moved on top of `clip`, one list for each frame in order. Returns
    /// how deep the worst frame went before and goes after, in the model's units.
    /// `firm`: 1 as a rule; more holds each frame closer to its neighbours, for a
    /// move that came out twitching (`calmly` does that by itself).
    pub fn settle(&self, model: &Model, clip: Option<(&Moves, &str, f32)>, frames: &mut [Vec<(&'static str, Move)>], firm: f32) -> [f32; 2] {
        let places = |moves: &[(&'static str, Move)]| model.places(&Stance { clip, moves: moves.to_vec(), ..Stance::default() });
        let worst = |frames: &[Vec<(&'static str, Move)>]| frames.iter().flat_map(|f| self.depths(&places(f))).fold(0.0, f32::max);
        let before = worst(frames);
        if before <= 0.0 || self.eggs.is_empty() {
            return [before; 2];
        }
        // For each arm and frame: three turns of the upper arm and the forearm's bend, on top of the move.
        let with = |moves: &[(&'static str, Move)], side: usize, by: [f32; 4]| {
            let mut moves = moves.to_vec();
            moves.push((LIMBS[side][0], Move { turn: [by[0], by[1], by[2]], ..Move::default() }));
            moves.push((LIMBS[side][1], Move { turn: [by[3], 0.0, 0.0], ..Move::default() }));
            moves
        };
        for side in 0..LIMBS.len() {
            // One limb after the other, each with the ones before already turned.
            if frames.iter().all(|f| self.cost(side, &places(f)) <= 0.0) {
                continue;
            }
            let mut turns = vec![[0.0_f32; 4]; frames.len()];
            // Found frame by frame and smoothed, then put right again from the smooth one, less smoothed each time.
            for (round, reach) in [(0, 4_usize), (1, 2), (2, 1), (3, 0), (4, 0), (5, 0)] {
                let smooth = turns.clone();
                let mut by = [0.0_f32; 4];
                for (n, frame) in frames.iter().enumerate() {
                    // As little as it takes, and close to the frame before (or to the smooth one).
                    // In the last rounds: halfway between the frames either side, as they now are.
                    let was = match round {
                        0 => by,
                        1 | 2 => smooth[n],
                        _ => {
                            let (a, b) = (turns[n.saturating_sub(1)], turns[(n + 1).min(frames.len() - 1)]);
                            std::array::from_fn(|k| (a[k] + b[k]) / 2.0)
                        }
                    };
                    let hold = if round < 3 { 0.05 } else { 1.5 * firm };
                    let cost = |by: [f32; 4]| {
                        let clip = self.cost(side, &places(&with(frame, side, by)));
                        let far: f32 = by.iter().map(|v| v * v).sum();
                        let jump: f32 = by.iter().zip(was).map(|(a, b)| (a - b).powi(2)).sum();
                        clip + 0.01 * far + hold * jump
                    };
                    // Let go a little where nothing is in the way any more.
                    by = match round {
                        0 => by.map(|v| v * 0.9),
                        1 | 2 => was,
                        _ => turns[n],
                    };
                    let mut least = cost(by);
                    let mut step = if round < 3 { 0.16 } else { 0.04 };
                    for _ in 0..6 {
                        let mut better = false;
                        for k in 0..4 {
                            for way in [-1.0, 1.0] {
                                let mut tried = by;
                                tried[k] += way * step;
                                let c = cost(tried);
                                if c < least - 1e-6 {
                                    (least, by, better) = (c, tried, true);
                                }
                            }
                        }
                        if !better {
                            step *= 0.5;
                        }
                    }
                    turns[n] = by;
                }
                // Smoothed over time, less each round.
                let rough = turns.clone();
                for (n, turn) in turns.iter_mut().enumerate() {
                    let (from, to) = (n.saturating_sub(reach), (n + reach + 1).min(rough.len()));
                    *turn = std::array::from_fn(|k| rough[from..to].iter().map(|t| t[k]).sum::<f32>() / (to - from) as f32);
                }
            }
            for (frame, by) in frames.iter_mut().zip(&turns) {
                *frame = with(frame, side, *by);
            }
        }
        [before, worst(frames)]
    }
}

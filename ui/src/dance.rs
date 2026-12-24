//! Dance moves made in code, on the joints every buddy shares, so a move
//! works for every kind without new model files. A first try: films of it are
//! made by `examples/dance.rs`; the app does not use it yet.
//!
//! Time is counted in beats of the music. Everything lands on the beat.

use std::f32::consts::{PI, TAU};

use crate::model::{Model, Move, Stance};

/// A part of the routine: its name and how many beats it takes.
pub const PARTS: [(&str, f64); 5] = [("Head bop", 8.0), ("Stomp", 8.0), ("Heel taps", 8.0), ("Goggles", 8.0), ("Spin", 4.0)];

/// How it stands at one moment of a dance.
#[derive(Default)]
pub struct Step {
    pub moves: Vec<(&'static str, Move)>,
    /// Turned on top of how it faces, radians.
    pub turn: f32,
}

#[derive(Default)]
struct Pose(Vec<(&'static str, Move)>);

impl Pose {
    fn joint(&mut self, name: &'static str) -> &mut Move {
        let at = self.0.iter().position(|(n, _)| *n == name).unwrap_or_else(|| {
            self.0.push((name, Move::default()));
            self.0.len() - 1
        });
        &mut self.0[at].1
    }
    /// Nods (positive: forward and down), turns and tilts.
    fn turn(&mut self, name: &'static str, x: f32, y: f32, z: f32) {
        let m = self.joint(name);
        m.turn = [m.turn[0] + x, m.turn[1] + y, m.turn[2] + z];
    }
}

fn smooth(f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

/// The part playing at `beats`, and how far into it. The routine goes round.
pub fn part(beats: f64) -> (usize, f32) {
    let mut left = beats.max(0.0) % PARTS.iter().map(|p| p.1).sum::<f64>();
    for (i, (_, long)) in PARTS.iter().enumerate() {
        if left < *long {
            return (i, left as f32);
        }
        left -= long;
    }
    (0, 0.0)
}

/// How one buddy gets its paws over its eyes: how far the arms go up, out and
/// bend, how much longer they get (cartoon reach) and how far the head ducks.
#[derive(Clone, Copy, Debug, Default)]
struct Reach {
    raise: f32,
    inward: f32,
    bend: f32,
    long: f32,
    duck: f32,
}

/// One buddy's way of dancing: the reach is worked out from its shape, once.
pub struct Dancer<'a> {
    model: &'a Model,
    reach: Reach,
}

impl<'a> Dancer<'a> {
    pub fn new(model: &'a Model) -> Self {
        Dancer { model, reach: reach(model) }
    }

    /// Where it is in the routine after `beats` beats.
    pub fn step(&self, beats: f64) -> Step {
        step(self.model, self.reach, beats)
    }
}

/// Tries the arm every which way and keeps what lands the paw just in front of
/// the eye, seen from the front and from the side.
fn reach(model: &Model) -> Reach {
    let four = model.has("neck");
    // The dance as it stands while the paws are up, with both arms straight.
    let base = pose(GOGGLES, 4.5, four, Reach::default()).moves;
    let head = if four { "neck" } else { "head" };
    let steps = |from: f32, by: f32, count: i32| (0..count).map(move |i| from + by * i as f32);
    let mut best = (f32::MAX, Reach::default());
    for duck in steps(-0.8, 0.4, 5) {
        for raise in steps(1.0, 0.2, 9) {
            for inward in steps(-0.3, 0.2, 6) {
                for bend in steps(0.0, 0.3, 5) {
                    for long in steps(0.0, 0.2, 5) {
                        let try_one = Reach { raise, inward, bend, long, duck };
                        let mut moves = base.clone();
                        moves.retain(|(name, _)| !matches!(*name, "arm_l" | "arm_l_2"));
                        moves.push(("arm_l", Move { turn: [-raise, 0.0, -inward], stretch: [1.0, 1.0 + long, 1.0], lift: 0.0 }));
                        moves.push(("arm_l_2", Move { turn: [-bend, 0.0, 0.0], ..Move::default() }));
                        moves.push((head, Move { turn: [duck, 0.0, 0.0], ..Move::default() }));
                        let seen = |yaw: f32| {
                            let stance = Stance { yaw, moves: moves.clone(), ..Stance::default() };
                            Some((model.spot("at_hand_l", &stance)?, model.spot("eye_l", &stance)?))
                        };
                        let (Some((hand, eye)), Some((hand_side, eye_side))) = (seen(0.0), seen(PI / 2.0)) else { return Reach::default() };
                        let off = (hand[0] - eye[0]).hypot(hand[1] - eye[1]) + (hand_side[0] - eye_side[0] - 2.0).abs();
                        let cost = off + 1.5 * long + 0.5 * duck.abs();
                        if cost < best.0 {
                            best = (cost, try_one);
                        }
                    }
                }
            }
        }
    }
    best.1
}

/// The part with the paws over the eyes.
const GOGGLES: usize = 3;

fn step(model: &Model, reach: Reach, beats: f64) -> Step {
    // On four legs it gets up on its hind ones to dance.
    let four = model.has("neck");
    let (now, t) = part(beats);
    // A part flows out of the one before over half a beat.
    let into = smooth(t / 0.5);
    // Which way it already looks, to turn further that way for the legs to show.
    let looks = if model.turn < 0.0 { -1.0 } else { 1.0 };
    let mut step = pose(now, t, four, reach);
    if into < 1.0 {
        let before = (now + PARTS.len() - 1) % PARTS.len();
        let old = pose(before, PARTS[before].1 as f32 + t, four, reach);
        let mut out = Pose::default();
        for (from, weight) in [(&old, 1.0 - into), (&step, into)] {
            for (name, m) in &from.moves {
                let to = out.joint(name);
                for i in 0..3 {
                    to.turn[i] += m.turn[i] * weight;
                    to.stretch[i] += (m.stretch[i] - 1.0) * weight;
                }
                to.lift += m.lift * weight;
            }
        }
        step.moves = out.0;
        step.turn = step.turn * into + old.turn % TAU * (1.0 - into);
    }
    let side_on = |part: usize| if part == 2 { 0.55 } else { 0.0 };
    let before = (now + PARTS.len() - 1) % PARTS.len();
    step.turn += looks * (side_on(now) * into + side_on(before) * (1.0 - into));
    step
}

fn pose(part: usize, t: f32, four: bool, reach: Reach) -> Step {
    let mut p = Pose::default();
    let mut turn = 0.0;
    let beat = t.floor() as i32;
    let phase = t.fract();
    // 1 on the beat, falling away fast: the hit.
    let hit = (1.0 - phase).powi(3).max(smooth((phase - 0.8) / 0.2));
    // 0 on the beat, 1 between two.
    let up = (phase * PI).sin();
    // Swings from one side to the other, a beat each way.
    let swing = (t * PI).cos();
    let side = if beat % 2 == 0 { 1.0 } else { -1.0 };
    // How far up on its hind legs.
    let rear: f32 = match part {
        0 => 0.0,
        1 => 0.12,
        2 | 3 => 0.85,
        _ => 0.6,
    };
    let rear = if four { rear } else { 0.0 };
    let mut lift = 0.0;
    match part {
        // Head bop: the chin drops on every beat and the body gives a little.
        0 => {
            p.turn("head", 0.34 * hit - 0.08, 0.0, 0.14 * swing);
            if four {
                p.turn("neck", 0.14 * hit, 0.0, 0.0);
            }
            p.turn("body", 0.0, 0.0, 0.05 * swing);
            for ear in ["ear_l", "ear_r"] {
                p.turn(ear, 0.3 * hit, 0.0, 0.0);
            }
            p.turn("tail", 0.0, 0.3 * swing, 0.0);
            p.joint("body").stretch = [1.0 + 0.05 * hit, 1.0 - 0.07 * hit, 1.0 + 0.05 * hit];
            // Every other beat one front paw taps.
            let (arm, fore) = if beat % 2 == 0 { ("arm_l", "arm_l_2") } else { ("arm_r", "arm_r_2") };
            p.turn(arm, -0.5 * up, 0.0, 0.0);
            p.turn(fore, 0.7 * up, 0.0, 0.0);
        }
        // Stomp: a knee up between beats, slammed down on the next.
        1 => {
            let (arm, fore, leg, other) = if beat % 2 == 0 { ("arm_l", "arm_l_2", "leg_r", "arm_r") } else { ("arm_r", "arm_r_2", "leg_l", "arm_l") };
            let high = (phase * PI).sin().powf(0.6);
            p.turn(arm, -1.25 * high, 0.0, 0.25 * side * high);
            p.turn(fore, 1.3 * high, 0.0, 0.0);
            p.turn(leg, -0.35 * high, 0.0, 0.0);
            p.turn(other, 0.2 * high, 0.0, 0.0);
            p.turn("body", 0.0, 0.0, -0.13 * side * high);
            p.turn("head", 0.3 * hit, 0.0, 0.18 * side * high);
            p.turn("tail", -0.4 * hit, 0.25 * swing, 0.0);
            lift = 1.3 * high - 0.7 * hit;
            p.joint("body").stretch = [1.0 + 0.09 * hit, 1.0 - 0.12 * hit, 1.0 + 0.09 * hit];
        }
        // Heel taps: one heel out in front on each beat, both arms swinging together.
        2 => {
            let (leg, shin, stand) = if beat % 2 == 0 { ("leg_l", "leg_l_2", "leg_r") } else { ("leg_r", "leg_r_2", "leg_l") };
            // Out on the beat, pulled back before the next.
            let out = smooth(1.0 - (phase - 0.15).abs() / 0.6);
            p.turn(leg, -1.25 * out, 0.0, 0.42 * side * out);
            p.turn(shin, 0.15 * out, 0.0, 0.0);
            p.turn(stand, 0.12 * out, 0.0, 0.0);
            // Back behind, then through to the front.
            let arms = -0.35 - 0.95 * swing * side.abs();
            p.turn("arm_l", arms, 0.0, 0.3);
            p.turn("arm_r", arms, 0.0, -0.3);
            p.turn("arm_l_2", -0.5, 0.0, 0.0);
            p.turn("arm_r_2", -0.5, 0.0, 0.0);
            p.turn("body", 0.16 * up - 0.08, 0.1 * swing, 0.08 * side * out);
            p.turn("head", 0.22 * hit, -0.12 * swing, -0.1 * side * out);
            p.turn("tail", 0.0, 0.45 * swing, 0.0);
            lift = 1.4 * up;
        }
        // Goggles: heels still going, both paws round the eyes.
        3 => {
            let (leg, shin) = if beat % 2 == 0 { ("leg_l", "leg_l_2") } else { ("leg_r", "leg_r_2") };
            let out = smooth(1.0 - (phase - 0.15).abs() / 0.6);
            p.turn(leg, -1.05 * out, 0.0, 0.45 * side * out);
            p.turn(shin, 0.15 * out, 0.0, 0.0);
            let lifted = smooth(t / 0.8);
            for (arm, fore, s) in [("arm_l", "arm_l_2", 1.0), ("arm_r", "arm_r_2", -1.0)] {
                p.turn(arm, -reach.raise * lifted, 0.0, -reach.inward * s * lifted);
                p.turn(fore, -reach.bend * lifted, 0.0, 0.0);
                p.joint(arm).stretch[1] = 1.0 + reach.long * lifted;
            }
            p.turn(if four { "neck" } else { "head" }, reach.duck * lifted, 0.0, 0.0);
            // Peeking side to side behind them.
            p.turn("head", 0.2 + 0.1 * hit, 0.3 * (t * PI / 2.0).sin(), 0.16 * (t * PI / 2.0).sin());
            p.turn("body", 0.1 * up - 0.05, 0.22 * (t * PI / 2.0).sin(), 0.06 * side * out);
            p.turn("tail", 0.0, 0.5 * swing, 0.0);
            lift = 1.3 * up;
        }
        // Spin: crouch, jump right round, land it.
        _ => {
            let crouch = (1.0 - (t - 0.6).abs() / 0.6).max(0.0);
            let air = ((t - 1.0) / 2.0).clamp(0.0, 1.0);
            let land = (1.0 - (t - 3.15).abs() / 0.35).max(0.0);
            turn = smooth(air) * TAU;
            let fly = (air * PI).sin();
            lift = -1.2 * (crouch + land);
            p.joint("root").lift = 5.0 * fly;
            let squash = 0.16 * (crouch + land) - 0.06 * fly;
            p.joint("body").stretch = [1.0 + squash * 0.7, 1.0 - squash, 1.0 + squash * 0.7];
            // Arms flung wide in the air, one paw up to finish.
            let done = smooth((t - 3.0) / 0.3);
            p.turn("arm_l", -0.5 * fly - 2.3 * done, 0.0, 1.3 * fly + 0.5 * done);
            p.turn("arm_r", -0.5 * fly + 0.2 * done, 0.0, -1.3 * fly - 0.5 * done);
            p.turn("leg_l", -0.5 * fly, 0.0, 0.3 * fly);
            p.turn("leg_r", 0.4 * fly, 0.0, -0.3 * fly);
            p.turn("head", 0.25 * crouch - 0.2 * fly - 0.15 * done, 0.0, 0.25 * done);
            p.turn("tail", -0.7 * fly, 0.0, 0.0);
        }
    }
    if rear > 0.0 {
        // The front comes up and the hind feet stay where they are.
        p.turn("body", -rear, 0.0, 0.0);
        for leg in ["leg_l", "leg_r"] {
            p.turn(leg, rear, 0.0, 0.0);
        }
        p.turn("neck", 0.45 * rear, 0.0, 0.0);
        p.turn("head", 0.4 * rear, 0.0, 0.0);
        lift += 4.8 * rear.sin();
    }
    p.joint("body").lift += lift;
    Step { moves: p.0, turn }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_routine_goes_round() {
        let long: f64 = PARTS.iter().map(|p| p.1).sum();
        assert_eq!(part(0.0).0, 0);
        assert_eq!(part(long - 0.01).0, PARTS.len() - 1);
        assert_eq!(part(long + 8.0).0, 1);
    }
}

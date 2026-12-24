//! A film of emote ideas, made in code on the joints every buddy shares, as raw
//! RGBA frames on standard out. A sketch to look at, not used by the app:
//! `cargo run --release -p banada-ui --example emotes -- <emote> <pixels> <name:age>...`

use std::f32::consts::{PI, TAU};
use std::io::Write;

use banada_core::buddy::{Species, Stage};
use banada_ui::{
    living,
    model::{solid::Solids, Model, Move, Paint, Stance},
    model_files,
};

const RATE: f64 = 60.0;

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
    fn turn(&mut self, name: &'static str, x: f32, y: f32, z: f32) {
        let m = self.joint(name);
        m.turn = [m.turn[0] + x, m.turn[1] + y, m.turn[2] + z];
    }
    fn squash(&mut self, by: f32) {
        self.joint("body").stretch = [1.0 + by * 0.7, 1.0 - by, 1.0 + by * 0.7];
    }
}

fn smooth(f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

/// 0, up to 1 between `from` and `full`, held, and back to 0 between `hold` and `gone`.
fn held(t: f32, from: f32, full: f32, hold: f32, gone: f32) -> f32 {
    smooth((t - from) / (full - from)) * (1.0 - smooth((t - hold) / (gone - hold)))
}

/// One hop starting at `from`, `long` seconds: (crouch, height in the air).
fn hop(t: f32, from: f32, long: f32) -> (f32, f32) {
    let f = (t - from) / long;
    if !(0.0..=1.0).contains(&f) {
        return (0.0, 0.0);
    }
    let crouch = (1.0 - (f - 0.12).abs() / 0.12).max(0.0) + (1.0 - (f - 0.92).abs() / 0.08).max(0.0);
    let air = ((f - 0.2) / 0.65).clamp(0.0, 1.0);
    (crouch, (air * PI).sin())
}

/// How long each emote runs, in seconds.
fn long(emote: &str) -> f32 {
    match emote {
        "pump" => 2.6,
        "hop" => 2.2,
        "shrug" => 2.4,
        "flop" => 3.4,
        "bow" => 3.6,
        "hide" => 3.2,
        "ell" => 5.2,
        "wipe" => 5.4,
        "groove" => 6.2,
        "vibe" => 6.4,
        "elbows" => 5.6,
        "taste" => 6.2,
        _ => 2.0,
    }
}

fn pose(emote: &str, t: f32, four: bool, reach: &[[f32; 4]; 2]) -> (Vec<(&'static str, Move)>, f32) {
    let mut p = Pose::default();
    let mut turn = 0.0;
    match emote {
        // Fist pump: a wind-up, a jump with one paw punched up, two small pumps.
        // On four legs: the front comes up off the ground with it.
        "pump" => {
            let wind = held(t, 0.0, 0.25, 0.3, 0.45);
            let (crouch, air) = hop(t, 0.25, 0.75);
            let up = held(t, 0.4, 0.55, 1.9, 2.3);
            let pumps = if (0.95..1.9).contains(&t) { ((t - 0.95) * TAU / 0.45).sin().max(0.0) } else { 0.0 };
            p.joint("root").lift = 4.0 * air;
            p.squash(0.14 * (crouch + wind) - 0.07 * air);
            if four {
                let rear = 0.7 * up;
                p.turn("body", -rear, 0.0, 0.0);
                p.turn("leg_l", rear, 0.0, 0.0);
                p.turn("leg_r", rear, 0.0, 0.0);
                p.turn("neck", 0.4 * rear, 0.0, 0.0);
                p.joint("body").lift = 4.8 * rear.sin();
                p.turn("arm_l", -1.2 * up - 0.5 * pumps, 0.0, 0.0);
                p.turn("arm_r", 0.3 * up, 0.0, 0.0);
            } else {
                p.turn("arm_l", 0.5 * wind - 2.7 * up + 0.5 * pumps, 0.0, 0.25 * up);
                p.turn("arm_l_2", -1.1 * wind - 0.9 * pumps, 0.0, 0.0);
                p.turn("arm_r", 0.4 * up, 0.0, -0.3 * up);
                p.turn("arm_r_2", -0.9 * up, 0.0, 0.0);
                p.turn("body", 0.0, 0.0, -0.08 * up);
            }
            p.turn("head", 0.2 * wind - 0.3 * up, 0.0, 0.1 * up);
            p.turn("tail", -0.5 * up, 0.5 * (t * 14.0).sin() * up, 0.0);
            p.joint("body").lift -= 1.0 * (crouch + wind);
        }
        // Excited hop: three quick little hops, tail and ears going.
        "hop" => {
            let mut lift = 0.0;
            let mut low = 0.0;
            for (i, from) in [0.15, 0.7, 1.25].iter().enumerate() {
                let (crouch, air) = hop(t, *from, 0.55);
                lift += air * (2.4 + 0.7 * i as f32);
                low += crouch;
            }
            let on = held(t, 0.1, 0.3, 1.8, 2.1);
            p.joint("root").lift = lift;
            p.squash(0.13 * low - 0.02 * lift);
            p.joint("body").lift = -0.9 * low;
            p.turn("tail", -0.4 * on, 0.7 * (t * 20.0).sin() * on, 0.0);
            p.turn("head", -0.18 * on, 0.0, 0.12 * (t * TAU / 0.55).sin() * on);
            for ear in ["ear_l", "ear_r"] {
                p.turn(ear, 0.25 * low - 0.06 * lift, 0.0, 0.0);
            }
            if four {
                p.turn("arm_l", -0.25 * lift, 0.0, 0.0);
                p.turn("arm_r", -0.25 * lift, 0.0, 0.0);
                p.turn("leg_l", 0.2 * lift, 0.0, 0.0);
                p.turn("leg_r", 0.2 * lift, 0.0, 0.0);
            } else {
                p.turn("arm_l", -0.5 * lift, 0.0, 0.5 * on);
                p.turn("arm_r", -0.5 * lift, 0.0, -0.5 * on);
            }
        }
        // Shrug: shoulders and paws up, head to one side, a beat, and down.
        "shrug" => {
            let up = held(t, 0.2, 0.5, 1.5, 1.9);
            p.joint("body").stretch = [1.0 - 0.03 * up, 1.0 + 0.06 * up, 1.0 - 0.03 * up];
            p.turn("head", -0.1 * up, 0.0, 0.3 * up);
            if four {
                p.turn("neck", -0.15 * up, 0.0, 0.0);
                p.turn("ear_l", 0.4 * up, 0.0, 0.0);
                p.turn("ear_r", 0.4 * up, 0.0, 0.0);
                p.turn("tail", 0.3 * up, 0.0, 0.0);
            } else {
                for (arm, fore, s) in [("arm_l", "arm_l_2", 1.0), ("arm_r", "arm_r_2", -1.0)] {
                    p.turn(arm, -0.35 * up, 0.0, 0.85 * s * up);
                    p.turn(fore, -1.5 * up, 0.0, 0.0);
                }
            }
        }
        // Flop: a wobble, flat as a pancake, a twitch, and it pops back up.
        "flop" => {
            let wobble = held(t, 0.0, 0.2, 0.5, 0.7);
            let flat = held(t, 0.55, 0.8, 2.5, 2.75);
            let pop = held(t, 2.6, 2.8, 2.85, 3.2);
            let twitch = if (1.5..1.8).contains(&t) { ((t - 1.5) * TAU / 0.15).sin() } else { 0.0 };
            p.turn("body", 0.0, 0.0, 0.15 * (t * 22.0).sin() * wobble);
            let s = 0.62 * flat - 0.12 * pop;
            p.joint("body").stretch = [1.0 + s * 0.9, 1.0 - s, 1.0 + s * 0.9];
            p.joint("body").lift = -3.2 * flat;
            p.turn("head", 0.55 * flat, 0.0, 0.2 * flat);
            p.turn("tail", 0.5 * flat + 0.4 * twitch, 0.0, 0.0);
            for ear in ["ear_l", "ear_r"] {
                p.turn(ear, 0.5 * flat, 0.0, 0.0);
            }
            if four {
                p.turn("neck", 0.5 * flat, 0.0, 0.0);
                p.turn("arm_l", -1.2 * flat, 0.0, 0.3 * flat);
                p.turn("arm_r", -1.2 * flat, 0.0, -0.3 * flat);
                p.turn("leg_l", 1.2 * flat, 0.0, 0.3 * flat);
                p.turn("leg_r", 1.2 * flat, 0.0, -0.3 * flat);
            } else {
                p.turn("arm_l", 0.0, 0.0, 1.3 * flat);
                p.turn("arm_r", 0.0, 0.0, -1.3 * flat);
                p.turn("leg_l", 0.0, 0.0, 0.6 * flat);
                p.turn("leg_r", 0.0, 0.0, -0.6 * flat);
            }
            p.joint("root").lift = 2.0 * pop;
        }
        // Spin and bow: a jump right round, then a deep bow with one arm swept out.
        "bow" => {
            let (crouch, _) = hop(t, 0.0, 1.5);
            let air = ((t - 0.3) / 0.9).clamp(0.0, 1.0);
            let fly = (air * PI).sin();
            turn = smooth(air) * TAU;
            p.joint("root").lift = 4.5 * fly;
            p.squash(0.15 * crouch - 0.06 * fly);
            let bow = held(t, 1.6, 2.0, 2.9, 3.3);
            p.turn("arm_l", -0.5 * fly, 0.0, 1.2 * fly + 1.1 * bow);
            p.turn("arm_r", -0.5 * fly - 0.9 * bow, 0.0, -1.2 * fly);
            p.turn("tail", -0.6 * fly - 0.5 * bow, 0.0, 0.0);
            if four {
                // Front down, tail end up.
                p.turn("body", 0.38 * bow, 0.0, 0.0);
                p.turn("leg_l", -0.38 * bow, 0.0, 0.0);
                p.turn("leg_r", -0.38 * bow, 0.0, 0.0);
                p.turn("neck", 0.3 * bow, 0.0, 0.0);
                p.turn("arm_l", -0.6 * bow, 0.0, -1.1 * bow);
                p.turn("arm_r", 0.3 * bow, 0.0, 0.0);
            } else {
                p.turn("body", 0.75 * bow, 0.0, 0.0);
                p.turn("leg_l", -0.75 * bow, 0.0, 0.0);
                p.turn("leg_r", -0.75 * bow, 0.0, 0.0);
                p.turn("arm_r_2", -1.2 * bow, 0.0, 0.0);
            }
            p.turn("head", 0.3 * bow - 0.2 * fly, 0.0, 0.0);
        }
        // Can't look: head down and turned away, paws up in front, one peek.
        "hide" => {
            let down = held(t, 0.1, 0.45, 2.5, 2.9);
            let peek = held(t, 1.4, 1.6, 1.9, 2.1);
            p.turn("head", 0.5 * down - 0.3 * peek, 0.5 * down - 0.4 * peek, 0.0);
            p.squash(0.08 * down);
            p.turn("tail", 0.5 * down, 0.0, 0.0);
            for ear in ["ear_l", "ear_r"] {
                p.turn(ear, 0.5 * down - 0.4 * peek, 0.0, 0.0);
            }
            if four {
                p.turn("neck", 0.5 * down - 0.2 * peek, 0.0, 0.0);
                p.turn("arm_l", -1.0 * down, 0.0, -0.3 * down);
            } else {
                for (arm, fore, s) in [("arm_l", "arm_l_2", 1.0), ("arm_r", "arm_r_2", -1.0)] {
                    p.turn(arm, -2.0 * down + 0.5 * peek * (s + 1.0) / 2.0, 0.0, -0.45 * s * down);
                    p.turn(fore, -0.9 * down, 0.0, 0.0);
                }
                p.joint("body").lift = -0.8 * down;
            }
        }
        // The taunt: one paw held to the forehead, hopping from foot to foot with
        // the free leg kicked out to the side, leaning away from each kick.
        "ell" => {
            let on = held(t, 0.0, 0.35, 4.8, 5.2);
            let beats = (t - 0.3).max(0.0) * 140.0 / 60.0;
            let beat = beats.floor() as i32;
            let phase = beats.fract();
            let side = if beat % 2 == 0 { 1.0 } else { -1.0 };
            let out = smooth(1.0 - (phase - 0.45).abs() / 0.5) * on;
            let up = (phase * PI).sin() * on;
            let lean = (beats * PI).cos() * on;
            p.joint("root").lift = 2.2 * up;
            p.squash(0.1 * (1.0 - up) * on - 0.03);
            let (kick, shin) = if side > 0.0 { ("leg_l", "leg_l_2") } else { ("leg_r", "leg_r_2") };
            p.turn(kick, -0.25 * out, 0.0, 1.05 * side * out);
            p.turn(shin, 0.5 * out, 0.0, 0.0);
            p.turn("body", 0.0, 0.0, -0.2 * lean);
            p.turn("tail", 0.0, 0.5 * lean, 0.0);
            // The paw at the forehead stays put; the other arm swings loose.
            let reach = reach[0];
            p.turn("arm_l", -reach[0] * on, 0.0, -reach[1] * on);
            p.turn("arm_l_2", -reach[2] * on, 0.0, 0.0);
            p.joint("arm_l").stretch[1] = 1.0 + reach[3] * on;
            p.turn("arm_r", 0.3 * lean, 0.0, -0.55 * on - 0.25 * up);
            p.turn("arm_r_2", -0.5 * on, 0.0, 0.0);
            if four {
                let rear = 0.85 * on;
                p.turn("body", -rear, 0.0, 0.0);
                p.turn("leg_l", rear, 0.0, 0.0);
                p.turn("leg_r", rear, 0.0, 0.0);
                p.turn("neck", 0.45 * rear, 0.0, 0.0);
                p.turn("head", 0.4 * rear, 0.0, 0.0);
                p.joint("body").lift = 4.8 * rear.sin();
            }
        }
        // The smooth one: knees soft, leaning back a little, one forearm held level
        // in front and swept side to side as if wiping a table, then the other.
        "wipe" => {
            let on = held(t, 0.0, 0.4, 5.0, 5.4);
            let beats = (t - 0.3).max(0.0) * 100.0 / 60.0;
            let sway = (beats * PI).cos();
            let bob = (beats * TAU).cos() * 0.5 + 0.5;
            // Which arm is out front: it changes every four beats.
            let turn_of = (beats / 4.0).fract();
            let left = (beats / 4.0).floor() as i32 % 2 == 0;
            let out = smooth(turn_of / 0.15) * (1.0 - smooth((turn_of - 0.85) / 0.15)) * on;
            let (front, fore, back, back_fore, s) = if left { ("arm_l", "arm_l_2", "arm_r", "arm_r_2", 1.0) } else { ("arm_r", "arm_r_2", "arm_l", "arm_l_2", -1.0) };
            // From the inner end of the sweep to the outer one and back.
            let f = 0.5 + 0.5 * sway * s;
            let at = |i: usize| reach[0][i] * (1.0 - f) + reach[1][i] * f;
            p.turn(front, -at(0) * out, 0.0, -at(1) * s * out);
            p.turn(fore, -at(2) * out, 0.0, 0.0);
            p.joint(front).stretch[1] = 1.0 + at(3) * out;
            p.turn(back, 0.25 * on, 0.0, 0.3 * s * on * -1.0);
            p.turn(back_fore, -0.4 * on, 0.0, 0.0);
            p.joint("body").lift = -1.1 * on - 0.5 * bob * on;
            p.squash(0.07 * on + 0.04 * bob * on);
            p.turn("body", -0.1 * on, 0.16 * sway * on, 0.07 * sway * on);
            p.turn("head", 0.12 * bob * on, 0.0, 0.0);
            p.turn("leg_l", -0.12 * on, 0.0, 0.12 * on);
            p.turn("leg_r", -0.12 * on, 0.0, -0.12 * on);
            p.turn("tail", 0.0, 0.5 * sway * on, 0.0);
            if four {
                let rear = 0.8 * on;
                p.turn("body", -rear, 0.0, 0.0);
                p.turn("leg_l", rear, 0.0, 0.0);
                p.turn("leg_r", rear, 0.0, 0.0);
                p.turn("neck", 0.45 * rear, 0.0, 0.0);
                p.turn("head", 0.4 * rear, 0.0, 0.0);
                p.joint("body").lift += 4.8 * rear.sin();
            }
        }
        // The bouncy one: knees wide and soft, elbows out and swinging, a bounce on
        // every beat, and every other bar one arm thrown up high.
        "groove" => {
            let on = held(t, 0.0, 0.35, 5.8, 6.2);
            let beats = (t - 0.3).max(0.0) * 124.0 / 60.0;
            let phase = beats.fract();
            let bob = (1.0 - phase).powi(2);
            let sway = (beats * PI).cos();
            let bar = (beats / 4.0).fract() * 4.0;
            let throw = smooth((bar - 1.6) / 0.4) * (1.0 - smooth((bar - 3.2) / 0.5)) * on;
            let left = (beats / 4.0).floor() as i32 % 2 == 0;
            p.joint("body").lift = (-0.9 - 0.9 * bob) * on;
            p.squash(0.05 * on + 0.07 * bob * on);
            p.turn("body", 0.0, 0.18 * sway * on, 0.1 * sway * on);
            p.turn("head", 0.14 * bob * on, 0.0, -0.1 * sway * on);
            for (leg, shin, s) in [("leg_l", "leg_l_2", 1.0), ("leg_r", "leg_r_2", -1.0)] {
                let step = (sway * s).max(0.0);
                p.turn(leg, -0.2 * on - 0.25 * step * on, 0.0, (0.3 + 0.2 * step) * s * on);
                p.turn(shin, (0.3 + 0.3 * bob) * on, 0.0, 0.0);
            }
            for (arm, fore, s, up) in [("arm_l", "arm_l_2", 1.0, left), ("arm_r", "arm_r_2", -1.0, !left)] {
                let high = if up { throw } else { 0.0 };
                let swing = 0.45 * sway * s;
                p.turn(arm, (-0.3 + swing) * on * (1.0 - high) - 2.5 * high, 0.0, (0.75 * on * (1.0 - high) + 0.55 * high) * s);
                p.turn(fore, (-1.2 - 0.3 * bob) * on * (1.0 - high) - 0.15 * high, 0.0, 0.0);
            }
            p.turn("tail", 0.0, 0.6 * sway * on, 0.0);
        }
        // The cool one: an easy step to each side, arms low and opening out, one
        // paw coming up to the chest, shoulders rolling.
        "vibe" => {
            let on = held(t, 0.0, 0.4, 6.0, 6.4);
            let beats = (t - 0.3).max(0.0) * 104.0 / 60.0;
            // Out to a side over a beat, back in over the next; sides take turns.
            let two = (beats / 2.0).fract() * 2.0;
            let side = if (beats / 2.0).floor() as i32 % 2 == 0 { 1.0 } else { -1.0 };
            let out = (smooth(two / 0.7) * (1.0 - smooth((two - 1.1) / 0.8))) * on;
            let roll = (beats * PI).sin();
            p.joint("body").lift = (-0.6 - 0.5 * out) * on;
            p.turn("body", -0.06 * on, 0.2 * side * out + 0.08 * roll * on, -0.12 * side * out);
            p.turn("head", 0.08 * on, -0.18 * side * out, 0.12 * side * out);
            let (step, shin) = if side > 0.0 { ("leg_l", "leg_l_2") } else { ("leg_r", "leg_r_2") };
            p.turn(step, 0.0, 0.0, 0.6 * side * out);
            p.turn(shin, 0.15 * out, 0.0, 0.0);
            // The arm on the stepping side opens out low; the other comes up to the chest.
            let (open, open_fore, held_arm, held_fore) = if side > 0.0 { ("arm_l", "arm_l_2", "arm_r", "arm_r_2") } else { ("arm_r", "arm_r_2", "arm_l", "arm_l_2") };
            p.turn(open, -0.25 * on, 0.0, (0.35 * on + 0.75 * out) * side);
            p.turn(open_fore, -0.35 * on, 0.0, 0.0);
            p.turn(held_arm, -0.3 * on - 0.75 * out, 0.0, 0.3 * on * -side);
            p.turn(held_fore, -0.5 * on - 1.3 * out, 0.0, 0.0);
            p.turn("tail", 0.0, 0.5 * side * out, 0.0);
        }
        // The one that is all elbows: both forearms up together in front of the
        // face, feet wide, the hips and elbows going round.
        "elbows" => {
            let on = held(t, 0.0, 0.4, 5.2, 5.6);
            let beats = (t - 0.3).max(0.0) * 112.0 / 60.0;
            let round = beats * PI;
            let (sway, dip) = (round.cos(), round.sin());
            let bob = (beats * TAU).cos() * 0.5 + 0.5;
            p.joint("body").lift = (-1.2 - 0.5 * bob) * on;
            p.squash(0.06 * on);
            p.turn("body", 0.08 * dip * on, 0.12 * sway * on, 0.16 * sway * on);
            p.turn("head", 0.0, 0.0, -0.1 * sway * on);
            for (leg, shin, s) in [("leg_l", "leg_l_2", 1.0), ("leg_r", "leg_r_2", -1.0)] {
                p.turn(leg, -0.15 * on, 0.0, 0.42 * s * on);
                p.turn(shin, 0.35 * on, 0.0, 0.0);
            }
            let r = reach[0];
            for (arm, fore, s) in [("arm_l", "arm_l_2", 1.0), ("arm_r", "arm_r_2", -1.0)] {
                p.turn(arm, (-r[0] + 0.14 * dip) * on, 0.0, (-r[1] + 0.1 * sway * s) * s * on);
                p.turn(fore, -r[2] * on, 0.0, 0.0);
                p.joint(arm).stretch[1] = 1.0 + r[3] * on;
            }
            p.turn("tail", 0.0, 0.6 * sway * on, 0.0);
        }
        // The showy one, a little routine: a knee up with the arms out, both arms
        // overhead with a sway, a wide sweep, a turn to the side, and a paw at the chin.
        "taste" => {
            let knee = held(t, 0.0, 0.3, 0.8, 1.1);
            let over = held(t, 1.0, 1.3, 2.1, 2.4);
            let wide = held(t, 2.3, 2.6, 3.0, 3.3);
            let side = held(t, 3.2, 3.5, 4.1, 4.4);
            let chin = held(t, 4.3, 4.6, 5.5, 5.9);
            let sway = (t * TAU / 0.55).sin();
            turn = 0.9 * side + 0.6 * chin;
            let (_, air) = hop(t, 0.1, 0.6);
            p.joint("root").lift = 1.6 * air;
            p.joint("body").lift = -1.6 * chin - 0.5 * side;
            p.squash(0.1 * chin);
            p.turn("body", 0.1 * side, 0.0, 0.14 * sway * over + 0.15 * wide - 0.1 * chin);
            p.turn("head", -0.15 * over + 0.1 * chin, -0.3 * side - 0.3 * chin, -0.1 * sway * over + 0.2 * chin);
            p.turn("leg_r", -1.0 * knee, 0.0, 0.0);
            p.turn("leg_r_2", 1.1 * knee, 0.0, 0.0);
            p.turn("leg_l", -0.3 * chin, 0.0, 0.25 * wide);
            p.turn("leg_l_2", 0.5 * chin, 0.0, 0.0);
            let c = reach[0];
            p.turn("arm_l", -0.3 * knee - 2.6 * over - 0.2 * wide - 1.4 * side - c[0] * chin, 0.0, 1.1 * knee + 0.25 * over + 1.3 * wide - c[1] * chin);
            p.turn("arm_l_2", -0.4 * over - c[2] * chin, 0.0, 0.0);
            p.joint("arm_l").stretch[1] = 1.0 + c[3] * chin;
            p.turn("arm_r", -0.3 * knee - 2.6 * over - 0.2 * wide - 1.1 * side - 0.4 * chin, 0.0, -1.1 * knee - 0.25 * over - 1.3 * wide + 0.2 * chin);
            p.turn("arm_r_2", -0.4 * over - 0.5 * side - 1.4 * chin, 0.0, 0.0);
            p.turn("tail", -0.4 * over, 0.5 * sway * (over + wide), 0.0);
        }
        _ => {}
    }
    if four && matches!(emote, "groove" | "vibe" | "elbows" | "taste") {
        // On four legs it gets up on its hind ones for these.
        let rear = 0.85 * held(t, 0.0, 0.35, long(emote) - 0.4, long(emote));
        p.turn("body", -rear, 0.0, 0.0);
        p.turn("leg_l", rear, 0.0, 0.0);
        p.turn("leg_r", rear, 0.0, 0.0);
        p.turn("neck", 0.45 * rear, 0.0, 0.0);
        p.turn("head", 0.4 * rear, 0.0, 0.0);
        p.joint("body").lift += 4.8 * rear.sin();
    }
    (p.0, turn)
}

/// Tries the left arm every which way while it stands as in `emote` at `t`,
/// and keeps what puts the paw `right` and `up` of the middle between the eyes
/// (in eye distances) and `ahead` of the face seen from the side.
fn find(model: &Model, emote: &str, t: f32, four: bool, [right, up]: [f32; 2], ahead: f32) -> [f32; 4] {
    let mut base = pose(emote, t, four, &[[0.0; 4]; 2]).0;
    base.retain(|(name, _)| !matches!(*name, "arm_l" | "arm_l_2" | "root"));
    let steps = |from: f32, by: f32, count: i32| (0..count).map(move |i| from + by * i as f32);
    let mut best = (f32::MAX, [0.0; 4]);
    for raise in steps(0.4, 0.2, 14) {
        for inward in steps(-0.9, 0.2, 10) {
            for bend in steps(0.0, 0.3, 7) {
                for long in steps(0.0, 0.15, 3) {
                    let mut moves = base.clone();
                    moves.push(("arm_l", Move { turn: [-raise, 0.0, -inward], stretch: [1.0, 1.0 + long, 1.0], lift: 0.0 }));
                    moves.push(("arm_l_2", Move { turn: [-bend, 0.0, 0.0], ..Move::default() }));
                    let seen = |yaw: f32| {
                        let stance = Stance { yaw, moves: moves.clone(), ..Stance::default() };
                        Some((model.spot("at_hand_l", &stance)?, model.spot("eye_l", &stance)?, model.spot("eye_r", &stance)?))
                    };
                    let (Some((hand, l, r)), Some((hand_side, l_side, _))) = (seen(0.0), seen(std::f32::consts::FRAC_PI_2)) else { return best.1 };
                    let apart = (l[0] - r[0]).hypot(l[1] - r[1]);
                    // The left eye's side is "right" here when the sweep goes outward.
                    let out = if l[0] > r[0] { 1.0 } else { -1.0 };
                    let to = [(l[0] + r[0]) / 2.0 + right * out * apart, (l[1] + r[1]) / 2.0 + up * apart];
                    let cost = (hand[0] - to[0]).hypot(hand[1] - to[1]) + (hand_side[0] - l_side[0] - ahead).abs() + 2.5 * long;
                    if cost < best.0 {
                        best = (cost, [raise, inward, bend, long]);
                    }
                }
            }
        }
    }
    best.1
}

/// Where the paws go for this emote on this buddy.
fn reaches(model: &Model, emote: &str, four: bool) -> [[f32; 4]; 2] {
    match emote {
        "ell" => [if four { find(model, emote, 2.0, four, [1.9, -0.5], 1.2) } else { find(model, emote, 2.0, four, [1.7, 1.2], 1.5) }; 2],
        "wipe" => [find(model, emote, 1.5, four, [-0.9, -2.0], 4.0), find(model, emote, 1.5, four, [1.3, -2.0], 4.0)],
        "elbows" => [find(model, emote, 2.0, four, [0.35, 0.9], 2.6); 2],
        "taste" => [find(model, emote, 5.0, four, [0.2, -1.1], 2.4); 2],
        _ => [[0.0; 4]; 2],
    }
}

/// Every emote on every kind at one age: how deep the arms go into the body as
/// written, and after `Solids::settle`. A line for each one that is still in.
fn check(age: usize) {
    const EMOTES: [&str; 10] = ["pump", "hop", "shrug", "bow", "ell", "wipe", "groove", "vibe", "elbows", "taste"];
    let stage = [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder][age];
    let todo = std::sync::Mutex::new(Species::ALL.iter());
    let lines = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| loop {
                let Some(species) = todo.lock().unwrap().next() else { return };
                let Some(f) = model_files::of(*species, false, stage) else { continue };
                let four = f.model.has("neck");
                let solids = Solids::of(&f.model);
                for emote in EMOTES {
                    let reach = reaches(&f.model, emote, four);
                    let count = ((long(emote) + 1.0) * 30.0) as usize;
                    let mut frames: Vec<_> = (0..count).map(|n| pose(emote, n as f32 / 30.0 - 0.5, four, &reach).0).collect();
                    let clip = Some((&f.moves, "idle", 0.0));
                    let ([before, after], [calm, sharp], twitch) = solids.calmly(&f.model, clip, &mut frames);
                    lines.lock().unwrap().push((after, twitch, format!("{:12} {:8} deep {:5.2} -> {:5.2}   sharpest {:4.2} -> {:4.2}{}", species.word(), emote, before, after, calm, sharp, if twitch { "  TWITCH" } else { "" })));
                }
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
    let still = lines.iter().filter(|l| l.0 > 0.3).count();
    let twitches = lines.iter().filter(|l| l.1).count();
    for (_, _, line) in &lines {
        println!("{line}");
    }
    println!("{} of {} still more than 0.3 deep (a buddy is about 20 tall), {} twitch", still, lines.len(), twitches);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let emote = args.next().expect("an emote");
    if emote == "check" {
        return check(args.next().and_then(|a| a.parse().ok()).unwrap_or(2));
    }
    let size: u32 = args.next().and_then(|a| a.parse().ok()).expect("pixels");
    let named: Vec<String> = args.collect();
    // "raw" among the names: as written, arms not turned out of the body.
    let raw = named.iter().any(|a| a == "raw");
    let named: Vec<String> = named.into_iter().filter(|a| a != "raw").collect();
    let figures: Vec<_> = named
        .iter()
        .map(|a| {
            let (name, age) = a.split_once(':').expect("name:age");
            let species = *Species::ALL.iter().find(|s| s.word() == name).expect("a kind");
            let stage = [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder][age.parse::<usize>().unwrap()];
            model_files::of(species, false, stage).expect("its model")
        })
        .collect();
    // Half a second of standing still before and after.
    let count = ((f64::from(long(&emote)) + 1.0) * RATE).round() as usize;
    let paint = Paint { border: [0x7d, 0xf0, 0xff], glow: [0x7d, 0xf0, 0xff], accent: [0xff, 0x9e, 0x5e], accent_steps: [[0xb2, 0x3f, 0x45], [0xec, 0x71, 0x3f], [0xff, 0x9a, 0x4d]] };
    let films: Vec<Vec<Vec<u8>>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = figures
            .iter()
            .zip(&named)
            .map(|(f, name)| {
                let (paint, emote) = (&paint, &emote);
                scope.spawn(move || {
                    let four = f.model.has("neck");
                    let reach = reaches(&f.model, emote, four);
                    let mut posed: Vec<_> = (0..count).map(|n| pose(emote, n as f32 / RATE as f32 - 0.5, four, &reach)).collect();
                    if !raw {
                        let solids = Solids::of(&f.model);
                        let mut frames: Vec<_> = posed.iter().map(|(moves, _)| moves.clone()).collect();
                        let ([before, after], _, _) = solids.calmly(&f.model, Some((&f.moves, "idle", 0.0)), &mut frames);
                        eprintln!("{name} {emote}: {before:.2} deep before, {after:.2} after");
                        let mut worst: Option<(f32, usize, &str, String)> = None;
                        for (n, moves) in frames.iter().enumerate() {
                            if let Some((deep, arm, part)) = solids.deepest(&f.model, &Stance { clip: Some((&f.moves, "idle", 0.0)), moves: moves.clone(), ..Stance::default() }) {
                                if deep > worst.as_ref().map_or(0.0, |w| w.0) {
                                    worst = Some((deep, n, arm, part));
                                }
                            }
                        }
                        if let Some((deep, n, arm, part)) = worst {
                            eprintln!("  worst left: {arm} {deep:.2} into {part} at frame {n}");
                        }
                        for (to, from) in posed.iter_mut().zip(frames) {
                            to.0 = from;
                        }
                    }
                    let shots: Vec<_> = posed
                        .into_iter()
                        .enumerate()
                        .map(|(n, (moves, turn))| living::Shot { now: n as f64 / RATE, clip: "idle", t: 0.0, moves, turn, room: 9.0, ..Default::default() })
                        .collect();
                    let mut out = Vec::with_capacity(count);
                    living::film(f, size, paint, &shots, |px| out.push(px));
                    out
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let side = size as usize;
    let mut out = std::io::stdout().lock();
    let mut row = vec![0u8; side * figures.len() * 3];
    for n in 0..count {
        for y in 0..side {
            for (i, film) in films.iter().enumerate() {
                for x in 0..side {
                    let from = &film[n][(y * side + x) * 4..][..4];
                    let ground: [u32; 3] = [0x07, 0x0b, 0x1f];
                    let at = (i * side + x) * 3;
                    let clear = 255 - u32::from(from[3]);
                    for c in 0..3 {
                        row[at + c] = (u32::from(from[c]) + ground[c] * clear / 255).min(255) as u8;
                    }
                }
            }
            out.write_all(&row).unwrap();
        }
    }
    eprintln!("{count} frames, {} x {side}", side * figures.len());
}

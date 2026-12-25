//! Emotes: short moves a buddy does when its owner asks, made in code on the
//! joints every buddy shares, so every kind does them without new model files
//! (as `dance` is). `Pose::emote` shows one; the wheel that picks one is the
//! client's (`shell/games/cards/solo/emotes.rs`).
//!
//! A move is written as angles, and the models have nothing solid in them, so
//! every one goes through `model::solid` before it is shown: that takes a
//! second or two a buddy and move, so it is worked out on a thread of its own
//! and kept (`ready`, `warm`). Films and the check of every kind:
//! `examples/emotes.rs`.

use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    sync::{Arc, Condvar, LazyLock, Mutex},
};

use crate::{
    dance::Step,
    model::{solid::Solids, Model, Mood, Move, Put, Stance},
    model_files::Figure,
};

/// What a buddy can do when asked.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Emote {
    Pump,
    Hop,
    Shrug,
    Bow,
    Luck,
    Sweep,
    Bounce,
    Easy,
    Elbows,
    Smooth,
    /// Hardly a move: its face, and its head up a little. For a quiet win.
    Smile,
}

impl Emote {
    pub const ALL: [Emote; 11] = [Emote::Pump, Emote::Hop, Emote::Shrug, Emote::Bow, Emote::Luck, Emote::Sweep, Emote::Bounce, Emote::Easy, Emote::Elbows, Emote::Smooth, Emote::Smile];
    /// The eight on the wheel, clockwise from the top.
    pub const WHEEL: [Emote; 8] = [Emote::Smooth, Emote::Sweep, Emote::Easy, Emote::Bounce, Emote::Elbows, Emote::Luck, Emote::Pump, Emote::Bow];

    /// What the wheel calls it.
    pub fn name(self) -> &'static str {
        match self {
            Emote::Pump => "Fist pump",
            Emote::Hop => "Happy hops",
            Emote::Shrug => "Shrug",
            Emote::Bow => "Spin and bow",
            Emote::Luck => "Tough luck",
            Emote::Sweep => "Clean sweep",
            Emote::Bounce => "Bounce",
            Emote::Easy => "Easy does it",
            Emote::Elbows => "Elbow room",
            Emote::Smooth => "Showtime",
            Emote::Smile => "Smile",
        }
    }

    /// Its word, for films and tests.
    pub fn word(self) -> &'static str {
        match self {
            Emote::Pump => "pump",
            Emote::Hop => "hop",
            Emote::Shrug => "shrug",
            Emote::Bow => "bow",
            Emote::Luck => "luck",
            Emote::Sweep => "sweep",
            Emote::Bounce => "bounce",
            Emote::Easy => "easy",
            Emote::Elbows => "elbows",
            Emote::Smooth => "smooth",
            Emote::Smile => "smile",
        }
    }

    /// How long it runs, in seconds.
    pub fn long(self) -> f32 {
        match self {
            Emote::Pump => 2.6,
            Emote::Hop => 2.2,
            Emote::Shrug => 2.4,
            Emote::Bow => 3.6,
            Emote::Luck => 5.2,
            Emote::Sweep => 5.4,
            Emote::Bounce => 6.2,
            Emote::Easy => 6.4,
            Emote::Elbows => 5.6,
            Emote::Smooth => 6.2,
            Emote::Smile => 2.0,
        }
    }

    /// What its face shows through it, and for a few seconds after.
    pub fn mood(self) -> Option<Mood> {
        Some(match self {
            Emote::Shrug => Mood::Worried,
            Emote::Luck => Mood::Smug,
            _ => Mood::Happy,
        })
    }

    /// The moment people know it by, for its picture on the wheel.
    pub fn peak(self) -> f32 {
        match self {
            Emote::Pump => 0.8,
            Emote::Hop => 0.42,
            Emote::Shrug => 1.0,
            Emote::Bow => 2.4,
            Emote::Luck => 0.95,
            Emote::Sweep => 1.5,
            Emote::Bounce => 1.5,
            Emote::Easy => 0.95,
            Emote::Elbows => 2.0,
            Emote::Smooth => 5.0,
            Emote::Smile => 1.0,
        }
    }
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

pub fn pose(emote: Emote, t: f32, four: bool, reach: &[[f32; 4]; 2]) -> (Vec<(&'static str, Move)>, f32) {
    let mut p = Pose::default();
    let mut turn = 0.0;
    match emote {
        // A smile: the face does it; the head comes up a little and the ears with it.
        Emote::Smile => {
            let up = held(t, 0.1, 0.5, 1.4, 1.9);
            p.turn("head", -0.1 * up, 0.0, 0.06 * up);
            for ear in ["ear_l", "ear_r"] {
                p.turn(ear, -0.15 * up, 0.0, 0.0);
            }
            p.turn("tail", -0.2 * up, 0.3 * (t * 9.0).sin() * up, 0.0);
        }
        // Fist pump: a wind-up, a jump with one paw punched up, two small pumps.
        // On four legs: the front comes up off the ground with it.
        Emote::Pump => {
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
        Emote::Hop => {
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
        Emote::Shrug => {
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
        // Spin and bow: a jump right round, then a deep bow with one arm swept out.
        Emote::Bow => {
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
        // The taunt: one paw held to the forehead, hopping from foot to foot with
        // the free leg kicked out to the side, leaning away from each kick.
        Emote::Luck => {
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
        Emote::Sweep => {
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
            p.turn(back, 0.25 * on, 0.0, -0.3 * s * on);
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
        Emote::Bounce => {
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
        Emote::Easy => {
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
        Emote::Elbows => {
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
        Emote::Smooth => {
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
            p.turn("leg_r", -knee, 0.0, 0.0);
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
    }
    if four && matches!(emote, Emote::Bounce | Emote::Easy | Emote::Elbows | Emote::Smooth) {
        // On four legs it gets up on its hind ones for these.
        let rear = 0.85 * held(t, 0.0, 0.35, emote.long() - 0.4, emote.long());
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
fn find(model: &Model, emote: Emote, t: f32, four: bool, [right, up]: [f32; 2], ahead: f32) -> [f32; 4] {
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
pub fn reaches(model: &Model, emote: Emote, four: bool) -> [[f32; 4]; 2] {
    match emote {
        Emote::Luck => [if four { find(model, emote, 2.0, four, [1.9, -0.5], 1.2) } else { find(model, emote, 2.0, four, [1.7, 1.2], 1.5) }; 2],
        Emote::Sweep => [find(model, emote, 1.5, four, [-0.9, -2.0], 4.0), find(model, emote, 1.5, four, [1.3, -2.0], 4.0)],
        Emote::Elbows => [find(model, emote, 2.0, four, [0.35, 0.9], 2.6); 2],
        Emote::Smooth => [find(model, emote, 5.0, four, [0.2, -1.1], 2.4); 2],
        _ => [[0.0; 4]; 2],
    }
}


/// Pictures a second a routine is kept at; `Routine::at` goes between them.
const RATE: f32 = 30.0;

/// One buddy's whole emote, with its arms and legs turned out of its body.
pub struct Routine {
    frames: Vec<Vec<(&'static str, Move)>>,
    turns: Vec<f32>,
    /// How deep a paw was in the body as written, and is now, in the model's units.
    pub deep: [f32; 2],
    /// How sharply a paw turned as written, and does now.
    pub sharp: [f32; 2],
    /// It still turns much more sharply than the move as written.
    pub twitch: bool,
    mood: Option<Mood>,
}

impl Routine {
    /// Works it out for this buddy in what it wears: a second or two.
    pub fn make(f: &Figure, worn: &[(Arc<Model>, Put)], emote: Emote) -> Routine {
        let four = f.model.has("neck");
        let reach = reaches(&f.model, emote, four);
        let count = (emote.long() * RATE).ceil() as usize + 1;
        let (mut frames, turns): (Vec<_>, Vec<_>) = (0..count).map(|n| pose(emote, n as f32 / RATE, four, &reach)).unzip();
        let solids = Solids::of(&f.model).wearing(&f.model, worn);
        let (deep, sharp, twitch) = solids.calmly(&f.model, Some((&f.moves, "idle", 0.0)), &mut frames);
        Routine { frames, turns, deep, sharp, twitch, mood: emote.mood() }
    }

    /// As written, with nothing turned out of the way: to see what `make` does.
    pub fn raw(f: &Figure, emote: Emote) -> Routine {
        let four = f.model.has("neck");
        let reach = reaches(&f.model, emote, four);
        let count = (emote.long() * RATE).ceil() as usize + 1;
        let (frames, turns) = (0..count).map(|n| pose(emote, n as f32 / RATE, four, &reach)).unzip();
        Routine { frames, turns, deep: [0.0; 2], sharp: [0.0; 2], twitch: false, mood: emote.mood() }
    }

    /// How it stands `t` seconds in. Before and after, it just stands.
    pub fn at(&self, t: f64) -> Step {
        let at = t as f32 * RATE;
        if at < 0.0 || self.frames.is_empty() {
            return Step::default();
        }
        // Its face comes with the move, not before it.
        let n = (at as usize).min(self.frames.len() - 1);
        let (a, b, f) = (&self.frames[n], &self.frames[(n + 1).min(self.frames.len() - 1)], at.fract());
        let turn = self.turns[n] + (self.turns[(n + 1).min(self.turns.len() - 1)] - self.turns[n]) * f;
        // Between two pictures that move the same joints in the same order; else the nearer one.
        if a.len() != b.len() || a.iter().zip(b).any(|(a, b)| a.0 != b.0) {
            return Step { moves: if f < 0.5 { a.clone() } else { b.clone() }, turn, mood: self.mood };
        }
        let mix = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f);
        let moves = a.iter().zip(b).map(|((name, a), (_, b))| (*name, Move { turn: mix(a.turn, b.turn), stretch: mix(a.stretch, b.stretch), lift: a.lift + (b.lift - a.lift) * f })).collect();
        Step { moves, turn, mood: self.mood }
    }
}

type Job = (String, Arc<Figure>, Vec<(Arc<Model>, Put)>, Emote);

/// The routines made so far, by buddy, what it wears and emote, and the ones
/// waiting to be made: the last asked for is made first.
#[derive(Default)]
struct Kept {
    made: HashMap<(String, Emote), Option<Arc<Routine>>>,
    waiting: Vec<Job>,
    working: bool,
}

static KEPT: LazyLock<(Mutex<Kept>, Condvar)> = LazyLock::new(Default::default);

/// This buddy's routine, if it has been made. If not, it is being made from
/// now on: ask again. `who` names the buddy's model and all it wears.
pub(crate) fn routine(who: &str, f: &Arc<Figure>, worn: impl FnOnce() -> Vec<(Arc<Model>, Put)>, emote: Emote) -> Option<Arc<Routine>> {
    let (kept, _) = &*KEPT;
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    let key = (who.to_owned(), emote);
    match kept.made.get(&key) {
        Some(Some(made)) => return Some(made.clone()),
        Some(None) => {
            // Asked for again: it goes first.
            if let Some(at) = kept.waiting.iter().position(|j| j.0 == key.0 && j.3 == emote) {
                let job = kept.waiting.remove(at);
                kept.waiting.push(job);
            }
            return None;
        }
        None => {}
    }
    // A few buddies' worth: the player's own in a few outfits.
    if kept.made.len() > 64 {
        kept.made.retain(|_, made| made.is_none());
    }
    kept.made.insert(key, None);
    kept.waiting.push((who.to_owned(), f.clone(), worn(), emote));
    if !kept.working {
        kept.working = true;
        std::thread::spawn(work);
    }
    None
}

fn work() {
    let (kept, done) = &*KEPT;
    loop {
        let job = {
            let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
            match kept.waiting.pop() {
                Some(job) => job,
                None => {
                    kept.working = false;
                    return;
                }
            }
        };
        let (who, f, worn, emote) = job;
        let made = Arc::new(Routine::make(&f, &worn, emote));
        kept.lock().unwrap_or_else(|e| e.into_inner()).made.insert((who, emote), Some(made));
        done.notify_all();
    }
}

/// Waits until nothing is being made any more, for tests and films.
pub fn wait() {
    let (kept, done) = &*KEPT;
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    while kept.working {
        kept = done.wait_timeout(kept, std::time::Duration::from_millis(50)).unwrap_or_else(|e| e.into_inner()).0;
    }
}

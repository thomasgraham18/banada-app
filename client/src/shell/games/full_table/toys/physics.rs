//! A tossed pile: each chip a little body with height, sideways drift, tumble
//! and tilt. A press pushes it at once, on top of what it is already doing, so
//! nothing is ignored, restarted or snapped. There is no script: how high, wide
//! and spinny comes from the energy the presses have put in, which drains away
//! when you stop. Hitting a chip in the air keeps it up.
//!
//! All lengths are in chip widths, so a window of another size changes nothing.

/// How far each chip of a resting pile lies above the one under it.
pub(super) const LIFT: f32 = 0.09;
const HEAT_MAX: f32 = 6.0;
const GRAVITY: f32 = 30.0;
/// The highest a toss carries a chip.
pub(super) const CEILING: f32 = 2.4;
/// A juggled chip falls at this share of gravity, a little faster each hit.
pub(super) const FLOAT: f32 = 0.42;
/// How near a chip's middle a press counts, in its widths.
pub(super) const REACH: f32 = 1.05;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Body {
    /// Height off its own place, and speed upwards.
    pub h: f32,
    v: f32,
    /// The place in the pile it rests in.
    pub rest: f32,
    /// Sideways from the pile, its speed, and where it is heading.
    pub x: f32,
    vx: f32,
    out: f32,
    /// The tumble so far and where it ends, in degrees.
    pub turn: f32,
    turn_to: f32,
    /// Tilt, in degrees, and its speed.
    pub tilt: f32,
    vtilt: f32,
    pub up: bool,
    pub squash: f32,
    /// Falling slowly because it was juggled: its share of gravity.
    float: Option<f32>,
}

#[derive(Debug, Default)]
pub(super) struct Toss {
    pub bodies: Vec<Body>,
    heat: f32,
    idle: f32,
    pushes: u32,
    pub streak: u32,
}

/// What a frame made heard or seen.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Frame {
    /// Something still moves.
    pub busy: bool,
    /// A chip clacked down, this hard (0 to 1).
    pub clack: Option<f32>,
}

impl Toss {
    pub fn new(chips: usize) -> Toss {
        Toss {
            bodies: (0..chips)
                .map(|i| Body {
                    rest: i as f32,
                    ..Body::default()
                })
                .collect(),
            ..Toss::default()
        }
    }

    pub fn aloft(&self) -> bool {
        self.bodies.iter().any(|b| b.up && b.h > 0.2)
    }

    /// Push one chip so that it tops out near `apex` above its place.
    fn push(b: &mut Body, apex: f32, top: f32) {
        let want = (2.0 * GRAVITY * apex).sqrt();
        // Rising chips get a kick on top; falling ones turn round.
        let v = if b.v > 0.0 { b.v + want * 0.45 } else { want };
        b.v = v.min((2.0 * GRAVITY * (top - b.h).max(0.0)).sqrt());
        (b.up, b.float) = (true, None);
    }

    /// A press on the pile. `tip`: where across it, -1 to 1: the chips lean
    /// away from the pointer. The pile parts in two and falls back woven.
    pub fn press(&mut self, tip: f32) {
        let energy = self.heat;
        let n = self.bodies.len();
        let half = n / 2;
        self.heat = (self.heat + 1.0).min(HEAT_MAX);
        (self.idle, self.pushes) = (0.0, self.pushes + 1);
        for (i, b) in self.bodies.iter_mut().enumerate() {
            let up = if n > 1 {
                i as f32 / (n - 1) as f32
            } else {
                1.0
            };
            let weave = 0.45
                + 0.4 * (i % half.max(1)) as f32 / half.max(1) as f32
                + if i < half { 0.0 } else { 0.15 };
            Self::push(
                b,
                (1.35 + 0.22 * energy) * weave,
                CEILING * (0.55 + 0.45 * up),
            );
            let side = if i % 2 == 1 { 1.0 } else { -1.0 };
            let mut lean = if i < half { -1.0 } else { 1.0 } * (0.55 + 0.08 * energy);
            if energy >= HEAT_MAX - 1.0 {
                // Wound right up: a ring.
                lean = (i as f32 / n as f32 * std::f32::consts::TAU + self.pushes as f32 * 0.9)
                    .cos()
                    * 1.3;
            }
            b.out = lean - tip * 0.6 * (0.3 + 0.7 * up);
            let turns = if energy >= 5.0 {
                2.0
            } else if energy >= 2.0 || i + 1 == n {
                1.0
            } else {
                0.0
            };
            if turns > 0.0 {
                b.turn_to = (((b.turn + 200.0) / 360.0).ceil() + turns - 1.0) * 360.0;
            }
            b.vtilt += (side * (60.0 + 35.0 * energy) - tip * 90.0) * (0.5 + 0.5 * up);
        }
    }

    /// The chips in the air that a press at (`x`, `y`) knocks up, `y` upwards
    /// from the lowest chip's place: each with how far it was off sideways.
    pub fn near(&self, x: f32, y: f32) -> Vec<(usize, f32)> {
        self.bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| b.up && b.h >= 0.2)
            .map(|(i, b)| (i, b.x - x, b.h + b.rest * LIFT - y))
            .filter(|&(_, dx, dy)| dx.hypot(dy) < REACH)
            .map(|(i, dx, _)| (i, dx))
            .collect()
    }

    /// Keep them up: each is knocked well across, away from the pointer, so the
    /// next hit has to follow it. `wall` bounds how far either way; `chance`
    /// is two numbers from 0 to 1.
    pub fn juggle(&mut self, near: &[(usize, f32)], wall: (f32, f32), chance: (f32, f32)) {
        let count = self.streak.min(15) as f32;
        let slow = (FLOAT + self.streak as f32 * 0.018).min(0.95);
        let gravity = GRAVITY * slow;
        let wide = 1.5 + count * 0.1;
        for (j, &(i, dx)) in near.iter().enumerate() {
            let b = &mut self.bodies[i];
            b.v = (2.0 * gravity * (CEILING * 1.15 - b.h).clamp(0.35, 1.2)).sqrt();
            (b.up, b.float) = (true, Some(slow));
            let way = if dx.abs() > 0.12 {
                dx.signum()
            } else if chance.0 < 0.5 {
                -1.0
            } else {
                1.0
            };
            let spread = if j % 2 == 1 { 1.0 } else { -1.0 } * 0.12 * j as f32;
            let mut out = b.x + way * wide * (0.7 + chance.1 * 0.6) + spread;
            if out > wall.1 || out < wall.0 {
                out = b.x - (out - b.x);
            }
            b.out = out.clamp(wall.0, wall.1);
            b.turn_to = ((b.turn + 200.0) / 360.0).ceil() * 360.0;
            b.vtilt += dx * 4.0;
        }
        (self.idle, self.streak) = (0.0, self.streak + 1);
        self.heat = (self.heat + 0.34).min(HEAT_MAX);
    }

    /// Move everything on by `dt` seconds.
    pub fn step(&mut self, dt: f32) -> Frame {
        let mut frame = Frame::default();
        self.idle += dt;
        if self.idle > 0.45 {
            self.heat = (self.heat - dt * 3.5).max(0.0);
        }
        let was: Vec<f32> = self.bodies.iter().map(|b| b.h).collect();
        for b in &mut self.bodies {
            if b.up {
                frame.busy = true;
                // Tumble so as to be flat again exactly when it comes down.
                let pull = GRAVITY * b.float.unwrap_or(1.0);
                let left = (b.v + (b.v * b.v + 2.0 * pull * b.h).max(0.0).sqrt()) / pull;
                b.turn += (b.turn_to - b.turn) * (dt / left.max(dt)).min(1.0);
                b.v -= pull * dt;
                b.h += b.v * dt - pull * dt * dt / 2.0;
            } else if b.turn != b.turn_to {
                b.turn += (b.turn_to - b.turn) * (dt * 30.0).min(1.0);
                if (b.turn_to - b.turn).abs() < 0.5 {
                    b.turn = b.turn_to;
                }
                frame.busy = true;
            }
            // Sideways: a spring out while rising, home while falling; a
            // juggled chip keeps drifting until it lands.
            let slow = b.up && b.float.is_some();
            let target = if b.up && (b.v > 0.0 || b.float.is_some()) {
                b.out
            } else {
                0.0
            };
            let (stiff, damp) = if slow { (26.0, 8.0) } else { (170.0, 23.0) };
            b.vx += (stiff * (target - b.x) - damp * b.vx) * dt;
            b.x += b.vx * dt;
            b.vtilt += (-260.0 * b.tilt - 17.0 * b.vtilt) * dt;
            b.tilt += b.vtilt * dt;
        }
        // Chips over one another can't pass through each other. One that has
        // landed stays down while another is juggled above it.
        for i in 1..self.bodies.len() {
            let (below, above) = self.bodies.split_at_mut(i);
            let (under, b) = (&below[i - 1], &mut above[0]);
            let on = (b.x - under.x).abs() < 0.6 && b.h < under.h;
            if on && was[i] >= was[i - 1] {
                b.h = under.h;
                b.v = b.v.max(under.v);
                b.up |= under.up;
            } else if on && b.up && under.up {
                b.h = under.h.min(b.h + 5.0 * dt);
            }
        }
        let mut resting = 0.0;
        for b in &mut self.bodies {
            if b.up && b.h <= 0.0 && b.v <= 0.0 {
                let hit = -b.v;
                (b.h, b.out, b.float) = (0.0, 0.0, None);
                if hit > 3.2 {
                    b.v = hit * 0.24;
                } else {
                    (b.v, b.up) = (0.0, false);
                }
                b.squash = (hit / 9.0).min(1.0);
                if hit > 1.2 {
                    frame.clack = Some(frame.clack.unwrap_or(0.0).max((hit / 22.0).min(1.0)));
                }
            }
            if b.squash > 0.02 {
                frame.busy = true;
                b.squash *= (-dt * 14.0).exp();
            } else {
                b.squash = 0.0;
            }
            if !b.up && b.x.abs() < 0.005 && b.vx.abs() < 0.06 {
                (b.x, b.vx) = (0.0, 0.0);
            } else {
                frame.busy = true;
            }
            if b.tilt.abs() < 0.3 && b.vtilt.abs() < 4.0 {
                (b.tilt, b.vtilt) = (0.0, 0.0);
            } else {
                frame.busy = true;
            }
            // A chip with nothing under it, because that one is being juggled,
            // drops on to whatever is there.
            if !b.up {
                b.rest += (resting - b.rest) * (dt * 16.0).min(1.0);
                if (resting - b.rest).abs() < 0.01 {
                    b.rest = resting;
                } else {
                    frame.busy = true;
                }
                resting += 1.0;
            }
        }
        if !self.bodies.iter().any(|b| b.up) {
            self.streak = 0;
        }
        frame.busy |= self.heat > 0.0;
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(t: &mut Toss, frames: usize) {
        for _ in 0..frames {
            t.step(DT);
        }
    }

    fn at_rest(t: &Toss) -> bool {
        t.bodies.iter().enumerate().all(|(i, b)| {
            b.h == 0.0 && b.x == 0.0 && b.tilt == 0.0 && b.rest == i as f32 && b.turn % 360.0 == 0.0
        })
    }

    #[test]
    fn a_tossed_pile_comes_back_as_it_was() {
        for presses in [1, 3, 12] {
            let mut t = Toss::new(8);
            for _ in 0..presses {
                t.press(0.4);
                run(&mut t, 5);
            }
            assert!(t.aloft());
            run(&mut t, 600);
            assert!(!t.step(DT).busy && at_rest(&t), "{presses}: {t:?}");
        }
    }

    #[test]
    fn no_chip_jumps_between_frames_even_when_spammed() {
        let mut t = Toss::new(8);
        let mut was: Vec<(f32, f32)> = t.bodies.iter().map(|b| (b.x, b.h)).collect();
        for frame in 0..600 {
            if frame < 240 && frame % 7 == 0 {
                t.press((frame as f32).sin());
            }
            t.step(DT);
            for (b, w) in t.bodies.iter().zip(&mut was) {
                assert!(
                    (b.x - w.0).abs() < 0.3 && (b.h - w.1).abs() < 0.3,
                    "frame {frame}: {w:?} -> {b:?}"
                );
                *w = (b.x, b.h);
            }
        }
    }

    #[test]
    fn a_hit_in_the_air_keeps_it_up_and_sends_it_across() {
        let mut t = Toss::new(4);
        t.press(0.0);
        run(&mut t, 15);
        let top = *t.bodies.last().unwrap();
        // It may come back to where it was, so look at the widest it got.
        let mut widest: f32 = 0.0;
        for hit in 0..6 {
            let b = *t.bodies.last().unwrap();
            let near = t.near(b.x - 0.3, b.h + b.rest * LIFT);
            assert!(!near.is_empty(), "hit {hit}: {t:?}");
            t.juggle(&near, (-3.4, 3.4), (0.3, 0.5));
            run(&mut t, 20);
            widest = widest.max((t.bodies.last().unwrap().x - top.x).abs());
        }
        assert_eq!(t.streak, 6);
        assert!(widest > 0.5, "{widest}");
        assert!(t.bodies.iter().all(|b| b.x.abs() < 4.0));
        run(&mut t, 900);
        assert!(t.streak == 0 && at_rest(&t), "{t:?}");
    }
}

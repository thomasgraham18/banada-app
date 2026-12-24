//! How a capture moves, as pure numbers: where the taking piece and the taken
//! one are at any moment, by species. No painter and no chess in here, so the
//! board game can use it as it is.
//!
//! `frame(act, t)` with `t` from 0 to 1. At 0 both stand still; at 1 the taker
//! stands on the taken one's square and the taken one is gone. How long that
//! takes is the caller's business (1.5 s the first time, 0.7 s after).

use std::f32::consts::{PI, TAU};

use banada_core::buddy::Species;
use eframe::egui::{vec2, Vec2};

use crate::sprite::Pose;

/// A species' capture move.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Act {
    /// The phoenix (and the owl) flies high and drops on it.
    Swoop,
    /// The mammoth (and the bear) lowers itself and shoves it off the board.
    Shove,
    /// The penguin belly-slides through.
    Slide,
    /// Fenrir (and the reindeer) leaps and pounces.
    Pounce,
    /// The sloth (and the seal) slumps on it and naps.
    Flop,
    /// The kraken drags it under.
    Drag,
    /// Everybody else: one hop, and the other spins off.
    Hop,
}

impl Act {
    pub const ALL: [Act; 7] = [Act::Swoop, Act::Shove, Act::Slide, Act::Pounce, Act::Flop, Act::Drag, Act::Hop];

    pub fn of(species: Species) -> Act {
        match species {
            Species::Phoenix | Species::Owl => Act::Swoop,
            Species::Mammoth | Species::Bear => Act::Shove,
            Species::Penguin => Act::Slide,
            Species::Fenrir | Species::Reindeer => Act::Pounce,
            Species::Sloth | Species::Seal => Act::Flop,
            Species::Kraken => Act::Drag,
            _ => Act::Hop,
        }
    }

    /// The `t` at which the taker lands on the taken one: where the blow is.
    pub fn hit(self) -> f32 {
        match self {
            Act::Swoop => 0.74,
            Act::Shove => 0.51,
            Act::Slide => 0.56,
            Act::Pounce => 0.68,
            Act::Flop => 0.57,
            Act::Drag => 0.62,
            Act::Hop => 0.60,
        }
    }

    /// The word used in preview states.
    pub fn word(self) -> &'static str {
        match self {
            Act::Swoop => "swoop",
            Act::Shove => "shove",
            Act::Slide => "slide",
            Act::Pounce => "pounce",
            Act::Flop => "flop",
            Act::Drag => "drag",
            Act::Hop => "hop",
        }
    }
}

/// Where one of the two pieces is.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    /// How much of the way from the taker's square to the taken one's: 0 to 1.
    /// The taker starts at 0; the taken one stands at 1.
    pub along: f32,
    /// Squares further on in the same direction (being shoved away).
    pub push: f32,
    /// Squares up the screen, off the board.
    pub lift: f32,
    /// Squares to the right on screen.
    pub side: f32,
    /// Turn, stretch and fading, around the piece's foot.
    pub pose: Pose,
}

impl Placed {
    fn at(along: f32) -> Placed {
        Placed { along, push: 0.0, lift: 0.0, side: 0.0, pose: Pose::default() }
    }
}

/// One moment of a capture. `puff`, `zzz` and `streak` are how far along that
/// effect is (0 to 1), when it shows: a puff of snow at the taken one's
/// square, "z z z" over the taker, speed lines behind the taker.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub taker: Placed,
    pub taken: Placed,
    pub puff: Option<f32>,
    pub zzz: Option<f32>,
    pub streak: Option<f32>,
}

/// How far `t` is through `from`..`to`, held to 0..1.
fn span(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// Slow at both ends.
fn ease(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// 0, up to 1 in the middle, 0.
fn bump(x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        0.0
    } else {
        (PI * x).sin()
    }
}

fn during(t: f32, from: f32, to: f32) -> Option<f32> {
    (t > from && t < to).then(|| span(t, from, to))
}

/// A squash (positive: wider and lower).
fn squash(by: f32) -> Vec2 {
    vec2(1.0 + by, 1.0 - by)
}

/// The two pieces at `t` (0 to 1) of an act.
pub fn frame(act: Act, t: f32) -> Frame {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
    let mut f = Frame { taker: Placed::at(0.0), taken: Placed::at(1.0), puff: None, zzz: None, streak: None };
    // Which way things spin off: towards the right of the screen.
    let spun_off = |p: &mut Placed, u: f32| {
        p.side = 0.9 * u;
        p.lift = 0.8 * u - 0.3 * u * u;
        p.pose.angle = TAU * u;
        p.pose.scale = Vec2::splat(1.0 - 0.5 * u);
        p.pose.alpha = 1.0 - ease(span(u, 0.35, 1.0));
    };
    match act {
        Act::Swoop => {
            // Up and across, hang, then straight down on it.
            f.taker.along = ease(span(t, 0.05, 0.72));
            let up = ease(span(t, 0.0, 0.45)) * (1.0 - span(t, 0.55, 0.75).powi(2));
            f.taker.lift = 1.1 * up;
            f.taker.pose.angle = 0.25 * bump(span(t, 0.1, 0.55)) - 0.2 * bump(span(t, 0.55, 0.75));
            f.taker.pose.scale = squash(-0.12 * bump(span(t, 0.55, 0.75)) + 0.22 * bump(span(t, 0.74, 0.95)));
            let hit = span(t, 0.72, 1.0);
            f.taken.pose.scale = vec2(1.0 + 0.5 * ease(span(hit, 0.0, 0.3)), 1.0 - 0.75 * ease(span(hit, 0.0, 0.3)));
            f.taken.pose.alpha = 1.0 - ease(span(hit, 0.15, 0.6));
            f.puff = during(t, 0.72, 1.0);
        }
        Act::Shove => {
            // Head down, a short run, and out it goes.
            let ready = bump(span(t, 0.0, 0.3));
            f.taker.pose.scale = squash(0.18 * ready);
            f.taker.pose.angle = 0.3 * ease(span(t, 0.1, 0.3)) * (1.0 - ease(span(t, 0.7, 0.9)));
            f.taker.along = 0.82 * span(t, 0.28, 0.55).powi(2) + 0.18 * ease(span(t, 0.6, 0.9));
            f.streak = during(t, 0.3, 0.6);
            let out = span(t, 0.5, 0.95);
            f.taken.push = 2.2 * (1.0 - (1.0 - out) * (1.0 - out));
            f.taken.pose.angle = 1.4 * out;
            f.taken.pose.alpha = 1.0 - ease(span(out, 0.4, 1.0));
            f.puff = during(t, 0.5, 0.9);
        }
        Act::Slide => {
            // Down on its belly, straight through, and up again.
            let down = ease(span(t, 0.05, 0.25)) * (1.0 - ease(span(t, 0.72, 0.95)));
            f.taker.pose.angle = 1.25 * down;
            f.taker.lift = 0.12 * down;
            f.taker.along = ease(span(t, 0.2, 0.75));
            f.streak = during(t, 0.25, 0.72);
            let out = span(t, 0.55, 0.97);
            if out > 0.0 {
                spun_off(&mut f.taken, out);
            }
            f.puff = during(t, 0.55, 0.9);
        }
        Act::Pounce => {
            // Crouch, one high leap, land hard.
            f.taker.pose.scale = squash(0.22 * bump(span(t, 0.0, 0.22)) - 0.1 * bump(span(t, 0.22, 0.68)) + 0.3 * bump(span(t, 0.68, 0.92)));
            let leap = span(t, 0.2, 0.68);
            f.taker.along = ease(leap);
            f.taker.lift = 1.4 * bump(leap);
            f.taker.pose.angle = 0.35 * (TAU * leap).sin() * f32::from(u8::from(leap < 1.0));
            let hit = span(t, 0.64, 1.0);
            f.taken.pose.scale = vec2(1.0 + 0.4 * ease(span(hit, 0.0, 0.25)), 1.0 - 0.7 * ease(span(hit, 0.0, 0.25)));
            f.taken.side = -0.5 * ease(span(hit, 0.1, 0.8));
            f.taken.pose.alpha = 1.0 - ease(span(hit, 0.15, 0.7));
            f.puff = during(t, 0.66, 1.0);
        }
        Act::Flop => {
            // A little hop onto its head, asleep there, and it wriggles out.
            f.taker.along = ease(span(t, 0.05, 0.3));
            let on_top = ease(span(t, 0.05, 0.25)) * (1.0 - ease(span(t, 0.82, 1.0)));
            f.taker.lift = 0.28 * on_top + 0.7 * bump(span(t, 0.05, 0.35));
            let asleep = ease(span(t, 0.3, 0.4)) * (1.0 - ease(span(t, 0.82, 0.95)));
            f.taker.pose.scale = squash(0.18 * asleep + 0.03 * asleep * (t * 30.0).sin());
            f.taker.pose.angle = -0.22 * asleep;
            f.zzz = during(t, 0.35, 0.85);
            f.taken.pose.scale = squash(0.35 * ease(span(t, 0.28, 0.36)) * (1.0 - ease(span(t, 0.6, 0.75))));
            let out = span(t, 0.55, 0.88);
            f.taken.side = 1.0 * ease(out);
            f.taken.pose.angle = 0.3 * (out * 5.0 * PI).sin() * bump(out);
            f.taken.pose.alpha = 1.0 - ease(span(out, 0.5, 1.0));
        }
        Act::Drag => {
            // Up beside it, both go down, and only the kraken comes back, onto
            // the square. It stops short so the sinking one stays in sight.
            let go = span(t, 0.05, 0.38);
            f.taker.along = 0.55 * ease(go) + 0.45 * ease(span(t, 0.8, 0.97));
            f.taker.lift = 0.45 * bump(go) - 0.35 * bump(span(t, 0.45, 0.95));
            f.taker.pose.scale = squash(0.2 * bump(span(t, 0.36, 0.52)));
            let down = ease(span(t, 0.45, 0.82));
            f.taken.lift = -down;
            f.taken.side = 0.3 * ease(span(t, 0.36, 0.5));
            f.taken.pose.angle = 0.25 * (span(t, 0.38, 0.8) * 4.0 * PI).sin();
            f.taken.pose.scale = Vec2::splat(1.0 - 0.25 * down);
            f.taken.pose.alpha = 1.0 - ease(span(t, 0.7, 0.85));
            f.puff = during(t, 0.6, 0.95);
        }
        Act::Hop => {
            let go = span(t, 0.0, 0.6);
            f.taker.along = ease(go);
            f.taker.lift = 0.6 * bump(go);
            f.taker.pose.scale = squash(0.2 * bump(span(t, 0.6, 0.82)));
            let out = span(t, 0.48, 1.0);
            if out > 0.0 {
                spun_off(&mut f.taken, out);
            }
            f.puff = during(t, 0.5, 0.95);
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stands(p: &Placed, along: f32) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        near(p.along, along)
            && near(p.push, 0.0)
            && near(p.lift, 0.0)
            && near(p.side, 0.0)
            && near(p.pose.angle, 0.0)
            && near(p.pose.scale.x, 1.0)
            && near(p.pose.scale.y, 1.0)
            && near(p.pose.alpha, 1.0)
    }

    #[test]
    fn every_act_starts_still_and_ends_on_the_square() {
        for act in Act::ALL {
            let start = frame(act, 0.0);
            assert!(stands(&start.taker, 0.0) && stands(&start.taken, 1.0), "{act:?}");
            assert!(start.puff.is_none() && start.zzz.is_none() && start.streak.is_none(), "{act:?}");
            let end = frame(act, 1.0);
            assert!(stands(&end.taker, 1.0), "{act:?} {:?}", end.taker);
            assert!(end.taken.pose.alpha.abs() < 1e-4, "{act:?}");
            assert!(end.puff.is_none() && end.zzz.is_none() && end.streak.is_none(), "{act:?}");
        }
    }

    /// No jumps: a moving picture, not a cut.
    #[test]
    fn every_act_moves_smoothly_and_stays_near() {
        for act in Act::ALL {
            let mut before = frame(act, 0.0);
            for i in 1..=1000 {
                let now = frame(act, i as f32 / 1000.0);
                for (a, b) in [(before.taker, now.taker), (before.taken, now.taken)] {
                    for (x, y, most) in [(a.along, b.along, 0.02), (a.lift, b.lift, 0.03), (a.side, b.side, 0.02), (a.push, b.push, 0.03)] {
                        assert!((x - y).abs() < most, "{act:?} at {i}: {x} to {y}");
                    }
                    assert!((0.0..=1.0).contains(&b.along) && b.lift.abs() <= 1.5 && (0.0..=1.0).contains(&b.pose.alpha), "{act:?} at {i}");
                }
                before = now;
            }
        }
    }

    #[test]
    fn a_bad_time_is_the_end() {
        for t in [f32::NAN, f32::INFINITY, 7.0] {
            assert!(stands(&frame(Act::Hop, t).taker, 1.0));
        }
        assert!(stands(&frame(Act::Hop, -3.0).taker, 0.0));
    }

    #[test]
    fn the_army_has_five_different_acts() {
        let army = [Species::Kraken, Species::Mammoth, Species::Phoenix, Species::Fenrir, Species::Sloth].map(Act::of);
        assert_eq!(army, [Act::Drag, Act::Shove, Act::Swoop, Act::Pounce, Act::Flop]);
        assert_eq!(Act::of(Species::Fox), Act::Hop);
    }
}

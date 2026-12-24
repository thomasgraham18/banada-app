//! The tricks a full treat jar teaches, as movement: where the buddy is at
//! each moment of one.

use banada_ui::sprite::Pose;
use eframe::egui::{emath::Rot2, vec2, Vec2};

use crate::games::economy::Trick;

/// How long one takes, in seconds.
pub const LENGTH: f32 = 1.5;

/// `t` runs 0 to 1. Returns how far it is from its place (in buddy sizes,
/// up is negative) and its pose. It starts and ends standing still.
pub fn at(trick: Trick, t: f32) -> (Vec2, Pose) {
    use std::f32::consts::{PI, TAU};
    let t = t.clamp(0.0, 1.0);
    // Slow at both ends.
    let smooth = t * t * (3.0 - 2.0 * t);
    let bump = (t * PI).sin();
    match trick {
        // Twice around on the spot, on its toes.
        Trick::Twirl => (
            vec2(0.0, -0.06 * bump),
            Pose {
                scale: vec2((smooth * 2.0 * TAU).cos(), 1.0 + 0.05 * bump),
                ..Pose::default()
            },
        ),
        Trick::Backflip => {
            let angle = -smooth * TAU;
            // The drawing turns around its feet; this one turns around its middle.
            let middle = vec2(0.0, -0.45);
            (
                middle - Rot2::from_angle(angle) * middle - vec2(0.0, 0.75 * bump),
                Pose {
                    angle,
                    ..Pose::default()
                },
            )
        }
        // Backwards over the ice while looking ahead, and home again.
        Trick::Moonslide => {
            let there = (1.0 - (smooth * TAU).cos()) / 2.0;
            let step = (t * 8.0 * PI).sin();
            (
                vec2(-0.7 * there, 0.0),
                Pose {
                    angle: -0.12 * bump,
                    scale: vec2(1.0, 1.0 + 0.03 * step * bump),
                    flip: t > 0.5,
                    ..Pose::default()
                },
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trick_ends_where_it_began() {
        for trick in Trick::ALL {
            for t in [0.0, 1.0] {
                let (shift, pose) = at(trick, t);
                assert!(shift.length() < 0.01, "{trick:?} at {t}: {shift:?}");
                assert!((pose.scale - Vec2::splat(1.0)).length() < 0.02);
                let turns = pose.angle / std::f32::consts::TAU;
                assert!((turns - turns.round()).abs() < 0.01);
            }
            // And something happens in between, without leaving the picture.
            assert!((1..20).any(|i| at(trick, i as f32 / 20.0).0.length() > 0.02));
            assert!((0..=50).all(|i| at(trick, i as f32 / 50.0).0.length() < 1.8));
        }
    }
}

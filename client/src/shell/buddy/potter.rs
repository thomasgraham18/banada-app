//! What the buddy does while nothing needs it: its habits, as movement, and
//! the small things they bring out, as painter lines.

use std::f32::consts::{PI, TAU};

use banada_ui::{self as kit, sprite::Pose};
use eframe::egui::{vec2, Color32, Painter, Pos2, Stroke, Vec2};

/// From one habit to the next, in seconds.
pub const EVERY: f64 = 11.0;
/// The same on its first day: it is exploring.
pub const EVERY_AT_FIRST: f64 = 7.0;
/// The habits it has: 1 to this.
pub const BASE: u8 = 5;
/// Pixels below are those of a buddy of this size.
const GROWN: f32 = 92.0;

/// How long habit `habit` takes, in seconds.
pub fn length(habit: u8) -> f32 {
    match habit {
        3 => 1.5,
        4 => 3.0,
        _ => 2.0,
    }
}

/// What a habit brings out. Places are in buddy sizes from where it stands at
/// home, to the right (away from the igloo).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra {
    /// Snow sprays in front of it, this far along.
    Spray(f32),
    /// One twinkle above it, this bright.
    Twinkle(f32),
}

/// 0 to 1, slow at both ends.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 outside of `from` to `to`, up to 1 and back between.
fn bump(t: f32, from: f32, to: f32) -> f32 {
    if t <= from || t >= to { 0.0 } else { ((t - from) / (to - from) * PI).sin() }
}

/// 0, up to 1 by `rise`, 1, and down to 0 again from `fall`.
fn hold(t: f32, rise: f32, fall: f32) -> f32 {
    smooth(t / rise) * (1.0 - smooth((t - fall) / (1.0 - fall)))
}

/// `t` runs 0 to 1. Returns how far it is from its place (in buddy sizes, up
/// is negative), its pose and what it brought out. `flip`: turned away from
/// the igloo. It starts and ends standing still.
pub fn at(habit: u8, t: f32) -> (Vec2, Pose, Option<Extra>) {
    let t = t.clamp(0.0, 1.0);
    let mut shift = Vec2::ZERO;
    let mut pose = Pose::default();
    let mut extra = None;
    match habit {
        // Looks around.
        1 => {
            pose.flip = (0.2..0.7).contains(&t);
            pose.angle = 0.05 * (t * TAU).sin();
        }
        // Pokes the snow, twice. It faces the igloo: forward is to the left.
        2 => {
            let low = (t * TAU).sin().powi(2);
            pose.angle = -0.22 * low;
            pose.scale.y = 1.0 - 0.06 * low;
            extra = [0.25, 0.75].iter().find(|from| (**from..**from + 0.22).contains(&t)).map(|from| Extra::Spray((t - from) / 0.22));
        }
        // Two small hops.
        3 => {
            shift.y = -7.0 / GROWN * (t * TAU).sin().abs();
            let landing = bump(t, 0.42, 0.58) + bump(t, 0.86, 1.0);
            pose.scale.y = 1.0 - 0.05 * landing;
        }
        // A short walk away from the igloo and back.
        4 => {
            let there = smooth(t / 0.45) - smooth((t - 0.55) / 0.45);
            shift.x = 34.0 / GROWN * there;
            pose.flip = t > 0.0 && t < 0.5;
            let walking = if (0.45..=0.55).contains(&t) { 0.0 } else { (t * PI).sin() };
            pose.angle = (t * length(4) * 9.0).sin() * 0.05 * walking.min(1.0);
        }
        // Sits and looks up.
        5 => {
            let sat = hold(t, 0.15, 0.85);
            pose.scale.y = 1.0 - 0.1 * sat;
            pose.angle = 0.12 * sat;
            let blink = bump(t, 0.4, 0.75);
            extra = (blink > 0.0).then_some(Extra::Twinkle(blink));
        }
        _ => {}
    }
    (shift, pose, extra)
}

/// Which habit number `slot` is. `seed`: the buddy's own, so two don't move in
/// step.
pub fn pick(slot: u64, seed: u32) -> u8 {
    let mixed = (slot ^ u64::from(seed)).wrapping_add(u64::from(seed)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    1 + (mixed % u64::from(BASE)) as u8
}

/// A small four-point star, `arm` long.
fn twinkle(painter: &Painter, at: Pos2, arm: f32, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    painter.line_segment([at - vec2(arm, 0.0), at + vec2(arm, 0.0)], stroke);
    painter.line_segment([at - vec2(0.0, arm), at + vec2(0.0, arm)], stroke);
}

/// Draw what a habit brought out. `buddy`: on the ground under it now; `turned`: away from the igloo.
pub fn paint(painter: &Painter, extra: Extra, buddy: Pos2, size: f32, turned: bool) {
    let k = size / GROWN;
    // The way it faces.
    let way = if turned { 1.0 } else { -1.0 };
    match extra {
        Extra::Spray(along) => {
            // The look's main line colour: its card outlines are too faint for this.
            let color = kit::look().accent.gamma_multiply(1.0 - along);
            let from = buddy + vec2(way * 0.38 * size, -2.0);
            for (angle, long) in [(0.6f32, 6.0), (1.25, 5.0), (2.0, 4.0)] {
                let out = vec2(way * angle.cos(), -angle.sin());
                let start = from + out * (3.0 + 7.0 * along) * k;
                painter.line_segment([start, start + out * long * k], Stroke::new(2.0, color));
            }
        }
        Extra::Twinkle(alpha) => twinkle(painter, buddy - vec2(0.0, 1.02 * size), 3.0 * k.max(0.8), kit::accent().gamma_multiply(alpha)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HABITS: std::ops::RangeInclusive<u8> = 1..=BASE;

    #[test]
    fn a_habit_ends_where_it_began() {
        for habit in HABITS {
            for t in [0.0, 1.0] {
                let (shift, pose, _) = at(habit, t);
                assert!(shift.length() < 0.01, "{habit} at {t}: {shift:?}");
                assert!((pose.scale - Vec2::splat(1.0)).length() < 0.02, "{habit} at {t}");
                assert!(pose.angle.abs() < 0.01 && !pose.flip, "{habit} at {t}: {}", pose.angle);
            }
            // And something happens in between, without leaving the picture.
            assert!((1..20).any(|i| {
                let (shift, pose, _) = at(habit, i as f32 / 20.0);
                shift.length() > 0.02 || pose.angle.abs() > 0.02 || pose.flip
            }));
        }
    }

    #[test]
    fn it_stays_in_the_picture_and_off_the_igloo() {
        // The smallest and the largest it is drawn on Home.
        let sizes = [GROWN * 0.58, GROWN * 132.0 / 116.0];
        for habit in HABITS {
            for i in 0..=100 {
                let (shift, ..) = at(habit, i as f32 / 100.0);
                assert!(shift.length() < 1.8, "{habit}");
                for size in sizes {
                    assert!((-40.0..=70.0).contains(&(shift.x * size)), "{habit}: {}", shift.x * size);
                }
            }
        }
    }

    #[test]
    fn every_habit_gets_its_turn() {
        assert!((1..=BASE).all(|h| (0..900).filter(|slot| pick(*slot, 7) == h).count() > 100));
        // Two buddies don't move in step.
        assert!((0..50).any(|slot| pick(slot, 1) != pick(slot, 2)));
    }
}

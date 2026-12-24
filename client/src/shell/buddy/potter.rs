//! What the buddy does while nothing needs it: its habits, as movement, and
//! the small things they bring out, as painter lines. Habits 1 to 5 every
//! buddy has; 6 to 9 come with its moments (`banada_core::buddy::Moment`).

use std::f32::consts::{PI, TAU};

use banada_core::buddy::Moment;
use banada_ui::{self as kit, sprite::Pose};
use eframe::egui::{
    self, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};

/// From one habit to the next, in seconds.
pub const EVERY: f64 = 11.0;
/// The same on its first day: it is exploring.
pub const EVERY_AT_FIRST: f64 = 7.0;
/// The habits every buddy has: 1 to this.
pub const BASE: u8 = 5;
/// A new habit is this much likelier for this many opened days.
pub const NEW_FOR: u32 = 7;
/// How long the snow angel stays on the ground.
const ANGEL_STAYS: f32 = 6.0;
/// Pixels below are those of a buddy of this size.
const GROWN: f32 = 92.0;

/// The short walk away and back.
pub const SHUFFLE: u8 = 4;

/// The habits that stay where it stands, for when a visitor is beside it.
const IN_PLACE: [u8; 5] = [1, 2, 3, 5, 7];

/// `habit`, or with `company` one that stays put if it would walk or lie into
/// the visitor.
pub fn with_room(habit: u8, company: bool, slot: u64) -> u8 {
    if company && !IN_PLACE.contains(&habit) {
        IN_PLACE[(slot % IN_PLACE.len() as u64) as usize]
    } else {
        habit
    }
}

/// The habit a moment brings.
pub fn of(moment: Moment) -> u8 {
    BASE + 1 + moment as u8
}

/// How long habit `habit` takes, in seconds.
pub fn length(habit: u8) -> f32 {
    match habit {
        3 => 1.5,
        1 | 2 | 5 => 2.0,
        _ => 3.0,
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
    /// The snowball at `x`, `r` pixels round.
    Snowball { x: f32, r: f32 },
    /// The spyglass at its head, and its two twinkles.
    Spyglass([f32; 2]),
    /// What it left in the snow, this bright.
    Angel(f32),
    /// The block of ice it carves at.
    Block {
        alpha: f32,
        cut: bool,
        spark: Option<f32>,
    },
}

/// 0 to 1, slow at both ends.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 outside of `from` to `to`, up to 1 and back between.
fn bump(t: f32, from: f32, to: f32) -> f32 {
    if t <= from || t >= to {
        0.0
    } else {
        ((t - from) / (to - from) * PI).sin()
    }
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
            extra = [0.25, 0.75]
                .iter()
                .find(|from| (**from..**from + 0.22).contains(&t))
                .map(|from| Extra::Spray((t - from) / 0.22));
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
            let walking = if (0.45..=0.55).contains(&t) {
                0.0
            } else {
                (t * PI).sin()
            };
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
        // Rolls a snowball out, and walks back without it.
        6 => {
            let there = smooth(t / 0.65) - smooth((t - 0.65) / 0.35);
            shift.x = 30.0 / GROWN * there;
            pose.flip = t > 0.0 && t < 0.65;
            pose.angle = (t * length(6) * 9.0).sin() * 0.05 * (t * PI).sin();
            let rolled = smooth(t / 0.65);
            extra = Some(Extra::Snowball {
                x: 30.0 / GROWN * rolled + 0.4 + (3.0 + 6.0 * rolled) / GROWN,
                r: 3.0 + 6.0 * rolled,
            });
        }
        // Watches the sky through its spyglass.
        7 => {
            let sat = hold(t, 0.12, 0.9);
            pose.flip = t > 0.0 && t < 1.0;
            pose.scale.y = 1.0 - 0.1 * sat;
            // Turned around, back is to the left.
            pose.angle = -0.12 * sat;
            if (0.12..0.9).contains(&t) {
                let along = (t - 0.12) / 0.78 * 2.0;
                extra = Some(Extra::Spyglass([
                    bump(along, 0.0, 0.9),
                    bump(along, 0.95, 2.0),
                ]));
            }
        }
        // A snow angel: onto its back, three wiggles, and up again.
        8 => {
            let down = hold(t, 0.25, 0.75);
            let wiggle = if (0.25..0.75).contains(&t) {
                0.08 * ((t - 0.25) * 2.0 * 3.0 * TAU).sin()
            } else {
                0.0
            };
            pose.angle = 1.45 * down + wiggle;
            // It turns around its feet: lifted, so it lies on the snow.
            shift.y = -0.27 * down;
            extra = (t >= 0.25).then_some(Extra::Angel(1.0));
        }
        // Carves at a block of ice.
        9 => {
            pose.flip = t > 0.0 && t < 1.0;
            // Four taps between 0.1 and 0.82.
            let tap = (t - 0.1) / 0.18;
            let lean = if (0.0..4.0).contains(&tap) {
                (tap.fract() * PI).sin()
            } else {
                0.0
            };
            pose.angle = 0.18 * lean;
            let spark = (lean > 0.8).then_some((lean - 0.8) * 5.0);
            let alpha = smooth(t / 0.08) * (1.0 - smooth((t - 0.85) / 0.15));
            extra = (alpha > 0.0).then_some(Extra::Block {
                alpha,
                cut: tap >= 1.5,
                spark,
            });
        }
        _ => {}
    }
    (shift, pose, extra)
}

/// What is still there `since` seconds after a habit's movement, and whether
/// it still fades.
pub fn left(habit: u8, since: f32) -> (Option<Extra>, bool) {
    match habit {
        6 => (at(6, 1.0).2, false),
        8 if since < ANGEL_STAYS => (Some(Extra::Angel(1.0 - since / ANGEL_STAYS)), true),
        _ => (None, false),
    }
}

/// Which habit number `slot` is, out of the base ones and the `told` moments'
/// (each with "is it still new?"). `seed`: the buddy's own, so two don't move
/// in step.
pub fn pick(told: &[(Moment, bool)], slot: u64, seed: u32) -> u8 {
    let mut known: Vec<u8> = (1..=BASE).collect();
    for &(moment, new) in told {
        known.extend(std::iter::repeat_n(of(moment), if new { 2 } else { 1 }));
    }
    let mixed = (slot ^ u64::from(seed))
        .wrapping_add(u64::from(seed))
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        >> 32;
    known[(mixed % known.len() as u64) as usize]
}

/// A small four-point star, `arm` long.
fn twinkle(painter: &Painter, at: Pos2, arm: f32, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    painter.line_segment([at - vec2(arm, 0.0), at + vec2(arm, 0.0)], stroke);
    painter.line_segment([at - vec2(0.0, arm), at + vec2(0.0, arm)], stroke);
}

/// A curve from the first point to the last, pulled towards the two between.
fn arc(painter: &Painter, points: [Pos2; 4], stroke: Stroke) {
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        points,
        false,
        Color32::TRANSPARENT,
        stroke,
    ));
}

/// Draw what a habit brought out. `home`: on the ground where it stands at
/// home; `buddy`: on the ground under it now; `turned`: away from the igloo.
/// The snow angel lies under the buddy, so it is painted before it.
pub fn paint(painter: &Painter, extra: Extra, home: Pos2, buddy: Pos2, size: f32, turned: bool) {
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
        Extra::Twinkle(alpha) => twinkle(
            painter,
            buddy - vec2(0.0, 1.02 * size),
            3.0 * k.max(0.8),
            kit::accent().gamma_multiply(alpha),
        ),
        Extra::Snowball { x, r } => {
            let middle = home + vec2(x * size, -r * k);
            painter.circle_stroke(middle, r * k, Stroke::new(1.5, kit::pal::cyan()));
        }
        Extra::Spyglass(lit) => {
            let from = buddy + vec2(way * 0.14 * size, -0.55 * size);
            let (s, c) = 50f32.to_radians().sin_cos();
            let out = vec2(way * c, -s);
            let end = from + out * 14.0 * k;
            painter.line_segment([from, end], Stroke::new(3.0 * k, kit::pal::amber()));
            painter.line_segment(
                [end - out * 2.0 * k, end + out * 3.0 * k],
                Stroke::new(5.0 * k, kit::pal::amber()),
            );
            for (alpha, (x, y)) in lit.into_iter().zip([(12.0, 20.0), (28.0, 6.0)]) {
                if alpha > 0.0 {
                    twinkle(
                        painter,
                        end + vec2(way * x, -y) * k,
                        3.0 * k.max(0.8),
                        kit::accent().gamma_multiply(alpha),
                    );
                }
            }
        }
        Extra::Angel(alpha) => {
            // Printed in the snow where it lay, seen flat: a wing to each
            // side and the skirt below.
            let stroke = Stroke::new(1.5, kit::pal::muted().gamma_multiply(alpha));
            let top = home + vec2(0.45 * size, 4.0 * k);
            let at = |x: f32, y: f32| top + vec2(x, y) * k;
            for side in [-1.0, 1.0] {
                arc(
                    painter,
                    [
                        at(side * 4.0, 7.0),
                        at(side * 30.0, -12.0),
                        at(side * 46.0, 16.0),
                        at(side * 7.0, 15.0),
                    ],
                    stroke,
                );
            }
            arc(
                painter,
                [at(-13.0, 25.0), at(-5.0, 7.0), at(5.0, 7.0), at(13.0, 25.0)],
                stroke,
            );
        }
        Extra::Block { alpha, cut, spark } => {
            let left = home.x + 0.46 * size + 6.0 * k;
            let block =
                Rect::from_min_max(pos2(left, home.y - 22.0 * k), pos2(left + 16.0 * k, home.y));
            let stroke = Stroke::new(1.5, kit::pal::cyan().gamma_multiply(alpha));
            if cut {
                let points = vec![
                    block.left_top() + vec2(0.0, 8.0 * k),
                    block.left_top() + vec2(8.0 * k, 0.0),
                    block.right_top(),
                    block.right_bottom(),
                    block.left_bottom(),
                ];
                painter.add(Shape::closed_line(points, stroke));
            } else {
                painter.rect_stroke(block, 0, stroke, StrokeKind::Middle);
            }
            if let Some(along) = spark {
                let from = block.left_center() - vec2(2.0, 3.0) * k;
                for out in [vec2(-5.0, -4.0), vec2(-6.0, 1.0)] {
                    let color = kit::accent().gamma_multiply(1.0 - 0.5 * along);
                    painter.line_segment(
                        [from + out * 0.3 * k, from + out * k],
                        Stroke::new(1.5, color),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HABITS: std::ops::RangeInclusive<u8> = 1..=9;

    #[test]
    fn a_habit_ends_where_it_began() {
        for habit in HABITS {
            for t in [0.0, 1.0] {
                let (shift, pose, _) = at(habit, t);
                assert!(shift.length() < 0.01, "{habit} at {t}: {shift:?}");
                assert!(
                    (pose.scale - Vec2::splat(1.0)).length() < 0.02,
                    "{habit} at {t}"
                );
                assert!(
                    pose.angle.abs() < 0.01 && !pose.flip,
                    "{habit} at {t}: {}",
                    pose.angle
                );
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
                let (shift, _, extra) = at(habit, i as f32 / 100.0);
                assert!(shift.length() < 1.8, "{habit}");
                for size in sizes {
                    assert!(
                        (-40.0..=70.0).contains(&(shift.x * size)),
                        "{habit}: {}",
                        shift.x * size
                    );
                    // Home is 116 from the scene's right edge.
                    if let Some(Extra::Snowball { x, r }) = extra {
                        assert!(x * size + r < 116.0);
                    }
                }
            }
        }
    }

    #[test]
    fn beside_a_visitor_it_stays_put() {
        for habit in HABITS {
            assert_eq!(with_room(habit, false, 3), habit);
            let beside = with_room(habit, true, u64::from(habit));
            assert!(
                (0..=100).all(|i| at(beside, i as f32 / 100.0).0.x == 0.0),
                "{habit}: {beside}"
            );
            assert!(!matches!(
                at(beside, 0.5).2,
                Some(Extra::Snowball { .. } | Extra::Angel(_) | Extra::Block { .. })
            ));
        }
    }

    #[test]
    fn what_stays_behind_goes_again() {
        assert!(matches!(
            left(6, 7.0),
            (Some(Extra::Snowball { .. }), false)
        ));
        assert!(matches!(left(8, 3.0), (Some(Extra::Angel(a)), true) if a == 0.5));
        assert_eq!(left(8, ANGEL_STAYS), (None, false));
        assert_eq!(left(3, 0.1), (None, false));
    }

    #[test]
    fn it_picks_among_what_it_knows() {
        let count = |told: &[(Moment, bool)], habit: u8| {
            (0..9000)
                .filter(|slot| pick(told, *slot, 7) == habit)
                .count()
        };
        assert!((1..=5).all(|h| count(&[], h) > 1500));
        assert_eq!((6..=9).map(|h| count(&[], h)).sum::<usize>(), 0);
        let told = [(Moment::Snowball, false), (Moment::Stargazer, true)];
        let (old, new) = (count(&told, 6), count(&told, 7));
        assert!(old > 700 && new > old * 3 / 2, "{old} {new}");
        assert_eq!(count(&told, 8), 0);
        // Two buddies don't move in step.
        assert!((0..50).any(|slot| pick(&[], slot, 1) != pick(&[], slot, 2)));
    }
}

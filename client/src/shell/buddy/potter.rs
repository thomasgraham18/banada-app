//! What the buddy does while nothing needs it: its habits, as movement, and
//! the small things they bring out, as painter lines. Habits 1 to 5 every
//! buddy has; 6 to 9 come with its moments (`banada_core::buddy::Moment`).

use std::f32::consts::{PI, TAU};

use banada_core::buddy::Moment;
use banada_ui::{self as kit, sprite::Pose};
use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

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
/// Fresh snow and its shaded side, and the spyglass's brass.
const SNOW: Color32 = Color32::from_rgb(0xf2, 0xf8, 0xff);
const SNOW_SHADE: Color32 = Color32::from_rgb(0xae, 0xc8, 0xf0);
const BRASS: Color32 = Color32::from_rgb(0xe0, 0xa8, 0x48);
const BRASS_DARK: Color32 = Color32::from_rgb(0x7a, 0x50, 0x20);

/// The short walk away and back.
pub const SHUFFLE: u8 = 4;

/// The habits that stay where it stands, for when a visitor is beside it.
const IN_PLACE: [u8; 5] = [1, 2, 3, 5, 7];

/// `habit`, or with `company` one that stays put if it would walk or lie into
/// the visitor.
pub fn with_room(habit: u8, company: bool, slot: u64) -> u8 {
    if company && !IN_PLACE.contains(&habit) { IN_PLACE[(slot % IN_PLACE.len() as u64) as usize] } else { habit }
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
    Block { alpha: f32, cut: bool, spark: Option<f32> },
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

/// How far from the middle its outer paws stand, of its size.
const HALF_STANCE: f32 = 0.25;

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
        // Rolls a snowball out, and walks back without it.
        6 => {
            let there = smooth(t / 0.65) - smooth((t - 0.65) / 0.35);
            shift.x = 30.0 / GROWN * there;
            pose.flip = t > 0.0 && t < 0.65;
            pose.angle = (t * length(6) * 9.0).sin() * 0.05 * (t * PI).sin();
            let rolled = smooth(t / 0.65);
            extra = Some(Extra::Snowball { x: 30.0 / GROWN * rolled + 0.4 + (3.0 + 6.0 * rolled) / GROWN, r: 3.0 + 6.0 * rolled });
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
                extra = Some(Extra::Spyglass([bump(along, 0.0, 0.9), bump(along, 0.95, 2.0)]));
            }
        }
        // A snow angel: down on the snow, three wiggles, and up again.
        8 => {
            pose.flip = t > 0.0 && t < 1.0;
            let down = hold(t, 0.25, 0.75);
            let wiggle = if (0.25..0.75).contains(&t) { 0.08 * ((t - 0.25) * 2.0 * 3.0 * TAU).sin() } else { 0.0 };
            pose.angle = LAID.0 * down + wiggle;
            pose.lies = LAID.1 * down;
            extra = (t >= 0.25).then_some(Extra::Angel(1.0));
        }
        // Carves at a block of ice.
        9 => {
            pose.flip = t > 0.0 && t < 1.0;
            // Four taps between 0.1 and 0.82.
            let tap = (t - 0.1) / 0.18;
            let lean = if (0.0..4.0).contains(&tap) { (tap.fract() * PI).sin() } else { 0.0 };
            pose.angle = 0.18 * lean;
            let spark = (lean > 0.8).then_some((lean - 0.8) * 5.0);
            let alpha = smooth(t / 0.08) * (1.0 - smooth((t - 0.85) / 0.15));
            extra = (alpha > 0.0).then_some(Extra::Block { alpha, cut: tap >= 1.5, spark });
        }
        _ => {}
    }
    // A tilt turns it about the middle of its feet, which would push the paws of
    // one side down through the snow it stands on: it comes up by that much.
    if habit != 8 {
        shift.y -= HALF_STANCE * pose.angle.sin().abs();
    }
    (shift, pose, extra)
}

/// Whether a habit has to do with what is to the right, away from the igloo:
/// the walk, the snowball, the sky it looks at, the snow angel and the block of ice.
pub fn goes_right(habit: u8) -> bool {
    matches!(habit, 4 | 6 | 7 | 8 | 9)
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
    let mixed = (slot ^ u64::from(seed)).wrapping_add(u64::from(seed)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    known[(mixed % known.len() as u64) as usize]
}

/// A small four-point star, `arm` long.
fn twinkle(painter: &Painter, at: Pos2, arm: f32, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    painter.line_segment([at - vec2(arm, 0.0), at + vec2(arm, 0.0)], stroke);
    painter.line_segment([at - vec2(0.0, arm), at + vec2(0.0, arm)], stroke);
}

/// Filled from `middle` out to `edge`, which goes round it.
fn fan(painter: &Painter, middle: Pos2, edge: impl IntoIterator<Item = Pos2>, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(middle, color);
    for p in edge {
        mesh.colored_vertex(p, color);
    }
    for i in 1..mesh.vertices.len() as u32 - 1 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}

/// A curve from the first point to the last, pulled towards the two between.
fn arc(painter: &Painter, points: [Pos2; 4], stroke: Stroke) {
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke));
}

/// How it lies in the snow (`Pose::angle`, `Pose::lies`): its head to the
/// right and its face to you, on snow seen from a little above.
pub const LAID: (f32, f32) = (1.45, 0.95);
/// How large the snow angel is, of the buddy's size.
pub const ANGEL: Vec2 = vec2(1.15, 0.62);
/// How far in front of it the snow it pokes flies, of its size.
pub const SPRAY: f32 = 0.38 + 14.0 / GROWN;

/// Draw what a habit brought out. `home`: on the ground where it stands at
/// home; `buddy`: on the ground under it now; `right`: which way it faces;
/// `eyes`: where they are, from its feet, of its size (`buddy3d::eyes`).
/// The snow angel lies under the buddy, so it is painted before it; for it
/// `home` is its middle.
pub fn paint(painter: &Painter, extra: Extra, home: Pos2, buddy: Pos2, size: f32, right: bool, eyes: Vec2) {
    let k = size / GROWN;
    // The way it faces.
    let way = if right { 1.0 } else { -1.0 };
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
        Extra::Snowball { x, r } => {
            let (middle, r) = (home + vec2(x * size, -r * k), r * k);
            painter.circle_filled(middle, r, SNOW_SHADE);
            painter.circle_filled(middle - vec2(0.18, 0.22) * r, 0.72 * r, SNOW);
            painter.circle_stroke(middle, r, Stroke::new(1.2, kit::pal::cyan().gamma_multiply(0.8)));
        }
        Extra::Spyglass(lit) => {
            // In front of its eyes; it sits, a little lower than it stands.
            let from = buddy + vec2(way * eyes.x, eyes.y * 0.9) * size;
            let (s, c) = 50f32.to_radians().sin_cos();
            let out = vec2(way * c, -s);
            let end = from + out * 14.0 * k;
            // Two drawn-out brass tubes, the far one wider, a ring on each and
            // glass at the end.
            let across = vec2(-out.y, out.x) * k;
            let tube = |from: f32, to: f32, narrow: f32, wide: f32, color: Color32| {
                let (a, b) = (end + out * from * k, end + out * to * k);
                painter.add(Shape::convex_polygon(vec![a + across * narrow, b + across * wide, b - across * wide, a - across * narrow], color, Stroke::new(1.0, BRASS_DARK)));
            };
            tube(-14.0, -6.0, 1.5, 1.8, BRASS);
            tube(-6.0, 3.0, 2.3, 3.2, BRASS);
            for (at, half) in [(-6.0, 2.6), (2.0, 3.6)] {
                tube(at, at + 1.4, half, half, BRASS_DARK);
            }
            painter.circle_filled(end + out * 3.4 * k, 2.2 * k, kit::pal::cyan());
            painter.line_segment([end - out * 4.0 * k - across * 1.2, end + out * 1.0 * k - across * 1.8], Stroke::new(k.max(1.0), SNOW.gamma_multiply(0.7)));
            for (alpha, (x, y)) in lit.into_iter().zip([(12.0, 20.0), (28.0, 6.0)]) {
                if alpha > 0.0 {
                    twinkle(painter, end + vec2(way * x, -y) * k, 3.0 * k.max(0.8), kit::accent().gamma_multiply(alpha));
                }
            }
        }
        Extra::Angel(alpha) => {
            // Printed in the snow where it lay, seen as flat as the snow is: its
            // head to the right, a wing to each side of it and the skirt.
            let stroke = Stroke::new((1.5 * k).clamp(1.5, 2.5), SNOW.gamma_multiply(0.75 * alpha));
            let at = |along: f32, out: f32| home + vec2(along, out * LAID.1.cos()) * size;
            // Pressed into the snow: each part paler than what lies round it.
            let pressed = SNOW_SHADE.gamma_multiply(0.38 * alpha);
            let curve = |p: [Pos2; 4]| (0..=16).map(move |i| {
                let t = i as f32 / 16.0;
                let u = 1.0 - t;
                (p[0].to_vec2() * u * u * u + p[1].to_vec2() * 3.0 * u * u * t + p[2].to_vec2() * 3.0 * u * t * t + p[3].to_vec2() * t * t * t).to_pos2()
            });
            let skirt = [at(-0.5, -0.32), at(-0.6, -0.13), at(-0.6, 0.13), at(-0.5, 0.32)];
            for side in [-1.0, 1.0] {
                // From the shoulder round to the hip.
                let wing = [at(0.26, side * 0.09), at(0.62, side * 0.6), at(-0.2, side * 0.76), at(-0.02, side * 0.15)];
                fan(painter, at(0.14, side * 0.32), curve(wing).chain([at(0.26, side * 0.09)]), pressed);
                arc(painter, wing, stroke);
                arc(painter, [at(-0.02, side * 0.15), at(-0.18, side * 0.17), at(-0.34, side * 0.24), at(-0.5, side * 0.32)], stroke);
            }
            let body = [at(0.26, -0.09), at(-0.02, -0.15), at(-0.26, -0.2)].into_iter().chain(curve(skirt)).chain([at(-0.26, 0.2), at(-0.02, 0.15), at(0.26, 0.09), at(0.26, -0.09)]);
            fan(painter, at(-0.2, 0.0), body, pressed);
            arc(painter, skirt, stroke);
            let head: Vec<Pos2> = (0..=24).map(|i| Vec2::angled(i as f32 / 24.0 * TAU) * 0.14).map(|p| at(0.41 + p.x, p.y)).collect();
            fan(painter, at(0.41, 0.0), head.iter().copied(), pressed);
            painter.add(Shape::line(head, stroke));
        }
        Extra::Block { alpha, cut, spark } => {
            let left = home.x + 0.46 * size + 6.0 * k;
            let block = Rect::from_min_max(pos2(left, home.y - 22.0 * k), pos2(left + 16.0 * k, home.y));
            let stroke = Stroke::new(1.5, kit::pal::cyan().gamma_multiply(alpha));
            // A block of ice: its face, and the top and side going back.
            let deep = vec2(5.0, -4.0) * k;
            let front = if cut {
                vec![block.left_top() + vec2(0.0, 8.0 * k), block.left_top() + vec2(8.0 * k, 0.0), block.right_top(), block.right_bottom(), block.left_bottom()]
            } else {
                vec![block.left_top(), block.right_top(), block.right_bottom(), block.left_bottom()]
            };
            let from = if cut { block.left_top() + vec2(8.0 * k, 0.0) } else { block.left_top() };
            let ice = |r, g, b, a: f32| Color32::from_rgb(r, g, b).gamma_multiply(a * alpha);
            painter.add(Shape::convex_polygon(vec![from, from + deep, block.right_top() + deep, block.right_top()], ice(0xe4, 0xf8, 0xff, 0.9), stroke));
            painter.add(Shape::convex_polygon(vec![block.right_top(), block.right_top() + deep, block.right_bottom() + deep, block.right_bottom()], ice(0x5f, 0xa8, 0xd8, 0.85), stroke));
            painter.add(Shape::convex_polygon(front, ice(0x9f, 0xdc, 0xff, 0.8), stroke));
            let shine = block.left_top() + vec2(3.0, 9.0) * k;
            painter.line_segment([shine, shine + vec2(0.0, 8.0 * k)], Stroke::new((1.5 * k).max(1.0), ice(0xff, 0xff, 0xff, 0.85)));
            if let Some(along) = spark {
                let from = block.left_center() - vec2(2.0, 3.0) * k;
                for out in [vec2(-5.0, -4.0), vec2(-6.0, 1.0)] {
                    let color = kit::accent().gamma_multiply(1.0 - 0.5 * along);
                    painter.line_segment([from + out * 0.3 * k, from + out * k], Stroke::new(1.5, color));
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
    fn a_tilted_buddy_keeps_its_paws_out_of_the_ground() {
        for habit in HABITS.filter(|h| *h != 8) {
            for i in 0..=200 {
                let (shift, pose, _) = at(habit, i as f32 / 200.0);
                assert!(shift.y + HALF_STANCE * pose.angle.sin().abs() < 1e-4, "{habit} at {i}: {shift:?}");
            }
        }
    }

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
                let (shift, _, extra) = at(habit, i as f32 / 100.0);
                assert!(shift.length() < 1.8, "{habit}");
                for size in sizes {
                    assert!((-40.0..=70.0).contains(&(shift.x * size)), "{habit}: {}", shift.x * size);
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
            assert!((0..=100).all(|i| at(beside, i as f32 / 100.0).0.x == 0.0), "{habit}: {beside}");
            assert!(!matches!(at(beside, 0.5).2, Some(Extra::Snowball { .. } | Extra::Angel(_) | Extra::Block { .. })));
        }
    }

    #[test]
    fn what_stays_behind_goes_again() {
        assert!(matches!(left(6, 7.0), (Some(Extra::Snowball { .. }), false)));
        assert!(matches!(left(8, 3.0), (Some(Extra::Angel(a)), true) if a == 0.5));
        assert_eq!(left(8, ANGEL_STAYS), (None, false));
        assert_eq!(left(3, 0.1), (None, false));
    }

    #[test]
    fn it_picks_among_what_it_knows() {
        let count = |told: &[(Moment, bool)], habit: u8| (0..9000).filter(|slot| pick(told, *slot, 7) == habit).count();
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

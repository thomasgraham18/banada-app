//! How the owner's stall things move: code on the one picture, so it works
//! with every picture. The client and Admin's preview both draw through here,
//! so they can't differ.
//!
//! Rules (as in the client's buddy corner): still when movement isn't wanted
//! or nobody is looking, at most `FRAMES` repaints a second, and only for
//! something that moves and can be seen.

use std::{f64::consts::TAU, time::Duration};

use banada_core::stall::{Motion, NORMAL_PACE, PACES};
use eframe::egui::{self, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, TextureId, Vec2};

/// Repaints a second while something moves.
pub const FRAMES: f64 = 20.0;

/// Where a picture is, against where it rests. All in shares of its own size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub offset: Vec2,
    /// About the pivot; Spin's width goes through zero and mirrors.
    pub scale: Vec2,
    /// The lean, in radians.
    pub turn: f32,
    /// 1 is the picture as it is, less is dimmer.
    pub light: f32,
}

impl Pose {
    pub const REST: Pose = Pose { offset: Vec2::ZERO, scale: Vec2::new(1.0, 1.0), turn: 0.0, light: 1.0 };
}

/// One round of each at the normal pace, in seconds.
fn round(motion: Motion) -> f64 {
    match motion {
        Motion::Sway => 4.0,
        Motion::Bob => 3.0,
        Motion::Spin => 4.0,
        Motion::Breathe => 4.0,
        Motion::Hop => 2.4,
        Motion::Flicker => 3.0,
        Motion::Glow => 3.5,
        Motion::Wiggle => 4.0,
        Motion::Drift => 9.0,
    }
}

fn speed(pace: u8) -> f64 {
    match pace {
        1 => 0.6,
        NORMAL_PACE => 1.0,
        _ => 1.6,
    }
}

/// 0 at both ends of a round and 1 in the middle of it.
fn there_and_back(u: f32) -> f32 {
    (1.0 - (TAU as f32 * u).cos()) / 2.0
}

/// A sine that goes `times` in a round: 0 at both ends of it.
fn waves(u: f32, times: f32) -> f32 {
    (TAU as f32 * times * u).sin()
}

/// Half a sine over `from..to` of `u`, 0 outside it.
fn bump(u: f32, from: f32, to: f32) -> f32 {
    if u <= from || u >= to {
        return 0.0;
    }
    (std::f32::consts::PI * (u - from) / (to - from)).sin()
}

/// How it stands `seconds` in. At 0 it is at rest, and each round ends as it
/// began. Nothing here goes below the foot.
pub fn pose(motion: Motion, pace: u8, seconds: f64) -> Pose {
    let mut p = Pose::REST;
    if !PACES.contains(&pace) || !seconds.is_finite() {
        return p;
    }
    // Where it is in its round, 0..1.
    let u = (seconds.rem_euclid(round(motion) / speed(pace)) * speed(pace) / round(motion)) as f32;
    let u = if u.is_finite() { u.clamp(0.0, 1.0) } else { 0.0 };
    match motion {
        Motion::Sway => p.turn = 6.0_f32.to_radians() * waves(u, 1.0),
        Motion::Bob => p.offset.y = -0.08 * there_and_back(u),
        Motion::Spin => p.scale.x = (TAU as f32 * u).cos(),
        Motion::Breathe => p.scale = Vec2::splat(1.0 + 0.045 * waves(u, 1.0)),
        Motion::Hop => {
            // Down, up, down and squashed again, then a rest.
            let squash = bump(u, 0.0, 0.08) + bump(u, 0.3, 0.4);
            p.scale = vec2(1.0 + 0.08 * squash, 1.0 - 0.12 * squash);
            p.offset.y = -0.12 * bump(u, 0.08, 0.3);
        }
        Motion::Flicker => {
            let uneven = 0.5 * waves(u, 5.0) + 0.3 * waves(u, 8.0) + 0.2 * waves(u, 13.0);
            p.scale = vec2(1.0 - 0.025 * uneven, 1.0 + 0.05 * uneven);
            p.light = 1.0 - 0.12 * there_and_back((u * 7.0).fract()) - 0.08 * there_and_back((u * 11.0).fract());
        }
        Motion::Glow => p.light = 1.0 - 0.4 * there_and_back(u),
        Motion::Wiggle => p.turn = 8.0_f32.to_radians() * bump(u, 0.0, 0.18) * waves(u / 0.18, 3.0),
        Motion::Drift => p.offset.x = 0.2 * waves(u, 1.0),
    }
    p
}

/// What it turns, grows and leans about, in shares of the picture from its top
/// left: its foot, except what hangs and swings (its top) and what spins or
/// only changes its light (its middle).
pub fn pivot(motion: Motion, sky: bool) -> Vec2 {
    match motion {
        Motion::Sway | Motion::Wiggle if sky => vec2(0.5, 0.0),
        Motion::Spin | Motion::Glow | Motion::Drift => vec2(0.5, 0.5),
        _ => vec2(0.5, 1.0),
    }
}

/// A thing's own place in the round, from its id, so that several don't move
/// in step.
pub fn phase(id: &str) -> f64 {
    // FNV-1a: only has to spread them out.
    let hash = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    (hash % 100_000) as f64 / 1000.0
}

/// The four corners (top left, top right, bottom right, bottom left) of a
/// picture resting at `at`. About its foot a lean is a shear, so the bottom
/// edge stays on the ground; anywhere else it is a turn.
fn corners(at: Rect, pivot: Vec2, pose: Pose) -> [Pos2; 4] {
    let size = at.size();
    let about = at.min + size * pivot;
    let (sin, cos) = pose.turn.sin_cos();
    [at.left_top(), at.right_top(), at.right_bottom(), at.left_bottom()].map(|corner| {
        let from = (corner - about) * pose.scale;
        let turned = if pivot.y >= 1.0 { vec2(from.x - from.y * pose.turn.tan(), from.y) } else { vec2(from.x * cos - from.y * sin, from.x * sin + from.y * cos) };
        about + turned + pose.offset * size
    })
}

/// Draw the picture as it rests at `at`, moved by `pose`.
pub fn paint(painter: &Painter, texture: TextureId, at: Rect, pivot: Vec2, pose: Pose) {
    let light = (pose.light.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut mesh = Mesh::with_texture(texture);
    for (corner, uv) in corners(at, pivot, pose).into_iter().zip([pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)]) {
        mesh.vertices.push(egui::epaint::Vertex { pos: corner, uv, color: Color32::from_gray(light) });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    painter.add(mesh);
}

/// A picture and how it moves.
#[derive(Clone, Copy, Debug)]
pub struct Moving {
    /// `Thing::movement`; `None`: still.
    pub movement: Option<(Motion, u8)>,
    /// It hangs in the sky.
    pub sky: bool,
    /// `phase` of its id.
    pub phase: f64,
}

impl Moving {
    /// Draw it at `at`. `live`: movement is wanted here. It stays still while
    /// the window isn't the one in use, and asks for the next frame only while
    /// it moves and can be seen.
    pub fn draw(self, painter: &Painter, texture: TextureId, at: Rect, live: bool) {
        let ctx = painter.ctx();
        let moving = self.movement.filter(|_| live && ctx.input(|i| i.focused));
        let Some((motion, pace)) = moving else {
            return paint(painter, texture, at, vec2(0.5, 0.5), Pose::REST);
        };
        if painter.clip_rect().intersects(at) {
            ctx.request_repaint_after(Duration::from_secs_f64(1.0 / FRAMES));
        }
        let seconds = ctx.input(|i| i.time) + self.phase;
        paint(painter, texture, at, pivot(motion, self.sky), pose(motion, pace, seconds));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn each() -> impl Iterator<Item = (Motion, u8)> {
        Motion::ALL.into_iter().flat_map(|m| PACES.map(move |p| (m, p)))
    }

    fn within(motion: Motion, p: Pose) -> bool {
        let width = if motion == Motion::Spin { -1.0..=1.0 } else { 0.75..=1.2 };
        p.offset.x.abs() <= 0.25
            && p.offset.y.abs() <= 0.25
            && width.contains(&p.scale.x)
            && (0.75..=1.2).contains(&p.scale.y)
            && p.turn.abs() <= 12.0_f32.to_radians()
            && (0.6..=1.0).contains(&p.light)
    }

    fn apart(a: Pose, b: Pose) -> f32 {
        (a.offset - b.offset).length() + (a.scale - b.scale).length() + (a.turn - b.turn).abs() + (a.light - b.light).abs()
    }

    #[test]
    fn every_motion_stays_within_its_bounds_and_never_goes_below_the_foot() {
        for (motion, pace) in each() {
            for n in 0..20_000 {
                let seconds = f64::from(n) * 0.0137;
                let p = pose(motion, pace, seconds);
                assert!(within(motion, p), "{motion:?} {pace} at {seconds}: {p:?}");
                assert!(p.offset.y <= 0.0, "{motion:?}");
            }
        }
    }

    #[test]
    fn it_starts_at_rest_moves_and_loops_without_a_jump() {
        for (motion, pace) in each() {
            assert!(apart(pose(motion, pace, 0.0), Pose::REST) < 1e-5, "{motion:?} {pace}");
            let round = round(motion) / speed(pace);
            assert!(apart(pose(motion, pace, round - 1e-6), pose(motion, pace, round + 1e-6)) < 1e-3, "{motion:?} {pace}");
            let (mut before, mut far) = (Pose::REST, 0.0_f32);
            for n in 0..=4000 {
                let p = pose(motion, pace, 2.0 * round * f64::from(n) / 4000.0);
                assert!(apart(before, p) < 0.05, "{motion:?} {pace} at step {n}");
                far = far.max(apart(p, Pose::REST));
                before = p;
            }
            assert!(far > 0.04, "{motion:?} moves");
        }
    }

    #[test]
    fn odd_times_and_paces_give_numbers_or_stand_still() {
        for (motion, pace) in each() {
            for seconds in [1e12, 1e300, f64::MAX, -1.0, -1e300, f64::MIN_POSITIVE] {
                assert!(within(motion, pose(motion, pace, seconds)), "{motion:?} {seconds}");
            }
            for seconds in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
                assert_eq!(pose(motion, pace, seconds), Pose::REST);
            }
        }
        for pace in [0, 4, 255] {
            assert_eq!(pose(Motion::Bob, pace, 1.0), Pose::REST);
        }
    }

    #[test]
    fn a_lean_from_the_foot_or_the_top_keeps_that_edge_where_it_is() {
        let at = Rect::from_min_size(pos2(10.0, 20.0), vec2(64.0, 40.0));
        let lean = Pose { turn: 0.1, ..Pose::REST };
        let [_, _, right, left] = corners(at, pivot(Motion::Sway, false), lean);
        assert_eq!((left, right), (at.left_bottom(), at.right_bottom()));
        let [top_left, ..] = corners(at, pivot(Motion::Sway, false), lean);
        assert!(top_left.x > at.left() && top_left.y == at.top());
        // What hangs swings about the middle of its top.
        let [a, b, c, d] = corners(at, pivot(Motion::Sway, true), lean);
        assert!((a + (b - a) / 2.0 - at.center_top()).length() < 1e-4);
        assert!((c + (d - c) / 2.0 - at.center_bottom()).length() > 1.0);
        // Half way round a spin it is mirrored.
        let [a, b, ..] = corners(at, pivot(Motion::Spin, false), pose(Motion::Spin, NORMAL_PACE, 2.0));
        assert!((a.x - at.right()).abs() < 1e-3 && (b.x - at.left()).abs() < 1e-3);
    }

    #[test]
    fn things_do_not_move_in_step() {
        let phases = ["paper-moon-12ab34cd", "lamp-12ab34cd", "lamp-12ab34ce"].map(phase);
        assert!(phases.iter().all(|p| (0.0..100.0).contains(p)));
        assert!(phases[0] != phases[1] && phases[1] != phases[2]);
    }
}

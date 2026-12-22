//! Drawing the auras: the approved "Power-up" shapes and charms (240 x 240
//! around a buddy of 120), varied by each aura's fingerprint. Three layers
//! move against each other, each a still picture.

use banada_core::aura::{Aura, Charm, Colours, Motion, Shape};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Vec2};

use crate::{
    sprite::{self, hex, Pose},
};

/// Room for the glow, in points.
const PAD: f32 = 26.0;
/// The middle of the buddy, which shapes lean around.
const MIDDLE: (f32, f32) = (120.0, 132.0);
/// Where the three charms float.
const CHARMS: [(f32, f32); 3] = [(44.0, 60.0), (198.0, 48.0), (212.0, 120.0)];
const VIEW: [f32; 4] = [0.0, 0.0, 240.0, 240.0];

fn pair(colours: Colours) -> (Color32, Color32) {
    match colours {
        Colours::CyanViolet => (crate::pal::cyan(), crate::pal::violet()),
        Colours::CyanMint => (crate::pal::cyan(), crate::pal::mint()),
        Colours::MintAmber => (crate::pal::mint(), crate::pal::amber()),
        Colours::MintCyan => (crate::pal::mint(), crate::pal::cyan()),
        Colours::AmberCoral => (crate::pal::amber(), crate::pal::coral()),
        Colours::AmberWhite => (crate::pal::amber(), crate::pal::warm_white()),
        Colours::VioletMint => (crate::pal::violet(), crate::pal::mint()),
        Colours::VioletCoral => (crate::pal::violet(), crate::pal::coral()),
    }
}

/// Its two colours, each leaning a little to the other.
pub fn colours(aura: &Aura) -> [Color32; 2] {
    let (a, b) = pair(aura.colours);
    let lean = f32::from(aura.shade) / 100.0;
    [a.lerp_to_gamma(b, lean), b.lerp_to_gamma(a, lean)]
}

fn stroke(d: &str, width: f32, opacity: f32) -> String {
    format!(r#"<path d="{d}" stroke-width="{width:.2}" opacity="{opacity}"/>"#)
}

/// A line through these points.
fn path(points: &[(f32, f32)]) -> String {
    let steps: Vec<String> = points.iter().map(|(x, y)| format!("{x:.1} {y:.1}")).collect();
    format!("M{}", steps.join(" L"))
}

/// The lines of its shape: the first or second colour (0 or 1), and the
/// SVG. `thick`: how much thicker than on the board.
fn lines(aura: &Aura, thick: f32) -> Vec<(usize, String)> {
    let phase = f32::from(aura.phase) / 256.0 * std::f32::consts::TAU;
    let n = usize::from(aura.strands);
    let wave = |i: usize| (phase + i as f32 * 2.0).sin();
    match aura.shape {
        // Two crowns of flame, their points out of step.
        Shape::Flare => [(0, 62.0, 86.0, 2.4, 0.0, n, 1.0), (1, 52.0, 68.0, 1.8, 0.5, n - 2, 0.8)]
            .map(|(colour, inner, outer, width, off, k, opacity): (usize, f32, f32, f32, f32, usize, f32)| {
                let points: Vec<_> = (0..=2 * k)
                    .map(|j| {
                        let a = 192.0 + 156.0 * j as f32 / (2 * k) as f32;
                        let up = (a - 180.0).to_radians().sin();
                        let r = if j % 2 == 0 {
                            inner + 4.0 * up
                        } else {
                            outer + 24.0 * up + 4.0 * (phase + j as f32 + off).sin()
                        };
                        let (sin, cos) = a.to_radians().sin_cos();
                        (120.0 + 0.92 * r * cos, 150.0 + 1.02 * r * sin)
                    })
                    .collect();
                (colour, stroke(&path(&points), width * thick, opacity))
            })
            .into(),
        // Rings running out over the ground, and what they throw up.
        Shape::Shockwave => {
            let rings = [(0, 52.0, 9.0, 2.6, 1.0), (1, 80.0, 14.0, 2.0, 0.78), (0, 108.0, 19.0, 1.5, 0.56)]
                .into_iter()
                .enumerate()
                .map(|(i, (colour, rx, ry, width, opacity))| {
                    let (rx, ry): (f32, f32) = (rx + 4.0 * wave(i), ry + 2.0 * wave(i + 1));
                    let ring = format!(
                        r#"<ellipse cx="120" cy="180" rx="{rx:.1}" ry="{ry:.1}" stroke-width="{:.2}" opacity="{opacity}"/>"#,
                        width * thick
                    );
                    (colour, ring)
                });
            let ticks = [52.0, 84.0, 156.0, 188.0].into_iter().enumerate().map(|(k, x)| {
                let y = 150.0 - (k % 2) as f32 * 16.0;
                let up = 22.0 + (k % 2) as f32 * 10.0 + 4.0 * wave(k);
                ((k + 1) % 2, stroke(&path(&[(x, y), (x, y - up)]), 1.8 * thick, 0.8))
            });
            rings.chain(ticks).collect()
        }
        Shape::Bolts => [
            (0, [(52.0, 34.0), (66.0, 82.0), (48.0, 88.0), (72.0, 150.0)], 2.4, 1.0),
            (1, [(190.0, 44.0), (174.0, 86.0), (192.0, 92.0), (170.0, 142.0)], 2.2, 0.9),
            (1, [(30.0, 96.0), (40.0, 122.0), (30.0, 126.0), (42.0, 156.0)], 1.6, 0.7),
            (0, [(212.0, 104.0), (202.0, 128.0), (212.0, 132.0), (200.0, 160.0)], 1.6, 0.7),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (colour, mut points, width, opacity))| {
            // Only the knees move: each bolt starts and ends where it should.
            for (j, point) in points.iter_mut().enumerate().skip(1).take(2) {
                let at = phase + 1.7 * i as f32 + 2.0 * j as f32;
                point.0 += 4.0 * at.sin();
                point.1 += 4.0 * at.cos();
            }
            (colour, stroke(&path(&points), width * thick, opacity))
        })
        .collect(),
        // Snow driven sideways.
        Shape::Blizzard => {
            let slope = -0.22 + f32::from(aura.tilt) / 150.0;
            (0..n + 3)
                .map(|i| {
                    let y = 34.0 + 148.0 * i as f32 / (n + 2) as f32;
                    let len = 40.0 + 50.0 * (phase + 2.3 * i as f32).sin().abs();
                    let x = 20.0 + 90.0 * (2.0 * phase + 1.3 * i as f32).sin().abs() + (i % 2) as f32 * 60.0;
                    let x = x.min(214.0 - len);
                    let width = 2.2 - (i % 3) as f32 * 0.3;
                    (i % 2, stroke(&path(&[(x, y), (x + len, y + slope * len)]), width * thick, 0.9))
                })
                .collect()
        }
    }
}

/// A charm around the origin.
fn charm(charm: Charm) -> &'static str {
    match charm {
        Charm::Fish => r#"<path d="M0 0 Q6 -5.4 13.2 0 Q6 5.4 0 0 Z M13.2 0 L18 -3.6 V3.6 Z"/>"#,
        Charm::Stars => r#"<path d="M0 -9 L2.5 -2.5 L9 0 L2.5 2.5 L0 9 L-2.5 2.5 L-9 0 L-2.5 -2.5 Z"/>"#,
        Charm::Embers => r#"<path d="M0 -10 Q7 -1 4.5 4.5 Q2.5 8.5 0 8.5 Q-5.5 8.5 -4.5 3 Q-3.5 -2 0 -10 Z"/>"#,
        Charm::Steam => r#"<path d="M-6 8 Q-12 0 -6 -6 Q0 -12 -4 -18 M6 8 Q0 0 6 -6 Q12 -12 8 -18"/>"#,
        // Not on the board, which only names it.
        Charm::Snowflakes => {
            r#"<path d="M0 -9 V9 M-7.8 -4.5 L7.8 4.5 M-7.8 4.5 L7.8 -4.5 M-2.5 -8 L0 -5.5 L2.5 -8 M-2.5 8 L0 5.5 L2.5 8"/>"#
        }
    }
}

/// One of its three layers: the shape's lines in the first colour, those in
/// the second, and the charms.
fn layer(aura: &Aura, i: usize, thick: f32) -> String {
    let colours = colours(aura);
    let body: String = if i < 2 {
        let shape: String = lines(aura, thick).into_iter().filter(|(colour, _)| *colour == i).map(|(_, line)| line).collect();
        // The ground stays level, and the blizzard leans by its slant instead.
        let turn = if matches!(aura.shape, Shape::Shockwave | Shape::Blizzard) { 0 } else { aura.tilt };
        format!(r#"<g stroke="{}" transform="rotate({turn} {} {})">{shape}</g>"#, hex(colours[i]), MIDDLE.0, MIDDLE.1)
    } else {
        let one = |(n, (x, y)): (usize, &(f32, f32))| {
            let color = hex(colours[n % 2]);
            format!(r#"<g transform="translate({x} {y})" stroke="{color}" stroke-width="{:.2}">{}</g>"#, 1.8 * thick, charm(aura.charm))
        };
        CHARMS.iter().enumerate().map(one).collect()
    };
    format!(r#"<g fill="none" stroke-linecap="round" stroke-linejoin="round">{body}</g>"#)
}

/// How far a layer is from where it is drawn (as a part of the buddy's
/// size), and how visible it is, after `time` seconds.
fn shift(aura: &Aura, i: usize, time: f64) -> (Vec2, f32) {
    let pace = f32::from(aura.pace);
    // Counted in turns, so a PC that has been on for weeks still moves smoothly.
    let beat = |per_second: f32| {
        let turns = time * f64::from(per_second) + f64::from(aura.phase) / 256.0;
        turns.fract() as f32 * std::f32::consts::TAU
    };
    match (aura.motion, i) {
        (Motion::Bounce, _) => {
            let hop = (beat(0.25 + 0.1 * pace) + i as f32 * 0.7).sin().abs();
            (vec2(0.0, -0.05 * hop), 1.0)
        }
        // The two colours flicker against each other.
        (Motion::Drift, 0 | 1) => {
            let side = if i == 0 { 1.0 } else { -1.0 };
            let y = 0.022 * side * beat(0.3 + 0.15 * pace).sin();
            let flicker = 0.22 * side * beat(0.7 + 0.25 * pace).sin();
            (vec2(0.0, y), 0.78 + flicker)
        }
        (Motion::Shimmer, 0 | 1) => {
            let s = 0.3 * beat(0.25).sin();
            (Vec2::ZERO, 0.7 + if i == 0 { s } else { -s })
        }
        _ => (vec2(0.0, 0.02 * beat(0.2).sin()), 1.0),
    }
}

/// How soon to draw again for its motion to look smooth, in seconds.
pub fn next_frame(aura: &Aura) -> f64 {
    if aura.motion == Motion::Bounce { 0.04 } else { 0.07 }
}

/// Paint the aura of a buddy `size` points square whose drawing stands on
/// `foot`. `time` moves it (`None`: it keeps still). `bright`: an elder's.
pub fn paint_aura(painter: &Painter, aura: &Aura, foot: Pos2, size: f32, alpha: f32, time: Option<f64>, bright: bool) {
    let aura = aura.tidy();
    let first = colours(&aura)[0];
    // Thicker when small, like the buddies.
    let thick = (100.0 / size).clamp(1.0, 1.8);
    let blur = if bright { 11.0 } else { 6.0 };
    let rect = Rect::from_min_size(pos2(foot.x - size, foot.y - 1.6 * size), Vec2::splat(2.0 * size));
    for i in 0..3 {
        let (by, seen) = time.map_or((Vec2::ZERO, 1.0), |t| shift(&aura, i, t));
        // Not quite 1 while it moves: an unscaled picture snaps to whole
        // pixels, and would creep in steps.
        let scale = Vec2::splat(if time.is_some() { 1.0001 } else { 1.0 });
        let pose = Pose { alpha: alpha * seen, scale, ..Pose::default() };
        let key = format!("aura{i}{bright}{aura:?}");
        sprite::paint(painter, &key, VIEW, PAD, rect.translate(by * size), pose, |f| f.glow(blur, first, &layer(&aura, i, thick)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(svg: &str) -> usize {
        sprite::render(VIEW, svg, [120, 120]).expect("valid SVG").chunks(4).filter(|p| p[3] > 0).count()
    }

    fn picture(aura: &Aura) -> Vec<u8> {
        let body: String = (0..3).map(|i| layer(aura, i, 1.0)).collect();
        sprite::render(VIEW, &body, [120, 120]).expect("valid SVG")
    }

    #[test]
    fn every_shape_and_charm_draws() {
        for &shape in Shape::ALL {
            for &charm in Charm::ALL {
                let aura = Aura { shape, charm, ..Aura::of("x") }.tidy();
                for i in 0..3 {
                    let lit = lit(&layer(&aura, i, 1.6));
                    assert!(lit > 60, "{shape:?} {charm:?} layer {i}: {lit}");
                }
            }
        }
    }

    #[test]
    fn the_fingerprint_shows() {
        for &shape in Shape::ALL {
            let with = |id| Aura { colours: Colours::VioletMint, shape, charm: Charm::Stars, ..Aura::of(id) }.tidy();
            let (one, two) = (picture(&with("one")), picture(&with("two")));
            let changed = one.chunks(4).zip(two.chunks(4)).filter(|(a, b)| a != b).count();
            assert!(changed > 200, "{shape:?}: only {changed} pixels differ");
        }
    }

    #[test]
    fn it_moves_a_little_and_never_far() {
        for &motion in Motion::ALL {
            let aura = Aura { motion, pace: 3, ..Aura::of("x") };
            for i in 0..3 {
                let places: Vec<_> = (0..200).map(|t| shift(&aura, i, 1.0e7 + f64::from(t) * 0.1)).collect();
                assert!(places.iter().all(|(by, seen)| by.length() < 0.1 && (0.39..=1.001).contains(seen)), "{motion:?} {i}");
                assert!(places.iter().any(|p| *p != places[0]), "{motion:?} {i} stands still");
            }
        }
    }
}

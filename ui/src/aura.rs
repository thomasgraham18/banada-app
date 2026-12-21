//! Drawing the auras: the approved "Everybody gets an aura" board's shapes
//! and charms (240 x 240 around a buddy of 120), varied by each aura's
//! fingerprint. Three layers move against each other, each a still picture.

use banada_core::aura::{Aura, Charm, Colours, Motion, Shape};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Vec2};

use crate::{
    sprite::{self, hex, Pose},
    tokens::*,
};

/// Room for the glow, in points.
const PAD: f32 = 26.0;
/// The middle of the buddy, which shapes lean around.
const MIDDLE: (f32, f32) = (120.0, 132.0);
/// Where the three charms float.
const CHARMS: [(f32, f32); 3] = [(36.0, 70.0), (206.0, 96.0), (196.0, 30.0)];
const VIEW: [f32; 4] = [0.0, 0.0, 240.0, 240.0];

fn pair(colours: Colours) -> (Color32, Color32) {
    match colours {
        Colours::CyanViolet => (CYAN, VIOLET),
        Colours::CyanMint => (CYAN, MINT),
        Colours::MintAmber => (MINT, AMBER),
        Colours::MintCyan => (MINT, CYAN),
        Colours::AmberCoral => (AMBER, CORAL),
        Colours::AmberWhite => (AMBER, WARM_WHITE),
        Colours::VioletMint => (VIOLET, MINT),
        Colours::VioletCoral => (VIOLET, CORAL),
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

/// The lines of its shape: the first or second colour (0 or 1), and the
/// SVG. `thick`: how much thicker than on the board.
fn lines(aura: &Aura, thick: f32) -> Vec<(usize, String)> {
    let phase = f32::from(aura.phase) / 256.0 * std::f32::consts::TAU;
    let n = usize::from(aura.strands);
    let wave = |i: usize| (phase + i as f32 * 2.0).sin();
    let along = |i: usize| i as f32 / (n.max(2) - 1) as f32;
    match aura.shape {
        Shape::Curtain => (0..n)
            .map(|i| {
                let x = 40.0 + 160.0 * along(i);
                let top = 14.0 + (i % 3) as f32 * 10.0 + 5.0 * wave(i);
                let sway = 12.0 + 4.0 * (phase + i as f32).cos();
                (i % 2, stroke(&format!("M{x:.1} {top:.1} q{sway:.1} 18 0 34 q-{sway:.1} 18 0 34 q10 14 2 28"), 2.2 * thick, 0.85))
            })
            .collect(),
        Shape::Halo => {
            let ring = format!(
                r#"<ellipse cx="120" cy="58" rx="{:.1}" ry="{:.1}" stroke-width="{:.2}"/>"#,
                42.0 + 4.0 * wave(0),
                10.0 + 2.0 * wave(1),
                2.4 * thick
            );
            let rays = (0..n).map(|i| {
                let (sin, cos) = (200.0 + 140.0 * along(i)).to_radians().sin_cos();
                let to = 106.0 + (i % 2) as f32 * 10.0 + 5.0 * wave(i);
                let at = |r: f32| format!("{:.1} {:.1}", 120.0 + r * cos, 135.0 + r * sin);
                (i % 2, stroke(&format!("M{} L{}", at(92.0), at(to)), 2.0 * thick, 1.0))
            });
            std::iter::once((0, ring)).chain(rays).collect()
        }
        Shape::Rings => [(0, 106.0, 26.0, -14, 2.2, 1.0), (1, 96.0, 20.0, 12, 1.8, 0.85)]
            .map(|(i, rx, ry, turn, width, opacity)| {
                let (rx, ry) = (rx + 5.0 * wave(i), ry + 5.0 * wave(i + 1));
                let ring = format!(
                    r#"<ellipse cx="120" cy="132" rx="{rx:.1}" ry="{ry:.1}" transform="rotate({turn} 120 132)" stroke-width="{:.2}" opacity="{opacity}"/>"#,
                    width * thick
                );
                (i, ring)
            })
            .into(),
        Shape::Ribbons => {
            let (a, b) = (14.0 * wave(0), 14.0 * wave(1));
            let ribbon = |from: &str, (x1, y1): (f32, f32), (x2, y2): (f32, f32), to: &str| {
                format!("M{from} C{:.1} {:.1} {:.1} {:.1} {to}", x1 + a, y1 + b, x2 + b, y2 + a)
            };
            vec![
                (0, stroke(&ribbon("16 206", (70.0, 110.0), (170.0, 200.0), "226 46"), 2.4 * thick, 1.0)),
                (1, stroke(&ribbon("30 222", (90.0, 140.0), (180.0, 210.0), "232 80"), 1.8 * thick, 0.85)),
            ]
        }
    }
}

/// A charm around the origin.
fn charm(charm: Charm) -> &'static str {
    match charm {
        Charm::Fish => r#"<path d="M0 0 Q6 -5.4 13.2 0 Q6 5.4 0 0 Z M13.2 0 L18 -3.6 V3.6 Z"/>"#,
        Charm::Stars => r#"<path d="M0 -9 L2.5 -2.5 L9 0 L2.5 2.5 L0 9 L-2.5 2.5 L-9 0 L-2.5 -2.5 Z"/>"#,
        Charm::Hearts => r#"<path d="M0 7 L-7 0 Q-10 -6 -5 -8 Q-1 -9 0 -4 Q1 -9 5 -8 Q10 -6 7 0 Z"/>"#,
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
        format!(r#"<g stroke="{}" transform="rotate({} {} {})">{shape}</g>"#, hex(colours[i]), aura.tilt, MIDDLE.0, MIDDLE.1)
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
        (Motion::Drift, 0 | 1) => {
            let x = 0.055 * beat(0.06 + 0.03 * pace).sin();
            (vec2(if i == 0 { x } else { -x }, 0.0), 1.0)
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

//! The middle of the page: a big pink neon cube, which is what is tapped, in a
//! ring of light with one stretch for each thing the village can build. A
//! stretch lights up once its building stands.

use banada_ui::sticker::{self, Sticker};
use eframe::egui::{epaint, Shape};

use super::super::*;
use crate::games::bricks::Landmark;

/// Pink, the same in every theme's way (it is Igloo 21's colour too).
pub(super) fn pink() -> Color32 {
    kit::pal::cards()
}

/// How many cracks there are to show.
pub(super) const CRACKS: u32 = 6;

/// Each crack, as shares of the cube's radius from its middle.
const CRACK_LINES: [&[(f32, f32)]; CRACKS as usize] = [
    &[(0.15, -0.93), (0.22, -0.70), (0.08, -0.55), (0.20, -0.34)],
    &[
        (0.87, -0.12),
        (0.60, -0.04),
        (0.52, 0.16),
        (0.30, 0.20),
        (0.22, 0.42),
    ],
    &[(0.22, -0.70), (0.42, -0.60)],
    &[(0.52, 0.16), (0.66, 0.34)],
    &[
        (-0.87, 0.20),
        (-0.62, 0.14),
        (-0.50, 0.34),
        (-0.30, 0.30),
        (-0.20, 0.50),
    ],
    &[(-0.50, 0.34), (-0.56, 0.55)],
];

/// A tube of light along `points`.
fn tube(painter: &Painter, points: Vec<Pos2>, closed: bool, wide: f32, strength: f32) {
    let glow = kit::look().glow * strength;
    let line = |points: Vec<Pos2>, stroke: Stroke| {
        if closed {
            Shape::closed_line(points, stroke)
        } else {
            Shape::line(points, stroke)
        }
    };
    for (grow, alpha) in [(3.4, 0.05), (2.2, 0.09), (1.2, 0.16), (0.55, 0.3)] {
        painter.add(line(
            points.clone(),
            Stroke::new(
                wide * (1.0 + grow),
                pink().gamma_multiply((alpha * glow).min(1.0)),
            ),
        ));
    }
    painter.add(line(points.clone(), Stroke::new(wide, pink())));
    // The bright middle of the tube.
    if !kit::look().light {
        painter.add(line(
            points,
            Stroke::new(wide * 0.34, pink().lerp_to_gamma(Color32::WHITE, 0.85)),
        ));
    }
}

/// The cube of radius `r` about `middle`, `squash` times as wide and as tall
/// (it gives from its bottom corner), with `cracks` of its cracks showing.
/// `bright`: how strongly it glows.
pub(super) fn paint(
    painter: &Painter,
    middle: Pos2,
    r: f32,
    squash: Vec2,
    cracks: u32,
    bright: f32,
) {
    let foot = middle.y + r;
    let at = |x: f32, y: f32| pos2(middle.x + x * r * squash.x, foot + (y - 1.0) * r * squash.y);
    const X: f32 = 0.87;
    let (top, right_up, right_down) = (at(0.0, -1.0), at(X, -0.5), at(X, 0.5));
    let (bottom, left_down, left_up, centre) =
        (at(0.0, 1.0), at(-X, 0.5), at(-X, -0.5), at(0.0, 0.0));
    // Its light on the ground.
    for i in 0..10 {
        let (grow, alpha) = (1.2 - 0.08 * i as f32, 0.016);
        painter.add(Shape::ellipse_filled(
            pos2(middle.x, foot + r * 0.17),
            vec2(r * grow, r * 0.13 * grow),
            pink().gamma_multiply(alpha * bright),
        ));
    }
    for (face, alpha) in [
        ([top, right_up, centre, left_up], 0.26),
        ([left_up, centre, bottom, left_down], 0.15),
        ([centre, right_up, right_down, bottom], 0.08),
    ] {
        painter.add(Shape::convex_polygon(
            face.to_vec(),
            pink().gamma_multiply(alpha),
            Stroke::NONE,
        ));
    }
    let wide = (r * 0.034).max(3.0);
    tube(
        painter,
        vec![top, right_up, right_down, bottom, left_down, left_up],
        true,
        wide,
        bright,
    );
    tube(
        painter,
        vec![left_up, centre, right_up],
        false,
        wide,
        bright,
    );
    tube(painter, vec![centre, bottom], false, wide, bright);
    for corner in [left_up, centre, right_up, bottom] {
        painter.circle_filled(corner, wide / 2.0, pink());
    }
    for line in CRACK_LINES.iter().take(cracks as usize) {
        tube(
            painter,
            line.iter().map(|&(x, y)| at(x, y)).collect(),
            false,
            (r * 0.012).max(1.5),
            bright,
        );
    }
}

/// A small one, flying off as the cube bursts.
pub(super) fn chip(painter: &Painter, middle: Pos2, r: f32, alpha: f32) {
    let at = |x: f32, y: f32| middle + vec2(x, y) * r;
    let colour = pink().gamma_multiply(alpha);
    let stroke = Stroke::new((r * 0.12).max(1.0), colour);
    painter.add(Shape::closed_line(
        vec![
            at(0.0, -1.0),
            at(0.87, -0.5),
            at(0.87, 0.5),
            at(0.0, 1.0),
            at(-0.87, 0.5),
            at(-0.87, -0.5),
        ],
        stroke,
    ));
    painter.add(Shape::line(
        vec![at(-0.87, -0.5), at(0.0, 0.0), at(0.87, -0.5)],
        stroke,
    ));
    painter.line_segment([at(0.0, 0.0), at(0.0, 1.0)], stroke);
}

/// Twinkles inside the cube, at `time` seconds.
pub(super) fn glints(painter: &Painter, middle: Pos2, r: f32, time: f64) {
    for (i, (x, y)) in [(-0.45, -0.28), (0.5, 0.35), (0.1, -0.62)]
        .into_iter()
        .enumerate()
    {
        let k = ((time * 1.3 + i as f64 * 1.7).sin() as f32 * 0.5 + 0.5).powi(3);
        let (at, long) = (middle + vec2(x, y) * r, r * (0.025 + 0.04 * k));
        let line = Stroke::new(
            (r * 0.012).max(1.0),
            Color32::WHITE.gamma_multiply(0.3 + 0.6 * k),
        );
        painter.line_segment([at - vec2(long, 0.0), at + vec2(long, 0.0)], line);
        painter.line_segment([at - vec2(0.0, long), at + vec2(0.0, long)], line);
    }
}

/// Where the cube and the ring go in `area`.
#[derive(Clone, Copy)]
pub(super) struct Round {
    pub middle: Pos2,
    /// The cube's radius.
    pub cube: f32,
    /// The ring's.
    pub ring: f32,
    /// Across a building's round badge.
    pub badge: f32,
}

impl Round {
    /// The largest that fits `area`, with a ring of `most` points at most.
    pub fn fit(area: Rect, most: f32) -> Round {
        let half = area.width().min(area.height()) / 2.0;
        let ring = (half / 1.13).min(most).max(60.0);
        Round {
            middle: area.center(),
            cube: ring * 0.62,
            ring,
            badge: ring * 0.24,
        }
    }

    /// The middle of the `i`th of `n` stretches, clockwise from the top.
    fn angle(i: usize, n: usize) -> f32 {
        -std::f32::consts::FRAC_PI_2 + (i as f32 + 0.5) / n as f32 * std::f32::consts::TAU
    }

    fn on(&self, angle: f32) -> Pos2 {
        self.middle + vec2(angle.cos(), angle.sin()) * self.ring
    }

    /// Where the `i`th badge of `n` is.
    pub fn badge_rect(&self, i: usize, n: usize) -> Rect {
        Rect::from_center_size(self.on(Self::angle(i, n)), Vec2::splat(self.badge))
    }

    /// The `i`th of `n`: its stretch of the ring and its badge.
    pub fn paint_stretch(
        &self,
        painter: &Painter,
        i: usize,
        n: usize,
        landmark: Landmark,
        built: bool,
        next: bool,
    ) {
        let each = std::f32::consts::TAU / n as f32;
        let (from, gap) = (Self::angle(i, n) - each / 2.0, each * 0.1);
        let points: Vec<Pos2> = (0..=16)
            .map(|p| self.on(from + gap + (each - 2.0 * gap) * p as f32 / 16.0))
            .collect();
        let dim = kit::look().line.gamma_multiply(0.45);
        let colour = if built {
            kit::pal::mint()
        } else if next {
            kit::pal::amber()
        } else {
            dim
        };
        let wide = (self.ring * 0.036).max(3.0);
        if built {
            kit::paint::neon_line(painter, points, wide, colour);
        } else if next {
            painter.extend(Shape::dashed_line(
                &points,
                Stroke::new(wide * 0.6, colour),
                wide,
                wide * 0.8,
            ));
        } else {
            painter.add(Shape::line(points, Stroke::new(wide, colour)));
        }

        let badge = self.badge_rect(i, n);
        let (at, radius) = (badge.center(), badge.width() / 2.0);
        painter.circle_filled(at, radius, kit::look().surface);
        // Amber on one that stands is the next of its kind (a guest igloo).
        let edge = if next { kit::pal::amber() } else { colour };
        if built || next {
            kit::paint::neon_circle(painter, at, radius, 2.0, edge);
        } else {
            painter.circle_stroke(at, radius, epaint::Stroke::new(1.5, edge));
        }
        let what = picture(landmark);
        let size = what.size();
        let size = size * (badge.width() * 0.74 / size.x.max(size.y));
        let alpha = if built {
            1.0
        } else if next {
            0.6
        } else {
            0.22
        };
        sticker::paint_in(
            painter,
            Rect::from_center_size(at, size),
            what,
            kit::sprite::Pose {
                alpha,
                ..Default::default()
            },
        );
    }
}

fn picture(l: Landmark) -> Sticker {
    match l {
        Landmark::Igloo => Sticker::IglooAwake,
        Landmark::Lanterns => Sticker::Lantern,
        Landmark::Hut => Sticker::PlaceFishingHut,
        Landmark::Guests => Sticker::LittleCyan,
        Landmark::Depot => Sticker::PlaceDepot,
        Landmark::Cocoa => Sticker::PlaceCocoa,
        Landmark::Rink => Sticker::PlaceRink,
        Landmark::Lighthouse => Sticker::PlaceLighthouse,
        Landmark::HotSpring => Sticker::PlaceHotSpring,
        Landmark::Tower => Sticker::PlaceTower,
    }
}

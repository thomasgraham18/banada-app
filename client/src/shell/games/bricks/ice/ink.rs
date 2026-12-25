//! The colours of the ice, and the few shapes used all over it. The ice is a
//! night scene in every look, as the card tables are.

use banada_ui::{accent, pal};
use eframe::egui::{vec2, Color32, Painter, Pos2, Shape, Stroke, Vec2};

/// `#rrggbb`.
pub(super) fn rgb(c: u32) -> Color32 {
    let [_, r, g, b] = c.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub(super) fn pink() -> Color32 {
    rgb(0x00ff_6fb5)
}

/// The colours loose bricks come in.
pub(super) fn mixed() -> [Color32; 7] {
    [accent(), pal::mint(), pal::amber(), pal::violet(), pink(), rgb(0x006f_b1ff), pal::coral()]
}

/// What a face of a brick shows: `color` this far (0 to 1) out of the night.
pub(super) fn shade(color: Color32, far: f32) -> Color32 {
    let night = rgb(0x0009_0d24);
    let far = (far * 40.0).round() / 40.0;
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * far).round() as u8;
    Color32::from_rgb(mix(night.r(), color.r()), mix(night.g(), color.g()), mix(night.b(), color.b()))
}

pub(super) fn faded(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha.clamp(0.0, 1.0))
}

pub(super) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub(super) fn oval(middle: Pos2, r: Vec2) -> Vec<Pos2> {
    (0..24).map(|i| i as f32 / 24.0 * std::f32::consts::TAU).map(|a| middle + vec2(a.cos() * r.x, a.sin() * r.y)).collect()
}

pub(super) fn spot(painter: &Painter, middle: Pos2, r: Vec2, color: Color32) {
    painter.add(Shape::convex_polygon(oval(middle, r), color, Stroke::NONE));
}

/// Glow without a blur: wider and fainter lines under the line itself.
pub(super) fn neon(painter: &Painter, points: Vec<Pos2>, closed: bool, color: Color32, layers: &[(f32, f32)]) {
    for &(width, alpha) in layers {
        let stroke = Stroke::new(width, faded(color, alpha));
        painter.add(if closed { Shape::closed_line(points.clone(), stroke) } else { Shape::line(points.clone(), stroke) });
    }
}

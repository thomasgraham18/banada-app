//! A free place in the yard, as Arrange shows it: a dashed ellipse on the
//! snow with a plus in it.

use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

use super::{places, spots::Spot, Layout};

/// How a place stands to what is being moved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// Nothing is being moved.
    Free,
    /// It can't go here.
    Barred,
    /// It can.
    Lit,
    /// It goes here if let go, or it is what was picked.
    Aimed,
}

/// The ground a place takes, on screen.
pub fn marker_rect(layout: &Layout, spot: Spot) -> Rect {
    let at = places::spot(spot);
    let width = at.width * layout.per_unit(at.y) * 0.75;
    let height = width * if spot == Spot::IceRink { 0.26 } else { 0.4 };
    Rect::from_center_size(layout.to_screen(at.group, at.x, at.y) - vec2(0.0, height * 0.25), vec2(width, height))
}

pub fn paint_marker(painter: &Painter, rect: Rect, colour: Color32, mark: Mark) {
    let (fill, line, width) = match mark {
        Mark::Free => (0.08, 1.0, 1.5),
        Mark::Barred => (0.0, 0.35, 1.0),
        Mark::Lit => (0.3, 1.0, 3.0),
        Mark::Aimed => (0.6, 1.0, 4.0),
    };
    let ink = colour.gamma_multiply(line);
    let ring: Vec<Pos2> = (0..=48)
        .map(|i| {
            let (sin, cos) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
            pos2(rect.center().x + cos * rect.width() / 2.0, rect.center().y + sin * rect.height() / 2.0)
        })
        .collect();
    painter.add(Shape::convex_polygon(ring[..48].to_vec(), colour.gamma_multiply(fill), Stroke::NONE));
    painter.extend(Shape::dashed_line(&ring, Stroke::new(width, ink), 7.0, 5.0));
    let arm = (rect.height() * 0.22).clamp(3.0, 9.0);
    let c = rect.center();
    painter.line_segment([c - vec2(arm, 0.0), c + vec2(arm, 0.0)], Stroke::new(width, ink));
    painter.line_segment([c - vec2(0.0, arm), c + vec2(0.0, arm)], Stroke::new(width, ink));
}

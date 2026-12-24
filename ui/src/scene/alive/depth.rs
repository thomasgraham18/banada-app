//! How far each height of the picture moves as the view does: the near ground
//! most, the far shore hardly, the sky a little the other way. It goes by
//! height alone, so a thing and the ground under it move together.

use eframe::egui::{vec2, Vec2};

use super::super::layout::Layout;

/// The most anything moves, in points, to either side of the middle.
pub(super) const MOST: f32 = 24.0;
/// Down the picture: how far down (a share of it), and how much of `reach`.
const BY_HEIGHT: [(f32, f32); 6] = [(0.0, -0.3), (0.19, -0.15), (0.32, 0.12), (0.43, 0.3), (0.67, 0.62), (1.0, 1.0)];
/// Up and down it moves much less.
const UPRIGHT: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Depth {
    view: Vec2,
    top: f32,
    height: f32,
    reach: f32,
}

impl Depth {
    pub(super) fn new(layout: &Layout, view: Vec2) -> Depth {
        Depth { view, top: layout.scene.top(), height: layout.scene.height().max(1.0), reach: (34.0 * layout.scale).min(MOST) }
    }

    /// How far what is at height `y` on screen is moved.
    pub fn at(&self, y: f32) -> Vec2 {
        if self.reach == 0.0 {
            return Vec2::ZERO;
        }
        let down = ((y - self.top) / self.height).clamp(0.0, 1.0);
        let next = BY_HEIGHT.iter().position(|&(at, _)| at >= down).unwrap_or(BY_HEIGHT.len() - 1).max(1);
        let ((a, from), (b, to)) = (BY_HEIGHT[next - 1], BY_HEIGHT[next]);
        let share = from + (to - from) * ((down - a) / (b - a)).clamp(0.0, 1.0);
        vec2(-self.view.x, -self.view.y * UPRIGHT) * self.reach * share
    }
}

//! Nana Moss's stall: the whole kitchen as one shop of neon blocks. Its sign
//! and hanging blocks over everyone, block posts at the sides, and under the
//! line the counter, with a bay for each treat. Also the lantern and the treat
//! jar, built of the same blocks.
//!
//! Everything here only makes shapes: the page decides where they stand.

use super::*;
use eframe::egui::{epaint::Shape, StrokeKind};

/// One block seen a little from above and the right: see-through faces, a
/// bright edge and a faint grid. `place` is its front (units), `deep` how far
/// it goes back, `grid` the size of the squares on it (0: none) and `fill` how
/// much of its colour its front takes.
fn block(out: &mut Vec<Shape>, fit: Fit, place: Rect, color: Color32, deep: f32, grid: f32, fill: f32) {
    let front = fit.rect(place.left(), place.top(), place.width(), place.height());
    let back = vec2(fit.len(deep), -fit.len(deep * 0.7));
    let edge = Stroke::new(fit.len(2.0).max(1.0), color);
    let top = vec![front.left_top(), front.left_top() + back, front.right_top() + back, front.right_top()];
    out.push(Shape::convex_polygon(top, color.gamma_multiply((fill + 0.2).min(1.0)), edge));
    let side = vec![front.right_top(), front.right_top() + back, front.right_bottom() + back, front.right_bottom()];
    out.push(Shape::convex_polygon(side, color.gamma_multiply(fill * 0.5), edge));
    out.push(Shape::rect_filled(front, 0.0, kit::look().ground));
    out.push(Shape::rect_filled(front, 0.0, color.gamma_multiply(fill)));
    if grid > 0.0 {
        let line = Stroke::new(1.0, color.gamma_multiply(0.28));
        let mut x = grid;
        while x < place.width() - 4.0 {
            out.push(Shape::vline(fit.pos(place.left() + x, 0.0).x, front.y_range(), line));
            x += grid;
        }
        let mut y = grid;
        while y < place.height() - 4.0 {
            out.push(Shape::hline(front.x_range(), fit.pos(0.0, place.top() + y).y, line));
            y += grid;
        }
    }
    out.push(Shape::rect_stroke(front, 0.0, edge, StrokeKind::Middle));
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Where the stall stands, in units.
#[derive(Clone, Copy)]
pub(super) struct Stall {
    pub small: bool,
    pub width: f32,
    /// The counter's top, where the line runs.
    pub line: f32,
    /// The sign's top and height.
    pub sign: (f32, f32),
    /// The counter is at least this deep.
    pub counter: f32,
}

impl Stall {
    pub fn post(&self) -> f32 {
        if self.small { 18.0 } else { 40.0 }
    }

    /// Under the sign and its hanging blocks.
    pub fn roof(&self) -> f32 {
        self.sign.0 + self.sign.1 + if self.small { 34.0 } else { 60.0 }
    }

    /// The posts and the sign, behind everyone.
    pub fn frame(&self, fit: Fit) -> Vec<Shape> {
        let mut out = Vec::new();
        let (post, (top, high)) = (self.post(), self.sign);
        let tall = if self.small { 52.0 } else { 75.0 };
        let violet = kit::pal::violet();
        // Pink, from the theme's own colours: coral is kept for the one button.
        let pink = kit::pal::error().lerp_to_gamma(violet, 0.3);
        // Block on block, from the counter up.
        for x in [0.0, self.width - post - 8.0] {
            let mut y = self.line - tall;
            while y > top + high - tall {
                block(&mut out, fit, at(x, y, post - 6.0, tall), violet, post * 0.3, 0.0, 0.16);
                y -= tall;
            }
        }
        // A row of hanging blocks in two colours under the sign.
        let (most, hang) = if self.small { (88.0, 20.0) } else { (124.0, 38.0) };
        let count = (self.width / most).round().max(4.0);
        let each = (self.width - 12.0) / count;
        for i in 0..count as usize {
            let color = if i % 2 == 0 { pink } else { kit::accent() };
            block(&mut out, fit, at(i as f32 * each, top + high, each, hang), color, 12.0, 0.0, 0.5);
        }
        for i in (0..count as usize).step_by(2) {
            block(&mut out, fit, at(i as f32 * each + each * 0.22, top + high + hang, each * 0.56, hang * 0.45), pink, 8.0, 0.0, 0.5);
        }
        block(&mut out, fit, at(0.0, top, self.width - 12.0, high), pink, 14.0, 0.0, 0.08);
        out
    }

    /// The counter's front down to `foot`, with a bay round each of `bays`
    /// (left edge and width).
    pub fn counter(&self, fit: Fit, foot: f32, bays: [(f32, f32); 3]) -> Vec<Shape> {
        let mut out = Vec::new();
        let amber = kit::pal::amber();
        let grid = if self.small { 40.0 } else { 62.0 };
        block(&mut out, fit, at(0.0, self.line + 6.0, self.width - 14.0, foot - self.line - 6.0), amber, 14.0, grid, 0.07);
        let edge = Stroke::new(fit.len(2.0).max(1.0), amber.gamma_multiply(0.55));
        for (left, wide) in bays {
            let bay = fit.rect(left, self.line + 16.0, wide, foot - self.line - 28.0);
            out.push(Shape::rect_filled(bay, fit.len(4.0), kit::look().ground));
            out.push(Shape::rect_stroke(bay, fit.len(4.0), edge, StrokeKind::Inside));
        }
        out
    }
}

/// A lantern on its cord from `roof`, its lamp's left corner at `x`, `y`.
pub(super) fn lantern(painter: &Painter, fit: Fit, x: f32, roof: f32, y: f32, k: f32) {
    let amber = kit::pal::amber();
    let glow = kit::look().glow;
    let middle = fit.pos(x + 18.0 * k, y + 20.0 * k);
    for radius in [80.0, 44.0] {
        painter.circle_filled(middle, fit.len(radius * k), amber.gamma_multiply(0.09 * glow));
    }
    painter.vline(middle.x, fit.pos(0.0, roof).y..=fit.pos(0.0, y).y, Stroke::new(fit.len(2.0).max(1.0), kit::pal::violet()));
    let mut out = Vec::new();
    block(&mut out, fit, at(x, y, 36.0 * k, 42.0 * k), amber, 10.0 * k, 18.0 * k, 0.8);
    block(&mut out, fit, at(x - 8.0 * k, y - 12.0 * k, 52.0 * k, 12.0 * k), kit::pal::violet(), 13.0 * k, 0.0, 0.4);
    block(&mut out, fit, at(x - 3.0 * k, y + 42.0 * k, 42.0 * k, 9.0 * k), kit::pal::violet(), 12.0 * k, 0.0, 0.4);
    painter.extend(out);
}

/// How tall the block jar is at `k` = 1, lid and all.
pub(super) const JAR_TALL: f32 = 268.0;
/// The most treats seen through the glass.
const SEEN: usize = 20;

/// The treat jar standing on `foot` about `x`: what is in it shows.
pub(super) fn jar(fit: Fit, x: f32, foot: f32, k: f32, treats: u32) -> (Rect, Vec<Shape>) {
    let (wide, high) = (174.0 * k, 200.0 * k);
    let left = x - wide / 2.0;
    let (glass, lid) = (kit::accent(), kit::pal::amber());
    let mut out = Vec::new();
    block(&mut out, fit, at(left, foot - high, wide, high), glass, 21.0 * k, 0.0, 0.14);
    let colors = [kit::pal::mint(), kit::pal::coral(), kit::pal::violet()];
    for i in 0..(treats as usize).min(SEEN) {
        let place = at(left + (19.0 + (i % 4) as f32 * 36.0) * k, foot - (40.0 + (i / 4) as f32 * 32.0) * k, 29.0 * k, 27.0 * k);
        block(&mut out, fit, place, colors[i % 3], 7.0 * k, 0.0, 0.7);
    }
    let shine = fit.pos(left + 19.0 * k, 0.0).x;
    out.push(Shape::vline(shine, fit.pos(0.0, foot - high + 21.0 * k).y..=fit.pos(0.0, foot - high + 96.0 * k).y, Stroke::new(fit.len(9.0 * k), kit::pal::warm_white().gamma_multiply(0.4))));
    block(&mut out, fit, at(left + 21.0 * k, foot - high - 24.0 * k, wide - 42.0 * k, 21.0 * k), glass, 18.0 * k, 0.0, 0.2);
    block(&mut out, fit, at(left + 35.0 * k, foot - high - 51.0 * k, wide - 70.0 * k, 24.0 * k), lid, 17.0 * k, 0.0, 0.75);
    block(&mut out, fit, at(left + 64.0 * k, foot - high - 67.0 * k, wide - 128.0 * k, 13.0 * k), lid, 11.0 * k, 0.0, 0.75);
    (fit.rect(left, foot - JAR_TALL * k, wide, JAR_TALL * k), out)
}

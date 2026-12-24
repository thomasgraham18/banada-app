//! Weight: how a pressed button gives and springs back, and the jolt when
//! something big lands (a tiny freeze, then a short shake). Every screen that
//! wants either comes here. Nothing of it moves with Windows' animations off
//! or with Graphics on Potato (`smooth::lively`).

use eframe::egui::{self, emath::TSTransform, layers::ShapeIdx, vec2, Painter, Rect, Response, Shape, Ui, Vec2};

use crate::smooth;

// ---------------------------------------------------------------- Buttons ---

/// How long a let-go button is still settling, in seconds.
const SETTLE: f64 = 0.4;

/// Where a button is `since` seconds after it was let go: 1 is fully pressed,
/// below 0 is past its rest.
fn spring(since: f64) -> f32 {
    if !(0.0..SETTLE).contains(&since) {
        return 0.0;
    }
    let t = since as f32;
    let at = (-11.0 * t).exp() * (24.0 * t).cos();
    if at < 0.0 {
        at * 1.5
    } else {
        at
    }
}

/// How far `response`'s thing is pressed this frame: it sinks while held, and
/// on letting go springs past its rest and settles.
pub fn press(ui: &Ui, response: &Response) -> f32 {
    let held = response.is_pointer_button_down_on();
    if !smooth::lively() || ui.style().animation_time <= 0.0 {
        return f32::from(u8::from(held));
    }
    let id = response.id.with("feel-press");
    let now = ui.input(|i| i.time);
    let sunk = ui.ctx().animate_bool_with_time(id, held, 0.07);
    if held {
        ui.data_mut(|d| d.insert_temp(id, (true, now)));
        return sunk;
    }
    let (was_held, mut since) = ui.data(|d| d.get_temp::<(bool, f64)>(id)).unwrap_or((false, f64::NEG_INFINITY));
    if was_held || response.clicked() {
        since = now;
        ui.data_mut(|d| d.insert_temp(id, (false, since)));
    }
    if now - since < SETTLE {
        smooth::next(ui.ctx());
    }
    spring(now - since)
}

/// How far down (up when negative) a thing pressed by `p` sits, in points.
fn sunk_by(p: f32) -> f32 {
    if p > 0.0 {
        2.5 * p
    } else {
        9.0 * p
    }
}

/// How far down (up when negative) a pressed thing sits this frame. Add it to
/// where the thing is drawn.
pub fn bounce(ui: &Ui, response: &Response) -> f32 {
    sunk_by(press(ui, response))
}

/// The rect a button is drawn in: pressed it sits lower, a little wider and
/// flatter; let go it stretches upward and settles.
pub fn give(ui: &Ui, response: &Response, rect: Rect) -> Rect {
    let p = press(ui, response);
    if !smooth::lively() {
        return rect.translate(vec2(0.0, sunk_by(p)));
    }
    let size = rect.size() * vec2(1.0 + 0.02 * p, 1.0 - 0.05 * p);
    Rect::from_center_size(rect.center() + vec2(0.0, sunk_by(p)), size)
}

// ----------------------------------------------------------------- Impact ---

/// What landed. Kept for big moments, so that everyday clicks stay calm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blow {
    /// A pawn taken.
    Tap,
    /// Any other piece taken.
    Capture,
    /// The queen taken, or everything pushed in.
    Heavy,
    /// A big win, or a mate.
    BigWin,
}

impl Blow {
    /// How far the first swing goes, in points.
    fn size(self) -> f32 {
        match self {
            Blow::Tap => 2.5,
            Blow::Capture => 4.0,
            Blow::Heavy => 5.5,
            Blow::BigWin => 7.0,
        }
    }
}

/// The picture holds still this long, then shakes this long (seconds).
pub const FREEZE: f64 = 0.07;
const SHAKE: f64 = 0.26;
/// No second blow this soon after one.
const APART: f64 = 0.6;

/// The last blow on a screen.
#[derive(Clone, Copy, Default)]
pub struct Impact {
    blow: Option<(f64, Blow)>,
}

impl Impact {
    /// `blow` lands at egui's time `at`, which may still be to come. Without
    /// movement, nothing.
    pub fn land(&mut self, at: f64, blow: Blow) {
        if !smooth::lively() || self.blow.is_some_and(|(last, _)| (at - last).abs() < APART) {
            return;
        }
        self.blow = Some((at, blow));
    }

    /// Is the picture held still at `now`?
    pub fn frozen(&self, now: f64) -> bool {
        self.blow.is_some_and(|(at, _)| now >= at && now < at + FREEZE)
    }

    /// The time the picture is drawn at: `now`, but for the freeze.
    pub fn time(&self, now: f64) -> f64 {
        match self.blow {
            Some((at, _)) if self.frozen(now) => at,
            _ => now,
        }
    }

    /// Is a blow on its way, or still shaking?
    pub fn moving(&self, now: f64) -> bool {
        self.blow.is_some_and(|(at, _)| now < at + FREEZE + SHAKE)
    }

    /// How far the picture is thrown at `now`, in points.
    pub fn offset(&self, now: f64) -> Vec2 {
        let Some((at, blow)) = self.blow else { return Vec2::ZERO };
        let since = now - at - FREEZE;
        if !(0.0..SHAKE).contains(&since) {
            return Vec2::ZERO;
        }
        let left = 1.0 - (since / SHAKE) as f32;
        let t = since as f32 * std::f32::consts::TAU;
        vec2((t * 15.0).sin(), 0.6 * (t * 21.0).sin()) * blow.size() * left * left
    }
}

/// Where the part of the picture that a blow shakes begins.
pub fn mark(painter: &Painter) -> ShapeIdx {
    painter.add(Shape::Noop)
}

/// Throw everything painted on this layer since `mark` by `offset`.
pub fn jolt(ui: &Ui, from: ShapeIdx, offset: Vec2) {
    if offset == Vec2::ZERO {
        return;
    }
    let layer = ui.layer_id();
    ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        let end = list.next_idx();
        list.transform_range(from, end, TSTransform::from_translation(offset));
    });
}

/// A frame for what a blow still has to do, asked for while it moves.
pub fn keep_up(ctx: &egui::Context, impact: &Impact, now: f64) {
    if impact.moving(now) {
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_sinks_springs_past_and_settles() {
        assert_eq!(spring(0.0), 1.0);
        assert!(spring(0.13) < -0.2, "past its rest");
        assert!(spring(0.3).abs() < 0.1);
        assert_eq!(spring(SETTLE), 0.0);
    }

    #[test]
    fn a_blow_freezes_shakes_and_is_over() {
        let mut impact = Impact::default();
        impact.land(10.0, Blow::BigWin);
        assert!(!impact.frozen(9.9) && impact.frozen(10.01) && !impact.frozen(10.0 + FREEZE));
        assert_eq!(impact.time(10.05), 10.0);
        assert_eq!(impact.offset(10.05), Vec2::ZERO);
        assert!(impact.offset(10.09).length() > 2.0);
        assert!(impact.offset(10.09).length() <= 9.0);
        assert!(!impact.moving(10.4));
        assert_eq!(impact.offset(10.4), Vec2::ZERO);
        // Not again at once.
        impact.land(10.2, Blow::Heavy);
        assert!(!impact.frozen(10.21));
        impact.land(11.0, Blow::Tap);
        assert!(impact.frozen(11.0));
    }
}

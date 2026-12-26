//! A slider that only stops at its notches: a glowing rope with a round
//! knot. Dragged, clicked, or moved with the arrow keys (also while nothing
//! on the screen has the focus yet).

use eframe::egui::{pos2, vec2, CursorIcon, EventFilter, Key, Pos2, Response, Sense, Shape, Stroke, Ui, WidgetInfo};

use crate::{paint, tokens::*};

const HEIGHT: f32 = 44.0;
/// The knot's radius.
const KNOT: f32 = 13.0;

/// Where notch `i` of `n` is on a slider from `x` to `x + width`.
pub fn notch_x(x: f32, width: f32, i: f32, n: usize) -> f32 {
    notch_x_scaled(x, width, i, n, 1.0)
}

/// `notch_x` on a `slider_scaled`.
pub fn notch_x_scaled(x: f32, width: f32, i: f32, n: usize, by: f32) -> f32 {
    x + KNOT * by + (width - 2.0 * KNOT * by) * i / (n.max(2) - 1) as f32
}

/// `at` is the notch it is on, of `n`. `label` is for screen readers.
/// `moves`: Windows wants animations.
pub fn slider(ui: &mut Ui, label: &str, width: f32, at: &mut usize, n: usize, moves: bool) -> Response {
    slider_scaled(ui, label, width, at, n, moves, 1.0)
}

/// `slider`, its height and knot `by` times their usual size.
pub fn slider_scaled(ui: &mut Ui, label: &str, width: f32, at: &mut usize, n: usize, moves: bool, by: f32) -> Response {
    any_slider(ui, label, width, at, n, moves, by, true, true)
}

/// One of several on a page: the arrow keys move it only once it has the
/// focus. Not `lit`, it is grey, and can still be moved.
#[allow(clippy::too_many_arguments)]
pub fn slider_of_many(ui: &mut Ui, label: &str, width: f32, at: &mut usize, n: usize, moves: bool, by: f32, lit: bool) -> Response {
    any_slider(ui, label, width, at, n, moves, by, lit, false)
}

#[allow(clippy::too_many_arguments)]
fn any_slider(ui: &mut Ui, label: &str, width: f32, at: &mut usize, n: usize, moves: bool, by: f32, lit: bool, alone: bool) -> Response {
    let knot_r = KNOT * by;
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, HEIGHT * by), Sense::click_and_drag());
    let before = *at;
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if let (true, Some(p)) = (response.clicked() || response.dragged(), response.interact_pointer_pos()) {
        let along = (p.x - rect.left() - knot_r) / (width - 2.0 * knot_r);
        *at = (along.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize;
    }
    let focused = response.has_focus();
    if focused {
        let arrows = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
    }
    if focused || (alone && ui.memory(|m| m.focused().is_none())) {
        let presses = |a, b| ui.input(|i| i.num_presses(a) + i.num_presses(b));
        let (more, less) = (presses(Key::ArrowRight, Key::ArrowUp), presses(Key::ArrowLeft, Key::ArrowDown));
        *at = (*at + more).saturating_sub(less).min(n - 1);
    }
    if focused && ui.input(|i| i.key_pressed(Key::Home)) {
        *at = 0;
    }
    if focused && ui.input(|i| i.key_pressed(Key::End)) {
        *at = n - 1;
    }
    if *at != before {
        response.mark_changed();
    }

    let y = rect.center().y;
    let shown = ui.ctx().animate_value_with_time(response.id.with("knot"), *at as f32, if moves { 0.08 } else { 0.0 });
    let knot = pos2(notch_x_scaled(rect.left(), width, shown, n, by), y);
    let painter = ui.painter();
    if lit {
        paint::neon_line(painter, vec![pos2(rect.left(), y), pos2(rect.right(), y)], 2.0, accent());
        painter.circle_filled(knot, knot_r, look().ground);
        // The glow is the accent's, the line warm white, as on the board.
        paint::neon_circle(painter, knot, knot_r - 1.0, 2.0 * by, accent());
        painter.circle_stroke(knot, knot_r - 1.0, Stroke::new(2.0 * by, crate::pal::warm_white()));
    } else {
        painter.hline(rect.x_range(), y, Stroke::new(2.0, look().line));
        painter.circle(knot, knot_r - 1.0, look().ground, Stroke::new(2.0 * by, look().line));
    }
    // For whoever gets there or moves it by keys: the pointer needs no outline.
    let by_pointer = response.id.with("by-pointer");
    if response.clicked() || response.dragged() {
        ui.data_mut(|d| d.insert_temp(by_pointer, true));
    } else if !focused || *at != before {
        ui.data_mut(|d| d.remove::<bool>(by_pointer));
    }
    if focused && !ui.data(|d| d.get_temp(by_pointer).unwrap_or(false)) {
        // Lower than what can be pressed, clear of words above it.
        let around = rect.expand2(vec2(6.0, -5.0));
        focus_outline(ui, &[around.left_top(), around.right_top(), around.right_bottom(), around.left_bottom()]);
    }
    let (enabled, value) = (ui.is_enabled(), *at as f64);
    response.widget_info(|| WidgetInfo::slider(enabled, value, label));
    response.on_hover_cursor(CursorIcon::Grab)
}

/// The dashed outline around what the keyboard is on, through these corners.
pub fn focus_outline(ui: &Ui, corners: &[Pos2]) {
    let mut around = corners.to_vec();
    around.extend(corners.first());
    ui.painter().extend(Shape::dashed_line(&around, Stroke::new(1.0, accent()), 4.0, 4.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Rect;
    use eframe::egui::{Context, Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn it_stops_at_notches_by_mouse_and_keys() {
        let ctx = Context::default();
        crate::setup(&ctx);
        let mut at = 3;
        let frame = |at: &mut usize, events: Vec<Event>| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), events, ..Default::default() };
            let mut rect = Rect::NOTHING;
            ctx.run_ui(input, |ui| rect = slider(ui, "Rope", 300.0, at, 7, false).rect).textures_delta.clear();
            rect
        };
        let press = |key| {
            let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
            vec![event(true), event(false)]
        };
        let rect = frame(&mut at, vec![]);
        // Before anything has the focus, too.
        frame(&mut at, press(Key::ArrowRight));
        assert_eq!(at, 4);
        for _ in 0..9 {
            frame(&mut at, press(Key::ArrowLeft));
        }
        assert_eq!(at, 0);
        // A click a little beside a notch lands on it.
        let p = pos2(notch_x(rect.left(), 300.0, 5.0, 7) + 9.0, rect.center().y);
        let button = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(&mut at, vec![Event::PointerMoved(p)]);
        frame(&mut at, vec![button(true)]);
        frame(&mut at, vec![button(false)]);
        assert_eq!(at, 5);
        // The click gave it the focus.
        frame(&mut at, press(Key::End));
        assert_eq!(at, 6);
    }
}

//! The slider, and a value that can also be typed.

use crate::tip::Tip as _;
use std::ops::RangeInclusive;

use eframe::egui::{self, pos2, vec2, Align, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, UiBuilder};

use super::{
    list::focus_ring,
    style::{self, faint, K},
    BACK, CY, EMPTY, MUT, TX,
};
use crate::{fit::soft, text_medium, text_strong};

/// A slider: its name and value over a cyan track. Arrow keys move it by a
/// step. The response has changed() when `value` did.
pub fn slide(ui: &mut egui::Ui, k: K, label: &str, value: &mut f64, range: RangeInclusive<f64>, step: f64, unit: &str) -> Response {
    slider(ui, k, label, value, range, step, unit, None)
}

/// `slide` whose number can be clicked and typed. The slider covers the usual
/// `range`; what is typed may be anything in `typed`.
#[allow(clippy::too_many_arguments)]
pub fn slide_typed(
    ui: &mut egui::Ui,
    k: K,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    typed: RangeInclusive<f64>,
    step: f64,
    unit: &str,
) -> Response {
    slider(ui, k, label, value, range, step, unit, Some(typed))
}

/// What typed words mean, kept within `typed`; whole when the steps are.
fn typed_number(words: &str, typed: &RangeInclusive<f64>, step: f64) -> Option<f64> {
    let n: f64 = words.trim().replace(',', ".").parse().ok().filter(|n: &f64| n.is_finite())?;
    let n = if step.fract() == 0.0 { n.round() } else { n };
    Some(n.clamp(*typed.start(), *typed.end()))
}

/// A number without the zeroes nobody needs.
fn number(n: f64) -> String {
    let words = format!("{n:.3}");
    words.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[allow(clippy::too_many_arguments)]
fn slider(
    ui: &mut egui::Ui,
    k: K,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    unit: &str,
    typed: Option<RangeInclusive<f64>>,
) -> Response {
    ui.add_space(k.l(12.0));
    let room = ui.available_width();
    let (lo, hi) = (*range.start(), *range.end());
    let (head, _) = ui.allocate_exact_size(vec2(room, k.l(18.0)), Sense::hover());
    ui.add_space(k.l(6.0));
    let (rect, mut response) = ui.allocate_exact_size(vec2(room, k.l(26.0)), Sense::click_and_drag());
    let knob_r = k.l(11.0);
    let span = (rect.width() - 2.0 * knob_r).max(1.0);
    let before = *value;
    let snap = |v: f64| (lo + ((v - lo) / step).round() * step).clamp(lo, hi);
    if let Some(at) = response.interact_pointer_pos() {
        let part = f64::from((at.x - rect.left() - knob_r) / span).clamp(0.0, 1.0);
        *value = snap(lo + part * (hi - lo));
    }
    if response.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let (left, right) = ui.input(|i| (i.num_presses(egui::Key::ArrowLeft), i.num_presses(egui::Key::ArrowRight)));
        if left + right > 0 {
            *value = snap(*value + (right as f64 - left as f64) * step);
        }
    }
    // The number: a button that turns into a box while it is typed.
    let typing = response.id.with("typing");
    let field = response.id.with("typed");
    let mut draft: Option<String> = ui.data(|d| d.get_temp(typing));
    let box_rect = Rect::from_min_max(pos2(head.right() - k.l(110.0), head.top() - k.l(4.0)), pos2(head.right(), head.bottom() + k.l(4.0)));
    if let (Some(text), Some(typed)) = (&mut draft, &typed) {
        ui.painter().rect_stroke(box_rect, k.l(6.0), Stroke::new(k.l(1.5).max(1.0), CY), StrokeKind::Inside);
        let mut child = ui.new_child(UiBuilder::new().scope_id(field.with("in")).max_rect(box_rect.shrink2(k.v(8.0, 2.0))));
        child.spacing_mut().interact_size.y = 0.0;
        let edit = egui::TextEdit::singleline(text)
            .id(field)
            .font(k.font(text_strong, 13.5))
            .text_color(TX)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .align(egui::Align2::RIGHT_CENTER)
            .desired_width(f32::INFINITY);
        let edited = child.add(edit);
        style::name(ui, &edited, &format!("{label}, as a number"));
        if edited.lost_focus() {
            // Esc leaves it as it was.
            if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                if let Some(n) = typed_number(text, typed, step) {
                    *value = n;
                }
            }
            draft = None;
        }
    }
    if *value != before {
        response.mark_changed();
    }
    let now = *value;
    response.widget_info(|| egui::WidgetInfo::slider(true, now, label));
    let words = format!("{}{unit}", number(if step.fract() == 0.0 && typed.is_none() { now.round() } else { now }));
    let painter = ui.painter();
    k.line(painter, pos2(head.left(), head.center().y), Align::Min, text_medium, 13.5, 0.0, MUT, room * 0.7, label);
    if draft.is_none() {
        k.line(painter, pos2(head.right(), head.center().y), Align::Max, text_strong, 13.5, 0.0, TX, room * 0.3, &words);
        if typed.is_some() {
            let click = ui.interact(box_rect, field.with("open"), Sense::click());
            let name = format!("Type {label}: {words}");
            click.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            focus_ring(ui, k, &click, box_rect, 6.0);
            if click.on_hover_cursor(CursorIcon::Text).tip("Type the number").clicked() {
                draft = Some(number(now));
                ui.memory_mut(|m| m.request_focus(field));
            }
        }
    }
    ui.data_mut(|d| {
        if let Some(text) = draft {
            d.insert_temp(typing, text);
        } else {
            d.remove_temp::<String>(typing);
        }
    });
    let painter = ui.painter();
    let part = if hi > lo { ((now - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), k.l(6.0)));
    painter.rect_filled(track, k.l(3.0), EMPTY);
    let at = pos2(rect.left() + knob_r + span * part, rect.center().y);
    painter.rect_filled(Rect::from_min_max(track.min, pos2(at.x, track.bottom())), k.l(3.0), CY);
    soft(painter, Rect::from_center_size(at, vec2(2.0 * knob_r, 2.0 * knob_r)), knob_r, faint(CY, 0.7), k.l(10.0), false);
    painter.circle_filled(at, knob_r - k.l(1.0), BACK);
    painter.circle_stroke(at, knob_r - k.l(1.0), Stroke::new(k.l(2.0).max(1.0), CY));
    focus_ring(ui, k, &response, rect, 13.0);
    ui.add_space(k.l(4.0));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

#[cfg(test)]
mod slider_tests {
    use super::*;

    #[test]
    fn a_typed_number_keeps_to_the_old_fields_range_not_the_sliders() {
        let typed = 0.0..=100_000.0;
        assert_eq!(typed_number("100", &typed, 1.0), Some(100.0));
        assert_eq!(typed_number(" 7,6 ", &typed, 1.0), Some(8.0));
        assert_eq!(typed_number("-3", &typed, 1.0), Some(0.0));
        assert_eq!(typed_number("6.5", &typed, 0.25), Some(6.5));
        assert_eq!(typed_number("many", &typed, 1.0), None);
        assert_eq!((number(4.0), number(4.5)), ("4".to_owned(), "4.5".to_owned()));
    }
}

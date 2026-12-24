//! Buttons, switches, fields, drop-downs and sliders.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, UiBuilder,
};

use super::{
    list::{at_right, focus_ring, read_out, wrapped},
    style::{self, button_at, button_width, faint, Btn, Written, K},
    BACK, CO, CY, EDGE, EMPTY, MI, MUT, SEP, TX,
};
use crate::{fit::soft, mono_bold, text_medium, text_strong};

const PLACEHOLDER: Color32 = Color32::from_rgb(0x7e, 0x88, 0xb8);

/// How big a button is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// 36 units high, as in a row.
    Usual,
    /// 42 units, as beside the page's tabs.
    Big,
    /// 52 units and as wide as there is: a card's own.
    Tall,
}

impl Size {
    fn how(self) -> (f32, Written) {
        match self {
            Size::Usual => (36.0, style::SMALL_BUTTON),
            Size::Big => (42.0, Written { size: 13.0, ..style::SMALL_BUTTON }),
            Size::Tall => (52.0, Written { size: 13.0, radius: 12.0, ..style::SMALL_BUTTON }),
        }
    }
}

/// An outlined button. `name` is what a screen reader calls it (and the tests
/// click by).
pub fn button(ui: &mut egui::Ui, k: K, look: Btn, size: Size, words: &str, name: &str) -> Response {
    let (high, how) = size.how();
    let wide = if size == Size::Tall { ui.available_width() } else { button_width(ui.painter(), k, how, words).min(ui.available_width().max(k.l(60.0))) };
    let (rect, place) = ui.allocate_exact_size(vec2(wide, k.l(high)), Sense::hover());
    let response = button_at(ui, place.id.with("button"), k, rect, look, how, words, name);
    focus_ring(ui, k, &response, rect, how.radius);
    response
}

/// The usual button. `Btn::Quiet`, `Btn::Line(colour)`, or `Btn::Off` for one
/// that can't be pressed now.
pub fn btn(ui: &mut egui::Ui, k: K, look: Btn, words: &str) -> Response {
    button(ui, k, look, Size::Usual, words, words)
}

pub fn btn_big(ui: &mut egui::Ui, k: K, look: Btn, words: &str) -> Response {
    button(ui, k, look, Size::Big, words, words)
}

pub fn btn_tall(ui: &mut egui::Ui, k: K, look: Btn, words: &str) -> Response {
    button(ui, k, look, Size::Tall, words, words)
}

/// A button that stays pressed: mint while on. True when clicked.
pub fn toggle(ui: &mut egui::Ui, k: K, on: bool, words: &str) -> bool {
    let response = btn(ui, k, if on { Btn::Line(MI) } else { Btn::Quiet }, words);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, words));
    response.clicked()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cta {
    Large,
    /// Beside the page's tabs or in a row.
    Small,
    /// As wide as there is: a card's foot.
    Full,
}

/// The page's one call to action, in coral.
pub fn cta(ui: &mut egui::Ui, k: K, how: Cta, words: &str, enabled: bool) -> Response {
    let (high, size, pad) = match how {
        Cta::Small => (42.0, 13.0, 16.0),
        Cta::Large | Cta::Full => (52.0, 15.0, 24.0),
    };
    let written = Written { size, pad, spacing: 0.1, radius: 12.0 };
    let wide = match how {
        Cta::Full => ui.available_width(),
        _ => button_width(ui.painter(), k, written, words).min(ui.available_width().max(k.l(80.0))),
    };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(wide, k.l(high)), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, words));
    let hot = enabled && (response.hovered() || response.has_focus());
    let at = if hot { rect.translate(vec2(0.0, -k.l(1.0))) } else { rect };
    let painter = ui.painter();
    let radius = k.l(12.0);
    let color = if enabled { CO } else { EDGE };
    if enabled {
        soft(painter, at, radius, faint(CO, if hot { 0.6 } else { 0.33 }), k.l(if hot { 24.0 } else { 14.0 }), false);
        soft(painter, at, radius, faint(CO, if hot { 0.2 } else { 0.09 }), k.l(12.0), true);
    }
    painter.rect_stroke(at, radius, Stroke::new(k.l(2.0).max(1.0), color), StrokeKind::Inside);
    let ink = if enabled { CO } else { MUT };
    k.line(painter, at.center(), Align::Center, mono_bold, size, 0.1, ink, at.width() - k.l(8.0), &words.to_uppercase());
    focus_ring(ui, k, &response, rect, 12.0);
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Words that act, in cyan.
pub fn lk(ui: &mut egui::Ui, k: K, words: &str) -> Response {
    lk_in(ui, k, CY, words)
}

/// A link in another colour: muted for a quiet one, red for a harmful one.
pub fn lk_in(ui: &mut egui::Ui, k: K, color: Color32, words: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), k.font(text_medium, 14.0), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, words));
    if response.hovered() || response.has_focus() {
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, color));
    }
    ui.painter().galley(rect.min, galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Buttons side by side, wrapping.
pub fn bt<R>(ui: &mut egui::Ui, k: K, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.add_space(k.l(8.0));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = k.v(8.0, 8.0);
        ui.spacing_mut().interact_size.y = 0.0;
        body(ui)
    })
    .inner
}

/// Buttons at the right end of the line, in the order given.
pub fn acts<R>(ui: &mut egui::Ui, k: K, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let room = ui.available_width();
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let rect = Rect::from_min_size(ui.cursor().min, vec2(room, k.l(42.0)));
    let (used, out) = at_right(ui, id, rect, room, |ui| {
        ui.spacing_mut().item_spacing = k.v(12.0, 8.0);
        body(ui)
    });
    ui.allocate_exact_size(vec2(room, used.height()), Sense::hover());
    out
}

/// A switch with its words, on the left of it, and a hairline under. Flips
/// `on` when clicked.
pub fn sw(ui: &mut egui::Ui, k: K, on: &mut bool, name: &str, sub: &str) -> Response {
    let room = ui.available_width();
    let wide = room - k.l(44.0 + 12.0);
    let title = wrapped(ui, k, text_medium, 15.5, TX, wide, name);
    let small = (!sub.is_empty()).then(|| wrapped(ui, k, text_medium, 13.5, MUT, wide, sub));
    let text_high = title.size().y + small.as_ref().map_or(0.0, |g| g.size().y);
    let high = (text_high.max(k.l(24.0)) + k.l(21.0)).max(k.l(46.0));
    let (rect, mut response) = ui.allocate_exact_size(vec2(room, high), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let checked = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, checked, name));
    let painter = ui.painter();
    let mut y = rect.center().y - text_high / 2.0;
    painter.galley(pos2(rect.left(), y), title, TX);
    y = rect.center().y + text_high / 2.0;
    if let Some(small) = small {
        painter.galley(pos2(rect.left(), y - small.size().y), small, MUT);
    }
    knob(painter, k, Rect::from_min_size(pos2(rect.right() - k.l(44.0), rect.center().y - k.l(12.0)), k.v(44.0, 24.0)), checked, response.hovered());
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, SEP));
    focus_ring(ui, k, &response, rect, 4.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn knob(painter: &egui::Painter, k: K, track: Rect, on: bool, hot: bool) {
    let edge = if on { MI } else if hot { TX } else { EDGE };
    painter.rect_stroke(track, track.height() / 2.0, Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
    let at = pos2(track.left() + k.l(if on { 31.0 } else { 11.5 }), track.center().y);
    if on {
        soft(painter, Rect::from_center_size(at, k.v(15.0, 15.0)), k.l(7.5), MI, k.l(10.0), false);
    }
    painter.circle_filled(at, k.l(7.5), if on { MI } else { MUT });
}

fn seg_at(ui: &mut egui::Ui, k: K, items: &[&str], chosen: usize, fill: bool, large: bool) -> Option<usize> {
    let room = ui.available_width();
    let (high, size, mut pad, spacing) = if large { (42.0, 13.0, 20.0, 0.12) } else { (36.0, 12.0, 14.0, 0.12) };
    if fill {
        let words: f32 = items
            .iter()
            .map(|w| ui.painter().layout_job(crate::spaced_job(&w.to_uppercase(), k.font(mono_bold, size), MUT, spacing)).size().x)
            .sum();
        pad = ((room - words) / (2.0 * items.len().max(1) as f32) / k.0 - 0.2).max(5.0);
    }
    let all: Vec<(&str, String, bool)> = items.iter().map(|w| (*w, (*w).to_owned(), false)).collect();
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let origin = ui.cursor().min;
    let mut child = ui.new_child(UiBuilder::new().scope_id(id).max_rect(Rect::from_min_size(origin, vec2(room, k.l(high)))));
    let (took, clicked) = style::segmented(&mut child, k, origin, room, high, size, pad, spacing, &all, chosen);
    ui.allocate_exact_size(took, Sense::hover());
    clicked
}

/// One of several, as an outlined strip with the chosen one filled. Returns
/// the one clicked.
pub fn seg(ui: &mut egui::Ui, k: K, items: &[&str], chosen: usize) -> Option<usize> {
    seg_at(ui, k, items, chosen, false, false)
}

/// `seg` over the whole width, as in a column.
pub fn seg_fill(ui: &mut egui::Ui, k: K, items: &[&str], chosen: usize) -> Option<usize> {
    seg_at(ui, k, items, chosen, true, false)
}

/// The larger strip, for the tabs at the top of a page without pictures.
pub fn seg_tabs(ui: &mut egui::Ui, k: K, items: &[&str], chosen: usize) -> Option<usize> {
    seg_at(ui, k, items, chosen, false, true)
}

/// What a text box is like.
#[derive(Default, Clone, Copy)]
pub struct Field<'a> {
    /// The muted line over it; empty for none.
    pub label: &'a str,
    /// Shown while empty; also its name without a label.
    pub hint: &'a str,
    pub password: bool,
    /// Lines high; 0 or 1 for one line.
    pub rows: usize,
    /// The most characters; 0 for no limit.
    pub limit: usize,
    /// In the fixed-width face (commands, code).
    pub mono: bool,
    pub disabled: bool,
}

/// An outlined box to type in, as wide as there is.
pub fn input(ui: &mut egui::Ui, k: K, text: &mut String, how: Field<'_>) -> Response {
    if !how.label.is_empty() {
        ui.add_space(k.l(12.0));
        let galley = wrapped(ui, k, text_medium, 13.5, MUT, ui.available_width(), how.label);
        let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
        ui.painter().galley(rect.min, galley, MUT);
        ui.add_space(k.l(5.0));
    }
    let name = if how.label.is_empty() { how.hint } else { how.label };
    let room = ui.available_width();
    let many = how.rows > 1;
    let font = k.font(if how.mono { mono_bold } else { text_medium }, 15.0);
    let line = ui.painter().layout_no_wrap("0".to_owned(), font.clone(), TX).size().y;
    let high = if many { (line * how.rows as f32 + k.l(22.0)).max(k.l(90.0)) } else { k.l(42.0).max(line + k.l(14.0)) };
    let (rect, _) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let focused = ui.memory(|m| m.has_focus(id));
    let painter = ui.painter();
    if focused {
        soft(painter, rect, k.l(10.0), faint(CY, 0.2), k.l(12.0), false);
    }
    painter.rect_filled(rect, k.l(10.0), BACK);
    painter.rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), if focused { CY } else { EDGE }), StrokeKind::Inside);
    let inner = if many { rect.shrink2(k.v(13.0, 10.0)) } else { Rect::from_center_size(rect.center(), vec2(rect.width() - k.l(26.0), line)) };
    let hint = egui::RichText::new(how.hint).color(PLACEHOLDER).font(font.clone());
    let edit = if many { egui::TextEdit::multiline(text) } else { egui::TextEdit::singleline(text) };
    let edit = edit
        .id(id)
        .font(font)
        .text_color(TX)
        .hint_text(hint)
        .password(how.password)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .char_limit(if how.limit == 0 { usize::MAX } else { how.limit })
        .interactive(!how.disabled)
        .desired_width(inner.width())
        .desired_rows(how.rows.max(1));
    let mut child = ui.new_child(UiBuilder::new().scope_id(id.with("in")).max_rect(inner));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().interact_size.y = 0.0;
    // More lines than the box holds scroll inside it.
    let response = if many {
        egui::ScrollArea::vertical().id_salt(id).show(&mut child, |ui| ui.add_sized(inner.size(), edit)).inner
    } else {
        child.add(edit)
    };
    style::name(ui, &response, name);
    // A click anywhere in the box types in it.
    if ui.input(|i| i.pointer.primary_clicked()) && ui.rect_contains_pointer(rect) && !how.disabled {
        ui.memory_mut(|m| m.request_focus(id));
    }
    response
}

pub fn field(ui: &mut egui::Ui, k: K, label: &str, text: &mut String, hint: &str) -> Response {
    input(ui, k, text, Field { label, hint, ..Field::default() })
}

pub fn area(ui: &mut egui::Ui, k: K, label: &str, text: &mut String, hint: &str, rows: usize) -> Response {
    input(ui, k, text, Field { label, hint, rows: rows.max(2), ..Field::default() })
}

pub fn password(ui: &mut egui::Ui, k: K, label: &str, text: &mut String, hint: &str) -> Response {
    input(ui, k, text, Field { label, hint, password: true, ..Field::default() })
}

/// A drop-down with no line over it, for a row: screen readers call it `name`
/// and what is chosen. Returns the one newly picked.
pub fn pick_named<S: AsRef<str>>(ui: &mut egui::Ui, k: K, name: &str, options: &[S], chosen: usize) -> Option<usize> {
    drop_down(ui, k, "", name, options, chosen)
}

/// A drop-down. With a `label` it is as wide as there is, else as wide as its
/// words. Returns the one newly picked.
pub fn pick<S: AsRef<str>>(ui: &mut egui::Ui, k: K, label: &str, options: &[S], chosen: usize) -> Option<usize> {
    drop_down(ui, k, label, label, options, chosen)
}

fn drop_down<S: AsRef<str>>(ui: &mut egui::Ui, k: K, label: &str, said: &str, options: &[S], chosen: usize) -> Option<usize> {
    if !label.is_empty() {
        ui.add_space(k.l(12.0));
        let galley = wrapped(ui, k, text_medium, 13.5, MUT, ui.available_width(), label);
        let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
        ui.painter().galley(rect.min, galley, MUT);
        ui.add_space(k.l(5.0));
    }
    let now = options.get(chosen).map_or("", AsRef::as_ref);
    let (units, high) = if label.is_empty() { (13.5, 36.0) } else { (15.0, 42.0) };
    let wide = if label.is_empty() {
        let longest = options
            .iter()
            .map(|o| ui.painter().layout_no_wrap(o.as_ref().to_owned(), k.font(text_medium, units), TX).size().x)
            .fold(0.0, f32::max);
        (longest + k.l(44.0)).min(k.l(230.0)).min(ui.available_width())
    } else {
        ui.available_width()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(wide, k.l(high)), Sense::click());
    let name = if said.is_empty() { now.to_owned() } else { format!("{said}: {now}") };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let painter = ui.painter();
    let edge = if open || response.hovered() || response.has_focus() { CY } else { EDGE };
    painter.rect_filled(rect, k.l(10.0), BACK);
    painter.rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
    let y = rect.center().y;
    k.line(painter, pos2(rect.left() + k.l(13.0), y), Align::Min, text_medium, units, 0.0, TX, rect.width() - k.l(40.0), now);
    let x = rect.right() - k.l(17.0);
    let down = [pos2(x - k.l(4.5), y - k.l(2.0)), pos2(x, y + k.l(2.5)), pos2(x + k.l(4.5), y - k.l(2.0))];
    painter.add(egui::Shape::line(down.to_vec(), Stroke::new(k.l(1.8).max(1.0), TX)));
    let mut picked = None;
    let frame = egui::Frame::new()
        .fill(BACK)
        .stroke(Stroke::new(1.0, EDGE))
        .corner_radius(k.l(10.0))
        .inner_margin(k.v(6.0, 6.0));
    egui::Popup::from_toggle_button_response(&response).frame(frame).width(wide - k.l(14.0)).show(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        egui::ScrollArea::vertical().max_height(k.l(300.0)).show(ui, |ui| {
            for (i, option) in options.iter().enumerate() {
                let words = option.as_ref();
                let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(32.0)), Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, words));
                let hot = r.hovered() || r.has_focus();
                if hot {
                    ui.painter().rect_filled(row, k.l(7.0), faint(CY, 0.12));
                }
                let ink = if i == chosen || hot { CY } else { TX };
                k.line(ui.painter(), pos2(row.left() + k.l(8.0), row.center().y), Align::Min, text_medium, units, 0.0, ink, row.width() - k.l(12.0), words);
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    picked = (i != chosen).then_some(i);
                    ui.close();
                }
            }
        });
    });
    response.on_hover_cursor(CursorIcon::PointingHand);
    picked
}

/// A slider: its name and value over a cyan track. Arrow keys move it by a
/// step. The response has changed() when `value` did.
pub fn slide(ui: &mut egui::Ui, k: K, label: &str, value: &mut f64, range: RangeInclusive<f64>, step: f64, unit: &str) -> Response {
    ui.add_space(k.l(12.0));
    let room = ui.available_width();
    let (lo, hi) = (*range.start(), *range.end());
    let decimals = if step >= 1.0 { 0 } else if step >= 0.1 { 1 } else { 2 };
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
    if *value != before {
        response.mark_changed();
    }
    let now = *value;
    response.widget_info(|| egui::WidgetInfo::slider(true, now, label));
    let words = format!("{now:.decimals$}{unit}");
    let painter = ui.painter();
    k.line(painter, pos2(head.left(), head.center().y), Align::Min, text_medium, 13.5, 0.0, MUT, room * 0.7, label);
    k.line(painter, pos2(head.right(), head.center().y), Align::Max, text_strong, 13.5, 0.0, TX, room * 0.3, &words);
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

/// A search box with something after it (links, a button, a switch of views).
pub fn srch(ui: &mut egui::Ui, k: K, text: &mut String, hint: &str, after: impl FnOnce(&mut egui::Ui)) -> Response {
    let room = ui.available_width();
    let origin = ui.cursor().min;
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(2);
    let (used, ()) = at_right(ui, id, Rect::from_min_size(origin, vec2(room, k.l(42.0))), room * 0.6, |ui| {
        ui.spacing_mut().item_spacing = k.v(10.0, 0.0);
        after(ui);
    });
    let wide = room - if used.width() > 0.5 { used.width() + k.l(10.0) } else { 0.0 };
    let mut child = ui.new_child(UiBuilder::new().scope_id(id.with("box")).max_rect(Rect::from_min_size(origin, vec2(wide, k.l(60.0)))));
    child.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let response = input(&mut child, k, text, Field { hint, ..Field::default() });
    let high = child.min_rect().height().max(used.height());
    ui.allocate_exact_size(vec2(room, high), Sense::hover());
    ui.add_space(k.l(8.0));
    response
}

/// A line to send: a box and its button. True when sent (the button, or Enter).
pub fn cmd(ui: &mut egui::Ui, k: K, text: &mut String, hint: &str, send: &str) -> bool {
    ui.add_space(k.l(12.0));
    let mut pressed = false;
    let response = srch(ui, k, text, hint, |ui| pressed = btn_big(ui, k, Btn::Line(CY), send).clicked());
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    pressed || entered
}

/// What a screen reader is told about a painted picture.
pub fn picture_says(ui: &mut egui::Ui, rect: Rect, words: &str) {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui.interact(rect, id, Sense::hover());
    read_out(&response, words);
}

/// Colours to pick from, as round dots in small buttons, each with the name a
/// screen reader says. Returns the one clicked.
pub fn swatches(ui: &mut egui::Ui, k: K, all: &[(Color32, &str)], chosen: Option<usize>) -> Option<usize> {
    let mut clicked = None;
    ui.add_space(k.l(8.0));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = k.v(6.0, 6.0);
        for (i, (color, name)) in all.iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(k.v(36.0, 36.0), Sense::click());
            let on = chosen == Some(i);
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, *name));
            let edge = if on { CY } else if response.hovered() { TX } else { EDGE };
            ui.painter().rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
            ui.painter().circle_filled(rect.center(), k.l(8.0), *color);
            focus_ring(ui, k, &response, rect, 10.0);
            if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(*name).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

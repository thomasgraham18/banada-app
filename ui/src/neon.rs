//! Banada Admin's style (approved by the owner from the Minecraft page):
//! neon outlines on the ground, nothing filled, a few rounded corners, few
//! boxes. A screen is a header row with plain-text actions and one coral
//! [`call_to_action`], outlined [`panel`]s for what matters most, and under
//! them [`columns`] of rows with thin lines between, each under a
//! [`heading`]; what is seldom needed is in a [`fold`].

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Layout, Painter, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, Ui, WidgetInfo,
};

use crate::{accent, fonts::*, look, paint, pal, smooth, spaced_job};

/// A panel's corner.
pub const PANEL_RADIUS: u8 = 14;
/// A panel's padding: left and right, top and bottom.
pub const PANEL_PAD: egui::Vec2 = egui::Vec2::new(20.0, 15.0);
/// How far a panel's glow reaches outside its outline.
pub const GLOW: f32 = 12.0;
/// The call to action's and a field's corner.
pub const BUTTON_RADIUS: u8 = 10;
pub const FIELD_RADIUS: u8 = 8;
/// Between two columns.
pub const COLUMN_GAP: f32 = 40.0;
/// The call to action's height, padding at each side and letter size.
pub const CTA_HEIGHT: f32 = 50.0;
const CTA_PAD: f32 = 28.0;
const CTA_SIZE: f32 = 16.0;
/// A fold's row.
pub const FOLD_HEIGHT: f32 = 40.0;
/// A flow arrow's dash and gap, and how fast lit dashes travel (points a second).
const DASH: f32 = 7.0;
const DASH_GAP: f32 = 5.0;
const DASH_SPEED: f64 = 24.0;

/// A soft glow outside a rounded outline, never inside it: nothing on a
/// light theme.
fn halo(painter: &Painter, rect: Rect, radius: u8, color: Color32, strength: f32) {
    let strength = strength * look().glow;
    if strength <= 0.0 {
        return;
    }
    const RINGS: usize = 8;
    let step = GLOW / RINGS as f32;
    for i in 0..RINGS {
        let near = 1.0 - i as f32 / RINGS as f32;
        let alpha = 0.22 * strength * near * near;
        let out = i as f32 * step;
        let corner = CornerRadius::same(radius.saturating_add(out.round() as u8));
        painter.rect_stroke(rect.expand(out), corner, Stroke::new(step, color.gamma_multiply(alpha)), StrokeKind::Outside);
    }
}

/// A panel's outline and glow around `rect`, for a screen that lays out the
/// inside itself (panels of one height, say).
pub fn panel_outline(painter: &Painter, rect: Rect, color: Color32) {
    halo(painter, rect, PANEL_RADIUS, color, 0.8);
    painter.rect_stroke(rect, CornerRadius::same(PANEL_RADIUS), Stroke::new(1.0, color), StrokeKind::Inside);
}

/// An outlined panel as wide as there is room, with a glow in its colour.
pub fn panel<R>(ui: &mut Ui, color: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(PANEL_PAD.x as i8, PANEL_PAD.y as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    panel_outline(ui.painter(), out.response.rect, color);
    out.inner
}

fn cta_galley(ui: &Ui, label: &str, color: Color32) -> (std::sync::Arc<egui::Galley>, f32) {
    let job = spaced_job(&label.to_uppercase(), mono(CTA_SIZE), color, 0.08);
    let galley = ui.painter().layout_job(job);
    // Letter spacing also follows the last letter.
    let width = galley.size().x - CTA_SIZE * 0.08;
    (galley, width)
}

/// How wide [`call_to_action`] will be.
pub fn call_to_action_width(ui: &Ui, label: &str) -> f32 {
    cta_galley(ui, label, pal::coral()).1 + 2.0 * CTA_PAD
}

/// The page's one coral button: big, outlined and glowing.
pub fn call_to_action(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let color = if enabled { pal::coral() } else { pal::coral().gamma_multiply(0.45) };
    let (galley, width) = cta_galley(ui, label, color);
    let size = vec2(width + 2.0 * CTA_PAD, CTA_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let rect = rect.translate(vec2(0.0, crate::widgets::bounce(ui, &response)));
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hot = enabled && (response.hovered() || response.has_focus());
        if enabled {
            halo(painter, rect, BUTTON_RADIUS, pal::coral(), if hot { 1.4 } else { 0.9 });
        }
        painter.rect_stroke(rect, CornerRadius::same(BUTTON_RADIUS), Stroke::new(2.0, color), StrokeKind::Inside);
        if response.has_focus() {
            let ring = Stroke::new(1.0, look().accent_hover);
            painter.rect_stroke(rect.expand(3.0), CornerRadius::same(BUTTON_RADIUS + 3), ring, StrokeKind::Outside);
        }
        let pos = pos2(rect.center().x - width / 2.0, rect.center().y - galley.size().y / 2.0);
        if enabled {
            paint::glow_galley(painter, pos, &galley, pal::coral_glow());
        }
        painter.galley(pos, galley, color);
    }
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn small_caps(ui: &Ui, label: &str, color: Color32, spacing: f32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_job(spaced_job(&label.to_uppercase(), mono(12.0), color, spacing))
}

/// A column's heading: cyan mono capitals.
pub fn heading(ui: &mut Ui, label: &str) -> Response {
    let galley = small_caps(ui, label, accent(), 0.14);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x.min(ui.available_width()), 20.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, label));
    ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, accent());
    response
}

/// How wide [`text_action`] will be.
pub fn text_action_width(ui: &Ui, label: &str) -> f32 {
    small_caps(ui, label, accent(), 0.06).size().x
}

/// Any action that isn't the page's one: plain cyan mono capitals.
pub fn text_action(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let color = if enabled { accent() } else { pal::muted().gamma_multiply(0.6) };
    let galley = small_caps(ui, label, color, 0.06);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x, 28.0), sense);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let pos = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    let painter = ui.painter();
    if enabled && (response.hovered() || response.has_focus()) {
        painter.hline(rect.x_range(), pos.y + galley.size().y + 2.0, Stroke::new(1.0, color));
    }
    painter.galley(pos, galley, color);
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A small painted triangle: right when shut, down when open.
fn triangle(painter: &Painter, at: egui::Pos2, down: bool, color: Color32) {
    let points = if down {
        vec![at + vec2(-4.0, -2.5), at + vec2(4.0, -2.5), at + vec2(0.0, 3.5)]
    } else {
        vec![at + vec2(-2.5, -4.0), at + vec2(3.5, 0.0), at + vec2(-2.5, 4.0)]
    };
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// A full-width row (arrow, title, a quiet count at the right, a thin line
/// under it) that opens what `add` draws. Whether it is open is remembered
/// by `salt`.
pub fn fold<R>(ui: &mut Ui, salt: &str, title: &str, count: &str, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let key = egui::Id::unique(("neon-fold", salt));
    let mut open: bool = ui.data(|d| d.get_temp(key)).unwrap_or(false);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), FOLD_HEIGHT), Sense::click());
    if response.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(key, open));
    }
    let name = if count.is_empty() { title.to_owned() } else { format!("{title}, {count}") };
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, open, &name));
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter();
    let ink = if hot { accent() } else { pal::text() };
    triangle(painter, pos2(rect.left() + 4.0, rect.center().y), open, ink);
    let count_galley = painter.layout_no_wrap(count.to_owned(), text(14.0), pal::muted());
    let count_left = rect.right() - count_galley.size().x;
    painter.galley(pos2(count_left, rect.center().y - count_galley.size().y / 2.0), count_galley, pal::muted());
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), text(14.0), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((count_left - rect.left() - 24.0).max(0.0));
    let title_galley = painter.layout_job(job);
    painter.galley(pos2(rect.left() + 14.0, rect.center().y - title_galley.size().y / 2.0), title_galley, ink);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, look().line_soft));
    response.on_hover_cursor(CursorIcon::PointingHand);
    open.then(|| {
        ui.add_space(8.0);
        let out = add(ui);
        ui.add_space(12.0);
        out
    })
}

/// A thin outlined text field, `width` wide in all. `salt` tells it from
/// the others; label it with `labelled_by`.
pub fn field(ui: &mut Ui, salt: &str, value: &mut String, width: f32, enabled: bool, hint: &str) -> Response {
    let id = ui.make_persistent_id(("neon-field", salt));
    let focused = ui.memory(|m| m.has_focus(id));
    let line = if focused { accent() } else { look().line };
    let margin = egui::Margin::symmetric(11, 9);
    let frame = egui::Frame::new()
        .stroke(Stroke::new(1.0, line))
        .corner_radius(CornerRadius::same(FIELD_RADIUS))
        .inner_margin(margin);
    ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(value)
            .id(id)
            .font(text(14.0))
            .frame(frame)
            .hint_text(egui::RichText::new(hint).color(pal::muted()))
            .desired_width(width.max(40.0)),
    )
}

/// A choice shown as quiet words with a small arrow, no box: a click lists
/// the others. Takes `width` and sits at its right end. Returns what was
/// newly chosen.
pub fn quiet_choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    current: T,
    options: &[T],
    label: impl Fn(T) -> &'static str,
    width: f32,
    enabled: bool,
) -> Option<T> {
    let enabled = enabled && ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let words = label(current);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::ComboBox, enabled, format!("{name}: {words}")));
    let hot = enabled && (response.hovered() || response.has_focus());
    let color = if hot { accent() } else { pal::muted() };
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(words.to_owned(), text(12.0), color);
    let arrow = pos2(rect.right() - 4.0, rect.center().y);
    painter.galley(pos2(arrow.x - 10.0 - galley.size().x, rect.center().y - galley.size().y / 2.0), galley, color);
    triangle(painter, arrow, true, color);
    let mut picked = None;
    if enabled {
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        egui::Popup::menu(&response).show(|ui| {
            ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                for &option in options {
                    if ui.selectable_label(option == current, label(option)).clicked() && option != current {
                        picked = Some(option);
                    }
                }
            });
        });
    }
    picked
}

/// A column of [`columns`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Col {
    /// This many points.
    Fixed(f32),
    /// A part of what the fixed ones leave.
    Share(f32),
}

/// Each column's width in `room`, or `None` when a shared one would be
/// narrower than `least`.
fn widths(room: f32, cols: &[Col], least: f32) -> Option<Vec<f32>> {
    let gaps = COLUMN_GAP * cols.len().saturating_sub(1) as f32;
    let (mut fixed, mut shares) = (0.0, 0.0);
    for col in cols {
        match col {
            Col::Fixed(w) => fixed += w,
            Col::Share(s) => shares += s,
        }
    }
    let left = room - gaps - fixed;
    let fits = cols.iter().all(|c| match c {
        Col::Fixed(_) => left >= 0.0,
        Col::Share(s) => left * s / shares >= least,
    });
    fits.then(|| cols.iter().map(|c| match *c { Col::Fixed(w) => w, Col::Share(s) => left * s / shares }).collect())
}

/// Columns side by side that fill the width, [`COLUMN_GAP`] apart, or one
/// under the other when a shared one would be narrower than `least`.
/// `add` draws the column it is given the number of.
pub fn columns(ui: &mut Ui, cols: &[Col], least: f32, mut add: impl FnMut(&mut Ui, usize)) {
    let room = ui.available_width();
    let Some(widths) = widths(room, cols, least) else {
        for i in 0..cols.len() {
            if i > 0 {
                ui.add_space(COLUMN_GAP / 2.0);
            }
            ui.push_id(("neon-column", i), |ui| add(ui, i));
        }
        return;
    };
    let top = ui.cursor().min;
    let mut x = top.x;
    let mut bottom = top.y;
    for (i, width) in widths.into_iter().enumerate() {
        let max = Rect::from_min_size(pos2(x, top.y), vec2(width, f32::INFINITY));
        let mut child = ui.new_child(
            egui::UiBuilder::new().id_salt(("neon-column", i)).max_rect(max).layout(Layout::top_down(Align::Min)),
        );
        child.set_width(width);
        add(&mut child, i);
        bottom = bottom.max(child.min_rect().bottom());
        x += width + COLUMN_GAP;
    }
    ui.allocate_rect(Rect::from_min_max(top, pos2(top.x + room, bottom)), Sense::hover());
}

/// A dashed line with a head across `rect`, from left to right. `lit`: in
/// the accent, its dashes travelling (it repaints only then).
pub fn flow_arrow(ui: &Ui, rect: Rect, lit: bool) {
    let painter = ui.painter();
    let color = if lit { accent() } else { look().line.gamma_multiply(0.85) };
    let y = rect.center().y;
    let period = DASH + DASH_GAP;
    let mut offset = 0.0;
    if lit && smooth::watched(ui.ctx()) && ui.is_rect_visible(rect) {
        offset = (ui.input(|i| i.time) * DASH_SPEED).rem_euclid(f64::from(period)) as f32;
        smooth::next(ui.ctx());
    }
    let end = rect.right() - 2.0;
    let line = |from: f32, to: f32| {
        let (from, to) = (from.max(rect.left()), to.min(end - 6.0));
        if to > from {
            if lit {
                paint::neon_line(painter, vec![pos2(from, y), pos2(to, y)], 2.0, color);
            } else {
                painter.hline(from..=to, y, Stroke::new(2.0, color));
            }
        }
    };
    let mut x = rect.left() + offset - period;
    while x < end {
        line(x, x + DASH);
        x += period;
    }
    let head = vec![pos2(end - 6.0, y - 6.0), pos2(end, y), pos2(end - 6.0, y + 6.0)];
    if lit {
        paint::neon_line(painter, head, 2.0, color);
    } else {
        painter.add(Shape::line(head, Stroke::new(2.0, color)));
    }
}

/// Words in one line, cut at the end with "…" where `width` is too little.
pub fn one_line(ui: &Ui, words: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    ui.painter().layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_fill_the_width_or_stack() {
        let cols = [Col::Share(1.0), Col::Fixed(270.0), Col::Fixed(340.0)];
        assert_eq!(widths(1456.0, &cols, 340.0), Some(vec![766.0, 270.0, 340.0]));
        assert_eq!(widths(900.0, &cols, 340.0), None);
        let halves = [Col::Share(1.0), Col::Share(1.0)];
        assert_eq!(widths(640.0, &halves, 300.0), Some(vec![300.0, 300.0]));
    }
}

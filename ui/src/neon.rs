//! The look of Banada Admin and Banada Panel: open columns on the page's
//! ground, each under a small cyan heading with thin lines between rows; a
//! rounded, glowing outline only around the few things that matter most; one
//! coral button. Turned on once with [`use_neon`]; Banada itself keeps its
//! own cards and buttons.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Layout, Margin, Painter, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
};

use crate::{accent, fonts, fonts::*, paint, pal, smooth, spaced_job, tokens::look};

static ON: AtomicBool = AtomicBool::new(false);
static COMPACT: AtomicBool = AtomicBool::new(false);

/// The corners of a glowing panel.
pub const PANEL_RADIUS: u8 = 14;
/// The corners of fields and small outlines.
pub const RADIUS: u8 = 8;
/// The corners of the one coral button.
pub const CALL_RADIUS: u8 = 10;

/// Between columns, and between the sections stacked in one.
const GAP: (f32, f32) = (40.0, 28.0);
const GAP_COMPACT: (f32, f32) = (28.0, 16.0);
/// A screen at least this wide (at 100 %) draws everything bigger.
const BIG_SCREEN: f32 = 2400.0;
const BIG_FACTOR: f32 = 1.3;

/// Whether this app uses this look.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn compact() -> bool {
    COMPACT.load(Ordering::Relaxed)
}

/// Turns the look on: call after [`crate::setup`].
pub fn use_neon(ctx: &egui::Context) {
    ON.store(true, Ordering::Relaxed);
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.extreme_bg_color = Color32::TRANSPARENT;
        v.text_edit_bg_color = Some(Color32::TRANSPARENT);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = RADIUS.into();
        }
        v.window_corner_radius = PANEL_RADIUS.into();
        v.menu_corner_radius = RADIUS.into();
    });
}

/// Tighter rows and gaps, still with margins.
pub fn set_compact(ctx: &egui::Context, compact: bool) {
    if COMPACT.swap(compact, Ordering::Relaxed) != compact {
        ctx.request_repaint();
    }
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing.y = if compact { 4.0 } else { 7.0 };
        style.spacing.interact_size.y = if compact { 28.0 } else { 36.0 };
    });
}

/// How much bigger than chosen to draw, in a window `width` points wide at
/// 100 %.
pub fn boost(width: f32) -> f32 {
    if width >= BIG_SCREEN {
        BIG_FACTOR
    } else {
        1.0
    }
}

/// Between columns.
pub fn column_gap() -> f32 {
    if compact() {
        GAP_COMPACT.0
    } else {
        GAP.0
    }
}

/// Between sections in a column.
pub fn section_gap() -> f32 {
    if compact() {
        GAP_COMPACT.1
    } else {
        GAP.1
    }
}

/// A rounded outline in `color` with a soft glow: for the few things that
/// matter most on a page.
pub fn outline(painter: &egui::Painter, rect: egui::Rect, radius: u8, color: Color32) {
    let glow = look().glow;
    if glow > 0.0 {
        for i in 1..=6u8 {
            let d = f32::from(i) * 1.6;
            let alpha = 0.10 * glow * (1.0 - f32::from(i) / 7.0);
            painter.rect_stroke(rect.expand(d), radius.saturating_add(d as u8), Stroke::new(1.6, color.gamma_multiply(alpha)), StrokeKind::Middle);
        }
    }
    painter.rect_stroke(rect, radius, Stroke::new(1.0, color), StrokeKind::Inside);
}

/// A glowing panel as wide as there is room for.
pub fn panel<R>(ui: &mut Ui, color: Color32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let margin = if compact() { Margin::symmetric(14, 10) } else { Margin::symmetric(20, 15) };
    let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui)
    });
    outline(ui.painter(), shown.response.rect, PANEL_RADIUS, color);
    shown.inner
}

/// A section's small cyan heading, in capitals, with `right` (a tag, a small
/// action) at the end of the row.
pub fn heading<A>(ui: &mut Ui, title: &str, right: impl FnOnce(&mut Ui) -> A) -> A {
    let (_, out) = crate::split_row(
        ui,
        |ui| {
            crate::mono_label(ui, title, 12.0, crate::pal::cyan(), 0.14);
        },
        right,
    );
    out
}

/// The thin line between rows.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0, look().line_soft);
}

/// A row that folds more away: an arrow and a name, with a word or count at
/// the right. Closed unless `open`; the choice is remembered.
pub fn fold<R>(ui: &mut Ui, id: &str, title: &str, note: &str, open: bool, body: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let key = ui.scope_id().with(("fold", id));
    let mut is_open = ui.data_mut(|d| *d.get_temp_mut_or(key, open));
    let height = if compact() { 30.0 } else { 38.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    if response.clicked() {
        is_open = !is_open;
        ui.data_mut(|d| d.insert_temp(key, is_open));
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let color = if response.hovered() || response.has_focus() { crate::pal::cyan() } else { crate::pal::text() };
    let y = rect.center().y;
    painter.text(egui::pos2(rect.left(), y), egui::Align2::LEFT_CENTER, if is_open { "▾" } else { "▸" }, fonts::mono(13.0), crate::pal::cyan());
    painter.text(egui::pos2(rect.left() + 18.0, y), egui::Align2::LEFT_CENTER, title, fonts::text(14.0), color);
    painter.text(egui::pos2(rect.right(), y), egui::Align2::RIGHT_CENTER, note, fonts::text(13.0), crate::pal::muted());
    painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look().line_soft));
    let openness = ui.ctx().animate_bool_with_time(key, is_open, 0.15);
    is_open.then(|| {
        ui.scope(|ui| {
            ui.multiply_opacity(openness);
            body(ui)
        })
        .inner
    })
}

/// One part of a page's columns.
pub struct Column {
    /// Its share of the width on a wide page.
    pub weight: f32,
    /// Which of the two columns it stacks into when the page is narrower
    /// (0 left, 1 right).
    pub side: usize,
}

pub fn column(weight: f32, side: usize) -> Column {
    Column { weight, side }
}

/// The narrowest a column gets before the page folds to fewer.
const LEAST: f32 = 300.0;

/// Columns that fill the page's width: all side by side where each gets at
/// least [`LEAST`], else two, else one. `draw` gets which column.
pub fn columns(ui: &mut Ui, columns: &[Column], mut draw: impl FnMut(&mut Ui, usize)) {
    let room = ui.available_width();
    let gap = column_gap();
    let total: f32 = columns.iter().map(|c| c.weight).sum();
    let narrowest = columns
        .iter()
        .map(|c| (room - gap * (columns.len().saturating_sub(1)) as f32) * c.weight / total.max(0.001))
        .fold(f32::MAX, f32::min);
    // Each column on screen: which parts it holds, and its weight.
    let groups: Vec<(Vec<usize>, f32)> = if narrowest >= LEAST {
        columns.iter().enumerate().map(|(i, c)| (vec![i], c.weight)).collect()
    } else if room >= 2.0 * LEAST + gap {
        (0..2)
            .map(|side| {
                let held: Vec<usize> = (0..columns.len()).filter(|&i| columns[i].side == side).collect();
                let weight = held.iter().map(|&i| columns[i].weight).fold(0.0, f32::max);
                (held, weight)
            })
            .filter(|(held, _)| !held.is_empty())
            .collect()
    } else {
        vec![((0..columns.len()).collect(), 1.0)]
    };
    let total: f32 = groups.iter().map(|g| g.1).sum();
    let free = room - gap * (groups.len().saturating_sub(1)) as f32;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (held, weight) in &groups {
            let width = (free * weight / total.max(0.001)).floor();
            ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.x = 8.0;
                for (n, &i) in held.iter().enumerate() {
                    if n > 0 {
                        ui.add_space(section_gap());
                    }
                    ui.push_id(("column", i), |ui| draw(ui, i));
                }
            });
        }
    });
}

/// A quiet line of explanation.
pub fn note(ui: &mut Ui, words: &str) {
    ui.add(egui::Label::new(RichText::new(words).color(crate::pal::muted())).wrap());
}

/// The outline of a small thing (a button, a tag) in this look: rounded.
pub(crate) fn small_outline(painter: &egui::Painter, rect: egui::Rect, radius: u8, width: f32, color: Color32, strength: f32) {
    let strength = strength * look().glow;
    if strength > 0.0 {
        for i in 1..=5u8 {
            let d = f32::from(i) * 1.6;
            let alpha = 0.14 * strength * (1.0 - f32::from(i) / 6.0);
            painter.rect_stroke(rect.expand(d), radius.saturating_add(d as u8), Stroke::new(1.6, color.gamma_multiply(alpha)), StrokeKind::Middle);
        }
    }
    painter.rect_stroke(rect, radius, Stroke::new(width, color), StrokeKind::Inside);
}

/// The call to action's height, padding at each side and letter size.
pub const CTA_HEIGHT: f32 = 50.0;
const CTA_PAD: f32 = 28.0;
const CTA_SIZE: f32 = 16.0;
/// A flow arrow's dash and gap, and how fast lit dashes travel (points a second).
const DASH: f32 = 7.0;
const DASH_GAP: f32 = 5.0;
const DASH_SPEED: f64 = 24.0;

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
            small_outline(painter, rect, CALL_RADIUS, 2.0, color, if hot { 1.5 } else { 1.0 });
        } else {
            painter.rect_stroke(rect, CALL_RADIUS, Stroke::new(2.0, color), StrokeKind::Inside);
        }
        if response.has_focus() {
            let ring = Stroke::new(1.0, look().accent_hover);
            painter.rect_stroke(rect.expand(3.0), CornerRadius::same(CALL_RADIUS + 3), ring, StrokeKind::Outside);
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

/// A thin outlined text field, `width` wide in all. `salt` tells it from
/// the others; label it with `labelled_by`.
pub fn field(ui: &mut Ui, salt: &str, value: &mut String, width: f32, enabled: bool, hint: &str) -> Response {
    let id = ui.make_persistent_id(("neon-field", salt));
    let focused = ui.memory(|m| m.has_focus(id));
    let line = if focused { accent() } else { look().line };
    let margin = egui::Margin::symmetric(11, 9);
    let frame = egui::Frame::new()
        .stroke(Stroke::new(1.0, line))
        .corner_radius(CornerRadius::same(RADIUS))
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

/// A column of [`sized_columns`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Col {
    /// This many points.
    Fixed(f32),
    /// A part of what the fixed ones leave.
    Share(f32),
}

/// Each column's width in `room`, or `None` when a shared one would be
/// narrower than `least`.
fn widths(room: f32, gap: f32, cols: &[Col], least: f32) -> Option<Vec<f32>> {
    let gaps = gap * cols.len().saturating_sub(1) as f32;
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

/// Columns side by side that fill the width, [`column_gap`] apart, or one
/// under the other when a shared one would be narrower than `least`.
/// `add` draws the column it is given the number of.
pub fn sized_columns(ui: &mut Ui, cols: &[Col], least: f32, mut add: impl FnMut(&mut Ui, usize)) {
    let room = ui.available_width();
    let gap = column_gap();
    let Some(widths) = widths(room, gap, cols, least) else {
        for i in 0..cols.len() {
            if i > 0 {
                ui.add_space(section_gap());
            }
            ui.push_id(("neon-sized-column", i), |ui| add(ui, i));
        }
        return;
    };
    let top = ui.cursor().min;
    let mut x = top.x;
    let mut bottom = top.y;
    for (i, width) in widths.into_iter().enumerate() {
        let max = Rect::from_min_size(pos2(x, top.y), vec2(width, f32::INFINITY));
        let mut child = ui.new_child(
            egui::UiBuilder::new().id_salt(("neon-sized-column", i)).max_rect(max).layout(Layout::top_down(Align::Min)),
        );
        child.set_width(width);
        add(&mut child, i);
        bottom = bottom.max(child.min_rect().bottom());
        x += width + gap;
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
        assert_eq!(widths(1456.0, 40.0, &cols, 340.0), Some(vec![766.0, 270.0, 340.0]));
        assert_eq!(widths(900.0, 40.0, &cols, 340.0), None);
        let halves = [Col::Share(1.0), Col::Share(1.0)];
        assert_eq!(widths(640.0, 40.0, &halves, 300.0), Some(vec![300.0, 300.0]));
    }
}

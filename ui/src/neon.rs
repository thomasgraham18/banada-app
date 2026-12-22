//! The look of Banada Admin and Banada Panel: open columns on the page's
//! ground, each under a small cyan heading with thin lines between rows; a
//! rounded, glowing outline only around the few things that matter most; one
//! coral button. Turned on once with [`use_neon`]; Banada itself keeps its
//! own cards and buttons.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, vec2, Color32, Margin, RichText, Stroke, StrokeKind, Ui};

use crate::{fonts, tokens::look};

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

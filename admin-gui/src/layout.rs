//! How Admin's pages are laid out, shared so they all look the same: the
//! page and its header, tight cards, stat tiles and rows to pick from. Two
//! columns are `kit::board`, views on a page `kit::tabs`.

use banada_ui as kit;
use eframe::egui::{self, vec2, Color32, CursorIcon, Margin, RichText, Sense, Stroke, StrokeKind};

use crate::theme::*;

/// A page is never wider than this.
const MAX_WIDTH: f32 = 1400.0;
/// Kept clear for the scroll bar at the window's edge.
const BAR: f32 = 12.0;

/// A page: everything scrolls, the scroll bar at the window's edge.
pub fn page<R>(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui) -> R) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 24, right: 0, top: 16, bottom: 0 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width((ui.available_width() - BAR - 12.0).min(MAX_WIDTH));
                // A page rises into place and fades in when it is opened.
                let here = arrival(ui, "page", id, 0.22);
                if here < 1.0 {
                    ui.multiply_opacity(here);
                    ui.add_space((1.0 - here) * 14.0);
                }
                body(ui);
                ui.add_space(16.0);
            });
        });
}

/// The wide page's margin at each side. The right one has the scroll bar in it.
const WIDE_MARGIN: i8 = 28;

/// A page that fills the window however wide it is (the Admin style of
/// `banada_ui::neon`). The margins are inside what scrolls, so that a
/// panel's glow at the edge isn't cut off.
pub fn wide_page<R>(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui) -> R) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| {
        // The scroll bar takes its room only while there is something to
        // scroll, and counts as part of the right margin: the same on both
        // sides either way.
        let key = egui::Id::unique(("wide-page-scrolls", id));
        let scrolls: bool = ui.data(|d| d.get_temp(key)).unwrap_or(false);
        let bar = if scrolls { ui.spacing().scroll.allocated_width() as i8 } else { 0 };
        let out = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
            let margin = Margin { left: WIDE_MARGIN, right: (WIDE_MARGIN - bar).max(8), top: 16, bottom: 16 };
            egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let here = arrival(ui, "page", id, 0.22);
                if here < 1.0 {
                    ui.multiply_opacity(here);
                    ui.add_space((1.0 - here) * 14.0);
                }
                body(ui);
            });
        });
        let now = out.content_size.y > out.inner_rect.height() + 0.5;
        if now != scrolls {
            ui.data_mut(|d| d.insert_temp(key, now));
            ui.ctx().request_repaint();
        }
    });
}

/// The page's title, one quiet line under it and the actions at the right
/// (added from the most to the least important one).
pub fn header<A>(ui: &mut egui::Ui, title: &str, line: &str, actions: impl FnOnce(&mut egui::Ui) -> A) -> A {
    let ((), out) = kit::split_row_or_stack(
        ui,
        title,
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            kit::script_title(ui, title, 40.0);
            ui.label(RichText::new(line).color(kit::pal::muted()));
        },
        |ui| {
            ui.add_space(8.0);
            actions(ui)
        },
    );
    ui.add_space(12.0);
    out
}

/// A tight card: its title with `right` (a tag, a small button) on the same
/// row, then `body`.
pub fn card<A, R>(ui: &mut egui::Ui, title: &str, right: impl FnOnce(&mut egui::Ui) -> A, body: impl FnOnce(&mut egui::Ui) -> R) -> (A, R) {
    framed(ui, kit::card_frame().stroke(Stroke::new(1.0, LINE)), title, right, body)
}

/// `card` with another outline (amber for what needs doing).
pub fn card_lined<A, R>(
    ui: &mut egui::Ui,
    line: Color32,
    title: &str,
    right: impl FnOnce(&mut egui::Ui) -> A,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> (A, R) {
    framed(ui, kit::card_frame().stroke(Stroke::new(1.0, line)), title, right, body)
}

fn framed<A, R>(
    ui: &mut egui::Ui,
    frame: egui::Frame,
    title: &str,
    right: impl FnOnce(&mut egui::Ui) -> A,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> (A, R) {
    frame
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let (_, pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(title).font(bold(15.0)).color(kit::pal::text()));
                },
                right,
            );
            (pressed, body(ui))
        })
        .inner
}

/// One stat tile: what, how it is, and a line more.
pub struct Tile {
    pub caption: &'static str,
    pub value: String,
    pub line: String,
    pub color: Color32,
}

/// Tiles side by side (2 x 2 where narrow). Each is a button; returns the one
/// clicked.
pub fn tiles(ui: &mut egui::Ui, tiles: &[Tile]) -> Option<usize> {
    const HEIGHT: f32 = 78.0;
    const GAP: f32 = 12.0;
    let room = ui.available_width();
    let across = if room >= 640.0 { tiles.len().max(1) } else { 2 };
    let width = ((room - GAP * (across - 1) as f32) / across as f32).floor();
    let rows = tiles.len().div_ceil(across);
    let (all, _) = ui.allocate_exact_size(vec2(room, rows as f32 * (HEIGHT + GAP) - GAP), Sense::hover());
    let mut clicked = None;
    for (i, tile) in tiles.iter().enumerate() {
        let at = all.min + vec2((i % across) as f32 * (width + GAP), (i / across) as f32 * (HEIGHT + GAP));
        let rect = egui::Rect::from_min_size(at, vec2(width, HEIGHT));
        let response = ui.interact(rect, ui.scope_id().with(("tile", tile.caption)), Sense::click());
        let name = format!("{}: {}", tile.caption, tile.value);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let hot = response.hovered() || response.has_focus();
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if hot {
            painter.rect_filled(rect, 0, HOVER_BG);
        }
        painter.rect_stroke(rect, 0, Stroke::new(1.0, if hot { ACCENT } else { LINE }), StrokeKind::Inside);
        let left = rect.left() + 14.0;
        painter.circle_filled(egui::pos2(rect.right() - 16.0, rect.top() + 18.0), 4.0, tile.color);
        let text = |y: f32, words: &str, font: egui::FontId, color: Color32| {
            let galley = painter.layout_no_wrap(words.to_owned(), font, color);
            painter.galley(egui::pos2(left, rect.top() + y), galley, color);
        };
        text(10.0, &tile.caption.to_uppercase(), mono(11.0), kit::pal::muted());
        text(28.0, &tile.value, bold(19.0), kit::pal::text());
        text(55.0, &tile.line, regular(12.0), kit::pal::muted());
        if response.clicked() {
            clicked = Some(i);
        }
    }
    ui.add_space(GAP);
    clicked
}

/// A row in a list you pick from, or an item that leads somewhere: a dot,
/// a name, a line under it and a word at the right. The chosen one is filled,
/// with a bar at its left.
pub fn rail_row(ui: &mut egui::Ui, dot: Color32, title: &str, line: &str, tag: Option<(&str, Color32)>, selected: bool) -> egui::Response {
    let height = if line.is_empty() { 32.0 } else { 46.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, title));
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 0, SEL_BG);
        painter.rect_filled(egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0, ACCENT);
    } else if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, 0, HOVER_BG);
    }
    painter.circle_filled(egui::pos2(rect.left() + 14.0, rect.top() + 16.0), 4.0, dot);
    let mut right = rect.right() - 8.0;
    if let Some((word, color)) = tag {
        let galley = painter.layout_no_wrap(word.to_uppercase(), mono(10.5), color);
        right -= galley.size().x;
        painter.galley(egui::pos2(right, rect.top() + 9.0), galley, color);
        right -= 8.0;
    }
    let clipped = painter.with_clip_rect(egui::Rect::from_min_max(rect.min, egui::pos2(right, rect.bottom())).intersect(ui.clip_rect()));
    let text = |p: &egui::Painter, y: f32, words: &str, font: egui::FontId, color: Color32| {
        let galley = p.layout_no_wrap(words.to_owned(), font, color);
        p.galley(egui::pos2(rect.left() + 28.0, rect.top() + y), galley, color);
    };
    // The name ends in "…" rather than running into the tag.
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), bold(13.5), kit::pal::text());
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - rect.left() - 28.0).max(0.0));
    clipped.galley(egui::pos2(rect.left() + 28.0, rect.top() + 7.0), painter.layout_job(job), kit::pal::text());
    if !line.is_empty() {
        let under = ui.painter().with_clip_rect(rect.shrink2(vec2(8.0, 0.0)).intersect(ui.clip_rect()));
        text(&under, 26.0, line, regular(12.0), kit::pal::muted());
    }
    response
}

/// A dot, what it says, and its buttons after the words (under them where
/// there isn't room).
pub fn line_row<A>(ui: &mut egui::Ui, dot: Color32, words: &str, actions: impl FnOnce(&mut egui::Ui) -> A) -> A {
    ui.horizontal_wrapped(|ui| {
        kit::dot(ui, dot, 8.0);
        ui.label(RichText::new(words).color(kit::pal::text()));
        actions(ui)
    })
    .inner
}

/// How far along the arrival of `what` in `slot` is, 0 to 1: it starts over
/// when another thing takes the slot, or this one has been away.
pub fn arrival(ui: &egui::Ui, slot: &str, what: &str, seconds: f64) -> f32 {
    let key = egui::Id::new(("arrival", slot));
    let what = egui::Id::new(what);
    let now = ui.input(|i| i.time);
    let frame = ui.ctx().cumulative_frame_nr();
    // (the thing, when it came, the last frame it was drawn)
    let last: Option<(egui::Id, f64, u64)> = ui.data(|d| d.get_temp(key));
    let since = match last {
        Some((id, since, seen)) if id == what && frame.saturating_sub(seen) <= 1 => since,
        _ => now,
    };
    ui.data_mut(|d| d.insert_temp(key, (what, since, frame)));
    let t = ((now - since) / seconds).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    1.0 - (1.0 - t).powi(3)
}

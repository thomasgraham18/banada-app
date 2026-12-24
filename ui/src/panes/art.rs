//! Pictures fitted to a box: a still buddy, the live one and a sticker.

use eframe::egui::{self, pos2, Painter, Rect, Sense};

use crate::{
    buddy::{feet, paint_buddy, paint_stage, Dressed},
    buddy3d,
    sprite::Pose,
    sticker::{self, Sticker},
};

/// As large as `rect` lets it be, standing on its bottom edge; `part` of
/// that (the younger ages are smaller).
pub fn buddy(painter: &Painter, d: &Dressed, rect: Rect, alpha: f32, part: f32) {
    if !painter.clip_rect().intersects(rect) {
        return;
    }
    // `paint_buddy` draws its square smaller where the buddy would reach out.
    let tall = buddy3d::tall(d).clamp(0.3, 0.92);
    let size = (rect.height() / tall).min(rect.width() * 1.1) * part;
    paint_buddy(painter, d, pos2(rect.center().x, rect.bottom() + feet(size)), size, Pose { alpha, ..Pose::default() });
}

/// A sticker as large as `rect` lets it be, standing in its lower half.
pub fn thing(painter: &Painter, what: Sticker, rect: Rect, alpha: f32) {
    sticker::paint_in(painter, sticker::fitted(rect, what, 0.5), what, Pose { alpha, ..Pose::default() });
}

/// The same, standing on the bottom edge (a card's picture, on its ellipse).
pub fn standing(painter: &Painter, what: Sticker, rect: Rect) {
    sticker::paint_in(painter, sticker::fitted(rect, what, 1.0), what, Pose::default());
}

/// The big buddy of a card, moving while the window is watched. It waves when
/// clicked. `name` is what a screen reader says.
pub fn live_buddy(ui: &mut egui::Ui, rect: Rect, d: &Dressed, name: &str) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(("live", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if !rect.is_positive() || !ui.is_rect_visible(rect) {
        return response;
    }
    let moving = super::style::moving(ui.ctx());
    let time = ui.input(|i| i.time);
    let id = response.id.with("wave");
    if response.clicked() {
        ui.data_mut(|data| data.insert_temp(id, time));
    }
    let wave: Option<f64> = ui.data(|data| data.get_temp(id));
    let play = wave
        .map(|at| time - at)
        .filter(|&t| t < buddy3d::length(d, crate::sprite::Play::Wave))
        .map(|t| (crate::sprite::Play::Wave, t));
    let rel = d.relative_size();
    let base = (rect.width() / 1.62).min(rect.height() / 1.3);
    // Big ones are drawn a little smaller, small ones a little larger.
    let size = base / if rel > 1.12 { rel } else { (1.12 * rel).sqrt() };
    let foot = pos2(rect.center().x, rect.bottom() - rect.height() * 0.02);
    paint_stage(ui.painter(), d, foot, size, Pose { play, ..Pose::default() }, moving.then_some(time));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

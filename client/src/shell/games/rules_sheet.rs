//! The rules of a table game in a pop-up under "Rules": Igloo 21's and
//! Hold'em's.

use banada_ui as kit;
use banada_ui::{text, text_strong};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke};

use super::full_table::insure;
use super::full_table::places::Places;
use crate::services::settings::Settings;

/// Paint it over `page`, each line a name and what it says. `open` is closed by
/// a click beside it. True when the odds were asked for.
pub(super) fn show(ui: &mut egui::Ui, page: Rect, title: &str, lines: &[(String, String)], settings: &Settings, open: &mut bool) -> bool {
    let small = Places::long(page).small;
    let places = Places::long(page);
    let pick = |big: f32, little: f32| places.len(if small { little } else { big }).max(if small { little * 0.85 } else { big * 0.7 });
    let (size, name_wide, gap) = (pick(15.0, 12.5), pick(118.0, 96.0), pick(20.0, 12.0));
    let cyan = kit::pal::cyan();
    let mut odds = false;
    pop_up(ui, page, title, true, open, |ui| {
        for (name, what) in lines {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let (rect, _) = ui.allocate_exact_size(vec2(name_wide, size * 1.3), Sense::hover());
                ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, text_strong(size), cyan);
                ui.add(egui::Label::new(RichText::new(what).font(text(size)).color(kit::pal::text())).wrap());
            });
        }
        if title == "Igloo 21" {
            let skip = insure::get(ui.ctx()).skip;
            let words = if skip { "Insurance and even money: off. Ask me again" } else { "Stop asking me about insurance and even money" };
            if kit::link(ui, words, kit::accent(), true) {
                insure::switch(ui.ctx(), !skip);
            }
        }
        odds = super::odds_link(ui, settings);
    });
    odds
}

/// The box such a pop-up stands in, what `inside` draws scrolling under its
/// title. A click beside it closes it. `from_rules`: its tail points at "Rules".
pub(super) fn pop_up(ui: &mut egui::Ui, page: Rect, title: &str, from_rules: bool, open: &mut bool, inside: impl FnOnce(&mut egui::Ui)) {
    let places = Places::long(page);
    let beside = ui.interact(page, ui.scope_id().with("rules-behind"), Sense::click());
    ui.painter().rect_filled(page, 0, Color32::from_rgba_unmultiplied(7, 11, 31, 128));
    let small = places.small;
    let pick = |big: f32, little: f32| places.len(if small { little } else { big }).max(if small { little * 0.85 } else { big * 0.7 });
    let pad = vec2(pick(30.0, 20.0), pick(24.0, 16.0));
    let right = page.right() - places.len(if small { 190.0 } else { 292.0 });
    let top = page.top() + places.len(if small { 72.0 } else { 78.0 }).max(64.0);
    let wide = (places.len(640.0).max(460.0)).min(page.width() - 24.0);
    let left = (right - wide).max(page.left() + 12.0);
    let room = Rect::from_min_max(pos2(left, top), pos2(left + wide, page.bottom() - 12.0));
    let mut over = ui.new_child(egui::UiBuilder::new().id_salt("rules").max_rect(room));
    let cyan = kit::pal::cyan();
    let ground = Color32::from_rgb(7, 11, 31);
    let glow = over.painter().add(egui::Shape::Noop);
    let shown = egui::Frame::new().fill(ground).stroke(Stroke::new(2.0, cyan)).corner_radius(14).inner_margin(egui::Margin::symmetric(pad.x as i8, pad.y as i8)).show(&mut over, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = pick(8.0, 5.0);
        ui.label(RichText::new(title).font(kit::script(pick(32.0, 24.0))).color(kit::pal::warm_white()));
        egui::ScrollArea::vertical().max_height(room.height() - pad.y * 2.0 - pick(80.0, 60.0)).show(ui, inside);
    });
    let card = shown.response.rect;
    let shadow = egui::epaint::Shadow { offset: [0, 0], blur: 18, spread: 1, color: cyan.gamma_multiply(0.38) };
    over.painter().set(glow, shadow.as_shape(card, 14));
    // Its thicker lip, and the tail up to "Rules" where it hangs from that.
    over.painter().hline(card.left() + 10.0..=card.right() - 10.0, card.bottom() - 2.5, Stroke::new(3.0, cyan));
    if from_rules {
        let x = (page.right() - places.len(if small { 56.0 } else { 72.0 }) - 8.0).clamp(card.left() + 18.0, card.right() - 18.0);
        let tail = vec![pos2(x - 8.0, card.top() + 1.0), pos2(x, card.top() - 7.0), pos2(x + 8.0, card.top() + 1.0)];
        over.painter().add(egui::Shape::convex_polygon(tail.clone(), ground, Stroke::NONE));
        over.painter().add(egui::Shape::line(tail, Stroke::new(2.0, cyan)));
    }
    // A click beside it closes it (not one that opened it).
    let on_card = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| card.contains(p));
    if beside.clicked() && !on_card {
        *open = false;
        ui.ctx().request_repaint();
    }
}

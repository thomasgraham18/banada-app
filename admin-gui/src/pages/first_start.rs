//! The first start: where the packs live. Nothing else can be opened until a
//! folder is picked.

use std::path::{Path, PathBuf};

use banada_ui::{
    panes::{self, Art, Card, Cta, CY, ER},
    sticker::Sticker,
};
use eframe::egui::{self, pos2, vec2, Rect, UiBuilder};

use crate::{app::App, config};

/// Room on the drive the folder would be on, as words. The folder itself may
/// not exist yet, so the nearest one above it is asked.
fn free_words(folder: &Path) -> String {
    let free = folder.ancestors().find(|p| p.is_dir()).and_then(banada_admin::mcbackup::free_space);
    match free {
        Some(bytes) => format!("Our pick. {} free", banada_ui::human_size(bytes)),
        None => "Our pick".to_owned(),
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut chosen: Option<PathBuf> = None;
    let default = config::default_workspace();
    // Asked once: this is the disk, and the page is drawn every frame.
    let id = egui::Id::unique("first-start-free");
    let room = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| {
        let words = free_words(&default);
        ui.data_mut(|d| d.insert_temp(id, words.clone()));
        words
    });
    let shown = default.display().to_string();
    panes::page(ui, "first-start", |ui, p| {
        let k = p.k;
        let area = ui.available_rect_before_wrap();
        let wide = k.l(640.0).min(area.width());
        let high = k.l(760.0).min(area.height() - k.l(24.0)).max(k.l(520.0));
        let top = area.top() + ((area.height() - high) / 2.0).max(0.0);
        let rect = Rect::from_min_size(pos2(area.center().x - wide / 2.0, top), vec2(wide, high));
        let mut card = ui.new_child(UiBuilder::new().max_rect(rect));
        card.spacing_mut().item_spacing = egui::Vec2::ZERO;
        // Why it didn't work goes under the buttons. In a small window the
        // picture keeps its height unless told, and that line would be off it.
        let error = app.status.as_ref().filter(|s| s.1).map(|s| s.0.clone());
        let mut hello = Card::new("Hello", CY).art(Art::Sticker(Sticker::IglooAwake)).centred();
        if p.small && error.is_some() {
            hello = hello.art_high(170.0);
        }
        hello.show(&mut card, p, |ui| {
            panes::says(ui, k, "Where should your packs live?", "This folder holds what you make and what your friends download.");
            panes::gap(ui, k, 16.0);
            panes::Row::new(&shown).sub(&room).sticker(Sticker::PlaceDepot).show(ui, k);
            panes::gap(ui, k, 16.0);
            if panes::cta(ui, k, Cta::Full, "Use this folder", true).clicked() {
                chosen = Some(default.clone());
            }
            panes::gap(ui, k, 10.0);
            ui.vertical_centered(|ui| {
                if panes::lk(ui, k, "Pick another folder").clicked() {
                    chosen = rfd::FileDialog::new().set_title("Choose the workspace folder").pick_folder();
                }
            });
            if let Some(text) = &error {
                panes::gap(ui, k, 12.0);
                panes::say(ui, k, 14.0, ER, text);
            }
        });
        // The page scrolls where the window is too short for the card.
        ui.allocate_rect(card.min_rect().union(area.with_max_y(area.top())), egui::Sense::hover());
    });
    if let Some(root) = chosen {
        app.start_workspace(root);
    }
}

//! Packs: Minecraft's, other games' and downloads.

use banada_ui::{
    panes::{self, Page, Place},
    sticker::Sticker,
};
use eframe::egui;

use crate::app::{App, Screen};

mod minecraft;
mod games;
mod downloads;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PacksTab {
    #[default]
    Minecraft,
    Games,
    Downloads,
}

impl PacksTab {
    pub const ALL: [PacksTab; 3] = [PacksTab::Minecraft, PacksTab::Games, PacksTab::Downloads];
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    match app.packs_tab {
        PacksTab::Minecraft => minecraft::draw(app, ui),
        PacksTab::Games => games::draw(app, ui),
        PacksTab::Downloads => downloads::draw(app, ui),
    }
}

/// The tabs, with the page's actions at the right.
pub fn bar(app: &mut App, ui: &mut egui::Ui, p: Page, actions: impl FnOnce(&mut egui::Ui, &mut App)) {
    let places = [
        Place::new("Minecraft", Sticker::SnowFort),
        Place::new("Other games", Sticker::PlaceTower),
        Place::new("Downloads", Sticker::PlaceDepot),
    ];
    let chosen = app.packs_tab as usize;
    let mut picked = None;
    panes::bar(ui, p, |ui| picked = panes::places(ui, p, &places, chosen), |ui| actions(ui, app));
    if let Some(i) = picked {
        app.go_to(Screen::Packs, super::Tab::Packs(PacksTab::ALL[i]));
    }
}

//! Release: give a version to everyone, and test it first.

use banada_ui::{
    panes::{self, Page, Place},
    sticker::Sticker,
};
use eframe::egui;

use crate::app::{App, Screen};

mod ask;
mod give;
mod history;
mod testing;

pub use history::History;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ReleaseTab {
    #[default]
    Release,
    Testing,
}

impl ReleaseTab {
    pub const ALL: [ReleaseTab; 2] = [ReleaseTab::Release, ReleaseTab::Testing];
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    match app.release_tab {
        ReleaseTab::Release => give::draw(app, ui),
        ReleaseTab::Testing => testing::draw(app, ui),
    }
}

/// The tabs, with the page's actions at the right.
pub fn bar(app: &mut App, ui: &mut egui::Ui, p: Page, actions: impl FnOnce(&mut egui::Ui, &mut App)) {
    let places = [
        Place::new("Release", Sticker::Sled),
        Place::new("Testing", Sticker::Spyglass),
    ];
    let chosen = app.release_tab as usize;
    let mut picked = None;
    panes::bar(ui, p, |ui| picked = panes::places(ui, p, &places, chosen), |ui| actions(ui, app));
    if let Some(i) = picked {
        app.go_to(Screen::Release, super::Tab::Release(ReleaseTab::ALL[i]));
    }
}

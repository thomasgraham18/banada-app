//! Setup: what is set once and then left alone.

use banada_ui::{
    panes::{self, Page, Place},
    sticker::Sticker,
};
use eframe::egui;

use crate::app::{App, Screen};

mod site;
mod sign_in;
mod keys;
mod music;
mod this_app;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SetupTab {
    #[default]
    Site,
    SignIn,
    Keys,
    Music,
    App,
}

impl SetupTab {
    pub const ALL: [SetupTab; 5] = [SetupTab::Site, SetupTab::SignIn, SetupTab::Keys, SetupTab::Music, SetupTab::App];
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    match app.setup_tab {
        SetupTab::Site => site::draw(app, ui),
        SetupTab::SignIn => sign_in::draw(app, ui),
        SetupTab::Keys => keys::draw(app, ui),
        SetupTab::Music => music::draw(app, ui),
        SetupTab::App => this_app::draw(app, ui),
    }
}

/// The tabs, with the page's actions at the right.
pub fn bar(app: &mut App, ui: &mut egui::Ui, p: Page, actions: impl FnOnce(&mut egui::Ui, &mut App)) {
    let places = [
        Place::new("Your site", Sticker::Lighthouse),
        Place::new("Signing in", Sticker::Gate),
        Place::new("Keys", Sticker::Lantern),
        Place::new("Game music", Sticker::PolarPulse),
        Place::new("This app", Sticker::IglooAwake),
    ];
    let chosen = app.setup_tab as usize;
    let mut picked = None;
    panes::bar(ui, p, |ui| picked = panes::places(ui, p, &places, chosen), |ui| actions(ui, app));
    if let Some(i) = picked {
        app.go_to(Screen::Setup, super::Tab::Setup(SetupTab::ALL[i]));
    }
}

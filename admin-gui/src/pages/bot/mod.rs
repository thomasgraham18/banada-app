//! Bot: Banada Bot in Discord.

use banada_ui::{
    panes::{self, Page, Place},
    sticker::Sticker,
};
use eframe::egui;

use crate::app::{App, Screen};

mod music;
mod posts;
mod roles;
mod settings;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum BotTab {
    #[default]
    Music,
    Posts,
    Roles,
    Settings,
}

impl BotTab {
    pub const ALL: [BotTab; 4] = [BotTab::Music, BotTab::Posts, BotTab::Roles, BotTab::Settings];
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    match app.bot_tab {
        BotTab::Music => music::draw(app, ui),
        BotTab::Posts => posts::draw(app, ui),
        BotTab::Roles => roles::draw(app, ui),
        BotTab::Settings => settings::draw(app, ui),
    }
}

/// The tabs, with the page's actions at the right.
pub fn bar(app: &mut App, ui: &mut egui::Ui, p: Page, actions: impl FnOnce(&mut egui::Ui, &mut App)) {
    let places = [
        Place::new("Music", Sticker::Bandstand),
        Place::new("Posts", Sticker::Mailbox),
        Place::new("Role menus", Sticker::FlagMint),
        Place::new("Settings", Sticker::Plinth),
    ];
    let chosen = app.bot_tab as usize;
    let mut picked = None;
    panes::bar(ui, p, |ui| picked = panes::places(ui, p, &places, chosen), |ui| actions(ui, app));
    if let Some(i) = picked {
        app.go_to(Screen::Bot, super::Tab::Bot(BotTab::ALL[i]));
    }
}

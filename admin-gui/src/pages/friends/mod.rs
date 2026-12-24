//! Friends: who they are, what they sent, the games and who gets in.

use banada_ui::{
    panes::{self, Page, Place},
    sticker::Sticker,
};
use eframe::egui;

use crate::app::{App, Screen};

mod everyone;
mod inbox;
mod games;
mod door;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum FriendsTab {
    #[default]
    Everyone,
    Inbox,
    Games,
    Door,
}

impl FriendsTab {
    pub const ALL: [FriendsTab; 4] = [FriendsTab::Everyone, FriendsTab::Inbox, FriendsTab::Games, FriendsTab::Door];
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    match app.friends_tab {
        FriendsTab::Everyone => everyone::draw(app, ui),
        FriendsTab::Inbox => inbox::draw(app, ui),
        FriendsTab::Games => games::draw(app, ui),
        FriendsTab::Door => door::draw(app, ui),
    }
}

/// The tabs, with the page's actions at the right.
pub fn bar(app: &mut App, ui: &mut egui::Ui, p: Page, actions: impl FnOnce(&mut egui::Ui, &mut App)) {
    let places = [
        Place::new("Everyone", Sticker::LongTable),
        Place::new("Inbox", Sticker::Mailbox),
        Place::new("Games", Sticker::Igloo21),
        Place::new("Who gets in", Sticker::Gate),
    ];
    let chosen = app.friends_tab as usize;
    let mut picked = None;
    panes::bar(ui, p, |ui| picked = panes::places(ui, p, &places, chosen), |ui| actions(ui, app));
    if let Some(i) = picked {
        app.go_to(Screen::Friends, super::Tab::Friends(FriendsTab::ALL[i]));
    }
}

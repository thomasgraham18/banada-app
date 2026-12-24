//! Setup > Game music.

use banada_ui::panes;
use eframe::egui;

use crate::{app::App, layout};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut refresh = false;
    let bar = |app: &mut App, ui: &mut egui::Ui, p: panes::Page| {
        super::bar(app, ui, p, |ui, _| refresh = panes::lk(ui, p.k, "Refresh").clicked());
    };
    crate::pages::old(app, ui, bar, |app, ui| {
        layout::page(ui, "setup-music", |ui| {
            layout::header(ui, "Game music", "The music for Polar Pulse.", |_| ());
            crate::mods_page::message_line(ui, app);
            crate::music_card::draw(app, ui);
        });
    });
    if refresh {
        app.health = None;
        app.site = None;
    }
}

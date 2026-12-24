//! Release > Release.

use eframe::egui;

use crate::{app::App, layout};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    crate::pages::old(app, ui, |app, ui, p| super::bar(app, ui, p, |_, _| ()), |app, ui| {
        layout::page(ui, "release", |ui| {
            layout::header(ui, "Release", "Give your friends what is new.", |_| ());
            crate::mods_page::message_line(ui, app);
            crate::release_card::draw(app, ui);
        });
    });
}

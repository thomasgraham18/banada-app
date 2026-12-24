//! Friends > Everyone.

use eframe::egui;

use crate::app::App;

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    crate::pages::old(app, ui, |app, ui, p| super::bar(app, ui, p, |_, _| ()), |app, ui| crate::usage_page::draw(app, ui, crate::usage_page::View::Everyone));
}

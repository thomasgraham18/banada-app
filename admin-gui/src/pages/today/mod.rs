//! Today: the village and what needs you.

use eframe::egui;

use crate::app::App;

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    crate::today_page::draw(app, ui);
}

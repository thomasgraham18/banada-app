//! Setup > This app.

use banada_ui::panes;
use eframe::egui;

use crate::{app::App, config};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    panes::page(ui, "setup-app", |ui, p| {
        let k = p.k;
        super::bar(app, ui, p, |_, _| ());
        panes::sec(ui, k, "How it looks", "", |ui| {
            if panes::sw(ui, k, &mut app.config.compact, "Compact", "Rows and buttons take less room").clicked() {
                config::save(&app.config);
            }
        });
        panes::gap(ui, k, 24.0);
        panes::sec(ui, k, "This app", "", |ui| {
            panes::Row::new(concat!("Banada Admin ", env!("CARGO_PKG_VERSION"))).show(ui, k);
        });
    });
}

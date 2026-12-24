//! Setup > Signing in.

use banada_ui::panes;
use eframe::egui;

use crate::{app::App, layout};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut refresh = false;
    let bar = |app: &mut App, ui: &mut egui::Ui, p: panes::Page| {
        super::bar(app, ui, p, |ui, _| refresh = panes::lk(ui, p.k, "Refresh").clicked());
    };
    crate::pages::old(app, ui, bar, |app, ui| {
        layout::page(ui, "setup-sign_in", |ui| {
            layout::header(ui, "Signing in", "Your name, and signing in with Discord.", |_| ());
            crate::mods_page::message_line(ui, app);
            crate::server_page::name_card(app, ui);
            ui.add_space(banada_ui::neon::section_gap());
            crate::signin_card::draw(app, ui);
        });
    });
    if refresh {
        app.health = None;
        app.site = None;
    }
}

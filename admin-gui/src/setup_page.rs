//! Setup: what is set once and then left alone. The site and its server, the
//! signing keys, your name, signing in with Discord and the music.

use banada_ui::{self as kit, neon};
use eframe::egui;

use crate::{
    app::{chrome, App, Screen},
    health_page, layout,
    mods_page::message_line,
};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Settings);
    let mut refresh = false;
    layout::page(ui, "setup", |ui| {
        refresh = layout::header(ui, "Setup", "Set these once: the site, its keys, sign-in and music.", |ui| {
            kit::secondary_button(ui, "Refresh", true)
        });
        message_line(ui, app);
        let parts = [neon::column(1.0, 0), neon::column(1.0, 0), neon::column(1.0, 1), neon::column(1.0, 1)];
        neon::columns(ui, &parts, |ui, part| match part {
            0 => {
                health_page::site_card(app, ui);
                ui.add_space(neon::section_gap());
                crate::server_page::name_card(app, ui);
            }
            1 => health_page::keys_card(app, ui),
            2 => crate::signin_card::draw(app, ui),
            _ => crate::music_card::draw(app, ui),
        });
    });
    if refresh {
        app.health = None;
        app.site = None;
    }
}

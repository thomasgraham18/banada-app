//! Setup: what is set once and then left alone. The site and its server, the
//! signing keys, your name, signing in with Discord and the music.

use banada_ui::{self as kit, Side};
use eframe::egui;

use crate::{
    app::{chrome, App, Screen},
    health_page, layout,
    mods_page::message_line,
};

#[derive(Clone, Copy)]
enum Card {
    Site,
    Keys,
    Name,
    SignIn,
    Music,
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Settings);
    let mut refresh = false;
    layout::page(ui, "setup", |ui| {
        refresh = layout::header(ui, "Setup", "Set these once: the site, its keys, sign-in and music.", |ui| {
            kit::secondary_button(ui, "Refresh", true)
        });
        message_line(ui, app);
        let cards = [
            (Card::Site, Side::Left),
            (Card::Keys, Side::Left),
            (Card::Name, Side::Left),
            (Card::SignIn, Side::Right),
            (Card::Music, Side::Right),
        ];
        kit::board(ui, 0.5, &cards, |ui, card| match card {
            Card::Site => health_page::site_card(app, ui),
            Card::Keys => health_page::keys_card(app, ui),
            Card::Name => crate::server_page::name_card(app, ui),
            Card::SignIn => crate::signin_card::draw(app, ui),
            Card::Music => crate::music_card::draw(app, ui),
        });
    });
    if refresh {
        app.health = None;
        app.site = None;
    }
}

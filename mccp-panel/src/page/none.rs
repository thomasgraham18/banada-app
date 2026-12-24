//! No server yet: make one, or point at the folder of the one there is.

use banada_ui::{
    panes::{self, Art, Card, Cell, Cta, Page, Row, Track::Fr, Tracks},
    sticker::Sticker,
};
use eframe::egui;

use super::Cx;
use crate::Do;

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let tracks = Tracks::new(&[Fr(1.0), Fr(1.0)]).tight(&[Fr(1.0)]);
    panes::grid(ui, p, "no-server", &tracks, &[Cell::full(), Cell::scroll()], |ui, i| {
        if i == 0 {
            Card::new("A new server", panes::CY).art(Art::Sticker(Sticker::SnowFort)).show(ui, p, |ui| {
                panes::says(ui, k, "Make one, or bring the one you already run.", "");
                panes::gap(ui, k, 12.0);
                if panes::cta(ui, k, Cta::Full, "Make a new server", true).clicked() {
                    cx.todo = Some(Do::NewServer);
                }
                panes::bt(ui, k, |ui| {
                    if panes::lk(ui, k, "I already have one: choose its folder").clicked() {
                        cx.todo = Some(Do::Choose);
                    }
                });
            });
        } else {
            panes::sec(ui, k, "What you get", "", |ui| {
                for (name, line) in [
                    ("Start and stop it here", "And see what it says while it runs"),
                    ("Mods by their names", "Turn them on and off, and update them from Modrinth"),
                    ("Who is playing", "Teleport, feed, heal and keep order"),
                    ("Backups", "By itself while it runs, and one press by hand"),
                ] {
                    Row::new(name).sub(line).dot(panes::CY).show(ui, k);
                }
            });
        }
    });
}

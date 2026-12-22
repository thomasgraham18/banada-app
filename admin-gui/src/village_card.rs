//! The village's six pots on the Buddies page: what is in each, who chipped
//! in and whether it is built. Nothing here can be changed, and no amounts per
//! friend are kept anywhere to be shown.

use banada_admin::village::{PotLine, Unreadable};
use banada_ui::{self as kit, format::thousands};
use eframe::egui::{self, RichText};

use crate::theme::*;

pub fn draw(ui: &mut egui::Ui, pots: &Result<Vec<PotLine>, Unreadable>) {
    kit::card(ui, |ui| {
        ui.label(RichText::new("Village pots").font(bold(16.0)).color(kit::pal::text()));
        let Ok(pots) = pots else {
            ui.label(
                RichText::new(
                    "usage\\village.json can't be read, so the village is closed to friends and nothing is taken. \
                     The file is left as it is.",
                )
                .color(kit::pal::amber()),
            );
            return;
        };
        for line in pots {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(line.project.label()).color(kit::pal::text()));
                let amount = format!("{} / {}", thousands(line.put), thousands(line.project.pot()));
                ui.label(RichText::new(amount).font(mono(12.0)).color(kit::pal::text_body()));
                let (state, color) = if line.built { ("built", kit::pal::mint()) } else { ("not built yet", kit::pal::muted()) };
                ui.label(RichText::new(state).font(mono(12.0)).color(color));
                let names = if line.names.is_empty() { "Nobody yet.".to_owned() } else { format!("Chipped in: {}", line.names.join(", ")) };
                ui.label(RichText::new(names).color(kit::pal::muted()));
            });
        }
    });
}

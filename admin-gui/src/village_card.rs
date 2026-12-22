//! The village's six pots on the Buddies page: what is in each, who chipped
//! in and whether it is built. Nothing here can be changed, and no amounts per
//! friend are kept anywhere to be shown.

use banada_core::shells::Shells;
use banada_admin::village::{PotLine, Unreadable};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{layout, theme::*};

pub fn draw(ui: &mut egui::Ui, pots: &Result<Vec<PotLine>, Unreadable>) {
    layout::card(ui, "Village pots", |_| (), |ui| {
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
        let across = match ui.available_width() {
            w if w >= 640.0 => 3,
            w if w >= 360.0 => 2,
            _ => 1,
        };
        for row in pots.chunks(across) {
            ui.columns(across, |columns| {
                for (ui, line) in columns.iter_mut().zip(row) {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new(line.project.label()).font(bold(13.5)).color(kit::pal::text()));
                    let (state, color) = if line.built { ("built", kit::pal::mint()) } else { ("not built yet", kit::pal::muted()) };
                    let amount = format!("{} / {} · {state}", Shells::from(line.put).words(), Shells::from(line.project.pot()).words());
                    ui.label(RichText::new(amount).font(mono(12.0)).color(color));
                    let fraction = line.put as f32 / line.project.pot().max(1) as f32;
                    kit::progress_bar(ui, fraction.min(1.0), ui.available_width());
                    let names = if line.names.is_empty() { "Nobody yet.".to_owned() } else { format!("Chipped in: {}", line.names.join(", ")) };
                    ui.label(RichText::new(names).color(kit::pal::muted()));
                    ui.add_space(4.0);
                }
            });
        }
    });
}

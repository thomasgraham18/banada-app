//! The village's six pots on the Buddies page: what is in each, who chipped
//! in and whether it is built. Nothing here can be changed, and no amounts per
//! friend are kept anywhere to be shown.

use banada_admin::village::{GoalLine, PotLine, Unreadable};
use banada_core::{shells::Shells, village::Goal};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{layout, theme::*};

/// What the group raises together: how far it is and who gave (never how
/// much), and the buttons to pick the next. Returns the one picked.
pub fn draw_goal(ui: &mut egui::Ui, line: &Result<GoalLine, Unreadable>) -> Option<Goal> {
    let mut pick = None;
    layout::card(ui, "Raising together", |_| (), |ui| {
        let Ok(line) = line else {
            ui.label(RichText::new("usage\\village.json can't be read, so nothing can be picked.").color(kit::pal::amber()));
            return;
        };
        let mut started = false;
        if let Some((goal, given, needed, names)) = &line.raising {
            let needed = *needed;
            started = *given > 0;
            ui.label(RichText::new(goal.label()).font(bold(13.5)).color(kit::pal::text()));
            ui.label(RichText::new(format!("{given} of {needed} shares")).font(mono(12.0)).color(kit::pal::muted()));
            kit::progress_bar(ui, (*given as f32 / needed.max(1) as f32).min(1.0), ui.available_width());
            let names = if names.is_empty() { "Nobody yet.".to_owned() } else { format!("Given by {}", names.join(", ")) };
            ui.label(RichText::new(names).color(kit::pal::muted()));
        } else {
            ui.label(RichText::new("Nothing is being raised, so friends see none of this.").color(kit::pal::muted()));
        }
        for goal in &line.raised {
            ui.label(RichText::new(format!("{} stands.", goal.label())).color(kit::pal::mint()));
        }
        // Once shares are in, it is finished before the next.
        if started {
            return;
        }
        let current = line.raising.as_ref().map(|r| r.0);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for goal in Goal::ALL.iter().filter(|g| !line.raised.contains(g) && current != Some(**g)) {
                if outline_button(ui, &format!("Raise {}", goal.label()), true) {
                    pick = Some(*goal);
                }
            }
        });
    });
    pick
}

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

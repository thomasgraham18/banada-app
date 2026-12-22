//! Friends > People: which of the game room's games are open to friends, and
//! who plays the closed ones ahead. Saved at once; the site reads it again, so
//! opening a game needs no release (`banada_admin::open_games`).

use banada_admin::open_games::Choice;
use banada_core::{gamenight_result::NightGame, open_games::HOLDABLE, rooms};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};

use crate::{layout, theme::outline_button};

/// The card. `friends`: (key, name) of everyone who may be a tester.
/// `own_pcs`: is any PC picked as the owner's? Returns the choice to save.
pub fn show(ui: &mut egui::Ui, choice: &Result<Choice, String>, friends: &[(String, String)], own_pcs: bool) -> Option<Choice> {
    let mut changed = None;
    layout::card(ui, "Games", |_| (), |ui| {
        let choice = match choice {
            Ok(choice) => choice,
            Err(why) => {
                ui.label(RichText::new(format!("Can't show the games: {why}. Friends keep what they last had.")).color(kit::pal::error()));
                return;
            }
        };
        neon::note(ui, "Tick a game to open it for everyone. A closed one isn't shown to friends at all.");
        for game in HOLDABLE {
            let mut open = choice.open.contains(&game);
            if ui.checkbox(&mut open, name(game)).changed() {
                let mut next = choice.clone();
                if open {
                    next.open.insert(game);
                } else {
                    next.open.remove(&game);
                }
                changed = Some(next);
            }
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Testers play the closed games too").color(kit::pal::text_body()));
        for key in &choice.testers {
            let who = friends.iter().find(|f| f.0 == *key).map_or("Someone who is gone", |f| f.1.as_str());
            ui.horizontal(|ui| {
                ui.label(who);
                if outline_button(ui, "Remove", true) {
                    let mut next = choice.clone();
                    next.testers.remove(key);
                    changed = Some(next);
                }
            });
        }
        egui::ComboBox::from_id_salt("add-tester").selected_text("Add a tester…").width(200.0).show_ui(ui, |ui| {
            for (key, who) in friends.iter().filter(|f| !choice.testers.contains(&f.0)) {
                if ui.selectable_label(false, who).clicked() {
                    let mut next = choice.clone();
                    next.testers.insert(key.clone());
                    changed = Some(next);
                }
            }
        });
        if !own_pcs {
            neon::note(ui, "No PC is picked as yours on Today, so closed games are closed to you too.");
        }
    });
    changed
}

fn name(game: NightGame) -> &'static str {
    rooms::kind(game).map_or("Another game", |k| k.name)
}

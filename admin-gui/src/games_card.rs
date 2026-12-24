//! Friends > People: which of the game room's games are open to friends, and
//! who plays a closed one ahead (people, Discord roles, testers). Saved at once; the site reads it again, so
//! opening a game needs no release (`banada_admin::open_games`).

use banada_admin::open_games::Choice;
use banada_core::{gamenight_result::NightGame, open_games::{shelved, Game, HOLDABLE}, rooms};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};

use crate::{layout, theme::outline_button};

/// Someone who can be let into a game.
enum Who {
    Friend(String),
    Role(String, String),
}

/// The card. `friends`: (key, name) of everyone who may be let in. `roles`:
/// (id, name) of the Discord server's, empty until the bot has listed them.
/// `own_pcs`: is any PC picked as the owner's? Returns the choice to save.
pub fn show(ui: &mut egui::Ui, choice: &Result<Choice, String>, friends: &[(String, String)], roles: &[(String, String)], own_pcs: bool) -> Option<Choice> {
    let mut changed = None;
    layout::card(ui, "Games", |_| (), |ui| {
        let choice = match choice {
            Ok(choice) => choice,
            Err(why) => {
                ui.label(RichText::new(format!("Can't show the games: {why}. Friends keep what they last had.")).color(kit::pal::error()));
                return;
            }
        };
        let friend = |key: &str| friends.iter().find(|f| f.0 == key).map_or("Someone who is gone", |f| f.1.as_str()).to_owned();
        neon::note(ui, "Tick a game to open it for everyone. A closed one isn't shown to anyone you haven't let in.");
        for game in HOLDABLE.into_iter().filter(|g| !shelved(Game::Table(*g))) {
            let mut open = choice.open.contains(&game);
            let mut add = None;
            ui.horizontal(|ui| {
                if ui.checkbox(&mut open, name(game)).changed() {
                    let mut next = choice.clone();
                    if open {
                        next.open.insert(game);
                    } else {
                        next.open.remove(&game);
                    }
                    changed = Some(next);
                }
                if !open {
                    add = picker(ui, ("let-in", name(game)), "Let in…", friends, roles, |who| match who {
                        Who::Friend(key) => choice.people.get(&game).is_some_and(|p| p.contains(key)),
                        Who::Role(id, _) => choice.roles.get(&game).is_some_and(|r| r.contains_key(id)),
                    });
                }
            });
            if let Some(who) = add {
                let mut next = choice.clone();
                match who {
                    Who::Friend(key) => drop(next.people.entry(game).or_default().insert(key)),
                    Who::Role(id, role) => drop(next.roles.entry(game).or_default().insert(id, role)),
                }
                changed = Some(next);
            }
            if open {
                continue;
            }
            for key in choice.people.get(&game).into_iter().flatten() {
                if let_in_row(ui, &friend(key)) {
                    let mut next = choice.clone();
                    next.people.entry(game).or_default().remove(key);
                    changed = Some(next);
                }
            }
            for (id, role) in choice.roles.get(&game).into_iter().flatten() {
                if let_in_row(ui, &format!("Role: {role}")) {
                    let mut next = choice.clone();
                    next.roles.entry(game).or_default().remove(id);
                    changed = Some(next);
                }
            }
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Testers play every closed game").color(kit::pal::text_body()));
        for key in &choice.testers {
            if let_in_row(ui, &friend(key)) {
                let mut next = choice.clone();
                next.testers.remove(key);
                changed = Some(next);
            }
        }
        if let Some(Who::Friend(key)) = picker(ui, "add-tester", "Add a tester…", friends, &[], |who| matches!(who, Who::Friend(k) if choice.testers.contains(k))) {
            let mut next = choice.clone();
            next.testers.insert(key);
            changed = Some(next);
        }
        if choice.has_extras() {
            ui.add_space(8.0);
            if outline_button(ui, "Sync everyone", true) {
                let mut next = choice.clone();
                next.end_extras();
                changed = Some(next);
            }
            neon::note(ui, "Takes back every tester and let-in, so all have the ticked games. Shells, trophies and saves stay.");
        }
        if !own_pcs {
            neon::note(ui, "No PC is picked as yours on Today, so closed games are closed to you too.");
        }
    });
    changed
}

/// A list of friends and roles to add one of, without those already in.
fn picker(
    ui: &mut egui::Ui,
    salt: impl eframe::egui::AsIdSalt,
    label: &str,
    friends: &[(String, String)],
    roles: &[(String, String)],
    has: impl Fn(&Who) -> bool,
) -> Option<Who> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(salt).selected_text(label).width(150.0).show_ui(ui, |ui| {
        let roles = roles.iter().map(|(id, role)| (format!("Role: {role}"), Who::Role(id.clone(), role.clone())));
        let people = friends.iter().map(|(key, who)| (who.clone(), Who::Friend(key.clone())));
        for (label, who) in roles.chain(people) {
            if !has(&who) && ui.selectable_label(false, label).clicked() {
                picked = Some(who);
            }
        }
    });
    picked
}

/// Someone let in, and a button to take it back.
fn let_in_row(ui: &mut egui::Ui, who: &str) -> bool {
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.label(who);
        outline_button(ui, "Remove", true)
    })
    .inner
}

fn name(game: NightGame) -> &'static str {
    rooms::kind(game).map_or("Another game", |k| k.name)
}

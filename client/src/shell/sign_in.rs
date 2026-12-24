//! "Sign in with Discord", wherever it is offered: the door (the first time
//! Banada opens), Home, and Settings. What it does is in `services::account`.

use banada_core::account::MinecraftMe;
use banada_ui::{self as kit, buddy as art, space, sprite::Pose, text, text_strong, Tone};
use eframe::egui::{self, vec2, RichText, Sense};

use crate::services::{
    account::{Account, MinecraftField, Step},
    settings::{Settings, SettingsStore},
};

const ASKS_FOR: &str =
    "Discord only tells Banada your name and picture. Your password stays with Discord.";

/// What the player finds when Banada opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Door {
    /// Never been here: their buddy waits for them to sign in.
    SignIn,
    /// Signed in, and the buddy has no name yet.
    Hatch,
    Open,
}

/// `begun`: they are meeting their buddy right now, so nothing gets in the way.
pub fn door(s: &Settings, begun: bool) -> Door {
    match (&s.account, s.buddy.name.is_empty()) {
        (Some(_), true) => Door::Hatch,
        // Nobody can sign in yet: straight to the buddy.
        (None, true) if !s.sign_in_ready => Door::Hatch,
        // Who asked for the ice (`shell::simple`) signs in for it, whatever was
        // said at the door before.
        (None, true) if s.wants_buddy => {
            if begun {
                Door::Hatch
            } else {
                Door::SignIn
            }
        }
        (None, true) if !s.door_later && !s.sign_in_needed => {
            if begun {
                Door::Hatch
            } else {
                Door::SignIn
            }
        }
        _ => Door::Open,
    }
}

/// Is there anything about signing in to show? Not before the site is set up
/// for it, except to somebody who is signed in.
pub fn offered(s: &Settings) -> bool {
    s.sign_in_ready || s.account.is_some()
}

/// The button, or how far it is, and what went wrong.
pub fn button(ui: &mut egui::Ui, account: &mut Account) {
    match account.step() {
        Step::Idle => {
            if kit::primary_button(ui, "Sign in with Discord", true) {
                account.sign_in(ui.ctx());
            }
        }
        Step::InBrowser => {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Go on in your web browser…").color(kit::pal::text()));
                if kit::small_button(ui, "Cancel", true) {
                    account.cancel();
                }
            });
        }
        Step::Finishing => {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Signing in…").color(kit::pal::text()));
            });
        }
    }
    if let Some(why) = account.problem() {
        ui.label(RichText::new(why).color(kit::pal::error()));
    }
}

/// The very first page: a parcel waits, for who signs in.
pub fn door_page(ui: &mut egui::Ui, account: &mut Account, settings: &mut SettingsStore) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(kit::look().ground))
        .show(ui, |ui| {
            let room = ui.available_height();
            kit::page_scroll(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((room * 0.06).min(48.0));
                    kit::eyebrow(ui, "Welcome to Banada");
                    ui.add_space(space::S);
                    kit::script_title(ui, "A parcel at the door", 54.0);
                    ui.add_space(space::M);
                    let side = (room - 420.0).clamp(120.0, 190.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
                    art::paint_ice(ui.painter(), rect, 0, Pose::default());
                    ui.add_space(space::M);
                    ui.label(
                        RichText::new("Sign in with Discord to meet your buddy.")
                            .font(text(18.0))
                            .color(kit::pal::warm_white()),
                    );
                    ui.label(RichText::new(ASKS_FOR).color(kit::pal::muted()));
                    ui.add_space(space::L);
                    button(ui, account);
                    ui.add_space(space::M);
                    if account.step() == Step::Idle
                        && kit::link(ui, "Not now, just the packs", kit::pal::muted(), true)
                    {
                        // Back to the simple Banada, where the ice still waits.
                        settings.update(|s| {
                            (s.door_later, s.wants_buddy, s.reveal_due) = (true, false, false)
                        });
                    }
                });
            });
        });
}

/// Home without a buddy: a calm offer in its place.
pub fn home_card(ui: &mut egui::Ui, account: &mut Account) {
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Sign in with Discord to meet your buddy")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::XS);
        ui.label(
            RichText::new(format!("It also shows your friends' buddies, and lets you ask for help and send files. Packs and updates work without it. {ASKS_FOR}"))
                .color(kit::pal::text_body()),
        );
        ui.add_space(space::S);
        button(ui, account);
    });
}

/// Home, while an install that was let in before still counts without
/// signing in (the site's grace).
pub fn nudge(ui: &mut egui::Ui, account: &mut Account, buddy: &str) {
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(format!("Keep {buddy} yours"))
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::XS);
        ui.label(
            RichText::new(format!("Sign in with Discord and {buddy} is with you on every PC. Soon friends' buddies, Request help and Send files will need it."))
                .color(kit::pal::text_body()),
        );
        ui.add_space(space::S);
        button(ui, account);
    });
}

/// The account in Settings.
pub fn settings_card(ui: &mut egui::Ui, account: &mut Account, settings: &mut SettingsStore) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Your account")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        let Some(me) = settings.get().account.clone() else {
            ui.label(
                RichText::new(format!("Your buddy, your friends' buddies, Request help and Send files go with your Discord account. Packs and updates work without it. {ASKS_FOR}"))
                    .color(kit::pal::text_body()),
            );
            ui.add_space(space::S);
            button(ui, account);
            return;
        };
        let ((), out) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    account
                        .portraits
                        .show(ui, me.avatar.as_deref(), &me.name, 44.0);
                    ui.add_space(space::S);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&me.name)
                                .font(text_strong(17.0))
                                .color(kit::pal::warm_white()),
                        );
                        let (words, tone) = if me.approved {
                            ("Signed in", Tone::Ok)
                        } else {
                            ("Waiting to be let in", Tone::Warn)
                        };
                        kit::badge(ui, words, tone);
                    });
                });
            },
            |ui| kit::secondary_button(ui, "Sign out", true),
        );
        if !me.approved {
            ui.add_space(space::S);
            ui.label(
                RichText::new("The owner lets people in; some roles in the owner's Discord server get in by themselves. If nothing happens, ask the owner.")
                    .color(kit::pal::text_body()),
            );
        }
        if let Some(minecraft) = me.minecraft.as_ref().filter(|_| me.approved) {
            ui.add_space(space::M);
            minecraft_name(ui, &mut account.minecraft, minecraft);
        }
        if out {
            account.sign_out(settings);
        }
    });
}

/// Shown while the owner whitelists friends on his Minecraft server.
fn minecraft_name(ui: &mut egui::Ui, field: &mut MinecraftField, minecraft: &MinecraftMe) {
    let linked = minecraft.name.clone().unwrap_or_default();
    let label = ui.label(
        RichText::new("Your Minecraft name")
            .font(text_strong(14.0))
            .color(kit::pal::text()),
    );
    let words = if minecraft.may_join {
        "Save your Minecraft name to get on the owner's server by yourself."
    } else {
        "Save your Minecraft name, then ask the owner to approve you for the Minecraft server."
    };
    ui.label(
        RichText::new(format!(
            "{words} The owner sees it, and the site checks it with Mojang."
        ))
        .color(kit::pal::text_body()),
    );
    ui.add_space(space::S);
    let mut typed = field.typed.clone().unwrap_or_else(|| linked.clone());
    ui.horizontal_wrapped(|ui| {
        let edit = ui
            .add(
                egui::TextEdit::singleline(&mut typed)
                    .char_limit(16)
                    .desired_width(200.0),
            )
            .labelled_by(label.id);
        if edit.changed() {
            field.typed = Some(typed.clone());
            field.note = None;
        }
        let name = typed.trim();
        let new = !name.is_empty() && name != linked && !field.saving();
        if kit::secondary_button(ui, "Save", new) {
            field.save(Some(name.to_owned()), ui.ctx());
        }
        if !linked.is_empty() && kit::small_button(ui, "Remove", !field.saving()) {
            field.save(None, ui.ctx());
        }
        if field.saving() {
            ui.spinner();
        }
    });
    if let Some((note, error)) = &field.note {
        ui.label(RichText::new(note).color(if *error {
            kit::pal::coral()
        } else {
            kit::pal::mint()
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{services::account::somebody, shell::buddy};
    use banada_core::buddy::{pick_key, Buddy};

    #[test]
    fn who_stands_at_which_door() {
        let mut s = Settings {
            sign_in_ready: true,
            ..Settings::default()
        };
        assert!(offered(&s));
        assert_eq!(door(&s, false), Door::SignIn);
        assert_eq!(
            door(&s, true),
            Door::Hatch,
            "the ice is being opened already"
        );
        s.door_later = true;
        assert_eq!(door(&s, false), Door::Open, "packs work without signing in");
        s.account = Some(somebody("sam"));
        assert_eq!(door(&s, false), Door::Hatch);
        s.buddy.name = "Biscuit".into();
        assert_eq!(door(&s, false), Door::Open);
        // From before there were accounts.
        s.account = None;
        s.door_later = false;
        assert_eq!(door(&s, false), Door::Open);
    }

    #[test]
    fn until_the_site_is_set_up_it_is_all_as_before() {
        let mut s = Settings {
            install_id: "0123456789abcdef0123456789abcdef".into(),
            ..Settings::default()
        };
        assert!(!offered(&s));
        assert_eq!(door(&s, false), Door::Hatch, "straight to the buddy");
        // Whatever is left from a site that was set up once.
        (s.door_later, s.sign_in_needed) = (true, true);
        assert_eq!(door(&s, false), Door::Hatch);
        s.buddy.name = "Biscuit".into();
        assert_eq!(door(&s, false), Door::Open);
        assert!(buddy::has_buddy(&s));
        assert_eq!(buddy::key(&s), pick_key(&s.install_id));
        let post = buddy::post(&s, None);
        assert_eq!(
            (post.card.unwrap().buddy, post.keep),
            (Buddy::of(&s.install_id), None)
        );
        // Then the owner sets it up.
        s.sign_in_ready = true;
        assert!(offered(&s) && !buddy::has_buddy(&s), "they had signed out");
        s.sign_in_needed = false;
        assert!(offered(&s) && buddy::has_buddy(&s));
        // Somebody signed in can always sign out.
        (s.account, s.sign_in_ready) = (Some(somebody("sam")), false);
        assert!(offered(&s) && buddy::has_buddy(&s));
    }
}

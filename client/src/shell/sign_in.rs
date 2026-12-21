//! "Sign in with Discord", wherever it is offered: the door (the first time
//! Banada opens), Home, and Settings. What it does is in `services::account`.

use banada_ui::{self as kit, buddy as art, space, sprite::Pose, text, text_strong, Tone};
use eframe::egui::{self, vec2, RichText, Sense};

use crate::services::{
    account::{Account, Step},
    settings::{Settings, SettingsStore},
};

const ASKS_FOR: &str = "Discord only tells Banada your name and picture. Your password stays with Discord.";

/// What the player finds when Banada opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Door {
    /// Never been here: their buddy waits for them to sign in.
    SignIn,
    /// Signed in, and the buddy has no name yet.
    Hatch,
    Open,
}

pub fn door(s: &Settings) -> Door {
    match (&s.account, s.buddy.name.is_empty()) {
        (Some(_), true) => Door::Hatch,
        (None, true) if !s.door_later && !s.sign_in_needed => Door::SignIn,
        _ => Door::Open,
    }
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
                ui.label(RichText::new("Go on in your web browser…").color(kit::TEXT));
                if kit::small_button(ui, "Cancel", true) {
                    account.cancel();
                }
            });
        }
        Step::Finishing => {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Signing in…").color(kit::TEXT));
            });
        }
    }
    if let Some(why) = account.problem() {
        ui.label(RichText::new(why).color(kit::ERROR));
    }
}

/// The very first page: a parcel waits, for who signs in.
pub fn door_page(ui: &mut egui::Ui, account: &mut Account, settings: &mut SettingsStore) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(kit::look().ground)).show(ui, |ui| {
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
                ui.label(RichText::new("Sign in with Discord to meet your buddy.").font(text(18.0)).color(kit::WARM_WHITE));
                ui.label(RichText::new(ASKS_FOR).color(kit::MUTED));
                ui.add_space(space::L);
                button(ui, account);
                ui.add_space(space::M);
                if account.step() == Step::Idle && kit::link(ui, "Not now, just the packs", kit::MUTED, true) {
                    settings.update(|s| s.door_later = true);
                }
            });
        });
    });
}

/// Home without a buddy: a calm offer in its place.
pub fn home_card(ui: &mut egui::Ui, account: &mut Account) {
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Sign in with Discord to meet your buddy").font(text_strong(15.0)).color(kit::TEXT));
        ui.add_space(space::XS);
        ui.label(
            RichText::new(format!("It also shows your friends' buddies, and lets you ask for help and send files. Packs and updates work without it. {ASKS_FOR}"))
                .color(kit::TEXT_BODY),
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
        ui.label(RichText::new(format!("Keep {buddy} yours")).font(text_strong(15.0)).color(kit::TEXT));
        ui.add_space(space::XS);
        ui.label(
            RichText::new(format!("Sign in with Discord and {buddy} is with you on every PC. Soon friends' buddies, Request help and Send files will need it."))
                .color(kit::TEXT_BODY),
        );
        ui.add_space(space::S);
        button(ui, account);
    });
}

/// The account in Settings.
pub fn settings_card(ui: &mut egui::Ui, account: &mut Account, settings: &mut SettingsStore) {
    kit::card(ui, |ui| {
        ui.label(RichText::new("Your account").font(text_strong(15.0)).color(kit::TEXT));
        ui.add_space(space::S);
        let Some(me) = settings.get().account.clone() else {
            ui.label(
                RichText::new(format!("Your buddy, your friends' buddies, Request help and Send files go with your Discord account. Packs and updates work without it. {ASKS_FOR}"))
                    .color(kit::TEXT_BODY),
            );
            ui.add_space(space::S);
            button(ui, account);
            return;
        };
        let ((), out) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    account.portraits.show(ui, me.avatar.as_deref(), &me.name, 44.0);
                    ui.add_space(space::S);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&me.name).font(text_strong(17.0)).color(kit::WARM_WHITE));
                        let (words, tone) = if me.approved { ("Signed in", Tone::Ok) } else { ("Waiting to be let in", Tone::Warn) };
                        kit::badge(ui, words, tone);
                    });
                });
            },
            |ui| kit::secondary_button(ui, "Sign out", true),
        );
        if !me.approved {
            ui.add_space(space::S);
            ui.label(
                RichText::new("Everyone in the owner's Discord server gets in by itself. If you aren't in it, ask the owner.").color(kit::TEXT_BODY),
            );
        }
        if out {
            account.sign_out(settings);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::account::somebody;

    #[test]
    fn who_stands_at_which_door() {
        let mut s = Settings::default();
        assert_eq!(door(&s), Door::SignIn);
        s.door_later = true;
        assert_eq!(door(&s), Door::Open, "packs work without signing in");
        s.account = Some(somebody("sam"));
        assert_eq!(door(&s), Door::Hatch);
        s.buddy.name = "Biscuit".into();
        assert_eq!(door(&s), Door::Open);
        // From before there were accounts.
        s.account = None;
        s.door_later = false;
        assert_eq!(door(&s), Door::Open);
    }
}

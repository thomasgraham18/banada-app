//! "Sign in with Discord" on the Health page: the Discord application's
//! client secret, whether friends have to sign in, and which role of the
//! owner's server gets in without asking him.
//!
//! It lives in `<workspace>\discord-signin.json`, where the site server reads
//! it with every sign-in, so a change counts at once.

use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

use banada_admin::{
    accounts::{Accounts, ApprovedBy, ChosenRole, SignInSettings},
    discord::{self, GuildRole},
    discord_login::{check_secret, API},
    usage,
};
use banada_core::account::REDIRECT;
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, RichText};

use crate::{layout, app::App, theme::*};

#[derive(Default)]
pub struct SignInUi {
    /// The workspace `form` was read from.
    loaded_for: Option<PathBuf>,
    pub(crate) form: SignInSettings,
    pub(crate) saved: SignInSettings,
    /// "Check" running, and what it said.
    pub(crate) pending: Option<mpsc::Receiver<Result<String, String>>>,
    pub(crate) result: Option<Result<String, String>>,
    /// The server's roles as the bot last listed them.
    pub(crate) roles: Option<Result<Vec<GuildRole>, String>>,
    pub(crate) listing: Option<mpsc::Receiver<Result<Vec<GuildRole>, String>>>,
}

/// Ask the bot for the roles, on a thread of its own.
pub fn list_roles(s: &mut SignInUi, ws: &Path, egui: egui::Context) {
    let link = discord::load(ws);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(link.roles());
        egui.request_repaint();
    });
    s.listing = Some(rx);
}

/// (id, name) of the server's roles, asking the bot the first time. Empty
/// until it has answered, and if it can't.
pub fn server_roles(s: &mut SignInUi, ws: &Path, egui: &egui::Context) -> Vec<(String, String)> {
    if s.roles.is_none() && s.listing.is_none() {
        list_roles(s, ws, egui.clone());
    }
    let listed = s.roles.as_ref().and_then(|r| r.as_ref().ok());
    listed.into_iter().flatten().map(|r| (r.id.clone(), r.name.clone())).collect()
}

/// Who would lose a standing approval over choosing `new`, in words: those let
/// in without the owner, unless they have that role.
pub fn change_words(all: &Accounts, saved: Option<&ChosenRole>, new: Option<&ChosenRole>) -> Vec<String> {
    if saved.map(|r| &r.id) == new.map(|r| &r.id) {
        return Vec::new();
    }
    let Some(new) = new else {
        return vec!["Nobody new is approved without you. Those already approved stay while they're in your server.".to_owned()];
    };
    let names = |by: ApprovedBy| -> String {
        let approved = all.accounts.values().filter(|a| a.approved && !a.blocked && a.approved_by == Some(by));
        approved.map(|a| a.name()).collect::<Vec<_>>().join(", ")
    };
    let groups = [("only as a server member", names(ApprovedBy::Membership)), ("by the role picked before", names(ApprovedBy::Role))];
    groups
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(how, names)| {
            format!(
                "Approved now {how}: {names}. Without \"{}\" they lose their approval, unless you press Keep approved for \
                 them first (Friends page, People).",
                new.name
            )
        })
        .collect()
}

/// A list of the server's roles to pick from, `none` for no role. Picking the
/// `saved` one again keeps it as it was.
fn role_combo(
    ui: &mut egui::Ui,
    id: &str,
    label: egui::Id,
    none: &str,
    listed: &[GuildRole],
    chosen: &mut Option<ChosenRole>,
    saved: Option<&ChosenRole>,
) {
    let shown = chosen.as_ref().map_or(none, |r| r.name.as_str()).to_owned();
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(280.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(chosen, None, none);
            for role in listed {
                let on = chosen.as_ref().is_some_and(|r| r.id == role.id);
                if ui.selectable_label(on, &role.name).clicked() && !on {
                    let kept = saved.filter(|r| r.id == role.id).cloned();
                    *chosen = Some(kept.unwrap_or_else(|| ChosenRole { id: role.id.clone(), name: role.name.clone() }));
                }
            }
        })
        .response
        .labelled_by(label);
}

/// Which role hatches from the friends' series. It lets nobody in.
fn friends_picker(s: &mut SignInUi, ui: &mut egui::Ui) {
    let label = field_label(ui, "Role that hatches Out of the Ice buddies");
    let listed: &[GuildRole] = s.roles.as_ref().and_then(|r| r.as_deref().ok()).unwrap_or_default();
    role_combo(ui, "friends-role", label.id, "No role: everyone gets the northern twelve", listed, &mut s.form.friends_role, s.saved.friends_role.as_ref());
    ui.label(RichText::new("Asked when someone hatches. It doesn't approve anyone.").color(kit::pal::muted()));
}

/// The picker for the role that gets in by itself.
fn role_picker(s: &mut SignInUi, ui: &mut egui::Ui, ws: &Path) {
    const NONE: &str = "No role: I approve everyone";
    let label = field_label(ui, "Role that gets in without asking");
    let listed: &[GuildRole] = s.roles.as_ref().and_then(|r| r.as_deref().ok()).unwrap_or_default();
    let mut refresh = false;
    ui.horizontal(|ui| {
        role_combo(ui, "signin-role", label.id, NONE, listed, &mut s.form.role, s.saved.role.as_ref());
        refresh = kit::small_button(ui, "Refresh", s.listing.is_none());
    });
    if s.listing.is_some() {
        ui.label(RichText::new("Asking the bot for your roles…").color(kit::pal::muted()));
    } else if let Some(Err(why)) = &s.roles {
        ui.label(RichText::new(format!("Can't list your roles: {why}")).color(kit::pal::amber()));
    }
    if let (Some(chosen), Some(Ok(roles))) = (&s.form.role, &s.roles) {
        match roles.iter().find(|r| r.id == chosen.id) {
            None => {
                let words = format!(
                    "\"{}\" isn't a role you can pick in your server any more. Until you pick another, nobody gets in or \
                     loses approval because of a role.",
                    chosen.name
                );
                ui.label(RichText::new(words).color(kit::pal::amber()));
            }
            Some(role) if role.self_assign => {
                let words = format!("People can give themselves \"{}\", so they could let themselves in.", chosen.name);
                ui.label(RichText::new(words).color(kit::pal::amber()));
            }
            Some(_) => {}
        }
    }
    if s.saved.role.as_ref().map(|r| &r.id) != s.form.role.as_ref().map(|r| &r.id) {
        let all = Accounts::read(&usage::dir_for_site(&ws.join("site")));
        match all {
            Ok(all) => {
                for words in change_words(&all, s.saved.role.as_ref(), s.form.role.as_ref()) {
                    ui.label(RichText::new(words).color(kit::pal::amber()));
                }
            }
            Err(why) => {
                ui.label(RichText::new(format!("Can't show who this affects: {why}")).color(kit::pal::amber()));
            }
        }
    }
    if refresh {
        list_roles(s, ws, ui.ctx().clone());
    }
}

pub fn tick(app: &mut App) {
    let s = &mut app.signin;
    if let Some(result) = s.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
        s.result = Some(result);
        s.pending = None;
    }
    if let Some(roles) = s.listing.as_ref().and_then(|rx| rx.try_recv().ok()) {
        s.roles = Some(roles);
        s.listing = None;
    }
}

/// The settings of the open workspace, read (and the roles asked for) the
/// first time. `None` without a workspace.
pub(crate) fn prepare(app: &mut App) -> Option<PathBuf> {
    let ws = app.ws.as_ref().map(|ws| ws.root.clone())?;
    if app.signin.loaded_for.as_ref() != Some(&ws) {
        let saved = SignInSettings::load(&ws);
        app.signin = SignInUi { form: saved.clone(), saved, loaded_for: Some(ws.clone()), ..SignInUi::default() };
        list_roles(&mut app.signin, &ws, app.egui.clone());
    }
    Some(ws)
}

/// Save one change on top of what is saved, leaving anything else that is
/// half chosen elsewhere as it is.
fn save_change(app: &mut App, change: impl FnOnce(&mut SignInSettings)) -> bool {
    let Some(ws) = prepare(app) else { return false };
    let s = &mut app.signin;
    let mut next = s.saved.clone();
    change(&mut next);
    if let Err(e) = next.save(&ws) {
        s.result = Some(Err(format!("Couldn't save: {e}")));
        return false;
    }
    s.saved = next;
    s.result = None;
    true
}

/// Save the client secret that was typed.
pub(crate) fn save_secret(app: &mut App, secret: &str) -> bool {
    let secret = secret.trim().to_owned();
    let saved = save_change(app, |next| next.client_secret.clone_from(&secret));
    if saved {
        app.signin.form.client_secret = secret;
    }
    saved
}

/// Which role hatches from the friends' series.
pub(crate) fn set_friends_role(app: &mut App, role: Option<ChosenRole>) {
    if save_change(app, |next| next.friends_role.clone_from(&role)) {
        app.signin.form.friends_role = role;
    }
}

/// "Check it with Discord": the saved secret, on a thread of its own.
pub(crate) fn check(app: &mut App) {
    if app.signin.pending.is_some() || !app.signin.saved.is_set_up() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let (secret, egui) = (app.signin.saved.client_secret.clone(), app.egui.clone());
    std::thread::spawn(move || {
        let _ = tx.send(check_secret(API, &secret));
        egui.request_repaint();
    });
    app.signin.pending = Some(rx);
    app.signin.result = None;
}

#[allow(dead_code)] // Friends > Who gets in draws the role choice from this
pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let Some(ws) = prepare(app) else { return };
    let (mut save, mut check) = (false, false);
    layout::card(ui, "Sign in with Discord", |_| (), |ui| {
        let s = &mut app.signin;
        ui.label(
            RichText::new(
                "Friends sign in for what they share: buddies, Request help and Send files. In Discord's Developer Portal, \
                 open your Banada application, then OAuth2. Add the redirect below there, press Reset Secret, and paste \
                 the client secret here.",
            )
            .color(kit::pal::text_body()),
        );
        ui.add_space(8.0);
        field_label(ui, "Redirect");
        ui.horizontal(|ui| {
            ui.label(RichText::new(REDIRECT).font(mono(13.0)).color(kit::pal::text()));
            if kit::small_button(ui, "Copy", true) {
                ui.ctx().copy_text(REDIRECT.to_owned());
            }
        });
        ui.add_space(6.0);
        let label = field_label(ui, "Client secret");
        ui.add(
            egui::TextEdit::singleline(&mut s.form.client_secret)
                .password(true)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(14, 11)),
        )
        .labelled_by(label.id);
        ui.add_space(6.0);
        ui.checkbox(&mut s.form.required, "Friends have to sign in (off: PCs you approved before still count)");
        if s.form.required && !s.form.is_set_up() {
            ui.label(RichText::new("This counts once the client secret is saved: until then nobody can sign in.").color(kit::pal::amber()));
        }
        ui.add_space(10.0);
        role_picker(s, ui, &ws);
        ui.add_space(8.0);
        friends_picker(s, ui);
        ui.add_space(8.0);
        let busy = s.pending.is_some();
        ui.horizontal(|ui| {
            save = primary_button(ui, "Save", s.form != s.saved);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                check = outline_button(ui, "Check", s.form.is_set_up() && !busy);
            });
        });
        let (color, words) = match (&s.result, busy) {
            (_, true) => (None, "Asking Discord…"),
            (Some(Ok(words)), _) => (Some(kit::pal::mint()), words.as_str()),
            (Some(Err(why)), _) => (Some(kit::pal::error()), why.as_str()),
            (None, _) if !s.saved.is_set_up() => (None, "Off until the client secret is saved. Friends see nothing of it until then."),
            (None, _) => return,
        };
        ui.horizontal(|ui| {
            if let Some(color) = color {
                kit::dot(ui, color, 8.0);
            }
            ui.label(RichText::new(words).color(if color.is_some() { kit::pal::text() } else { kit::pal::muted() }));
        });
    });
    let s = &mut app.signin;
    if save || check {
        s.form.client_secret = s.form.client_secret.trim().to_owned();
        // "Check" is about the secret: a role is only changed by "Save".
        let mut form = s.form.clone();
        if !save {
            (form.role, form.friends_role) = (s.saved.role.clone(), s.saved.friends_role.clone());
        }
        if let Err(e) = form.save(&ws) {
            s.result = Some(Err(format!("Couldn't save: {e}")));
            return;
        }
        s.saved = form;
        s.result = None;
    }
    if check {
        let (tx, rx) = mpsc::channel();
        let (secret, egui) = (s.form.client_secret.clone(), app.egui.clone());
        std::thread::spawn(move || {
            let _ = tx.send(check_secret(API, &secret));
            egui.request_repaint();
        });
        s.pending = Some(rx);
    }
}

/// Read the settings once for each workspace, and ask the bot for the roles.
/// For Friends > Who gets in, which changes the role and "must sign in".
pub fn load(app: &mut App, ws: &Path) {
    if app.signin.loaded_for.as_deref() != Some(ws) {
        let saved = SignInSettings::load(ws);
        app.signin = SignInUi { form: saved.clone(), saved, loaded_for: Some(ws.to_owned()), ..SignInUi::default() };
        list_roles(&mut app.signin, ws, app.egui.clone());
    }
}

/// Is the file there and unreadable? Then nothing is written over it: it holds
/// the client secret.
pub fn damaged(ws: &Path) -> bool {
    match std::fs::read(ws.join("discord-signin.json")) {
        Ok(bytes) => serde_json::from_slice::<SignInSettings>(&bytes).is_err(),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Change one setting in the file and nothing else; what is typed on Setup
/// but not saved stays typed.
pub fn change(s: &mut SignInUi, ws: &Path, edit: impl Fn(&mut SignInSettings)) -> Result<(), String> {
    if damaged(ws) {
        return Err("discord-signin.json can't be read, so nothing was changed.".to_owned());
    }
    let mut saved = SignInSettings::load(ws);
    edit(&mut saved);
    saved.save(ws).map_err(|e| format!("Couldn't save: {e}"))?;
    edit(&mut s.form);
    s.saved = saved;
    Ok(())
}

impl SignInUi {
    pub fn saved(&self) -> &SignInSettings {
        &self.saved
    }

    /// The server's roles, or why they can't be listed; `None` while asking.
    pub fn roles(&self) -> Option<Result<&[GuildRole], &str>> {
        self.roles.as_ref().map(|r| r.as_deref().map_err(String::as_str))
    }

    pub fn listing(&self) -> bool {
        self.listing.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::accounts::{approve, heard, sign_in, Heard, Profile};

    #[test]
    fn a_change_of_role_names_those_it_may_cost_their_approval() {
        let dir = std::env::temp_dir().join(format!("banada-signin-card-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let role = |id: &str, name: &str| ChosenRole { id: id.into(), name: name.into() };
        let (old, new) = (role("900", "old"), role("901", "the boys"));
        for (n, name) in ["ann", "bo", "cy"].iter().enumerate() {
            let who = Profile { id: format!("100000{n}"), username: (*name).into(), ..Profile::default() };
            sign_in(&dir, &n.to_string().repeat(32), &who, None, None, 10).unwrap();
        }
        heard(&dir, "1000001", &Heard { member: true, role: Some(old.clone()), has_role: Some(true) }, 10).unwrap();
        approve(&dir, "1000002").unwrap();
        let mut all = Accounts::read(&dir).unwrap();
        let ann = all.accounts.get_mut("1000000").unwrap();
        (ann.approved, ann.approved_by) = (true, Some(ApprovedBy::Membership));

        let words = change_words(&all, Some(&old), Some(&new));
        assert_eq!(words.len(), 2, "{words:?}");
        assert!(words[0].contains("server member: ann.") && words[0].contains("\"the boys\""), "{words:?}");
        assert!(words[1].contains("picked before: bo.") && !words.concat().contains("cy"), "{words:?}");
        assert!(change_words(&all, Some(&new), Some(&role("901", "renamed"))).is_empty(), "the same role");
        assert_eq!(change_words(&all, Some(&new), None).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

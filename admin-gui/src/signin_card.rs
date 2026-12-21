//! "Sign in with Discord" on the Health page: the Discord application's
//! client secret, and whether friends have to sign in.
//!
//! It lives in `<workspace>\discord-signin.json`, where the site server reads
//! it with every sign-in, so a change counts at once.

use std::{path::PathBuf, sync::mpsc};

use banada_admin::{
    accounts::SignInSettings,
    discord_login::{check_secret, API},
};
use banada_core::account::REDIRECT;
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, RichText};

use crate::{app::App, theme::*};

#[derive(Default)]
pub struct SignInUi {
    /// The workspace `form` was read from.
    loaded_for: Option<PathBuf>,
    form: SignInSettings,
    saved: SignInSettings,
    /// "Check" running, and what it said.
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    result: Option<Result<String, String>>,
}

pub fn tick(app: &mut App) {
    let s = &mut app.signin;
    if let Some(result) = s.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
        s.result = Some(result);
        s.pending = None;
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let Some(ws) = app.ws.as_ref().map(|ws| ws.root.clone()) else { return };
    if app.signin.loaded_for.as_ref() != Some(&ws) {
        let saved = SignInSettings::load(&ws);
        app.signin = SignInUi { form: saved.clone(), saved, loaded_for: Some(ws.clone()), ..SignInUi::default() };
    }
    let (mut save, mut check) = (false, false);
    kit::card(ui, |ui| {
        let s = &mut app.signin;
        ui.label(RichText::new("Sign in with Discord").font(bold(16.0)).color(TEXT));
        ui.label(
            RichText::new(
                "Friends sign in for what they share: buddies, Request help and Send files. In Discord's Developer Portal, \
                 open your Banada application, then OAuth2. Add the redirect below there, press Reset Secret, and paste \
                 the client secret here.",
            )
            .color(DESC),
        );
        ui.add_space(8.0);
        field_label(ui, "Redirect");
        ui.horizontal(|ui| {
            ui.label(RichText::new(REDIRECT).font(mono(13.0)).color(TEXT));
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
            ui.label(RichText::new("This counts once the client secret is saved: until then nobody can sign in.").color(AMBER));
        }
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
            (Some(Ok(words)), _) => (Some(GREEN), words.as_str()),
            (Some(Err(why)), _) => (Some(RED), why.as_str()),
            (None, _) if !s.saved.is_set_up() => (None, "Off until the client secret is saved. Friends see nothing of it until then."),
            (None, _) => return,
        };
        ui.horizontal(|ui| {
            if let Some(color) = color {
                kit::dot(ui, color, 8.0);
            }
            ui.label(RichText::new(words).color(if color.is_some() { TEXT } else { MUTED }));
        });
    });
    let s = &mut app.signin;
    if save || check {
        s.form.client_secret = s.form.client_secret.trim().to_owned();
        if let Err(e) = s.form.save(&ws) {
            s.result = Some(Err(format!("Couldn't save the client secret: {e}")));
            return;
        }
        s.saved = s.form.clone();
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

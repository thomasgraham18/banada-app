//! "Only me" on the Today page: the pretend friend (on the Buddies page), which PCs are the owner's (only they get a
//! private release) and the "closed for work" switch that shuts Banada for
//! everyone else (`banada_admin::private`).
//!
//! Closing also puts the message where every version of Banada shows one, the
//! message on Home, and opening puts back what was there.

// Today let go of it; Friends > Who gets in takes its PCs and its switch.
#![allow(dead_code)]

use std::path::PathBuf;

use banada_admin::{
    private::{self, Owner},
    site_settings::SiteSettings,
    usage,
};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{app::App, layout, server_page::publish_list, theme::*};

#[derive(Default)]
pub struct OwnerUi {
    /// The workspace `owner` was read from.
    loaded_for: Option<PathBuf>,
    owner: Option<Result<Owner, String>>,
    /// The message as typed.
    message: String,
    this_pc: Option<String>,
}

pub enum Press {
    Close,
    Open,
    SaveMessage,
    Add(String),
    Remove(String),
}

/// Put `message` on everyone's Home and send the list out.
fn show_on_home(app: &mut App, message: Option<String>, done: &'static str) {
    let Some(mock) = app.ws.as_ref().map(|ws| ws.mock()) else { return };
    let saved = SiteSettings::load(&mock).and_then(|mut settings| {
        settings.message = message;
        settings.save(&mock)?;
        Ok(settings.cleaned())
    });
    match saved {
        Ok(saved) => {
            if let Some(site) = &mut app.site {
                site.form.message = saved.message.clone();
                site.saved = saved;
            }
            app.job("sending the message", move |ctx| {
                let sent = publish_list(ctx);
                ctx.reload()?;
                sent?;
                Ok(done.to_owned())
            });
        }
        Err(e) => app.status = Some((format!("Couldn't change the message on Home: {e}"), true)),
    }
}

pub fn act(app: &mut App, press: Press) {
    let Some(ws) = app.ws.as_ref() else { return };
    let dir = usage::dir_for_site(&ws.site());
    // Read again: the server or a release may have added a PC since.
    let mut owner = match Owner::read(&dir) {
        Ok(owner) => owner,
        Err(e) => {
            app.status = Some((e, true));
            return;
        }
    };
    let on_home = SiteSettings::load(&ws.mock()).ok().and_then(|s| s.message);
    let typed = app.owner.message.trim().to_owned();
    let mut home: Option<(Option<String>, &'static str)> = None;
    match press {
        Press::Add(id) => {
            owner.pcs.insert(id);
        }
        Press::Remove(id) => {
            owner.pcs.remove(&id);
        }
        Press::Close => {
            // The PC this is pressed on is his: never shut it out.
            if let Some(id) = &app.owner.this_pc {
                owner.pcs.insert(id.clone());
            }
            if !owner.closed {
                owner.message_before = on_home;
            }
            owner.closed = true;
            owner.message = typed;
            home = Some((Some(owner.closed_message().to_owned()), "Banada is closed to everyone but you."));
        }
        Press::SaveMessage => {
            owner.message = typed;
            home = Some((Some(owner.closed_message().to_owned()), "Friends see the new message."));
        }
        Press::Open => {
            owner.closed = false;
            home = Some((owner.message_before.take(), "Banada is open to friends again."));
        }
    }
    if let Err(e) = owner.save(&dir) {
        app.status = Some((format!("Couldn't save that: {e}"), true));
        return;
    }
    app.owner.owner = Some(Ok(owner));
    if let Some((message, done)) = home {
        show_on_home(app, message, done);
    }
}

/// Read `owner.json`, once for each workspace.
pub fn load(app: &mut App, root: &std::path::Path, site: &std::path::Path) {
    let state = &mut app.owner;
    if state.loaded_for.as_deref() != Some(root) {
        let read = Owner::read(&usage::dir_for_site(site));
        state.message = read.as_ref().map(|o| o.closed_message().to_owned()).unwrap_or_default();
        state.owner = Some(read);
        state.this_pc = private::this_pcs_id();
        state.loaded_for = Some(root.to_owned());
    }
}

impl OwnerUi {
    /// `owner.json` as last read; `None` before that.
    pub fn owner(&self) -> Option<Result<&Owner, &str>> {
        self.owner.as_ref().map(|o| o.as_ref().map_err(String::as_str))
    }

    pub fn this_pc(&self) -> Option<&str> {
        self.this_pc.as_deref()
    }

    /// The closed message as typed.
    pub fn message(&mut self) -> &mut String {
        &mut self.message
    }

    /// Read the file again next frame.
    pub fn forget(&mut self) {
        self.loaded_for = None;
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let Some(ws) = app.ws.as_ref() else { return };
    let (root, site) = (ws.root.clone(), ws.site());
    load(app, &root, &site);
    let state = &mut app.owner;
    let pending = private::pending(&site);
    let public = private::released_in(&site);
    let friends = app.usage.as_deref().unwrap_or(&[]);
    let name_of = |id: &str| {
        friends.iter().find(|f| f.id.as_deref() == Some(id)).map(|f| f.label())
    };
    let mut press = None;
    let mut ask_pretend = false;
    let busy = app.busy.is_some();
    layout::card(ui, "Only me", |_| (), |ui| {
        let owner = match &state.owner {
            Some(Ok(owner)) => owner,
            Some(Err(e)) => {
                ui.label(RichText::new(e).color(kit::pal::error()));
                return;
            }
            None => return,
        };
        if let (Some(mine), Some(theirs)) = (&pending, &public) {
            ui.label(
                RichText::new(format!("{mine} is on your PCs only; friends have {theirs}. Give it to them under Release Banada."))
                    .color(kit::pal::amber()),
            );
        }
        ui.add_space(6.0);
        field_label(ui, "Your PCs");
        if owner.pcs.is_empty() {
            ui.label(RichText::new("None yet. Add one before closing Banada.").color(kit::pal::muted()));
        }
        for id in &owner.pcs {
            ui.horizontal(|ui| {
                let mine = state.this_pc.as_ref() == Some(id);
                let name = match (name_of(id), mine) {
                    (Some(name), true) => format!("{name} (this PC)"),
                    (Some(name), false) => name,
                    (None, true) => "This PC".to_owned(),
                    (None, false) => "A PC that hasn't been seen lately".to_owned(),
                };
                ui.label(RichText::new(name).color(kit::pal::text_body()));
                // Not the last one while closed: the switch would let everyone in.
                if (!owner.closed || owner.pcs.len() > 1) && kit::link(ui, "Remove", kit::pal::muted(), true) {
                    press = Some(Press::Remove(id.clone()));
                }
            });
        }
        ui.horizontal(|ui| {
            if let Some(id) = state.this_pc.as_ref().filter(|id| !owner.pcs.contains(*id)) {
                if outline_button(ui, "Add this PC", true) {
                    press = Some(Press::Add(id.clone()));
                }
            }
            egui::ComboBox::from_id_salt("owner-add-pc").selected_text("Add another of your PCs").width(260.0).show_ui(ui, |ui| {
                for f in friends {
                    let Some(id) = f.id.as_ref().filter(|id| !owner.pcs.contains(*id)) else { continue };
                    if ui.selectable_label(false, f.label()).clicked() {
                        press = Some(Press::Add(id.clone()));
                    }
                }
            });
        });
        ui.add_space(12.0);
        let words = if owner.closed { "Banada is closed to everyone but your PCs." } else { "Banada is open to friends." };
        ui.label(RichText::new(words).color(if owner.closed { kit::pal::amber() } else { kit::pal::text_body() }));
        let label = field_label(ui, "What friends read while it's closed");
        ui.add(egui::TextEdit::singleline(&mut state.message).desired_width(f32::INFINITY)).labelled_by(label.id);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if owner.closed {
                if primary_button(ui, "Open to friends", !busy) {
                    press = Some(Press::Open);
                }
                if state.message.trim() != owner.closed_message() && outline_button(ui, "Save message", !busy) {
                    press = Some(Press::SaveMessage);
                }
            } else if outline_button(ui, "Close to friends", !busy && !owner.pcs.is_empty()) {
                press = Some(Press::Close);
            }
        });
        ui.label(
            RichText::new("Closing keeps every approval, buddy, shell and save. Packs and online features pause; what is already on their PCs still opens.")
                .color(kit::pal::muted()),
        );
        ui.add_space(12.0);
        ui.label(RichText::new("See what a new friend sees").color(kit::pal::text_body()));
        if outline_button(ui, "Open a pretend friend…", true) {
            ask_pretend = true;
        }
    });
    if ask_pretend {
        app.go(crate::app::Screen::Buddies);
        app.buddies_ui.pick_pretend();
    }
    if let Some(press) = press {
        act(app, press);
    }
}

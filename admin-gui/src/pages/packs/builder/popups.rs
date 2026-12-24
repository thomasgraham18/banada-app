//! The pop-ups of an open pack: naming a folder, adding a place, deleting and
//! the manifest.

use banada_admin::{default_kind, LocationKind};
use banada_ui::panes::{self, Btn, Cta, CY};
use banada_ui::plural;
use eframe::egui;

use super::{
    model::{capital, kind_choices, kind_help, kind_key},
    node_count, Act, InlineKind,
};
use crate::{
    app::App,
    pages::packs::{ask_danger, ask_name, buttons, not_now},
};

/// One at a time.
pub(crate) fn popups(app: &mut App, ctx: &egui::Context, acts: &mut Vec<Act>) {
    if app.confirm_delete.is_some() || app.builder.pack.is_empty() {
        return;
    }
    let at_place = app.builder.selected_path.is_empty();
    let location = app.builder.selected_location.clone();
    if let Some(inline) = &mut app.builder.inline {
        let (title, yes) = match inline.kind {
            InlineKind::NewFolder => ("A new folder", "Add it"),
            InlineKind::Rename if at_place => ("Rename this place", "Rename it"),
            InlineKind::Rename => ("Rename this folder", "Rename it"),
        };
        match ask_name(ctx, title, "What is it called", "", yes, &mut inline.text) {
            Some(true) => acts.push(Act::ConfirmInline),
            Some(false) => app.builder.inline = None,
            None => {}
        }
    } else if app.builder.confirm_delete {
        let count = plural(node_count(app), "file");
        let what = if at_place {
            format!("The place {location}, its settings and its {count} go from the pack.")
        } else {
            format!("This folder and its {count} go from the pack.")
        };
        let words = format!("{what} Your original files are not touched.");
        match ask_danger(ctx, "Delete this?", &words, "Delete it") {
            Some(true) => acts.push(Act::DeleteFolder),
            Some(false) => app.builder.confirm_delete = false,
            None => {}
        }
    } else if let Some(name) = app.builder.confirm_file.clone() {
        let words = format!("{name} goes from the pack. Your original files are not touched.");
        if let Some(yes) = ask_danger(ctx, "Delete this?", &words, "Delete it") {
            app.builder.confirm_file = None;
            if yes {
                acts.push(Act::RemoveFile(name));
            }
        }
    } else if app.builder.new_location.is_some() {
        new_place(app, ctx, acts);
    } else if let Some(text) = app.builder.preview.clone() {
        manifest(app, ctx, &text);
    }
}

/// A name, and a kind guessed from the name until the owner picks one.
fn new_place(app: &mut App, ctx: &egui::Context, acts: &mut Vec<Act>) {
    let status = app.status.clone();
    let busy = app.busy.is_some();
    let Some(new) = &mut app.builder.new_location else { return };
    let k = panes::window_scale(ctx);
    let mut close = false;
    let closed = panes::ask(ctx, k, "Another place on their PC", CY, false, |ui| {
        let field = panes::field(ui, k, "Name", &mut new.name, "Like: Downloads, Tool");
        if field.changed() && !new.kind_touched {
            new.kind = default_kind(new.name.trim());
        }
        let choices = kind_choices();
        let names: Vec<&str> = choices.iter().map(|c| c.1.as_str()).collect();
        let now = choices.iter().position(|c| c.0 == kind_key(new.kind)).unwrap_or(0);
        if let Some(i) = panes::pick(ui, k, "Type of place", &names, now) {
            if let Some(kind) = LocationKind::ALL.iter().find(|x| kind_key(**x) == choices[i].0) {
                new.kind = *kind;
                new.kind_touched = true;
            }
        }
        panes::fade(ui, k, &capital(&kind_help(new.kind)));
        // Why the name was refused.
        if let Some((why, true)) = &status {
            panes::say(ui, k, 14.0, panes::ER, why);
        }
        let ready = !busy && !new.name.trim().is_empty();
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        buttons(ui, k, |ui| {
            if not_now(ui, k) {
                close = true;
            }
            if panes::cta(ui, k, Cta::Small, "Add it", ready).clicked() || (entered && ready) {
                acts.push(Act::ConfirmAddLocation);
            }
        });
    });
    if close || closed {
        app.builder.new_location = None;
    }
}

fn manifest(app: &mut App, ctx: &egui::Context, text: &str) {
    let k = panes::window_scale(ctx);
    let mut close = false;
    let closed = panes::ask(ctx, k, "The manifest", CY, true, |ui| {
        panes::note(ui, k, "What friends\u{2019} Banada reads about this pack.");
        panes::gap(ui, k, 10.0);
        // Never higher than the pop-up has room for, or both would scroll.
        let high = k.l(520.0).min(ui.ctx().content_rect().height() - k.l(300.0));
        egui::ScrollArea::both().id_salt("manifest").max_height(high).min_scrolled_height(high).show(ui, |ui| {
            // Read-only, and it can be selected and copied.
            let mut text = text;
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .font(k.font(banada_ui::mono, 13.0))
                    .desired_width(f32::INFINITY)
                    .frame(egui::Frame::NONE),
            );
        });
        buttons(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Close").clicked() {
                close = true;
            }
        });
    });
    if close || closed {
        app.builder.preview = None;
    }
}

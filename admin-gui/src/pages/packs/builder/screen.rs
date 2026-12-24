//! The pack's own screen: its places with their folders, where the selected
//! place goes, and everything about the pack.

use banada_admin::LocationKind;
use banada_ui::panes::{self, Cell, Page, Track::Fr, Tracks};
use eframe::egui;

use super::{
    model::{capital, folder_field, kind_choices, kind_help, kind_key, set_opt},
    Act,
};
use crate::app::{App, Screen};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut acts = Vec::new();
    let mut back = false;
    super::sync(app);
    let download = super::is_download(app);
    let name = if app.builder.form.name.is_empty() { app.builder.pack.clone() } else { app.builder.form.name.clone() };
    app.packs_tab = super::area(app);
    panes::page(ui, "builder", |ui, p| {
        crate::pages::packs::bar(app, ui, p, true, "builder", |ui, _| {
            back = panes::lk(ui, p.k, "Back to packs").clicked();
        });
        panes::title(ui, p, &name);
        panes::gap(ui, p.k, 12.0);
        let three = Tracks::new(&[Fr(1.3), Fr(1.0), Fr(1.0)]).small(&[Fr(1.0), Fr(1.0)]).tight(&[Fr(1.0)]);
        let two = Tracks::new(&[Fr(1.5), Fr(1.0)]).tight(&[Fr(1.0)]);
        if download {
            panes::grid(ui, p, "builder", &two, &[Cell::scroll(), Cell::scroll()], |ui, column| match column {
                0 => super::files(app, ui, p, &name, true, &mut acts),
                _ => the_pack(app, ui, p, &mut acts),
            });
        } else {
            panes::grid(ui, p, "builder", &three, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, column| match column {
                0 => super::files(app, ui, p, &name, true, &mut acts),
                1 => place(app, ui, p),
                _ => the_pack(app, ui, p, &mut acts),
            });
        }
    });
    let ctx = ui.ctx().clone();
    super::popups(app, &ctx, &mut acts);
    crate::pages::packs::popups(app, &ctx);
    if app.screen == Screen::Builder {
        super::finish(app, &ctx, acts);
    }
    if back {
        let tab = app.packs_tab;
        app.go_to(Screen::Packs, crate::pages::Tab::Packs(tab));
    }
}

fn the_pack(app: &mut App, ui: &mut egui::Ui, p: Page, acts: &mut Vec<Act>) {
    super::about(app, ui, p, true, acts);
    super::friends(app, ui, p, acts);
}

/// The selected place's settings: a kind, then only the fields that kind uses.
/// Changes are saved by the autosave.
fn place(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let Some(edit) = &mut app.builder.location_edit else {
        panes::sec(ui, k, "Where it goes", "", |ui| panes::note(ui, k, "Add a place to install to first."));
        return;
    };
    let title = format!("Where {} goes", edit.key);
    let l = &mut edit.edit;
    panes::sec(ui, k, &title, "", |ui| {
        let choices = kind_choices();
        let names: Vec<&str> = choices.iter().map(|c| c.1.as_str()).collect();
        let now = choices.iter().position(|c| c.0 == kind_key(l.kind)).unwrap_or(0);
        if let Some(i) = panes::pick(ui, k, "Type of place", &names, now) {
            if let Some(kind) = LocationKind::ALL.iter().find(|x| kind_key(**x) == choices[i].0) {
                l.kind = *kind;
            }
        }
        let field = |ui: &mut egui::Ui, label: &str, value: &mut Option<String>, hint: &str| {
            let mut text = value.clone().unwrap_or_default();
            if panes::field(ui, k, label, &mut text, hint).changed() {
                set_opt(value, text);
            }
        };
        if l.uses_app_id() {
            let label = if l.kind == LocationKind::SteamWorkshop { "Steam app id" } else { "Steam app id (optional)" };
            field(ui, label, &mut l.steam_app_id, "Like 489830");
        }
        if l.uses_folder() {
            let (label, hint) = folder_field(l.kind);
            field(ui, label, &mut l.folder, hint);
        }
        if l.uses_path() {
            field(ui, "Path", &mut l.path, "Like %USERPROFILE%/Foo");
        }
        field(ui, "File that proves it\u{2019}s the right folder (optional)", &mut l.verify_file, "Like SkyrimSE.exe");
        if l.uses_hint() {
            field(ui, "Hint when your friend picks the folder (optional)", &mut l.hint, "Like: pick the folder MO2 is in");
        }
        panes::fade(ui, k, &capital(&kind_help(l.kind)));
    });
}

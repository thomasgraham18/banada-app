//! The Downloads page: a flat list of download packs (plain files friends
//! save to a folder). No games and no install settings: a download pack is a
//! name, a description and files. They live in `mock/downloads/`.

use banada_admin::workspace::DOWNLOADS_FOLDER;
use eframe::egui;

use crate::{
    app::{chrome, App, Screen},
    layout,
    mods_page::{self, confirm_box, message_line, name_box, pack_list, row_of, Act, Kind, PackRow},
    theme::*,
};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Downloads);
    let mut act: Option<Act> = None;
    let busy = app.busy.is_some();
    let rows: Vec<PackRow> = app.download_packs().into_iter().map(|(game, p)| row_of(app, &game, p)).collect();

    let mut pressed = (None, false);
    layout::page(ui, "downloads", |ui| {
        let start = layout::header(ui, "Mods & files", "Downloads are files friends save to a folder. Nothing gets installed.", |ui| {
            app.new_pack.is_none() && primary_button(ui, "+ New download", !busy)
        });
        if start {
            act = Some(Act::StartNewPack);
        }
        message_line(ui, app);
        if let Some(target) = app.confirm_delete.clone() {
            if let Some(a) = confirm_box(ui, app, &target) {
                act = Some(a);
            }
        }
        pressed = mods_page::with_rail(app, ui, |app, ui| {
            if let Some(text) = &mut app.new_pack {
                if let Some(ok) = name_box(ui, "new-download", "Name", "e.g. Wallpapers", text) {
                    act = Some(if ok {
                        Act::CreatePack(Kind::Download, DOWNLOADS_FOLDER.to_owned(), text.trim().to_owned())
                    } else {
                        Act::CancelNew
                    });
                }
                ui.add_space(12.0);
            }
            if let Some(a) = pack_list(ui, &rows, "No downloads yet. Use + New download.", !busy) {
                act = Some(a);
            }
        });
    });
    // Picking a game from here leads to it.
    if let Some(game) = pressed.0 {
        app.go(Screen::Mods);
        mods_page::perform(app, game);
    }
    if let Some(act) = act {
        mods_page::perform(app, act);
    }
}

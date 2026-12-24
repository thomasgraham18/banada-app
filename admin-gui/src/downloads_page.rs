//! The Downloads page: a flat list of download packs (plain files friends
//! save to a folder). No games and no install settings: a download pack is a
//! name, a description and files. They live in `mock/downloads/`.

use crate::pages::{packs::PacksTab, Tab};
use banada_admin::workspace::DOWNLOADS_FOLDER;
use banada_ui::neon;
use eframe::egui;

use crate::{
    app::{App, Screen},
    layout,
    mods_page::{self, confirm_box, message_line, name_box, pack_list, row_of, Act, Kind, PackRow},
    theme::*,
};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut act: Option<Act> = None;
    let mut game: Option<Act> = None;

    layout::page(ui, "downloads", |ui| {
        layout::header(ui, "Mods & files", "Downloads are files friends save to a folder. Nothing gets installed.", |_| ());
        message_line(ui, app);
        if let Some(target) = app.confirm_delete.clone() {
            if let Some(a) = confirm_box(ui, app, &target) {
                act = Some(a);
            }
        }
        let parts = [neon::column(0.8, 0), neon::column(1.2, 1), neon::column(2.4, 1)];
        neon::columns(ui, &parts, |ui, part| match part {
            0 => game = mods_page::rail(app, ui).0,
            1 => list(app, ui, "", &mut act),
            _ => neon::note(ui, "Pick a download to see its files and publish it."),
        });
    });
    // Picking a game from here leads to it.
    if let Some(game) = game {
        app.go_to(Screen::Packs, Tab::Packs(PacksTab::Games));
        mods_page::perform(app, game);
    }
    if let Some(act) = act {
        mods_page::perform(app, act);
    }
}

/// Every download pack. `open` is the one shown.
pub fn list(app: &mut App, ui: &mut egui::Ui, open: &str, act: &mut Option<Act>) {
    let busy = app.busy.is_some();
    let rows: Vec<PackRow> = app.download_packs().into_iter().map(|(game, p)| row_of(app, &game, p)).collect();
    let can_start = app.new_pack.is_none();
    let start = layout::card(
        ui,
        "Downloads",
        |ui| can_start && link(ui, "+ New download", ACCENT, !busy),
        |ui| {
            if let Some(text) = &mut app.new_pack {
                if let Some(ok) = name_box(ui, "new-download", "Name", "e.g. Wallpapers", text) {
                    *act = Some(if ok {
                        Act::CreatePack(Kind::Download, DOWNLOADS_FOLDER.to_owned(), text.trim().to_owned())
                    } else {
                        Act::CancelNew
                    });
                }
                ui.add_space(12.0);
            }
            if let Some(a) = pack_list(ui, &rows, open, "No downloads yet. Use + New download.", !busy) {
                *act = Some(a);
            }
        },
    )
    .0;
    if start {
        *act = Some(Act::StartNewPack);
    }
}

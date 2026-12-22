//! The Downloads page: a flat list of download packs (plain files friends
//! save to a folder). No games and no install settings: a download pack is a
//! name, a description and files. They live in `mock/downloads/`.

use banada_admin::workspace::DOWNLOADS_FOLDER;
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::{
    app::{chrome, App, Screen},
    mods_page::{self, confirm_box, message_line, name_box, pack_list, row_of, Act, Kind, PackRow},
    theme::*,
};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Downloads);
    let mut act: Option<Act> = None;
    let busy = app.busy.is_some();
    let rows: Vec<PackRow> = app.download_packs().into_iter().map(|(game, p)| row_of(app, &game, p)).collect();

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 32, right: 32, top: 28, bottom: 16 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(900.0));
                ui.horizontal(|ui| {
                    kit::heading(ui, "Downloads");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if app.new_pack.is_none() && primary_button(ui, "+ New download", !busy) {
                            act = Some(Act::StartNewPack);
                        }
                    });
                });
                ui.label(
                    RichText::new("Files your friends save straight to a folder they pick. Nothing gets installed.")
                        .color(kit::pal::text_body()),
                );
                ui.add_space(20.0);
                message_line(ui, app);
                if let Some(target) = app.confirm_delete.clone() {
                    if let Some(a) = confirm_box(ui, app, &target) {
                        act = Some(a);
                    }
                }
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

    if let Some(act) = act {
        mods_page::perform(app, act);
    }
}

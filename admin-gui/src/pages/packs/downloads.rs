//! Packs > Downloads: plain files friends save to a folder. No games and no
//! install settings.

use banada_admin::workspace::DOWNLOADS_FOLDER;
use banada_ui::{
    human_size,
    panes::{self, Btn, Cell, Page, Row, Track::Fix, Track::Fr, Tracks, CY},
    plural,
    sticker::Sticker,
};
use eframe::egui;

use super::{ask_name, builder, games};
use crate::{
    app::App,
    mods_page::{self, Act, Kind},
};

/// (folder, id, name, what's in it)
fn downloads(app: &App) -> Vec<(String, String, String, String)> {
    app.download_packs()
        .into_iter()
        .map(|(game, p)| {
            let name = p.config.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| p.id.clone());
            let what = app
                .plan_for(&p.id)
                .map(|p| format!("{}, {}", plural(p.files, "file"), human_size(p.bytes)))
                .unwrap_or_else(|| "Empty".to_owned());
            (game, p.id.clone(), name, what)
        })
        .collect()
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut acts = Vec::new();
    let mut list = None;
    let all = downloads(app);
    let candidates: Vec<(String, String)> = all.iter().map(|d| (d.0.clone(), d.1.clone())).collect();
    let open = builder::keep_open(app, true, &candidates);
    if open {
        builder::sync(app);
    }
    let name = all.iter().find(|d| d.1 == app.builder.pack).map(|d| d.2.clone()).unwrap_or_default();
    panes::page(ui, "packs-downloads", |ui, p| {
        super::bar(app, ui, p, true, |ui, app| super::send_everything(app, ui, p.k));
        let tracks = Tracks::new(&games::TRACKS).small(&[Fix(260.0), Fr(1.0)]).tight(&[Fr(1.0)]);
        panes::grid(ui, p, "downloads", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, column| match column {
            0 => rail(app, ui, p, &all, &mut list),
            1 if open => builder::files(app, ui, p, &name, false, &mut acts),
            _ if open && column == 2 => {
                builder::about(app, ui, p, false, &mut acts);
                builder::friends(app, ui, p, &mut acts);
            }
            _ => {}
        });
    });
    let ctx = ui.ctx().clone();
    if open {
        builder::popups(app, &ctx, &mut acts);
    }
    if app.confirm_delete.is_none() {
        if let Some(text) = &mut app.new_pack {
            match ask_name(&ctx, "Something new", "What is it called", "Like: Wallpapers", "Add it", text) {
                Some(true) => list = Some(Act::CreatePack(Kind::Download, DOWNLOADS_FOLDER.to_owned(), text.trim().to_owned())),
                Some(false) => list = Some(Act::CancelNew),
                None => {}
            }
        }
    }
    if open {
        builder::finish(app, &ctx, acts);
    }
    if let Some(act) = list {
        builder::save(app);
        mods_page::perform(app, act);
    }
}

fn rail(app: &mut App, ui: &mut egui::Ui, p: Page, all: &[(String, String, String, String)], act: &mut Option<Act>) {
    let k = p.k;
    let mut pick = None;
    panes::sec(ui, k, "Downloads", "", |ui| {
        if all.is_empty() {
            panes::empty(ui, k, Sticker::PlaceDepot, "No downloads yet", "Files your friends save to a folder. Nothing gets installed.");
        }
        for (game, id, name, what) in all {
            let chosen = *id == app.builder.pack;
            let (word, color) = games::standing(app, id);
            if Row::new(name).sub(what).dot(color).value(word, color).on(chosen).show(ui, k).clicked() && !chosen {
                pick = Some((game.clone(), id.clone()));
            }
        }
        let mut new = |ui: &mut egui::Ui| {
            let how = if app.busy.is_some() { Btn::Off } else { Btn::Line(CY) };
            if panes::btn(ui, k, how, "New download").clicked() {
                *act = Some(Act::StartNewPack);
            }
        };
        if all.is_empty() {
            // Under the middle of the words above it.
            ui.vertical_centered(new);
        } else {
            panes::bt(ui, k, |ui| new(ui));
        }
    });
    if let Some((game, id)) = pick {
        builder::open(app, game, id);
    }
}

//! Packs > Other games: the games at the left, then the open pack of the chosen
//! one. A game is just a name; where files go is set per pack.

use banada_admin::{workspace::DOWNLOADS_FOLDER, Experience, PackState};
use banada_ui::{
    panes::{self, Btn, Cell, Page, Row, Track::Fix, Track::Fr, Tracks, AM, CY, MI, MUT},
    plural,
    sticker::Sticker,
};
use eframe::egui;

use super::{ask_name, builder};
use crate::{
    app::App,
    mods_page::{self, Act, DeleteTarget, Kind},
};

pub(super) const TRACKS: [panes::Track; 3] = [Fix(300.0), Fr(1.5), Fr(1.0)];

/// How a pack stands, in a word.
pub(super) fn standing(app: &App, pack: &str) -> (&'static str, egui::Color32) {
    match app.plan_for(pack).map(|p| &p.state) {
        Some(PackState::Live { .. }) => ("Live", MI),
        Some(PackState::Modified { .. }) => ("Not sent", AM),
        Some(PackState::Draft) => ("Draft", MUT),
        Some(PackState::Unpublished { .. }) => ("Never sent", CY),
        None => ("Empty", MUT),
    }
}

/// The ids and names of a game's mod packs.
fn packs_of(app: &App, game: &str) -> Vec<(String, String)> {
    app.games
        .iter()
        .filter(|g| g.slug == game)
        .flat_map(|g| g.packs.iter())
        .filter(|p| p.config.experience != Experience::Files)
        .map(|p| (p.id.clone(), p.config.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| p.id.clone())))
        .collect()
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut acts = Vec::new();
    let mut list = None;
    let game = app.selected_game.clone();
    let packs = packs_of(app, &game);
    let candidates: Vec<(String, String)> = packs.iter().map(|(id, _)| (game.clone(), id.clone())).collect();
    let open = builder::keep_open(app, false, &candidates);
    if open {
        builder::sync(app);
    }
    panes::page(ui, "packs-games", |ui, p| {
        super::bar(app, ui, p, true, |ui, app| super::send_everything(app, ui, p.k));
        let tracks = Tracks::new(&TRACKS).small(&[Fix(260.0), Fr(1.0)]).tight(&[Fr(1.0)]);
        panes::grid(ui, p, "games", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, column| match column {
            0 => games(app, ui, p, &mut list),
            1 if open => {
                pick_pack(app, ui, p, &packs, &mut list);
                builder::files(app, ui, p, "", false, &mut acts);
            }
            1 => no_pack(app, ui, p, &mut list),
            _ if open => {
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
    names(app, &ctx, &mut list);
    if open {
        builder::finish(app, &ctx, acts);
    }
    if let Some(act) = list {
        // Another game or pack: the open one is saved first.
        if matches!(act, Act::SelectGame(_) | Act::CreateGame(_) | Act::CreatePack(..)) {
            builder::save(app);
        }
        mods_page::perform(app, act);
    }
}

/// The list of games, each with how it stands.
fn games(app: &mut App, ui: &mut egui::Ui, p: Page, act: &mut Option<Act>) {
    let k = p.k;
    let busy = app.busy.is_some();
    let games: Vec<(String, String, usize, (&str, egui::Color32))> = app
        .mod_games()
        .iter()
        .map(|g| {
            let packs = packs_of(app, &g.slug);
            let all: Vec<_> = packs.iter().map(|(id, _)| standing(app, id)).collect();
            // The one that wants something done comes first.
            let status = ["Not sent", "Never sent", "Live", "Draft"]
                .iter()
                .find_map(|w| all.iter().find(|s| s.0 == *w).copied())
                .unwrap_or(("No packs", MUT));
            (g.slug.clone(), g.config.name.clone(), packs.len(), status)
        })
        .collect();
    panes::sec(ui, k, "Games", "", |ui| {
        if games.is_empty() {
            panes::empty(ui, k, Sticker::PlaceTower, "No games yet", "Add a game to start making mod packs for it.");
        }
        for (slug, name, packs, (word, color)) in &games {
            let chosen = *slug == app.selected_game;
            let count = plural(*packs, "pack");
            let row = Row::new(name).sub(&count).dot(*color).value(word, *color).on(chosen);
            if row.show(ui, k).clicked() && !chosen {
                *act = Some(Act::SelectGame(slug.clone()));
            }
        }
        if games.is_empty() {
            // Under the middle of the words above it.
            ui.vertical_centered(|ui| {
                if panes::btn(ui, k, if busy { Btn::Off } else { Btn::Line(CY) }, "New game").clicked() {
                    *act = Some(Act::StartNewGame);
                }
            });
            return;
        }
        panes::bt(ui, k, |ui| {
            let how = |look| if busy { Btn::Off } else { look };
            if panes::btn(ui, k, how(Btn::Line(CY)), "New game").clicked() {
                *act = Some(Act::StartNewGame);
            }
            if !app.selected_game.is_empty() {
                if panes::btn(ui, k, how(Btn::Quiet), "Rename game\u{2026}").clicked() {
                    app.builder.renaming_game = Some(app.form.name.clone());
                }
                // The downloads folder holds every download pack: it is never
                // deleted as a game.
                let downloads = app.selected_game.eq_ignore_ascii_case(DOWNLOADS_FOLDER);
                if !downloads && panes::btn(ui, k, how(Btn::Quiet), "Delete game\u{2026}").clicked() {
                    *act = Some(Act::AskDelete(DeleteTarget::Game(app.selected_game.clone())));
                }
            }
        });
    });
}

/// The chosen game's packs, and a new one.
fn pick_pack(app: &mut App, ui: &mut egui::Ui, p: Page, packs: &[(String, String)], act: &mut Option<Act>) {
    let k = p.k;
    let chosen = packs.iter().position(|(id, _)| *id == app.builder.pack).unwrap_or(0);
    let names: Vec<&str> = packs.iter().map(|(_, name)| name.as_str()).collect();
    let mut picked = None;
    panes::bt(ui, k, |ui| {
        // Too many for a strip of tabs.
        picked = if packs.len() > 4 {
            panes::pick_named(ui, k, "Pack", &names, chosen)
        } else {
            panes::seg(ui, k, &names, chosen)
        };
        let how = if app.busy.is_some() { MUT } else { CY };
        if panes::lk_in(ui, k, how, "New pack").clicked() && app.busy.is_none() {
            *act = Some(Act::StartNewPack);
        }
    });
    panes::gap(ui, k, 16.0);
    if let Some(i) = picked {
        builder::open(app, app.selected_game.clone(), packs[i].0.clone());
    }
}

fn no_pack(app: &App, ui: &mut egui::Ui, p: Page, act: &mut Option<Act>) {
    let k = p.k;
    if app.selected_game.is_empty() {
        return;
    }
    if app.busy.is_some() {
        panes::loading(ui, k, "Reading the packs\u{2026}");
        return;
    }
    panes::empty(ui, k, Sticker::Sled, "No packs yet", "A pack is what your friends install into this game.");
    ui.vertical_centered(|ui| {
        if panes::btn(ui, k, Btn::Line(CY), "New pack").clicked() {
            *act = Some(Act::StartNewPack);
        }
    });
}

/// The names being typed: a new game, a new pack, a game's new name.
fn names(app: &mut App, ctx: &egui::Context, act: &mut Option<Act>) {
    if app.confirm_delete.is_some() {
        return;
    }
    if let Some(text) = &mut app.new_game {
        match ask_name(ctx, "A new game", "What is it called", "Like: Skyrim", "Add it", text) {
            Some(true) => *act = Some(Act::CreateGame(text.trim().to_owned())),
            Some(false) => *act = Some(Act::CancelNew),
            None => {}
        }
    } else if let Some(text) = &mut app.new_pack {
        match ask_name(ctx, "Something new", "What is it called", "Like: Survival playthrough", "Add it", text) {
            Some(true) => *act = Some(Act::CreatePack(Kind::Mods, app.selected_game.clone(), text.trim().to_owned())),
            Some(false) => *act = Some(Act::CancelNew),
            None => {}
        }
    } else if let Some(text) = &mut app.builder.renaming_game {
        if let Some(yes) = ask_name(ctx, "Rename this game", "Friends see this name", "", "Save", text) {
            if yes {
                app.form.name = text.clone();
                *act = Some(Act::SaveName);
            }
            app.builder.renaming_game = None;
        }
    }
}

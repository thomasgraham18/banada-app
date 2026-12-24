//! Setup > This app: how it looks, which version it is and where its things are.

use banada_admin::health;
use banada_ui::{
    panes::{self, Btn, Cell, Page, Row, Track::*, Tracks},
    sticker::Sticker,
    Zoom,
};
use eframe::egui;

use super::open_folder;
use crate::{app::App, config, self_update::Found};

/// The sizes `Zoom` steps through.
const SIZES: [u16; 7] = [80, 90, 100, 110, 125, 150, 175];

fn zoom_of(percent: u16) -> Zoom {
    let mut zoom = Zoom::default();
    for _ in 0..SIZES.len() {
        zoom = match zoom.percent() {
            now if now < percent => zoom.bigger(),
            now if now > percent => zoom.smaller(),
            _ => break,
        };
    }
    zoom
}

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    super::bar(app, ui, p, false);
    let k = p.k;
    let tracks = Tracks::new(&[Fr(1.0), Fr(1.0), Fr(1.0)]);
    panes::grid(ui, p, "setup-app-cols", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, column| match column {
        0 => looks(app, ui, k),
        1 => about(app, ui, k),
        _ => wrong(ui, k),
    });
}

fn looks(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    panes::sec(ui, k, "How it looks", "", |ui| {
        if panes::sw(ui, k, &mut app.config.compact, "Closer together", "Fits more on the screen").clicked() {
            config::save(&app.config);
        }
        panes::lab(ui, k, "Size of everything");
        let names: Vec<String> = SIZES.iter().map(|s| format!("{s}%")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let now = SIZES.iter().position(|s| *s == app.config.zoom.percent()).unwrap_or(2);
        if let Some(i) = panes::seg_fill(ui, k, &names, now) {
            app.config.zoom = zoom_of(SIZES[i]);
            config::save(&app.config);
        }
        panes::fade(ui, k, "Also Ctrl with + and \u{2212}, or Ctrl and the scroll wheel. Ctrl 0 puts it back.");
    });
}

fn about(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    let repo = app.setup_ui.repo.get_or_insert_with(|| std::env::current_exe().ok().and_then(|exe| health::repo_for_exe(&exe))).clone();
    let sub = match app.self_update.found() {
        Some(Found::Ready { version, .. }) => format!("{version} is ready. Restart from the line at the top"),
        Some(Found::NoBuild { version }) => format!("{version} is released, with no admin build on this PC yet"),
        None if app.setup_ui.looked => "No newer release on your site".to_owned(),
        None => "It looks for a newer one by itself".to_owned(),
    };
    panes::sec(ui, k, "This app", "", |ui| {
        let name = concat!("Banada Admin ", env!("CARGO_PKG_VERSION"));
        Row::new(name).sub(&sub).sticker(Sticker::SnowWalrus).show_with(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Quiet, "Look for a newer one").clicked() {
                app.self_update.look_again();
                app.setup_ui.looked = true;
            }
        });
        if let Some(repo) = &repo {
            let words = repo.display().to_string();
            Row::new("The code").sub(&words).sticker(Sticker::BrickStack).show_with(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Quiet, "Open").clicked() {
                    open_folder(repo);
                }
            });
        }
    });
}

fn wrong(ui: &mut egui::Ui, k: panes::K) {
    panes::sec(ui, k, "If something\u{2019}s wrong", "", |ui| {
        let Some(dir) = crate::log::dir() else {
            panes::fade(ui, k, "Admin has no log folder here.");
            return;
        };
        Row::new("What Admin did").sub("Its own log").sticker(Sticker::Spyglass).show_with(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Quiet, "Open the log").clicked() {
                let _ = std::fs::create_dir_all(&dir);
                open_folder(&dir);
            }
        });
    });
}

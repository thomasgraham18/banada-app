//! Setup: what is set once and then left alone.

use std::path::PathBuf;

use banada_ui::{
    panes::{self, Page, Place, ER, MI},
    sticker::Sticker,
};
use eframe::egui;

use crate::app::{App, Screen};

mod keys;
mod music;
mod sign_in;
mod site;
mod this_app;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SetupTab {
    #[default]
    Site,
    SignIn,
    Keys,
    Music,
    App,
}

impl SetupTab {
    pub const ALL: [SetupTab; 5] = [SetupTab::Site, SetupTab::SignIn, SetupTab::Keys, SetupTab::Music, SetupTab::App];
}

/// The pop-up that is open on a Setup tab.
pub enum Pop {
    /// "Take your site down?"
    StopSite,
    /// The connection to Discord: the secret being typed.
    Discord(String),
    /// Your first name, being typed.
    Name(String),
    /// An OpenAI key being pasted.
    AiKey(String),
    ForgetKey,
}

/// What Setup keeps between frames.
#[derive(Default)]
pub struct SetupUi {
    pub pop: Option<Pop>,
    /// Is an OpenAI key saved, and pictures drawn this month. `None`: read it.
    pub openai: Option<(bool, u32)>,
    pub openai_trouble: Option<String>,
    /// The code's folder, looked for once.
    pub repo: Option<Option<PathBuf>>,
    /// "Look for a newer one" was pressed.
    pub looked: bool,
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let id = ["setup-site", "setup-sign-in", "setup-keys", "setup-music", "setup-app"][app.setup_tab as usize];
    panes::page(ui, id, |ui, p| match app.setup_tab {
        SetupTab::Site => site::draw(app, ui, p),
        SetupTab::SignIn => sign_in::draw(app, ui, p),
        SetupTab::Keys => keys::draw(app, ui, p),
        SetupTab::Music => music::draw(app, ui, p),
        SetupTab::App => this_app::draw(app, ui, p),
    });
    let egui = ui.ctx().clone();
    match app.setup_tab {
        SetupTab::Site => site::pops(app, &egui),
        SetupTab::SignIn => sign_in::pops(app, &egui),
        SetupTab::Keys => keys::pops(app, &egui),
        SetupTab::Music | SetupTab::App => {}
    }
}

/// The tabs, then what is running or was just done. `refresh`: the tab shows
/// facts that are read once, so it offers to read them again.
pub fn bar(app: &mut App, ui: &mut egui::Ui, p: Page, refresh: bool) {
    let places = [
        Place::new("Your site", Sticker::Lighthouse),
        Place::new("Signing in", Sticker::Gate),
        Place::new("Keys", Sticker::Lantern),
        Place::new("Game music", Sticker::PolarPulse),
        Place::new("This app", Sticker::IglooAwake),
    ];
    let k = p.k;
    let chosen = app.setup_tab as usize;
    let mut picked = None;
    let mut again = false;
    panes::bar(
        ui,
        p,
        |ui| picked = panes::places(ui, p, &places, chosen),
        |ui| again = refresh && panes::lk(ui, k, "Refresh").clicked(),
    );
    if again {
        app.health = None;
        app.site = None;
        app.setup_ui.openai = None;
    }
    if let Some(i) = picked {
        app.setup_ui.pop = None;
        app.go_to(Screen::Setup, super::Tab::Setup(SetupTab::ALL[i]));
    }
    let working = app.progress.clone().or_else(|| app.busy.as_ref().map(|b| format!("Working: {b}\u{2026}")));
    if let Some(words) = working {
        panes::loading(ui, k, &words);
        panes::gap(ui, k, 12.0);
    } else if let Some((words, bad)) = &app.status {
        panes::st(ui, k, if *bad { ER } else { MI }, words);
        panes::gap(ui, k, 12.0);
    }
}

/// The frame of a pop-up's foot: "Not now", then what `more` adds. Returns
/// true when it was closed.
fn ask(ctx: &egui::Context, title: &str, color: egui::Color32, body: impl FnOnce(&mut egui::Ui, panes::K), more: impl FnOnce(&mut egui::Ui, panes::K)) -> bool {
    let k = panes::window_scale(ctx);
    let mut no = false;
    let closed = panes::ask(ctx, k, title, color, false, |ui| {
        body(ui, k);
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            no = panes::btn_big(ui, k, panes::Btn::Quiet, "Not now").clicked();
            more(ui, k);
        });
    });
    closed || no
}

/// A pasted secret must not stay in the text field's undo history.
fn forget_typed(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
}

fn open_folder(path: &std::path::Path) {
    let with = if cfg!(windows) { "explorer" } else { "xdg-open" };
    let _ = std::process::Command::new(with).arg(path).spawn();
}

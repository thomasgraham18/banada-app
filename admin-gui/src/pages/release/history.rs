//! Release > Release: what each version brought, from the repository's
//! changelog, and who has it.

use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use banada_admin::{
    changelog::{self, Version},
    health,
};
use banada_ui::panes::{self, Btn, Row, K};
use eframe::egui;

use crate::app::App;

/// How many are listed.
const SHOWN: usize = 8;
/// A release or a pull changes the file: it is read again this often.
const AGAIN: Duration = Duration::from_secs(30);

type Read = Result<Vec<Version>, String>;

#[derive(Default)]
pub struct History {
    /// `None` until the first answer.
    read: Option<Read>,
    asking: Option<mpsc::Receiver<Read>>,
    asked: Option<Instant>,
    /// The version whose text is open.
    open: Option<Version>,
}

/// The checkout Admin releases from, else the one it runs in (a debug build
/// releases only from a scratch clone, but may read its own).
fn repo(app: &App) -> Option<PathBuf> {
    app.release.repo().or_else(|| std::env::current_exe().ok().and_then(|exe| health::repo_for_exe(&exe)))
}

fn follow(app: &mut App, ctx: &egui::Context) {
    let h = &mut app.history;
    if let Some(rx) = &h.asking {
        match rx.try_recv() {
            Ok(read) => (h.read, h.asking) = (Some(read), None),
            Err(mpsc::TryRecvError::Disconnected) => h.asking = None,
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
        }
        return;
    }
    if h.asked.is_some_and(|at| at.elapsed() < AGAIN) {
        return;
    }
    h.asked = Some(Instant::now());
    let Some(repo) = repo(app) else {
        app.history.read = Some(Err("No repository here, so there is no history to show.".to_owned()));
        return;
    };
    let (tx, rx) = mpsc::channel();
    app.history.asking = Some(rx);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(changelog::read(&repo));
        ctx.request_repaint();
    });
}

/// The start of an entry: enough to tell the versions apart.
fn opening(line: &str) -> String {
    const MOST: usize = 90;
    if line.chars().count() <= MOST {
        return line.to_owned();
    }
    let cut: String = line.chars().take(MOST).collect();
    format!("{}\u{2026}", cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0))
}

/// Who has a version, when it can be told: everyone, or the owner's PCs only.
fn who_has(version: &str, public: Option<&str>, private: Option<&str>) -> Option<(&'static str, egui::Color32)> {
    if public == Some(version) {
        return Some(("Friends have this", panes::MI));
    }
    let newer_than_public = public.is_none_or(|p| health::is_behind(p, version));
    let mine = private.is_some_and(|mine| mine == version || health::is_behind(version, mine));
    (newer_than_public && mine).then_some(("Only your PCs", panes::AM))
}

pub(super) fn draw(app: &mut App, ui: &mut egui::Ui, k: K) {
    follow(app, ui.ctx());
    let public = app.today.facts.public.clone();
    let private = app.today.facts.private.clone();
    let mut open = None;
    panes::sec(ui, k, "Release history", "", |ui| match &app.history.read {
        None => panes::loading(ui, k, "Reading the changelog\u{2026}"),
        Some(Err(why)) => panes::fade(ui, k, why),
        Some(Ok(all)) if all.is_empty() => panes::fade(ui, k, "The changelog lists no release yet."),
        Some(Ok(all)) => {
            for v in all.iter().take(SHOWN) {
                let line = opening(&v.first_line());
                let mark = who_has(&v.version, public.as_deref(), private.as_deref());
                let name = format!("{} \u{b7} {}", v.version, v.date);
                let row = Row::new(&name).sub(&line).clickable();
                let response = row.show_with(ui, k, |ui| {
                    if let Some((words, color)) = mark {
                        panes::tag(ui, k, words, color);
                    }
                });
                if response.clicked() {
                    open = Some(v.clone());
                }
            }
        }
    });
    if open.is_some() {
        app.history.open = open;
    }
}

/// The whole text of the version that was pressed.
pub(super) fn pop(app: &mut App, ctx: &egui::Context) {
    let Some(v) = &app.history.open else { return };
    let k = panes::window_scale(ctx);
    let mut close = false;
    let title = format!("Version {}", v.version);
    let outside = panes::ask(ctx, k, &title, panes::CY, true, |ui| {
        panes::fade(ui, k, &v.date);
        for block in changelog::blocks(&v.body) {
            panes::gap(ui, k, 8.0);
            if block.heading {
                panes::lab(ui, k, &block.words);
            } else if block.bullet {
                panes::say(ui, k, 15.0, panes::TX, &format!("\u{2022} {}", block.words));
            } else {
                panes::say(ui, k, 15.0, panes::TX, &block.words);
            }
        }
        panes::gap(ui, k, 14.0);
        panes::acts(ui, k, |ui| close |= panes::btn(ui, k, Btn::Quiet, "Close").clicked());
    });
    if close || outside {
        app.history.open = None;
    }
}

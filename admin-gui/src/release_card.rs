//! What the Release page keeps and does, and the slim strip the other pages
//! show while a release runs. The work is `release_run`'s; the page draws it.

use banada_ui::panes;
use crate::pages::release::ReleaseTab;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use banada_ui as kit;
use eframe::egui;

use crate::{
    app::{App, Screen},
    config,
    release_run::{self as run, Audience, Mode, Plan, State, Status, Target},
};

/// What the Release page asks or shows over itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pop {
    Build,
    Give,
    Log,
}

/// What is shared with the thread that reads the run's files.
#[derive(Default)]
struct Shared {
    status: Mutex<Status>,
    seen: Mutex<Option<String>>,
    again: AtomicBool,
}

#[derive(Default)]
pub struct ReleaseUi {
    shared: Arc<Shared>,
    /// The checkout releases are made from, once looked for.
    repo: Option<Option<PathBuf>>,
    pub version: String,
    pub notes: String,
    /// Who it is for. Each new check starts from "only my PCs".
    pub audience: Audience,
    /// The notes are the owner's own words now: a new check keeps them.
    pub edited: bool,
    /// The plan the version and notes were last set from.
    loaded: Option<PathBuf>,
    /// The pop-up that is open. `true` until Cancel has the focus.
    pub pop: Option<(Pop, bool)>,
    /// "Give it to everyone" was pressed before anything was checked: ask as
    /// soon as the plan is there.
    pub want_give: bool,
    pub error: Option<String>,
    was_releasing: bool,
}

/// Debug builds only try releases out, in a clone named for it.
fn find_repo() -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        std::env::var_os("BANADA_RELEASE_REPO").map(PathBuf::from)
    } else {
        std::env::current_exe().ok().and_then(|exe| banada_admin::health::repo_for_exe(&exe))
    }
}

fn runs_dir() -> Option<PathBuf> {
    // Trial runs never sit among the real ones.
    config::dir().map(|d| d.join(if cfg!(debug_assertions) { "releases-scratch" } else { "releases" }))
}

impl ReleaseUi {
    /// The checkout releases are made from, once it has been looked for.
    pub fn repo(&self) -> Option<PathBuf> {
        self.repo.clone().flatten()
    }

    /// Is there a checkout to release from?
    pub fn has_repo(&self) -> bool {
        self.repo.as_ref().is_some_and(Option::is_some)
    }

    /// Start reading the run's files (once), on a thread of its own.
    pub fn watch(&mut self, seen: Option<&str>, egui: &egui::Context) {
        if self.repo.is_some() {
            return;
        }
        let repo = find_repo();
        self.repo = Some(repo.clone());
        *self.shared.seen.lock().unwrap_or_else(|e| e.into_inner()) = seen.map(str::to_owned);
        let (Some(repo), Some(runs)) = (repo, runs_dir()) else { return };
        let (shared, egui) = (self.shared.clone(), egui.clone());
        std::thread::spawn(move || loop {
            let seen = shared.seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let now = run::status(&runs, &repo, seen.as_deref());
            let busy = now.busy();
            let mut slot = shared.status.lock().unwrap_or_else(|e| e.into_inner());
            if *slot != now {
                *slot = now;
                egui.request_repaint();
            }
            drop(slot);
            // Every second while something runs, else every few; a press reads at once.
            for _ in 0..if busy { 10 } else { 50 } {
                if shared.again.swap(false, Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn releasing(&self) -> bool {
        self.shared.status.lock().unwrap_or_else(|e| e.into_inner()).releasing()
    }

    /// Show `state` at once, without waiting for the files.
    fn set(&self, run: PathBuf, state: State) {
        let mut slot = self.shared.status.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Status { run: Some(run), state, ..Status::default() };
        self.shared.again.store(true, Ordering::Relaxed);
    }
}

pub enum Press {
    Check,
    Confirmed,
    Carry(Mode),
    Dismiss,
}

/// Once a frame, from every page.
pub fn tick(app: &mut App, egui: &egui::Context) {
    app.release.watch(app.config.release_seen.as_deref(), egui);
    let releasing = app.release.releasing();
    if app.release.was_releasing && !releasing {
        // The site may offer a new version now, with an admin build beside it.
        app.health = None;
        app.usage = None;
        app.self_update.look_again();
    }
    app.release.was_releasing = releasing;
}

/// The strip over every other page while a release runs.
pub fn strip(app: &mut App, ui: &mut egui::Ui) {
    // Both of these show the release itself.
    if app.screen == Screen::Today || (app.screen == Screen::Release && app.release_tab == ReleaseTab::Release) {
        return;
    }
    let State::Running { step, version, .. } = app.release.status().state else { return };
    let k = panes::window_scale(ui.ctx());
    let words = format!("Releasing Banada {version}: {}", run::step_words(&step).to_lowercase());
    let show = crate::pages::strip(ui, "admin-release", |ui| {
        panes::warn(ui, k, panes::CY, &words, |ui| {
            kit::progress_bar_live(ui, run::progress(&step), 160.0);
            panes::btn(ui, k, panes::Btn::Line(panes::CY), "Show").clicked()
        })
    });
    if show {
        app.go_to(Screen::Release, crate::pages::Tab::Release(ReleaseTab::Release));
    }
}

/// A plan just read: who it is for, its version and the suggested notes. What
/// the owner wrote himself stays.
pub fn take_plan(release: &mut ReleaseUi, plan: &Plan, from: Option<&Path>) {
    if release.loaded.as_deref() == from {
        return;
    }
    release.loaded = from.map(Path::to_owned);
    release.audience = if plan.can_build() { Audience::Me } else { Audience::Promote };
    release.version = plan.versions[plan.picked.min(plan.versions.len() - 1)].version.clone();
    if !release.edited || plan.resume {
        release.notes = plan.notes.clone();
        release.edited = false;
    }
}

pub fn act(app: &mut App, press: Press, status: &Status) {
    if let Press::Dismiss = press {
        let name = status.run.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned());
        app.config.release_seen = name.clone();
        config::save(&app.config);
        *app.release.shared.seen.lock().unwrap_or_else(|e| e.into_inner()) = name;
        if let Some(dir) = &status.run {
            app.release.set(dir.clone(), State::Idle);
        }
        return;
    }
    let (Some(Some(repo)), Some(ws), Some(runs)) = (app.release.repo.clone(), &app.ws, runs_dir()) else { return };
    let target = Target { repo, site: ws.site(), scratch_live: cfg!(debug_assertions).then(|| app.config.base_url.clone()) };
    let release = &mut app.release;
    release.error = None;
    let started = (|| {
        let io = |e: std::io::Error| format!("Couldn't write the release's files: {e}");
        let (dir, mode) = match (&press, &status.state) {
            (Press::Check, _) => (run::new_run(&runs).map_err(io)?, Mode::Plan),
            (Press::Confirmed, State::Ready(plan)) => {
                let (version, notes) = match release.audience {
                    Audience::Promote => (plan.private_version.clone(), plan.private_notes.trim().to_owned()),
                    _ => (release.version.trim().to_owned(), release.notes.trim().to_owned()),
                };
                release.version = version.clone();
                (run::confirm(&runs, plan, &version, &notes, release.audience).map_err(io)?, Mode::Run)
            }
            (Press::Carry(mode), _) => (status.run.clone().ok_or("There is no release to carry on.")?, *mode),
            _ => return Ok(()),
        };
        run::start(&target, mode, &dir)?;
        if mode == Mode::Run {
            release.edited = false;
        }
        let state = match mode {
            Mode::Plan => State::Checking,
            _ => State::Running { mode, step: String::new(), version: release.version.clone(), started: run::now(), quiet: false },
        };
        release.set(dir, state);
        Ok::<(), String>(())
    })();
    if let Err(why) = started {
        crate::log::error(format!("release: {why}"));
        release.error = Some(why);
    }
}

//! The Health page's "Release Banada" card, and the slim strip the other pages
//! show while a release runs. The work is `release_run`'s: this is what the
//! owner sees and presses.

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use banada_ui as kit;
use eframe::egui::{self, Margin, RichText};

use crate::{
    app::{App, Screen},
    config,
    release_run::{self as run, Audience, Left, Mode, Plan, State, Status, Target},
    theme::*,
};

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
    version: String,
    notes: String,
    /// Who it is for. Each new check starts from "only my PCs".
    audience: Audience,
    /// The notes are the owner's own words now: a new check keeps them.
    edited: bool,
    /// The plan the version and notes were last set from.
    loaded: Option<PathBuf>,
    /// "Release x…" was pressed: asking once more. `true` until Cancel has the focus.
    confirm: Option<bool>,
    details: bool,
    error: Option<String>,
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

    fn status(&self) -> Status {
        self.shared.status.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn releasing(&self) -> bool {
        self.shared.status.lock().unwrap_or_else(|e| e.into_inner()).releasing()
    }

    /// Show `state` at once, without waiting for the files.
    fn set(&self, run: PathBuf, state: State) {
        let mut slot = self.shared.status.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Status { run: Some(run), state, log: String::new() };
        self.shared.again.store(true, Ordering::Relaxed);
    }
}

enum Press {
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
        app.self_update.look_again();
    }
    app.release.was_releasing = releasing;
}

/// The strip under the title bar on every other page while a release runs.
pub fn strip(app: &mut App, ui: &mut egui::Ui) {
    if app.screen == Screen::Health {
        return;
    }
    let State::Running { step, version, .. } = app.release.status().state else { return };
    let mut show = false;
    egui::Panel::top("admin-release")
        .frame(egui::Frame::new().fill(ACCENT.gamma_multiply(0.05)).inner_margin(Margin::symmetric(24, 6)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let words = format!("Releasing Banada {version}: {}", run::step_words(&step).to_lowercase());
                ui.label(RichText::new(words).color(kit::pal::text()));
                ui.add_space(12.0);
                kit::progress_bar_live(ui, run::progress(&step), 160.0);
                ui.add_space(12.0);
                show = kit::small_button(ui, "Show", true);
            });
        });
    if show {
        app.go(Screen::Health);
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let status = app.release.status();
    let has_workspace = app.ws.is_some();
    let mut press = None;
    kit::card(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new("Release Banada").font(bold(16.0)).color(kit::pal::text()));
        if app.release.repo.as_ref().is_none_or(Option::is_none) {
            let why = if cfg!(debug_assertions) {
                "A debug build only tries releases out: set BANADA_RELEASE_REPO to a scratch clone."
            } else {
                "Run this tool from the Banada repository (or install it from a release) to release from here."
            };
            ui.label(RichText::new(why).color(kit::pal::muted()));
            return;
        }
        if let Some(error) = &app.release.error {
            ui.label(RichText::new(error).color(kit::pal::error()));
        }
        let body = |ui: &mut egui::Ui, text: &str| {
            ui.label(RichText::new(text).color(kit::pal::text_body()));
        };
        let check = |ui: &mut egui::Ui, label: &str, press: &mut Option<Press>| {
            if primary_button(ui, label, has_workspace) {
                *press = Some(Press::Check);
            }
            if !has_workspace {
                ui.label(RichText::new("Open a workspace first.").color(kit::pal::muted()));
            }
        };
        match &status.state {
            State::Idle => {
                body(ui, "Look at what is new on main, then release it to your friends. Nothing changes until you confirm.");
                ui.add_space(8.0);
                check(ui, "Check what's new", &mut press);
            }
            State::Checking => {
                body(ui, "Checking what's ready…");
                kit::progress_bar_live(ui, 0.3, ui.available_width());
            }
            State::Nothing(text) => {
                body(ui, text);
                ui.add_space(8.0);
                check(ui, "Check again", &mut press);
            }
            State::Ready(plan) => ready(&mut app.release, ui, plan, status.run.clone(), &mut press),
            State::Running { mode, step, version, started, quiet } => {
                let title = match mode {
                    Mode::Undo => "Putting the files back…".to_owned(),
                    _ => format!("{} {version}: {}", "Releasing Banada", run::step_words(step).to_lowercase()),
                };
                body(ui, &title);
                kit::progress_bar_live(ui, run::progress(step), ui.available_width());
                let gone = run::now().saturating_sub(*started);
                ui.label(RichText::new(format!("{} min {:02} s. You can close Banada Admin: the release carries on.", gone / 60, gone % 60)).color(kit::pal::muted()));
                ui.ctx().request_repaint_after(Duration::from_secs(1));
                if *quiet {
                    ui.label(RichText::new("This is taking longer than usual. Have a look at the details.").color(kit::pal::amber()));
                }
            }
            State::Done(text) => {
                body(ui, text);
                ui.label(RichText::new("A new Banada Admin is offered at the top of the window when it is ready.").color(kit::pal::muted()));
                ui.add_space(8.0);
                if outline_button(ui, "OK", true) {
                    press = Some(Press::Dismiss);
                }
            }
            State::Problems { text, list } => {
                body(ui, text);
                for (_, problem) in list {
                    ui.label(RichText::new(problem).color(kit::pal::amber()));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if let Some(words) = run::retry_words(list) {
                        if primary_button(ui, words, has_workspace) {
                            press = Some(Press::Carry(Mode::Finish));
                        }
                    }
                    if outline_button(ui, "OK", true) {
                        press = Some(Press::Dismiss);
                    }
                });
            }
            State::Stopped { code, text, left } => {
                let text = if code == "changed" { "Something changed since you looked, so nothing was released." } else { text };
                ui.label(RichText::new(text).color(kit::pal::amber()));
                if *left == Left::Pushed {
                    body(ui, "It is on GitHub but friends don't have it yet. Check again to finish it.");
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    // A new check would take this run's place, and its way back with it.
                    let dismiss = match left {
                        Left::Files | Left::Published => {
                            let (words, mode) = if *left == Left::Files {
                                ("Put the files back", Mode::Undo)
                            } else {
                                ("Finish the last steps", Mode::Finish)
                            };
                            if primary_button(ui, words, has_workspace) {
                                press = Some(Press::Carry(mode));
                            }
                            "Leave it"
                        }
                        _ => {
                            check(ui, "Check again", &mut press);
                            "OK"
                        }
                    };
                    if outline_button(ui, dismiss, true) {
                        press = Some(Press::Dismiss);
                    }
                });
            }
            State::Elsewhere => body(ui, "A release is already running from the desktop shortcut."),
        }
        if !status.log.is_empty() {
            ui.add_space(8.0);
            if kit::link(ui, if app.release.details { "Hide details" } else { "Details" }, kit::pal::muted(), true) {
                app.release.details = !app.release.details;
            }
            if app.release.details {
                egui::ScrollArea::vertical().id_salt("release-log").max_height(220.0).stick_to_bottom(true).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(&status.log).font(mono(12.0)).color(kit::pal::muted())).wrap());
                });
                if let Some(dir) = &status.run {
                    ui.label(RichText::new(format!("The whole log: {}", dir.join("output.log").display())).color(kit::pal::muted()));
                }
            }
        }
    });

    if let (State::Ready(plan), Some(fresh)) = (&status.state, app.release.confirm) {
        confirm(&mut app.release, ui.ctx(), plan, fresh, &mut press);
    } else {
        app.release.confirm = None;
    }
    if let Some(press) = press {
        act(app, press, &status);
    }
}

fn ready(release: &mut ReleaseUi, ui: &mut egui::Ui, plan: &Plan, from: Option<PathBuf>, press: &mut Option<Press>) {
    if release.loaded != from {
        release.loaded = from;
        release.audience = if plan.can_build() { Audience::Me } else { Audience::Promote };
        release.version = plan.versions[plan.picked.min(plan.versions.len() - 1)].version.clone();
        if !release.edited || plan.resume {
            release.notes = plan.notes.clone();
            release.edited = false;
        }
    }
    if plan.resume {
        ui.label(RichText::new(format!("{} is on GitHub but friends don't have it yet.", release.version)).color(kit::pal::amber()));
    } else {
        let friends = if plan.private_version.is_empty() { &plan.live_version } else { &plan.public_version };
        ui.label(RichText::new(format!("Friends have {friends} now.")).color(kit::pal::text_body()));
        if !plan.private_version.is_empty() {
            ui.label(RichText::new(format!("{} is on your PCs only.", plan.private_version)).color(kit::pal::amber()));
        }
        ui.add_space(6.0);
    }
    field_label(ui, "Who gets it");
    if plan.can_build() {
        ui.radio_value(&mut release.audience, Audience::Me, "Only my PCs (friends see nothing)");
        ui.radio_value(&mut release.audience, Audience::Everyone, "Everyone");
    }
    if !plan.private_version.is_empty() {
        ui.radio_value(&mut release.audience, Audience::Promote, format!("Give {}, the build on my PCs, to everyone", plan.private_version));
    }
    ui.add_space(6.0);
    if release.audience == Audience::Promote {
        field_label(ui, "What friends will read");
        ui.label(RichText::new(&plan.private_notes).color(kit::pal::text_body()));
        ui.label(RichText::new("Nothing is built again: these are the files you have been using, with their notes.").color(kit::pal::muted()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if primary_button(ui, &format!("Give {} to everyone…", plan.private_version), true) {
                release.confirm = Some(true);
                release.error = None;
            }
            if outline_button(ui, "Check again", true) {
                *press = Some(Press::Check);
            }
        });
        return;
    }
    if !plan.resume {
        for choice in &plan.versions {
            if ui.radio(release.version == choice.version, &choice.label).clicked() {
                release.version = choice.version.clone();
            }
        }
        ui.horizontal(|ui| {
            let label = field_label(ui, "Version");
            ui.add(egui::TextEdit::singleline(&mut release.version).desired_width(90.0)).labelled_by(label.id);
        });
    }
    ui.add_space(8.0);
    let label = field_label(ui, "What friends will read");
    // The notes of a half-done release are already committed.
    let notes = egui::TextEdit::multiline(&mut release.notes).desired_rows(5).desired_width(f32::INFINITY).margin(Margin::symmetric(14, 11));
    if ui.add(notes).labelled_by(label.id).changed() {
        release.edited = true;
    }
    if release.edited && release.notes != plan.notes && kit::link(ui, "Use the suggested notes", kit::pal::muted(), true) {
        release.notes = plan.notes.clone();
        release.edited = false;
    }
    ui.add_space(8.0);
    field_label(ui, &format!("What will ship ({})", plural(plan.commits.len(), "change")));
    egui::ScrollArea::vertical().id_salt("release-commits").max_height(140.0).show(ui, |ui| {
        for commit in &plan.commits {
            ui.label(RichText::new(format!("• {commit}")).color(kit::pal::text_body()));
        }
    });
    ui.label(RichText::new("Also updated: the site server and Banada Admin.").color(kit::pal::muted()));
    if release.audience == Audience::Everyone {
        ui.label(RichText::new(&plan.bot_plan).color(kit::pal::muted()));
    }
    for warning in &plan.warnings {
        ui.label(RichText::new(warning).color(kit::pal::amber()));
    }
    ui.add_space(8.0);
    let ready = !release.version.trim().is_empty() && !release.notes.trim().is_empty();
    ui.horizontal(|ui| {
        let verb = if plan.resume { "Finish" } else { "Release" };
        if primary_button(ui, &format!("{verb} {}…", release.version.trim()), ready) {
            release.confirm = Some(true);
            release.error = None;
        }
        if outline_button(ui, "Check again", true) {
            *press = Some(Press::Check);
        }
    });
}

/// The one question. Cancel has the focus, so Enter alone never releases.
fn confirm(release: &mut ReleaseUi, egui: &egui::Context, plan: &Plan, fresh: bool, press: &mut Option<Press>) {
    let audience = release.audience;
    let version = match audience {
        Audience::Promote => plan.private_version.clone(),
        _ => release.version.trim().to_owned(),
    };
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("confirm-release")).frame(kit::card_frame().fill(BG).inner_margin(20)).show(egui, |ui| {
        ui.set_max_width(420.0);
        let (question, after) = match audience {
            Audience::Me => (
                format!("Release Banada {version} to your PCs only?"),
                "Friends keep what they have, and nothing is posted. The code goes to GitHub, which is public.",
            ),
            _ => (
                format!("Release Banada {version} to your friends?"),
                "This publishes it on GitHub and your site. It can't be taken back.",
            ),
        };
        ui.label(RichText::new(question).font(bold(16.0)).color(kit::pal::text()));
        ui.label(RichText::new(after).color(kit::pal::text_body()));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let cancel = ui.button("Cancel");
            if fresh {
                cancel.request_focus();
            }
            close |= cancel.clicked();
            let verb = match (plan.resume, audience) {
                (_, Audience::Promote) => "Give out",
                (true, _) => "Finish",
                _ => "Release",
            };
            if primary_button(ui, &format!("{verb} {version}"), true) {
                *press = Some(Press::Confirmed);
                close = true;
            }
        });
    });
    release.confirm = (!close && !modal.should_close()).then_some(false);
}

fn act(app: &mut App, press: Press, status: &Status) {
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

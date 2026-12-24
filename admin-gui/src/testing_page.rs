//! The Testing page: the owner runs the checks on this PC's copy of the code
//! without anybody's help. What runs them is `testing_run`.

use std::path::{Path, PathBuf};

use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};

use crate::{
    app::{chrome, App, Screen},
    config, layout,
    mods_page::message_line,
    testing_run::{time_words, Check, Done, Outcome, Runner, ALL},
    theme::*,
};

#[derive(Default)]
pub struct TestingUi {
    runner: Runner,
    /// The checkout being tested, once looked for.
    repo: Option<Option<PathBuf>>,
    all_sizes: bool,
}

/// The repository this tool is in; a debug build may name another.
fn find_repo() -> Option<PathBuf> {
    let named = std::env::var_os("BANADA_TEST_REPO").filter(|_| cfg!(debug_assertions)).map(PathBuf::from);
    named.or_else(|| std::env::current_exe().ok().and_then(|exe| banada_admin::health::repo_for_exe(&exe)))
}

fn logs_folder() -> Option<PathBuf> {
    config::dir().map(|d| d.join("testing"))
}

/// Open a file with whatever Windows opens it with.
fn open(path: &Path) {
    let with = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    let _ = std::process::Command::new(with).arg(path).spawn();
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Testing);
    if app.testing.repo.is_none() {
        let repo = find_repo();
        if let Some(repo) = &repo {
            app.testing.runner.look(repo, ui.ctx());
        }
        app.testing.repo = Some(repo);
    }
    let repo = app.testing.repo.clone().flatten().zip(logs_folder());
    let (copy, busy) = {
        let state = app.testing.runner.state();
        (state.copy.clone(), state.running.is_some() || !state.queue.is_empty())
    };
    let mut run: Vec<Check> = Vec::new();
    let mut stop = false;
    let mut pretend = false;
    layout::page(ui, "testing", |ui| {
        let ready = repo.is_some();
        let (all, stop_pressed) = layout::header(ui, "Testing", "Checks you can run yourself, on this PC's copy of the code.", |ui| {
            let all = !busy && primary_button(ui, "Run all", ready);
            (all, busy && outline_button(ui, "Stop", true))
        });
        if all {
            run.extend(ALL);
        }
        stop = stop_pressed;
        message_line(ui, app);
        let Some((repo, logs)) = &repo else {
            ui.label(
                RichText::new("The checks need the code. Run Banada Admin from the Banada repository (or install it from a release) to test from here.")
                    .color(kit::pal::muted()),
            );
            return;
        };
        ui.horizontal_wrapped(|ui| {
            let copy = copy.as_deref().unwrap_or("looking…");
            ui.label(RichText::new(format!("Testing {copy}")).font(mono(12.0)).color(kit::pal::text_body()));
            if kit::link(ui, "Get the newest code", ACCENT, !busy) {
                run.push(Check::Update);
            }
        });
        status(ui, app, Check::Update, logs);
        ui.add_space(neon::section_gap());
        neon::columns(ui, &[neon::column(1.0, 0), neon::column(1.0, 1)], |ui, column| {
            // Down the first column, then the second.
            let cards: &[Check] = if column == 0 { &ALL[..3] } else { &ALL[3..] };
            for &check in cards {
                layout::stacked(ui, |ui| {
                    layout::card(ui, check.title(), |_| (), |ui| {
                        ui.label(RichText::new(check.line()).color(kit::pal::text_body()));
                        if check == Check::Pictures {
                            ui.checkbox(&mut app.testing.all_sizes, "Every size, not only the five that matter most (much longer)");
                        }
                        ui.add_space(6.0);
                        let waiting = {
                            let state = app.testing.runner.state();
                            state.running.is_some_and(|(c, _)| c == check) || state.queue.contains(&check)
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.push_id(check.title(), |ui| {
                                if outline_button(ui, "Run", !waiting) {
                                    run.push(check);
                                }
                            });
                            if let Some(report) = check.report(repo).filter(|r| !waiting && r.is_file()) {
                                let words = if check == Check::Pictures { "Open the pictures" } else { "Open the report" };
                                if kit::link(ui, words, ACCENT, true) {
                                    open(&report);
                                }
                            }
                        });
                        status(ui, app, check, logs);
                    });
                });
            }
            if column == 1 {
                layout::stacked(ui, |ui| {
                    layout::card(ui, "What would a new friend see?", |_| (), |ui| {
                        ui.label(
                            RichText::new(
                                "The installed Banada, opened as somebody's very first start on a pretend site on this PC. \
                                 Your real lists, Discord and friends hear nothing of it.",
                            )
                            .color(kit::pal::text_body()),
                        );
                        ui.add_space(6.0);
                        pretend = outline_button(ui, "Open a pretend friend…", app.ws.is_some());
                        if app.ws.is_none() {
                            ui.label(RichText::new("Open a workspace first.").color(kit::pal::muted()));
                        }
                    });
                });
            }
        });
    });
    if pretend {
        app.go(crate::app::Screen::Buddies);
        app.buddies_ui.pick_pretend();
    }
    if stop {
        app.testing.runner.stop();
    }
    if let Some((repo, logs)) = &repo {
        if !run.is_empty() {
            app.testing.runner.run(&run, repo, logs, app.testing.all_sizes, ui.ctx());
        }
    }
    if busy {
        // The time beside the running check goes on.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    }
}

/// How `check` stands: nothing before it was ever asked for.
fn status(ui: &mut egui::Ui, app: &App, check: Check, logs: &Path) {
    let (running, waiting, done) = {
        let state = app.testing.runner.state();
        let running = state.running.filter(|(c, _)| *c == check).map(|(_, since)| since.elapsed());
        (running, state.queue.contains(&check), state.done(check).cloned())
    };
    if let Some(since) = running {
        ui.label(RichText::new(format!("Running, {}", time_words(since))).color(kit::pal::amber()));
        return;
    }
    if waiting {
        ui.label(RichText::new("Waiting its turn").color(kit::pal::muted()));
        return;
    }
    let Some(Done { outcome, took }) = done else { return };
    let log = Runner::log(logs, check);
    let (words, color) = match &outcome {
        Outcome::Passed if check == Check::Update => ("You have the newest code".to_owned(), kit::pal::mint()),
        Outcome::Passed => (format!("Passed in {}", time_words(took)), kit::pal::mint()),
        Outcome::Failed(_) => (format!("Failed after {}", time_words(took)), kit::pal::error()),
        Outcome::Stopped => ("Stopped".to_owned(), kit::pal::muted()),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(words).color(color));
        ui.push_id(("log", check.title()), |ui| {
            if log.is_file() && kit::link(ui, "Open the full log", ACCENT, true) {
                open(&log);
            }
        });
    });
    if let Outcome::Failed(lines) = &outcome {
        for line in lines {
            ui.add(egui::Label::new(RichText::new(line).font(mono(11.5)).color(kit::pal::text_body())).wrap());
        }
    }
}

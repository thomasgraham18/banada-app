//! Release > Testing: play a friend, the checks, what went wrong, and which
//! code is being tested.

use std::{path::Path, time::Duration};

use banada_ui::{
    panes::{self, Btn, Cell, Size, Track::Fix, Track::Fr, Tracks, K},
    sticker::Sticker,
};
use eframe::egui::{self, Color32};

use crate::{
    app::App,
    testing_page::{folders, open},
    testing_run::{time_words, Check, Outcome, Runner, ALL},
};

/// How one check stands.
struct Standing {
    words: String,
    color: Color32,
    /// Running or waiting: it can't be asked for again.
    waiting: bool,
    ran: bool,
}

fn standing(app: &App, check: Check) -> Standing {
    let state = app.testing.runner.state();
    let make = |words: String, color, waiting, ran| Standing { words, color, waiting, ran };
    if let Some((_, since)) = state.running.filter(|(c, _)| *c == check) {
        return make(format!("Running, {}", time_words(since.elapsed())), panes::AM, true, false);
    }
    if state.queue.contains(&check) {
        return make("Waiting its turn".to_owned(), panes::MUT, true, false);
    }
    let Some(done) = state.done(check) else { return make("Not run yet".to_owned(), panes::EDGE, false, false) };
    let (words, color) = match &done.outcome {
        Outcome::Passed if check == Check::Update => ("You have the newest code".to_owned(), panes::MI),
        Outcome::Passed => (format!("Passed in {}", time_words(done.took)), panes::MI),
        Outcome::Failed(_) => (format!("Failed after {}", time_words(done.took)), panes::ER),
        Outcome::Stopped => ("Stopped".to_owned(), panes::MUT),
    };
    make(words, color, false, true)
}

/// The first check that failed, with the lines that say why.
fn broken(app: &App) -> Option<(Check, Vec<String>)> {
    let state = app.testing.runner.state();
    [Check::Update].into_iter().chain(ALL).find_map(|c| match &state.done(c)?.outcome {
        Outcome::Failed(lines) => Some((c, lines.clone())),
        _ => None,
    })
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let found = folders(app, ui.ctx());
    let busy = {
        let state = app.testing.runner.state();
        state.running.is_some() || !state.queue.is_empty()
    };
    let mut run: Vec<Check> = Vec::new();
    let mut stop = false;
    panes::page(ui, "testing", |ui, p| {
        let k = p.k;
        super::bar(app, ui, p, |ui, _| {
            if busy {
                stop = panes::btn_big(ui, k, Btn::Line(panes::AM), "Stop").clicked();
            } else if found.is_some() && panes::btn_big(ui, k, Btn::Quiet, "Run all five").clicked() {
                run.extend(ALL);
            }
        });
        let tracks = Tracks::new(&[Fix(470.0), Fr(1.3), Fr(0.9)])
            .wide(&[Fix(580.0), Fr(1.4), Fr(1.0)])
            .small(&[Fr(1.0), Fr(1.3)])
            .tight(&[Fr(1.0)]);
        panes::grid(ui, p, "testing", &tracks, &[Cell::full(), Cell::scroll(), Cell::span()], |ui, column| match column {
            0 => crate::buddies::play_card(app, ui, p),
            _ if found.is_none() => {
                if column == 1 {
                    panes::empty(
                        ui,
                        k,
                        Sticker::Spyglass,
                        "The checks need the code.",
                        "Run Banada Admin from the Banada repository (or install it from a release) to test from here.",
                    );
                }
            }
            1 => {
                if let Some((repo, logs)) = &found {
                    checks(app, ui, k, repo, logs, &mut run);
                }
            }
            _ => {
                if let Some((_, logs)) = &found {
                    wrong(app, ui, k, logs);
                    tested(app, ui, k, logs, busy, &mut run);
                }
            }
        });
    });
    crate::buddies::play_over(app, ui.ctx());
    if stop {
        app.testing.runner.stop();
    }
    if let Some((repo, logs)) = &found {
        if !run.is_empty() {
            app.testing.runner.run(&run, repo, logs, app.testing.all_sizes, ui.ctx());
        }
    }
    if busy {
        // The time beside the running check goes on.
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }
}

fn checks(app: &mut App, ui: &mut egui::Ui, k: K, repo: &Path, logs: &Path, run: &mut Vec<Check>) {
    panes::sec(ui, k, "Checks", "Run them any time", |ui| {
        for check in ALL {
            let how = standing(app, check);
            let title = check.title();
            let log = Runner::log(logs, check);
            let report = check.report(repo).filter(|r| !how.waiting && r.is_file());
            panes::Row::new(title).sub(check.line()).tail(&how.words, how.color).dot(how.color).show_with(ui, k, |ui| {
                if let Some(report) = report {
                    let words = if check == Check::Pictures { "Open the pictures" } else { "Open the report" };
                    if panes::lk(ui, k, words).clicked() {
                        open(&report);
                    }
                }
                if how.ran && log.is_file() && panes::lk_in(ui, k, panes::MUT, "Log").clicked() {
                    open(&log);
                }
                let look = if how.waiting { Btn::Off } else { Btn::Quiet };
                if panes::button(ui, k, look, Size::Big, "Run", &format!("Run: {title}")).clicked() && !how.waiting {
                    run.push(check);
                }
            });
        }
        panes::sw(ui, k, &mut app.testing.all_sizes, "Photograph every size", "Not only the five that matter most. Takes much longer");
    });
}

fn wrong(app: &App, ui: &mut egui::Ui, k: K, logs: &Path) {
    let Some((check, lines)) = broken(app) else { return };
    let log = Runner::log(logs, check);
    panes::sec(ui, k, "What went wrong", "", |ui| {
        panes::say(ui, k, 16.0, panes::TX, check.title());
        panes::gap(ui, k, 8.0);
        for line in &lines {
            panes::log_line(ui, k, "", line, panes::LOG_TEXT);
        }
        if lines.is_empty() {
            panes::fade(ui, k, "The log doesn\u{2019}t name what broke.");
        }
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Quiet, "Copy it for Claude").clicked() {
                let text = format!("The Banada check \u{201c}{}\u{201d} failed:\n\n{}\n\nThe whole log: {}", check.title(), lines.join("\n"), log.display());
                ui.ctx().copy_text(text);
            }
            if log.is_file() && panes::btn(ui, k, Btn::Quiet, "Open the full log").clicked() {
                open(&log);
            }
        });
    });
}

fn tested(app: &App, ui: &mut egui::Ui, k: K, logs: &Path, busy: bool, run: &mut Vec<Check>) {
    let copy = app.testing.runner.state().copy.clone().unwrap_or_else(|| "Looking\u{2026}".to_owned());
    let how = standing(app, Check::Update);
    let log = Runner::log(logs, Check::Update);
    panes::sec(ui, k, "What is being tested", "", |ui| {
        panes::Row::new(&copy).plain().sticker(Sticker::BrickStack).show(ui, k);
        if how.waiting || how.ran {
            panes::gap(ui, k, 8.0);
            panes::st(ui, k, how.color, &how.words);
        }
        panes::bt(ui, k, |ui| {
            let look = if busy { Btn::Off } else { Btn::Quiet };
            if panes::btn(ui, k, look, "Get the newest code").clicked() && !busy {
                run.push(Check::Update);
            }
            if how.ran && log.is_file() && panes::btn(ui, k, Btn::Quiet, "Open its log").clicked() {
                open(&log);
            }
        });
    });
}

//! The Release page's pop-ups: build it, give it out, and the log. The one
//! question before anything is published; Cancel has the focus, so Enter alone
//! never releases.

use banada_ui::{
    panes::{self, Btn, Cta, K},
    plural,
};
use eframe::egui;

use super::give::{ready_to_give, Act};
use crate::{
    app::App,
    release_card::{Pop, Press},
    release_run::{Audience, Plan, State, Status},
};

/// Open what was waited for, and close what no longer fits the state.
pub(super) fn follow(app: &mut App, status: &Status) {
    let release = &mut app.release;
    if release.want_give && !matches!(status.state, State::Checking) {
        match &status.state {
            State::Ready(plan) if !plan.private_version.is_empty() => release.pop = Some((Pop::Give, true)),
            State::Ready(_) | State::Nothing(_) | State::Idle => {}
            _ => release.want_give = false,
        }
        if matches!(status.state, State::Ready(_)) {
            release.want_give = false;
        }
    }
    let fits = match release.pop {
        Some((Pop::Build, _)) => matches!(&status.state, State::Ready(plan) if plan.can_build()),
        Some((Pop::Give, _)) => ready_to_give(status).is_some(),
        Some((Pop::Log, _)) => !status.log.is_empty(),
        None => true,
    };
    if !fits {
        release.pop = None;
    }
}

/// Cancel, focused the first frame.
fn cancel(ui: &mut egui::Ui, k: K, fresh: bool) -> bool {
    let response = panes::btn_big(ui, k, Btn::Quiet, "Cancel");
    if fresh {
        response.request_focus();
    }
    response.clicked()
}

pub(super) fn draw(app: &mut App, ctx: &egui::Context, status: &Status, acts: &mut Vec<Act>) {
    let Some((pop, fresh)) = app.release.pop else { return };
    let k = panes::window_scale(ctx);
    let mut open = true;
    let closed = match (pop, &status.state) {
        (Pop::Build, State::Ready(plan)) => build(app, ctx, k, plan, fresh, &mut open, acts),
        (Pop::Give, State::Ready(plan)) => give(app, ctx, k, plan, fresh, &mut open, acts),
        (Pop::Log, _) => log(ctx, k, status, &mut open),
        _ => true,
    };
    app.release.pop = (open && !closed).then_some((pop, false));
}

fn warnings(ui: &mut egui::Ui, k: K, plan: &Plan) {
    for warning in &plan.warnings {
        panes::gap(ui, k, 8.0);
        panes::say(ui, k, 14.0, panes::AM, warning);
    }
}

fn build(app: &mut App, ctx: &egui::Context, k: K, plan: &Plan, fresh: bool, open: &mut bool, acts: &mut Vec<Act>) -> bool {
    let title = if plan.resume { "Finish the release?" } else { "Build it for your PCs?" };
    let release = &mut app.release;
    panes::ask(ctx, k, title, panes::CY, false, |ui| {
        if release.audience == Audience::Promote {
            release.audience = Audience::Me;
        }
        let version = release.version.trim().to_owned();
        if plan.resume {
            panes::say(ui, k, 16.0, panes::TX, &format!("{version} is on GitHub but friends don\u{2019}t have it yet."));
        } else {
            let labels: Vec<&str> = plan.versions.iter().map(|c| c.label.as_str()).collect();
            let chosen = plan.versions.iter().position(|c| c.version == release.version).unwrap_or(usize::MAX);
            if let Some(i) = panes::pick(ui, k, "What to call it", &labels, chosen) {
                release.version = plan.versions[i].version.clone();
            }
            panes::field(ui, k, "Version", &mut release.version, "");
        }
        // Shorter in a short window, so what "Straight to everyone" warns of
        // stands in view with the button.
        let rows = if ui.ctx().content_rect().height() < k.l(800.0) { 3 } else { 6 };
        if panes::area(ui, k, "What friends will read", &mut release.notes, "", rows).changed() {
            release.edited = true;
        }
        if release.edited && release.notes != plan.notes {
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Quiet, "Use the suggested words").clicked() {
                    release.notes = plan.notes.clone();
                    release.edited = false;
                }
            });
        }
        let mut straight = release.audience == Audience::Everyone;
        if panes::sw(ui, k, &mut straight, "Straight to everyone", "Skips your own PCs. Not the usual way").changed() {
            release.audience = if straight { Audience::Everyone } else { Audience::Me };
        }
        panes::gap(ui, k, 12.0);
        if straight {
            panes::say(ui, k, 15.0, panes::AM, "This publishes it on GitHub and your site. It can\u{2019}t be taken back.");
            if !plan.bot_plan.is_empty() {
                panes::note(ui, k, &plan.bot_plan);
            }
        } else {
            panes::note(ui, k, "Only your PCs get it, and nothing is posted. The code goes to GitHub, which is public.");
        }
        warnings(ui, k, plan);
        panes::gap(ui, k, 18.0);
        let version = release.version.trim().to_owned();
        let ready = !version.is_empty() && !release.notes.trim().is_empty();
        let words = match () {
            _ if plan.resume => format!("Finish {version}"),
            _ if straight => format!("Release {version}"),
            _ => format!("Build {version}"),
        };
        panes::acts(ui, k, |ui| {
            if cancel(ui, k, fresh) {
                *open = false;
            }
            if panes::cta(ui, k, Cta::Small, &words, ready).clicked() {
                acts.push(Act::Old(Press::Confirmed));
                *open = false;
            }
        });
    })
}

fn give(app: &mut App, ctx: &egui::Context, k: K, plan: &Plan, fresh: bool, open: &mut bool, acts: &mut Vec<Act>) -> bool {
    let version = &plan.private_version;
    let friends = app.today.people.iter().filter(|p| !p.own && p.version.is_some()).count();
    let who = match friends {
        0 => "Your friends get it".to_owned(),
        1 => "1 friend gets it".to_owned(),
        n => format!("{} get it", plural(n, "friend")),
    };
    let mut go = false;
    let closed = panes::ask(ctx, k, &format!("Give {version} to everyone?"), panes::CO, false, |ui| {
        let line = format!("{who} the next time they open Banada. It\u{2019}s the same build you\u{2019}ve been playing.");
        panes::say(ui, k, 16.0, panes::TX, &line);
        panes::gap(ui, k, 8.0);
        panes::say(ui, k, 15.0, panes::AM, "It goes on GitHub too, and can\u{2019}t be taken back.");
        panes::lab(ui, k, "They will read");
        panes::say(ui, k, 15.0, panes::TX, &plan.private_notes);
        if !plan.bot_plan.is_empty() {
            panes::gap(ui, k, 10.0);
            panes::note(ui, k, &plan.bot_plan);
        }
        warnings(ui, k, plan);
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            if cancel(ui, k, fresh) {
                *open = false;
            }
            go = panes::cta(ui, k, Cta::Small, "Give it to everyone", true).clicked();
        });
    });
    if go {
        app.release.audience = Audience::Promote;
        acts.push(Act::Old(Press::Confirmed));
        *open = false;
    }
    closed
}

fn log(ctx: &egui::Context, k: K, status: &Status, open: &mut bool) -> bool {
    panes::ask(ctx, k, "The log", panes::CY, true, |ui| {
        // Never so high that the pop-up scrolls too and hides where the log is.
        let high = (ui.ctx().content_rect().height() - k.l(320.0)).clamp(k.l(120.0), k.l(420.0));
        panes::log(ui, k, "release-log", high, true, |ui| {
            for line in status.log.lines() {
                panes::log_line(ui, k, "", line, panes::LOG_TEXT);
            }
        });
        if let Some(dir) = &status.run {
            panes::fade(ui, k, &format!("The whole log: {}", dir.join("output.log").display()));
        }
        panes::gap(ui, k, 14.0);
        panes::acts(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Copy it for Claude").clicked() {
                ui.ctx().copy_text(format!("A Banada release from Banada Admin. The end of its log:\n\n{}", status.log));
            }
            if panes::btn_big(ui, k, Btn::Quiet, "Close").clicked() {
                *open = false;
            }
        });
    })
}

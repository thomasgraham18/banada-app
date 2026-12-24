//! Today's pop-ups: helping a friend, restarting Minecraft, and sending what is
//! still only on this PC.

use std::time::Duration;

use banada_admin::PackState;
use banada_ui::{
    human_size,
    panes::{self, Btn, Cta, K},
    plural,
};
use eframe::egui;

use super::Press;
use crate::{
    app::App,
    server_page::{self, Change},
    worker::Tunnel,
};

pub enum Pop {
    /// Connect to the friend on this PC.
    Help(String),
    /// `delay`: now, 1 minute or 5.
    Restart { delay: usize, backup: bool },
    Send,
}

const DELAYS: [u64; 3] = [0, 60, 300];

pub(super) fn draw(app: &mut App, ctx: &egui::Context, changes: &[Change], presses: &mut Vec<Press>) {
    // Once everything is out, the next publish starts with an empty note.
    if changes.is_empty() && app.busy.is_none() {
        app.publish_notes.clear();
    }
    let Some(mut pop) = app.today.pop.take() else { return };
    let k = panes::window_scale(ctx);
    let open = match &mut pop {
        Pop::Help(pc) => help(app, ctx, k, pc, presses),
        Pop::Restart { delay, backup } => restart(app, ctx, k, delay, backup),
        Pop::Send => send(app, ctx, k, changes),
    };
    if open {
        app.today.pop = Some(pop);
    }
}

fn help(app: &App, ctx: &egui::Context, k: K, pc: &str, presses: &mut Vec<Press>) -> bool {
    // Gone: they gave up, or it was dealt with elsewhere.
    let Some(asking) = app.help.asking().into_iter().find(|a| a.pc == pc) else { return false };
    let mut open = true;
    let title = format!("Help {}", asking.name.split(" (").next().unwrap_or(&asking.name));
    let dismissed = panes::ask(ctx, k, &title, panes::CO, false, |ui| {
        panes::say(ui, k, 16.0, panes::TX, &asking.words);
        panes::gap(ui, k, 8.0);
        panes::note(
            ui,
            k,
            "Their screen opens in RustDesk. They can press Stop at any moment, and closing the window ends it.",
        );
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            let (words, todo, on) = asking.remove;
            if panes::btn_big(ui, k, if on { Btn::Quiet } else { Btn::Off }, words).clicked() && on {
                presses.push(Press::Help(Box::new(todo)));
                open = false;
            }
            if panes::btn_big(ui, k, Btn::Quiet, "Not now").clicked() {
                open = false;
            }
            if let Some((words, todo, on)) = asking.connect {
                if panes::cta(ui, k, Cta::Small, words, on).clicked() {
                    presses.push(Press::Help(Box::new(todo)));
                    open = false;
                }
            }
        });
    });
    open && !dismissed
}

fn who(names: &[String]) -> String {
    match names {
        [] => "Nobody is on.".to_owned(),
        [one] => format!("{one} is on. They get a warning in the game first."),
        [all @ .., last] => format!("{} and {last} are on. They get a warning in the game first.", all.join(", ")),
    }
}

fn restart(app: &mut App, ctx: &egui::Context, k: K, delay: &mut usize, backup: &mut bool) -> bool {
    let names = app.mcserver.panel.online();
    let coming = app.mcserver.panel.restart_due();
    let mut open = true;
    let (mut go, mut off) = (false, false);
    let dismissed = panes::ask(ctx, k, "Restart Minecraft?", panes::AM, false, |ui| {
        panes::say(ui, k, 16.0, panes::TX, &who(&names));
        if let Some(left) = coming {
            panes::gap(ui, k, 8.0);
            panes::note(ui, k, &format!("A restart is coming in {} s.", left.as_secs()));
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        } else {
            panes::lab(ui, k, "How long do they get");
            if let Some(i) = panes::seg(ui, k, &["Now", "1 minute", "5 minutes"], *delay) {
                *delay = i;
            }
            panes::gap(ui, k, 8.0);
            panes::sw(ui, k, backup, "Back up the world first", "");
        }
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Cancel").clicked() {
                open = false;
            }
            if coming.is_some() {
                off = panes::btn_big(ui, k, Btn::Line(panes::AM), "Call it off").clicked();
            } else {
                go = panes::cta(ui, k, Cta::Small, "Restart", true).clicked();
            }
        });
    });
    if off {
        app.mcserver.panel.call_off_restart();
        app.toast.say("The restart is called off.", false);
        return false;
    }
    if go {
        let wait = Duration::from_secs(DELAYS[*delay]);
        match app.mcserver.panel.restart_in(wait, *backup) {
            Ok(()) if wait.is_zero() => app.toast.say("Restarting.", false),
            Ok(()) => app.toast.say("Players have been warned. It restarts after that.", false),
            Err(why) => app.toast.say(why, true),
        }
        return false;
    }
    open && !dismissed
}

/// Everything "Publish all changes" would send, and the button for it.
fn send(app: &mut App, ctx: &egui::Context, k: K, changes: &[Change]) -> bool {
    let busy = app.busy.is_some();
    let blocked = changes.iter().any(|c| c.problem.is_some());
    let drafts = app.plans.iter().filter(|p| p.state == PackState::Draft).count();
    let empty = server_page::empty_of(&app.plans);
    let unsent = app.site.as_ref().is_some_and(|s| s.unpublished());
    // Also offered with no changes: it writes a missing pack list.
    let label = match (changes.is_empty(), unsent) {
        (false, _) => "Publish all changes",
        (true, true) => "Publish message",
        (true, false) => "Publish again",
    };
    if changes.is_empty() && !unsent && app.tunnel != Some(Tunnel::NotPublished) {
        return false;
    }
    let mut open = true;
    let mut publish = false;
    let dismissed = panes::ask(ctx, k, "Send it to friends?", panes::CY, false, |ui| {
        if changes.is_empty() {
            let words = match () {
                _ if unsent => "No pack has changed. Only your message is waiting.",
                _ if app.tunnel == Some(Tunnel::NotPublished) => "No pack has changed. This puts your pack list on your site.",
                _ => "Nothing new: everything is published.",
            };
            panes::note(ui, k, words);
        } else {
            let total: u64 = changes.iter().map(|c| c.bytes).sum();
            panes::note(ui, k, &format!("{}, {} in total", plural(changes.len(), "pack"), human_size(total)));
        }
        for c in changes {
            let size = human_size(c.bytes);
            panes::Row::new(&c.name).sub(&c.what).value(&size, panes::MUT).show(ui, k);
            if let Some(problem) = &c.problem {
                panes::say(ui, k, 14.0, panes::ER, &format!("Can\u{2019}t publish yet: {problem}"));
            }
        }
        if !changes.is_empty() {
            panes::area(ui, k, "What\u{2019}s new (optional): friends see this with the update", &mut app.publish_notes, "e.g. Added Create, fixed the crash at spawn", 2);
        }
        if !empty.is_empty() {
            panes::gap(ui, k, 10.0);
            panes::say(ui, k, 14.0, panes::AM, &format!("Left out because they have no files yet: {}.", empty.join(", ")));
        }
        if drafts > 0 {
            panes::fade(ui, k, &format!("{} not included: open one and press Publish when it\u{2019}s ready.", plural(drafts, "draft")));
        }
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Cancel").clicked() {
                open = false;
            }
            publish = panes::cta(ui, k, Cta::Small, label, !busy && !blocked).clicked();
        });
    });
    if publish {
        let notes = Some(app.publish_notes.clone()).filter(|n| !n.trim().is_empty());
        server_page::publish_all(app, notes);
        return false;
    }
    open && !dismissed
}

//! The Inbox's "Logs": what friends' apps send by themselves about what was
//! slow or broke. A log is read from disk only when its PC has sent more.

use banada_admin::{diag, usage};
use banada_ui::{
    panes::{self, Btn, Row, K},
    sticker::Sticker,
};
use eframe::egui;

use crate::{app::App, logs_card::SHOWN};

use super::{Act, Data, FriendsUi, Person};

#[derive(Default)]
pub struct State {
    /// Whose log: an install id, and whether it is one not let in.
    picked: Option<(String, bool)>,
    trouble_only: bool,
    /// The log read, for whom and as of when it was last added to.
    read: Option<(String, bool, u64, String)>,
}

impl State {
    pub fn pick(&mut self, id: &str) {
        self.picked = Some((id.to_owned(), false));
    }
}

/// Lines worth a look.
pub fn is_trouble(line: &str) -> bool {
    let line = line.to_lowercase();
    ["error", "warn", "fail", "panic", "crash", "slow", "couldn't", "could not"].iter().any(|w| line.contains(w))
}

pub fn list(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, people: &[Person], acts: &mut Vec<Act>) {
    let pcs = &app.inbox.logs.pcs;
    let chosen = &mut state.log.picked;
    if !pcs.iter().any(|(pc, _)| chosen.as_ref().is_some_and(|c| c.0 == pc.id && c.1 == pc.unknown)) {
        // Asked for one PC: keep its id even if only an unknown log has it.
        let same = chosen.as_ref().and_then(|c| pcs.iter().find(|p| p.0.id == c.0));
        *chosen = same.or(pcs.first()).map(|(pc, _)| (pc.id.clone(), pc.unknown));
    }
    panes::sec(ui, k, "Whose", "", |ui| {
        if pcs.is_empty() {
            panes::note(ui, k, "No logs yet.");
        }
        for (pc, who) in pcs {
            let ago = usage::format_ago(pc.last, data.now);
            let on = chosen.as_ref().is_some_and(|c| c.0 == pc.id && c.1 == pc.unknown);
            let row = Row::new(who).sub(&ago).on(on).clickable();
            let buddy = people.iter().find(|p| p.pcs.contains(&pc.id)).and_then(|p| p.buddy);
            let row = match buddy {
                Some(d) => row.buddy(d),
                None => row.sticker(Sticker::IglooAsleep),
            };
            if row.show(ui, k).clicked() {
                *chosen = Some((pc.id.clone(), pc.unknown));
            }
        }
    });
    let mut collect = app.inbox.logs.collecting;
    let words = "What their app did and what broke. Never file names, messages or passwords";
    if app.inbox.looked && panes::sw(ui, k, &mut collect, "Collect everyone\u{2019}s logs", words).clicked() {
        acts.push(Act::Collect(collect));
    }
}

pub fn read(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, acts: &mut Vec<Act>) {
    let log = &mut state.log;
    let found = log.picked.as_ref().and_then(|c| app.inbox.logs.pcs.iter().find(|p| p.0.id == c.0 && p.0.unknown == c.1));
    let (Some((pc, who)), Some(ws)) = (found, &app.ws) else {
        panes::empty(ui, k, Sticker::Mailbox, "No log to show", "Friends\u{2019} apps send them while collecting is on.");
        return;
    };
    if !log.read.as_ref().is_some_and(|r| r.0 == pc.id && r.1 == pc.unknown && r.2 == pc.last) {
        let text = diag::tail(&usage::dir_for_site(&ws.site()), pc, SHOWN);
        log.read = Some((pc.id.clone(), pc.unknown, pc.last, text));
    }
    let text = log.read.as_ref().map_or("", |r| r.3.as_str());
    let shown: Vec<&str> = text.lines().filter(|l| !log.trouble_only || is_trouble(l)).collect();
    panes::sec(ui, k, &format!("What {who}\u{2019}s Banada did"), "", |ui| {
        panes::bt(ui, k, |ui| {
            if let Some(i) = panes::seg(ui, k, &["Everything", "Only trouble"], usize::from(log.trouble_only)) {
                log.trouble_only = i == 1;
            }
            // All of it, not only the end that is shown.
            if panes::btn(ui, k, Btn::Quiet, "Copy the whole log").clicked() {
                acts.push(Act::Copy(diag::tail(&usage::dir_for_site(&ws.site()), pc, u64::MAX), "Copied the whole log."));
            }
        });
        panes::gap(ui, k, 8.0);
        let height = (ui.ctx().content_rect().bottom() - ui.cursor().top() - k.l(40.0)).max(k.l(240.0));
        let id = format!("log:{}:{}", pc.id, pc.unknown);
        panes::log(ui, k, &id, height, true, |ui| {
            if shown.is_empty() {
                panes::note(ui, k, "No trouble in this part of the log.");
            }
            for line in &shown {
                let color = if is_trouble(line) { panes::AM } else { panes::TX };
                panes::log_line(ui, k, "", line, color);
            }
        });
    });
}

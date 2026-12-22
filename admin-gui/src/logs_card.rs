//! The Inbox's "Activity logs": what friends' apps send by themselves about
//! what was slow or broke (`banada_admin::diag`), and the switch to stop
//! collecting it for everyone.

use std::{collections::BTreeMap, path::Path};

use banada_admin::{
    accounts::Accounts,
    diag::{self, Sent},
    usage,
};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::theme::*;

/// How much of a log is shown (and copied).
const SHOWN: u64 = 48 * 1024;

#[derive(Default)]
pub struct LogsUi {
    collecting: bool,
    pcs: Vec<(Sent, String)>,
    /// Text read for an open log: by PC, with when it was last added to.
    open: BTreeMap<(String, bool), (u64, String)>,
}

/// What a look at the folder found.
pub struct Found {
    collecting: bool,
    pcs: Vec<(Sent, String)>,
}

pub fn look(dir: &Path) -> Found {
    let labels = usage::load_labels(dir);
    let accounts = Accounts::read(dir).unwrap_or_default();
    let alike = banada_admin::accounts::same_names(dir, &accounts, &labels);
    let pcs = diag::list(dir)
        .into_iter()
        .map(|pc| {
            let signed = crate::help::signed_in_as(&accounts, &alike, &pc.id);
            let mut who = format!("{}{}", labels.get(&pc.id).cloned().unwrap_or_else(|| usage::unnamed(&pc.id)), signed.discord);
            if pc.unknown {
                who.push_str(" (not let in)");
            }
            (pc, who)
        })
        .collect();
    Found { collecting: diag::collecting(dir), pcs }
}

impl LogsUi {
    pub fn take(&mut self, found: Found) {
        self.collecting = found.collecting;
        self.pcs = found.pcs;
    }
}

/// A new setting of the switch, if it was pressed.
pub fn draw(logs: &mut LogsUi, ui: &mut egui::Ui, dir: &Path, now: u64) -> Option<bool> {
    let mut switch = None;
    ui.add_space(8.0);
    egui::CollapsingHeader::new(RichText::new(format!("Activity logs ({})", logs.pcs.len())).color(kit::pal::text_body()))
        .id_salt("inbox-logs")
        .show(ui, |ui| {
            ui.label(
                RichText::new(
                    "Each friend's app sends what it did, what was slow and what broke, every couple of minutes. \
                     Paths, file names they send, messages and passwords are left out.",
                )
                .color(kit::pal::text_body()),
            );
            let mut collect = logs.collecting;
            if ui.checkbox(&mut collect, "Collect logs from everyone").changed() {
                switch = Some(collect);
            }
            ui.add_space(8.0);
            for (pc, who) in &logs.pcs {
                let header = format!("{who} · {}", usage::format_ago(pc.last, now));
                let shown = egui::CollapsingHeader::new(RichText::new(header).color(kit::pal::text()))
                    .id_salt(("log", &pc.id, pc.unknown))
                    .show(ui, |ui| {
                        let entry = logs.open.entry((pc.id.clone(), pc.unknown)).or_default();
                        if entry.0 != pc.last || entry.1.is_empty() {
                            *entry = (pc.last, diag::tail(dir, pc, SHOWN));
                        }
                        if kit::small_button(ui, "Copy", true) {
                            ui.ctx().copy_text(entry.1.clone());
                        }
                        egui::ScrollArea::vertical().id_salt(("log-text", &pc.id, pc.unknown)).max_height(320.0).stick_to_bottom(true).show(ui, |ui| {
                            ui.label(RichText::new(&entry.1).font(mono(12.0)).color(kit::pal::text_body()));
                        });
                    });
                if shown.fully_closed() {
                    logs.open.remove(&(pc.id.clone(), pc.unknown));
                }
            }
        });
    switch
}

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

use crate::{layout, theme::*};

/// How much of a log is shown (and copied).
const SHOWN: u64 = 48 * 1024;

#[derive(Default)]
pub struct LogsUi {
    /// Whose log is shown.
    selected: Option<(String, bool)>,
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
    ui.horizontal_wrapped(|ui| {
        let mut collect = logs.collecting;
        if ui.checkbox(&mut collect, "Collect logs from everyone").changed() {
            switch = Some(collect);
        }
        ui.label(RichText::new("What their app did, what was slow and what broke.").color(kit::pal::muted())).on_hover_text(
            "Each friend's app sends it every couple of minutes. Paths, file names they send, messages and passwords \
             are left out.",
        );
    });
    ui.add_space(kit::BOARD_GAP);
    if logs.pcs.is_empty() {
        ui.label(RichText::new("No logs yet.").color(kit::pal::muted()));
        return switch;
    }
    if !logs.pcs.iter().any(|(pc, _)| Some((pc.id.clone(), pc.unknown)) == logs.selected) {
        logs.selected = logs.pcs.first().map(|(pc, _)| (pc.id.clone(), pc.unknown));
    }
    let wide = ui.available_width() >= kit::BOARD_TWO;
    let mut pick = None;
    let row = |ui: &mut egui::Ui, pc: &diag::Sent, who: &str, chosen: bool, pick: &mut Option<(String, bool)>| {
        let color = if pc.unknown { kit::pal::amber() } else { kit::pal::mint() };
        if layout::rail_row(ui, color, who, &usage::format_ago(pc.last, now), None, chosen).clicked() {
            *pick = Some((pc.id.clone(), pc.unknown));
        }
    };
    let selected = logs.selected.clone();
    let open = &mut logs.open;
    let mut text = |ui: &mut egui::Ui, pc: &diag::Sent, height: f32| {
        let entry = open.entry((pc.id.clone(), pc.unknown)).or_default();
        if entry.0 != pc.last || entry.1.is_empty() {
            *entry = (pc.last, diag::tail(dir, pc, SHOWN));
        }
        if kit::small_button(ui, "Copy", true) {
            ui.ctx().copy_text(entry.1.clone());
        }
        egui::ScrollArea::vertical().id_salt(("log-text", &pc.id, pc.unknown)).max_height(height).stick_to_bottom(true).show(ui, |ui| {
            ui.label(RichText::new(&entry.1).font(mono(12.0)).color(kit::pal::text_body()));
        });
    };
    let is_chosen = |pc: &diag::Sent| selected.as_ref().is_some_and(|(id, unknown)| *id == pc.id && *unknown == pc.unknown);
    if wide {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(280.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(280.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (pc, who) in &logs.pcs {
                    row(ui, pc, who, is_chosen(pc), &mut pick);
                }
            });
            ui.add_space(4.0);
            ui.vertical(|ui| {
                if let Some((pc, _)) = logs.pcs.iter().find(|(pc, _)| is_chosen(pc)) {
                    let height = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 100.0).max(240.0);
                    text(ui, pc, height);
                }
            });
        });
    } else {
        for (pc, who) in &logs.pcs {
            row(ui, pc, who, is_chosen(pc), &mut pick);
            if is_chosen(pc) {
                text(ui, pc, 320.0);
            }
        }
    }
    if pick.is_some() {
        logs.selected = pick;
    }
    switch
}

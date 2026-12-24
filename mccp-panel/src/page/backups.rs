//! Backups: every backup by size along a line, the latest ones as rows, and
//! on the card how safe the world is and when it is saved by itself.

use std::{collections::BTreeMap, path::Path};

use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Size, Tick, Track::Fr, Tracks, K},
    sticker::Sticker,
};
use eframe::egui;
use mccp_core::{
    mcbackup::{self, Backup, KEEP_DAYS},
    mcnotes::{self, Note, Why},
};

use super::{button, pops::Pop, words, Cx};
use crate::{
    backups::{BackupDo, Stage},
    Do,
};

#[derive(Default)]
pub(super) struct Look {
    /// The backup picked on the line, by file.
    picked: Option<String>,
    older: bool,
    /// What was noted beside each backup, for the list it was read for.
    notes: (Vec<String>, BTreeMap<String, Note>),
}

/// Bars on the line and rows under "Lately".
const BARS: usize = 24;
const LATELY: usize = 4;

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx, folder: &Path) {
    let level = crate::backups::level_name(cx.page);
    let list = cx.page.backups.list.get_or_insert_with(|| mcbackup::list_backups(folder)).clone();
    let files: Vec<String> = list.iter().map(|b| b.file.clone()).collect();
    let notes = &mut cx.page.page.backups.notes;
    if notes.0 != files {
        notes.1 = files.iter().filter_map(|f| Some((f.clone(), mcnotes::read(folder, f)?))).collect();
        notes.0 = files;
    }
    let tracks = Tracks::new(&[Fr(1.5), Fr(1.0)]).wide(&[Fr(2.0), Fr(1.0)]).small(&[Fr(1.2), Fr(1.0)]).tight(&[Fr(1.0)]);
    let cells = [Cell::scroll(), Cell::scroll().glow()];
    panes::grid(ui, p, "backups", &tracks, &cells, |ui, i| match i {
        0 => kept(ui, p.k, cx, &list, &level),
        _ => safety(ui, p, cx, &list),
    });
}

/// When it was made, in words.
fn when(b: &Backup) -> String {
    b.modified.map_or_else(|| b.file.clone(), words::when)
}

/// Who or what made it, and what had changed around it.
fn story(cx: &Cx, list: &[Backup], at: usize, level: &str) -> String {
    let notes = &cx.page.page.backups.notes.1;
    let Some(b) = list.get(at) else { return String::new() };
    let Some(note) = notes.get(&b.file) else {
        // Made before backups were noted: only the name says anything.
        return if mcbackup::is_auto(&b.file, level) { "By itself".to_owned() } else { String::new() };
    };
    let mut story = match &note.why {
        Why::ByHand => "By you".to_owned(),
        Why::Schedule => "By itself".to_owned(),
        Why::BeforeRestart => "Before a restart".to_owned(),
        Why::BeforeUpdate(v) => format!("Before moving to Minecraft {v}"),
    };
    if let Some(older) = list.get(at + 1).and_then(|o| notes.get(&o.file)) {
        let changed = mcnotes::mods_changed(&older.mods, &note.mods);
        if changed > 0 {
            story.push_str(&format!(", {} changed since the one before", banada_ui::plural(changed, "mod")));
        }
    }
    story
}

fn line(cx: &Cx, list: &[Backup], at: usize, level: &str) -> String {
    let story = story(cx, list, at, level);
    let size = list.get(at).map_or_else(String::new, |b| banada_ui::human_size(b.size));
    if story.is_empty() {
        size
    } else {
        format!("{story} \u{b7} {size}")
    }
}

/// A way back to this backup: only while the server is stopped.
fn back(ui: &mut egui::Ui, k: K, cx: &mut Cx, b: &Backup, words: &str, size: Size) {
    let can = !cx.page.alive() && !cx.page.backups.busy() && cx.page.hold.is_none();
    let look = if can { Btn::Line(panes::AM) } else { Btn::Off };
    let name = format!("{words}: {}", when(b));
    if panes::button(ui, k, look, size, words, &name).clicked() {
        cx.page.page.pop = Some(Pop::Restore(b.file.clone()));
    }
}

fn kept(ui: &mut egui::Ui, k: K, cx: &mut Cx, list: &[Backup], level: &str) {
    if list.is_empty() {
        panes::empty(ui, k, Sticker::SnowGlobe, "No backups yet", "Back up now, or let it happen by itself.");
        return;
    }
    // One bar has nothing to be compared with, and looks like an empty box.
    let chart = list.len() > 1;
    panes::sec(ui, k, "Go back to", if chart { "Click one. Taller is bigger" } else { "" }, |ui| {
        let shown = &list[..list.len().min(BARS)];
        let most = shown.iter().map(|b| b.size).max().unwrap_or(1).max(1);
        let picked = cx.page.page.backups.picked.as_ref();
        let at = picked.and_then(|f| shown.iter().position(|b| &b.file == f)).unwrap_or(0);
        let names: Vec<String> = shown.iter().map(|b| format!("Backup of {}, {}", when(b), banada_ui::human_size(b.size))).collect();
        // Oldest on the left.
        let ticks: Vec<Tick> = shown
            .iter()
            .zip(&names)
            .rev()
            .map(|(b, name)| Tick { part: b.size as f32 / most as f32, mine: !mcbackup::is_auto(&b.file, level), name })
            .collect();
        let day = |b: Option<&Backup>| b.and_then(|b| b.modified).map_or_else(String::new, words::day);
        let ends = (day(shown.last()), day(shown.first()));
        if chart {
            if let Some(i) = panes::tl(ui, k, &ticks, shown.len() - 1 - at, (&ends.0, &ends.1)) {
                cx.page.page.backups.picked = shown.get(shown.len() - 1 - i).map(|b| b.file.clone());
            }
        }
        if let Some(b) = shown.get(at) {
            Row::new(&when(b)).sub(&line(cx, list, at, level)).show_with(ui, k, |ui| back(ui, k, cx, b, "Go back to this one", Size::Big));
        }
        if cx.page.alive() {
            panes::note(ui, k, "Stop the server first to go back to one.");
        }
    });
    panes::sec(ui, k, "Lately", "", |ui| {
        let all = cx.page.page.backups.older;
        let shown = if all { list.len() } else { list.len().min(LATELY) };
        for (at, b) in list.iter().enumerate().take(shown) {
            ui.push_id(&b.file, |ui| {
                Row::new(&when(b))
                    .sub(&line(cx, list, at, level))
                    .sticker(Sticker::SnowGlobe)
                    .show_with(ui, k, |ui| back(ui, k, cx, b, "Go back", Size::Usual));
            });
        }
        if list.len() > shown {
            let label = format!("{} older", list.len() - shown);
            if panes::lk_in(ui, k, panes::MUT, &label).clicked() {
                cx.page.page.backups.older = true;
            }
        }
    });
}

fn safety(ui: &mut egui::Ui, p: Page, cx: &mut Cx, list: &[Backup]) {
    let k = p.k;
    let age = list.first().and_then(|b| b.modified).and_then(|m| m.elapsed().ok());
    let busy = cx.page.backups.busy();
    let (title, color, says) = match age {
        _ if busy => ("Backing up", panes::CY, String::new()),
        None if list.is_empty() => ("Nothing saved yet", panes::AM, "The world has never been backed up here.".to_owned()),
        None => ("Saved", panes::CY, "There are backups of this world.".to_owned()),
        Some(age) if age.as_secs() < 2 * 86_400 => ("Safe and sound", panes::MI, format!("The world was last backed up {}.", words::ago(age))),
        Some(age) => ("Not lately", panes::AM, format!("The world was last backed up {}.", words::ago(age))),
    };
    Card::new(title, color).title_size(48.0).art(Art::Sticker(Sticker::SnowGlobe)).art_high(170.0).show(ui, p, |ui| {
        match cx.page.backups.stage {
            Stage::Saving { .. } => panes::loading(ui, k, "Waiting for the server to save the world\u{2026}"),
            Stage::Working => panes::loading(ui, k, "Working on the backup\u{2026}"),
            Stage::Idle => panes::says(ui, k, &says, ""),
        }
        panes::gap(ui, k, 12.0);
        if panes::cta(ui, k, Cta::Full, "Back up now", !busy && cx.page.hold.is_none()).clicked() {
            cx.todo = Some(Do::Backup(BackupDo::Now));
        }
    });
    panes::gap(ui, k, 24.0);
    by_itself(ui, k, cx);
}

/// A drop-down of numbers that keeps a value it doesn't list.
fn choose(ui: &mut egui::Ui, k: K, label: &str, choices: &[u32], now: u32, words: impl Fn(u32) -> String) -> Option<u32> {
    let mut all = choices.to_vec();
    if !all.contains(&now) {
        all.push(now);
        all.sort_unstable();
    }
    let names: Vec<String> = all.iter().map(|n| words(*n)).collect();
    let at = all.iter().position(|n| *n == now).unwrap_or(0);
    panes::pick(ui, k, label, &names, at).and_then(|i| all.get(i).copied())
}

fn by_itself(ui: &mut egui::Ui, k: K, cx: &mut Cx) {
    panes::sec(ui, k, "By itself", "", |ui| {
        if let Some(hours) = choose(ui, k, "How often", &crate::backups::HOURS, cx.s.backup_hours, crate::backups::hours_label) {
            cx.s.backup_hours = hours;
            cx.page.settings_changed = true;
            cx.page.backups.next_auto = None;
        }
        if cx.s.backup_hours > 0 {
            if let Some(keep) = choose(ui, k, "Keep the last", &[5, 8, 10, 20, 50], cx.s.backup_keep, |n| n.to_string()) {
                cx.s.backup_keep = keep;
                cx.page.settings_changed = true;
            }
            let days = [KEEP_DAYS as u32, 14, 30];
            if let Some(days) = choose(ui, k, "And one a day for", &days, cx.s.backup_days, |n| format!("{n} days")) {
                cx.s.backup_days = days;
                cx.page.settings_changed = true;
            }
            if panes::sw(ui, k, &mut cx.s.backup_skip_idle, "Skip it when nobody has played", "").changed() {
                cx.page.settings_changed = true;
            }
            panes::fade(ui, k, "Runs while the server does. Only backups made by themselves are ever tidied away, never yours.");
        }
        panes::note(ui, k, "A backup pauses the server\u{2019}s saving for the moment it takes.");
        panes::bt(ui, k, |ui| {
            if button(ui, k, true, Btn::Quiet, "Open the folder") {
                cx.todo = Some(Do::Backup(BackupDo::OpenFolder));
            }
        });
    });
}

//! The Backups tab: zip the world now, list the backups, put one back.
//!
//! While the server runs, a backup first tells it to stop saving and to
//! write everything out (`save-off`, `save-all flush`), waits for "Saved the
//! game", zips, then turns saving back on (`save-on`), so the zip never
//! catches a half-written region file.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, UNIX_EPOCH},
};

use mccp_core::{
    mcbackup::{self, Backup, BACKUPS_FOLDER},
    time::{file_stamp_now, format_utc},
};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use super::{Do, McServerUi};
use crate::{theme::*, Settings};

/// Longest wait for the server to say it saved.
const SAVE_WAIT: Duration = Duration::from_secs(90);

#[derive(Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    /// Asked the server to save; waiting for "Saved the game" after console line `since`.
    Saving { since: u64, started: Instant },
    /// Zipping (or restoring) on a thread.
    Working,
}

#[derive(Default)]
pub(super) struct BackupsUi {
    list: Option<Vec<Backup>>,
    stage: Stage,
    rx: Option<Receiver<Result<String, String>>>,
    /// The backup waiting for "Yes, restore".
    confirm_restore: Option<String>,
    /// `save-on` must be sent when the zip is done.
    resume_saving: bool,
}

impl BackupsUi {
    pub(super) fn busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    pub(super) fn reload_list(&mut self) {
        self.list = None;
    }
}

pub(super) enum BackupDo {
    Now,
    Restore(String),
    ConfirmRestore(String),
    CancelRestore,
    OpenFolder,
}

fn level_name(page: &McServerUi) -> String {
    page.info()
        .and_then(|i| i.properties.as_ref())
        .and_then(|p| p.get("level-name"))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or("world")
        .to_owned()
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, folder: &std::path::Path) -> Option<Do> {
    let mut todo = None;
    let alive = page.alive();
    let level = level_name(page);
    if page.backups.list.is_none() {
        page.backups.list = Some(mcbackup::list_backups(folder));
    }
    let b = &page.backups;
    let busy = b.busy();

    let ((), pressed) = kit::split_row(
        ui,
        |ui| {
            kit::section_label(ui, "World backups");
            ui.label(
                RichText::new(format!(
                    "Zips of the world \"{level}\" in {BACKUPS_FOLDER}. Safe while the server runs: it pauses saving for the moment it takes."
                ))
                .color(kit::pal::muted()),
            );
        },
        |ui| {
            let mut d = None;
            if outline_button(ui, "Open folder", true) {
                d = Some(BackupDo::OpenFolder);
            }
            if outline_button(ui, "Back up now", !busy) {
                d = Some(BackupDo::Now);
            }
            d
        },
    );
    if let Some(d) = pressed {
        todo = Some(Do::Backup(d));
    }
    match &b.stage {
        Stage::Saving { .. } => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Waiting for the server to save the world…").color(kit::pal::text_body()));
            });
        }
        Stage::Working => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Working on the backup…").color(kit::pal::text_body()));
            });
        }
        Stage::Idle => {}
    }
    ui.add_space(12.0);

    if let Some(name) = &b.confirm_restore {
        kit::card(ui, |ui| {
            ui.label(RichText::new(format!("Put {name} back?")).font(bold(16.0)).color(kit::pal::text()));
            ui.label(
                RichText::new(format!(
                    "The world as it is now moves to {BACKUPS_FOLDER}\\replaced-<time> (nothing is deleted), \
                     and the backup takes its place."
                ))
                .color(kit::pal::text_body()),
            );
            ui.horizontal(|ui| {
                if outline_button(ui, "Yes, restore", !alive && !busy) {
                    todo = Some(Do::Backup(BackupDo::Restore(name.clone())));
                }
                if outline_button(ui, "Cancel", true) {
                    todo = Some(Do::Backup(BackupDo::CancelRestore));
                }
            });
            if alive {
                ui.label(RichText::new("Stop the server first.").color(kit::pal::amber()));
            }
        });
        ui.add_space(12.0);
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let list = b.list.as_deref().unwrap_or(&[]);
        if list.is_empty() {
            ui.label(RichText::new("No backups yet.").color(kit::pal::muted()));
        }
        for backup in list {
            kit::divider(ui);
            ui.add_space(6.0);
            let when = backup
                .modified
                .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                .map(|d| format_utc(d.as_secs()))
                .unwrap_or_default();
            let ((), restore) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(&backup.file).font(kit::text_medium(14.0)).color(kit::pal::text()));
                    ui.label(RichText::new(format!("{when} · {}", human_size(backup.size))).font(mono(11.0)).color(kit::pal::muted()));
                },
                |ui| kit::small_button(ui, "Restore", !alive && !busy),
            );
            if restore {
                todo = Some(Do::Backup(BackupDo::ConfirmRestore(backup.file.clone())));
            }
            ui.add_space(6.0);
        }
        if !list.is_empty() {
            kit::divider(ui);
        }
    });
    todo
}

pub(super) fn perform(page: &mut McServerUi, s: &Settings, what: BackupDo) {
    let Some(folder) = s.server.clone() else { return };
    let egui = page.egui.clone();
    match what {
        BackupDo::OpenFolder => {
            let dir = folder.join(BACKUPS_FOLDER);
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
        }
        BackupDo::CancelRestore => page.backups.confirm_restore = None,
        BackupDo::ConfirmRestore(name) => page.backups.confirm_restore = Some(name),
        BackupDo::Now => {
            if page.backups.busy() {
                return;
            }
            match &page.process {
                Some(p) if p.state().is_alive() => {
                    let since = p.with_console(|c| c.last_seq());
                    let sent = p.send("save-off").and_then(|_| p.send("save-all flush"));
                    if let Err(e) = sent {
                        page.message = Some((e.to_string(), true));
                        return;
                    }
                    page.backups.resume_saving = true;
                    page.backups.stage = Stage::Saving { since, started: Instant::now() };
                }
                _ => start_zip(page, &folder, &egui),
            }
        }
        BackupDo::Restore(name) => {
            if page.alive() || page.backups.busy() {
                return;
            }
            page.backups.confirm_restore = None;
            let level = level_name(page);
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let stamp = file_stamp_now();
                let result = mcbackup::restore(&folder, &name, &level, &stamp)
                    .map(|()| {
                        crate::log::info(format!("restored world backup {name}"));
                        format!("Restored {name}. The world it replaced is in {BACKUPS_FOLDER}\\replaced-{stamp}.")
                    })
                    .map_err(|e| format!("Couldn't restore {name}: {e}"));
                let _ = tx.send(result);
                egui.request_repaint();
            });
            page.backups.rx = Some(rx);
            page.backups.stage = Stage::Working;
        }
    }
}

fn start_zip(page: &mut McServerUi, folder: &std::path::Path, egui: &egui::Context) {
    let level = level_name(page);
    let folder = folder.to_path_buf();
    let (tx, rx) = mpsc::channel();
    let egui = egui.clone();
    std::thread::spawn(move || {
        let result = mcbackup::backup(&folder, &level, &file_stamp_now(), &mut |_| {})
            .map(|path| {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                crate::log::info(format!("backed up the world to {name}"));
                format!("Backed up the world to {name}.")
            })
            .map_err(|e| format!("Couldn't back up the world: {e}"));
        let _ = tx.send(result);
        egui.request_repaint();
    });
    page.backups.rx = Some(rx);
    page.backups.stage = Stage::Working;
}

/// Each frame: move a running backup along.
pub(super) fn tick(page: &mut McServerUi, s: &mut Settings) {
    let Some(folder) = s.server.clone() else { return };
    let egui = page.egui.clone();
    match page.backups.stage {
        Stage::Idle => {}
        Stage::Saving { since, started } => {
            let saved = page.process.as_ref().is_some_and(|p| {
                p.with_console(|c| c.since(since).iter().any(|l| l.text.contains("Saved the game")))
            });
            let gone = !page.alive();
            if saved || gone || started.elapsed() > SAVE_WAIT {
                start_zip(page, &folder, &egui);
            } else {
                egui.request_repaint_after(Duration::from_millis(250));
            }
        }
        Stage::Working => {
            let Some(rx) = &page.backups.rx else {
                page.backups.stage = Stage::Idle;
                return;
            };
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err("The backup stopped unexpectedly.".to_owned()),
            };
            page.backups.rx = None;
            page.backups.stage = Stage::Idle;
            page.backups.list = None;
            if std::mem::take(&mut page.backups.resume_saving) {
                if let Some(p) = &page.process {
                    let _ = p.send("save-on");
                }
            }
            page.message = Some(match result {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            });
            page.rescan(folder, &egui);
            // The daily restart was waiting for this backup.
            if std::mem::take(&mut page.live.restart_after_backup) {
                super::perform(page, s, Do::Restart);
            }
        }
    }
}

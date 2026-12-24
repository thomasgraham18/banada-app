//! The Backups tab: zip the world now, list the backups, put one back.
//!
//! While the server runs, a backup first tells it to stop saving and to
//! write everything out (`save-off`, `save-all flush`), waits for "Saved the
//! game", zips, then turns saving back on (`save-on`), so the zip never
//! catches a half-written region file.
//!
//! The schedule does the same while the server runs. Its backups are marked
//! automatic, and only those are cleared away when there are too many.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, UNIX_EPOCH},
};

use mccp_core::{
    mcbackup::{self, Backup, BACKUPS_FOLDER},
    mcnotes,
    mcprocess::State,
    time::{file_stamp_now, format_utc},
};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};

use super::{Do, McServerUi};
use crate::{theme::*, Settings};

/// The choices for "how often", in hours (0: never).
pub(super) const HOURS: [u32; 6] = [0, 1, 3, 6, 12, 24];
/// The soonest a scheduled backup follows the server's start.
const SETTLE: Duration = Duration::from_secs(5 * 60);

/// Longest wait for the server to say it saved.
const SAVE_WAIT: Duration = Duration::from_secs(90);

#[derive(Default, PartialEq)]
pub(super) enum Stage {
    #[default]
    Idle,
    /// Asked the server to save; waiting for "Saved the game" after console line `since`.
    Saving { since: u64, started: Instant },
    /// Zipping (or restoring) on a thread.
    Working,
}

#[derive(Default)]
pub(super) struct BackupsUi {
    pub(super) list: Option<Vec<Backup>>,
    pub(super) stage: Stage,
    rx: Option<Receiver<Result<String, String>>>,
    /// The backup waiting for "Yes, restore".
    confirm_restore: Option<String>,
    /// `save-on` must be sent when the zip is done.
    resume_saving: bool,
    /// The backup being made is the schedule's.
    auto: bool,
    /// The backup being made was asked for by a restart.
    for_restart: bool,
    /// The running server never said it had saved.
    unconfirmed: bool,
    /// When the schedule's next backup is due (`None`: not worked out yet).
    pub(super) next_auto: Option<Instant>,
    /// The setting "keep the last", for the backup being made.
    keep: u32,
    /// The setting "one a day for", likewise.
    keep_days: u32,
    /// Somebody has been on since the last backup (or since the start).
    played: bool,
}

impl BackupsUi {
    pub(super) fn busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    pub(super) fn reload_list(&mut self) {
        self.list = None;
    }

    /// A new server process: work the schedule out again. The first one is
    /// taken whether or not anyone joins, to cover the session before.
    pub(super) fn server_started(&mut self) {
        self.next_auto = None;
        self.played = true;
    }
}

pub(super) enum BackupDo {
    Now,
    Restore(String),
    ConfirmRestore(String),
    CancelRestore,
    OpenFolder,
}

pub(super) fn level_name(page: &McServerUi) -> String {
    page.info()
        .and_then(|i| i.properties.as_ref())
        .and_then(|p| p.get("level-name"))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or("world")
        .to_owned()
}

/// How long until the first scheduled backup, `age` after the newest one.
fn first_wait(every: Duration, age: Option<Duration>) -> Duration {
    age.map_or(Duration::ZERO, |age| every.saturating_sub(age)).max(SETTLE.min(every))
}

pub(super) fn hours_label(hours: u32) -> String {
    match hours {
        0 => "Never".to_owned(),
        1 => "Every hour".to_owned(),
        24 => "Every day".to_owned(),
        n => format!("Every {n} hours"),
    }
}

/// The "Back up by itself" card.
fn schedule_card(ui: &mut egui::Ui, page: &mut McServerUi, s: &mut Settings) {
    ui.scope(|ui| {
        neon::heading(ui, "Back up by itself", |_| ());
        ui.horizontal(|ui| {
            kit::mono_label(ui, "How often", 11.0, kit::pal::muted(), 0.12);
            ui.add_space(12.0);
            let choices: Vec<(String, String)> = HOURS.iter().map(|h| (h.to_string(), hours_label(*h))).collect();
            let mut current = s.backup_hours.to_string();
            if dropdown(ui, "mc-backup-hours", &hours_label(s.backup_hours), &choices, &mut current) {
                s.backup_hours = current.parse().unwrap_or(0);
                page.settings_changed = true;
                page.backups.next_auto = None;
            }
        });
        if s.backup_hours == 0 {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            kit::mono_label(ui, "Keep the last", 11.0, kit::pal::muted(), 0.12);
            ui.add_space(12.0);
            if ui.add(egui::DragValue::new(&mut s.backup_keep).range(1..=200).speed(0.1)).changed() {
                page.settings_changed = true;
            }
            ui.label(RichText::new(format!("and one a day for {} days", mcbackup::KEEP_DAYS)).color(kit::pal::text_body()));
        });
        ui.horizontal(|ui| {
            kit::mono_label(ui, "Skip when nobody has played", 11.0, kit::pal::muted(), 0.12);
            ui.add_space(12.0);
            let on = s.backup_skip_idle;
            if let Some(side) = kit::segmented(ui, ["On", "Off"], if on { 0 } else { 1 }, [kit::pal::mint(), kit::pal::muted()], true) {
                s.backup_skip_idle = side == 0;
                page.settings_changed = true;
            }
        });
        ui.label(
            RichText::new("Runs while the server does. Only automatic backups are ever deleted, never ones you made.")
                .color(kit::pal::muted()),
        );
    });
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, s: &mut Settings, folder: &std::path::Path) -> Option<Do> {
    let mut todo = None;
    let alive = page.alive();
    let level = level_name(page);
    if page.backups.list.is_none() {
        page.backups.list = Some(mcbackup::list_backups(folder));
    }
    let busy = page.backups.busy();

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let parts = [neon::column(1.0, 0), neon::column(1.2, 1), neon::column(1.2, 1)];
        neon::columns(ui, &parts, |ui, part| {
            if part == 0 {
                schedule_card(ui, page, s);
                return;
            }
            let b = &page.backups;
            let list = b.list.as_deref().unwrap_or(&[]);
            if part == 2 {
                neon::heading(ui, "Older", |_| ());
                if list.len() <= NEWEST {
                    neon::note(ui, "Nothing older.");
                }
                for backup in list.iter().skip(NEWEST) {
                    row(ui, backup, &level, !alive && !busy, &mut todo);
                }
                return;
            }
            let (open, now) = neon::heading(ui, "World backups", |ui| {
                // Right to left.
                let now = outline_button(ui, "Back up now", !busy);
                (outline_button(ui, "Open folder", true), now)
            });
            if open {
                todo = Some(Do::Backup(BackupDo::OpenFolder));
            }
            if now {
                todo = Some(Do::Backup(BackupDo::Now));
            }
            neon::note(
                ui,
                &format!("Zips of the world \"{level}\" in {BACKUPS_FOLDER}. Safe while the server runs: it pauses saving for the moment it takes."),
            );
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
            if let Some(name) = &b.confirm_restore {
                neon::panel(ui, kit::pal::amber(), |ui| {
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
            }
            if list.is_empty() {
                neon::note(ui, "No backups yet.");
            }
            for backup in list.iter().take(NEWEST) {
                row(ui, backup, &level, !alive && !busy, &mut todo);
            }
        });
    });
    todo
}

/// The newest backups sit in the middle column, the rest beside them.
const NEWEST: usize = 8;

fn row(ui: &mut egui::Ui, backup: &mccp_core::mcbackup::Backup, level: &str, can: bool, todo: &mut Option<Do>) {
    let when = backup
        .modified
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| format_utc(d.as_secs()))
        .unwrap_or_default();
    let ((), restore) = kit::split_row(
        ui,
        |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(&backup.file).font(kit::text_medium(14.0)).color(kit::pal::text()));
                let by = if mcbackup::is_auto(&backup.file, level) { " · automatic" } else { "" };
                ui.label(RichText::new(format!("{when} · {}{by}", human_size(backup.size))).font(mono(11.0)).color(kit::pal::muted()));
            });
        },
        |ui| kit::small_button(ui, "Restore", can),
    );
    if restore {
        *todo = Some(Do::Backup(BackupDo::ConfirmRestore(backup.file.clone())));
    }
    neon::rule(ui);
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
        BackupDo::Now => start(page, s, false),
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

/// Start a backup: ask a running server to save first.
pub(super) fn start(page: &mut McServerUi, s: &Settings, auto: bool) {
    let Some(folder) = s.server.clone() else { return };
    if page.backups.busy() {
        return;
    }
    let egui = page.egui.clone();
    page.backups.auto = auto;
    page.backups.for_restart = page.live.restart_after_backup;
    page.backups.unconfirmed = false;
    page.backups.keep = s.backup_keep;
    page.backups.keep_days = s.backup_days;
    page.backups.played = !page.players.online.names.is_empty();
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

/// Start the schedule's backup when it is due.
fn schedule(page: &mut McServerUi, s: &Settings, folder: &std::path::Path) {
    if !page.players.online.names.is_empty() {
        page.backups.played = true;
    }
    if s.backup_hours == 0 || page.hold.is_some() || page.state() != Some(State::Running) {
        return;
    }
    let every = Duration::from_secs(u64::from(s.backup_hours) * 3600);
    let next = *page.backups.next_auto.get_or_insert_with(|| {
        let age = mcbackup::list_backups(folder).first().and_then(|b| b.modified).and_then(|m| m.elapsed().ok());
        Instant::now() + first_wait(every, age)
    });
    if Instant::now() < next {
        return;
    }
    page.backups.next_auto = Some(Instant::now() + every);
    if s.backup_skip_idle && !page.backups.played {
        return;
    }
    start(page, s, true);
}

fn start_zip(page: &mut McServerUi, folder: &std::path::Path, egui: &egui::Context) {
    let level = level_name(page);
    let folder = folder.to_path_buf();
    let auto = page.backups.auto;
    let (tx, rx) = mpsc::channel();
    let egui = egui.clone();
    let keep = page.backups.keep;
    let keep_days = page.backups.keep_days;
    let for_restart = page.backups.for_restart;
    // What was going on, noted beside the backup.
    let note = mcnotes::Note {
        why: if for_restart {
            mcnotes::Why::BeforeRestart
        } else if auto {
            mcnotes::Why::Schedule
        } else {
            mcnotes::Why::ByHand
        },
        minecraft: page.info().and_then(|i| i.minecraft_version.clone()),
        mods: Vec::new(),
    };
    let unconfirmed = page.backups.unconfirmed;
    std::thread::spawn(move || {
        let result = mcbackup::backup(&folder, &level, &file_stamp_now(), auto, &mut |_| {})
            .map(|path| {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let mut note = note;
                note.mods = mcnotes::mods_now(&folder);
                if let Err(e) = mcnotes::write(&folder, &name, &note) {
                    crate::log::error(format!("couldn't note what was around the backup {name}: {e}"));
                }
                // Only once the new one is safely there.
                if auto && !unconfirmed {
                    let prune = if for_restart { mcbackup::prune_restarts } else { mcbackup::prune_days };
                    for old in prune(&folder, &level, keep as usize, keep_days as usize) {
                        crate::log::info(format!("removed the old automatic backup {old}"));
                    }
                }
                crate::log::info(format!("backed up the world to {name}"));
                if unconfirmed {
                    format!("Backed up the world to {name}, but the server never said it had saved. Older backups were all kept.")
                } else {
                    format!("Backed up the world to {name}.")
                }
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
        Stage::Idle => schedule(page, s, &folder),
        Stage::Saving { since, started } => {
            let saved = page.process.as_ref().is_some_and(|p| {
                p.with_console(|c| c.since(since).iter().any(|l| l.text.contains("Saved the game")))
            });
            let gone = !page.alive();
            if saved || gone || started.elapsed() > SAVE_WAIT {
                page.backups.unconfirmed = !saved && !gone;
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
            // Any backup restarts the schedule's clock.
            if s.backup_hours > 0 {
                page.backups.next_auto = Some(Instant::now() + Duration::from_secs(u64::from(s.backup_hours) * 3600));
            }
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
            if std::mem::take(&mut page.start_after_backup) {
                super::start(page, s);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_scheduled_backup_counts_from_the_newest_one() {
        let h = Duration::from_secs(3600);
        assert_eq!(first_wait(3 * h, None), SETTLE);
        assert_eq!(first_wait(3 * h, Some(h)), 2 * h);
        assert_eq!(first_wait(3 * h, Some(10 * h)), SETTLE);
        assert_eq!(first_wait(Duration::from_secs(60), Some(h)), Duration::from_secs(60));
    }
}

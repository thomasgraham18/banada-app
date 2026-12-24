//! Friends' files on the Inbox page: what they sent with "Send files"
//! (`banada_admin::uploads`), one card per Send. Files are only shown in
//! Explorer, moved or deleted from here, never opened.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use banada_admin::{
    accounts::{self, Accounts},
    uploads::{self, Batch},
    usage,
};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{app::App, help, theme::*};

/// Files listed on a card before "And N more".
const SHOWN: usize = 8;

#[derive(Default)]
pub struct FilesUi {
    batches: Vec<Batch>,
    /// What to say beside a sender's name, by install id.
    signed: BTreeMap<String, help::SignedIn>,
    /// Where new files go, or why that can't be read.
    folder: Option<Result<PathBuf, String>>,
    /// New since the owner last left the Inbox.
    fresh: BTreeSet<String>,
    /// Delete was pressed once for these.
    confirm: Option<Vec<String>>,
    /// A move or delete in progress; the answer is the status line.
    working: Option<Receiver<(String, bool)>>,
}

/// What a look at the folders found.
pub struct Found {
    batches: Vec<Batch>,
    signed: BTreeMap<String, help::SignedIn>,
    folder: Result<PathBuf, String>,
}

pub fn look(dir: &Path) -> Found {
    let batches = uploads::batches(dir);
    let accounts = Accounts::read(dir).unwrap_or_default();
    let alike = accounts::same_names(dir, &accounts, &usage::load_labels(dir));
    let signed = batches.iter().map(|b| (b.id.clone(), help::signed_in_as(&accounts, &alike, &b.id))).collect();
    Found { batches, signed, folder: uploads::folder(dir).map_err(|e| e.to_string()) }
}

impl FilesUi {
    pub fn take(&mut self, found: Found) {
        self.batches = found.batches;
        self.signed = found.signed;
        self.folder = Some(found.folder);
    }

    /// Something the owner hasn't seen yet.
    pub fn unseen(&self) -> bool {
        self.batches.iter().flat_map(|b| &b.files).any(|f| !f.seen)
    }

    /// The Inbox isn't showing (any more).
    /// How many files friends have sent.
    pub fn count(&self) -> usize {
        self.batches.iter().map(|b| b.files.len()).sum()
    }

    pub fn left(&mut self) {
        self.fresh.clear();
        self.confirm = None;
    }
}

pub enum Act {
    Show(PathBuf),
    SaveTo(Vec<String>),
    /// Asks first (`true`: really).
    Delete(Vec<String>, bool),
    Keep,
    OpenFolder,
    ChangeFolder,
}

/// Every frame: a finished move or delete.
pub fn tick(app: &mut App) {
    let Some(rx) = &app.inbox.files.working else { return };
    match rx.try_recv() {
        Ok(status) => app.status = Some(status),
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => app.status = Some(("Something unexpected went wrong with those files.".into(), true)),
    }
    app.inbox.files.working = None;
    app.inbox.look_again();
}

/// While the Inbox is showing: these count as seen now, but keep their
/// "new" tag until the owner leaves the page.
pub fn seen(files: &mut FilesUi, dir: PathBuf) {
    let mut new = Vec::new();
    for f in files.batches.iter_mut().flat_map(|b| &mut b.files).filter(|f| !f.seen) {
        f.seen = true;
        new.push(f.upload.clone());
    }
    if new.is_empty() {
        return;
    }
    files.fresh.extend(new.iter().cloned());
    thread::spawn(move || {
        if let Err(e) = uploads::mark_seen(&dir, &new) {
            crate::log::error(format!("couldn't mark files as seen: {e}"));
        }
    });
}

pub fn draw(files: &FilesUi, ui: &mut egui::Ui, now: u64) -> Option<Act> {
    let mut act = None;
    ui.horizontal_wrapped(|ui| {
        match &files.folder {
            Some(Ok(dir)) => {
                ui.label(RichText::new("Friends' files go in").color(kit::pal::muted()));
                ui.label(RichText::new(dir.display().to_string()).font(mono(12.0)).color(kit::pal::text_body()));
                if link(ui, "Open", ACCENT, true) {
                    act = Some(Act::OpenFolder);
                }
            }
            Some(Err(why)) => {
                let line = format!("The setting for friends' files can't be read ({why}). Choose the folder again.");
                ui.label(RichText::new(line).color(kit::pal::error()));
            }
            None => return,
        }
        if link(ui, "Change folder", ACCENT, true) {
            act = Some(Act::ChangeFolder);
        }
    });
    ui.add_space(20.0);
    ui.add_space(kit::BOARD_GAP);
    for batch in &files.batches {
        kit::card(ui, |ui| draw_batch(files, ui, batch, now, &mut act));
        ui.add_space(kit::BOARD_GAP);
    }
    act
}

fn draw_batch(files: &FilesUi, ui: &mut egui::Ui, batch: &Batch, now: u64, act: &mut Option<Act>) {
    let idle = files.working.is_none();
    let all: Vec<String> = batch.files.iter().map(|f| f.upload.clone()).collect();
    kit::split_row(
        ui,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                let signed = files.signed.get(&batch.id).cloned().unwrap_or_default();
                ui.label(RichText::new(format!("{}{}", batch.who, signed.discord)).font(bold(14.0)).color(kit::pal::text()));
                help::name_notes(ui, &signed);
                if all.iter().any(|u| files.fresh.contains(u)) {
                    kit::badge(ui, "new", kit::Tone::Ok);
                }
                let bytes = batch.files.iter().map(|f| f.size).sum();
                let line = format!("{} · {} · {}", plural(all.len(), "file"), human_size(bytes), usage::format_ago(batch.t, now));
                ui.label(RichText::new(line).color(kit::pal::text_body()));
            });
        },
        |ui| {
            if all.len() > 1 {
                delete_buttons(files, ui, &all, "Delete all", act);
                if kit::small_button(ui, "Save all to…", idle) {
                    *act = Some(Act::SaveTo(all.clone()));
                }
            }
        },
    );
    if !batch.note.is_empty() {
        ui.label(RichText::new(format!("\u{201c}{}\u{201d}", batch.note)).color(kit::pal::text()));
    }
    ui.add_space(4.0);
    for f in batch.files.iter().take(SHOWN) {
        draw_file(files, ui, f, act);
    }
    if batch.files.len() > SHOWN {
        egui::CollapsingHeader::new(RichText::new(format!("And {} more", batch.files.len() - SHOWN)).color(kit::pal::text_body()))
            .id_salt((&batch.id, &batch.files[0].upload))
            .show(ui, |ui| {
                for f in batch.files.iter().skip(SHOWN) {
                    draw_file(files, ui, f, act);
                }
            });
    }
}

fn draw_file(files: &FilesUi, ui: &mut egui::Ui, f: &uploads::Record, act: &mut Option<Act>) {
    kit::split_row(
        ui,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&f.name).font(mono(13.0)).color(kit::pal::text()));
                ui.label(RichText::new(human_size(f.size)).color(kit::pal::muted()));
            });
        },
        |ui| {
            // Right to left: the first button added is the rightmost.
            delete_buttons(files, ui, std::slice::from_ref(&f.upload), "Delete", act);
            if kit::small_button(ui, "Save to…", files.working.is_none()) {
                *act = Some(Act::SaveTo(vec![f.upload.clone()]));
            }
            if kit::small_button(ui, "Open folder", true) {
                *act = Some(Act::Show(f.path.clone()));
            }
        },
    );
}

/// Delete, then "Delete for good" and "Keep".
fn delete_buttons(files: &FilesUi, ui: &mut egui::Ui, which: &[String], label: &str, act: &mut Option<Act>) {
    let idle = files.working.is_none();
    if files.confirm.as_deref() == Some(which) {
        if kit::small_button(ui, "Keep", true) {
            *act = Some(Act::Keep);
        }
        if kit::small_button(ui, "Delete for good", idle) {
            *act = Some(Act::Delete(which.to_vec(), true));
        }
    } else if kit::small_button(ui, label, idle) {
        *act = Some(Act::Delete(which.to_vec(), false));
    }
}

pub fn perform(app: &mut App, act: Act) {
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return };
    match act {
        Act::Show(path) => reveal(&path),
        Act::Keep => app.inbox.files.confirm = None,
        Act::Delete(which, false) => app.inbox.files.confirm = Some(which),
        Act::Delete(which, true) => work(app, move || {
            // All of them, also after one that fails.
            let failed: Vec<_> = which.iter().filter_map(|u| uploads::delete(&dir, u).err()).collect();
            match failed.first() {
                None => (format!("Deleted {}.", plural(which.len(), "file")), false),
                Some(e) => (format!("Couldn't delete everything: {e}"), true),
            }
        }),
        Act::SaveTo(which) => {
            let Some(to) = rfd::FileDialog::new().set_title("Move the files to").pick_folder() else { return };
            work(app, move || {
                let failed: Vec<_> = which.iter().filter_map(|u| uploads::save_to(&dir, u, &to).err()).collect();
                match failed.first() {
                    None => (format!("Moved {} to {}.", plural(which.len(), "file"), to.display()), false),
                    Some(e) => (format!("Couldn't move everything: {e}"), true),
                }
            });
        }
        Act::OpenFolder => {
            if let Some(Ok(folder)) = &app.inbox.files.folder {
                let _ = std::fs::create_dir_all(folder);
                let _ = std::process::Command::new("explorer.exe").arg(folder).spawn();
            }
        }
        Act::ChangeFolder => {
            let Some(to) = rfd::FileDialog::new().set_title("Where friends' files go").pick_folder() else { return };
            app.status = Some(match uploads::set_folder(&dir, &to) {
                Ok(()) => (format!("New files go in {}. The ones you have stay where they are.", to.display()), false),
                Err(why) => (why, true),
            });
            app.inbox.look_again();
        }
    }
}

/// Files can be big, and on another drive: not on the UI thread.
fn work(app: &mut App, job: impl FnOnce() -> (String, bool) + Send + 'static) {
    let (tx, rx) = mpsc::channel();
    let ctx = app.egui.clone();
    app.inbox.files.confirm = None;
    app.inbox.files.working = Some(rx);
    app.status = Some(("Working on the files…".into(), false));
    thread::spawn(move || {
        let _ = tx.send(job());
        ctx.request_repaint();
    });
}

/// Show the file in Explorer, without opening it.
fn reveal(path: &Path) {
    #[cfg(not(windows))]
    let _ = path;
    let mut explorer = std::process::Command::new("explorer.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer wants `/select,"<path>"` as one argument, quoted its own
        // way, and only backslashes.
        let path = path.display().to_string().replace('/', "\\");
        explorer.raw_arg(format!("/select,\"{path}\""));
    }
    let _ = explorer.spawn();
}

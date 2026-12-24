//! Friends' files on the Inbox page: what they sent with "Send files"
//! (`banada_admin::uploads`). Files are only shown in Explorer, moved or
//! deleted from here, never opened. `pages::friends::files` draws them.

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
use banada_ui::format::plural;

use crate::{app::App, help};

#[derive(Default)]
pub struct FilesUi {
    pub batches: Vec<Batch>,
    /// What to say beside a sender's name, by install id.
    pub signed: BTreeMap<String, help::SignedIn>,
    /// Where new files go, or why that can't be read.
    pub folder: Option<Result<PathBuf, String>>,
    /// New since the owner last left the Inbox.
    pub fresh: BTreeSet<String>,
    /// A move or delete in progress; the answer is the status line.
    pub working: Option<Receiver<(String, bool)>>,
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

    /// How many files friends have sent.
    pub fn count(&self) -> usize {
        self.batches.iter().map(|b| b.files.len()).sum()
    }

    /// The Inbox isn't showing (any more).
    pub fn left(&mut self) {
        self.fresh.clear();
    }
}

pub enum Act {
    Show(PathBuf),
    SaveTo(Vec<String>),
    /// The page has asked first.
    Delete(Vec<String>),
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

pub fn perform(app: &mut App, act: Act) {
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return };
    match act {
        Act::Show(path) => reveal(&path),
        Act::Delete(which) => work(app, move || {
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

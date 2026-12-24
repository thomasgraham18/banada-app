//! The Downloads feature: plain files from the server ("files" packs in the
//! catalog), saved straight into a folder. Nothing is installed and nothing
//! is tracked afterwards beyond a short history.
//!
//! Each download runs as its own task (`Tasks::spawn`), so several can run
//! at once, next to a Mods install, and show in Activity with Cancel. The
//! list itself loads on a plain background thread.

mod history;
mod job;
mod tree;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    catalog::{Catalog, CatalogEntry, Experience},
    manifest::Manifest,
};
use banada_ui::{self as kit, human_size, plural, space, text, text_strong, Tone};
use eframe::egui::{self, RichText};

use crate::{
    features::{is_newer, Card, ContentUpdate, Cx, Feature},
    services::{
        deeds::Deed,
        tasks::{Ended, TaskId, TaskState},
    },
};

use history::History;

const ID: &str = "downloads";
use tree::{Node, Tree};

/// One pack on the page.
struct Pack {
    entry: CatalogEntry,
    /// The pack's files, or why they couldn't be loaded.
    tree: Result<Tree, String>,
    version: String,
    /// "Choose files" is open.
    open: bool,
    /// Ticked file paths (in "Choose files").
    selected: BTreeSet<String>,
    /// Folders folded shut in "Choose files", by path.
    collapsed: BTreeSet<String>,
}

enum List {
    Loading,
    Failed(String),
    Loaded(Vec<Pack>),
}

/// A download that is (or just was) running, for the pack it belongs to.
struct Running {
    task: TaskId,
    pack: String,
}

/// What the player did this frame (handled after drawing).
enum Action {
    Refresh,
    ChooseFolder,
    UseDefaultFolder,
    /// Download a pack's files: all of them (`None`) or the ticked ones.
    Download(usize, Option<BTreeSet<String>>),
    Toggle(usize),
    /// Tick or untick these files of a pack.
    Tick(usize, Vec<String>, bool),
    Fold(usize, String),
    Cancel(TaskId),
    ShowInFolder(usize),
    ClearHistory,
}

pub struct Downloads {
    list: List,
    loader: Option<Receiver<Result<Vec<Pack>, String>>>,
    /// The load running now is a background re-check: keep the list on
    /// screen meanwhile, and keep it if the server doesn't answer.
    quiet_load: bool,
    /// Why the last download of a pack failed (by pack id), until one works.
    failed: HashMap<String, String>,
    history: History,
    running: Vec<Running>,
    /// Finished downloads, sent from their task threads.
    finished_tx: Sender<history::Entry>,
    finished_rx: Receiver<history::Entry>,
    /// A message at the top of the page (e.g. a folder that's gone).
    message: Option<String>,
}

impl Downloads {
    pub fn new(cx: &mut Cx) -> Self {
        let (finished_tx, finished_rx) = mpsc::channel();
        let mut downloads = Downloads {
            list: List::Loading,
            loader: None,
            quiet_load: false,
            failed: HashMap::new(),
            history: History::open(crate::services::dirs::data_dir().ok()),
            running: Vec::new(),
            finished_tx,
            finished_rx,
            message: None,
        };
        downloads.refresh(cx.egui);
        downloads
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        if self.loader.is_some() {
            return;
        }
        self.list = List::Loading;
        self.quiet_load = false;
        self.load(ctx);
    }

    /// Re-load the list in the background, keeping the current one on
    /// screen (after the content check saw the catalog change).
    fn refresh_quietly(&mut self, ctx: &egui::Context) {
        if self.loader.is_some() {
            return;
        }
        self.quiet_load = true;
        self.load(ctx);
    }

    fn load(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(load_list());
            ctx.request_repaint();
        });
        self.loader = Some(rx);
    }

    /// Where downloads go right now: the chosen folder, else Downloads.
    fn destination(cx: &Cx) -> Option<PathBuf> {
        if let Some(folder) = crate::services::pretend::folder() {
            return Some(folder.join("downloads"));
        }
        cx.settings
            .get()
            .downloads_folder
            .clone()
            .or_else(dirs::download_dir)
    }

    fn start(&mut self, cx: &mut Cx, index: usize, selection: Option<BTreeSet<String>>) {
        let List::Loaded(packs) = &self.list else {
            return;
        };
        let Some(pack) = packs.get(index) else { return };
        let Ok(tree) = &pack.tree else { return };
        let selected = selection.unwrap_or_else(|| tree.all_paths());
        let picks = tree.picks(&selected);
        if picks.is_empty() {
            return;
        }
        let Some(dest) = Self::destination(cx) else {
            self.message = Some(
                "Couldn't find your Downloads folder. Choose a folder to save to first.".into(),
            );
            return;
        };
        self.message = None;
        self.failed.remove(&pack.entry.id);
        let what = if selected == tree.all_paths() {
            "Whole pack".to_owned()
        } else if let [one] = picks.as_slice() {
            one.name.clone()
        } else {
            plural(picks.len(), "item")
        };
        let bytes = picks
            .iter()
            .flat_map(|p| &p.files)
            .fold(0u64, |sum, (_, f)| sum.saturating_add(f.size));
        let pack_name = pack.entry.name.clone();
        let pack_id = pack.entry.id.clone();
        let version = pack.version.clone();
        let finished = self.finished_tx.clone();
        let (report_id, report_version) = (pack_id.clone(), version.clone());
        let task = cx
            .tasks
            .spawn(format!("Downloading {pack_name}"), move |r| {
                let server = match crate::services::server() {
                    Ok(s) => s,
                    Err(e) => return Ended::Failed(e.user_message()),
                };
                // A report per chunk would flood the UI; a few a second is plenty.
                let mut last = Instant::now() - Duration::from_secs(1);
                let mut last_status = String::new();
                let mut progress = |done: u64, total: u64, status: &str| {
                    if status != last_status || last.elapsed() >= Duration::from_millis(100) {
                        let fraction = if total == 0 {
                            1.0
                        } else {
                            done as f32 / total as f32
                        };
                        r.progress(Some(fraction), status);
                        last = Instant::now();
                        status.clone_into(&mut last_status);
                    }
                };
                match job::run(&server, &dest, &picks, r.cancel_flag(), &mut progress) {
                    Ok(done) => {
                        let saved = match done.paths.as_slice() {
                            [one] => one.display().to_string(),
                            _ => dest.display().to_string(),
                        };
                        let _ = finished.send(history::Entry {
                            pack_id,
                            pack: pack_name,
                            version,
                            what,
                            paths: done.paths,
                            bytes,
                            when: crate::services::local_timestamp(),
                        });
                        crate::services::report::outcome(
                            "download",
                            &report_id,
                            &report_version,
                            None,
                        );
                        Ended::Finished(format!("Saved to {saved}."))
                    }
                    Err(e) if e.cancelled() => Ended::Cancelled(e.user_message()),
                    Err(e) => {
                        crate::services::log::error(format!("downloads: {e:?}"));
                        crate::services::report::outcome(
                            "download",
                            &report_id,
                            &report_version,
                            Some(&e.user_message()),
                        );
                        Ended::Failed(e.user_message())
                    }
                }
            });
        cx.tasks
            .counts_as(task, Deed::Brought(packs[index].entry.id.clone()));
        self.running.push(Running {
            task,
            pack: packs[index].entry.id.clone(),
        });
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        match action {
            Action::Refresh => self.refresh(cx.egui),
            Action::ChooseFolder => {
                let mut dialog =
                    rfd::FileDialog::new().set_title("Choose where downloads are saved");
                if let Some(dir) = Self::destination(cx) {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(dir) = dialog.pick_folder() {
                    cx.settings.update(|s| s.downloads_folder = Some(dir));
                    self.message = None;
                }
            }
            Action::UseDefaultFolder => {
                cx.settings.update(|s| s.downloads_folder = None);
                self.message = None;
            }
            Action::Download(i, selection) => self.start(cx, i, selection),
            Action::Toggle(i) => {
                if let Some(pack) = self.pack_mut(i) {
                    pack.open = !pack.open;
                }
            }
            Action::Tick(i, paths, on) => {
                if let Some(pack) = self.pack_mut(i) {
                    for path in paths {
                        if on {
                            pack.selected.insert(path);
                        } else {
                            pack.selected.remove(&path);
                        }
                    }
                }
            }
            Action::Fold(i, path) => {
                if let Some(pack) = self.pack_mut(i) {
                    if !pack.collapsed.remove(&path) {
                        pack.collapsed.insert(path);
                    }
                }
            }
            Action::Cancel(task) => cx.tasks.cancel(task),
            Action::ShowInFolder(i) => {
                let Some(entry) = self.history.entries().get(i) else {
                    return;
                };
                match entry.paths.iter().find(|p| p.exists()) {
                    Some(path) => crate::services::reveal_file(path),
                    None => {
                        self.message = Some(format!(
                            "\"{}\" has been moved or deleted since it was downloaded.",
                            entry.what
                        ))
                    }
                }
            }
            Action::ClearHistory => self.history.clear(),
        }
    }

    /// Take in a background re-load, keeping each pack's open file list
    /// and ticks if its version didn't change. A pack whose file list
    /// couldn't be fetched this time keeps its old one.
    fn merge(&mut self, packs: Vec<Pack>) {
        let old = match std::mem::replace(&mut self.list, List::Loading) {
            List::Loaded(packs) => packs,
            _ => Vec::new(),
        };
        let packs = crate::features::merge_fresh(
            old,
            packs,
            |p| p.entry.id.as_str(),
            |p| p.tree.is_ok(),
            |o, pack| {
                if o.version == pack.version {
                    pack.open = o.open;
                    pack.selected = o.selected;
                    pack.collapsed = o.collapsed;
                }
            },
        );
        self.list = List::Loaded(packs);
    }

    fn pack_mut(&mut self, i: usize) -> Option<&mut Pack> {
        match &mut self.list {
            List::Loaded(packs) => packs.get_mut(i),
            _ => None,
        }
    }
}

/// The catalog's "files" entries with their file lists.
fn load_list() -> Result<Vec<Pack>, String> {
    let result = (|| -> Result<Vec<Pack>, banada_core::Error> {
        let server = crate::services::server_for_lists()?;
        let catalog = server.fetch_catalog()?;
        let entries: Vec<CatalogEntry> = catalog.of(&Experience::Files).cloned().collect();
        Ok(entries
            .into_iter()
            .map(|entry| {
                let manifest = server.fetch_manifest_for(&entry).map(|(m, _)| m);
                let (tree, version) = match manifest {
                    Ok(m) => (tree_of(&entry, &m), m.version.clone()),
                    Err(e) => {
                        crate::services::log::error(format!("downloads: {}: {e}", entry.id));
                        (Err(e.user_message()), entry.version.clone())
                    }
                };
                Pack {
                    entry,
                    tree,
                    version,
                    open: false,
                    selected: BTreeSet::new(),
                    collapsed: BTreeSet::new(),
                }
            })
            .collect())
    })();
    result.map_err(|e| {
        crate::services::log::error(format!("downloads: loading the list: {e}"));
        e.user_message()
    })
}

fn tree_of(entry: &CatalogEntry, manifest: &Manifest) -> Result<Tree, String> {
    if manifest.id != entry.id {
        return Err("This pack's file list doesn't match the catalog. Please tell the person who runs the server.".into());
    }
    Tree::new(manifest).map_err(|e| {
        crate::services::log::error(format!("downloads: {}: {e}", entry.id));
        "This pack's file list can't be used. Please tell the person who runs the server.".into()
    })
}

impl Feature for Downloads {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &str {
        "Downloads"
    }

    fn icon(&self) -> banada_ui::Icon {
        banada_ui::Icon::Download
    }

    fn news(&self) -> Option<String> {
        (!self.running.is_empty())
            .then(|| format!("Downloading {}", plural(self.running.len(), "pack")))
    }

    fn card(&self) -> Card {
        let (status, mut badge) = match &self.list {
            List::Loading => ("Loading the downloads list…".to_owned(), None),
            List::Failed(m) => (
                "Couldn't load the downloads list.".to_owned(),
                Some((
                    crate::features::mods::failure_badge(m).to_owned(),
                    Tone::Error,
                )),
            ),
            List::Loaded(packs) if packs.is_empty() => {
                ("Nothing to download yet.".to_owned(), None)
            }
            List::Loaded(packs) => (
                format!("{} to download.", plural(packs.len(), "pack")),
                None,
            ),
        };
        let updates = self.updates().len();
        if !self.running.is_empty() {
            badge = Some((format!("{} downloading", self.running.len()), Tone::Accent));
        } else if updates > 0 {
            badge = Some((plural(updates, "new version"), Tone::Accent));
        }
        Card {
            title: "Downloads".into(),
            status,
            badge,
            action: None,
        }
    }

    fn catalog_changed(&mut self, catalog: &Catalog, cx: &mut Cx) {
        let offered: BTreeMap<&str, &str> = catalog
            .of(&Experience::Files)
            .map(|e| (e.id.as_str(), e.version.as_str()))
            .collect();
        let same = match &self.list {
            List::Loaded(packs) => {
                packs.len() == offered.len()
                    && packs
                        .iter()
                        // A pack whose file list didn't load is fetched again.
                        .all(|p| {
                            p.tree.is_ok()
                                && offered.get(p.entry.id.as_str())
                                    == Some(&p.entry.version.as_str())
                        })
            }
            // Loading: a list is on its way already.
            List::Loading => true,
            List::Failed(_) => false,
        };
        if !same {
            self.refresh_quietly(cx.egui);
        }
    }

    fn updates(&self) -> Vec<ContentUpdate> {
        let List::Loaded(packs) = &self.list else {
            return Vec::new();
        };
        packs
            .iter()
            .filter_map(|pack| {
                let tree = pack.tree.as_ref().ok()?;
                let have = self
                    .history
                    .newest_version(&pack.entry.id, &pack.entry.name)?;
                if !is_newer(&pack.version, have) {
                    return None;
                }
                let downloading = self.running.iter().any(|r| r.pack == pack.entry.id);
                Some(ContentUpdate {
                    feature_id: ID,
                    entry_id: pack.entry.id.clone(),
                    name: pack.entry.name.clone(),
                    installed_version: have.to_owned(),
                    available_version: pack.version.clone(),
                    download_bytes: Some(tree.root.size),
                    summary: "Saved as a new copy; the files you have stay as they are".into(),
                    notes: pack.entry.notes.clone(),
                    action: "Download new version".into(),
                    problem: self.failed.get(&pack.entry.id).cloned(),
                    busy: downloading.then(|| "Downloading…".to_owned()),
                })
            })
            .collect()
    }

    fn start_update(&mut self, entry_id: &str, cx: &mut Cx) -> bool {
        if self.running.iter().any(|r| r.pack == entry_id) {
            return false;
        }
        let List::Loaded(packs) = &self.list else {
            return false;
        };
        let Some(i) = packs.iter().position(|p| p.entry.id == entry_id) else {
            return false;
        };
        self.start(cx, i, None);
        // The page shows the progress (or why it couldn't start).
        true
    }

    fn poll(&mut self, cx: &mut Cx) {
        if let Some(rx) = &self.loader {
            match rx.try_recv() {
                Ok(result) => {
                    let quiet = std::mem::take(&mut self.quiet_load);
                    match result {
                        Ok(packs) if quiet => self.merge(packs),
                        Ok(packs) => self.list = List::Loaded(packs),
                        // The server may just be off: keep what's shown.
                        Err(_) if quiet => {}
                        Err(message) => self.list = List::Failed(message),
                    }
                    self.loader = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.list =
                        List::Failed("Something unexpected went wrong. Please try again.".into());
                    self.loader = None;
                }
            }
        }
        while let Ok(entry) = self.finished_rx.try_recv() {
            self.history.add(entry);
        }
        for r in &self.running {
            match cx.tasks.get(r.task).map(|t| &t.state) {
                Some(TaskState::Ended(Ended::Failed(message))) => {
                    self.failed.insert(r.pack.clone(), message.clone());
                }
                Some(TaskState::Ended(_)) => {
                    self.failed.remove(&r.pack);
                }
                _ => {}
            }
        }
        self.running
            .retain(|r| cx.tasks.get(r.task).is_some_and(|t| t.running()));
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let mut action = None;
        kit::page_scroll(ui, |ui| self.draw(ui, cx, &mut action));
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}

// ----------------------------------------------------------------- Drawing ---

impl Downloads {
    fn draw(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let subtitle = "Files from the server, saved straight to a folder. Nothing gets installed.";
        if kit::page_header(ui, "Downloads", Some(subtitle), |ui| {
            kit::secondary_button(ui, "Refresh", self.loader.is_none())
        }) {
            *action = Some(Action::Refresh);
        }

        self.draw_destination(ui, cx, action);
        if let Some(message) = &self.message {
            ui.add_space(space::S);
            ui.label(RichText::new(message).color(kit::pal::amber()));
        }
        ui.add_space(space::L);

        kit::split_wide(ui, 1100.0, 0.6, |ui, side| {
            if side == kit::Side::Right {
                self.draw_history(ui, action);
            } else {
                self.draw_available(ui, cx, action);
            }
        });
    }

    fn draw_available(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        kit::section_label(ui, "Available");
        ui.add_space(space::S);
        match &self.list {
            List::Loading => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Loading…").color(kit::pal::muted()));
                });
            }
            List::Failed(message) => {
                ui.label(RichText::new(message).color(kit::pal::error()));
            }
            List::Loaded(packs) if packs.is_empty() => {
                ui.label(RichText::new("Nothing to download yet.").color(kit::pal::muted()));
            }
            List::Loaded(packs) => {
                for (i, pack) in packs.iter().enumerate() {
                    self.draw_pack(ui, cx, i, pack, action);
                    ui.add_space(space::S);
                }
            }
        }
    }

    /// Where files go: one quiet line, not a card, so the downloads
    /// themselves stay the main thing on the page.
    fn draw_destination(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let custom = cx.settings.get().downloads_folder.is_some();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            // Wrapping text is set from the row's top; whole words sit in its
            // middle, so the three sizes stand level.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            kit::mono_label(ui, "Save to", 11.0, kit::pal::muted(), 0.2);
            let dir = Self::destination(cx);
            let change = if dir.is_some() {
                "Change folder"
            } else {
                "Choose folder"
            };
            let shown = match dir {
                Some(dir) => dir.display().to_string(),
                None => "No folder yet".to_owned(),
            };
            ui.label(
                RichText::new(shown)
                    .font(kit::mono(12.0))
                    .color(kit::pal::text_body()),
            );
            if kit::link(ui, change, kit::accent(), true) {
                *action = Some(Action::ChooseFolder);
            }
            if custom && kit::link(ui, "Use Downloads folder", kit::accent(), true) {
                *action = Some(Action::UseDefaultFolder);
            }
        });
    }

    fn draw_pack(
        &self,
        ui: &mut egui::Ui,
        cx: &Cx,
        i: usize,
        pack: &Pack,
        action: &mut Option<Action>,
    ) {
        kit::card(ui, |ui| {
            let have = self
                .history
                .newest_version(&pack.entry.id, &pack.entry.name);
            let newer = have.is_some_and(|have| is_newer(&pack.version, have));
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(&pack.entry.name)
                                .font(text_strong(17.0))
                                .color(kit::pal::text()),
                        );
                        if !pack.version.is_empty() {
                            kit::badge(ui, &format!("v{}", pack.version), Tone::Neutral);
                        }
                    });
                    if !pack.entry.description.is_empty() {
                        ui.label(
                            RichText::new(&pack.entry.description).color(kit::pal::text_body()),
                        );
                    }
                    if let Some(have) = have.filter(|_| newer) {
                        ui.label(
                            RichText::new(format!(
                                "New version available. You downloaded {have}; {} is saved as a new copy next to it.",
                                pack.version
                            ))
                            .color(kit::accent()),
                        );
                    }
                    if let Some(problem) = self.failed.get(&pack.entry.id) {
                        ui.label(RichText::new(problem).color(kit::pal::error()));
                    }
                    match &pack.tree {
                        Ok(tree) => {
                            let count = tree.files.len();
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    plural(count, "file"),
                                    human_size(tree.root.size)
                                ))
                                .color(kit::pal::muted()),
                            );
                        }
                        Err(message) => {
                            ui.label(RichText::new(message).color(kit::pal::error()));
                        }
                    }
                },
                |ui| {
                    let usable = pack.tree.is_ok();
                    // Right to left: the first button added is the rightmost.
                    let label = if newer {
                        "Download new version"
                    } else {
                        "Download all"
                    };
                    let download = kit::primary_button(ui, label, usable);
                    let label = if pack.open {
                        "Hide files"
                    } else {
                        "Choose files"
                    };
                    let toggle = kit::secondary_button(ui, label, usable);
                    if download {
                        Some(Action::Download(i, None))
                    } else if toggle {
                        Some(Action::Toggle(i))
                    } else {
                        None
                    }
                },
            );
            if pressed.is_some() {
                *action = pressed;
            }

            for running in self.running.iter().filter(|r| r.pack == pack.entry.id) {
                let Some(task) = cx.tasks.get(running.task) else {
                    continue;
                };
                ui.add_space(space::S);
                let ((), cancel) = kit::split_row(
                    ui,
                    |ui| {
                        ui.label(RichText::new(&task.status).color(kit::pal::text_body()));
                    },
                    |ui| {
                        let cancel = task.cancellable && kit::small_button(ui, "Cancel", true);
                        if let Some(f) = task.fraction {
                            ui.label(
                                RichText::new(format!("{:.0}%", f * 100.0))
                                    .font(kit::mono(12.0))
                                    .color(kit::pal::muted()),
                            );
                        }
                        cancel
                    },
                );
                if cancel {
                    *action = Some(Action::Cancel(task.id));
                }
                kit::progress_bar_live(ui, task.fraction.unwrap_or(0.0), ui.available_width());
            }

            if let (true, Ok(tree)) = (pack.open, &pack.tree) {
                ui.add_space(space::S);
                ui.separator();
                ui.horizontal(|ui| {
                    if kit::link(ui, "Select all", kit::accent(), true) {
                        *action = Some(Action::Tick(i, tree.root.file_paths(), true));
                    }
                    if kit::link(ui, "Select none", kit::accent(), !pack.selected.is_empty()) {
                        *action = Some(Action::Tick(i, tree.root.file_paths(), false));
                    }
                });
                for child in tree.root.children.values() {
                    draw_node(ui, i, pack, child, 0, action);
                }
                ui.add_space(space::S);
                let picked: u64 = tree
                    .files
                    .iter()
                    .filter(|f| pack.selected.contains(f.path.as_str()))
                    .fold(0u64, |sum, f| sum.saturating_add(f.size));
                let label = format!(
                    "Download selected ({} · {})",
                    plural(pack.selected.len(), "file"),
                    human_size(picked)
                );
                if kit::primary_button(ui, &label, !pack.selected.is_empty()) {
                    *action = Some(Action::Download(i, Some(pack.selected.clone())));
                }
            }
        });
    }

    fn draw_history(&self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let ((), clear) = kit::split_row(
            ui,
            |ui| kit::section_label(ui, "History"),
            |ui| {
                !self.history.entries().is_empty()
                    && kit::link(ui, "Clear history", kit::accent(), true)
            },
        );
        if clear {
            *action = Some(Action::ClearHistory);
        }
        ui.add_space(space::S);
        if self.history.entries().is_empty() {
            ui.label(RichText::new("Nothing downloaded yet.").color(kit::pal::muted()));
            return;
        }
        kit::card(ui, |ui| {
            for (i, entry) in self.history.entries().iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                let ((), show) = kit::split_row(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(format!("{} · {}", entry.pack, entry.what))
                                .font(text_strong(14.0))
                                .color(kit::pal::text()),
                        );
                        let place = entry
                            .paths
                            .first()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(format!("{} · {}", human_size(entry.bytes), place))
                                .font(text(13.0))
                                .color(kit::pal::text_body()),
                        );
                    },
                    |ui| {
                        ui.label(
                            RichText::new(&entry.when)
                                .font(kit::mono(12.0))
                                .color(kit::pal::muted()),
                        );
                        ui.add_space(space::S);
                        kit::link(ui, "Show in folder", kit::accent(), true)
                    },
                );
                if show {
                    *action = Some(Action::ShowInFolder(i));
                }
            }
        });
    }
}

/// A small triangle that folds a folder: pointing right when folded,
/// down when open. (Drawn, not a font glyph, so it never shows as a box.)
fn fold_arrow(ui: &mut egui::Ui, folded: bool, folder: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("{} {folder}", if folded { "Open" } else { "Fold" }),
        )
    });
    let color = if response.hovered() {
        kit::pal::text()
    } else {
        kit::pal::muted()
    };
    let c = rect.center();
    let points = if folded {
        vec![
            c + egui::vec2(-2.5, -4.0),
            c + egui::vec2(3.0, 0.0),
            c + egui::vec2(-2.5, 4.0),
        ]
    } else {
        vec![
            c + egui::vec2(-4.0, -2.5),
            c + egui::vec2(4.0, -2.5),
            c + egui::vec2(0.0, 3.0),
        ]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        color,
        egui::Stroke::NONE,
    ));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One row of "Choose files", then its children if it's an open folder.
fn draw_node(
    ui: &mut egui::Ui,
    i: usize,
    pack: &Pack,
    node: &Node,
    depth: usize,
    action: &mut Option<Action>,
) {
    let (on, total) = node.ticked(&pack.selected);
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 20.0);
        let folded = pack.collapsed.contains(&node.path);
        if node.is_folder() {
            if fold_arrow(ui, folded, &node.path).clicked() {
                *action = Some(Action::Fold(i, node.path.clone()));
            }
        } else {
            ui.add_space(12.0);
        }
        let mut checked = on == total && total > 0;
        let label = if node.is_folder() {
            format!("{}/", node.name)
        } else {
            node.name.clone()
        };
        let box_ = egui::Checkbox::new(&mut checked, RichText::new(label).color(kit::pal::text()))
            .indeterminate(on > 0 && on < total);
        if ui.add(box_).clicked() {
            // A half-ticked folder becomes fully ticked.
            *action = Some(Action::Tick(i, node.file_paths(), on < total));
        }
        ui.label(
            RichText::new(human_size(node.size))
                .font(kit::mono(12.0))
                .color(kit::pal::muted()),
        );
    });
    if node.is_folder() && !pack.collapsed.contains(&node.path) {
        for child in node.children.values() {
            draw_node(ui, i, pack, child, depth + 1, action);
        }
    }
}

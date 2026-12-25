//! The Downloads feature: plain files from the server ("files" packs in the
//! catalog), saved straight into a folder. Nothing is installed and nothing
//! is tracked afterwards beyond a short history.
//!
//! Each download runs as its own task (`Tasks::spawn`), so several can run
//! at once, next to a Mods install, and show in Activity with Cancel. The
//! list itself loads on a plain background thread.

mod history;
mod job;
mod thing;
mod tree;
mod view;

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    catalog::{Catalog, CatalogEntry, Experience},
    manifest::Manifest,
};
use banada_ui::{plural, Tone};
use eframe::egui;

use crate::{
    features::{is_newer, Card, ContentUpdate, Cx, Feature},
    services::{
        deeds::Deed,
        tasks::{Ended, TaskId, TaskState},
    },
};

use history::History;
use thing::Thing;

const ID: &str = "downloads";
/// How long something counts as new after it was put up.
const NEW_SECS: u64 = 7 * 86_400;
/// How often it is checked that what was downloaded is still there.
const LOOK_EVERY: Duration = Duration::from_secs(2);
use tree::Tree;

/// One pack of the catalog: its files are on the shelves with every other
/// pack's.
struct Pack {
    entry: CatalogEntry,
    /// The pack's files, or why they couldn't be loaded.
    tree: Result<Tree, String>,
    version: String,
    things: Vec<Thing>,
}

enum List {
    Loading,
    Failed(Failed),
    Loaded(Vec<Pack>),
}

/// Why the list couldn't be loaded.
struct Failed {
    message: String,
    /// The site didn't answer at all.
    asleep: bool,
}

/// A download that is (or just was) running.
struct Running {
    task: TaskId,
    /// The thing (or the file in a folder) it fetches, by key.
    key: String,
}

/// What the player did this frame (handled after drawing).
enum Action {
    Refresh,
    ChooseFolder,
    /// Bring this thing (by key) to the stand.
    Select(String),
    /// Download a thing, or one file of a folder, by key.
    Get(String),
    /// Download everything new.
    GetNew,
    Cancel(TaskId),
    /// Show the saved copy of this key in its folder. Nothing is opened.
    Open(String),
}

pub struct Downloads {
    list: List,
    loader: Option<Receiver<Result<Vec<Pack>, Failed>>>,
    /// The thing on the stand (its key); `None`: the first.
    picked: Option<String>,
    /// The owner's first name, once the site said it.
    owner: Option<String>,
    /// The load running now is a background re-check: keep the list on
    /// screen meanwhile, and keep it if the server doesn't answer.
    quiet_load: bool,
    /// Why the last download of a thing failed (by key), until one works.
    failed: HashMap<String, String>,
    history: History,
    /// Where each downloaded thing or file is now (by key).
    have: HashMap<String, PathBuf>,
    looked: Option<Instant>,
    running: Vec<Running>,
    /// Where downloads go, as last looked up.
    saved_in: Option<PathBuf>,
    /// Finished downloads, sent from their task threads.
    finished_tx: Sender<history::Entry>,
    finished_rx: Receiver<history::Entry>,
    /// A message at the top of the page (e.g. a folder that's gone).
    message: Option<String>,
    /// The preview pictures on the graphics card, by key and stamp.
    textures: RefCell<HashMap<String, egui::TextureHandle>>,
}

impl Downloads {
    pub fn new(cx: &mut Cx) -> Self {
        let (finished_tx, finished_rx) = mpsc::channel();
        let mut downloads = Downloads {
            list: List::Loading,
            loader: None,
            picked: None,
            owner: None,
            quiet_load: false,
            failed: HashMap::new(),
            history: History::open(crate::services::dirs::data_dir().ok()),
            have: HashMap::new(),
            looked: None,
            running: Vec::new(),
            saved_in: None,
            finished_tx,
            finished_rx,
            message: None,
            textures: RefCell::default(),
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
        cx.settings.get().downloads_folder.clone().or_else(dirs::download_dir)
    }

    fn packs(&self) -> &[Pack] {
        match &self.list {
            List::Loaded(packs) => packs,
            _ => &[],
        }
    }

    /// Everything on the shelves with its pack, the newest first.
    fn things(&self) -> Vec<(&Pack, &Thing)> {
        let mut all: Vec<(&Pack, &Thing)> = self.packs().iter().flat_map(|p| p.things.iter().map(move |t| (p, t))).collect();
        all.sort_by(|a, b| {
            let name = |t: &Thing| t.name.to_lowercase();
            b.1.added.cmp(&a.1.added).then_with(|| name(a.1).cmp(&name(b.1))).then_with(|| a.1.key.cmp(&b.1.key))
        });
        all
    }

    /// Where a thing's copy is, if it was downloaded and is still there.
    fn copy_of(&self, pack: &Pack, thing: &Thing) -> Option<PathBuf> {
        if let Some(path) = self.history.saved(&thing.key, &thing.stamp) {
            return Some(path.to_owned());
        }
        let (version, path) = self.history.old_copy(&pack.entry.id, &pack.entry.name, &thing.name)?;
        (!is_newer(&pack.version, version) && path.exists()).then(|| path.to_owned())
    }

    /// Ask the disk which downloads are still there.
    fn look(&mut self) {
        let mut have = HashMap::new();
        for pack in self.packs() {
            for thing in &pack.things {
                let whole = self.copy_of(pack, thing);
                for file in &thing.inside {
                    let key = thing::key_of(&pack.entry.id, &file.path);
                    // A file is here with its whole folder, or on its own.
                    let path = whole.as_ref().map(|w| w.join(&file.name)).filter(|p| p.exists());
                    if let Some(path) = path.or_else(|| self.history.saved(&key, &file.stamp).map(Path::to_owned)) {
                        have.insert(key, path);
                    }
                }
                if let Some(path) = whole {
                    have.insert(thing.key.clone(), path);
                }
            }
        }
        self.have = have;
        self.looked = Some(Instant::now());
    }

    /// Put up in the last week and never downloaded.
    fn is_new(&self, thing: &Thing, now: u64) -> bool {
        thing.added.is_some_and(|added| now.saturating_sub(added) < NEW_SECS)
            && !self.have.contains_key(&thing.key)
            && self.history.last_stamp(&thing.key).is_none()
    }

    /// The download running for this key, or for the folder it is in.
    fn busy(&self, key: &str) -> Option<TaskId> {
        self.running
            .iter()
            .find(|r| r.key == key || key.strip_prefix(r.key.as_str()).is_some_and(|rest| rest.starts_with('/')))
            .map(|r| r.task)
    }

    /// The things of a pack that were downloaded and have changed since.
    fn changed<'a>(&'a self, pack: &'a Pack) -> impl Iterator<Item = &'a Thing> {
        pack.things.iter().filter(|thing| {
            if self.have.contains_key(&thing.key) {
                return false;
            }
            match self.history.last_stamp(&thing.key) {
                Some(stamp) => stamp != thing.stamp,
                None => self
                    .history
                    .old_copy(&pack.entry.id, &pack.entry.name, &thing.name)
                    .is_some_and(|(version, _)| is_newer(&pack.version, version)),
            }
        })
    }

    /// Download the thing, or the file in a folder, named by `key`.
    fn start(&mut self, cx: &mut Cx, key: &str) {
        if self.busy(key).is_some() {
            return;
        }
        let Some((pack_id, path)) = key.split_once('/') else { return };
        let Some(pack) = self.packs().iter().find(|p| p.entry.id == pack_id) else { return };
        let Ok(tree) = &pack.tree else { return };
        let found = pack.things.iter().find_map(|t| {
            if t.key == key {
                let prefix = format!("{path}/");
                let files = tree.files.iter().map(|f| f.path.as_str()).filter(|p| *p == path || p.starts_with(&prefix));
                return Some((files.map(str::to_owned).collect::<BTreeSet<_>>(), t.stamp.clone(), t.name.clone()));
            }
            let file = t.inside.iter().find(|f| f.path == path)?;
            Some((BTreeSet::from([file.path.clone()]), file.stamp.clone(), file.name.clone()))
        });
        let Some((selected, stamp, name)) = found else { return };
        let picks = tree.picks(&selected);
        if picks.is_empty() {
            return;
        }
        let Some(dest) = Self::destination(cx) else {
            self.message = Some("Couldn't find your Downloads folder. Choose a folder to save to first.".into());
            return;
        };
        let bytes = picks.iter().flat_map(|p| &p.files).fold(0u64, |sum, (_, f)| sum.saturating_add(f.size));
        let pack_name = pack.entry.name.clone();
        let pack_id = pack.entry.id.clone();
        let version = pack.version.clone();
        self.message = None;
        self.failed.remove(key);
        let finished = self.finished_tx.clone();
        let got = format!("{key}@{stamp}");
        let what = name.clone();
        let (report_id, report_version) = (pack_id.clone(), version.clone());
        let task = cx.tasks.spawn(format!("Downloading {name}"), move |r| {
            let server = match crate::services::server() {
                Ok(s) => s,
                Err(e) => return Ended::Failed(e.user_message()),
            };
            // A report per chunk would flood the UI; a few a second is plenty.
            let mut last = Instant::now() - Duration::from_secs(1);
            let mut last_status = String::new();
            let mut progress = |done: u64, total: u64, status: &str| {
                if status != last_status || last.elapsed() >= Duration::from_millis(100) {
                    let fraction = if total == 0 { 1.0 } else { done as f32 / total as f32 };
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
                        got: vec![got],
                    });
                    crate::services::report::outcome("download", &report_id, &report_version, None);
                    Ended::Finished(format!("Saved to {saved}."))
                }
                Err(e) if e.cancelled() => Ended::Cancelled(e.user_message()),
                Err(e) => {
                    crate::services::log::error(format!("downloads: {e:?}"));
                    crate::services::report::outcome("download", &report_id, &report_version, Some(&e.user_message()));
                    Ended::Failed(e.user_message())
                }
            }
        });
        let pack = key.split('/').next().unwrap_or(key).to_owned();
        cx.tasks.counts_as(task, Deed::Brought(pack));
        self.running.push(Running { task, key: key.to_owned() });
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        match action {
            Action::Refresh => self.refresh(cx.egui),
            Action::ChooseFolder => {
                let mut dialog = rfd::FileDialog::new().set_title("Choose where downloads are saved");
                if let Some(dir) = Self::destination(cx) {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(dir) = dialog.pick_folder() {
                    cx.settings.update(|s| s.downloads_folder = Some(dir));
                    self.message = None;
                }
            }
            Action::Select(key) => self.picked = Some(key),
            Action::Get(key) => self.start(cx, &key),
            Action::GetNew => {
                let now = now_secs();
                let new: Vec<String> =
                    self.things().iter().filter(|(_, t)| self.is_new(t, now)).map(|(_, t)| t.key.clone()).collect();
                for key in new {
                    self.start(cx, &key);
                }
            }
            Action::Cancel(task) => cx.tasks.cancel(task),
            Action::Open(key) => {
                match self.have.get(&key).filter(|p| p.exists()) {
                    Some(path) => crate::services::reveal_file(path),
                    None => self.message = Some("It has been moved or deleted since it was downloaded.".into()),
                }
                self.looked = None;
            }
        }
    }

    /// Take in a background re-load. A pack whose file list couldn't be
    /// fetched this time keeps its old one.
    fn merge(&mut self, packs: Vec<Pack>) {
        let old = match std::mem::replace(&mut self.list, List::Loading) {
            List::Loaded(packs) => packs,
            _ => Vec::new(),
        };
        let packs = crate::features::merge_fresh(old, packs, |p| p.entry.id.as_str(), |p| p.tree.is_ok(), |_, _| {});
        self.list = List::Loaded(packs);
        self.looked = None;
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The catalog's "files" entries with their file lists.
fn load_list() -> Result<Vec<Pack>, Failed> {
    let result = (|| -> Result<Vec<Pack>, banada_core::Error> {
        let server = crate::services::server_for_lists()?;
        let catalog = server.fetch_catalog()?;
        let entries: Vec<CatalogEntry> = catalog.of(&Experience::Files).cloned().collect();
        Ok(entries
            .into_iter()
            .map(|entry| {
                let manifest = server.fetch_manifest_for(&entry).map(|(m, _)| m);
                let (tree, version, things) = match manifest {
                    Ok(m) => {
                        let tree = tree_of(&entry, &m);
                        let things = tree.as_ref().map(|t| thing::things(&entry.id, t, &m)).unwrap_or_default();
                        (tree, m.version.clone(), things)
                    }
                    Err(e) => {
                        crate::services::log::error(format!("downloads: {}: {e}", entry.id));
                        (Err(e.user_message()), entry.version.clone(), Vec::new())
                    }
                };
                Pack { entry, tree, version, things }
            })
            .collect())
    })();
    result.map_err(|e| {
        crate::services::log::error(format!("downloads: loading the list: {e}"));
        let asleep = matches!(&e, banada_core::Error::Network { message, .. } if !message.contains("(4"));
        Failed { message: e.user_message(), asleep }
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
        (!self.running.is_empty()).then(|| format!("Downloading {}", plural(self.running.len(), "thing")))
    }

    fn card(&self) -> Card {
        let (status, mut badge) = match &self.list {
            List::Loading => ("Loading the downloads list…".to_owned(), None),
            List::Failed(f) => (
                "Couldn't load the downloads list.".to_owned(),
                Some((crate::features::mods::failure_badge(&f.message).to_owned(), Tone::Error)),
            ),
            List::Loaded(packs) if packs.is_empty() => ("Nothing to download yet.".to_owned(), None),
            List::Loaded(_) => (format!("{} to download.", plural(self.things().len(), "thing")), None),
        };
        let updates = self.updates().len();
        if !self.running.is_empty() {
            badge = Some((format!("{} downloading", self.running.len()), Tone::Accent));
        } else if updates > 0 {
            badge = Some((plural(updates, "new version"), Tone::Accent));
        } else {
            let now = now_secs();
            let new = self.things().iter().filter(|(_, t)| self.is_new(t, now)).count();
            if new > 0 {
                badge = Some((format!("{new} new"), Tone::Accent));
            }
        }
        Card {
            title: "Downloads".into(),
            status,
            badge,
            action: None,
        }
    }

    fn catalog_changed(&mut self, catalog: &Catalog, cx: &mut Cx) {
        self.owner.clone_from(&catalog.owner);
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
                        .all(|p| p.tree.is_ok() && offered.get(p.entry.id.as_str()) == Some(&p.entry.version.as_str()))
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
        self.packs()
            .iter()
            .filter_map(|pack| {
                let changed: Vec<&Thing> = self.changed(pack).collect();
                if changed.is_empty() {
                    return None;
                }
                let have = self.history.newest_version(&pack.entry.id, &pack.entry.name)?;
                let downloading = changed.iter().any(|t| self.busy(&t.key).is_some());
                Some(ContentUpdate {
                    feature_id: ID,
                    entry_id: pack.entry.id.clone(),
                    name: pack.entry.name.clone(),
                    installed_version: have.to_owned(),
                    available_version: pack.version.clone(),
                    download_bytes: Some(changed.iter().fold(0, |sum: u64, t| sum.saturating_add(t.size))),
                    summary: "Saved as a new copy; the files you have stay as they are".into(),
                    notes: pack.entry.notes.clone(),
                    action: "Download new version".into(),
                    problem: changed.iter().find_map(|t| self.failed.get(&t.key).cloned()),
                    busy: downloading.then(|| "Downloading…".to_owned()),
                })
            })
            .collect()
    }

    fn start_update(&mut self, entry_id: &str, cx: &mut Cx) -> bool {
        let Some(pack) = self.packs().iter().find(|p| p.entry.id == entry_id) else { return false };
        let keys: Vec<String> = self.changed(pack).filter(|t| self.busy(&t.key).is_none()).map(|t| t.key.clone()).collect();
        for key in &keys {
            self.start(cx, key);
        }
        // The page shows the progress (or why it couldn't start).
        !keys.is_empty()
    }

    fn poll(&mut self, cx: &mut Cx) {
        if let Some(rx) = &self.loader {
            match rx.try_recv() {
                Ok(result) => {
                    let quiet = std::mem::take(&mut self.quiet_load);
                    match result {
                        Ok(packs) if quiet => self.merge(packs),
                        Ok(packs) => {
                            self.list = List::Loaded(packs);
                            self.looked = None;
                        }
                        // The server may just be off: keep what's shown.
                        Err(_) if quiet => {}
                        Err(failed) => self.list = List::Failed(failed),
                    }
                    self.loader = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    let message = "Something unexpected went wrong. Please try again.".into();
                    self.list = List::Failed(Failed { message, asleep: false });
                    self.loader = None;
                }
            }
        }
        while let Ok(entry) = self.finished_rx.try_recv() {
            self.history.add(entry);
            self.looked = None;
        }
        for r in &self.running {
            match cx.tasks.get(r.task).map(|t| &t.state) {
                Some(TaskState::Ended(Ended::Failed(message))) => {
                    self.failed.insert(r.key.clone(), message.clone());
                }
                Some(TaskState::Ended(_)) => {
                    self.failed.remove(&r.key);
                }
                _ => {}
            }
        }
        self.running.retain(|r| cx.tasks.get(r.task).is_some_and(|t| t.running()));
        if self.looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
            self.look();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let mut action = None;
        if self.looked.is_none() {
            self.look();
        }
        self.saved_in = Self::destination(cx);
        self.draw(ui, cx, &mut action);
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}

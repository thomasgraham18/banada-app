//! The Minecraft feature: modpacks ("minecraft" packs in the catalog) played
//! through Prism Launcher. Each pack is one Prism instance, `Banada-<pack
//! id>`, in Prism's instances folder; Prism does the rest (Microsoft
//! sign-in, Java, Minecraft itself).
//!
//! What Banada touches: only the files of its own instances, through the
//! usual installer (receipts, backups, all-or-nothing). Prism's settings,
//! accounts and the player's other instances are never written; worlds,
//! screenshots and logs inside our instance are never part of a pack, so
//! updates leave them alone. Installing and removing wait until Prism is
//! closed, because Prism rewrites instance files while it's open.
//!
//! Installs, removals and getting Prism each run as a task
//! (`Tasks::spawn`); the list loads on a plain background thread.

mod prism;

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, HashMap},
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    catalog::{Catalog, CatalogEntry, Experience},
    detect::prism::{self as find_prism, Lookup, Prism},
    install::{self, InstallContext, Progress},
    manifest::Manifest,
    net::Server,
    minecraft::{self, MinecraftInfo, INSTANCE_LOCATION},
    paths::{Places, System},
    prism_setup,
    receipt::{self, ReceiptState},
    uninstall, Error,
};
use banada_ui::{self as kit, human_size, plural, space, text_strong, Tone};
use eframe::egui::{self, RichText};

use crate::{
    features::{is_newer, mods::worker::Changes, Card, ContentUpdate, Cx, Feature},
    services::tasks::{Ended, Reporter, TaskId, TaskState},
};

const ID: &str = "minecraft";
/// `Running::pack` of the "get Prism" task.
const PRISM_TASK: &str = "";

/// What's on this PC for one pack.
#[derive(Clone, Debug, PartialEq)]
enum Installed {
    No,
    /// The version installed; `complete` false = an install was cut short.
    Yes { version: String, complete: bool },
    /// The install record can't be read.
    Damaged,
}

/// One pack on the page.
struct Pack {
    entry: CatalogEntry,
    /// The version the server has now.
    version: String,
    /// From the pack's manifest, or why it can't be used.
    info: Result<MinecraftInfo, String>,
    installed: Installed,
    /// What updating would change, when an older version is installed.
    changes: Option<Changes>,
}

impl Pack {
    fn folder(&self) -> String {
        minecraft::instance_folder_name(&self.entry.id)
    }

    fn update_available(&self) -> bool {
        matches!(&self.installed, Installed::Yes { version, .. } if self.info.is_ok() && is_newer(&self.version, version))
    }
}

enum List {
    Loading,
    Failed(String),
    Loaded(Vec<Pack>),
}

/// What a background load found.
struct Loaded {
    prism: Option<Prism>,
    packs: Result<Vec<Pack>, String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Install,
    Remove,
    GetPrism,
}

/// A task that is (or just was) running.
struct Running {
    task: TaskId,
    /// The pack's id (`PRISM_TASK` for getting Prism).
    pack: String,
    job: Job,
}

/// What the player did this frame (handled after drawing).
enum Action {
    Refresh,
    LocatePrism,
    ForgetPrism,
    GetPrism,
    Install(usize),
    Remove(usize),
    /// Second press: remove for real.
    ConfirmRemove(usize),
    CancelRemove,
    Launch(usize),
    OpenFolder(usize),
    Cancel(TaskId),
    /// In the update's settings list: tick or untick "use the pack's version".
    TickSetting(usize, bool),
    /// All of them at once.
    TickAllSettings(bool),
    /// Update with the choices made.
    UpdateChosen,
    CancelUpdate,
}

/// Settings files the player changed, for them to choose from before an
/// update: (path, use the pack's version).
struct Choice {
    pack: String,
    files: Vec<(String, bool)>,
}

/// The settings check before an update, running in the background.
struct Checking {
    pack: String,
    rx: Receiver<Result<Vec<String>, String>>,
}

pub struct Minecraft {
    list: List,
    prism: Option<Prism>,
    /// Prism has been looked for at least once.
    looked: bool,
    loader: Option<Receiver<Loaded>>,
    quiet_load: bool,
    running: Vec<Running>,
    /// Why the last try failed, by pack id (`PRISM_TASK` for Prism).
    failed: HashMap<String, String>,
    /// How the last try went, by pack id, until the next one.
    done: HashMap<String, String>,
    /// The pack whose Remove was pressed once (waiting for "Yes, remove").
    confirm_remove: Option<String>,
    checking: Option<Checking>,
    /// An update waiting for the player to choose which settings to keep.
    choice: Option<Choice>,
    message: Option<String>,
}

impl Minecraft {
    pub fn new(cx: &mut Cx) -> Self {
        let mut me = Minecraft {
            list: List::Loading,
            prism: None,
            looked: false,
            loader: None,
            quiet_load: false,
            running: Vec::new(),
            failed: HashMap::new(),
            done: HashMap::new(),
            confirm_remove: None,
            checking: None,
            choice: None,
            message: None,
        };
        me.load(cx, false);
        me
    }

    fn load(&mut self, cx: &Cx, quiet: bool) {
        if self.loader.is_some() {
            return;
        }
        if !quiet {
            self.list = List::Loading;
        }
        self.quiet_load = quiet;
        let located = cx.settings.get().prism_exe.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = cx.egui.clone();
        thread::spawn(move || {
            let prism = find_prism::find(&Lookup::real(), located.as_deref());
            let _ = tx.send(Loaded { prism, packs: load_packs() });
            ctx.request_repaint();
        });
        self.loader = Some(rx);
    }

    fn busy(&self, pack: &str) -> Option<Job> {
        if self.checking.as_ref().is_some_and(|c| c.pack == pack) {
            return Some(Job::Install);
        }
        self.running.iter().find(|r| r.pack == pack).map(|r| r.job)
    }

    /// Update a pack: first look for settings the player changed. If there
    /// are any, they choose which to keep (`choice`); otherwise the update
    /// starts straight away. Returns whether anything started.
    fn start_update_check(&mut self, cx: &mut Cx, i: usize) -> bool {
        let Some(pack) = self.pack(i) else { return false };
        if self.busy(&pack.entry.id).is_some() || self.checking.is_some() {
            return false;
        }
        let Some(prism) = self.prism.clone() else {
            self.message = Some("Get Prism Launcher first: Minecraft packs are played through it.".into());
            return false;
        };
        let entry = pack.entry.clone();
        let id = entry.id.clone();
        self.failed.remove(&id);
        self.done.remove(&id);
        self.choice = None;
        let (tx, rx) = mpsc::channel();
        let ctx = cx.egui.clone();
        thread::spawn(move || {
            let result = prepare(&entry, &prism)
                .map(|p| minecraft::changed_settings(&p.manifest, p.previous.as_ref(), &p.places))
                .map_err(|stop| match stop {
                    Stop::Say(message) => message,
                    Stop::Failed(e) => {
                        crate::services::log::error(format!("minecraft: checking settings: {e:?}"));
                        e.user_message()
                    }
                });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.checking = Some(Checking { pack: id, rx });
        true
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        match &self.list {
            List::Loaded(packs) => packs.iter().position(|p| p.entry.id == id),
            _ => None,
        }
    }

    fn pack(&self, i: usize) -> Option<&Pack> {
        match &self.list {
            List::Loaded(packs) => packs.get(i),
            _ => None,
        }
    }

    /// Start installing or updating a pack, leaving the player's own version
    /// of the settings in `keep`. Returns whether it started.
    fn start_install(&mut self, cx: &mut Cx, i: usize, keep: BTreeSet<String>) -> bool {
        let Some(pack) = self.pack(i) else { return false };
        if self.busy(&pack.entry.id).is_some() {
            return false;
        }
        let Some(prism) = self.prism.clone() else {
            self.message = Some("Get Prism Launcher first: Minecraft packs are played through it.".into());
            return false;
        };
        let entry = pack.entry.clone();
        let id = entry.id.clone();
        let verb = if matches!(pack.installed, Installed::Yes { .. }) { "Updating" } else { "Installing" };
        self.failed.remove(&id);
        self.done.remove(&id);
        self.message = None;
        let task = cx.tasks.spawn(format!("{verb} {}", entry.name), move |r| {
            ended(install_pack(&entry, &prism, &keep, r), "minecraft: install")
        });
        self.running.push(Running { task, pack: id, job: Job::Install });
        true
    }

    /// A pack is being installed, updated or removed right now (Prism
    /// mustn't be started on a half-written instance).
    fn changing_files(&self) -> bool {
        self.running.iter().any(|r| r.job != Job::GetPrism)
    }

    fn start_remove(&mut self, cx: &mut Cx, i: usize) {
        let Some(pack) = self.pack(i) else { return };
        if self.busy(&pack.entry.id).is_some() {
            return;
        }
        let id = pack.entry.id.clone();
        let name = pack.entry.name.clone();
        self.failed.remove(&id);
        self.done.remove(&id);
        let pack_id = id.clone();
        let task = cx.tasks.spawn(format!("Removing {name}"), move |_| {
            ended(remove_pack(&pack_id), "minecraft: remove")
        });
        self.running.push(Running { task, pack: id, job: Job::Remove });
    }

    fn start_get_prism(&mut self, cx: &mut Cx) {
        if self.busy(PRISM_TASK).is_some() {
            return;
        }
        self.failed.remove(PRISM_TASK);
        self.done.remove(PRISM_TASK);
        let task = cx.tasks.spawn("Getting Prism Launcher", move |r| ended(get_prism(r), "minecraft: get Prism"));
        self.running.push(Running {
            task,
            pack: PRISM_TASK.into(),
            job: Job::GetPrism,
        });
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        match action {
            Action::Refresh => self.load(cx, false),
            Action::LocatePrism => {
                let mut dialog = rfd::FileDialog::new()
                    .set_title("Find Prism Launcher (prismlauncher.exe)")
                    .add_filter("Prism Launcher", &["exe"]);
                if let Some(dir) = self.prism.as_ref().and_then(|p| p.exe.parent()) {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(exe) = dialog.pick_file() {
                    if find_prism::is_prism_exe(&exe) {
                        cx.settings.update(|s| s.prism_exe = Some(exe));
                        self.message = None;
                        self.load(cx, true);
                    } else {
                        self.message = Some("That isn't Prism Launcher. Pick the file called prismlauncher.exe.".into());
                    }
                }
            }
            Action::ForgetPrism => {
                cx.settings.update(|s| s.prism_exe = None);
                self.load(cx, true);
            }
            Action::GetPrism => self.start_get_prism(cx),
            Action::Install(i) => {
                if matches!(self.pack(i).map(|p| &p.installed), Some(Installed::Yes { .. })) {
                    self.start_update_check(cx, i);
                } else {
                    self.start_install(cx, i, BTreeSet::new());
                }
            }
            Action::TickSetting(n, on) => {
                if let Some(file) = self.choice.as_mut().and_then(|c| c.files.get_mut(n)) {
                    file.1 = on;
                }
            }
            Action::TickAllSettings(on) => {
                for file in self.choice.iter_mut().flat_map(|c| c.files.iter_mut()) {
                    file.1 = on;
                }
            }
            Action::UpdateChosen => {
                if let Some(choice) = self.choice.take() {
                    let keep = choice.files.into_iter().filter(|(_, replace)| !replace).map(|(path, _)| path).collect();
                    if let Some(i) = self.index_of(&choice.pack) {
                        self.start_install(cx, i, keep);
                    }
                }
            }
            Action::CancelUpdate => self.choice = None,
            Action::Remove(i) => self.confirm_remove = self.pack(i).map(|p| p.entry.id.clone()),
            Action::CancelRemove => self.confirm_remove = None,
            Action::ConfirmRemove(i) => {
                self.confirm_remove = None;
                self.start_remove(cx, i);
            }
            Action::Launch(i) => {
                if self.changing_files() {
                    return;
                }
                let (Some(pack), Some(prism)) = (self.pack(i), &self.prism) else { return };
                let server = pack.info.as_ref().ok().and_then(|info| info.server.clone());
                let id = pack.entry.id.clone();
                match prism::launch(&prism.exe, &pack.folder(), server.as_deref()) {
                    Ok(()) => {
                        self.failed.remove(&id);
                        self.done.insert(id, "Prism Launcher is starting the game.".into());
                    }
                    Err(e) => {
                        crate::services::log::error(format!("minecraft: launching {}: {e}", prism.exe.display()));
                        self.failed.insert(
                            id,
                            "Couldn't start Prism Launcher. Check it still opens on its own, or press Locate Prism.".into(),
                        );
                    }
                }
            }
            Action::OpenFolder(i) => {
                let (Some(pack), Some(prism)) = (self.pack(i), &self.prism) else { return };
                let dir = prism.instances_dir().join(pack.folder());
                if dir.is_dir() {
                    crate::services::open_folder(&dir);
                } else {
                    self.message = Some("This pack's instance folder isn't there any more.".into());
                }
            }
            Action::Cancel(task) => cx.tasks.cancel(task),
        }
    }

    /// Take in a background re-load. A pack whose manifest couldn't be
    /// fetched this time keeps what was shown.
    fn merge(&mut self, packs: Vec<Pack>) {
        let old = match std::mem::replace(&mut self.list, List::Loading) {
            List::Loaded(packs) => packs,
            _ => Vec::new(),
        };
        let mut packs = crate::features::merge_fresh(old, packs, |p| p.entry.id.as_str(), |p| p.info.is_ok(), |_, _| {});
        // What's on this PC was just read again: that's always the fresh one.
        for p in &mut packs {
            if let Ok(dir) = crate::services::dirs::data_dir() {
                p.installed = installed(&dir, &p.entry.id);
            }
        }
        self.list = List::Loaded(packs);
    }
}

// ---------------------------------------------------------------- Loading ---

/// The catalog's Minecraft packs, with what's installed of each.
fn load_packs() -> Result<Vec<Pack>, String> {
    let result = (|| -> Result<Vec<Pack>, Error> {
        let server = crate::services::server()?;
        let catalog = server.fetch_catalog()?;
        let data_dir = crate::services::dirs::data_dir().ok();
        let entries: Vec<CatalogEntry> = catalog.of(&Experience::Minecraft).cloned().collect();
        Ok(entries
            .into_iter()
            .map(|entry| {
                let installed = data_dir.as_deref().map_or(Installed::No, |d| installed(d, &entry.id));
                let previous = data_dir.as_deref().and_then(|d| receipt::load(d, &entry.id).ok().flatten());
                let (version, info, changes) = match server.fetch_manifest_for(&entry) {
                    Ok((m, _)) => {
                        let checked = if m.id != entry.id {
                            Err("This pack doesn't match the catalog. Please tell the person who runs the server.".to_owned())
                        } else {
                            minecraft::check_manifest(&m).map_err(|e| {
                                crate::services::log::error(format!("minecraft: {}: {e}", entry.id));
                                "This pack can't be used. Please tell the person who runs the server.".to_owned()
                            })
                        };
                        let info = checked.map(|()| m.minecraft.clone().unwrap_or_default());
                        let changes = previous
                            .as_ref()
                            .filter(|r| r.version != m.version)
                            .map(|r| crate::features::mods::worker::changes(r, &m));
                        (m.version.clone(), info, changes)
                    }
                    Err(e) => {
                        crate::services::log::error(format!("minecraft: {}: {e}", entry.id));
                        (entry.version.clone(), Err(e.user_message()), None)
                    }
                };
                Pack { entry, version, info, installed, changes }
            })
            .collect())
    })();
    result.map_err(|e| {
        crate::services::log::error(format!("minecraft: loading the list: {e}"));
        e.user_message()
    })
}

fn installed(data_dir: &std::path::Path, id: &str) -> Installed {
    match receipt::load(data_dir, id) {
        Ok(Some(r)) => Installed::Yes {
            version: r.version,
            complete: r.state == ReceiptState::Complete,
        },
        Ok(None) => Installed::No,
        Err(Error::Receipt(_)) => Installed::Damaged,
        Err(_) => Installed::No,
    }
}

// ------------------------------------------------------------------ Tasks ---

/// Why a task stopped before doing anything, or the error it hit.
enum Stop {
    /// A sentence for the player (nothing was changed).
    Say(String),
    Failed(Error),
}

impl From<Error> for Stop {
    fn from(e: Error) -> Self {
        Stop::Failed(e)
    }
}

fn ended(result: Result<String, Stop>, what: &str) -> Ended {
    match result {
        Ok(message) => Ended::Finished(message),
        Err(Stop::Say(message)) => Ended::Failed(message),
        Err(Stop::Failed(Error::Cancelled)) => Ended::Cancelled(Error::Cancelled.user_message()),
        Err(Stop::Failed(e)) => {
            crate::services::log::error(format!("{what}: {e:?}"));
            Ended::Failed(e.user_message())
        }
    }
}

const CLOSE_PRISM: &str = "Close Prism Launcher first (it changes instance files while it's open), then try again.";
const GAME_OPEN: &str = "Minecraft or Prism Launcher is still using this pack's files. Close the game and Prism, then try again.";

/// Install or update a pack's instance.
/// What installing or checking a pack needs, fetched and checked.
struct Prepared {
    data_dir: PathBuf,
    server: Server,
    manifest: Manifest,
    manifest_hash: banada_core::manifest::Sha256,
    previous: Option<receipt::Receipt>,
    places: Places,
}

/// Fetch and check a pack's manifest, and work out where its instance goes.
fn prepare(entry: &CatalogEntry, prism: &Prism) -> Result<Prepared, Stop> {
    let data_dir = crate::services::dirs::data_dir()?;
    let server = crate::services::server()?;
    let (manifest, manifest_hash) = server.fetch_manifest_for(entry)?;
    if manifest.id != entry.id {
        return Err(Stop::Say("This pack doesn't match the catalog. Please tell the person who runs the server.".into()));
    }
    minecraft::check_manifest(&manifest)?;
    let instances = prism.instances_dir();
    if !instances.is_dir() {
        // A fresh Prism that hasn't made its instances folder yet.
        std::fs::create_dir_all(&instances).map_err(|e| Error::io(&instances, e))?;
    }
    let previous = receipt::load(&data_dir, &manifest.id)?;
    let folder = instances.join(minecraft::instance_folder_name(&manifest.id));
    // Prism's instances folder moved (its settings changed, or another copy
    // of Prism was picked): installing in the new place would leave the
    // player's worlds behind in the old one, so ask them to move it.
    if let Some(old) = previous.as_ref().and_then(|r| r.location(INSTANCE_LOCATION)) {
        if old.is_dir() && !banada_core::paths::same_path(old, &folder) {
            return Err(Stop::Say(format!(
                "This pack's instance is in {}, but Prism Launcher now keeps instances in {}. Move the {} folder \
                 there (with Prism closed), or switch Prism back, then try again.",
                old.display(),
                instances.display(),
                minecraft::instance_folder_name(&manifest.id)
            )));
        }
    }
    let chosen = BTreeMap::from([(INSTANCE_LOCATION.to_owned(), instances)]);
    let places = Places::for_manifest(&manifest, &System::real(), &chosen)?;
    Ok(Prepared { data_dir, server, manifest, manifest_hash, previous, places })
}

/// Install or update a pack's instance. Settings in `keep` stay the
/// player's own (the pack's version of them isn't installed).
fn install_pack(entry: &CatalogEntry, prism: &Prism, keep: &BTreeSet<String>, r: &Reporter) -> Result<String, Stop> {
    r.progress(None, "Getting the pack's file list");
    let Prepared { data_dir, server, manifest, manifest_hash, previous, places } = prepare(entry, prism)?;
    if prism::running() == Some(true) {
        return Err(Stop::Say(CLOSE_PRISM.into()));
    }
    let manifest = minecraft::keeping(&manifest, keep);
    // Minecraft keeps mod jars open while it runs, even after Prism itself
    // has closed: a file in use can't be replaced, so stop before starting.
    let mut touched: Vec<PathBuf> = manifest.files.iter().filter_map(|f| places.resolve(&f.location, &f.path).ok()).collect();
    if let Some(prev) = &previous {
        let old = prev.places();
        touched.extend(prev.files.iter().filter_map(|f| old.resolve(&f.location, &f.path).ok()));
    }
    if prism::first_in_use(&touched).is_some() {
        return Err(Stop::Say(GAME_OPEN.into()));
    }

    let backed_up = Cell::new(0usize);
    let last = Cell::new(Instant::now() - Duration::from_secs(1));
    let on_progress = |p: Progress| {
        let (fraction, status) = match &p {
            Progress::BackedUp { .. } => {
                backed_up.set(backed_up.get() + 1);
                return;
            }
            Progress::Downloading { done, total, file, reusing } => {
                if done < total && last.get().elapsed() < Duration::from_millis(100) {
                    return;
                }
                let verb = if *reusing { "Copying" } else { "Downloading" };
                (0.8 * share(*done, *total), format!("{verb} {file}"))
            }
            Progress::Verifying { done, total, .. } => (0.8 + 0.05 * share(*done as u64, *total as u64), "Checking files".into()),
            Progress::Extracting { done, total, .. } => (0.85 + 0.05 * share(*done as u64, *total as u64), "Preparing".into()),
            Progress::Copying { done, total, .. } => (0.9 + 0.1 * share(*done as u64, *total as u64), "Installing".into()),
        };
        last.set(Instant::now());
        r.progress(Some(fraction), status);
    };
    let ctx = InstallContext {
        places: &places,
        data_dir: &data_dir,
        blobs: &server,
        cancel: r.cancel_flag(),
        on_progress: &on_progress,
    };
    let receipt = install::install(&ctx, &manifest, manifest_hash, previous)?;
    let mut message = format!("{} {} is ready to play.", entry.name, receipt.version);
    if backed_up.get() > 0 {
        message.push_str(&format!(
            " {} changed since the last install (by you or by the game) now {} the pack's version; Banada kept the \
             old copies and puts them back if you remove the pack.",
            plural(backed_up.get(), "file"),
            if backed_up.get() == 1 { "has" } else { "have" }
        ));
    }
    Ok(message)
}

fn share(done: u64, total: u64) -> f32 {
    if total == 0 {
        1.0
    } else {
        (done as f64 / total as f64) as f32
    }
}

/// Remove a pack's instance: the pack's own files only. Worlds and anything
/// else the player added stay, and so does the folder if they're in it.
fn remove_pack(id: &str) -> Result<String, Stop> {
    let data_dir = crate::services::dirs::data_dir()?;
    let Some(receipt) = receipt::load(&data_dir, id)? else {
        return Ok("This pack isn't installed.".into());
    };
    if prism::running() == Some(true) {
        return Err(Stop::Say(CLOSE_PRISM.into()));
    }
    let places = receipt.places();
    let files: Vec<PathBuf> = receipt.files.iter().filter_map(|f| places.resolve(&f.location, &f.path).ok()).collect();
    if prism::first_in_use(&files).is_some() {
        return Err(Stop::Say(GAME_OPEN.into()));
    }
    // The folder comes from the install record, never the manifest.
    let folder = receipt.location(INSTANCE_LOCATION).map(PathBuf::from);
    let report = uninstall::uninstall(&data_dir, &receipt)?;
    // The instance folder itself goes too, but only if nothing of the
    // player's is left in it (Prism's own two files don't count).
    let emptied = folder.as_deref().is_some_and(|dir| {
        dir.file_name().and_then(|n| n.to_str()) == Some(minecraft::instance_folder_name(id).as_str())
            && prism::remove_if_only_prism_files(dir)
    });
    let mut message = String::from("Pack removed.");
    if !emptied && folder.as_deref().is_some_and(|d| d.is_dir()) {
        message.push_str(
            " Prism Launcher still lists its instance, with your worlds and settings in it; delete it in Prism if you \
             don't need them.",
        );
    }
    if !report.kept_modified.is_empty() {
        message.push_str(&format!(
            " {} changed since installing (by you or by the game) were left alone.",
            plural(report.kept_modified.len(), "file")
        ));
    }
    if !report.folder_missing.is_empty() {
        message.push_str(" Its instance folder is gone or can't be reached right now, so nothing in it was touched.");
    }
    Ok(message)
}

/// Download Prism's official installer (checked against the SHA-256 its
/// release lists) and run it.
fn get_prism(r: &Reporter) -> Result<String, Stop> {
    r.progress(None, "Finding the latest Prism Launcher");
    let asset = prism_setup::latest()?;
    let dir = prism::setup_dir(&crate::services::dirs::data_dir()?);
    let total = asset.size;
    let last = Cell::new(Instant::now() - Duration::from_secs(1));
    let mut on_bytes = |done: u64| {
        if last.get().elapsed() >= Duration::from_millis(100) {
            last.set(Instant::now());
            r.progress(
                Some(share(done, total)),
                format!("Downloading Prism Launcher {} ({} of {})", asset.version, human_size(done), human_size(total)),
            );
        }
    };
    let setup = prism_setup::download(&asset, &dir, r.cancel_flag(), &mut on_bytes)?;
    r.progress(None, "Waiting for Prism Launcher's installer to finish");
    let status = prism::run_installer(&setup);
    let _ = std::fs::remove_file(&setup);
    let _ = std::fs::remove_dir(&dir);
    match status {
        Ok(s) if s.success() => Ok(format!("Prism Launcher {} is installed.", asset.version)),
        Ok(_) => Err(Stop::Say("Prism Launcher's installer closed before it finished. Nothing else was changed.".into())),
        // ERROR_ELEVATION_REQUIRED: Banada never starts anything as administrator.
        Err(e) if e.raw_os_error() == Some(740) => Err(Stop::Say(
            "Prism Launcher's installer wants administrator rights, which Banada doesn't ask for. Install it from \
             prismlauncher.org instead, then press Refresh."
                .into(),
        )),
        Err(e) => {
            crate::services::log::error(format!("minecraft: running {}: {e}", setup.display()));
            Err(Stop::Say("Couldn't start Prism Launcher's installer. You can install it from prismlauncher.org instead.".into()))
        }
    }
}

// ---------------------------------------------------------------- Feature ---

impl Feature for Minecraft {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &str {
        "Minecraft"
    }

    fn icon(&self) -> banada_ui::Icon {
        banada_ui::Icon::Cube
    }

    fn card(&self) -> Card {
        let (status, mut badge) = match &self.list {
            List::Loading => ("Loading the Minecraft packs…".to_owned(), None),
            List::Failed(m) => (
                "Couldn't load the Minecraft packs.".to_owned(),
                Some((crate::features::mods::failure_badge(m).to_owned(), Tone::Error)),
            ),
            List::Loaded(packs) if packs.is_empty() => ("No Minecraft packs yet.".to_owned(), None),
            List::Loaded(packs) => {
                let have = packs.iter().filter(|p| matches!(p.installed, Installed::Yes { .. })).count();
                if have == 0 {
                    (format!("{} to play.", plural(packs.len(), "pack")), None)
                } else {
                    (format!("{have} of {} installed.", plural(packs.len(), "pack")), None)
                }
            }
        };
        let updates = self.updates().len();
        if !self.running.is_empty() {
            badge = Some(("Working…".to_owned(), Tone::Accent));
        } else if updates > 0 {
            badge = Some((plural(updates, "update"), Tone::Accent));
        } else if self.looked && self.prism.is_none() && matches!(&self.list, List::Loaded(p) if !p.is_empty()) {
            badge = Some(("Needs Prism".to_owned(), Tone::Warn));
        }
        Card {
            title: "Minecraft".into(),
            status,
            badge,
            action: None,
        }
    }

    fn catalog_changed(&mut self, catalog: &Catalog, cx: &mut Cx) {
        let offered: BTreeMap<&str, &str> = catalog
            .of(&Experience::Minecraft)
            .map(|e| (e.id.as_str(), e.version.as_str()))
            .collect();
        let same = match &self.list {
            List::Loaded(packs) => {
                packs.len() == offered.len()
                    && packs
                        .iter()
                        .all(|p| p.info.is_ok() && offered.get(p.entry.id.as_str()) == Some(&p.entry.version.as_str()))
            }
            List::Loading => true,
            List::Failed(_) => false,
        };
        if !same {
            self.load(cx, true);
        }
    }

    fn updates(&self) -> Vec<ContentUpdate> {
        let List::Loaded(packs) = &self.list else {
            return Vec::new();
        };
        packs
            .iter()
            .filter(|p| p.update_available())
            .map(|pack| {
                let Installed::Yes { version, .. } = &pack.installed else { unreachable!() };
                let busy = self.busy(&pack.entry.id).map(|job| match job {
                    Job::Remove => "Removing…".to_owned(),
                    _ => "Updating…".to_owned(),
                });
                ContentUpdate {
                    feature_id: ID,
                    entry_id: pack.entry.id.clone(),
                    name: pack.entry.name.clone(),
                    installed_version: version.clone(),
                    available_version: pack.version.clone(),
                    download_bytes: pack.changes.as_ref().map(|c| c.bytes),
                    summary: pack.changes.as_ref().map(Changes::summary).unwrap_or_default(),
                    action: "Update".into(),
                    problem: self.failed.get(&pack.entry.id).cloned(),
                    busy,
                }
            })
            .collect()
    }

    fn start_update(&mut self, entry_id: &str, cx: &mut Cx) -> bool {
        let List::Loaded(packs) = &self.list else { return false };
        let Some(i) = packs.iter().position(|p| p.entry.id == entry_id) else { return false };
        // Opens the page only if it started; the page shows the settings
        // choice, if any, then the progress.
        self.start_update_check(cx, i)
    }

    fn poll(&mut self, cx: &mut Cx) {
        if let Some(checking) = &self.checking {
            let result = match checking.rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("Something unexpected went wrong. Please try again.".into())),
            };
            if let Some(result) = result {
                let pack = self.checking.take().map(|c| c.pack).unwrap_or_default();
                match result {
                    Ok(changed) if changed.is_empty() => {
                        if let Some(i) = self.index_of(&pack) {
                            self.start_install(cx, i, BTreeSet::new());
                        }
                    }
                    Ok(changed) => {
                        // The pack's version is ticked: the player unticks what they keep.
                        let files = changed.into_iter().map(|path| (path, true)).collect();
                        self.choice = Some(Choice { pack, files });
                    }
                    Err(message) => {
                        self.failed.insert(pack, message);
                    }
                }
            }
        }
        if let Some(rx) = &self.loader {
            match rx.try_recv() {
                Ok(loaded) => {
                    self.loader = None;
                    self.looked = true;
                    self.prism = loaded.prism;
                    let quiet = std::mem::take(&mut self.quiet_load);
                    match loaded.packs {
                        Ok(packs) if quiet => self.merge(packs),
                        Ok(packs) => self.list = List::Loaded(packs),
                        // The server may just be off: keep what's shown.
                        Err(_) if quiet && matches!(self.list, List::Loaded(_)) => {}
                        Err(message) => self.list = List::Failed(message),
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.loader = None;
                    self.list = List::Failed("Something unexpected went wrong. Please try again.".into());
                }
            }
        }
        let mut reload = false;
        for r in &self.running {
            match cx.tasks.get(r.task).map(|t| &t.state) {
                Some(TaskState::Ended(Ended::Failed(message))) => {
                    self.failed.insert(r.pack.clone(), message.clone());
                    reload = true;
                }
                Some(TaskState::Ended(Ended::Finished(message) | Ended::Cancelled(message))) => {
                    self.failed.remove(&r.pack);
                    self.done.insert(r.pack.clone(), message.clone());
                    reload = true;
                }
                Some(TaskState::Running) => {}
                None => reload = true,
            }
        }
        self.running.retain(|r| cx.tasks.get(r.task).is_some_and(|t| t.running()));
        if reload {
            // Read what's installed (and whether Prism is there) again.
            self.load(cx, true);
        }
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

impl Minecraft {
    fn draw(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let subtitle = "Modpacks played through Prism Launcher. Each pack gets its own Prism instance; \
                        your other instances are never touched.";
        if kit::page_header(ui, "Minecraft", Some(subtitle), |ui| {
            kit::secondary_button(ui, "Refresh", self.loader.is_none())
        }) {
            *action = Some(Action::Refresh);
        }
        self.draw_prism(ui, cx, action);
        if let Some(message) = &self.message {
            ui.add_space(space::S);
            ui.label(RichText::new(message).color(kit::WARN));
        }
        ui.add_space(space::XL);

        kit::section_label(ui, "Packs");
        ui.add_space(space::S);
        match &self.list {
            List::Loading => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Loading…").color(kit::MUTED));
                });
            }
            List::Failed(message) => {
                ui.label(RichText::new(message).color(kit::ERROR));
            }
            List::Loaded(packs) if packs.is_empty() => {
                ui.label(RichText::new("No Minecraft packs yet.").color(kit::MUTED));
            }
            List::Loaded(packs) => {
                for (i, pack) in packs.iter().enumerate() {
                    self.draw_pack(ui, cx, i, pack, action);
                    ui.add_space(space::S);
                }
            }
        }
    }

    fn draw_prism(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let getting = self.running.iter().find(|r| r.job == Job::GetPrism);
        kit::card(ui, |ui| {
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new("Prism Launcher").font(text_strong(14.0)).color(kit::TEXT));
                    match (&self.prism, self.looked) {
                        (_, false) => {
                            ui.label(RichText::new("Looking for it…").color(kit::MUTED));
                        }
                        (Some(prism), true) => {
                            let version = prism.version.as_deref().map(|v| format!("Version {v} · ")).unwrap_or_default();
                            let kind = if prism.portable { "portable copy" } else { "installed" };
                            ui.label(RichText::new(format!("{version}{kind}")).color(kit::TEXT_BODY));
                            ui.label(RichText::new(prism.exe.display().to_string()).font(kit::mono(12.0)).color(kit::MUTED));
                            if prism.tested() == Some(false) {
                                ui.label(
                                    RichText::new("Banada wasn't tested with this version of Prism. It should still work; if it doesn't, update Prism.")
                                        .color(kit::WARN),
                                );
                            }
                        }
                        (None, true) => {
                            ui.label(
                                RichText::new("Not found on this PC. Minecraft packs are played through it: get it here, or point Banada at your copy.")
                                    .color(kit::TEXT_BODY),
                            );
                        }
                    }
                },
                |ui| {
                    // Right to left: the first button added is the rightmost.
                    let mut pressed = None;
                    if self.looked && self.prism.is_none() && kit::primary_button(ui, "Get Prism Launcher", getting.is_none()) {
                        pressed = Some(Action::GetPrism);
                    }
                    if kit::secondary_button(ui, "Locate Prism", true) {
                        pressed = Some(Action::LocatePrism);
                    }
                    if cx.settings.get().prism_exe.is_some() && kit::link(ui, "Find it by itself", kit::ACCENT, true) {
                        pressed = Some(Action::ForgetPrism);
                    }
                    pressed
                },
            );
            if pressed.is_some() {
                *action = pressed;
            }
            if let Some(running) = getting {
                self.draw_task(ui, cx, running.task, action);
            }
            if let Some(problem) = self.failed.get(PRISM_TASK) {
                ui.label(RichText::new(problem).color(kit::ERROR));
            } else if let Some(done) = self.done.get(PRISM_TASK) {
                ui.label(RichText::new(done).color(kit::OK));
            }
        });
    }

    fn draw_task(&self, ui: &mut egui::Ui, cx: &Cx, task: TaskId, action: &mut Option<Action>) {
        let Some(task) = cx.tasks.get(task) else { return };
        ui.add_space(space::S);
        let ((), cancel) = kit::split_row(
            ui,
            |ui| {
                ui.label(RichText::new(&task.status).color(kit::TEXT_BODY));
            },
            |ui| {
                let cancel = task.cancellable && kit::small_button(ui, "Cancel", true);
                if let Some(f) = task.fraction {
                    ui.label(RichText::new(format!("{:.0}%", f * 100.0)).font(kit::mono(12.0)).color(kit::MUTED));
                }
                cancel
            },
        );
        if cancel {
            *action = Some(Action::Cancel(task.id));
        }
        match task.fraction {
            Some(f) => {
                kit::progress_bar_live(ui, f, ui.available_width());
            }
            None => {
                ui.spinner();
            }
        }
    }

    fn draw_pack(&self, ui: &mut egui::Ui, cx: &Cx, i: usize, pack: &Pack, action: &mut Option<Action>) {
        let busy = self.running.iter().find(|r| r.pack == pack.entry.id);
        let have_prism = self.prism.is_some();
        kit::card(ui, |ui| {
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&pack.entry.name).font(text_strong(17.0)).color(kit::TEXT));
                        if !pack.version.is_empty() {
                            kit::badge(ui, &format!("v{}", pack.version), Tone::Neutral);
                        }
                        match &pack.installed {
                            Installed::Yes { complete: false, .. } => {
                                kit::badge(ui, "Install didn't finish", Tone::Warn);
                            }
                            Installed::Damaged => {
                                kit::badge(ui, "Install record damaged", Tone::Error);
                            }
                            _ if pack.update_available() => {
                                kit::badge(ui, "Update available", Tone::Accent);
                            }
                            Installed::Yes { .. } => {
                                kit::badge(ui, "Installed", Tone::Ok);
                            }
                            Installed::No => {}
                        }
                    });
                    if !pack.entry.description.is_empty() {
                        ui.label(RichText::new(&pack.entry.description).color(kit::TEXT_BODY));
                    }
                    match &pack.info {
                        Ok(info) => {
                            let mut line = info.summary();
                            if let Some(server) = &info.server {
                                line.push_str(&format!(" · joins {server}"));
                            }
                            ui.label(RichText::new(line).color(kit::MUTED));
                        }
                        Err(message) => {
                            ui.label(RichText::new(message).color(kit::ERROR));
                        }
                    }
                },
                |ui| {
                    let mut pressed = None;
                    let free = busy.is_none() && have_prism && pack.info.is_ok();
                    // Never while a pack's files are being changed.
                    let can_launch = free && !self.changing_files();
                    match &pack.installed {
                        Installed::Yes { complete: true, .. } if !pack.update_available() => {
                            if kit::primary_button(ui, "Launch", can_launch) {
                                pressed = Some(Action::Launch(i));
                            }
                        }
                        Installed::Yes { complete: true, .. } => {
                            if kit::primary_button(ui, "Update", free) {
                                pressed = Some(Action::Install(i));
                            }
                            if kit::secondary_button(ui, "Launch", can_launch) {
                                pressed = Some(Action::Launch(i));
                            }
                        }
                        Installed::No => {
                            if kit::primary_button(ui, "Install", free) {
                                pressed = Some(Action::Install(i));
                            }
                        }
                        // Finishing a cut-short install, or replacing a damaged record.
                        _ => {
                            if kit::primary_button(ui, "Install again", free) {
                                pressed = Some(Action::Install(i));
                            }
                        }
                    }
                    pressed
                },
            );
            if pressed.is_some() {
                *action = pressed;
            }
            match &pack.installed {
                Installed::Yes { version, .. } if pack.update_available() => {
                    let what = pack.changes.as_ref().map(|c| format!(" ({}, {})", c.summary(), human_size(c.bytes))).unwrap_or_default();
                    ui.label(
                        RichText::new(format!(
                            "You have {version}; {} is out{what}. Your worlds and anything you added stay; files from the pack you changed are backed up and replaced.",
                            pack.version
                        ))
                        .color(kit::ACCENT),
                    );
                }
                Installed::Damaged => {
                    ui.label(
                        RichText::new("Banada's record of this install can't be read. Installing again puts things right.")
                            .color(kit::TEXT_BODY),
                    );
                }
                _ => {}
            }
            if !have_prism && self.looked {
                ui.label(RichText::new("Needs Prism Launcher (see above).").color(kit::MUTED));
            }
            if let Some(running) = busy {
                self.draw_task(ui, cx, running.task, action);
            }
            if self.checking.as_ref().is_some_and(|c| c.pack == pack.entry.id) {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Checking your settings…").color(kit::TEXT_BODY));
                });
            }
            if let Some(choice) = self.choice.as_ref().filter(|c| c.pack == pack.entry.id) {
                draw_choice(ui, choice, action);
            }
            if let Some(problem) = self.failed.get(&pack.entry.id) {
                ui.label(RichText::new(problem).color(kit::ERROR));
            } else if let Some(done) = self.done.get(&pack.entry.id) {
                ui.label(RichText::new(done).color(kit::OK));
            }
            let installed = matches!(pack.installed, Installed::Yes { .. });
            if installed && busy.is_none() && self.choice.is_none() {
                ui.add_space(space::XS);
                if self.confirm_remove.as_deref() == Some(pack.entry.id.as_str()) {
                    let ((), (keep, remove)) = kit::split_row(
                        ui,
                        |ui| {
                            ui.label(
                                RichText::new("Remove this pack's files? Your worlds and anything you added stay.")
                                    .color(kit::TEXT_BODY),
                            );
                        },
                        |ui| {
                            let keep = kit::link(ui, "Keep it", kit::ACCENT, true);
                            ui.add_space(space::S);
                            (keep, kit::small_button(ui, "Yes, remove", true))
                        },
                    );
                    if remove {
                        *action = Some(Action::ConfirmRemove(i));
                    } else if keep {
                        *action = Some(Action::CancelRemove);
                    }
                } else {
                    ui.horizontal(|ui| {
                        if have_prism && kit::link(ui, "Open instance folder", kit::ACCENT, true) {
                            *action = Some(Action::OpenFolder(i));
                        }
                        if kit::link(ui, "Remove", kit::ACCENT, true) {
                            *action = Some(Action::Remove(i));
                        }
                    });
                }
            }
        });
    }
}

/// The settings a player changed, before an update: ticked ones take the
/// pack's version (theirs is backed up), unticked ones stay as they are.
fn draw_choice(ui: &mut egui::Ui, choice: &Choice, action: &mut Option<Action>) {
    ui.add_space(space::S);
    ui.separator();
    ui.label(RichText::new("You've changed some settings since this pack was installed").font(text_strong(14.0)).color(kit::TEXT));
    ui.label(
        RichText::new(
            "Ticked files get the pack's new version (Banada keeps a copy of yours). Untick the ones you want to keep \
             as they are, like your keybinds. Mods and everything else always update.",
        )
        .color(kit::TEXT_BODY),
    );
    ui.horizontal(|ui| {
        if kit::link(ui, "Tick all", kit::ACCENT, choice.files.iter().any(|f| !f.1)) {
            *action = Some(Action::TickAllSettings(true));
        }
        if kit::link(ui, "Keep all of mine", kit::ACCENT, choice.files.iter().any(|f| f.1)) {
            *action = Some(Action::TickAllSettings(false));
        }
    });
    for (n, (path, replace)) in choice.files.iter().enumerate() {
        let mut ticked = *replace;
        let label = setting_label(path);
        if ui.checkbox(&mut ticked, RichText::new(label).color(kit::TEXT)).changed() {
            *action = Some(Action::TickSetting(n, ticked));
        }
    }
    ui.add_space(space::S);
    ui.horizontal(|ui| {
        let replacing = choice.files.iter().filter(|f| f.1).count();
        let kept = choice.files.len() - replacing;
        let label = if kept == 0 { "Update".to_owned() } else { format!("Update, keeping {}", plural(kept, "of my files")) };
        if kit::primary_button(ui, &label, true) {
            *action = Some(Action::UpdateChosen);
        }
        if kit::secondary_button(ui, "Not now", true) {
            *action = Some(Action::CancelUpdate);
        }
    });
}

/// A settings file's path as a player knows it: inside the game folder,
/// with a hint for the well-known ones.
fn setting_label(path: &str) -> String {
    let inner = path
        .strip_prefix(".minecraft/")
        .or_else(|| path.strip_prefix("minecraft/"))
        .unwrap_or(path);
    match inner.to_ascii_lowercase().as_str() {
        "options.txt" => format!("{inner} (keybinds, video and sound settings)"),
        "optionsof.txt" => format!("{inner} (OptiFine settings)"),
        "optionsshaders.txt" => format!("{inner} (shader settings)"),
        "servers.dat" => format!("{inner} (server list)"),
        _ => inner.to_owned(),
    }
}

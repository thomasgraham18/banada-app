//! The Minecraft feature: modpacks ("minecraft" packs in the catalog) played
//! through Prism Launcher. Each pack is one Prism instance, `Banada-<pack
//! id>`, in Prism's instances folder; Prism does the rest (Microsoft
//! sign-in, Java, Minecraft itself).
//!
//! What Banada touches: only the files of its own instances, through the
//! usual installer (receipts, backups, all-or-nothing). Prism's settings,
//! accounts and the player's other instances are never written; worlds,
//! screenshots and logs inside our instance are never part of a pack, so
//! updates leave them alone. Installing and removing ask to close Prism if it's open (then
//! close it, politely), because Prism rewrites instance files while it's open.
//!
//! Repair (`repair_pack`) checks every file against the install record and
//! installs the pack's version again over the damaged ones. The servers packs
//! join are asked now and then whether they are up (`servers`).
//!
//! Installs, repairs, removals and getting Prism each run as a task
//! (`Tasks::spawn`); the list loads on a plain background thread.
//!
//! The simple Banada's sign (`Feature::sign`) is one press that does whatever
//! is still missing (Prism, the pack, the update) and starts the game, with
//! the page's own functions. What it decides and says is in `sign`.

mod playing;
mod prism;
mod servers;
mod sign;

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    buddy::Doing,
    catalog::{Catalog, CatalogEntry, Experience},
    detect::prism::{self as find_prism, Lookup, Prism},
    install::{self, InstallContext, Progress},
    manifest::Manifest,
    minecraft::{self, MinecraftInfo, INSTANCE_LOCATION},
    net::Server,
    paths::{Places, System},
    pc_card::{PackNews, Verb},
    prism_setup,
    receipt::{self, ReceiptState},
    uninstall, verify, Error,
};
use banada_ui::{self as kit, human_size, plural, space, text_strong, Tone};
use eframe::egui::{self, RichText};

use crate::{
    features::{
        is_newer, mods::worker::Changes, Card, ContentUpdate, Cx, Feature, GameServer, GuideStep,
        Playable, Playing, Sign,
    },
    services::{
        deeds::{Deed, Tool},
        tasks::{Ended, Reporter, TaskId, TaskState},
    },
};
use playing::Games;
use servers::Servers;

const ID: &str = "minecraft";
/// `Running::pack` of the "get Prism" task.
const PRISM_TASK: &str = "";
/// The progress line while Prism's installer runs.
const SETTING_UP: &str = "Waiting for Prism Launcher's installer to finish";
/// While not let in, the list is asked for this often if the sign was pressed.
const ASK_AGAIN: Duration = Duration::from_secs(20);

/// What's on this PC for one pack.
#[derive(Clone, Debug, PartialEq)]
enum Installed {
    No,
    /// The version installed; `complete` false = an install was cut short.
    Yes {
        version: String,
        complete: bool,
    },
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
    /// Size of all the pack's files (0: not known).
    bytes: u64,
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
    Repair,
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
    Repair(usize),
    /// Second press: repair for real (true: the pack's settings come back too).
    ConfirmRepair(usize, bool),
    CancelRepair,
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
    /// "Close Prism and continue" on the question.
    CloseAndContinue,
    /// "Not now" on the question.
    CancelClose,
}

/// An install, update, repair or removal waiting for the player's OK to close Prism.
struct AskClose {
    pack: String,
    /// `Job::Install`, `Job::Repair` or `Job::Remove`.
    job: Job,
    /// Settings the player keeps as theirs (installs only).
    keep: BTreeSet<String>,
    /// Put the pack's settings back too (repairs only).
    reset: bool,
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
    /// The pack whose Repair was pressed once.
    confirm_repair: Option<String>,
    checking: Option<Checking>,
    /// An update waiting for the player to choose which settings to keep.
    choice: Option<Choice>,
    /// Prism is open and the player is being asked to let Banada close it.
    ask_close: Option<AskClose>,
    message: Option<String>,
    /// Home's "Update and play": launch this pack once its update finishes.
    play_after: Option<String>,
    /// Whether the packs' servers are up.
    servers: Servers,
    /// Whether a pack is being played.
    games: Games,
    /// The sign was pressed: the pack it is for (empty until the list is
    /// here) and what is left to do.
    pressed: Option<(String, sign::Chain)>,
    /// How far the sign's work is.
    meter: Option<sign::Meter>,
    /// Asked to read again while a read was running.
    read_again: bool,
    /// When the list was last asked for.
    read_at: Instant,
    born: Instant,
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
            confirm_repair: None,
            checking: None,
            choice: None,
            ask_close: None,
            message: None,
            play_after: None,
            servers: Servers::default(),
            games: Games::default(),
            pressed: None,
            meter: None,
            read_again: false,
            read_at: Instant::now(),
            born: Instant::now(),
        };
        me.load(cx, false);
        me
    }

    fn load(&mut self, cx: &Cx, quiet: bool) {
        if self.loader.is_some() {
            // What it reads may be from before whatever just happened.
            self.read_again = true;
            return;
        }
        self.read_at = Instant::now();
        if !quiet {
            self.list = List::Loading;
        }
        self.quiet_load = quiet;
        let located = cx.settings.get().prism_exe.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = cx.egui.clone();
        thread::spawn(move || {
            let prism = match crate::services::pretend::folder() {
                Some(folder) => prism::pretend(folder),
                None => find_prism::find(&Lookup::real(), located.as_deref()),
            };
            let _ = tx.send(Loaded {
                prism,
                packs: load_packs(),
            });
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
        let Some(pack) = self.pack(i) else {
            return false;
        };
        if self.busy(&pack.entry.id).is_some() || self.checking.is_some() {
            return false;
        }
        let Some(prism) = self.prism.clone() else {
            self.message =
                Some("Get Prism Launcher first: Minecraft packs are played through it.".into());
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
        let Some(pack) = self.pack(i) else {
            return false;
        };
        if self.busy(&pack.entry.id).is_some() {
            return false;
        }
        // Prism is open: ask before closing it (the answer starts the install).
        if prism::running() == Some(true) && self.prism.is_some() {
            let id = pack.entry.id.clone();
            self.failed.remove(&id);
            self.done.remove(&id);
            self.ask_close = Some(AskClose {
                pack: id,
                job: Job::Install,
                keep,
                reset: false,
            });
            return true;
        }
        self.begin_install(cx, i, keep, false)
    }

    /// Start the install task. `close_prism`: the player agreed to Banada
    /// closing Prism if it's open.
    fn begin_install(
        &mut self,
        cx: &mut Cx,
        i: usize,
        keep: BTreeSet<String>,
        close_prism: bool,
    ) -> bool {
        let Some(pack) = self.pack(i) else {
            return false;
        };
        if self.busy(&pack.entry.id).is_some() {
            return false;
        }
        let Some(prism) = self.prism.clone() else {
            self.message =
                Some("Get Prism Launcher first: Minecraft packs are played through it.".into());
            return false;
        };
        let entry = pack.entry.clone();
        let id = entry.id.clone();
        let verb = if matches!(pack.installed, Installed::Yes { .. }) {
            "Updating"
        } else {
            "Installing"
        };
        let happened = if verb == "Updating" {
            Verb::Updated
        } else {
            Verb::Installed
        };
        let news = PackNews {
            pack: entry.name.clone(),
            version: pack.version.clone(),
            verb: happened,
            t: 0,
        };
        self.failed.remove(&id);
        self.done.remove(&id);
        self.message = None;
        let action = if verb == "Updating" {
            "update"
        } else {
            "install"
        };
        let task = cx.tasks.spawn(format!("{verb} {}", entry.name), move |r| {
            let result = install_pack(&entry, &prism, &keep, close_prism, r);
            report_outcome(action, &entry.id, &entry.version, &result);
            ended(result, "minecraft: install")
        });
        cx.tasks.counts_as(task, Deed::Brought(id.clone()));
        cx.tasks.shows_as(
            task,
            if verb == "Updating" {
                Doing::Updating
            } else {
                Doing::Installing
            },
        );
        cx.tasks.announces(task, news);
        self.running.push(Running {
            task,
            pack: id,
            job: Job::Install,
        });
        true
    }

    fn start_repair(&mut self, cx: &mut Cx, i: usize, reset: bool) {
        let Some(pack) = self.pack(i) else { return };
        if self.busy(&pack.entry.id).is_some() {
            return;
        }
        if prism::running() == Some(true) && self.prism.is_some() {
            let id = pack.entry.id.clone();
            self.failed.remove(&id);
            self.done.remove(&id);
            self.ask_close = Some(AskClose {
                pack: id,
                job: Job::Repair,
                keep: BTreeSet::new(),
                reset,
            });
            return;
        }
        self.begin_repair(cx, i, reset, false);
    }

    fn begin_repair(&mut self, cx: &mut Cx, i: usize, reset: bool, close_prism: bool) {
        let (Some(pack), Some(prism)) = (self.pack(i), self.prism.clone()) else {
            return;
        };
        if self.busy(&pack.entry.id).is_some() {
            return;
        }
        let entry = pack.entry.clone();
        let id = entry.id.clone();
        self.failed.remove(&id);
        self.done.remove(&id);
        let task = cx
            .tasks
            .spawn(format!("Repairing {}", entry.name), move |r| {
                let result = repair_pack(&entry, &prism, reset, close_prism, r);
                report_outcome("repair", &entry.id, &entry.version, &result);
                ended(result, "minecraft: repair")
            });
        cx.tasks.counts_as(task, Deed::Tool(Tool::Repair));
        self.running.push(Running {
            task,
            pack: id,
            job: Job::Repair,
        });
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
        if prism::running() == Some(true) {
            let id = pack.entry.id.clone();
            self.failed.remove(&id);
            self.done.remove(&id);
            self.ask_close = Some(AskClose {
                pack: id,
                job: Job::Remove,
                keep: BTreeSet::new(),
                reset: false,
            });
            return;
        }
        self.begin_remove(cx, i, false);
    }

    fn begin_remove(&mut self, cx: &mut Cx, i: usize, close_prism: bool) {
        let Some(pack) = self.pack(i) else { return };
        if self.busy(&pack.entry.id).is_some() {
            return;
        }
        let id = pack.entry.id.clone();
        let name = pack.entry.name.clone();
        self.failed.remove(&id);
        self.done.remove(&id);
        let pack_id = id.clone();
        let task = cx.tasks.spawn(format!("Removing {name}"), move |r| {
            let result = remove_pack(&pack_id, close_prism, r);
            report_outcome("remove", &pack_id, "", &result);
            ended(result, "minecraft: remove")
        });
        self.running.push(Running {
            task,
            pack: id,
            job: Job::Remove,
        });
    }

    /// `quiet`: from the sign, so Prism's installer asks nothing.
    fn start_get_prism(&mut self, cx: &mut Cx, quiet: bool) {
        if self.busy(PRISM_TASK).is_some() {
            return;
        }
        self.failed.remove(PRISM_TASK);
        self.done.remove(PRISM_TASK);
        let located = cx.settings.get().prism_exe.clone();
        let task = cx.tasks.spawn("Getting Prism Launcher", move |r| {
            ended(get_prism(r, quiet, located), "minecraft: get Prism")
        });
        self.running.push(Running {
            task,
            pack: PRISM_TASK.into(),
            job: Job::GetPrism,
        });
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        // Something done on the page: an old failure of the sign is over.
        if matches!(
            action,
            Action::GetPrism
                | Action::Install(_)
                | Action::Launch(_)
                | Action::ConfirmRemove(_)
                | Action::ConfirmRepair(..)
        ) && self
            .pressed
            .as_ref()
            .is_some_and(|(_, c)| c.failed.is_some())
        {
            self.pressed = None;
        }
        // "Not now" to a question the sign's press led to ends that press.
        let dropped = match action {
            Action::CancelUpdate => self.choice.as_ref().map(|c| &c.pack),
            Action::CancelClose => self.ask_close.as_ref().map(|a| &a.pack),
            _ => None,
        };
        if dropped.is_some_and(|pack| self.pressed.as_ref().is_some_and(|(id, _)| id == pack)) {
            self.pressed = None;
        }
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
                        self.message = Some(
                            "That isn't Prism Launcher. Pick the file called prismlauncher.exe."
                                .into(),
                        );
                    }
                }
            }
            Action::ForgetPrism => {
                cx.settings.update(|s| s.prism_exe = None);
                self.load(cx, true);
            }
            Action::GetPrism => self.start_get_prism(cx, false),
            Action::Install(i) => {
                // Pressed on the page: just update, don't start the game after.
                self.play_after = None;
                if matches!(
                    self.pack(i).map(|p| &p.installed),
                    Some(Installed::Yes { .. })
                ) {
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
                    let keep = choice
                        .files
                        .into_iter()
                        .filter(|(_, replace)| !replace)
                        .map(|(path, _)| path)
                        .collect();
                    if let Some(i) = self.index_of(&choice.pack) {
                        self.start_install(cx, i, keep);
                    }
                }
            }
            Action::CancelUpdate => {
                self.choice = None;
                self.play_after = None;
            }
            Action::CancelClose => {
                self.ask_close = None;
                self.play_after = None;
            }
            Action::CloseAndContinue => {
                if let Some(ask) = self.ask_close.take() {
                    if let Some(i) = self.index_of(&ask.pack) {
                        match ask.job {
                            Job::Remove => self.begin_remove(cx, i, true),
                            Job::Repair => self.begin_repair(cx, i, ask.reset, true),
                            _ => drop(self.begin_install(cx, i, ask.keep, true)),
                        }
                    }
                }
            }
            Action::Remove(i) => self.confirm_remove = self.pack(i).map(|p| p.entry.id.clone()),
            Action::CancelRemove => self.confirm_remove = None,
            Action::ConfirmRemove(i) => {
                self.confirm_remove = None;
                self.start_remove(cx, i);
            }
            Action::Repair(i) => self.confirm_repair = self.pack(i).map(|p| p.entry.id.clone()),
            Action::CancelRepair => self.confirm_repair = None,
            Action::ConfirmRepair(i, reset) => {
                self.confirm_repair = None;
                self.start_repair(cx, i, reset);
            }
            Action::Launch(i) => self.launch(i),
            Action::OpenFolder(i) => {
                let (Some(pack), Some(prism)) = (self.pack(i), &self.prism) else {
                    return;
                };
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

    /// Start Prism on pack `i` (never while a pack's files are being changed).
    fn launch(&mut self, i: usize) {
        if self.changing_files() {
            return;
        }
        let (Some(pack), Some(prism)) = (self.pack(i), &self.prism) else {
            return;
        };
        let server = pack.info.as_ref().ok().and_then(|info| info.server.clone());
        let id = pack.entry.id.clone();
        match prism::launch(&prism.exe, &pack.folder(), server.as_deref()) {
            Ok(()) => {
                self.failed.remove(&id);
                let words = if crate::services::pretend::on() {
                    "Minecraft would start here."
                } else {
                    "Prism Launcher is starting the game."
                };
                self.done.insert(id, words.into());
            }
            Err(e) => {
                crate::services::log::error(format!(
                    "minecraft: launching {}: {e}",
                    prism.exe.display()
                ));
                self.failed.insert(
                    id,
                    "Couldn't start Prism Launcher. Check it still opens on its own, or press Locate Prism.".into(),
                );
            }
        }
    }

    /// The sign's pack: the one the press is for, else the one Home would
    /// play first (or one half way there), else the first that joins a
    /// server, else the first.
    fn sign_pack(&self) -> Option<usize> {
        let List::Loaded(packs) = &self.list else {
            return None;
        };
        let held = self.pressed.as_ref().and_then(|(id, _)| self.index_of(id));
        held.or_else(|| {
            packs.iter().position(|p| {
                matches!(p.installed, Installed::Yes { complete: true, .. }) && p.info.is_ok()
            })
        })
        .or_else(|| packs.iter().position(|p| self.busy(&p.entry.id).is_some()))
        .or_else(|| packs.iter().position(|p| p.installed != Installed::No))
        .or_else(|| packs.iter().position(|p| server_of(p).is_some()))
        .or_else(|| packs.iter().position(|p| p.info.is_ok()))
        .or_else(|| (!packs.is_empty()).then_some(0))
    }

    /// The facts the sign goes by. `None`: no pack to offer.
    fn facts(&self) -> Option<sign::Facts<'_>> {
        let mut facts = sign::Facts {
            list: sign::ListFact::Here,
            reading: self.loader.is_some(),
            prism: self.prism.is_some(),
            have: sign::Have::No,
            unusable: None,
            name: "",
            getting: None,
            busy: None,
            others: false,
            asking: false,
        };
        facts.list = match &self.list {
            List::Loading => sign::ListFact::Loading,
            List::Failed(m) if *m == Error::NotApproved.user_message() => sign::ListFact::Refused,
            List::Failed(m) => sign::ListFact::Broken(m),
            List::Loaded(_) => sign::ListFact::Here,
        };
        if facts.list != sign::ListFact::Here {
            return Some(facts);
        }
        let pack = self.pack(self.sign_pack()?)?;
        let id = pack.entry.id.as_str();
        facts.name = &pack.entry.name;
        facts.unusable = pack.info.as_ref().err().map(String::as_str);
        facts.have = match pack.installed {
            Installed::Yes { complete: true, .. } if pack.update_available() => sign::Have::Old,
            Installed::Yes { complete: true, .. } => sign::Have::Current,
            _ => sign::Have::No,
        };
        facts.busy = if self.checking.as_ref().is_some_and(|c| c.pack == id) {
            Some(sign::Busy::CheckingSettings)
        } else {
            self.busy(id).map(|job| match job {
                Job::Repair => sign::Busy::Repairing,
                Job::Remove => sign::Busy::Removing,
                _ if matches!(pack.installed, Installed::Yes { complete: true, .. }) => {
                    sign::Busy::Updating
                }
                _ => sign::Busy::Installing,
            })
        };
        // Which half of getting Prism it is, as `measure` last saw it.
        let setting_up = self.meter.as_ref().is_some_and(sign::Meter::setting_up);
        facts.getting = self
            .running
            .iter()
            .any(|r| r.job == Job::GetPrism)
            .then_some(setting_up);
        // The page is looking at another pack's settings: one at a time.
        facts.reading |= self.checking.as_ref().is_some_and(|c| c.pack != id);
        facts.others = self
            .running
            .iter()
            .any(|r| r.job != Job::GetPrism && r.pack != id);
        facts.asking = self.ask_close.as_ref().is_some_and(|a| a.pack == id)
            || self.choice.as_ref().is_some_and(|c| c.pack == id);
        Some(facts)
    }

    /// Carry the sign's press on as far as it goes right now, and measure.
    fn advance(&mut self, cx: &mut Cx) {
        while let Some((held, mut chain)) = self.pressed.clone() {
            let i = self.sign_pack();
            let Some(facts) = self.facts() else {
                // The list came and has no pack.
                self.pressed = None;
                break;
            };
            let step = chain.next(&facts);
            let id = i
                .and_then(|i| self.pack(i))
                .map(|p| p.entry.id.clone())
                .unwrap_or_default();
            self.pressed = Some((if id.is_empty() { held } else { id.clone() }, chain));
            let Some(i) = i else { break };
            self.plan(i);
            match step {
                sign::Step::Wait => break,
                sign::Step::Done => self.pressed = None,
                sign::Step::GetPrism => {
                    self.start_get_prism(cx, true);
                    break;
                }
                sign::Step::Install => {
                    let installed = matches!(
                        self.pack(i).map(|p| &p.installed),
                        Some(Installed::Yes { .. })
                    );
                    let started = if installed {
                        self.start_update_check(cx, i)
                    } else {
                        self.start_install(cx, i, BTreeSet::new())
                    };
                    if !started {
                        self.sign_failed(sign::At::Pack, "");
                    }
                    break;
                }
                sign::Step::Launch => {
                    self.launch(i);
                    match self.failed.get(&id).cloned() {
                        Some(why) => self.sign_failed(sign::At::Launch, &why),
                        None => self.pressed = None,
                    }
                    break;
                }
            }
        }
        self.measure(cx);
    }

    fn sign_failed(&mut self, at: sign::At, why: &str) {
        if let Some((_, chain)) = &mut self.pressed {
            chain.failed = Some(sign::plain(at, why));
        }
    }

    /// Set up the meter for pack `i`, once per piece of work.
    fn plan(&mut self, i: usize) {
        if self.meter.is_some() {
            return;
        }
        let Some(pack) = self.pack(i) else { return };
        let bytes = pack
            .changes
            .as_ref()
            .filter(|_| pack.update_available())
            .map_or(pack.bytes, |c| c.bytes);
        self.meter = Some(sign::Meter::new(self.prism.is_none(), bytes));
    }

    fn measure(&mut self, cx: &mut Cx) {
        let id = self
            .sign_pack()
            .and_then(|i| self.pack(i))
            .map(|p| p.entry.id.clone())
            .unwrap_or_default();
        let getting = self.running.iter().find(|r| r.job == Job::GetPrism);
        let ours = self
            .running
            .iter()
            .find(|r| r.pack == id && matches!(r.job, Job::Install | Job::Repair));
        let checking = self.checking.as_ref().is_some_and(|c| c.pack == id);
        // (Prism got from the page's own button is no chain: nothing to measure.)
        if self.pressed.is_none() && ours.is_none() && !checking {
            self.meter = None;
            return;
        }
        let at = if let Some(task) = ours.and_then(|r| cx.tasks.get(r.task)) {
            Some((sign::Part::Pack, task.fraction))
        } else if let Some(task) = getting.and_then(|r| cx.tasks.get(r.task)) {
            let part = if task.status == SETTING_UP {
                sign::Part::SetUpPrism
            } else {
                sign::Part::GetPrism
            };
            Some((part, task.fraction))
        } else {
            checking.then_some((sign::Part::Pack, None))
        };
        if let Some(i) = self.sign_pack() {
            self.plan(i);
        }
        if let (Some(meter), Some((part, fraction))) = (&mut self.meter, at) {
            meter.at(self.born.elapsed(), part, fraction);
            // The time left counts down between the task's own reports.
            cx.egui.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// Take in a background re-load. A pack whose manifest couldn't be
    /// fetched this time keeps what was shown.
    fn merge(&mut self, packs: Vec<Pack>) {
        let old = match std::mem::replace(&mut self.list, List::Loading) {
            List::Loaded(packs) => packs,
            _ => Vec::new(),
        };
        self.list = List::Loaded(crate::features::merge_fresh(
            old,
            packs,
            |p| p.entry.id.as_str(),
            |p| p.info.is_ok(),
            |_, _| {},
        ));
        // What's on this PC was just read again: that's always the fresh one.
        self.read_installed();
    }

    fn read_installed(&mut self) {
        let (List::Loaded(packs), Ok(dir)) = (&mut self.list, crate::services::dirs::data_dir())
        else {
            return;
        };
        for p in packs {
            p.installed = installed(&dir, &p.entry.id);
        }
    }
}

// ---------------------------------------------------------------- Loading ---

/// The catalog's Minecraft packs, with what's installed of each.
fn load_packs() -> Result<Vec<Pack>, String> {
    let result = (|| -> Result<Vec<Pack>, Error> {
        let server = crate::services::server_for_lists()?;
        let catalog = server.fetch_catalog()?;
        let data_dir = crate::services::dirs::data_dir().ok();
        let entries: Vec<CatalogEntry> = catalog.of(&Experience::Minecraft).cloned().collect();
        Ok(entries
            .into_iter()
            .map(|entry| {
                let installed = data_dir.as_deref().map_or(Installed::No, |d| installed(d, &entry.id));
                let previous = data_dir.as_deref().and_then(|d| receipt::load(d, &entry.id).ok().flatten());
                let mut bytes = 0;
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
                        bytes = m.files.iter().map(|f| f.size).sum();
                        (m.version.clone(), info, changes)
                    }
                    Err(e) => {
                        crate::services::log::error(format!("minecraft: {}: {e}", entry.id));
                        (entry.version.clone(), Err(e.user_message()), None)
                    }
                };
                Pack { entry, version, info, installed, changes, bytes }
            })
            .collect())
    })();
    result.map_err(|e| {
        crate::services::log::error(format!("minecraft: loading the list: {e}"));
        e.user_message()
    })
}

/// The server a pack joins, if it has one.
fn server_of(pack: &Pack) -> Option<&str> {
    pack.info.as_ref().ok()?.server.as_deref()
}

/// The server Home's card talks about: an installed pack's, else any.
fn main_server(packs: &[Pack]) -> Option<&str> {
    let have = packs.iter().filter(|p| p.installed != Installed::No);
    have.chain(packs).find_map(server_of)
}

/// The Java the installed packs need (the newest one, if they differ).
fn needs_java(packs: &[Pack]) -> Option<u32> {
    packs
        .iter()
        .filter(|p| p.installed != Installed::No)
        .filter_map(|p| p.info.as_ref().ok())
        .map(|info| mccp_core::mcprocess::required_java(&info.minecraft_version))
        .max()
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

/// Tell the owner how it went (see `services::report`). A `Stop::Say` changed
/// nothing (Prism was open, say), and a cancel is the player's choice: neither
/// is worth a line.
fn report_outcome(action: &'static str, pack: &str, version: &str, result: &Result<String, Stop>) {
    match result {
        Ok(_) => crate::services::report::outcome(action, pack, version, None),
        Err(Stop::Failed(e)) if !matches!(e, Error::Cancelled) => {
            crate::services::report::outcome(action, pack, version, Some(&e.user_message()));
        }
        Err(_) => {}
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

const CLOSE_PRISM: &str =
    "Close Prism Launcher first (it changes instance files while it's open), then try again.";
const PRISM_WONT_CLOSE: &str = "Prism Launcher didn't close. It may be asking you something, or Minecraft may still be running. Close it yourself, then try again. Nothing was changed.";
const GAME_OPEN: &str = "Minecraft or Prism Launcher is still using this pack's files. Close the game and Prism, then try again.";

/// Prism rewrites instance files while it's open, so it must be closed before
/// they change. If it's open and the player agreed, close it politely (never
/// forced); otherwise stop with a sentence and change nothing.
fn ensure_prism_closed(close_prism: bool, r: &Reporter) -> Result<(), Stop> {
    if prism::running() != Some(true) {
        return Ok(());
    }
    if !close_prism {
        return Err(Stop::Say(CLOSE_PRISM.into()));
    }
    r.progress(None, "Closing Prism Launcher");
    if prism::close(Duration::from_secs(20)) {
        Ok(())
    } else {
        Err(Stop::Say(PRISM_WONT_CLOSE.into()))
    }
}

/// What installing or checking a pack needs, fetched and checked.
struct Prepared {
    data_dir: PathBuf,
    server: Server,
    manifest: Manifest,
    manifest_hash: banada_core::manifest::Sha256,
    previous: Option<receipt::Receipt>,
    places: Places,
    /// Prism's general settings (`prismlauncher.cfg`), only read.
    prism_cfg: String,
}

/// Fetch and check a pack's manifest, and work out where its instance goes.
fn prepare(entry: &CatalogEntry, prism: &Prism) -> Result<Prepared, Stop> {
    let data_dir = crate::services::dirs::data_dir()?;
    let server = crate::services::server()?;
    let (manifest, manifest_hash) = server.fetch_manifest_for(entry)?;
    if manifest.id != entry.id {
        return Err(Stop::Say(
            "This pack doesn't match the catalog. Please tell the person who runs the server."
                .into(),
        ));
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
    if let Some(old) = previous
        .as_ref()
        .and_then(|r| r.location(INSTANCE_LOCATION))
    {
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
    let prism_cfg =
        std::fs::read_to_string(prism.data_dir.join("prismlauncher.cfg")).unwrap_or_default();
    Ok(Prepared {
        data_dir,
        server,
        manifest,
        manifest_hash,
        previous,
        places,
        prism_cfg,
    })
}

/// Install or update a pack's instance. Settings in `keep` stay the
/// player's own (the pack's version of them isn't installed).
fn install_pack(
    entry: &CatalogEntry,
    prism: &Prism,
    keep: &BTreeSet<String>,
    close_prism: bool,
    r: &Reporter,
) -> Result<String, Stop> {
    r.progress(None, "Getting the pack's file list");
    let mut pack = prepare(entry, prism)?;
    ensure_prism_closed(close_prism, r)?;
    pack.manifest = minecraft::keeping(&pack.manifest, keep);
    let backed_up = put_in_place(pack, r)?;
    let mut message = format!("{} {} is ready to play.", entry.name, entry.version);
    if backed_up > 0 {
        message.push_str(&format!(
            " {} changed since the last install (by you or by the game) now {} the pack's version; Banada kept the \
             old copies and puts them back if you remove the pack.",
            plural(backed_up, "file"),
            if backed_up == 1 { "has" } else { "have" }
        ));
    }
    Ok(message)
}

/// Check every file of an installed pack and put back the damaged ones.
/// What changes in normal use (`minecraft::is_normal_change`) stays, unless
/// the player asked for the pack's settings back (`reset`).
fn repair_pack(
    entry: &CatalogEntry,
    prism: &Prism,
    reset: bool,
    close_prism: bool,
    r: &Reporter,
) -> Result<String, Stop> {
    r.progress(None, "Getting the pack's file list");
    let mut pack = prepare(entry, prism)?;
    let Some(receipt) = &pack.previous else {
        return Err(Stop::Say("This pack isn't installed.".into()));
    };
    if receipt.version != pack.manifest.version {
        return Err(Stop::Say("There is another version of this pack now. Press Update instead: it checks every file too.".into()));
    }
    ensure_prism_closed(close_prism, r)?;

    let last = Cell::new(Instant::now() - Duration::from_secs(1));
    let mut drift = verify::check(receipt, r.cancel_flag(), &|done, total| {
        if last.get().elapsed() >= Duration::from_millis(100) {
            last.set(Instant::now());
            r.progress(
                Some(share(done as u64, total as u64)),
                "Checking the pack's files",
            );
        }
    })?;
    let added = added_mods(receipt);
    let mut leave = BTreeSet::new();
    if !reset {
        let info = pack.manifest.minecraft.clone().unwrap_or_default();
        let normal = |location: &str, path: &banada_core::manifest::RelPath| {
            pack.places
                .resolve(location, path)
                .is_ok_and(|at| minecraft::is_normal_change(path.as_str(), &at, &info))
        };
        // Settings the player kept on an update aren't in the record, so
        // they come from the manifest; Prism's own files from the check.
        let settings =
            minecraft::changed_settings(&pack.manifest, pack.previous.as_ref(), &pack.places);
        for f in pack
            .manifest
            .files
            .iter()
            .filter(|f| settings.iter().any(|s| s == f.path.as_str()))
        {
            if normal(&f.location, &f.path) {
                leave.insert(f.path.as_str().to_owned());
            }
        }
        for f in &drift.changed {
            if normal(&f.location, &f.path) {
                leave.insert(f.path.as_str().to_owned());
            }
        }
        drift.changed.retain(|f| !leave.contains(f.path.as_str()));
    }
    let mut message = if drift.is_empty() {
        format!(
            "Every file of {} is as it should be. Nothing had to be repaired.",
            entry.name
        )
    } else {
        let names: Vec<&str> = drift
            .missing
            .iter()
            .chain(&drift.changed)
            .map(|f| f.path.as_str())
            .collect();
        crate::services::log::info(format!(
            "minecraft: repairing {}: {}",
            entry.id,
            names.join(", ")
        ));
        pack.manifest = minecraft::leaving(&pack.manifest, &leave);
        put_in_place(pack, r)?;
        format!(
            "{} is repaired: {} put back.",
            entry.name,
            plural(names.len(), "file")
        )
    };
    if !added.is_empty() {
        message.push_str(&format!(
            " You also have {} that {} from this pack ({}). If the game still crashes, try without {}.",
            plural(added.len(), "mod"),
            if added.len() == 1 { "isn't" } else { "aren't" },
            short_list(&added),
            if added.len() == 1 { "it" } else { "them" }
        ));
    }
    Ok(message)
}

/// "a.jar, b.jar and 3 more".
fn short_list(names: &[String]) -> String {
    const SHOWN: usize = 4;
    let mut list = names
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > SHOWN {
        list.push_str(&format!(" and {} more", names.len() - SHOWN));
    }
    list
}

/// Mods in the pack's mods folder(s) that didn't come from the pack.
fn added_mods(receipt: &receipt::Receipt) -> Vec<String> {
    let places = receipt.places();
    let ours: BTreeSet<PathBuf> = receipt
        .files
        .iter()
        .filter_map(|f| places.resolve(&f.location, &f.path).ok())
        .map(|p| PathBuf::from(p.to_string_lossy().to_lowercase()))
        .collect();
    let Some(folder) = receipt.location(INSTANCE_LOCATION) else {
        return Vec::new();
    };
    let mut added: Vec<String> = [".minecraft", "minecraft"]
        .iter()
        .filter_map(|game| std::fs::read_dir(folder.join(game).join("mods")).ok())
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("jar")))
        .filter(|p| !ours.contains(&PathBuf::from(p.to_string_lossy().to_lowercase())))
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect();
    added.sort();
    added
}

/// Run the installer on a prepared pack (Prism is closed). Returns how many
/// changed files it backed up first.
fn put_in_place(pack: Prepared, r: &Reporter) -> Result<usize, Stop> {
    let Prepared {
        data_dir,
        server,
        manifest,
        manifest_hash,
        previous,
        places,
        prism_cfg,
    } = pack;
    // Minecraft keeps mod jars open while it runs, even after Prism itself
    // has closed: a file in use can't be replaced, so stop before starting.
    let mut touched: Vec<PathBuf> = manifest
        .files
        .iter()
        .filter_map(|f| places.resolve(&f.location, &f.path).ok())
        .collect();
    if let Some(prev) = &previous {
        let old = prev.places();
        touched.extend(
            prev.files
                .iter()
                .filter_map(|f| old.resolve(&f.location, &f.path).ok()),
        );
    }
    if prism::first_in_use(&touched).is_some() {
        return Err(Stop::Say(GAME_OPEN.into()));
    }

    let backed_up = Cell::new(0usize);
    let last = Cell::new(Instant::now() - Duration::from_secs(1));
    let on_progress = |p: Progress| {
        let (fraction, status) = match &p {
            Progress::BackedUp { file } => {
                // Banada's own memory lines make `instance.cfg` differ: not
                // something to tell the player about.
                if !file.eq_ignore_ascii_case(minecraft::INSTANCE_CFG) {
                    backed_up.set(backed_up.get() + 1);
                }
                return;
            }
            Progress::Downloading {
                done,
                total,
                file,
                reusing,
            } => {
                if done < total && last.get().elapsed() < Duration::from_millis(100) {
                    return;
                }
                let verb = if *reusing { "Copying" } else { "Downloading" };
                (0.8 * share(*done, *total), format!("{verb} {file}"))
            }
            Progress::Verifying { done, total, .. } => (
                0.8 + 0.05 * share(*done as u64, *total as u64),
                "Checking files".into(),
            ),
            Progress::Extracting { done, total, .. } => (
                0.85 + 0.05 * share(*done as u64, *total as u64),
                "Preparing".into(),
            ),
            Progress::Copying { done, total, .. } => (
                0.9 + 0.1 * share(*done as u64, *total as u64),
                "Installing".into(),
            ),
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
    // The pack's `instance.cfg` replaces the player's, which holds how much
    // memory they give the game: carry that over. An install that failed or
    // was cancelled leaves their file alone.
    let cfg = manifest
        .files
        .iter()
        .find(|f| {
            f.location.eq_ignore_ascii_case(INSTANCE_LOCATION)
                && f.path
                    .as_str()
                    .eq_ignore_ascii_case(minecraft::INSTANCE_CFG)
        })
        .and_then(|f| places.resolve(&f.location, &f.path).ok());
    let before = cfg.as_ref().and_then(|at| std::fs::read_to_string(at).ok());
    install::install(&ctx, &manifest, manifest_hash, previous)?;
    if let Some(at) = &cfg {
        keep_memory(at, before.as_deref(), &prism_cfg);
    }
    Ok(backed_up.get())
}

/// Write the player's memory setting into `instance.cfg`. If that fails the
/// pack still works, with Prism's general setting.
fn keep_memory(at: &Path, before: Option<&str>, prism_cfg: &str) {
    let Ok(now) = std::fs::read_to_string(at) else {
        return;
    };
    let new = minecraft::with_memory(
        &now,
        before,
        prism_cfg,
        crate::services::pc::installed_memory_mb(),
    );
    if new != now {
        let part = at.with_extension("cfg.part");
        if std::fs::write(&part, new)
            .and_then(|()| std::fs::rename(&part, at))
            .is_err()
        {
            let _ = std::fs::remove_file(&part);
        }
    }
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
fn remove_pack(id: &str, close_prism: bool, r: &Reporter) -> Result<String, Stop> {
    let data_dir = crate::services::dirs::data_dir()?;
    let Some(receipt) = receipt::load(&data_dir, id)? else {
        return Ok("This pack isn't installed.".into());
    };
    ensure_prism_closed(close_prism, r)?;
    let places = receipt.places();
    let files: Vec<PathBuf> = receipt
        .files
        .iter()
        .filter_map(|f| places.resolve(&f.location, &f.path).ok())
        .collect();
    if prism::first_in_use(&files).is_some() {
        return Err(Stop::Say(GAME_OPEN.into()));
    }
    // The folder comes from the install record, never the manifest.
    let folder = receipt.location(INSTANCE_LOCATION).map(PathBuf::from);
    let report = uninstall::uninstall(&data_dir, &receipt)?;
    // The instance folder itself goes too, but only if nothing of the
    // player's is left in it (Prism's own two files don't count).
    let emptied = folder.as_deref().is_some_and(|dir| {
        dir.file_name().and_then(|n| n.to_str())
            == Some(minecraft::instance_folder_name(id).as_str())
            && prism::remove_if_only_prism_files(dir)
    });
    let mut message = String::from("Pack removed.");
    if !emptied && folder.as_deref().is_some_and(|d| d.is_dir()) {
        message.push_str(
            " Prism Launcher still lists its instance, with your worlds and settings in it; delete it in Prism if you \
             don't need them.",
        );
    }
    // Prism's `instance.cfg` always differs (play time, memory): not news.
    let changed = report
        .kept_modified
        .iter()
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(minecraft::INSTANCE_CFG))
        })
        .count();
    if changed > 0 {
        message.push_str(&format!(
            " {} changed since installing (by you or by the game) were left alone.",
            plural(changed, "file")
        ));
    }
    if !report.folder_missing.is_empty() {
        message.push_str(" Its instance folder is gone or can't be reached right now, so nothing in it was touched.");
    }
    Ok(message)
}

/// Download Prism's official installer (checked against the SHA-256 its
/// release lists) and run it. `quiet`: it installs for this Windows user
/// without asking anything; if that fails or leaves no Prism to be found, its
/// normal window is shown once instead. `located`: the player's own pick.
fn get_prism(r: &Reporter, quiet: bool, located: Option<PathBuf>) -> Result<String, Stop> {
    if let Some(folder) = crate::services::pretend::folder() {
        let dir = folder.join("prism");
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        return Ok("Prism Launcher is installed (pretend: nothing was downloaded).".into());
    }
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
                format!(
                    "Downloading Prism Launcher {} ({} of {})",
                    asset.version,
                    human_size(done),
                    human_size(total)
                ),
            );
        }
    };
    let setup = prism_setup::download(&asset, &dir, r.cancel_flag(), &mut on_bytes)?;
    r.progress(None, SETTING_UP);
    let mut status = prism::run_installer(&setup, quiet);
    let worked = |status: &std::io::Result<std::process::ExitStatus>| {
        status.as_ref().is_ok_and(|s| s.success())
            && find_prism::find(&Lookup::real(), located.as_deref()).is_some()
    };
    if quiet && !worked(&status) && !r.cancel_flag().load(std::sync::atomic::Ordering::Relaxed) {
        crate::services::log::error(format!(
            "minecraft: Prism's quiet install didn't work ({status:?}); showing its window"
        ));
        status = prism::run_installer(&setup, false);
    }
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

    fn news(&self) -> Option<String> {
        (!self.running.is_empty()).then(|| "Working on your Minecraft pack".to_owned())
    }

    fn card(&self) -> Card {
        let (status, mut badge) = match &self.list {
            List::Loading => ("Loading the Minecraft packs…".to_owned(), None),
            List::Failed(m) => (
                "Couldn't load the Minecraft packs.".to_owned(),
                Some((
                    crate::features::mods::failure_badge(m).to_owned(),
                    Tone::Error,
                )),
            ),
            List::Loaded(packs) if packs.is_empty() => ("No Minecraft packs yet.".to_owned(), None),
            List::Loaded(packs) => {
                let have = packs
                    .iter()
                    .filter(|p| matches!(p.installed, Installed::Yes { .. }))
                    .count();
                let mut status = if have == 0 {
                    format!("{} to play.", plural(packs.len(), "pack"))
                } else {
                    format!("{have} of {} installed.", plural(packs.len(), "pack"))
                };
                if let Some(server) = main_server(packs).and_then(|s| self.servers.get(s)) {
                    status = format!("{} · {status}", server.text());
                }
                (status, None)
            }
        };
        let updates = self.updates().len();
        if !self.running.is_empty() {
            badge = Some(("Working…".to_owned(), Tone::Accent));
        } else if updates > 0 {
            badge = Some((plural(updates, "update"), Tone::Accent));
        } else if self.looked
            && self.prism.is_none()
            && matches!(&self.list, List::Loaded(p) if !p.is_empty())
        {
            badge = Some(("Needs Prism".to_owned(), Tone::Warn));
        }
        Card {
            title: "Minecraft".into(),
            status,
            badge,
            action: None,
        }
    }

    fn has_installed(&self) -> bool {
        matches!(&self.list, List::Loaded(packs) if packs.iter().any(|p| matches!(p.installed, Installed::Yes { .. })))
    }

    fn game_server(&self) -> Option<GameServer> {
        let List::Loaded(packs) = &self.list else {
            return None;
        };
        Some(match self.servers.get(main_server(packs)?)? {
            servers::State::Offline => GameServer::Asleep,
            servers::State::Online(on) => GameServer::Awake {
                players: on.players,
            },
        })
    }

    fn catalog_changed(&mut self, catalog: &Catalog, cx: &mut Cx) {
        let offered: BTreeMap<&str, &str> = catalog
            .of(&Experience::Minecraft)
            .map(|e| (e.id.as_str(), e.version.as_str()))
            .collect();
        let same = match &self.list {
            List::Loaded(packs) => {
                packs.len() == offered.len()
                    && packs.iter().all(|p| {
                        p.info.is_ok()
                            && offered.get(p.entry.id.as_str()) == Some(&p.entry.version.as_str())
                    })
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
                let Installed::Yes { version, .. } = &pack.installed else {
                    unreachable!()
                };
                let busy = self.busy(&pack.entry.id).map(|job| match job {
                    Job::Remove => "Removing…".to_owned(),
                    Job::Repair => "Repairing…".to_owned(),
                    _ => "Updating…".to_owned(),
                });
                ContentUpdate {
                    feature_id: ID,
                    entry_id: pack.entry.id.clone(),
                    name: pack.entry.name.clone(),
                    installed_version: version.clone(),
                    available_version: pack.version.clone(),
                    download_bytes: pack.changes.as_ref().map(|c| c.bytes),
                    summary: pack
                        .changes
                        .as_ref()
                        .map(Changes::summary)
                        .unwrap_or_default(),
                    notes: pack.entry.notes.clone(),
                    action: "Update".into(),
                    problem: self.failed.get(&pack.entry.id).cloned(),
                    busy,
                }
            })
            .collect()
    }

    fn start_update(&mut self, entry_id: &str, cx: &mut Cx) -> bool {
        let List::Loaded(packs) = &self.list else {
            return false;
        };
        let Some(i) = packs.iter().position(|p| p.entry.id == entry_id) else {
            return false;
        };
        // Opens the page only if it started; the page shows the settings
        // choice, if any, then the progress.
        self.start_update_check(cx, i)
    }

    fn playables(&self) -> Vec<Playable> {
        let List::Loaded(packs) = &self.list else {
            return Vec::new();
        };
        packs
            .iter()
            .filter(|p| matches!(p.installed, Installed::Yes { complete: true, .. }))
            .filter_map(|pack| {
                let info = pack.info.as_ref().ok()?;
                let mut detail = info.summary();
                if let Some(server) = &info.server {
                    detail.push_str(&format!(" · joins {server}"));
                    if let Some(state) = self.servers.get(server) {
                        detail.push_str(&format!(" · {}", state.text()));
                    }
                }
                let id = &pack.entry.id;
                let asking = self.ask_close.as_ref().is_some_and(|a| &a.pack == id);
                let status = match (self.failed.get(id), self.done.get(id)) {
                    (Some(problem), _) => Some((problem.clone(), true)),
                    (None, Some(done)) => Some((done.clone(), false)),
                    (None, None) => None,
                };
                Some(Playable {
                    entry_id: id.clone(),
                    name: pack.entry.name.clone(),
                    detail,
                    update: pack.update_available(),
                    ready: self.prism.is_some()
                        && self.busy(id).is_none()
                        && !asking
                        && !self.changing_files(),
                    status,
                })
            })
            .collect()
    }

    fn play(&mut self, entry_id: &str, cx: &mut Cx) -> bool {
        let Some(i) = self.index_of(entry_id) else {
            return false;
        };
        let Some(pack) = self.pack(i) else {
            return false;
        };
        if pack.update_available() {
            // Update first (the page may ask which settings to keep), then play.
            let started = self.start_update_check(cx, i);
            if started {
                self.play_after = Some(entry_id.to_owned());
            }
            started
        } else {
            self.launch(i);
            false
        }
    }

    fn sign(&self) -> Option<Sign> {
        let facts = self.facts()?;
        let entry_id = self
            .sign_pack()
            .and_then(|i| self.pack(i))
            .map(|p| p.entry.id.clone())
            .unwrap_or_default();
        let pressed = self.pressed.as_ref().map(|(_, chain)| chain);
        Some(Sign {
            entry_id,
            state: sign::state(&facts, pressed, self.meter.as_ref()),
        })
    }

    fn press_sign(&mut self, start: bool, cx: &mut Cx) {
        // From "Play" the press is to play.
        let start = start
            || matches!(
                self.sign(),
                Some(Sign {
                    state: crate::features::SignState::Ready,
                    ..
                })
            );
        match &mut self.pressed {
            Some((_, chain)) if chain.failed.is_none() => chain.start = start,
            _ => {
                let id = self
                    .sign_pack()
                    .and_then(|i| self.pack(i))
                    .map(|p| p.entry.id.clone())
                    .unwrap_or_default();
                self.failed.remove(&id);
                self.failed.remove(PRISM_TASK);
                self.pressed = Some((id, sign::Chain::new(start)));
            }
        }
        match &self.list {
            List::Failed(m) if *m == Error::NotApproved.user_message() => self.load(cx, true),
            List::Failed(_) => self.load(cx, false),
            _ => {}
        }
        self.advance(cx);
    }

    fn start_after(&mut self, start: bool) {
        if let Some((_, chain)) = &mut self.pressed {
            chain.start = start;
        }
    }

    fn playing(&self) -> Option<Playing> {
        let List::Loaded(packs) = &self.list else {
            return None;
        };
        packs.iter().find_map(|pack| {
            Some(Playing {
                since: self.games.since(&pack.folder())?,
                name: pack.entry.name.clone(),
                detail: pack.info.as_ref().map_or_else(
                    |_| "Minecraft".into(),
                    |i| format!("Minecraft {}", i.minecraft_version),
                ),
            })
        })
    }

    fn guide(&self) -> Option<Vec<GuideStep>> {
        let List::Loaded(packs) = &self.list else {
            return None;
        };
        if packs.is_empty()
            || packs
                .iter()
                .any(|p| matches!(p.installed, Installed::Yes { .. }))
        {
            return None;
        }
        Some(vec![
            GuideStep {
                title: "Get Prism Launcher".into(),
                detail: "Minecraft packs are played through Prism Launcher, a free launcher. Banada can get it for you \
                         on the Minecraft page."
                    .into(),
                done: self.prism.is_some(),
            },
            GuideStep {
                title: "Install a pack".into(),
                detail: "Press Install on a pack. Banada sets it up in Prism as its own instance.".into(),
                done: false,
            },
            GuideStep {
                title: "Sign in and play".into(),
                detail: "The first time, Prism asks you to sign in with the Microsoft account you play Minecraft with. \
                         After that, Play on Home starts the game."
                    .into(),
                done: false,
            },
        ])
    }

    fn poll(&mut self, cx: &mut Cx) {
        // A pretend friend asks no real Minecraft server how it is, and
        // doesn't look at what is being played on this PC.
        if !crate::services::pretend::on() {
            if let List::Loaded(packs) = &self.list {
                let wanted = packs.iter().filter_map(server_of);
                self.servers.poll(wanted, cx.egui);
            }
            // For the Discord profile, and the buddy grows with playing.
            self.games.poll(cx.egui);
        }
        if let Some(checking) = &self.checking {
            let result = match checking.rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(
                    "Something unexpected went wrong. Please try again.".into(),
                )),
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
                        if self.play_after.as_deref() == Some(pack.as_str()) {
                            self.play_after = None;
                        }
                        if self.pressed.as_ref().is_some_and(|(id, _)| *id == pack) {
                            self.sign_failed(sign::At::Pack, &message);
                        }
                        self.failed.insert(pack, message);
                    }
                }
            }
        }
        if let Some(rx) = &self.loader {
            match rx.try_recv() {
                Ok(loaded) => {
                    self.loader = None;
                    if let Ok(packs) = &loaded.packs {
                        crate::services::pc::set_game(loaded.prism.clone(), needs_java(packs));
                    }
                    self.looked = true;
                    self.prism = loaded.prism;
                    let quiet = std::mem::take(&mut self.quiet_load);
                    match loaded.packs {
                        Ok(packs) if quiet => self.merge(packs),
                        Ok(packs) => self.list = List::Loaded(packs),
                        // The server may just be off: keep what's shown.
                        Err(_) if quiet && matches!(self.list, List::Loaded(_)) => {
                            self.read_installed()
                        }
                        Err(message) => self.list = List::Failed(message),
                    }
                    if std::mem::take(&mut self.read_again) {
                        self.load(cx, true);
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.loader = None;
                    self.list =
                        List::Failed("Something unexpected went wrong. Please try again.".into());
                }
            }
        }
        let mut reload = false;
        let mut play = None;
        // How the sign's own work ended, if it went wrong.
        let mut stopped = None;
        let mut cancelled = false;
        for r in &self.running {
            let signs = self
                .pressed
                .as_ref()
                .is_some_and(|(id, _)| r.job == Job::GetPrism || *id == r.pack);
            let after =
                self.play_after.as_deref() == Some(r.pack.as_str()) && r.job == Job::Install;
            match cx.tasks.get(r.task).map(|t| &t.state) {
                Some(TaskState::Ended(Ended::Failed(message))) => {
                    self.failed.insert(r.pack.clone(), message.clone());
                    reload = true;
                    if signs {
                        let at = if r.job == Job::GetPrism {
                            sign::At::Prism
                        } else {
                            sign::At::Pack
                        };
                        stopped = Some((at, message.clone()));
                    }
                    if after {
                        self.play_after = None;
                    }
                }
                Some(TaskState::Ended(Ended::Finished(message))) => {
                    self.failed.remove(&r.pack);
                    self.done.insert(r.pack.clone(), message.clone());
                    reload = true;
                    if after {
                        play = self.play_after.take();
                    }
                }
                Some(TaskState::Ended(Ended::Cancelled(message))) => {
                    cancelled |= signs;
                    self.failed.remove(&r.pack);
                    self.done.insert(r.pack.clone(), message.clone());
                    reload = true;
                    if after {
                        self.play_after = None;
                    }
                }
                Some(TaskState::Running) => {}
                None => reload = true,
            }
        }
        self.running
            .retain(|r| cx.tasks.get(r.task).is_some_and(|t| t.running()));
        if let Some((at, why)) = stopped {
            self.sign_failed(at, &why);
        }
        if cancelled {
            self.pressed = None;
        }
        // "Update and play": the update is in, so start the game.
        if let Some(i) = play.as_ref().and_then(|id| self.index_of(id)) {
            self.launch(i);
            // Started once: the sign's press has nothing left to do.
            if self
                .pressed
                .as_ref()
                .is_some_and(|(id, _)| Some(id) == play.as_ref())
            {
                self.pressed = None;
            }
        }
        if reload {
            // Read what's installed (and whether Prism is there) again.
            self.load(cx, true);
        }
        // Pressed, and not let in yet: ask now and then.
        let waiting = self.pressed.is_some()
            && matches!(&self.list, List::Failed(m) if *m == Error::NotApproved.user_message());
        if waiting {
            if self.read_at.elapsed() >= ASK_AGAIN {
                self.load(cx, true);
            }
            cx.egui.request_repaint_after(ASK_AGAIN);
        }
        self.advance(cx);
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
        let subtitle =
            "Modpacks played through Prism Launcher. Each pack gets its own Prism instance; \
                        your other instances are never touched.";
        if kit::page_header(ui, "Minecraft", Some(subtitle), |ui| {
            kit::secondary_button(ui, "Refresh", self.loader.is_none())
        }) {
            *action = Some(Action::Refresh);
        }
        // Once Prism is found and fine there is nothing to do about it, so
        // the card goes away; a small line at the bottom still lets the
        // player point Banada at another copy.
        let prism_ok = self.prism_settled();
        if !prism_ok {
            self.draw_prism(ui, cx, action);
        }
        if let Some(message) = &self.message {
            ui.add_space(space::S);
            ui.label(RichText::new(message).color(kit::pal::amber()));
        }
        ui.add_space(space::XL);

        kit::section_label(ui, "Packs");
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
                ui.label(RichText::new("No Minecraft packs yet.").color(kit::pal::muted()));
            }
            List::Loaded(packs) => {
                // Two abreast where there is room, in reading order.
                let columns = if ui.available_width() >= 1100.0 && packs.len() > 1 {
                    2
                } else {
                    1
                };
                let mut draw = |ui: &mut egui::Ui, column: usize| {
                    for (i, pack) in packs
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| i % columns == column)
                    {
                        self.draw_pack(ui, cx, i, pack, action);
                        ui.add_space(space::S);
                    }
                };
                if columns == 2 {
                    kit::split_wide(ui, 1100.0, 0.5, |ui, side| {
                        draw(ui, usize::from(side == kit::Side::Right))
                    });
                } else {
                    draw(ui, 0);
                }
            }
        }
        if prism_ok {
            self.draw_prism_footer(ui, cx, action);
        }
    }

    /// True when Prism was found, works with this Banada, and nothing about
    /// it needs the player (no download running, no error).
    fn prism_settled(&self) -> bool {
        self.looked
            && self
                .prism
                .as_ref()
                .is_some_and(|p| p.tested() != Some(false))
            && !self.running.iter().any(|r| r.job == Job::GetPrism)
            && !self.failed.contains_key(PRISM_TASK)
    }

    /// The quiet stand-in for the Prism card once Prism is found.
    fn draw_prism_footer(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let Some(prism) = &self.prism else { return };
        ui.add_space(space::L);
        if let Some(done) = self.done.get(PRISM_TASK) {
            ui.label(RichText::new(done).color(kit::pal::mint()));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            let version = prism
                .version
                .as_deref()
                .map(|v| format!(" {v}"))
                .unwrap_or_default();
            ui.label(
                RichText::new(format!("Playing through Prism Launcher{version}"))
                    .color(kit::pal::muted()),
            )
            .on_hover_text(prism.exe.display().to_string());
            if kit::link(ui, "Use another copy", kit::accent(), true) {
                *action = Some(Action::LocatePrism);
            }
            if cx.settings.get().prism_exe.is_some()
                && kit::link(ui, "Find it by itself", kit::accent(), true)
            {
                *action = Some(Action::ForgetPrism);
            }
        });
    }

    fn draw_prism(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let getting = self.running.iter().find(|r| r.job == Job::GetPrism);
        kit::card(ui, |ui| {
            let words = |ui: &mut egui::Ui| {
                ui.label(
                    RichText::new("Prism Launcher")
                        .font(text_strong(14.0))
                        .color(kit::pal::text()),
                );
                match (&self.prism, self.looked) {
                    (_, false) => {
                        ui.label(RichText::new("Looking for it…").color(kit::pal::muted()));
                    }
                    (Some(prism), true) => {
                        let version = prism
                            .version
                            .as_deref()
                            .map(|v| format!("Version {v} · "))
                            .unwrap_or_default();
                        let kind = if prism.portable {
                            "portable copy"
                        } else {
                            "installed"
                        };
                        ui.label(
                            RichText::new(format!("{version}{kind}")).color(kit::pal::text_body()),
                        );
                        ui.label(
                            RichText::new(prism.exe.display().to_string())
                                .font(kit::mono(12.0))
                                .color(kit::pal::muted()),
                        );
                        if prism.tested() == Some(false) {
                            ui.label(
                                RichText::new("Banada wasn't tested with this version of Prism. It should still work; if it doesn't, update Prism.")
                                    .color(kit::pal::amber()),
                            );
                        }
                    }
                    (None, true) => {
                        ui.label(
                            RichText::new("Not found on this PC. Minecraft packs are played through it: get it here, or point Banada at your copy.")
                                .color(kit::pal::text_body()),
                        );
                    }
                }
            };
            let buttons = |ui: &mut egui::Ui| {
                // In the wide row, right to left: the first button added is the rightmost.
                let mut pressed = None;
                if self.looked
                    && self.prism.is_none()
                    && kit::primary_button(ui, "Get Prism Launcher", getting.is_none())
                {
                    pressed = Some(Action::GetPrism);
                }
                if kit::secondary_button(ui, "Locate Prism", true) {
                    pressed = Some(Action::LocatePrism);
                }
                if cx.settings.get().prism_exe.is_some()
                    && kit::link(ui, "Find it by itself", kit::accent(), true)
                {
                    pressed = Some(Action::ForgetPrism);
                }
                pressed
            };
            // Beside the buttons the words would be a thin column: put them over.
            let pressed = if ui.available_width() >= 620.0 {
                kit::split_row(ui, words, buttons).1
            } else {
                words(ui);
                ui.add_space(space::S);
                ui.horizontal_wrapped(buttons).inner
            };
            if pressed.is_some() {
                *action = pressed;
            }
            if let Some(running) = getting {
                self.draw_task(ui, cx, running.task, action);
            }
            if let Some(problem) = self.failed.get(PRISM_TASK) {
                ui.label(RichText::new(problem).color(kit::pal::error()));
            } else if let Some(done) = self.done.get(PRISM_TASK) {
                ui.label(RichText::new(done).color(kit::pal::mint()));
            }
        });
    }

    fn draw_task(&self, ui: &mut egui::Ui, cx: &Cx, task: TaskId, action: &mut Option<Action>) {
        let Some(task) = cx.tasks.get(task) else {
            return;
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
        match task.fraction {
            Some(f) => {
                kit::progress_bar_live(ui, f, ui.available_width());
            }
            None => {
                ui.spinner();
            }
        }
    }

    fn draw_pack(
        &self,
        ui: &mut egui::Ui,
        cx: &Cx,
        i: usize,
        pack: &Pack,
        action: &mut Option<Action>,
    ) {
        let busy = self.running.iter().find(|r| r.pack == pack.entry.id);
        let have_prism = self.prism.is_some();
        kit::card(ui, |ui| {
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
                        match &pack.installed {
                            Installed::Yes {
                                complete: false, ..
                            } => {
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
                    ui.add_space(space::XS);
                    if !pack.entry.description.is_empty() {
                        ui.label(
                            RichText::new(&pack.entry.description).color(kit::pal::text_body()),
                        );
                    }
                    match &pack.info {
                        Ok(info) => {
                            let mut line = info.summary();
                            if let Some(server) = &info.server {
                                line.push_str(&format!(" · joins {server}"));
                            }
                            if let Some(author) = &info.author {
                                line.push_str(&format!(" · by {author}"));
                            }
                            ui.label(RichText::new(line).color(kit::pal::muted()));
                            if let Some(state) =
                                info.server.as_deref().and_then(|s| self.servers.get(s))
                            {
                                ui.horizontal(|ui| {
                                    kit::dot(ui, state.color(), 8.0);
                                    ui.label(
                                        RichText::new(state.text()).color(kit::pal::text_body()),
                                    );
                                });
                            }
                        }
                        Err(message) => {
                            ui.label(RichText::new(message).color(kit::pal::error()));
                        }
                    }
                },
                |ui| {
                    let mut pressed = None;
                    let asking = self
                        .ask_close
                        .as_ref()
                        .is_some_and(|a| a.pack == pack.entry.id);
                    let free = busy.is_none() && !asking && have_prism && pack.info.is_ok();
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
                    // The rest is its tip: nobody reads a paragraph here.
                    let size = pack
                        .changes
                        .as_ref()
                        .map(|c| format!(" \u{b7} {} download", human_size(c.bytes)))
                        .unwrap_or_default();
                    let files = pack
                        .changes
                        .as_ref()
                        .map(|c| format!("{}. ", c.summary()))
                        .unwrap_or_default();
                    ui.label(RichText::new(format!("You have {version}{size}")).color(kit::accent())).on_hover_text(format!(
                        "{files}Your worlds and anything you added stay; files from the pack you changed are backed up and replaced."
                    ));
                    if let Some(notes) = &pack.entry.notes {
                        ui.label(
                            RichText::new(format!("What's new: {notes}")).color(kit::pal::text()),
                        );
                    }
                }
                Installed::Damaged => {
                    ui.label(
                        RichText::new("Banada's record of this install can't be read. Installing again puts things right.")
                            .color(kit::pal::text_body()),
                    );
                }
                _ => {}
            }
            if !have_prism && self.looked {
                ui.label(
                    RichText::new("Needs Prism Launcher (see above).").color(kit::pal::muted()),
                );
            }
            if let Some(running) = busy {
                self.draw_task(ui, cx, running.task, action);
            }
            if self
                .checking
                .as_ref()
                .is_some_and(|c| c.pack == pack.entry.id)
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Checking your settings…").color(kit::pal::text_body()));
                });
            }
            if let Some(choice) = self.choice.as_ref().filter(|c| c.pack == pack.entry.id) {
                draw_choice(ui, choice, action);
            }
            if let Some(ask) = self.ask_close.as_ref().filter(|a| a.pack == pack.entry.id) {
                draw_ask_close(ui, ask, action);
            }
            if let Some(problem) = self.failed.get(&pack.entry.id) {
                ui.label(RichText::new(problem).color(kit::pal::error()));
            } else if let Some(done) = self.done.get(&pack.entry.id) {
                ui.label(RichText::new(done).color(kit::pal::mint()));
            }
            let installed = matches!(pack.installed, Installed::Yes { .. });
            if installed && busy.is_none() && self.choice.is_none() && self.ask_close.is_none() {
                ui.add_space(space::XS);
                if self.confirm_remove.as_deref() == Some(pack.entry.id.as_str()) {
                    let ((), (keep, remove)) = kit::split_row(
                        ui,
                        |ui| {
                            ui.label(
                                RichText::new("Remove this pack's files? Your worlds and anything you added stay.")
                                    .color(kit::pal::text_body()),
                            );
                        },
                        |ui| {
                            let keep = kit::link(ui, "Keep it", kit::accent(), true);
                            ui.add_space(space::S);
                            (keep, kit::small_button(ui, "Yes, remove", true))
                        },
                    );
                    if remove {
                        *action = Some(Action::ConfirmRemove(i));
                    } else if keep {
                        *action = Some(Action::CancelRemove);
                    }
                } else if self.confirm_repair.as_deref() == Some(pack.entry.id.as_str()) {
                    draw_repair(ui, i, action);
                } else {
                    ui.add_space(space::XS);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::L;
                        if have_prism && kit::link(ui, "Open instance folder", kit::accent(), true) {
                            *action = Some(Action::OpenFolder(i));
                        }
                        // An unfinished or older install is put right by its own button.
                        let whole = matches!(&pack.installed, Installed::Yes { version, complete: true } if *version == pack.version);
                        if have_prism && whole && pack.info.is_ok() && kit::link(ui, "Repair", kit::accent(), true) {
                            *action = Some(Action::Repair(i));
                        }
                        if kit::link(ui, "Remove", kit::accent(), true) {
                            *action = Some(Action::Remove(i));
                        }
                    });
                }
            }
        });
    }
}

/// Repair was pressed: say what it does, and offer the bigger one too.
fn draw_repair(ui: &mut egui::Ui, i: usize, action: &mut Option<Action>) {
    ui.add_space(space::S);
    ui.separator();
    ui.label(
        RichText::new("Game crashing or acting strange?")
            .font(text_strong(14.0))
            .color(kit::pal::text()),
    );
    ui.label(
        RichText::new(
            "Banada checks every file of this pack and puts back the ones that are missing or damaged. \
             Your worlds, screenshots and settings stay as they are.",
        )
        .color(kit::pal::text_body()),
    );
    ui.label(
        RichText::new(
            "Still broken after that? Reset the settings too: keybinds, video and mod settings go back to the \
             pack's. Banada keeps a copy of yours.",
        )
        .color(kit::pal::muted()),
    );
    ui.add_space(space::XS);
    ui.horizontal(|ui| {
        if kit::primary_button(ui, "Repair", true) {
            *action = Some(Action::ConfirmRepair(i, false));
        }
        if kit::secondary_button(ui, "Repair and reset settings", true) {
            *action = Some(Action::ConfirmRepair(i, true));
        }
        if kit::link(ui, "Not now", kit::accent(), true) {
            *action = Some(Action::CancelRepair);
        }
    });
}

/// Prism is open: ask before Banada closes it for them.
fn draw_ask_close(ui: &mut egui::Ui, ask: &AskClose, action: &mut Option<Action>) {
    let (what, button) = match ask.job {
        Job::Remove => ("remove this pack", "Close Prism and remove"),
        Job::Repair => ("repair this pack", "Close Prism and repair"),
        _ => ("install this pack", "Close Prism and continue"),
    };
    ui.add_space(space::S);
    ui.separator();
    ui.label(
        RichText::new("Prism Launcher is open")
            .font(text_strong(14.0))
            .color(kit::pal::text()),
    );
    ui.label(
        RichText::new(format!(
            "Banada has to close Prism to {what}, because Prism changes its instances while it's open. \
             Close Prism now? If Minecraft is running, close the game first."
        ))
        .color(kit::pal::text_body()),
    );
    ui.horizontal(|ui| {
        if kit::primary_button(ui, button, true) {
            *action = Some(Action::CloseAndContinue);
        }
        if kit::secondary_button(ui, "Not now", true) {
            *action = Some(Action::CancelClose);
        }
    });
}

/// The settings a player changed, before an update: each one is a row with
/// a KEEP MINE | REPLACE switch. Replaced ones take the pack's version
/// (theirs is backed up), kept ones stay as they are.
fn draw_choice(ui: &mut egui::Ui, choice: &Choice, action: &mut Option<Action>) {
    ui.add_space(space::S);
    ui.separator();
    ui.label(
        RichText::new("You've changed some settings since this pack was installed")
            .font(text_strong(14.0))
            .color(kit::pal::text()),
    );
    ui.label(
        RichText::new(
            "Replaced files get the pack's new version (Banada keeps a copy of yours). Keep the ones you want \
             as they are, like your keybinds. Mods and everything else always update.",
        )
        .color(kit::pal::text_body()),
    );
    ui.horizontal(|ui| {
        if kit::link(
            ui,
            "Replace all",
            kit::accent(),
            choice.files.iter().any(|f| !f.1),
        ) {
            *action = Some(Action::TickAllSettings(true));
        }
        if kit::link(
            ui,
            "Keep all of mine",
            kit::accent(),
            choice.files.iter().any(|f| f.1),
        ) {
            *action = Some(Action::TickAllSettings(false));
        }
    });
    ui.add_space(space::XS);
    for (n, (path, replace)) in choice.files.iter().enumerate() {
        let (name, hint) = setting_parts(path);
        ui.add_space(space::S);
        let ((), picked) = kit::split_row(
            ui,
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new(name)
                        .font(kit::mono(14.0))
                        .color(kit::pal::text()),
                );
                if let Some(hint) = hint {
                    ui.label(
                        RichText::new(hint)
                            .font(kit::text(13.0))
                            .color(kit::pal::muted()),
                    );
                }
            },
            |ui| {
                kit::segmented(
                    ui,
                    ["Keep mine", "Replace"],
                    usize::from(*replace),
                    [kit::pal::mint(), kit::pal::amber()],
                    true,
                )
            },
        );
        if let Some(side) = picked {
            *action = Some(Action::TickSetting(n, side == 1));
        }
        ui.add_space(space::S);
        kit::divider(ui);
    }
    ui.add_space(space::M);
    kit::dashed_note(
        ui,
        "Never touched",
        "Your worlds, maps, waypoints, backups, screenshots and command history stay yours.",
    );
    ui.add_space(space::S);
    ui.horizontal(|ui| {
        let replacing = choice.files.iter().filter(|f| f.1).count();
        let kept = choice.files.len() - replacing;
        let label = if kept == 0 {
            "Update".to_owned()
        } else {
            format!("Update, keeping {}", plural(kept, "of my files"))
        };
        if kit::primary_button(ui, &label, true) {
            *action = Some(Action::UpdateChosen);
        }
        if kit::secondary_button(ui, "Not now", true) {
            *action = Some(Action::CancelUpdate);
        }
    });
}

/// A settings file's path as a player knows it (inside the game folder),
/// and what it holds for the well-known ones.
fn setting_parts(path: &str) -> (&str, Option<&'static str>) {
    let inner = path
        .strip_prefix(".minecraft/")
        .or_else(|| path.strip_prefix("minecraft/"))
        .unwrap_or(path);
    let hint = match inner.to_ascii_lowercase().as_str() {
        "options.txt" => Some("Keybinds, video and sound"),
        "optionsof.txt" => Some("OptiFine settings"),
        "optionsshaders.txt" => Some("Shader settings"),
        "servers.dat" => Some("Server list"),
        _ => None,
    };
    (inner, hint)
}

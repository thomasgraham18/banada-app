//! The background thread that does all network and disk work.
//!
//! The UI thread and this thread talk only through two channels:
//!   UI  --Command-->  worker
//!   UI  <--Event----  worker
//! plus one shared `AtomicBool` the UI sets to cancel a download.
//! Nothing else is shared, so there are no locks to get wrong. After every
//! event the worker asks egui to repaint, so the UI wakes up promptly even
//! though it isn't polling.

use std::{
    cell::Cell,
    collections::BTreeMap,
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{
        atomic::AtomicBool,
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    catalog::{CatalogEntry, Experience},
    detect,
    install::{self, InstallContext, Progress},
    manifest::{Location, LocationKind, Manifest},
    net::Server,
    paths::{Places, System},
    receipt::{self, Receipt, ReceiptState},
    uninstall, verify, Error,
};
use banada_ui::plural;
use eframe::egui;

pub use crate::services::SERVER_URL;

// ------------------------------------------------------------ Messages ---

/// A folder the player picked for one location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub path: PathBuf,
    /// The player said "use it anyway" although the folder lacks the
    /// location's verify file.
    pub force: bool,
}

impl Pick {
    pub fn new(path: PathBuf) -> Self {
        Pick { path, force: false }
    }
}

/// The folders picked so far for one install, by location key.
pub type Picks = BTreeMap<String, Pick>;

/// What the UI asks the worker to do.
pub enum Command {
    /// Load the list. `quiet`: a background re-check after new content
    /// showed up; a failure then changes nothing on screen.
    Refresh {
        quiet: bool,
    },
    /// `picks` holds every folder the player picked so far for this install
    /// (an install can ask more than once: one round per location).
    Install {
        game: CatalogEntry,
        picks: Picks,
    },
    Uninstall {
        view: GameView,
    },
    /// Set aside a damaged install record so the mod can be installed again.
    Repair {
        view: GameView,
    },
    /// Check every installed file and put back what's missing or changed.
    CheckFiles {
        view: GameView,
    },
}

/// What the UI needs to know about one game.
#[derive(Clone)]
pub struct GameView {
    pub entry: CatalogEntry,
    /// Newest version on the server (`None` if its manifest couldn't be loaded).
    pub latest: Option<String>,
    pub installed: Option<Installed>,
    /// Details from the manifest (`None` if it couldn't be loaded).
    pub info: Option<PackInfo>,
    /// The chosen folders (game folder, `ask` folders) we know of, in
    /// location key order. One the installer couldn't find is left out.
    pub folders: Vec<FoundFolder>,
    /// What updating to `latest` changes (only when an older version is
    /// installed and its record could be read).
    pub changes: Option<Changes>,
}

/// What an update changes compared with what's installed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    /// What has to be downloaded: files whose content isn't installed
    /// already (the installer copies the others from the installed files).
    pub bytes: u64,
}

impl Changes {
    /// "2 files changed, 1 added, 1 removed" (only the parts that apply).
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.changed > 0 {
            parts.push(format!("{} changed", plural(self.changed, "file")));
        }
        if self.added > 0 {
            parts.push(if parts.is_empty() {
                format!("{} added", plural(self.added, "file"))
            } else {
                format!("{} added", self.added)
            });
        }
        if self.removed > 0 {
            parts.push(if parts.is_empty() {
                format!("{} removed", plural(self.removed, "file"))
            } else {
                format!("{} removed", self.removed)
            });
        }
        if parts.is_empty() {
            "No files change".into()
        } else {
            parts.join(", ")
        }
    }
}

/// Compare an install record with a newer manifest. Files are matched by
/// location and path (case doesn't matter on Windows).
pub fn changes(installed: &Receipt, manifest: &Manifest) -> Changes {
    use std::collections::{HashMap, HashSet};
    let key = |location: &str, path: &str| (location.to_lowercase(), path.to_lowercase());
    let old: HashMap<_, _> = installed
        .files
        .iter()
        .map(|f| (key(&f.location, f.path.as_str()), f.installed_sha256))
        .collect();
    let have: HashSet<_> = installed.files.iter().map(|f| f.installed_sha256).collect();
    let mut c = Changes::default();
    let mut new_keys = HashSet::new();
    let mut counted = HashSet::new();
    for f in &manifest.files {
        let k = key(&f.location, f.path.as_str());
        match old.get(&k) {
            None => c.added += 1,
            Some(hash) if *hash != f.sha256 => c.changed += 1,
            Some(_) => {}
        }
        new_keys.insert(k);
        // Each new blob is downloaded once, however many files use it.
        if !have.contains(&f.sha256) && counted.insert(f.sha256) {
            c.bytes = c.bytes.saturating_add(f.size);
        }
    }
    c.removed = old.keys().filter(|k| !new_keys.contains(*k)).count();
    c
}

impl GameView {
    /// The game folder, if the pack has one and we know where it is.
    pub fn game_dir(&self) -> Option<&FoundFolder> {
        self.folders.iter().find(|f| f.is_game)
    }
}

#[derive(Clone)]
pub struct PackInfo {
    pub description: String,
    pub file_count: usize,
    pub size: u64,
    /// Does the pack put files in a game folder? If not, no game folder
    /// is looked for or asked for.
    pub needs_game: bool,
    /// Keys of the `game` locations that hold files (usually just one).
    pub game_locations: Vec<String>,
    /// Where the files go, short, e.g. "game folder + appdata\Foo".
    pub installs_to: String,
    /// The game's Steam app id, if a game location names one (for Play).
    pub steam_app_id: Option<u32>,
}

/// How we came to know a folder (shown next to the path).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DirSource {
    /// Found by looking at the player's Steam library.
    Auto,
    /// Remembered from an earlier install.
    Saved,
    /// Chosen by the player.
    Manual,
}

/// A chosen location's folder, and how we found it.
#[derive(Clone, Debug)]
pub struct FoundFolder {
    pub key: String,
    /// True for a `game` location.
    pub is_game: bool,
    pub path: PathBuf,
    pub source: DirSource,
}

/// Why the player is being asked (again) for a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickProblem {
    /// The picked folder can't be used at all (gone, or not a full path).
    /// The player must pick another one.
    NotAFolder,
    /// The picked folder lacks `file` (the location's verify file, with
    /// backslashes). The player may use `folder` anyway.
    MissingFile { file: String, folder: PathBuf },
}

/// "Please pick the folder for this location."
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderAsk {
    /// The location's key in the pack (what the pick is stored under).
    pub key: String,
    /// Readable name: "game folder" for a game location, else the key.
    pub label: String,
    pub is_game: bool,
    /// What to tell the player (`Location::picker_hint`).
    pub hint: String,
    /// `None` when nothing was picked yet (the installer just couldn't find it).
    pub problem: Option<PickProblem>,
}

impl PackInfo {
    fn of(m: &Manifest) -> Self {
        let game_locations: Vec<String> = m
            .used_locations()
            .filter(|(_, l)| l.kind == LocationKind::Game)
            .map(|(k, _)| k.clone())
            .collect();
        PackInfo {
            description: m.description.clone(),
            file_count: m.files.len(),
            size: m.total_size(),
            needs_game: !game_locations.is_empty(),
            steam_app_id: m
                .used_locations()
                .filter(|(_, l)| l.kind == LocationKind::Game)
                .find_map(|(_, l)| l.steam_app_id),
            game_locations,
            installs_to: installs_to(m),
        }
    }
}

/// A short, terminal-style summary of where a pack's files go: "game folder"
/// first (the UI relies on that), then the other locations in key order,
/// e.g. "documents\My Games\X", "appdata\Foo", "steam workshop\<app id>\<folder>".
fn installs_to(m: &Manifest) -> String {
    let (games, others): (Vec<_>, Vec<_>) = m
        .used_locations()
        .partition(|(_, l)| l.kind == LocationKind::Game);
    let mut parts: Vec<String> = games
        .into_iter()
        .chain(others)
        .map(|(key, location)| place_name(key, location))
        .collect();
    // Two game locations would otherwise read "game folder + game folder".
    parts.dedup();
    parts.join(" + ")
}

/// How `installs_to` names one location.
fn place_name(key: &str, location: &Location) -> String {
    let clean = |s: &str| {
        let s = s.trim().trim_matches('/');
        (!s.is_empty()).then(|| s.replace('/', "\\"))
    };
    let mut parts: Vec<String> = match location.kind {
        LocationKind::Game => return "game folder".into(),
        // These have no useful general name, so the pack's own name for them.
        LocationKind::Ask | LocationKind::Custom => return key.to_owned(),
        // The Workshop folder is per game: its app id comes before the item folder.
        LocationKind::SteamWorkshop => vec![
            "steam workshop".into(),
            location
                .steam_app_id
                .map_or_else(String::new, |id| id.to_string()),
        ],
        kind => vec![kind.label().to_lowercase()],
    };
    parts.extend(location.folder.as_deref().and_then(clean));
    parts.retain(|p| !p.is_empty());
    parts.join("\\")
}

#[derive(Clone)]
pub struct Installed {
    pub version: String,
    /// False if an earlier install was interrupted.
    pub complete: bool,
    /// The install record on disk can't be read (`version` is empty then).
    pub damaged: bool,
}

/// What the worker tells the UI.
pub enum Event {
    /// Result of a refresh: the game list, or a friendly error message.
    /// `quiet` as in `Command::Refresh`.
    Games {
        result: Result<Vec<GameView>, String>,
        quiet: bool,
    },
    Progress {
        game_id: String,
        progress: Progress,
    },
    /// A folder is needed: it couldn't be found automatically, or the
    /// player's pick was wrong. Nothing was changed.
    NeedFolder {
        game_id: String,
        ask: FolderAsk,
    },
    /// An install/uninstall finished; carries the game's new state.
    Finished {
        view: Box<GameView>,
        message: String,
    },
    /// Something failed. `game_id` is empty if no particular game is involved.
    /// `installed_now` is what's recorded on disk after the failure (a failed
    /// install may have been rolled back), so the UI never shows stale status.
    Failed {
        game_id: String,
        message: String,
        installed_now: Option<Installed>,
        /// The player cancelled; not really an error, so show it gently.
        cancelled: bool,
    },
}

// -------------------------------------------------------------- Handle ---

/// What the UI thread holds on to.
pub struct Handle {
    pub commands: Sender<Command>,
    pub events: Receiver<Event>,
    pub cancel: Arc<AtomicBool>,
}

pub fn spawn(egui_ctx: egui::Context) -> Handle {
    let (cmd_tx, cmd_rx) = mpsc::channel::<Command>();
    let (event_tx, event_rx) = mpsc::channel::<Event>();
    let cancel = Arc::new(AtomicBool::new(false));

    let worker = Worker {
        events: event_tx,
        egui_ctx,
        cancel: cancel.clone(),
    };
    thread::Builder::new()
        .name("worker".into())
        .spawn(move || {
            // Ends when the UI drops its Sender (the app is closing).
            for cmd in cmd_rx {
                let game_id = match &cmd {
                    Command::Refresh { .. } => String::new(),
                    Command::Install { game, .. } => game.id.clone(),
                    Command::Uninstall { view }
                    | Command::Repair { view }
                    | Command::CheckFiles { view } => view.entry.id.clone(),
                };
                let quiet = matches!(cmd, Command::Refresh { quiet: true });
                // A bug in the worker must not leave the UI stuck on "working...".
                if catch_unwind(AssertUnwindSafe(|| worker.handle(cmd))).is_err() {
                    if quiet {
                        // Nobody is waiting on a background re-check.
                        worker.send(Event::Games {
                            result: Err(String::new()),
                            quiet,
                        });
                        continue;
                    }
                    worker.send(Event::Failed {
                        installed_now: current_installed(&game_id),
                        game_id,
                        message: "Something unexpected went wrong. Please try again, and tell \
                                  the person who runs the server if it keeps happening."
                            .into(),
                        cancelled: false,
                    });
                }
            }
        })
        .expect("could not start the worker thread");

    Handle {
        commands: cmd_tx,
        events: event_rx,
        cancel,
    }
}

// -------------------------------------------------------------- Worker ---

struct Worker {
    events: Sender<Event>,
    egui_ctx: egui::Context,
    cancel: Arc<AtomicBool>,
}

/// How an install attempt ended, when it didn't fail.
enum InstallOutcome {
    Installed(Box<GameView>),
    NeedFolder(Box<FolderAsk>),
}

impl Worker {
    fn send(&self, event: Event) {
        // If the UI is gone the send fails; nothing useful to do then.
        let _ = self.events.send(event);
        self.egui_ctx.request_repaint();
    }

    fn handle(&self, cmd: Command) {
        match cmd {
            Command::Refresh { quiet } => self.refresh(quiet),
            Command::Install { game, picks } => {
                let id = game.id.clone();
                let action = if current_installed(&id).is_some() {
                    "update"
                } else {
                    "install"
                };
                let version = game.version.clone();
                match self.install(game, picks) {
                    Ok(InstallOutcome::Installed(view)) => {
                        crate::services::report::outcome(action, &id, &version, None);
                        let message = format!(
                            "Installed version {}.",
                            view.installed.as_ref().map_or("", |i| i.version.as_str())
                        );
                        self.send(Event::Finished { view, message });
                    }
                    Ok(InstallOutcome::NeedFolder(ask)) => {
                        self.send(Event::NeedFolder {
                            game_id: id,
                            ask: *ask,
                        });
                    }
                    Err(e) => {
                        if !matches!(e, Error::Cancelled) {
                            crate::services::report::outcome(
                                action,
                                &id,
                                &version,
                                Some(&e.user_message()),
                            );
                        }
                        self.fail(id, e)
                    }
                }
            }
            Command::Uninstall { view } => {
                let id = view.entry.id.clone();
                let result = self.uninstall(&id);
                let error = result.as_ref().err().map(Error::user_message);
                crate::services::report::outcome("remove", &id, "", error.as_deref());
                match result {
                    Ok(message) => {
                        let view = Box::new(GameView {
                            installed: None,
                            changes: None,
                            ..view
                        });
                        self.send(Event::Finished { view, message });
                    }
                    Err(e) => self.fail(id, e),
                }
            }
            Command::Repair { view } => {
                let id = view.entry.id.clone();
                let result =
                    crate::services::dirs::data_dir().and_then(|dir| receipt::set_aside(&dir, &id));
                match result {
                    Ok(_) => {
                        let view = Box::new(GameView {
                            installed: None,
                            changes: None,
                            ..view
                        });
                        let message =
                            "The damaged record was set aside. You can install the mod again now."
                                .to_string();
                        self.send(Event::Finished { view, message });
                    }
                    Err(e) => self.fail(id, e),
                }
            }
            Command::CheckFiles { view } => {
                let id = view.entry.id.clone();
                let version = view.entry.version.clone();
                let damaged = match self.damaged(&id) {
                    Ok(damaged) => damaged,
                    Err(e) => return self.fail(id, e),
                };
                if damaged == 0 {
                    let message =
                        "Every file is as it should be. Nothing had to be repaired.".to_owned();
                    return self.send(Event::Finished {
                        view: Box::new(view),
                        message,
                    });
                }
                match self.install(view.entry, Picks::new()) {
                    Ok(InstallOutcome::Installed(view)) => {
                        crate::services::report::outcome("repair", &id, &version, None);
                        self.send(Event::Finished {
                            view,
                            message: format!("Repaired: {} put back.", plural(damaged, "file")),
                        });
                    }
                    Ok(InstallOutcome::NeedFolder(ask)) => self.send(Event::NeedFolder {
                        game_id: id,
                        ask: *ask,
                    }),
                    Err(e) => {
                        if !matches!(e, Error::Cancelled) {
                            crate::services::report::outcome(
                                "repair",
                                &id,
                                &version,
                                Some(&e.user_message()),
                            );
                        }
                        self.fail(id, e)
                    }
                }
            }
        }
    }

    /// How many of a pack's installed files are missing or changed.
    fn damaged(&self, id: &str) -> Result<usize, Error> {
        let data_dir = crate::services::dirs::data_dir()?;
        let Some(receipt) = receipt::load(&data_dir, id)? else {
            return Ok(0);
        };
        let drift = verify::check(&receipt, &self.cancel, &|_, _| ())?;
        Ok(drift.missing.len() + drift.changed.len())
    }

    /// Report a failed operation, re-reading what's on disk so the UI is never stale.
    fn fail(&self, game_id: String, e: Error) {
        // The technical detail goes to the log only; the player sees
        // `user_message()`.
        if !matches!(e, Error::Cancelled) {
            crate::services::log::error(format!("mods: {game_id}: {e}"));
        }
        self.send(Event::Failed {
            installed_now: current_installed(&game_id),
            cancelled: matches!(e, Error::Cancelled),
            message: e.user_message(),
            game_id,
        });
    }

    fn refresh(&self, quiet: bool) {
        let result = (|| -> Result<Vec<GameView>, Error> {
            let server = crate::services::server_for_lists()?;
            let catalog = server.fetch_catalog()?;
            let games: Vec<CatalogEntry> = catalog.of(&Experience::Mods).cloned().collect();
            Ok(games
                .into_iter()
                .map(|g| self.view_for(&server, g))
                .collect())
        })();
        let result = result.map_err(|e| {
            crate::services::log::error(format!("mods: loading the games list: {e}"));
            e.user_message()
        });
        self.send(Event::Games { result, quiet });
    }

    /// Combine what the server offers with what's recorded as installed.
    fn view_for(&self, server: &Server, entry: CatalogEntry) -> GameView {
        let manifest = server.fetch_manifest_for(&entry).ok().map(|(m, _)| m);
        let installed = current_installed(&entry.id);
        // A damaged receipt can't tell us where things are; detection can.
        let previous = crate::services::dirs::data_dir()
            .and_then(|dir| receipt::load(&dir, &entry.id))
            .ok()
            .flatten();
        let folders = manifest
            .as_ref()
            // A pretend friend isn't shown where this PC's games are.
            .filter(|_| !crate::services::pretend::on())
            .map(|m| known_folders(m, previous.as_ref(), &detect::detect_game))
            .unwrap_or_default();
        let changes = match (&previous, &manifest) {
            (Some(r), Some(m)) if r.version != m.version => Some(changes(r, m)),
            _ => None,
        };
        GameView {
            entry,
            changes,
            latest: manifest.as_ref().map(|m| m.version.clone()),
            info: manifest.as_ref().map(PackInfo::of),
            installed,
            folders,
        }
    }

    fn install(&self, game: CatalogEntry, picks: Picks) -> Result<InstallOutcome, Error> {
        // The cancel flag is cleared by the UI thread before it sends the
        // command; clearing it here could erase a Cancel pressed meanwhile.
        let data_dir = crate::services::dirs::data_dir()?;
        let server = crate::services::server()?;
        let (manifest, manifest_hash) = server.fetch_manifest_for(&game)?;
        let previous = receipt::load(&data_dir, &manifest.id)?;

        // Debug builds only: `BANADA_GAME_DIR` stands in for the folder picker.
        #[cfg(debug_assertions)]
        let picks = with_debug_game_dir(&manifest, picks);

        // A pretend friend's packs never go near a game on this PC: every
        // folder, of whatever kind, is one below their own.
        let (places, folders) = if let Some(folder) = crate::services::pretend::folder() {
            (
                pretend_places(&manifest, &folder.join("games").join(&manifest.id))?,
                Vec::new(),
            )
        } else {
            // Every game/ask folder must be known before anything is downloaded.
            let folders =
                match choose_folders(&manifest, &picks, previous.as_ref(), &detect::detect_game) {
                    Ok(folders) => folders,
                    Err(ask) => return Ok(InstallOutcome::NeedFolder(ask)),
                };
            let chosen: BTreeMap<String, PathBuf> = folders
                .iter()
                .map(|f| (f.key.clone(), f.path.clone()))
                .collect();
            // Core finds every other kind of location (Documents, Workshop, ...) itself.
            (
                Places::for_manifest(&manifest, &System::real(), &chosen)?,
                folders,
            )
        };

        // Progress arrives for every 64 KB chunk; only forward ~20 per second.
        let last_sent = Cell::new(Instant::now() - Duration::from_secs(1));
        let game_id = game.id.clone();
        let on_progress = |p: Progress| {
            // Only mid-download updates are throttled; the rest are rare milestones.
            let chatty = matches!(&p, Progress::Downloading { done, total, .. } if done < total);
            if !chatty || last_sent.get().elapsed() >= Duration::from_millis(50) {
                last_sent.set(Instant::now());
                self.send(Event::Progress {
                    game_id: game_id.clone(),
                    progress: p,
                });
            }
            debug_pause();
        };
        let ctx = InstallContext {
            places: &places,
            data_dir: &data_dir,
            blobs: &server,
            cancel: &self.cancel,
            on_progress: &on_progress,
        };
        let receipt = install::install(&ctx, &manifest, manifest_hash, previous)?;

        Ok(InstallOutcome::Installed(Box::new(GameView {
            entry: game,
            latest: Some(manifest.version.clone()),
            info: Some(PackInfo::of(&manifest)),
            folders,
            changes: None,
            installed: Some(Installed {
                version: receipt.version,
                complete: true,
                damaged: false,
            }),
        })))
    }

    fn uninstall(&self, game_id: &str) -> Result<String, Error> {
        let data_dir = crate::services::dirs::data_dir()?;
        let Some(receipt) = receipt::load(&data_dir, game_id)? else {
            return Ok("This mod isn't installed.".into());
        };
        // The folders come from the receipt alone, never the manifest.
        let report = uninstall::uninstall(&data_dir, &receipt)?;

        let mut message = String::from("Mod removed.");
        if report.restored > 0 {
            message.push_str(" Your original files were put back.");
        }
        if !report.kept_modified.is_empty() {
            message.push_str(&format!(
                " {} file(s) you had changed since installing were left alone.",
                report.kept_modified.len()
            ));
        }
        if !report.folder_missing.is_empty() {
            message.push_str(&format!(
                " {} file(s) are in a folder that's gone or can't be reached right now (maybe a \
                 drive that isn't plugged in), so they weren't touched.",
                report.folder_missing.len()
            ));
        }
        Ok(message)
    }
}

/// Debug builds only: `BANADA_GAME_DIR` acts as the player's pick for every
/// game location they haven't picked a folder for.
#[cfg(debug_assertions)]
fn with_debug_game_dir(manifest: &Manifest, mut picks: Picks) -> Picks {
    if let Some(dir) = std::env::var_os("BANADA_GAME_DIR").map(PathBuf::from) {
        for (key, _) in manifest
            .used_locations()
            .filter(|(_, l)| l.kind == LocationKind::Game)
        {
            picks
                .entry(key.clone())
                .or_insert_with(|| Pick::new(dir.clone()));
        }
    }
    picks
}

/// Debug builds only: `BANADA_SLOW_MS=700` pauses after every progress event so
/// the install page can be looked at (or screenshotted) state by state.
fn debug_pause() {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("BANADA_SLOW_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        thread::sleep(Duration::from_millis(ms));
    }
}

/// What the install record on disk says about a game right now.
fn current_installed(game_id: &str) -> Option<Installed> {
    let loaded = crate::services::dirs::data_dir().and_then(|dir| receipt::load(&dir, game_id));
    match loaded {
        Ok(receipt) => receipt.map(|r| Installed {
            version: r.version,
            complete: r.state == ReceiptState::Complete,
            damaged: false,
        }),
        // An unreadable record means the player is stuck unless we say so.
        Err(Error::Receipt(_)) => Some(Installed {
            version: String::new(),
            complete: false,
            damaged: true,
        }),
        // Other problems (e.g. no data folder) look like "not installed".
        Err(_) => None,
    }
}

// ------------------------------------------------------- Choosing folders ---
//
// These functions don't touch the network, and game detection is passed in
// (`detect`), so tests can run them with temp folders and a fake Steam.

/// Finds a game folder on this PC (`detect::detect_game` for real use).
type Detect<'a> = &'a dyn Fn(&Location) -> Option<PathBuf>;

/// The folder for every chosen (`game`/`ask`) location the pack puts files
/// in, in key order. `Err` asks the player for the first one that's missing,
/// so a pack with several is asked about them one round at a time.
/// Every location of `manifest` as a folder of its own below `root`.
fn pretend_places(manifest: &Manifest, root: &std::path::Path) -> Result<Places, Error> {
    let mut places = Places::default();
    for (i, (key, _)) in manifest.used_locations().enumerate() {
        // Numbered: a key is the manifest's word, not a folder name.
        let dir = root.join(i.to_string());
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        places = places.with(key, dir);
    }
    Ok(places)
}

fn choose_folders(
    manifest: &Manifest,
    picks: &Picks,
    previous: Option<&Receipt>,
    detect: Detect,
) -> Result<Vec<FoundFolder>, Box<FolderAsk>> {
    manifest
        .used_locations()
        .filter(|(_, l)| l.kind.is_chosen())
        .map(|(key, location)| choose_folder(key, location, picks.get(key), previous, detect))
        .collect()
}

/// The chosen folders we can find without asking (for the library view).
/// One that would need the player is simply left out.
fn known_folders(
    manifest: &Manifest,
    previous: Option<&Receipt>,
    detect: Detect,
) -> Vec<FoundFolder> {
    manifest
        .used_locations()
        .filter(|(_, l)| l.kind.is_chosen())
        .filter_map(|(key, location)| choose_folder(key, location, None, previous, detect).ok())
        .collect()
}

/// One chosen location's folder. In order:
/// 1. The player's pick, if it's a real folder and has the verify file (or
///    the player said "use it anyway"). A bad pick is never skipped
///    silently: the player is asked again and told why.
/// 2. The folder from the last install, if it's still there with the verify file.
/// 3. For a game: wherever Steam says it is.
/// 4. Otherwise: ask.
fn choose_folder(
    key: &str,
    location: &Location,
    pick: Option<&Pick>,
    previous: Option<&Receipt>,
    detect: Detect,
) -> Result<FoundFolder, Box<FolderAsk>> {
    let is_game = location.kind == LocationKind::Game;
    let found = |path: PathBuf, source| FoundFolder {
        key: key.to_owned(),
        is_game,
        path,
        source,
    };
    // Boxed because it's much bigger than the `Ok` side (clippy's `result_large_err`).
    let ask = |problem| {
        Box::new(FolderAsk {
            key: key.to_owned(),
            label: if is_game {
                "game folder".into()
            } else {
                key.to_owned()
            },
            is_game,
            hint: location.picker_hint(key),
            problem,
        })
    };

    if let Some(pick) = pick {
        if !detect::is_usable_folder(&pick.path) {
            // Can't be overruled: there is nothing there to install into.
            return Err(ask(Some(PickProblem::NotAFolder)));
        }
        if pick.force || detect::has_verify_file(location, &pick.path) {
            return Ok(found(pick.path.clone(), DirSource::Manual));
        }
        // `has_verify_file` is only false when there is a verify file.
        let file = location
            .verify_file
            .as_ref()
            .map_or_else(String::new, |v| v.as_str().replace('/', "\\"));
        return Err(ask(Some(PickProblem::MissingFile {
            file,
            folder: pick.path.clone(),
        })));
    }

    // Saved and detected folders are only used silently if they check out.
    let saved = previous
        .and_then(|r| r.location(key))
        .filter(|dir| detect::is_usable_folder(dir) && detect::has_verify_file(location, dir))
        .map(|dir| found(dir.to_path_buf(), DirSource::Saved));
    let detected = || {
        is_game
            .then(|| detect(location))
            .flatten()
            .filter(|dir| detect::is_usable_folder(dir) && detect::has_verify_file(location, dir))
            .map(|dir| found(dir, DirSource::Auto))
    };
    saved.or_else(detected).ok_or_else(|| ask(None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::manifest::Sha256;
    use std::path::Path;

    /// An install record of these files (location, path, content).
    fn receipt_of(files: &[(&str, &str, &[u8])]) -> Receipt {
        let mut r = Receipt::new("p", "g", "1.0.0", Sha256::of_bytes(b"m"), 0);
        for (location, path, bytes) in files {
            r.files.push(receipt::ReceiptFile {
                location: (*location).into(),
                path: banada_core::manifest::RelPath::new(*path).unwrap(),
                resolved_path: PathBuf::new(),
                installed_sha256: Sha256::of_bytes(bytes),
                size: bytes.len() as u64,
                previous: None,
            });
        }
        r
    }

    fn manifest_of(files: &[(&str, &str, &[u8])]) -> Manifest {
        let entries: Vec<String> = files
            .iter()
            .map(|(location, path, bytes)| {
                format!(
                    r#"{{"location":"{location}","path":"{path}","sha256":"{}","size":{}}}"#,
                    Sha256::of_bytes(bytes),
                    bytes.len()
                )
            })
            .collect();
        parse(&format!(
            r#"{{"schema_version":3,"id":"p","game_id":"g","name":"P","version":"2.0.0",
                "locations":{{"GAME":{{"kind":"game"}},"DOCS":{{"kind":"documents"}}}},"files":[{}]}}"#,
            entries.join(",")
        ))
    }

    #[test]
    fn an_update_counts_changes_and_only_new_content_to_download() {
        let old = receipt_of(&[
            ("GAME", "mods/a.txt", b"aaaa"),
            ("GAME", "mods/b.txt", b"bbbb"),
            ("DOCS", "gone.ini", b"old settings"),
        ]);
        let new = manifest_of(&[
            ("GAME", "mods/A.TXT", b"aaaa"),           // same file (case differs)
            ("GAME", "mods/b.txt", b"bbbb v2"),        // changed: 7 bytes
            ("GAME", "mods/c.txt", b"cccccc"),         // added: 6 bytes
            ("GAME", "mods/copy-of-c.txt", b"cccccc"), // added, same content: counted once
            ("DOCS", "moved.ini", b"old settings"),    // added, but already installed elsewhere
        ]);
        let c = changes(&old, &new);
        assert_eq!(
            c,
            Changes {
                added: 3,
                changed: 1,
                removed: 1,
                bytes: 13
            }
        );
        assert_eq!(c.summary(), "1 file changed, 3 added, 1 removed");
    }

    #[test]
    fn change_summaries_read_naturally() {
        let only = |added, changed, removed| {
            Changes {
                added,
                changed,
                removed,
                bytes: 0,
            }
            .summary()
        };
        assert_eq!(only(2, 0, 0), "2 files added");
        assert_eq!(only(0, 0, 1), "1 file removed");
        assert_eq!(only(1, 0, 2), "1 file added, 2 removed");
        assert_eq!(only(0, 0, 0), "No files change");
    }

    fn parse(json: &str) -> Manifest {
        Manifest::parse(json.as_bytes()).unwrap()
    }

    const FILE: &str = r#""sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4", "size": 1"#;

    /// Detection that never finds anything (as on a PC without Steam).
    fn no_steam(_: &Location) -> Option<PathBuf> {
        None
    }

    /// A fresh, empty temp folder for one test, deleted when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("banada-client-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        /// A subfolder, optionally holding one (empty) file.
        fn folder(&self, name: &str, file: Option<&str>) -> PathBuf {
            let dir = self.0.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            if let Some(f) = file {
                std::fs::write(dir.join(f), b"x").unwrap();
            }
            dir
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A pack with a game folder (verify file `g.exe`) and an `ask` location "Tool".
    fn game_and_tool() -> Manifest {
        parse(&format!(
            r#"{{"schema_version": 3, "id": "a", "game_id": "a", "name": "A", "version": "1",
               "locations": {{"GAME": {{"kind": "game", "steam_app_id": 480, "verify_file": "bin/g.exe"}},
                              "Tool": {{"kind": "ask", "hint": "Pick the tool's folder."}}}},
               "files": [{{"location": "GAME", "path": "mods/y.txt", {FILE}}},
                         {{"location": "Tool", "path": "plugin.dll", {FILE}}}]}}"#
        ))
    }

    fn picks(list: &[(&str, &Path, bool)]) -> Picks {
        list.iter()
            .map(|(k, p, force)| {
                (
                    k.to_string(),
                    Pick {
                        path: p.to_path_buf(),
                        force: *force,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn summary_lists_where_files_go() {
        let both = parse(&format!(
            r#"{{"schema_version": 2, "id": "a", "game_id": "a", "name": "A", "version": "1",
               "targets": [{{"resolver": "steam", "app_id": "480", "folder": "Game", "verify_file": "g.exe"}},
                           {{"resolver": "app_data", "folder": "Foo/Bar"}}],
               "files": [{{"root": "APP_DATA", "path": "x.cfg", {FILE}}},
                         {{"root": "GAME", "path": "mods/y.txt", {FILE}}}]}}"#
        ));
        let info = PackInfo::of(&both);
        assert!(info.needs_game);
        assert_eq!(info.game_locations, ["GAME"]);
        assert_eq!(info.installs_to, "game folder + appdata\\Foo\\Bar");

        let no_game = parse(&format!(
            r#"{{"schema_version": 2, "id": "a", "game_id": "a", "name": "A", "version": "1",
               "targets": [{{"resolver": "local_app_data", "folder": "Foo"}}],
               "files": [{{"root": "LOCAL_APP_DATA", "path": "x.cfg", {FILE}}}]}}"#
        ));
        let info = PackInfo::of(&no_game);
        assert!(!info.needs_game);
        assert_eq!(info.installs_to, "local appdata\\Foo");
        // Nothing to look for, so nothing is "found" and nothing is asked.
        assert!(known_folders(&no_game, None, &no_steam).is_empty());
        assert!(choose_folders(&no_game, &Picks::new(), None, &no_steam)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn ask_and_custom_locations_are_named_by_key() {
        let info = PackInfo::of(&game_and_tool());
        assert_eq!(info.installs_to, "game folder + Tool");
        let custom = parse(&format!(
            r#"{{"schema_version": 3, "id": "a", "game_id": "a", "name": "A", "version": "1",
               "locations": {{"Saves": {{"kind": "custom", "path": "%USERPROFILE%/Foo"}},
                              "docs": {{"kind": "documents", "folder": "My Games/X"}}}},
               "files": [{{"location": "Saves", "path": "a.txt", {FILE}}},
                         {{"location": "docs", "path": "b.txt", {FILE}}}]}}"#
        ));
        assert_eq!(
            PackInfo::of(&custom).installs_to,
            "Saves + documents\\My Games\\X"
        );
    }

    #[test]
    fn workshop_packs_name_the_app_and_item_folder() {
        let workshop_only = parse(&format!(
            r#"{{"schema_version": 2, "id": "a", "game_id": "a", "name": "A", "version": "1",
               "targets": [{{"resolver": "steam_workshop", "app_id": "480", "folder": "123456"}}],
               "files": [{{"root": "STEAM_WORKSHOP", "path": "x.txt", {FILE}}}]}}"#
        ));
        let info = PackInfo::of(&workshop_only);
        // No game files: no game folder is looked for or asked for.
        assert!(!info.needs_game);
        assert!(known_folders(&workshop_only, None, &no_steam).is_empty());
        assert_eq!(info.installs_to, "steam workshop\\480\\123456");

        let both = parse(&format!(
            r#"{{"schema_version": 2, "id": "a", "game_id": "a", "name": "A", "version": "1",
               "targets": [{{"resolver": "steam", "app_id": "480", "folder": "Game", "verify_file": "g.exe"}},
                           {{"resolver": "steam_workshop", "app_id": "480"}}],
               "files": [{{"root": "STEAM_WORKSHOP", "path": "x.txt", {FILE}}},
                         {{"root": "GAME", "path": "mods/y.txt", {FILE}}}]}}"#
        ));
        let info = PackInfo::of(&both);
        assert!(info.needs_game);
        assert_eq!(info.installs_to, "game folder + steam workshop\\480");
    }

    #[test]
    fn pick_without_verify_file_asks_unless_forced() {
        let tmp = TempDir::new("verify");
        let m = game_and_tool();
        let wrong = tmp.folder("wrong", None);
        let tool = tmp.folder("tool", None);

        let ask = choose_folders(
            &m,
            &picks(&[("GAME", &wrong, false), ("Tool", &tool, false)]),
            None,
            &no_steam,
        )
        .unwrap_err();
        assert_eq!(ask.key, "GAME");
        assert_eq!(ask.label, "game folder");
        assert!(ask.is_game);
        assert_eq!(
            ask.problem,
            Some(PickProblem::MissingFile {
                file: "bin\\g.exe".into(),
                folder: wrong.clone()
            })
        );
        assert_eq!(ask.hint, "Pick the folder that contains bin\\g.exe.");

        // "Use it anyway".
        let found = choose_folders(
            &m,
            &picks(&[("GAME", &wrong, true), ("Tool", &tool, false)]),
            None,
            &no_steam,
        )
        .unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].key.as_str(), &found[0].path, found[0].source),
            ("GAME", &wrong, DirSource::Manual)
        );
        // "Tool" has no verify file, so any real folder is fine.
        assert_eq!((found[1].key.as_str(), &found[1].path), ("Tool", &tool));
        assert!(!found[1].is_game);
    }

    #[test]
    fn a_pick_that_is_not_a_folder_cannot_be_forced() {
        let tmp = TempDir::new("notafolder");
        let m = game_and_tool();
        let gone = tmp.0.join("does-not-exist");
        for force in [false, true] {
            let ask =
                choose_folders(&m, &picks(&[("GAME", &gone, force)]), None, &no_steam).unwrap_err();
            assert_eq!(
                (ask.key.as_str(), ask.problem),
                ("GAME", Some(PickProblem::NotAFolder))
            );
        }
        // A relative path would mean "the current folder": never usable.
        let ask = choose_folders(
            &m,
            &picks(&[("GAME", Path::new("relative"), true)]),
            None,
            &no_steam,
        )
        .unwrap_err();
        assert_eq!(ask.problem, Some(PickProblem::NotAFolder));
    }

    #[test]
    fn several_chosen_locations_are_asked_one_after_another() {
        let tmp = TempDir::new("rounds");
        let m = game_and_tool();
        let game = tmp.folder("game", None);
        std::fs::create_dir_all(game.join("bin")).unwrap();
        std::fs::write(game.join("bin").join("g.exe"), b"x").unwrap();
        let tool = tmp.folder("tool", None);

        // Round 1: nothing picked, nothing found: ask for the game (key order).
        let ask = choose_folders(&m, &Picks::new(), None, &no_steam).unwrap_err();
        assert_eq!((ask.key.as_str(), ask.problem.clone()), ("GAME", None));

        // Round 2: the game is picked, so now the tool is asked for.
        let ask =
            choose_folders(&m, &picks(&[("GAME", &game, false)]), None, &no_steam).unwrap_err();
        assert_eq!(
            (ask.key.as_str(), ask.label.as_str(), ask.is_game),
            ("Tool", "Tool", false)
        );
        assert_eq!(ask.hint, "Pick the tool's folder.");
        assert_eq!(ask.problem, None);

        // Round 3: both picked: done.
        let found = choose_folders(
            &m,
            &picks(&[("GAME", &game, false), ("Tool", &tool, false)]),
            None,
            &no_steam,
        )
        .unwrap();
        let keys: Vec<&str> = found.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["GAME", "Tool"]);
    }

    #[test]
    fn saved_and_detected_folders_need_the_verify_file() {
        let tmp = TempDir::new("saved");
        let m = game_and_tool();
        let good = tmp.folder("good", None);
        std::fs::create_dir_all(good.join("bin")).unwrap();
        std::fs::write(good.join("bin").join("g.exe"), b"x").unwrap();
        let bad = tmp.folder("bad", None);
        let tool = tmp.folder("tool", None);

        // The last install's folders are used silently when they check out.
        let mut prev = Receipt::new("a", "a", "1", Sha256::of_bytes(b""), 0);
        prev.locations.insert("game".into(), good.clone());
        prev.locations.insert("tool".into(), tool.clone());
        let found = choose_folders(&m, &Picks::new(), Some(&prev), &no_steam).unwrap();
        assert!(found.iter().all(|f| f.source == DirSource::Saved));
        assert_eq!(found[0].path, good);

        // A saved game folder without the verify file falls through to
        // detection (here: nothing), then the player is asked, with no
        // complaint (they didn't pick it).
        prev.locations.insert("game".into(), bad.clone());
        let ask = choose_folders(&m, &Picks::new(), Some(&prev), &no_steam).unwrap_err();
        assert_eq!((ask.key.as_str(), ask.problem), ("GAME", None));

        // Detection is used for games; what it finds must also check out.
        let finds_good = |_: &Location| Some(good.clone());
        let found = choose_folders(&m, &Picks::new(), Some(&prev), &finds_good).unwrap();
        assert_eq!((&found[0].path, found[0].source), (&good, DirSource::Auto));
        let finds_bad = |_: &Location| Some(bad.clone());
        assert!(choose_folders(&m, &Picks::new(), Some(&prev), &finds_bad).is_err());

        // The library view lists what it can find and leaves the rest out.
        let listed = known_folders(&m, Some(&prev), &no_steam);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].key, "Tool");

        // The player's pick wins over the saved folder.
        let picked = choose_folders(
            &m,
            &picks(&[("Tool", &good, false)]),
            Some(&prev),
            &finds_good,
        )
        .unwrap();
        assert_eq!(
            (&picked[1].path, picked[1].source),
            (&good, DirSource::Manual)
        );
    }
}

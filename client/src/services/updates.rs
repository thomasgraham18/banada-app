//! Banada's own updates (owned by the app, not a feature; content updates
//! are the features' business). See `banada_core::update` for the feed and
//! its checks.
//!
//! - A background check runs shortly after startup and then every
//!   `CHECK_EVERY`, unless the player turned it off in Settings. A failed
//!   background check is only logged: the server being offline is normal.
//! - A newer version shows a banner, a dot on Settings and one notification.
//! - **Installed copy**, "Update": a task downloads the installer into the
//!   data folder and checks size and SHA-256 against the signed feed. Once
//!   no other task is running, the shell starts it silently and closes
//!   Banada; the installer replaces the files and starts the new version.
//!   If anything fails before that, nothing has changed.
//! - **Loose exe** (not put there by the installer), "Install": the same,
//!   but the installer runs normally, so the player gets a real install.
//! - Just before the installer starts, `update-started.txt` is written; if
//!   the next launch is still the old version, the player is told the
//!   update didn't finish (and the installer's log is in the log folder).
//! - Stable copies never move to a pre-release (test) version.
//! - **Portable copy**, "Download": the verified zip is saved to the
//!   player's Downloads folder and shown in Explorer. A portable copy never
//!   replaces itself.
//!
//! Nothing is ever run unless its signature and hash checked out.

use std::{
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(windows)]
use banada_core::appdirs::Mode;
use banada_core::{
    update::{self, Release, ReleaseFile, UpdateFeed},
    Error,
};

use super::{
    dirs, log,
    notify::{Level, Notifications},
    settings::SettingsStore,
    tasks::{Ended, TaskId, Tasks},
};

/// How often to look for a new version while the app stays open.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Let the window settle before the first check.
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(3);

/// The public key releases must be signed with (`banada-admin keygen`).
/// Local test builds (`scripts/release.ps1 -ServerUrl ...`) set
/// `BANADA_TEST_PUBKEY` to a separate test key, so the real key never signs
/// a build that talks to a test server.
const PUBLIC_KEY: &str = match option_env!("BANADA_TEST_PUBKEY") {
    Some(key) => key,
    None => include_str!("../../release_pubkey.txt"),
};

/// Written just before the installer starts; if the next launch is still
/// the old version, the update didn't finish and the player is told.
const STARTED_MARKER: &str = "update-started.txt";

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Where the update feed lives: one base URL holding `latest.json`,
/// `latest.json.sig` and the release files. Today the owner's site; moving
/// to GitHub Releases later means building with e.g.
/// `BANADA_UPDATE_URL=https://github.com/<owner>/<repo>/releases/latest/download`
/// (or changing this default); the files stay the same.
pub fn feed_url() -> String {
    match option_env!("BANADA_UPDATE_URL") {
        Some(url) => url.to_owned(),
        None => format!("{}/app", super::site_url()),
    }
}

/// The update feed. The id is sent only when the feed is on Banada's own
/// site, never to a third party such as GitHub.
fn open_feed() -> banada_core::error::Result<UpdateFeed> {
    let key = update::parse_public_key(PUBLIC_KEY)?;
    let url = feed_url();
    match super::client_id() {
        Some(id) if url.starts_with(super::site_url()) => UpdateFeed::identified(&url, key, &id),
        _ => UpdateFeed::new(&url, key),
    }
}

/// The button that starts an update, by kind of copy.
pub fn action_label() -> &'static str {
    if dirs::is_portable() {
        "Download"
    } else if dirs::is_loose() {
        "Install"
    } else {
        "Update"
    }
}

/// What the player sees about updates.
#[derive(Clone, Debug)]
pub enum Status {
    NotChecked,
    Checking,
    UpToDate {
        checked_at: String,
    },
    Available(Release),
    /// A check the player asked for failed (plain English).
    Failed(String),
}

/// A verified installer waiting for the app to close.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
struct Ready {
    path: PathBuf,
    file: ReleaseFile,
    version: String,
}

pub struct Updates {
    status: Status,
    tx: Sender<Result<Release, Error>>,
    rx: Receiver<Result<Release, Error>>,
    started: Instant,
    last_check: Option<Instant>,
    checking: bool,
    /// The player pressed "Check now" (so a failure is shown, not just logged).
    manual: bool,
    /// See `just_found`.
    found: Option<String>,
    /// Versions already announced (one notification each).
    announced: Option<String>,
    /// The banner was closed for this version.
    dismissed: Option<String>,
    /// The download/install task, while it runs.
    task: Option<TaskId>,
    /// Filled by the update task once the installer checked out.
    ready: Arc<Mutex<Option<Ready>>>,
    /// The launcher thread's answer: did the installer start?
    launched: Option<Receiver<Result<(), String>>>,
}

impl Default for Updates {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Updates {
            status: Status::NotChecked,
            tx,
            rx,
            started: Instant::now(),
            last_check: None,
            checking: false,
            manual: false,
            found: None,
            announced: None,
            dismissed: None,
            task: None,
            ready: Arc::default(),
            launched: None,
        }
    }
}

/// At startup: an update started last time but we're still the old
/// version, so it didn't finish. Tell the player (once).
pub fn report_unfinished(notes: &mut Notifications) {
    let Some(d) = dirs::get() else { return };
    let marker = d.data().join(STARTED_MARKER);
    let Ok(version) = std::fs::read_to_string(&marker) else {
        return;
    };
    let _ = std::fs::remove_file(&marker);
    let version = version.trim();
    if update::is_newer(version, CURRENT).unwrap_or(false) {
        log::error(format!(
            "the update to {version} didn't finish; still on {CURRENT}"
        ));
        notes.push(
            Level::Error,
            "The update didn't finish",
            format!(
                "Banada {version} couldn't be installed, so you still have {CURRENT} and nothing \
                 else changed. You can try again from Settings. If it keeps happening, send the \
                 files from Settings > Open log folder to the person who runs the server."
            ),
        );
    } else {
        log::info(format!("updated to {CURRENT}"));
    }
}

impl Updates {
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// The newer version, if there is one.
    pub fn available(&self) -> Option<&Release> {
        match &self.status {
            Status::Available(r) => Some(r),
            _ => None,
        }
    }

    /// Show the banner? (A newer version, not dismissed, not already updating.)
    pub fn show_banner(&self) -> bool {
        self.available()
            .is_some_and(|r| self.dismissed.as_deref() != Some(r.version.as_str()))
    }

    pub fn dismiss(&mut self) {
        self.dismissed = self.available().map(|r| r.version.clone());
    }

    /// The download/install is under way.
    pub fn busy(&self) -> bool {
        self.task.is_some() || self.launched.is_some() || self.ready_version().is_some()
    }

    /// The installer is downloaded and waiting for other tasks to end.
    pub fn ready_version(&self) -> Option<String> {
        self.ready.lock().ok()?.as_ref().map(|r| r.version.clone())
    }

    /// "Check now" from Settings.
    pub fn check_now(&mut self, repaint: impl Fn() + Send + 'static) {
        self.manual = true;
        self.start_check(repaint);
    }

    /// The doorbell rang for the app feed: check now, as a scheduled check
    /// would (quietly, unless there is a new version).
    pub fn check_soon(&mut self, repaint: impl Fn() + Send + 'static) {
        if !self.busy() {
            self.start_check(repaint);
        }
    }

    /// A newer Banada was found since the last call (once per version), for a
    /// pop-up while Banada is in the tray.
    pub fn just_found(&mut self) -> Option<String> {
        self.found.take()
    }

    fn start_check(&mut self, repaint: impl Fn() + Send + 'static) {
        // A pretend friend is on the installed Banada: nothing to update.
        if self.checking || super::pretend::on() {
            return;
        }
        self.checking = true;
        self.last_check = Some(Instant::now());
        if !matches!(self.status, Status::Available(_)) {
            self.status = Status::Checking;
        }
        let tx = self.tx.clone();
        let spawned = thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let check = || open_feed().and_then(|feed| feed.latest());
                let mut result = check();
                if matches!(result, Err(Error::UpdateRejected(_))) {
                    // Possibly caught mid-release (new latest.json, old .sig):
                    // look again once before calling it a problem.
                    thread::sleep(Duration::from_secs(5));
                    result = check();
                }
                let _ = tx.send(result);
                repaint();
            });
        if spawned.is_err() {
            self.checking = false;
        }
    }

    /// Every frame: start a scheduled check, take in results.
    /// Returns how long until the next scheduled check: egui only runs
    /// frames when something happens, so the shell asks for a repaint then.
    pub fn poll(
        &mut self,
        settings: &SettingsStore,
        notes: &mut Notifications,
        repaint: impl Fn() + Send + 'static,
    ) -> Option<Duration> {
        let next = match self.last_check {
            None => FIRST_CHECK_AFTER.saturating_sub(self.started.elapsed()),
            Some(at) => CHECK_EVERY.saturating_sub(at.elapsed()),
        };
        let auto = !settings.get().skip_update_checks;
        if next.is_zero() && auto && !self.busy() {
            self.start_check(repaint);
        }
        while let Ok(result) = self.rx.try_recv() {
            self.checking = false;
            let manual = std::mem::take(&mut self.manual);
            self.take_result(result, manual, notes);
        }
        // A minute's slack while busy or checking; nothing when turned off.
        auto.then(|| {
            if next.is_zero() {
                Duration::from_secs(60)
            } else {
                next
            }
        })
    }

    fn take_result(
        &mut self,
        result: Result<Release, Error>,
        manual: bool,
        notes: &mut Notifications,
    ) {
        let newer = result.and_then(|r| {
            // A stable copy never moves to a test (pre-release) version.
            let allowed = !update::is_prerelease(&r.version) || update::is_prerelease(CURRENT);
            Ok((allowed && update::is_newer(&r.version, CURRENT)?, r))
        });
        match newer {
            Ok((true, release)) => {
                log::info(format!(
                    "update available: {} (running {CURRENT})",
                    release.version
                ));
                if self.announced.as_deref() != Some(release.version.as_str()) {
                    self.announced = Some(release.version.clone());
                    self.found = Some(release.version.clone());
                    notes.push(
                        Level::Info,
                        format!("Banada {} is available", release.version),
                        "See what's new and update from the banner or in Settings.",
                    );
                }
                self.status = Status::Available(release);
            }
            Ok((false, _)) => {
                self.status = Status::UpToDate {
                    checked_at: super::local_time_hm(),
                };
            }
            Err(e) => {
                log::error(format!("update check failed: {e}"));
                // A rejected (badly signed) feed is always worth showing.
                if manual || matches!(e, Error::UpdateRejected(_)) {
                    self.status = Status::Failed(check_failed_message(&e));
                } else if matches!(self.status, Status::Checking) {
                    self.status = Status::NotChecked;
                }
            }
        }
    }

    /// "Update" (installed) or "Download" (portable).
    pub fn start(&mut self, tasks: &mut Tasks) {
        let Some(release) = self.available().cloned() else {
            return;
        };
        if self.busy() {
            return;
        }
        let Some(app_dirs) = dirs::get().cloned() else {
            return;
        };
        let portable = dirs::is_portable();
        let ready = self.ready.clone();
        let name = if portable {
            format!("Downloading Banada {}", release.version)
        } else {
            format!("Updating Banada to {}", release.version)
        };
        let id = tasks.spawn(name, move |reporter| {
            let file = if portable {
                &release.portable
            } else {
                &release.installer
            };
            let mut progress = |done: u64| {
                let fraction = done as f32 / file.size.max(1) as f32;
                reporter.progress(Some(fraction * 0.95), "Downloading...");
            };
            let result = open_feed()
                .and_then(|feed| {
                    feed.download(
                        file,
                        &app_dirs.updates(),
                        reporter.cancel_flag(),
                        &mut progress,
                    )
                })
                .and_then(|path| {
                    reporter.progress(Some(0.97), "Checking the download...");
                    update::check_file(&path, file)?;
                    Ok(path)
                });
            match result {
                Ok(path) if portable => match save_to_downloads(&path, file) {
                    Ok(saved) => {
                        super::reveal_file(&saved);
                        Ended::Finished(format!(
                            "Saved {} to your Downloads folder. Unzip it to replace this copy.",
                            file.file
                        ))
                    }
                    Err(e) => {
                        log::error(format!("saving the portable update: {e}"));
                        Ended::Failed(
                            "The update downloaded, but couldn't be saved to your Downloads \
                             folder. Nothing was changed."
                                .into(),
                        )
                    }
                },
                Ok(path) => {
                    if let Ok(mut slot) = ready.lock() {
                        *slot = Some(Ready {
                            path,
                            file: file.clone(),
                            version: release.version.clone(),
                        });
                    }
                    Ended::Finished(
                        "Downloaded and checked. Banada will restart to finish updating.".into(),
                    )
                }
                Err(Error::Cancelled) => {
                    Ended::Cancelled("Update cancelled. Nothing was changed.".into())
                }
                Err(e) => {
                    log::error(format!("update download failed: {e}"));
                    Ended::Failed(update_failed_message(&e))
                }
            }
        });
        self.task = Some(id);
    }

    /// Every frame, after tasks were polled. Returns true when the app
    /// should close now because the installer was started.
    pub fn after_tasks(&mut self, tasks: &Tasks, notes: &mut Notifications) -> bool {
        if let Some(id) = self.task {
            if tasks.get(id).is_none_or(|t| !t.running()) {
                self.task = None;
            }
        }
        if let Some(rx) = &self.launched {
            let failed = match rx.try_recv() {
                Ok(Ok(())) => {
                    self.launched = None;
                    return true;
                }
                Ok(Err(message)) => message,
                Err(mpsc::TryRecvError::Disconnected) => not_started(),
                Err(mpsc::TryRecvError::Empty) => return false,
            };
            self.launched = None;
            notes.push(Level::Error, "Couldn't update Banada", failed);
            return false;
        }
        // Wait for every other task (e.g. a mod install) to end first.
        if tasks.any_running() {
            return false;
        }
        let Some(ready) = self.ready.lock().ok().and_then(|mut slot| slot.take()) else {
            return false;
        };
        // Re-check and start it off the UI thread (hashing reads the disk).
        let (tx, rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("update-launch".into())
            .spawn(move || {
                let _ = tx.send(launch(&ready));
            });
        match spawned {
            Ok(_) => self.launched = Some(rx),
            Err(_) => notes.push(Level::Error, "Couldn't update Banada", not_started()),
        }
        false
    }
}

fn not_started() -> String {
    "Windows wouldn't start the update. Nothing was changed. Please try again.".into()
}

/// Check the downloaded installer once more, keeping it open so nothing can
/// change it in between, and start it: silently for an installed copy (it
/// starts the new version when done), normally for a loose exe so the
/// player sees Banada being installed properly.
#[cfg(not(windows))]
fn launch(_ready: &Ready) -> Result<(), String> {
    Err("Updates can be installed only on Windows.".into())
}

/// Check the downloaded installer once more, keeping it open so nothing can
/// change it in between, and start it: silently for an installed copy (it
/// starts the new version when done), normally for a loose exe so the
/// player sees Banada being installed properly.
#[cfg(windows)]
fn launch(ready: &Ready) -> Result<(), String> {
    use std::os::windows::fs::OpenOptionsExt;
    // Others may read it (Windows needs to, to run it), nobody may change it.
    const FILE_SHARE_READ: u32 = 1;
    let mut held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&ready.path)
        .map_err(|e| {
            log::error(format!("couldn't open the installer: {e}"));
            not_started()
        })?;
    if let Err(e) = update::check_open_file(&mut held, &ready.path, &ready.file) {
        log::error(format!("installer changed after download: {e}"));
        return Err(
            "The downloaded update changed on disk, so it wasn't used. Nothing was changed. \
                    Please try again."
                .into(),
        );
    }
    let Some(d) = dirs::get() else {
        return Err(not_started());
    };
    let marker = d.data().join(STARTED_MARKER);
    let _ = std::fs::write(&marker, &ready.version);
    let mut command = std::process::Command::new(&ready.path);
    if d.mode() == Mode::Installed {
        let log_arg = format!("/LOG={}", d.logs().join("installer.log").display());
        command.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", &log_arg]);
    }
    let started = command.spawn();
    drop(held);
    match started {
        Ok(_) => {
            log::info(format!(
                "started the installer for {}; closing",
                ready.version
            ));
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&marker);
            log::error(format!("couldn't start the installer: {e}"));
            Err(not_started())
        }
    }
}

/// Copy the verified zip into Downloads under a name that doesn't replace
/// anything already there.
fn save_to_downloads(path: &Path, file: &ReleaseFile) -> std::io::Result<PathBuf> {
    let downloads = ::dirs::download_dir()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no Downloads folder"))?;
    let stem = file.file.trim_end_matches(".zip");
    let mut dest = downloads.join(&file.file);
    let mut n = 2;
    while dest.exists() {
        dest = downloads.join(format!("{stem} ({n}).zip"));
        n += 1;
    }
    // Copy under a temporary name first, so a full disk can't leave a cut-off
    // zip under the real name.
    let part = dest.with_extension("zip.part");
    if let Err(e) = std::fs::copy(path, &part).and_then(|_| std::fs::rename(&part, &dest)) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    let _ = std::fs::remove_file(path);
    Ok(dest)
}

fn check_failed_message(e: &Error) -> String {
    match e {
        Error::Network { .. } => {
            "Couldn't reach the update server. Check your internet connection, or try \
                                 again later."
                .into()
        }
        _ => e.user_message(),
    }
}

fn update_failed_message(e: &Error) -> String {
    match e {
        Error::Network { .. } => {
            "The update couldn't be downloaded. Nothing was changed. Check your internet connection and try \
             again."
                .into()
        }
        Error::HashMismatch { .. } | Error::SizeMismatch { .. } => {
            "The update arrived damaged, so it wasn't used. Nothing was changed. Please try again.".into()
        }
        Error::Io { .. } | Error::PermissionDenied { .. } | Error::FileInUse { .. } => {
            "The update couldn't be saved on this PC. Nothing was changed. Make sure you have free disk \
             space and try again."
                .into()
        }
        _ => e.user_message(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_public_key_is_valid() {
        update::parse_public_key(PUBLIC_KEY).unwrap();
    }

    #[test]
    fn feed_defaults_to_the_site_app_folder() {
        if option_env!("BANADA_UPDATE_URL").is_none() {
            assert_eq!(feed_url(), format!("{}/app", super::super::SERVER_URL));
        }
    }
}

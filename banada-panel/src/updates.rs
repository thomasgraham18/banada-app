//! The app's own updates, from a signed feed (the same format and checks as
//! Banada's, `banada_core::update`, with this app's files and key):
//!
//! - The feed's address is built in with `BANADA_PANEL_UPDATE_URL` (the release
//!   script sets it). A build without it never looks for updates.
//! - `latest.json` must be signed by the key in `banada-panel/release_pubkey.txt`,
//!   and a download is used only if its size and SHA-256 match it.
//! - Installed copy: "Update" downloads the installer, checks it once more,
//!   runs it silently and closes the app; the installer starts the new version.
//! - Portable copy: "Download" saves the new zip next to the exe and shows it.
//!
//! Updating needs the Minecraft server stopped (the app closes to update).

use std::{
    path::PathBuf,
    sync::{
        atomic::AtomicBool,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

use banada_core::update::{self, Release, UpdateFeed};
use eframe::egui;

use crate::{config, log};

/// The start of this app's release file names (`banada-panel-<v>-setup.exe`).
const APP: &str = "banada-panel";
const PUBLIC_KEY: &str = include_str!("../release_pubkey.txt");
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// How often to look again while the app stays open.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// Where the feed lives, if this build has one.
fn feed_url() -> Option<&'static str> {
    option_env!("BANADA_PANEL_UPDATE_URL").filter(|u| !u.trim().is_empty())
}

fn open_feed(url: &str) -> Result<UpdateFeed, String> {
    let key = update::parse_public_key(PUBLIC_KEY).map_err(|e| e.to_string())?;
    UpdateFeed::for_app(APP, url, key).map_err(|e| e.to_string())
}

#[derive(Clone, Debug)]
pub enum Status {
    /// No feed built in, or not looked yet.
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    /// A portable zip was saved here.
    Saved(PathBuf),
    Failed(String),
}

enum Msg {
    Checked(Result<Option<Release>, String>),
    Downloaded(Release, Result<PathBuf, String>),
}

pub struct Updates {
    status: Status,
    rx: Option<Receiver<Msg>>,
    last_check: Option<Instant>,
    /// "Later" was pressed for this version.
    dismissed: Option<String>,
}

impl Updates {
    pub fn new() -> Self {
        Updates { status: Status::Idle, rx: None, last_check: None, dismissed: None }
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    /// Should the banner show?
    pub fn show_banner(&self) -> bool {
        match &self.status {
            Status::Available(r) => self.dismissed.as_deref() != Some(r.version.as_str()),
            Status::Downloading(_) | Status::Saved(_) => true,
            Status::Failed(_) => self.dismissed.is_none(),
            _ => false,
        }
    }

    pub fn dismiss(&mut self) {
        self.dismissed = Some(match &self.status {
            Status::Available(r) => r.version.clone(),
            _ => String::new(),
        });
        if matches!(self.status, Status::Saved(_) | Status::Failed(_)) {
            self.status = Status::Idle;
        }
    }

    /// Each frame: look for updates when due, and take finished work.
    /// Returns `true` when the installer started and the app should close.
    pub fn tick(&mut self, egui: &egui::Context) -> bool {
        if feed_url().is_some() && self.rx.is_none() {
            let due = self.last_check.is_none_or(|t| t.elapsed() >= CHECK_EVERY);
            let idle = matches!(self.status, Status::Idle | Status::UpToDate | Status::Failed(_));
            if due && idle {
                self.check_now(egui);
            }
            egui.request_repaint_after(CHECK_EVERY);
        }
        let Some(rx) = &self.rx else { return false };
        let msg = match rx.try_recv() {
            Ok(msg) => msg,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Msg::Checked(Err("The update check stopped unexpectedly.".into())),
        };
        self.rx = None;
        match msg {
            Msg::Checked(Ok(Some(release))) => {
                log::info(format!("version {} is available", release.version));
                self.status = Status::Available(release);
            }
            Msg::Checked(Ok(None)) => self.status = Status::UpToDate,
            Msg::Checked(Err(e)) => {
                // A failed check isn't worth a banner: it tries again later.
                log::error(format!("couldn't check for updates: {e}"));
                self.status = Status::Idle;
            }
            Msg::Downloaded(release, Ok(path)) => {
                if config::is_portable() {
                    log::info(format!("saved {}", path.display()));
                    let _ = std::process::Command::new("explorer").arg("/select,").arg(&path).spawn();
                    self.status = Status::Saved(path);
                } else {
                    return self.run_installer(&release, path);
                }
            }
            Msg::Downloaded(_, Err(e)) => {
                log::error(format!("update download failed: {e}"));
                self.dismissed = None;
                self.status = Status::Failed(e);
            }
        }
        false
    }

    fn check_now(&mut self, egui: &egui::Context) {
        let Some(url) = feed_url() else { return };
        self.last_check = Some(Instant::now());
        self.status = Status::Checking;
        let (tx, rx) = mpsc::channel();
        let egui = egui.clone();
        std::thread::spawn(move || {
            let result = open_feed(url).and_then(|feed| {
                let latest = feed.latest().map_err(|e| e.to_string())?;
                let newer = update::is_newer(&latest.version, CURRENT).map_err(|e| e.to_string())?;
                Ok(newer.then_some(latest))
            });
            let _ = tx.send(Msg::Checked(result));
            egui.request_repaint();
        });
        self.rx = Some(rx);
    }

    /// Download the installer (or, for a portable copy, the zip).
    pub fn start(&mut self, egui: &egui::Context) {
        let (Status::Available(release), Some(url)) = (&self.status, feed_url()) else { return };
        let release = release.clone();
        let portable = config::is_portable();
        let dir = if portable { config::exe_dir() } else { Some(std::env::temp_dir().join("banada-panel-update")) };
        let Some(dir) = dir else { return };
        self.status = Status::Downloading(release.clone());
        let (tx, rx) = mpsc::channel();
        let egui = egui.clone();
        std::thread::spawn(move || {
            let file = if portable { &release.portable } else { &release.installer };
            let cancel = AtomicBool::new(false);
            let result = open_feed(url)
                .and_then(|feed| feed.download(file, &dir, &cancel, &mut |_| {}).map_err(|e| e.to_string()));
            let _ = tx.send(Msg::Downloaded(release.clone(), result));
            egui.request_repaint();
        });
        self.rx = Some(rx);
    }

    /// Check the installer once more and start it. `true`: close the app now.
    fn run_installer(&mut self, release: &Release, path: PathBuf) -> bool {
        if let Err(e) = update::check_file(&path, &release.installer) {
            log::error(format!("installer changed after download: {e}"));
            self.status = Status::Failed(e.to_string());
            return false;
        }
        let mut command = std::process::Command::new(&path);
        command.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
        if let Some(logs) = config::dir().map(|d| d.join("logs").join("installer.log")) {
            command.arg(format!("/LOG={}", logs.display()));
        }
        match command.spawn() {
            Ok(_) => {
                log::info(format!("started the installer for {}; closing", release.version));
                true
            }
            Err(e) => {
                log::error(format!("couldn't start the installer: {e}"));
                self.status = Status::Failed(format!("Couldn't start the installer: {e}"));
                false
            }
        }
    }
}

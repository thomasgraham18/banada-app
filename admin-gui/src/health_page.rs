//! The things that can really hurt: are the signing keys on this PC, the
//! ones Banada trusts, and backed up? Is the background server the same
//! version as this tool, and is the site sound? Which app version does each
//! friend run? Today and Setup draw it.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use banada_admin::{
    content_key_path,
    health::{self, KeyState},
    usage,
};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{app::App, layout, theme::*};

/// The keys Banada trusts, built in here too so the page can compare.
const CONTENT_PUBLIC_KEY: &str = include_str!("../../client/content_pubkey.txt");
const RELEASE_PUBLIC_KEY: &str = include_str!("../../client/release_pubkey.txt");

/// Ask again after this many days since the last key backup.
const BACKUP_EVERY_DAYS: u64 = 90;

/// What is shown, read at first use (and after Refresh).
pub struct Health {
    content_key: Option<KeyState>,
    release_key: Option<KeyState>,
    /// `banada-server --version` of the installed background server, filled
    /// in by a thread (`None` while it runs).
    server_version: Arc<Mutex<Option<String>>>,
    /// `banada-admin check` on the site: problems found (filled by a thread).
    site_check: Arc<Mutex<Option<SiteCheck>>>,
    /// A site check was started (its result lands in `site_check`).
    checking: bool,
}

/// The problems `check` found on the site, or why it couldn't run.
pub(crate) type SiteCheck = Result<Vec<String>, String>;

impl Health {
    fn load(app: &App) -> Self {
        let health = Health {
            content_key: content_key_path().map(|p| health::key_state(&p, CONTENT_PUBLIC_KEY)),
            release_key: health::release_key_path().map(|p| health::key_state(&p, RELEASE_PUBLIC_KEY)),
            server_version: Arc::default(),
            site_check: Arc::default(),
            checking: false,
        };
        let (version, egui) = (health.server_version.clone(), app.egui.clone());
        std::thread::spawn(move || {
            *version.lock().unwrap_or_else(|e| e.into_inner()) = Some(background_server_version());
            egui.request_repaint();
        });
        health
    }

    /// Check every file of the site (hashes every blob, so only on request).
    fn start_site_check(&mut self, app: &App) {
        let Some(site) = app.ws.as_ref().map(|ws| ws.site()) else { return };
        self.checking = true;
        let (check, egui) = (self.site_check.clone(), app.egui.clone());
        *check.lock().unwrap_or_else(|e| e.into_inner()) = None;
        std::thread::spawn(move || {
            let result = banada_admin::check(&site)
                .map(|report| report.problems.iter().map(|p| p.to_string()).collect())
                .map_err(|e| e.to_string());
            *check.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            egui.request_repaint();
        });
    }

    fn keys_ok(&self) -> bool {
        let ok = |k: &Option<KeyState>| k.as_ref().is_some_and(|k| k.matches_app == Some(true));
        ok(&self.content_key) && ok(&self.release_key)
    }
}

/// The installed background server's version, or why it isn't known.
fn background_server_version() -> String {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("BanadaServer")) else {
        return "not installed".into();
    };
    let exe = dir.join("banada-server.exe");
    if !exe.is_file() {
        return "not installed".into();
    }
    let mut command = std::process::Command::new(&exe);
    command.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.output() {
        // clap prints "banada-server 0.6.0".
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().trim_start_matches("banada-server").trim().to_owned(),
        Err(_) => "couldn't be asked".into(),
    }
}

/// The nav dot: a key is missing or not the trusted one, or not backed up lately.
pub fn needs_attention(app: &mut App) -> bool {
    if app.health.is_none() {
        app.health = Some(Health::load(app));
    }
    let backed_up = app
        .config
        .keys_backed_up
        .is_some_and(|t| health::days_between(t, usage::now_secs()) < BACKUP_EVERY_DAYS);
    !app.health.as_ref().is_some_and(Health::keys_ok) || !backed_up
}

/// The facts, read now if they haven't been.
pub fn facts(app: &mut App) -> &mut Health {
    if app.health.is_none() {
        app.health = Some(Health::load(app));
    }
    app.health.as_mut().expect("just set")
}

/// When the keys were last confirmed as backed up, in words, and whether that
/// is recent enough.
pub(crate) fn backup_words(app: &App) -> (String, bool) {
    let now = usage::now_secs();
    match app.config.keys_backed_up {
        None => ("Never confirmed as backed up.".to_owned(), false),
        Some(t) => (format!("Backed up {}.", usage::format_ago(t, now)), health::days_between(t, now) < BACKUP_EVERY_DAYS),
    }
}

/// What is wrong with the signing keys, if anything.
pub fn key_trouble(app: &mut App) -> Option<&'static str> {
    if !facts(app).keys_ok() {
        Some("A signing key is missing or isn't the one Banada trusts.")
    } else if !backup_words(app).1 {
        Some("The signing keys haven't been backed up lately.")
    } else {
        None
    }
}

/// What is wrong with the background server or the last site check.
pub fn server_trouble(app: &mut App) -> Vec<String> {
    let h = facts(app);
    let mine = env!("CARGO_PKG_VERSION");
    let mut trouble = Vec::new();
    if let Some(Ok(problems)) = &*h.site_check.lock().unwrap_or_else(|e| e.into_inner()) {
        if !problems.is_empty() {
            trouble.push(format!("Site check: {}.", plural(problems.len(), "problem")));
        }
    }
    if let Some(v) = &*h.server_version.lock().unwrap_or_else(|e| e.into_inner()) {
        if v != mine && v.starts_with(|c: char| c.is_ascii_digit()) {
            trouble.push(format!("The background server is {v}, this tool is {mine}."));
        }
    }
    trouble
}

/// What Setup's Your site says about the background server and the last
/// check of the site's files.
pub(crate) struct Site {
    /// `None` while it is being asked; else its version, or why that isn't known.
    pub server: Option<String>,
    /// A check was started and hasn't answered yet.
    pub checking: bool,
    pub check: Option<SiteCheck>,
}

pub(crate) fn site_facts(app: &mut App) -> Site {
    let h = facts(app);
    let server = h.server_version.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let check = h.site_check.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Site { server, checking: h.checking && check.is_none(), check }
}

/// "Check every file".
pub(crate) fn check_site(app: &mut App) {
    facts(app);
    if let Some(mut h) = app.health.take() {
        h.start_site_check(app);
        app.health = Some(h);
    }
}

/// The two signing keys (content, release) as Setup's Keys shows them.
pub(crate) fn keys(app: &mut App) -> (Option<KeyState>, Option<KeyState>) {
    let h = facts(app);
    (h.content_key.clone(), h.release_key.clone())
}

/// "I backed them up today".
pub(crate) fn backed_up(app: &mut App) {
    app.config.keys_backed_up = Some(usage::now_secs());
    crate::config::save(&app.config);
}

/// The folder the content key is in.
pub(crate) fn open_key_folder() {
    if let Some(dir) = content_key_path().and_then(|p| p.parent().map(PathBuf::from)) {
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }
}

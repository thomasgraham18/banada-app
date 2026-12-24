//! The things that can really hurt: are the signing keys on this PC, the
//! ones Banada trusts, and backed up? Is the background server the same
//! version as this tool, and is the site sound? Which app version does each
//! friend run? Shown on Today and Setup.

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
    /// The app version friends are offered (`site\app\latest.json`).
    latest: Option<String>,
    /// `banada-server --version` of the installed background server, filled
    /// in by a thread (`None` while it runs).
    server_version: Arc<Mutex<Option<String>>>,
    /// `banada-admin check` on the site: problems found (filled by a thread).
    site_check: Arc<Mutex<Option<SiteCheck>>>,
    /// A site check was started (its result lands in `site_check`).
    checking: bool,
}

/// The problems `check` found on the site, or why it couldn't run.
type SiteCheck = Result<Vec<String>, String>;

impl Health {
    fn load(app: &App) -> Self {
        let site = app.ws.as_ref().map(|ws| ws.site());
        let health = Health {
            content_key: content_key_path().map(|p| health::key_state(&p, CONTENT_PUBLIC_KEY)),
            release_key: health::release_key_path().map(|p| health::key_state(&p, RELEASE_PUBLIC_KEY)),
            latest: site.as_deref().and_then(health::latest_released),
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
fn backup_words(app: &App) -> (String, bool) {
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

/// The signing keys and whether they are kept somewhere else.
pub fn keys_card(app: &mut App, ui: &mut egui::Ui) {
    let (words, recent) = backup_words(app);
    let h = facts(app);
    let (mut backed_up, mut open_keys) = (false, false);
    layout::card(ui, "Signing keys", |_| (), |ui| {
        ui.label(RichText::new("Keep a copy of both off this PC.").color(kit::pal::muted())).on_hover_text(
            "Losing the content key stops every friend's Banada from taking new packs until an app update ships a \
             new key; losing the release key means no more app updates. A USB stick or a password manager will do.",
        );
        key_line(ui, "Content key (packs)", h.content_key.as_ref());
        key_line(ui, "Release key (app updates)", h.release_key.as_ref());
        let color = if recent { kit::pal::mint() } else { kit::pal::amber() };
        layout::line_row(ui, color, &words, |ui| {
            backed_up = kit::small_button(ui, "I backed them up today", true);
            open_keys = kit::small_button(ui, "Open key folder", true);
        });
    });
    if backed_up {
        app.config.keys_backed_up = Some(usage::now_secs());
        crate::config::save(&app.config);
    }
    if open_keys {
        if let Some(dir) = content_key_path().and_then(|p| p.parent().map(PathBuf::from)) {
            let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
        }
    }
}

/// This PC's server, the public address, the background server and the site check.
pub fn site_card(app: &mut App, ui: &mut egui::Ui) {
    let has_workspace = app.ws.is_some();
    let mut check_site = false;
    layout::card(ui, "Site and background server", |_| (), |ui| {
        crate::server_page::server_lines(app, ui);
        kit::divider(ui);
        let h = facts(app);
        let mine = env!("CARGO_PKG_VERSION");
        let server = h.server_version.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (color, words) = match server.as_deref() {
            None => (kit::pal::muted(), "Background server: asking…".to_owned()),
            Some(v) if v == mine => (kit::pal::mint(), format!("Background server {v}, same as this tool")),
            Some(v) if v.starts_with(|c: char| c.is_ascii_digit()) => {
                (kit::pal::amber(), format!("Background server {v}, this tool is {mine}: run the release script to update it"))
            }
            Some(v) => (kit::pal::muted(), format!("Background server: {v}")),
        };
        layout::line_row(ui, color, &words, |_| ());
        let check = h.site_check.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (color, words) = match &check {
            None if !has_workspace => (kit::pal::muted(), "Site check: open a workspace first".to_owned()),
            None if h.checking => (kit::pal::muted(), "Site check: checking every file…".to_owned()),
            None => (kit::pal::muted(), "Site check: not run yet".to_owned()),
            Some(Ok(problems)) if problems.is_empty() => (kit::pal::mint(), "Site check: every file is there and signed".to_owned()),
            Some(Ok(problems)) => (kit::pal::error(), format!("Site check: {}", plural(problems.len(), "problem"))),
            Some(Err(e)) => (kit::pal::error(), format!("Site check failed: {e}")),
        };
        let running = h.checking && check.is_none();
        layout::line_row(ui, color, &words, |ui| {
            check_site = kit::small_button(ui, "Check site", has_workspace && !running);
        });
        if let Some(Ok(problems)) = &check {
            for p in problems.iter().take(5) {
                ui.label(RichText::new(p).color(kit::pal::error()));
            }
        }
    });
    if check_site {
        if let Some(mut h) = app.health.take() {
            h.start_site_check(app);
            app.health = Some(h);
        }
    }
}

/// Which app version each friend runs, a line each. Returns the friend whose
/// name was clicked.
pub fn versions_card(app: &mut App, ui: &mut egui::Ui) -> Option<String> {
    let now = usage::now_secs();
    let latest = facts(app).latest.clone();
    let mut open = None;
    let offered = match &latest {
        Some(v) => format!("offered {v}"),
        None => "no release yet".to_owned(),
    };
    let friends = app.usage.as_deref().unwrap_or(&[]);
    let known_pcs = &app.known_pcs;
    let friend = |f: &&usage::Friend| f.id.as_ref().is_some_and(|id| known_pcs.contains(id));
    let others = friends.iter().filter(|f| f.id.is_some()).count() - friends.iter().filter(friend).count();
    let mut see_others = false;
    layout::card(
        ui,
        "Friends' versions",
        |ui| ui.label(RichText::new(offered).color(kit::pal::muted())),
        |ui| {
            let mut known = friends.iter().filter(friend).peekable();
            if known.peek().is_none() {
                ui.label(RichText::new("No friend has opened Banada yet.").color(kit::pal::muted()));
            }
            for f in known {
                let version = f.version.as_deref().unwrap_or("unknown");
                let behind = latest.as_deref().is_some_and(|l| health::is_behind(version, l));
                ui.horizontal_wrapped(|ui| {
                    kit::dot(ui, if behind { kit::pal::amber() } else { kit::pal::mint() }, 8.0);
                    // The name opens their card on Friends.
                    if kit::link(ui, &f.label(), kit::pal::text(), true) {
                        open = f.id.clone();
                    }
                    ui.label(
                        RichText::new(format!("{version} · seen {}", usage::format_ago(f.last_seen, now)))
                            .color(if behind { kit::pal::amber() } else { kit::pal::text_body() }),
                    );
                });
            }
            if others > 0 {
                let words = format!("{others} more you haven't named or let in");
                see_others = kit::link(ui, &words, kit::pal::muted(), true);
            }
        },
    );
    if see_others {
        app.usage_tab = crate::usage_page::Tab::Pcs;
        app.go_to(crate::app::Screen::Friends, crate::pages::Tab::Friends(crate::pages::friends::FriendsTab::Everyone));
    }
    open
}

/// How many PCs with an ID there are, and how many run an older app.
pub fn versions_behind(app: &mut App) -> (usize, usize, Option<String>) {
    let latest = facts(app).latest.clone();
    let known: Vec<_> = app
        .usage
        .iter()
        .flatten()
        .filter(|f| f.id.as_ref().is_some_and(|id| app.known_pcs.contains(id)))
        .collect();
    let behind = known
        .iter()
        .filter(|f| latest.as_deref().is_some_and(|l| health::is_behind(f.version.as_deref().unwrap_or("unknown"), l)))
        .count();
    (known.len(), behind, latest)
}

fn key_line(ui: &mut egui::Ui, label: &str, key: Option<&KeyState>) {
    let (color, words) = match key {
        None => (kit::pal::error(), "can't tell where it should be (no USERPROFILE)".to_owned()),
        Some(k) if !k.present => (kit::pal::error(), format!("missing ({})", k.path.display())),
        Some(k) => match k.matches_app {
            Some(true) => (kit::pal::mint(), "here, and the one Banada trusts".to_owned()),
            Some(false) => (kit::pal::error(), "here, but NOT the one built into Banada".to_owned()),
            None => (kit::pal::error(), "here, but it can't be read".to_owned()),
        },
    };
    ui.horizontal_wrapped(|ui| {
        kit::dot(ui, color, 8.0);
        ui.label(RichText::new(format!("{label}: {words}")).color(kit::pal::text()));
    });
}

//! The Health page: the things that can really hurt, in one place. Are the
//! signing keys on this PC, the ones Banada trusts, and backed up? Is the
//! background server the same version as this tool? Can friends reach the
//! site, and is it sound? Which app version does each friend run? And a
//! button that runs the release script.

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
use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::{
    app::{chrome, App, Screen},
    mods_page::message_line,
    theme::*,
};

/// The keys Banada trusts, built in here too so the page can compare.
const CONTENT_PUBLIC_KEY: &str = include_str!("../../client/content_pubkey.txt");
const RELEASE_PUBLIC_KEY: &str = include_str!("../../client/release_pubkey.txt");

/// Ask again after this many days since the last key backup.
const BACKUP_EVERY_DAYS: u64 = 90;

/// What the page shows, read when it opens (and on Refresh).
pub struct Health {
    content_key: Option<KeyState>,
    release_key: Option<KeyState>,
    /// The app version friends are offered (`site\app\latest.json`).
    latest: Option<String>,
    /// The checkout this tool runs from, and its Cargo.toml version.
    repo: Option<(PathBuf, Option<String>)>,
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
        let repo = std::env::current_exe().ok().and_then(|exe| health::repo_for_exe(&exe)).map(|root| {
            let version = std::fs::read_to_string(root.join("Cargo.toml")).ok().and_then(|t| health::cargo_version(&t));
            (root, version)
        });
        let health = Health {
            content_key: content_key_path().map(|p| health::key_state(&p, CONTENT_PUBLIC_KEY)),
            release_key: health::release_key_path().map(|p| health::key_state(&p, RELEASE_PUBLIC_KEY)),
            latest: site.as_deref().and_then(health::latest_released),
            repo,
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

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Health);
    if app.usage.is_none() {
        if let Some(ws) = &app.ws {
            let dir = usage::dir_for_site(&ws.site());
            app.usage = Some(usage::summarize(&dir));
        }
    }
    let mut refresh = false;
    let mut backed_up = false;
    let mut open_keys = false;
    let mut release = false;
    let mut check_site = false;
    let mut open_profile: Option<String> = None;
    let now = usage::now_secs();

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 32, right: 32, top: 16, bottom: 16 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("health").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(900.0));
                // Inside the scrolling area, so the sign's glow isn't cut off.
                ui.add_space(12.0);
                kit::page_header_with(
                    ui,
                    Some("Admin · keep it running"),
                    "Health",
                    Some("Publishing, keys, servers, friends' versions and releases."),
                    |ui| {
                        refresh = outline_button(ui, "Refresh", true);
                        ui.add_space(12.0);
                        // The neon sign: lit while the site is being served.
                        kit::on_air_sign(ui, app.server.is_some() || app.server_elsewhere);
                    },
                );
                message_line(ui, app);
                crate::server_page::draw_cards(app, ui);
                let Some(h) = app.health.as_ref() else { return };

                // Keys.
                kit::card(ui, |ui| {
                    ui.label(RichText::new("Signing keys").font(bold(16.0)).color(kit::pal::text()));
                    ui.label(
                        RichText::new(
                            "Losing the content key stops every friend's Banada from taking new packs until an app \
                             update ships a new key; losing the release key means no more app updates. Keep a copy \
                             off this PC (a USB stick or a password manager).",
                        )
                        .color(kit::pal::text_body()),
                    );
                    ui.add_space(8.0);
                    key_line(ui, "Content key (packs)", h.content_key.as_ref());
                    key_line(ui, "Release key (app updates)", h.release_key.as_ref());
                    ui.add_space(8.0);
                    let line = match app.config.keys_backed_up {
                        None => ("Never confirmed as backed up.".to_owned(), kit::pal::amber()),
                        Some(t) => {
                            let days = health::days_between(t, now);
                            let color = if days < BACKUP_EVERY_DAYS { kit::pal::mint() } else { kit::pal::amber() };
                            (format!("Backed up {}.", usage::format_ago(t, now)), color)
                        }
                    };
                    ui.horizontal(|ui| {
                        kit::dot(ui, line.1, 8.0);
                        ui.label(RichText::new(line.0).color(kit::pal::text()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            backed_up = outline_button(ui, "I backed them up today", true);
                            open_keys = outline_button(ui, "Open key folder", true);
                        });
                    });
                });
                ui.add_space(16.0);

                // Servers.
                kit::card(ui, |ui| {
                    ui.label(RichText::new("Background server and site check").font(bold(16.0)).color(kit::pal::text()));
                    ui.add_space(8.0);
                    let mine = env!("CARGO_PKG_VERSION");
                    let server = h.server_version.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    ui.horizontal(|ui| {
                        let (color, words) = match server.as_deref() {
                            None => (kit::pal::muted(), "Background server: asking…".to_owned()),
                            Some(v) if v == mine => (kit::pal::mint(), format!("Background server {v}, same as this tool")),
                            Some(v) if v.starts_with(|c: char| c.is_ascii_digit()) => {
                                (kit::pal::amber(), format!("Background server {v}, this tool is {mine}: run the release script to update it"))
                            }
                            Some(v) => (kit::pal::muted(), format!("Background server: {v}")),
                        };
                        kit::dot(ui, color, 8.0);
                        ui.label(RichText::new(words).color(kit::pal::text()));
                    });
                    let check = h.site_check.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    ui.horizontal(|ui| {
                        let (color, words) = match &check {
                            None if app.ws.is_none() => (kit::pal::muted(), "Site check: open a workspace first".to_owned()),
                            None if h.checking => (kit::pal::muted(), "Site check: checking every file…".to_owned()),
                            None => (kit::pal::muted(), "Site check: not run yet".to_owned()),
                            Some(Ok(problems)) if problems.is_empty() => (kit::pal::mint(), "Site check: every file is there and signed".to_owned()),
                            Some(Ok(problems)) => (kit::pal::error(), format!("Site check: {}", plural(problems.len(), "problem"))),
                            Some(Err(e)) => (kit::pal::error(), format!("Site check failed: {e}")),
                        };
                        kit::dot(ui, color, 8.0);
                        ui.label(RichText::new(words).color(kit::pal::text()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let running = h.checking && check.is_none();
                            check_site = outline_button(ui, "Check site", app.ws.is_some() && !running);
                        });
                    });
                    if let Some(Ok(problems)) = &check {
                        for p in problems.iter().take(5) {
                            ui.label(RichText::new(p).color(kit::pal::error()));
                        }
                    }
                });
                ui.add_space(16.0);

                crate::discord_card::draw(app, ui);
                ui.add_space(16.0);
                crate::signin_card::draw(app, ui);
                ui.add_space(16.0);
                let Some(h) = app.health.as_ref() else { return };

                // Friends' versions.
                kit::card(ui, |ui| {
                    ui.label(RichText::new("Friends' app versions").font(bold(16.0)).color(kit::pal::text()));
                    let latest = h.latest.as_deref();
                    ui.label(
                        RichText::new(match latest {
                            Some(v) => format!("Friends are offered {v}."),
                            None => "No app release on the site yet.".to_owned(),
                        })
                        .color(kit::pal::text_body()),
                    );
                    ui.add_space(8.0);
                    let friends = app.usage.as_deref().unwrap_or(&[]);
                    let known: Vec<_> = friends.iter().filter(|f| f.id.is_some()).collect();
                    if known.is_empty() {
                        ui.label(RichText::new("Nobody has opened Banada with an ID yet.").color(kit::pal::muted()));
                    }
                    for f in known {
                        let version = f.version.as_deref().unwrap_or("unknown");
                        let behind = latest.is_some_and(|l| health::is_behind(version, l));
                        ui.horizontal(|ui| {
                            kit::dot(ui, if behind { kit::pal::amber() } else { kit::pal::mint() }, 8.0);
                            // The name opens their profile on the Usage page.
                            if kit::link(ui, &f.label(), kit::pal::text(), true) {
                                open_profile = f.id.clone();
                            }
                            ui.label(
                                RichText::new(format!("{version} · seen {}", usage::format_ago(f.last_seen, now)))
                                    .color(if behind { kit::pal::amber() } else { kit::pal::text_body() }),
                            );
                        });
                    }
                });
                ui.add_space(16.0);

                // Release.
                kit::card(ui, |ui| {
                    ui.label(RichText::new("Release the app").font(bold(16.0)).color(kit::pal::text()));
                    let Some((root, version)) = &h.repo else {
                        ui.label(
                            RichText::new("Run this tool from the Banada repository (target\\release) to release from here.")
                                .color(kit::pal::muted()),
                        );
                        return;
                    };
                    let version = version.as_deref().unwrap_or("unknown");
                    let newer = h.latest.as_deref().is_none_or(|l| health::is_behind(l, version));
                    ui.label(
                        RichText::new(format!(
                            "Builds {version} from {} with scripts\\release.ps1 in a new window, and publishes it to \
                             your site. First set the version in Cargo.toml, move the CHANGELOG entries, commit \
                             \"Release {version}\" and tag v{version}.",
                            root.display()
                        ))
                        .color(kit::pal::text_body()),
                    );
                    ui.add_space(8.0);
                    let label = field_label(ui, "Release notes (friends see these in the update banner)");
                    ui.add(
                        egui::TextEdit::multiline(&mut app.release_notes)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::symmetric(14, 11)),
                    )
                    .labelled_by(label.id);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let ready = newer && app.ws.is_some() && !app.release_notes.trim().is_empty();
                        release = primary_button(ui, &format!("Release {version}"), ready);
                        if !newer {
                            ui.label(RichText::new(format!("{version} is already out: bump the version first.")).color(kit::pal::amber()));
                        } else if app.release_notes.trim().is_empty() {
                            ui.label(RichText::new("Write the notes first.").color(kit::pal::muted()));
                        }
                    });
                });
            });
        });

    if let Some(id) = open_profile {
        app.go(Screen::Usage);
        app.usage_focus = Some(id);
        return;
    }
    if backed_up {
        app.config.keys_backed_up = Some(now);
        crate::config::save(&app.config);
    }
    if open_keys {
        if let Some(dir) = content_key_path().and_then(|p| p.parent().map(PathBuf::from)) {
            let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
        }
    }
    if release {
        start_release(app);
    }
    if check_site {
        if let Some(mut h) = app.health.take() {
            h.start_site_check(app);
            app.health = Some(h);
        }
    }
    if refresh {
        app.health = None;
        app.usage = None;
    }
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
    ui.horizontal(|ui| {
        kit::dot(ui, color, 8.0);
        ui.label(RichText::new(format!("{label}: {words}")).color(kit::pal::text()));
    });
}

/// Run `scripts\release.ps1` in its own console window, so the owner sees
/// every step (and its errors) as it builds.
fn start_release(app: &mut App) {
    let (Some(Some((root, _))), Some(ws)) = (app.health.as_ref().map(|h| h.repo.clone()), &app.ws) else { return };
    let notes = root.join("target").join("release-notes.txt");
    let _ = std::fs::create_dir_all(root.join("target"));
    if let Err(e) = std::fs::write(&notes, app.release_notes.trim()) {
        app.status = Some((format!("Couldn't write the notes: {e}"), true));
        return;
    }
    let mut command = std::process::Command::new("powershell.exe");
    command
        .args(["-NoExit", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(root.join("scripts").join("release.ps1"))
        .arg("-Site")
        .arg(ws.site())
        .arg("-Notes")
        .arg(&notes)
        .current_dir(&root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        command.creation_flags(CREATE_NEW_CONSOLE);
    }
    app.status = Some(match command.spawn() {
        Ok(_) => ("The release is building in its own window. Close it when it says it's done.".to_owned(), false),
        Err(e) => (format!("Couldn't start PowerShell: {e}"), true),
    });
    crate::log::info("started scripts\\release.ps1 from the Health page");
}

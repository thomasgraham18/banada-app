//! The Server panel: a Minecraft server in a folder the owner picks. The
//! panel owns the server's process: it starts and stops it, shows its
//! console and takes commands. Tabs show what runs there, the console, the
//! mods in its `mods` folder and their config files, players, settings and backups.
//!
//! Two apps show this panel: the standalone server app (Banada Panel, `banada-panel`) and the
//! Banada admin tool. Each keeps the panel's [`Settings`] in its own config
//! file (saving them when [`McServerUi::take_settings_changed`] says so),
//! sends the log lines where it likes ([`log::set_logger`]). An app with its
//! own pack of mods may also let Mod settings copy a config into it
//! ([`ConfigTarget`]; Banada's is the Prism instance) and have something asked
//! before the server is started by hand ([`StartWarning`]).
//!
//! Reading a big mods folder opens every jar, and finding Java runs every
//! `java -version`, so both happen on threads of their own. The process's
//! output is read by its own threads (`mccp_core::mcprocess`); this panel
//! only looks at it once a frame.

mod asked;
mod backups;
mod console;
mod create;
mod friends;
mod helper;
pub mod log;
mod live;
mod mods;
mod modsettings;
pub mod motd;
mod page;
mod players;
pub mod ready;
mod settings;
pub mod theme;
mod update;

use std::{
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant, SystemTime},
};

use mccp_core::{
    mcbackup,
    mcprocess::{self, format_duration, JavaInstall, Memory, ServerProcess, State},
    mcserver::{self, Eula, Launch, Loader, ModInfo, ServerInfo},
};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, Align, Layout, Margin, RichText};

use serde::{Deserialize, Serialize};

use crate::theme::*;

/// The panel's choices, kept by the app that shows it. The JSON names start
/// with `mc_` so they sit beside the Banada admin tool's own settings in
/// its config file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// The Minecraft server's folder (not chosen yet: `None`).
    #[serde(default, rename = "mc_server")]
    pub server: Option<PathBuf>,
    /// The java.exe that runs it (`None`: the newest Java found).
    #[serde(default, rename = "mc_java")]
    pub java: Option<PathBuf>,
    /// Memory for the server, in MB (0: not set).
    #[serde(default = "default_min_mb", rename = "mc_memory_min_mb")]
    pub memory_min_mb: u32,
    #[serde(default = "default_max_mb", rename = "mc_memory_max_mb")]
    pub memory_max_mb: u32,
    /// Start the server again by itself after a crash.
    #[serde(default, rename = "mc_auto_restart")]
    pub auto_restart: bool,
    /// May the owner's helper restart the server from Discord
    /// (`mccp_core::mchelper`)?
    #[serde(default, rename = "mc_helper_restart")]
    pub helper_restart: bool,
    /// The owner's own Minecraft name, for "To me".
    #[serde(default, rename = "mc_me")]
    pub me: String,
    /// Restart the server every day at this local time ("05:00"; empty: never).
    #[serde(default, rename = "mc_restart_at")]
    pub restart_at: String,
    /// Back up the world before the daily restart.
    #[serde(default, rename = "mc_restart_backup")]
    pub restart_backup: bool,
    /// Back up the running server's world every this many hours (0: never).
    #[serde(default, rename = "mc_backup_hours")]
    pub backup_hours: u32,
    /// Automatic backups to keep, besides one a day for a week.
    #[serde(default = "default_backup_keep", rename = "mc_backup_keep")]
    pub backup_keep: u32,
    /// No automatic backup when nobody has played since the last one.
    #[serde(default = "yes", rename = "mc_backup_skip_idle")]
    pub backup_skip_idle: bool,
    /// Automatic backups also keep one a day for this many days.
    #[serde(default = "default_backup_days", rename = "mc_backup_days")]
    pub backup_days: u32,
    /// "Tell me when they're ready": mods that block a Minecraft update.
    #[serde(default, rename = "mc_ready_for", skip_serializing_if = "Option::is_none")]
    pub ready: Option<ready::ReadyAsk>,
}

fn default_backup_days() -> u32 {
    mcbackup::KEEP_DAYS as u32
}

fn default_backup_keep() -> u32 {
    8
}

fn yes() -> bool {
    true
}

fn default_min_mb() -> u32 {
    2048
}

fn default_max_mb() -> u32 {
    6144
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            server: None,
            java: None,
            me: String::new(),
            memory_min_mb: default_min_mb(),
            memory_max_mb: default_max_mb(),
            auto_restart: false,
            helper_restart: false,
            restart_at: String::new(),
            restart_backup: false,
            backup_hours: 0,
            backup_keep: default_backup_keep(),
            backup_skip_idle: true,
            backup_days: default_backup_days(),
            ready: None,
        }
    }
}

/// Words that differ between the apps showing the panel.
pub struct Header<'a> {
    /// The small line above the title ("Admin · Minecraft server").
    pub kicker: Option<&'a str>,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
}

/// Where the Mod settings tab can copy a config file for players.
pub trait ConfigTarget {
    /// The target's name, or why nothing can be copied now.
    fn name(&self) -> Result<String, String>;
    /// Copy the config file at `rel` (in the server `folder`) there. A
    /// different file already there is only replaced when `replace` is set.
    fn copy(&mut self, folder: &std::path::Path, rel: &str, replace: bool) -> Result<CopyResult, String>;
}

/// What [`ConfigTarget::copy`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyResult {
    Copied,
    /// It has the same file already.
    Same,
    /// It has a different file: ask first.
    WouldReplace,
}

/// Something the app wants asked before a button starts or restarts the
/// server. Starts the panel makes by itself, and the app's own, never wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartWarning {
    /// One plain line for Overview, with `fix` as a link after it.
    pub line: String,
    /// What Start and Restart ask first.
    pub question: String,
    /// The words that put it right (see [`McServerUi::take_fix_asked`]).
    pub fix: String,
}

/// The Minecraft EULA, which the owner must accept before the server runs.
const EULA_URL: &str = "https://aka.ms/MinecraftEULA";

/// What reading a server folder found.
pub struct Scan {
    pub folder: PathBuf,
    pub info: Result<ServerInfo, String>,
    pub mods: Result<Vec<ModInfo>, String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Overview,
    Console,
    Mods,
    ModSettings,
    Players,
    Settings,
    Backups,
}

impl Tab {
    const ALL: [Tab; 7] = [Tab::Overview, Tab::Console, Tab::Mods, Tab::ModSettings, Tab::Players, Tab::Settings, Tab::Backups];

    fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Console => "Console",
            Tab::Mods => "Mods",
            Tab::ModSettings => "Mod settings",
            Tab::Players => "Players",
            Tab::Settings => "Settings",
            Tab::Backups => "Backups",
        }
    }
}

#[derive(Default)]
pub struct McServerUi {
    /// How a player looks, by their name in small letters: Banada Admin knows
    /// its friends' buddies. Empty in Banada Panel, which shows an igloo.
    pub faces: std::collections::BTreeMap<String, banada_ui::buddy::Dressed>,
    /// The last reading of the chosen folder.
    pub scan: Option<Scan>,
    /// A reading in progress.
    loading: Option<Receiver<Scan>>,
    /// The last thing that happened here: (text, is_error).
    message: Option<(String, bool)>,
    tab: Tab,
    /// Narrows the mods list.
    filter: String,

    /// The server, once started (kept after it ends, for its console).
    pub process: Option<ServerProcess>,
    /// The end of the current process was dealt with (rescan, restart).
    end_handled: bool,
    /// Start again as soon as it has stopped (Restart).
    restart_after_stop: bool,

    /// Javas found on this PC (`None` until looked for).
    javas: Option<Vec<JavaInstall>>,
    java_loading: Option<Receiver<Vec<JavaInstall>>>,

    console_filter: String,
    command: String,
    history: Vec<String>,
    /// Where Up/Down is in `history`.
    history_pos: Option<usize>,
    /// "Kill the server?" is showing.
    confirm_kill: bool,
    settings: settings::SettingsForm,
    mr: mods::ModrinthUi,
    mod_settings: modsettings::ModSettingsUi,
    backups: backups::BackupsUi,
    players: players::PlayersUi,
    friends: friends::FriendsUi,
    live: live::LiveUi,
    asked: Option<asked::Restart>,
    helper: helper::HelperUi,
    /// "New server" is open.
    create: Option<create::CreateUi>,
    update: update::UpdateUi,
    ready: ready::ReadyUi,
    page: page::PageUi,
    /// When the current process was started (to find its crash report).
    started_at: Option<SystemTime>,
    /// The crash report of the last crash: (file, first lines).
    crash: Option<(PathBuf, Vec<String>)>,
    /// When the recent crashes happened (for auto-restart's limit).
    crash_times: Vec<Instant>,
    /// For background threads to wake the window (set every frame).
    egui: egui::Context,
    /// The settings changed: the app should save them.
    settings_changed: bool,
    /// The app's other servers, if it has several: their folders and ports.
    pub others: Others,
    /// The app lists several servers and adds new ones itself.
    pub many: bool,
    /// The server stopped during a backup: start it when that's done.
    start_after_backup: bool,
    /// Set while the app itself is changing the server's mods (the words say
    /// what it is doing): the panel then starts, restarts and changes nothing.
    pub hold: Option<String>,
    /// Set by the app each frame.
    pub start_warning: Option<StartWarning>,
    /// The warning's question is showing: `Some(true)` for Restart.
    asked_start: Option<bool>,
    /// The warning's fix was pressed.
    fix_asked: bool,
}

/// The same folder, however each path is spelled.
pub fn same_folder(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// What the other servers in the app have taken.
#[derive(Default)]
pub struct Others {
    pub folders: Vec<PathBuf>,
    pub ports: Vec<u16>,
}

impl McServerUi {
    /// Files are being changed (an update, a sync, a backup or restore, mods,
    /// a new server): closing or dropping the panel now could leave them half done.
    pub fn busy(&self) -> bool {
        self.hold.is_some() || self.backups.busy() || self.mr.working() || self.create.as_ref().is_some_and(|c| c.busy())
    }

    /// The app was asked to close while [`busy`](Self::busy).
    pub fn say_wait(&mut self) {
        self.message = Some(("Still working on the server's files. Close again when that's done.".into(), true));
    }

    /// Open the "New server" form.
    pub fn new_server(&mut self) {
        if !self.alive() && !self.busy() {
            self.message = None;
            self.create = Some(create::CreateUi::default());
        }
    }

    /// Is the "New server" form open (or a server being made)?
    pub fn creating(&self) -> bool {
        self.create.is_some()
    }

    /// The port in this server's settings (once its folder has been read).
    pub fn port(&self) -> Option<u16> {
        let properties = self.info()?.properties.as_ref()?;
        Some(properties.port())
    }

    /// The settings changed since the last call: save them.
    pub fn take_settings_changed(&mut self) -> bool {
        std::mem::take(&mut self.settings_changed)
    }

    /// The [`StartWarning`]'s fix was pressed since the last call.
    pub fn take_fix_asked(&mut self) -> bool {
        std::mem::take(&mut self.fix_asked)
    }

    /// Runs every frame, whichever page is showing (see [`tick`]).
    pub fn tick(&mut self, s: &mut Settings, egui: &egui::Context) {
        self.egui = egui.clone();
        tick(self, s);
        // After it, so a crash or a Restart has been dealt with.
        helper::tick(self, s);
    }

    /// Draw the panel in the rest of the window.
    pub fn draw(&mut self, ui: &mut egui::Ui, s: &mut Settings, header: &Header, target: Option<&mut dyn ConfigTarget>) {
        self.egui = ui.ctx().clone();
        draw(self, s, ui, header, target);
    }

    /// The app is closing: stop the server properly (it saves the world).
    pub fn shut_down(&self) {
        helper::closing(self);
        if let Some(p) = &self.process {
            if p.state().is_alive() {
                crate::log::info("stopping the Minecraft server because the app is closing");
                p.shut_down(Duration::from_secs(45));
            }
        }
    }

    /// Read the server folder and look for Java if that wasn't done yet, so
    /// the app can use the server before its page was ever opened.
    pub fn prepare(&mut self, s: &Settings, egui: &egui::Context) {
        let Some(folder) = &s.server else { return };
        if self.scan.as_ref().is_none_or(|scan| &scan.folder != folder) && self.loading.is_none() {
            self.rescan(folder.clone(), egui);
        }
        if self.javas.is_none() && self.java_loading.is_none() {
            self.find_java(egui);
        }
    }

    /// Is the folder read and Java looked for ([`McServerUi::prepare`])?
    pub fn prepared(&self, s: &Settings) -> bool {
        self.javas.is_some() && self.loading.is_none() && self.scan.as_ref().is_some_and(|scan| Some(&scan.folder) == s.server.as_ref())
    }

    /// Start the server for the app (also while `hold` is set).
    pub fn start_server(&mut self, s: &Settings) -> Result<(), String> {
        self.restart_after_stop = false;
        start(self, s);
        if self.alive() {
            return Ok(());
        }
        Err(self.message.as_ref().map(|(text, _)| text.clone()).unwrap_or_else(|| "The server couldn't be started.".into()))
    }

    /// Ask the server to save and stop, telling players why first.
    pub fn stop_server(&mut self, why: Option<&str>) -> Result<(), String> {
        self.restart_after_stop = false;
        let Some(p) = &self.process else { return Ok(()) };
        if !p.state().is_alive() {
            return Ok(());
        }
        if let Some(why) = why {
            let _ = p.send(&mccp_core::mcplayers::say(why));
        }
        p.stop().map_err(|e| e.to_string())
    }

    /// End the server at once (it didn't stop when asked).
    pub fn kill_server(&self) {
        if let Some(p) = &self.process {
            p.kill();
        }
    }

    /// The players on the server now.
    pub fn online(&self) -> Vec<String> {
        if self.alive() { self.players.online.names.iter().cloned().collect() } else { Vec::new() }
    }

    /// A world backup is being made or restored.
    pub fn backing_up(&self) -> bool {
        self.backups.busy()
    }

    /// Why the server crashed, from its crash report, if it wrote one.
    pub fn crash_words(&self) -> Option<String> {
        let (_, lines) = self.crash.as_ref()?;
        let lines = mcbackup::crash_summary(lines);
        // The error itself says more than the "Description:" above it.
        lines.iter().find(|l| !l.starts_with("Description:")).or(lines.first()).cloned()
    }

    /// Read `folder` again, on a thread of its own.
    pub fn rescan(&mut self, folder: PathBuf, egui: &egui::Context) {
        self.mod_settings.reload();
        let (tx, rx) = mpsc::channel();
        let egui = egui.clone();
        std::thread::spawn(move || {
            let info = mcserver::detect(&folder).map_err(|e| e.to_string());
            let mods = mcserver::list_mods(&folder).map_err(|e| e.to_string());
            let _ = tx.send(Scan { folder, info, mods });
            egui.request_repaint();
        });
        self.loading = Some(rx);
    }

    fn find_java(&mut self, egui: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let egui = egui.clone();
        std::thread::spawn(move || {
            let _ = tx.send(mcprocess::find_java());
            egui.request_repaint();
        });
        self.java_loading = Some(rx);
    }

    /// Take finished background work, if any.
    fn poll(&mut self) {
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(scan) => {
                    self.scan = Some(scan);
                    self.loading = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.loading = None;
                    self.message = Some(("Reading the server folder failed unexpectedly. Try Refresh.".into(), true));
                }
            }
        }
        self.mr.poll(&mut self.message);
        if let Some(rx) = &self.java_loading {
            match rx.try_recv() {
                Ok(javas) => {
                    self.javas = Some(javas);
                    self.java_loading = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.javas = Some(Vec::new());
                    self.java_loading = None;
                }
            }
        }
    }

    pub fn state(&self) -> Option<State> {
        self.process.as_ref().map(|p| p.state())
    }

    /// Is the server process alive (starting, running or stopping)?
    /// The console's last `n` lines, oldest first.
    pub fn tail(&self, n: usize) -> Vec<String> {
        let Some(process) = &self.process else { return Vec::new() };
        process.with_console(|c| {
            let lines: Vec<String> = c.lines().filter(|l| !l.quiet).map(|l| l.text.clone()).collect();
            lines[lines.len().saturating_sub(n)..].to_vec()
        })
    }

    pub fn alive(&self) -> bool {
        self.state().is_some_and(|s| s.is_alive())
    }

    pub fn info(&self) -> Option<&ServerInfo> {
        self.scan.as_ref().and_then(|s| s.info.as_ref().ok())
    }
}

/// What the owner did this frame.
enum Do {
    Choose,
    Refresh,
    Toggle { file: String, enabled: bool },
    Start,
    Stop,
    Restart,
    Kill,
    AcceptEula,
    BrowseJava,
    Send(String),
    SaveSettings(Vec<(String, String)>),
    Modrinth(mods::MrDo),
    Backup(backups::BackupDo),
    OpenFile(PathBuf),
    SetAutoRestart(bool),
    Player(mccp_core::mcplayers::Action, String),
    /// Undo "kept out" for a friend (by their key).
    LetIn(String),
    Players(players::PlayerDo),
    NewServer,
    Update(update::UpdateDo),
}

/// Runs every frame, whichever page is showing: notices the server ending
/// (rescan; start again after Restart) and keeps the uptime ticking.
fn tick(page: &mut McServerUi, s: &mut Settings) {
    page.poll();
    if page.mr.take_rescan() {
        if let Some(folder) = s.server.clone() {
            let egui = page.egui.clone();
            page.rescan(folder, &egui);
        }
    }
    create::tick(page, s);
    update::tick(page, s);
    backups::tick(page, s);
    ready::tick(page, s);
    players::tick(page, s.server.as_deref());
    if let Some(folder) = &s.server {
        friends::tick(page, folder);
    }
    live::tick(page, s);
    asked::tick(page, s);
    let Some(state) = page.state() else { return };
    if state.is_alive() {
        page.end_handled = false;
        page.egui.request_repaint_after(Duration::from_secs(1));
        return;
    }
    if page.end_handled {
        return;
    }
    page.end_handled = true;
    if let Some(folder) = s.server.clone() {
        let egui = page.egui.clone();
        page.rescan(folder, &egui);
    }
    if let State::Stopped { crashed: true, code } = state {
        crate::log::error(format!("Minecraft server stopped unexpectedly (exit code {code:?})"));
        page.restart_after_stop = false;
        page.crash = s.server.as_deref().zip(page.started_at).and_then(|(folder, since)| mcbackup::crash_report_since(folder, since));
        // Auto-restart: at most 3 crashes in 10 minutes, then it waits for the owner.
        page.crash_times.retain(|t| t.elapsed() < Duration::from_secs(600));
        page.crash_times.push(Instant::now());
        if page.hold.is_some() {
            // The app is trying new mods and deals with this itself.
            page.crash_times.pop();
        } else if s.auto_restart && page.crash_times.len() <= 3 {
            page.message = Some(("The server crashed, so it was started again.".into(), true));
            if page.backups.busy() {
                page.start_after_backup = true;
            } else {
                start(page, s);
                if let Some(p) = &page.process {
                    p.note("Started again after a crash.");
                }
            }
        } else {
            let more = if s.auto_restart { " It crashed 3 times in 10 minutes, so it wasn't started again." } else { "" };
            page.message = Some((format!("The server stopped unexpectedly. See Overview and Console for why.{more}"), true));
        }
    } else if page.restart_after_stop {
        page.restart_after_stop = false;
        if page.backups.busy() {
            page.start_after_backup = true;
        } else {
            start(page, s);
        }
    }
}

fn draw(page: &mut McServerUi, s: &mut Settings, ui: &mut egui::Ui, header: &Header, target: Option<&mut dyn ConfigTarget>) {
    let folder = look_at(page, s);
    let loading = page.loading.is_some();
    let alive = page.alive();
    let mut todo: Option<Do> = None;
    let mut anyway = None;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(look().ground).inner_margin(Margin { left: 24, right: 24, top: 16, bottom: 12 }))
        .show(ui, |ui| {
            let actions = |ui: &mut egui::Ui| {
                if page.create.is_some() {
                    None
                } else if folder.is_none() {
                    let choose = primary_button(ui, "Choose server folder…", true);
                    let new = outline_button(ui, "New server…", true);
                    if choose {
                        Some(Do::Choose)
                    } else {
                        new.then_some(Do::NewServer)
                    }
                } else {
                    let refresh = outline_button(ui, "Refresh", !loading);
                    let choose = outline_button(ui, "Change folder…", !alive);
                    let new = !page.many && outline_button(ui, "New server…", !alive);
                    if new {
                        Some(Do::NewServer)
                    } else if choose {
                        Some(Do::Choose)
                    } else if refresh {
                        Some(Do::Refresh)
                    } else {
                        None
                    }
                }
            };
            // Without a line above the title it is the tight header of a
            // busy app: a smaller title, the actions beside it.
            // A low window, or Compact, keeps the height for the tab.
            let short = neon::compact() || ui.ctx().content_rect().height() < 700.0;
            let pressed = if header.kicker.is_some() && !short {
                kit::page_header_with(ui, header.kicker, header.title, header.subtitle, actions)
            } else {
                let ((), pressed) = kit::split_row_or_stack(
                    ui,
                    "server-header",
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        kit::script_title(ui, header.title, 40.0);
                        if let Some(line) = header.subtitle.filter(|_| !short) {
                            ui.label(RichText::new(line).color(kit::pal::muted()));
                        }
                    },
                    actions,
                );
                ui.add_space(12.0);
                pressed
            };
            if pressed.is_some() {
                todo = pressed;
            }
            if let Some((text, is_error)) = &page.message {
                ui.add(egui::Label::new(RichText::new(text).color(if *is_error { kit::pal::error() } else { kit::pal::text_body() })).wrap());
                ui.add_space(12.0);
            }

            if page.create.is_some() {
                create::draw(ui, page, s);
                return;
            }
            let Some(folder) = &folder else {
                kit::card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "No server yet. Make a new one, or choose the folder your Minecraft server already \
                             runs from (the one with its server jar or run.bat).",
                        )
                        .color(kit::pal::muted()),
                    );
                });
                return;
            };
            if loading && page.scan.is_none() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Reading the server folder…").color(kit::pal::text_body()));
                });
                return;
            }
            if page.scan.as_ref().is_some_and(|scan| scan.info.is_err()) {
                let e = page.scan.as_ref().and_then(|scan| scan.info.as_ref().err()).cloned().unwrap_or_default();
                kit::card(ui, |ui| {
                    ui.label(RichText::new(folder.display().to_string()).font(mono(12.0)).color(kit::pal::muted()));
                    ui.label(RichText::new(format!("Couldn't read this folder: {e}")).color(kit::pal::error()));
                });
                return;
            }

            let pressed = status_panel(ui, page);
            if pressed.is_some() {
                todo = pressed;
            }
            ui.add_space(neon::section_gap().min(18.0));
            anyway = start_question(ui, page);
            tabs(ui, &mut page.tab);
            ui.add_space(16.0);
            let d = tab_body(ui, page, s, folder, loading, target);
            if d.is_some() {
                todo = d;
            }
        });

    act(page, s, todo, anyway);
}

/// Before either look of the page is drawn: read the folder and find Java if
/// that hasn't been done, and drop a question that no longer applies.
fn look_at(page: &mut McServerUi, s: &Settings) -> Option<PathBuf> {
    let folder = s.server.clone();
    let egui = page.egui.clone();
    // First visit (or the folder changed since the last reading): read it.
    if let Some(folder) = &folder {
        let stale = page.scan.as_ref().is_none_or(|scan| &scan.folder != folder);
        if stale && page.loading.is_none() {
            page.rescan(folder.clone(), &egui);
        }
    }
    if page.javas.is_none() && page.java_loading.is_none() {
        page.find_java(&egui);
    }
    // The question goes once it no longer applies.
    let alive = page.alive();
    if page.start_warning.is_none() || page.hold.is_some() || page.asked_start.is_some_and(|restart| restart != alive) {
        page.asked_start = None;
    }
    folder
}

/// Carry out what was pressed: `anyway` is "Start anyway".
fn act(page: &mut McServerUi, s: &mut Settings, todo: Option<Do>, anyway: Option<Do>) {
    if let Some(d) = anyway {
        perform(page, s, d);
    } else if let Some(d) = todo {
        // Only buttons come through here: the panel's own starts don't ask.
        match d {
            Do::Start | Do::Restart if page.start_warning.is_some() && page.hold.is_none() => {
                page.asked_start = Some(matches!(d, Do::Restart));
            }
            d => perform(page, s, d),
        }
    }
}

/// The chosen tab.
fn tab_body(
    ui: &mut egui::Ui,
    page: &mut McServerUi,
    s: &mut Settings,
    folder: &std::path::Path,
    loading: bool,
    target: Option<&mut dyn ConfigTarget>,
) -> Option<Do> {
    match page.tab {
        Tab::Overview => egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Clear of the scroll bar.
                egui::Frame::new().inner_margin(Margin { right: 12, ..Margin::ZERO }).show(ui, |ui| overview(ui, page, s)).inner
            })
            .inner,
        Tab::Console => {
            let height = ui.available_height();
            let mut d = None;
            let parts = [neon::column(3.0, 0), neon::column(1.0, 1)];
            neon::columns(ui, &parts, |ui, part| match part {
                0 => d = console::draw(ui, page, height),
                _ => on_now(ui, page),
            });
            d
        }
        Tab::Mods => egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| mods::draw(ui, page, loading))
            .inner,
        Tab::ModSettings => modsettings::draw(ui, page, folder, target),
        Tab::Players => players::draw(ui, page, s, folder),
        Tab::Settings => settings::draw(ui, page),
        Tab::Backups => backups::draw(ui, page, s, folder),
    }
}

/// "Start anyway?", after Start or Restart while the app has a warning.
/// Returns what to do when the answer is yes.
fn start_question(ui: &mut egui::Ui, page: &mut McServerUi) -> Option<Do> {
    let (restart, warning) = (page.asked_start?, page.start_warning.clone()?);
    let mut anyway = None;
    neon::panel(ui, kit::pal::amber(), |ui| {
        ui.add(egui::Label::new(RichText::new(&warning.question).color(kit::pal::amber())).wrap());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary_button(ui, &warning.fix, true) {
                page.fix_asked = true;
                page.asked_start = None;
            }
            if outline_button(ui, "Start anyway", true) {
                anyway = Some(if restart { Do::Restart } else { Do::Start });
                page.asked_start = None;
            }
            if link(ui, "Cancel", kit::pal::muted(), true) {
                page.asked_start = None;
            }
        });
    });
    ui.add_space(16.0);
    anyway
}

/// The row of tabs under the header.
fn tabs(ui: &mut egui::Ui, current: &mut Tab) {
    let labels = Tab::ALL.map(Tab::label);
    let chosen = Tab::ALL.iter().position(|t| t == current).unwrap_or(0);
    if let Some(i) = kit::tabs(ui, &labels, chosen) {
        *current = Tab::ALL[i];
    }
    ui.add_space(6.0);
    kit::divider(ui);
}

/// The bar over every tab: whether it runs, and the buttons that change that.
fn status_panel(ui: &mut egui::Ui, page: &mut McServerUi) -> Option<Do> {
    let mut todo = None;
    let info = page.info().cloned();
    let state = page.state();
    let alive = state.as_ref().is_some_and(|s| s.is_alive());
    let eula_ok = info.as_ref().is_some_and(|i| i.eula == Eula::Accepted);
    let can_start = info.as_ref().is_some_and(|i| i.launch.is_some()) && eula_ok && !alive;
    if let Some(warning) = page.start_warning.clone().filter(|_| page.asked_start.is_none()) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&warning.line).color(kit::pal::amber()));
            if link(ui, &warning.fix, accent(), true) {
                page.fix_asked = true;
            }
        });
        ui.add_space(8.0);
    }

    let (word, color) = match state {
        Some(State::Starting) => ("Starting", kit::pal::amber()),
        Some(State::Running) => ("Running", kit::pal::mint()),
        Some(State::Stopping) => ("Stopping", kit::pal::amber()),
        Some(State::Stopped { crashed: true, .. }) => ("Crashed", kit::pal::error()),
        _ => ("Stopped", kit::pal::muted()),
    };
    // Settings has its own coral button.
    let settings = page.tab == Tab::Settings;
    neon::panel(ui, color, |ui| {
        let ((), pressed) = kit::split_row_or_stack(
            ui,
            "server-status",
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    kit::dot(ui, color, 9.0);
                    ui.label(RichText::new(word).font(bold(22.0)).color(kit::pal::text()));
                    if alive && page.mod_settings.restart_needed() {
                        kit::badge(ui, "Restart needed", kit::Tone::Warn);
                    }
                    let mut words: Vec<String> = info.iter().filter(|i| i.looks_like_server()).map(|i| i.summary()).collect();
                    if let Some(p) = &page.process {
                        let time = format_duration(p.uptime());
                        words.push(if alive { format!("up {time}") } else { format!("ran for {time}") });
                    }
                    ui.label(RichText::new(words.join(" · ")).color(kit::pal::muted()));
                });
            },
            |ui| {
                let mut d = None;
                if alive {
                    if outline_button(ui, "Kill", true) {
                        d = Some(Do::Kill);
                    }
                    let can_stop = state != Some(State::Stopping);
                    let stop = if settings { outline_button(ui, "Stop", can_stop) } else { primary_button(ui, "Stop", can_stop) };
                    if stop {
                        d = Some(Do::Stop);
                    }
                    if outline_button(ui, "Restart", state == Some(State::Running)) {
                        d = Some(Do::Restart);
                    }
                } else {
                    let start = if settings { outline_button(ui, "Start server", can_start) } else { primary_button(ui, "Start server", can_start) };
                    if start {
                        d = Some(Do::Start);
                    }
                }
                d
            },
        );
        if pressed.is_some() {
            todo = pressed;
        }
        if page.confirm_kill {
            ui.label(
                RichText::new("Kill ends the server at once: anything not yet saved in the world is lost. Use Stop if you can.")
                    .color(kit::pal::amber()),
            );
            ui.horizontal(|ui| {
                if outline_button(ui, "Yes, kill it", true) {
                    todo = Some(Do::Kill);
                }
                if outline_button(ui, "Keep it running", true) {
                    page.confirm_kill = false;
                }
            });
        }
        if !alive && !eula_ok && info.is_some() {
            ui.label(RichText::new("The server can't start until Minecraft's EULA is accepted (on Overview).").color(kit::pal::muted()));
        }
    });
    todo
}

/// Who is playing right now.
fn on_now(ui: &mut egui::Ui, page: &mut McServerUi) {
    let names: Vec<String> = if page.alive() { page.players.online.names.iter().cloned().collect() } else { Vec::new() };
    let open = neon::heading(ui, &format!("On now · {}", names.len()), |ui| link(ui, "Open Players", accent(), true));
    for name in &names {
        ui.horizontal(|ui| {
            kit::dot(ui, kit::pal::mint(), 8.0);
            ui.label(RichText::new(name).font(bold(14.0)).color(kit::pal::text()));
        });
        neon::rule(ui);
    }
    if names.is_empty() {
        neon::note(ui, "Nobody is on.");
    }
    if open {
        page.tab = Tab::Players;
    }
}

/// The console's last lines and a box to type a command into.
fn latest(ui: &mut egui::Ui, page: &mut McServerUi) -> Option<Do> {
    let mut todo = None;
    let alive = page.alive();
    if neon::heading(ui, "Latest", |ui| link(ui, "Open Console", accent(), true)) {
        page.tab = Tab::Console;
    }
    let lines = page.tail(14);
    if lines.is_empty() {
        neon::note(ui, "Nothing yet. The server's output shows here once it starts.");
    }
    for line in lines {
        ui.add(egui::Label::new(RichText::new(line).font(mono(12.0)).color(kit::pal::text_body())).truncate());
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let send = outline_button(ui, "Send", alive && !page.command.trim().is_empty());
            let hint = if alive { "Type a command" } else { "Start the server to type commands" };
            let response = text_field_hint(ui, &mut page.command, alive, hint);
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (send || enter) && alive && !page.command.trim().is_empty() {
                todo = Some(Do::Send(std::mem::take(&mut page.command)));
                response.request_focus();
            }
        });
    });
    todo
}

/// The overview's four columns.
fn overview(ui: &mut egui::Ui, page: &mut McServerUi, s: &mut Settings) -> Option<Do> {
    let mut todo = None;
    let parts = [neon::column(1.0, 0), neon::column(1.4, 1), neon::column(0.8, 0), neon::column(1.1, 1)];
    neon::columns(ui, &parts, |ui, part| {
        let pressed = match part {
            0 => {
                let crash = overview_alerts(ui, page);
                live::draw(ui, page, s).or(crash)
            }
            1 => latest(ui, page),
            2 => {
                on_now(ui, page);
                None
            }
            _ => overview_setup(ui, page, s),
        };
        if pressed.is_some() {
            todo = pressed;
        }
    });
    todo
}

/// The last crash, and the EULA when it isn't accepted yet.
fn overview_alerts(ui: &mut egui::Ui, page: &mut McServerUi) -> Option<Do> {
    let mut todo = None;
    let info = page.info().cloned();
    if matches!(page.state(), Some(State::Stopped { crashed: true, .. })) {
        neon::panel(ui, kit::pal::error(), |ui| {
            ui.label(RichText::new("The server crashed").font(bold(16.0)).color(kit::pal::error()));
            match &page.crash {
                Some((path, lines)) => {
                    for line in mcbackup::crash_summary(lines) {
                        ui.add(egui::Label::new(RichText::new(line).font(mono(12.0)).color(kit::pal::text())).wrap());
                    }
                    ui.add_space(4.0);
                    if link(ui, "Open the crash report", accent(), true) {
                        todo = Some(Do::OpenFile(path.clone()));
                    }
                }
                None => {
                    ui.label(RichText::new("It wrote no crash report: the Console tab shows its last lines.").color(kit::pal::text_body()));
                }
            }
        });
        ui.add_space(neon::section_gap());
    }
    if let Some(info) = &info {
        if info.looks_like_server() && info.eula != Eula::Accepted {
            neon::panel(ui, kit::pal::amber(), |ui| {
                ui.label(RichText::new("Minecraft's EULA").font(bold(16.0)).color(kit::pal::text()));
                ui.label(
                    RichText::new(
                        "Mojang asks every server owner to accept the Minecraft End User License Agreement \
                         before the server runs. Accepting sets eula=true in this server's eula.txt.",
                    )
                    .color(kit::pal::text_body()),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if link(ui, "Read the EULA", accent(), true) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(EULA_URL));
                    }
                    ui.add_space(12.0);
                    if outline_button(ui, "I accept the EULA", true) {
                        todo = Some(Do::AcceptEula);
                    }
                });
            });
            ui.add_space(neon::section_gap());
        }
    }
    todo
}

fn overview_setup(ui: &mut egui::Ui, page: &mut McServerUi, s: &mut Settings) -> Option<Do> {
    let mut todo = None;
    let info = page.info().cloned();
    let alive = page.state().is_some_and(|s| s.is_alive());
    neon::heading(ui, "Java and memory", |_| ());
        let needed = info.as_ref().and_then(|i| i.minecraft_version.as_deref()).map(mcprocess::required_java);
        match (&page.javas, &page.java_loading) {
            (_, Some(_)) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Looking for Java…").color(kit::pal::text_body()));
                });
            }
            (Some(javas), None) => {
                let chosen = s.java.clone().or_else(|| javas.first().map(|j| j.path.clone()));
                let mut choices: Vec<(String, String)> =
                    javas.iter().map(|j| (j.path.display().to_string(), j.label())).collect();
                if let Some(c) = &s.java {
                    if !javas.iter().any(|j| &j.path == c) {
                        choices.push((c.display().to_string(), format!("Java · {}", c.display())));
                    }
                }
                let mut current = chosen.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                let selected_label = choices
                    .iter()
                    .find(|(v, _)| *v == current)
                    .map(|(_, l)| l.clone())
                    .unwrap_or_else(|| "No Java found".to_owned());
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if outline_button(ui, "Browse…", !alive) {
                            todo = Some(Do::BrowseJava);
                        }
                        ui.add_enabled_ui(!alive, |ui| {
                            if dropdown(ui, "mc-java", &selected_label, &choices, &mut current) {
                                s.java = Some(PathBuf::from(&current));
                                page.settings_changed = true;
                            }
                        });
                    });
                });
                let major = javas.iter().find(|j| Some(&j.path) == chosen.as_ref()).and_then(|j| j.major);
                if javas.is_empty() && s.java.is_none() {
                    ui.label(
                        RichText::new("No Java found on this PC. Install Java (for example Temurin) or use Browse… to pick java.exe.")
                            .color(kit::pal::amber()),
                    );
                } else if let (Some(need), Some(have)) = (needed, major) {
                    if have < need {
                        ui.label(RichText::new(format!("This Minecraft needs Java {need} or newer; this one is Java {have}.")).color(kit::pal::amber()));
                    }
                }
            }
            (None, None) => {}
        }
        ui.add_space(10.0);
        let mut changed = false;
        ui.horizontal(|ui| {
            kit::mono_label(ui, "Memory", 11.0, kit::pal::muted(), 0.12);
            ui.add_space(12.0);
            ui.label(RichText::new("at least").color(kit::pal::text_body()));
            changed |= ui
                .add_enabled(!alive, egui::DragValue::new(&mut s.memory_min_mb).range(0..=262_144).speed(64).suffix(" MB"))
                .changed();
            ui.add_space(8.0);
            ui.label(RichText::new("at most").color(kit::pal::text_body()));
            changed |= ui
                .add_enabled(!alive, egui::DragValue::new(&mut s.memory_max_mb).range(0..=262_144).speed(64).suffix(" MB"))
                .changed();
        });
        if changed {
            page.settings_changed = true;
        }
        if let Some(Launch::Script(script)) = info.as_ref().and_then(|i| i.launch.as_ref()) {
            if let Ok(plan) = mcprocess::plan_launch(info.as_ref().unwrap(), std::path::Path::new("java"), memory(s)) {
                if !plan.memory_applied {
                    ui.label(RichText::new(format!("{script} sets its own memory, so these numbers aren't used.")).color(kit::pal::muted()));
                }
            }
        }
    
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        kit::mono_label(ui, "Restart after a crash", 11.0, kit::pal::muted(), 0.12);
        ui.add_space(12.0);
        let on = s.auto_restart;
        if let Some(side) = kit::segmented(ui, ["On", "Off"], if on { 0 } else { 1 }, [kit::pal::mint(), kit::pal::muted()], true) {
            todo = Some(Do::SetAutoRestart(side == 0));
        }
        ui.label(RichText::new("at most 3 times in 10 minutes").color(kit::pal::muted()));
    });
    ui.add_space(10.0);
    helper::setting(ui, page, s);
    ui.add_space(10.0);
    live::schedule(ui, page, s);

    if let Some(info) = &info {
        ui.add_space(neon::section_gap());
        if let Some(d) = update::draw(ui, page, info) {
            todo = Some(d);
        }
        ui.add_space(neon::section_gap());
        let title = if info.looks_like_server() { info.summary() } else { "Not a server folder".to_owned() };
        neon::fold(ui, "this-server", "This server", &title, !info.looks_like_server(), |ui| summary_card(ui, info));
    }
    todo
}

fn memory(s: &Settings) -> Memory {
    Memory { min_mb: s.memory_min_mb, max_mb: s.memory_max_mb }
}

fn summary_card(ui: &mut egui::Ui, info: &ServerInfo) {
    ui.scope(|ui| {
        ui.label(RichText::new(info.folder.display().to_string()).font(mono(12.0)).color(kit::pal::muted()));
        ui.add_space(6.0);
        if !info.looks_like_server() {
            ui.label(RichText::new("This doesn't look like a Minecraft server folder").font(bold(16.0)).color(kit::pal::text()));
            ui.label(
                RichText::new(
                    "There's no server jar, start script, eula.txt or server.properties here. \
                     Choose the folder the server runs from.",
                )
                .color(kit::pal::amber()),
            );
            return;
        }
        ui.label(RichText::new(info.summary()).font(bold(18.0)).color(kit::pal::text()));
        ui.add_space(12.0);
        let starts = match &info.launch {
            Some(Launch::Jar(jar)) => format!("java -jar {jar}"),
            Some(Launch::Script(script)) => script.clone(),
            None => "Not found".to_owned(),
        };
        fact(ui, "Starts with", |ui| {
            ui.label(RichText::new(starts).font(mono(13.0)).color(kit::pal::text()));
        });
        fact(ui, "EULA", |ui| {
            let (label, tone) = match info.eula {
                Eula::Accepted => ("Accepted", kit::Tone::Ok),
                Eula::NotAccepted => ("Not accepted", kit::Tone::Warn),
                Eula::Missing => ("Not yet", kit::Tone::Neutral),
            };
            kit::badge(ui, label, tone);
        });
        if let Some(p) = &info.properties {
            fact(ui, "Port", |ui| {
                ui.label(RichText::new(p.port().to_string()).font(mono(13.0)).color(kit::pal::text()));
            });
            if let Some(message) = p.get("motd").filter(|v| !v.is_empty()) {
                fact(ui, "Message", |ui| {
                    ui.vertical(|ui| motd::preview(ui, &mccp_core::motd::Motd::parse(message), "Your server"));
                });
            }
            for (key, label) in [("level-name", "World"), ("max-players", "Max players"), ("gamemode", "Game mode")] {
                if let Some(value) = p.get(key).filter(|v| !v.is_empty()) {
                    fact(ui, label, |ui| {
                        ui.add(egui::Label::new(RichText::new(value).color(kit::pal::text())).truncate());
                    });
                }
            }
        }
        for note in &info.notes {
            ui.add_space(6.0);
            ui.label(RichText::new(note).color(kit::pal::amber()));
        }
    });
}

/// One "LABEL  value" line of the summary.
fn fact(ui: &mut egui::Ui, label: &str, value: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(130.0, 24.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(130.0);
            kit::mono_label(ui, label, 11.0, kit::pal::muted(), 0.12);
        });
        value(ui);
    });
}

/// Start the server with the chosen Java and memory.
fn start(page: &mut McServerUi, s: &Settings) {
    if page.alive() {
        return;
    }
    if page.backups.busy() {
        page.message = Some(("The world is being backed up or restored. Start the server when that's done.".into(), true));
        return;
    }
    let Some(info) = page.info().cloned() else { return };
    if info.eula != Eula::Accepted {
        page.message = Some(("Accept Minecraft's EULA first (Overview).".into(), true));
        return;
    }
    let java = s
        .java
        .clone()
        .or_else(|| page.javas.as_ref().and_then(|j| j.first()).map(|j| j.path.clone()))
        .unwrap_or_else(|| PathBuf::from("java"));
    let plan = match mcprocess::plan_launch(&info, &java, memory(s)) {
        Ok(plan) => plan,
        Err(e) => {
            page.message = Some((e.to_string(), true));
            return;
        }
    };
    // Another program's server on this world (ours isn't running: see above).
    if s.server.as_deref().is_some_and(mcserver::running_elsewhere) {
        page.message = Some((mcserver::RUNNING_ELSEWHERE.into(), true));
        return;
    }
    let egui = page.egui.clone();
    page.friends.reset();
    if let Some(folder) = &s.server {
        friends::before_start(page, folder);
    }
    match ServerProcess::start(plan, Arc::new(move |_| egui.request_repaint())) {
        Ok(p) => {
            crate::log::info(format!("started the Minecraft server: {}", p.plan().display()));
            page.process = Some(p);
            page.players.reset();
            page.live.reset();
            page.backups.server_started();
            page.mod_settings.server_started();
            page.started_at = Some(SystemTime::now());
            page.crash = None;
            page.end_handled = false;
            page.message = None;
        }
        Err(e) => {
            crate::log::error(format!("couldn't start the Minecraft server: {e}"));
            page.message = Some((e.to_string(), true));
        }
    }
}

fn perform(page: &mut McServerUi, s: &mut Settings, d: Do) {
    let egui = page.egui.clone();
    if let Some(what) = &page.hold {
        // Stop and Kill still work; what the app is doing then notices.
        let clashes = matches!(
            d,
            Do::Choose | Do::NewServer | Do::Update(_) | Do::Toggle { .. } | Do::Start | Do::Restart | Do::Modrinth(_) | Do::Backup(_) | Do::SaveSettings(_)
        );
        if clashes {
            page.message = Some((format!("{what} Wait until that's done."), true));
            return;
        }
    }
    match d {
        Do::NewServer => {
            if !page.alive() && !page.busy() {
                page.message = None;
                page.create = Some(create::CreateUi::default());
            }
        }
        Do::Choose => {
            if page.busy() {
                page.say_wait();
                return;
            }
            let mut dialog = rfd::FileDialog::new().set_title("Choose your Minecraft server's folder");
            if let Some(current) = &s.server {
                dialog = dialog.set_directory(current);
            }
            if let Some(folder) = dialog.pick_folder() {
                if page.others.folders.iter().any(|other| same_folder(other, &folder)) {
                    page.message = Some(("That server is already in the list.".into(), true));
                    return;
                }
                crate::log::info(format!("Minecraft server folder: {}", folder.display()));
                s.server = Some(folder.clone());
                page.settings_changed = true;
                    page.message = None;
                page.filter.clear();
                page.backups.reload_list();
                if !page.alive() {
                    page.process = None;
                }
                page.rescan(folder, &egui);
            }
        }
        Do::Refresh => {
            if let Some(folder) = s.server.clone() {
                page.message = None;
                page.rescan(folder, &egui);
            }
            page.find_java(&egui);
            page.backups.reload_list();
        }
        Do::Toggle { file, enabled } => {
            let Some(folder) = s.server.clone() else { return };
            match mcserver::set_mod_enabled(&folder, &file, enabled) {
                Ok(new_file) => {
                    let what = if enabled { "Turned on" } else { "Turned off" };
                    crate::log::info(format!("{what} mod {file} -> {new_file}"));
                    let mut name = new_file.clone();
                    if let Some(Ok(mods)) = page.scan.as_mut().map(|s| &mut s.mods) {
                        if let Some(m) = mods.iter_mut().find(|m| m.file == file) {
                            m.file = new_file;
                            m.enabled = enabled;
                            name = m.name.clone();
                        }
                    }
                    page.message = Some((format!("{what} {name}. It takes effect the next time the server starts."), false));
                }
                Err(e) => {
                    crate::log::error(format!("couldn't change mod {file}: {e}"));
                    page.message = Some((format!("Couldn't change {file}: {e}"), true));
                    // The folder may have changed under us: read it again.
                    page.rescan(folder, &egui);
                }
            }
        }
        Do::Start => {
            page.restart_after_stop = false;
            start(page, s);
        }
        Do::Stop => {
            page.live.call_off();
            helper::stopped(page);
            page.restart_after_stop = false;
            page.start_after_backup = false;
            if let Some(Err(e)) = page.process.as_ref().map(|p| p.stop()) {
                page.message = Some((e.to_string(), true));
            }
        }
        Do::Restart => {
            if let Some(p) = &page.process {
                p.note("Restarting…");
                match p.stop() {
                    Ok(()) => page.restart_after_stop = true,
                    Err(e) => page.message = Some((e.to_string(), true)),
                }
            }
        }
        Do::Kill => {
            if !page.confirm_kill {
                page.confirm_kill = true;
                return;
            }
            page.confirm_kill = false;
            helper::stopped(page);
            page.restart_after_stop = false;
            if let Some(p) = &page.process {
                crate::log::info("killed the Minecraft server");
                p.kill();
            }
        }
        Do::AcceptEula => {
            let Some(folder) = s.server.clone() else { return };
            match mcprocess::accept_eula(&folder) {
                Ok(()) => {
                    crate::log::info("accepted the Minecraft EULA for the server");
                    page.message = Some(("EULA accepted.".into(), false));
                    page.rescan(folder, &egui);
                }
                Err(e) => page.message = Some((format!("Couldn't change eula.txt: {e}"), true)),
            }
        }
        Do::BrowseJava => {
            let mut dialog = rfd::FileDialog::new().set_title("Choose java.exe").add_filter("Java", &["exe"]);
            if let Some(current) = s.java.as_ref().and_then(|p| p.parent()) {
                dialog = dialog.set_directory(current);
            }
            if let Some(java) = dialog.pick_file() {
                s.java = Some(java);
                page.settings_changed = true;
            }
        }
        Do::Modrinth(what) => mods::perform(page, s, what),
        Do::Update(what) => update::perform(page, s, what),
        Do::Backup(what) => backups::perform(page, s, what),
        Do::OpenFile(path) => {
            let _ = std::process::Command::new("explorer").arg(&path).spawn();
        }
        Do::LetIn(key) => {
            let Some(folder) = s.server.clone() else { return };
            match mccp_core::mcfriends::let_in(&folder, &key) {
                Ok(()) => {
                    page.friends.soon();
                    page.players.reread();
                }
                Err(e) => page.message = Some((e, true)),
            }
        }
        Do::Players(what) => players::apply(page, s, what),
        Do::Player(action, name) => {
            use mccp_core::mcplayers::Action;
            if let Some(folder) = s.server.clone().filter(|_| page.alive()) {
                match action {
                    Action::WhitelistRemove if friends::remove(page, &folder, &name) => return,
                    Action::WhitelistAdd => friends::claimed(page, &folder, &name),
                    _ => {}
                }
            }
            let (Some(p), Some(command)) = (&page.process, mccp_core::mcplayers::command(action, &name)) else { return };
            match p.send(&command) {
                Ok(()) => {
                    crate::log::info(format!("player command: {command}"));
                    page.players.reread();
                }
                Err(e) => page.message = Some((e.to_string(), true)),
            }
        }
        Do::SetAutoRestart(on) => {
            s.auto_restart = on;
            page.settings_changed = true;
        }
        Do::SaveSettings(changes) => {
            let Some(folder) = s.server.clone() else { return };
            match mcserver::save_properties(&folder, &changes) {
                Ok(()) => {
                    let keys: Vec<&str> = changes.iter().map(|(k, _)| k.as_str()).collect();
                    crate::log::info(format!("saved server.properties: {}", keys.join(", ")));
                    page.settings.mark_saved();
                    let when = if page.alive() { " Restart the server for them to apply." } else { "" };
                    page.message = Some((format!("Saved {}.{when}", plural(changes.len(), "setting")), false));
                    page.rescan(folder, &egui);
                }
                Err(e) => page.message = Some((format!("Couldn't save server.properties: {e}"), true)),
            }
        }
        Do::Send(command) => {
            let mut words = command.trim().trim_start_matches('/').split_whitespace();
            if let (Some("whitelist"), Some("add"), Some(name), Some(folder)) = (words.next(), words.next(), words.next(), s.server.clone()) {
                friends::claimed(page, &folder, name);
            }
            if let Some(p) = &page.process {
                match p.send(&command) {
                    Ok(()) => {
                        if page.history.last() != Some(&command) {
                            page.history.push(command.clone());
                        }
                        if command.trim().trim_start_matches('/').eq_ignore_ascii_case("stop") {
                            page.restart_after_stop = false;
                        }
                    }
                    Err(e) => page.message = Some((e.to_string(), true)),
                }
            }
        }
    }
}

/// Mods by state, for the Mods tab heading.
fn mods_heading(mods: &[ModInfo]) -> String {
    let (on, off) = mcserver::count_enabled(mods);
    if off == 0 {
        format!("Mods · {on} on")
    } else {
        format!("Mods · {on} on · {off} off")
    }
}

fn loader_of(page: &McServerUi) -> Loader {
    page.info().map(|i| i.loader).unwrap_or(Loader::Unknown)
}

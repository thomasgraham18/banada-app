//! The window: owns all state, applies what the worker reports, and routes to
//! the pages. Like the app, a left navigation leads to Mods, Downloads and
//! Publish; a pack opens in the builder. Each page lives in its own file.

use std::{
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{Arc, Mutex},
};

use banada_admin::{
    workspace::{move_download_packs, GameDoc, PackDoc, Workspace, DOWNLOADS_FOLDER},
    MINECRAFT_FOLDER,
    AdminError, Experience, PackPlan, RequestLog, ServerHandle, ServerOptions,
};
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::{
    builder::{self, BuilderState},
    config::{self, Config},
    downloads_page,
    minecraft_page::{self, MinecraftUi, PendingImport},
    mods_page::{self, GameForm},
    server_page,
    theme::{self, *},
    worker::{self, Ctx, Event, Handle, Tunnel},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Setup,
    Mods,
    Downloads,
    Minecraft,
    Server,
    Builder,
}

pub struct App {
    pub egui: egui::Context,
    pub config: Config,
    pub ws: Option<Workspace>,
    pub handle: Option<Handle>,
    pub screen: Screen,

    pub games: Vec<GameDoc>,
    pub plans: Vec<PackPlan>,
    /// Slug of the game shown on the Mods page (empty while none is chosen).
    pub selected_game: String,
    pub form: GameForm,
    pub saved_form: GameForm,
    /// Set while a "new pack" name box is open (Mods or Downloads).
    pub new_pack: Option<String>,
    /// Set while the "new game" name box is open on the Mods page.
    pub new_game: Option<String>,
    /// A pack or game waiting for "yes, delete".
    pub confirm_delete: Option<crate::mods_page::DeleteTarget>,

    pub builder: BuilderState,
    /// The Minecraft page's import and details form.
    pub minecraft: MinecraftUi,

    /// What the worker is doing right now (None = idle).
    pub busy: Option<String>,
    /// The latest progress line from the worker.
    pub progress: Option<String>,
    /// The last result to show: (text, is_error).
    pub status: Option<(String, bool)>,
    /// What the public address answers. None until the first check.
    pub tunnel: Option<Tunnel>,

    /// The built-in server for `site/`, while it runs.
    pub server: Option<ServerHandle>,
    /// Why the server isn't running, when starting it failed.
    pub server_error: Option<String>,
    /// Filled in by the server's threads; read by the status bar.
    pub server_stats: Arc<Mutex<ServerStats>>,
}

/// What the status bar shows about requests.
#[derive(Default)]
pub struct ServerStats {
    pub count: u64,
    pub last: Option<RequestLog>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        crate::log::init();
        crate::log::info(concat!("banada admin ", env!("CARGO_PKG_VERSION"), " started"));
        let config = config::load();
        let mut app = App {
            egui: cc.egui_ctx.clone(),
            config: config.clone(),
            ws: None,
            handle: None,
            screen: Screen::Setup,
            games: Vec::new(),
            plans: Vec::new(),
            selected_game: String::new(),
            form: GameForm::default(),
            saved_form: GameForm::default(),
            new_pack: None,
            new_game: None,
            confirm_delete: None,
            builder: BuilderState::default(),
            minecraft: MinecraftUi::default(),
            busy: None,
            progress: None,
            status: None,
            tunnel: None,
            server: None,
            server_error: None,
            server_stats: Arc::default(),
        };
        if let Some(root) = config.workspace.filter(|p| p.is_dir()) {
            app.start_workspace(root);
        }
        app
    }

    /// Open (and if needed create) a workspace folder and load it.
    pub fn start_workspace(&mut self, root: PathBuf) {
        let ws = Workspace::new(root.clone());
        if let Err(e) = ws.init() {
            self.status = Some((e.to_string(), true));
            return;
        }
        self.config.workspace = Some(root);
        config::save(&self.config);
        self.handle = Some(worker::spawn(ws.clone(), self.config.base_url.clone(), self.egui.clone()));
        self.ws = Some(ws);
        self.screen = Screen::Mods;
        if self.config.auto_serve {
            self.start_server();
        }
        // Download packs now have their own folder: move any found in a
        // game's folder there (only the folder moves; nothing published changes).
        self.job("loading", |ctx| {
            // Load the workspace even if the move fails, then say why.
            let moved = move_download_packs(&ctx.ws.mock());
            ctx.reload()?;
            let report = moved.map_err(|e| {
                banada_admin::AdminError::Invalid(format!("Couldn't move download packs into Downloads: {e}"))
            })?;
            let mut message = String::new();
            if !report.moved.is_empty() {
                message = format!(
                    "Moved {} into Downloads: {}",
                    plural(report.moved.len(), "download pack"),
                    report.moved.join(", ")
                );
            }
            for (id, why) in &report.skipped {
                message.push_str(&format!(" Left {id} where it is: {why}."));
            }
            Ok(message.trim().to_owned())
        });
    }

    /// Serve the workspace's `site/` on 127.0.0.1:<serve_port>. Binding is
    /// quick, so this runs on the UI thread; requests are answered on the
    /// server's own threads.
    pub fn start_server(&mut self) {
        self.stop_server();
        let Some(ws) = &self.ws else {
            self.server_error = Some("choose a workspace folder first".into());
            return;
        };
        let mut opts = ServerOptions::new(ws.site());
        opts.addr = SocketAddr::from((Ipv4Addr::LOCALHOST, self.config.serve_port));
        let stats = self.server_stats.clone();
        let egui = self.egui.clone();
        // Runs on a server thread: only a short lock and a repaint request.
        let on_request = Arc::new(move |log: RequestLog| {
            if let Ok(mut s) = stats.lock() {
                s.count += 1;
                s.last = Some(log);
            }
            egui.request_repaint();
        });
        match banada_admin::start_server(opts, on_request) {
            Ok(handle) => {
                crate::log::info(format!("serving on port {}", self.config.serve_port));
                self.server = Some(handle);
                self.server_error = None;
            }
            Err(e) => {
                crate::log::error(format!("couldn't start serving: {e}"));
                self.server_error = Some(e.to_string());
            }
        }
    }

    pub fn stop_server(&mut self) {
        if let Some(server) = self.server.take() {
            server.stop();
            crate::log::info("stopped serving");
        }
    }

    /// Start / Stop (status bar and Publish page); remembered for next launch.
    pub fn toggle_server(&mut self) {
        if self.server.is_some() {
            self.stop_server();
            self.server_error = None;
            self.config.auto_serve = false;
        } else {
            self.start_server();
            self.config.auto_serve = true;
        }
        config::save(&self.config);
    }

    /// Queue a job for the worker thread.
    pub fn job(
        &mut self,
        label: &str,
        f: impl FnOnce(&Ctx) -> Result<String, AdminError> + Send + 'static,
    ) {
        let Some(handle) = &self.handle else { return };
        self.busy = Some(label.to_owned());
        self.progress = None;
        self.status = None;
        if handle.jobs.send(Box::new(f)).is_err() {
            self.busy = None;
            self.status = Some(("the admin tool's worker stopped; please restart it".into(), true));
        }
    }

    pub fn reload(&mut self) {
        self.job("loading", |ctx| ctx.reload().map(|_| String::new()));
    }

    pub fn plan_for(&self, pack_id: &str) -> Option<&PackPlan> {
        self.plans.iter().find(|p| p.id == pack_id)
    }

    /// Games shown on the Mods page: every game folder except Downloads and
    /// Minecraft (unless one holds mod packs, which only happens with old layouts).
    pub fn mod_games(&self) -> Vec<&GameDoc> {
        self.games
            .iter()
            .filter(|g| {
                let special = g.slug.eq_ignore_ascii_case(DOWNLOADS_FOLDER) || g.slug.eq_ignore_ascii_case(MINECRAFT_FOLDER);
                !special || g.packs.iter().any(|p| p.config.experience == Experience::Mods)
            })
            .collect()
    }

    /// Every download pack, with the folder it is in (normally `downloads`).
    pub fn download_packs(&self) -> Vec<(String, &PackDoc)> {
        self.games
            .iter()
            .flat_map(|g| g.packs.iter().map(move |p| (g.slug.clone(), p)))
            .filter(|(game, p)| {
                p.config.experience == Experience::Files || game.eq_ignore_ascii_case(DOWNLOADS_FOLDER)
            })
            .collect()
    }

    pub fn dirty(&self) -> bool {
        self.form != self.saved_form
    }

    fn drain_events(&mut self) {
        let Some(handle) = &self.handle else { return };
        let mut events = Vec::new();
        while let Ok(event) = handle.events.try_recv() {
            events.push(event);
        }
        for event in events {
            match event {
                Event::Loaded { games, plans } => {
                    self.games = games;
                    self.plans = plans;
                    self.after_load();
                }
                Event::Tree { pack_id, tree } => {
                    if self.builder.pack == pack_id {
                        self.builder.tree = Some(tree);
                    }
                }
                Event::Progress(text) => self.progress = Some(text),
                Event::Done(text) => {
                    crate::log::info(&text);
                    self.status = Some((text, false));
                }
                Event::Failed(text) => {
                    crate::log::error(&text);
                    self.status = Some((text, true));
                }
                Event::Idle => {
                    self.busy = None;
                    self.progress = None;
                }
                Event::Tunnel(up) => self.tunnel = Some(up),
                Event::ExportPreview { zip, preview, into } => {
                    let name = preview.instance_name.clone().unwrap_or_default();
                    self.minecraft.pending = Some(PendingImport { zip, preview, into, name });
                }
            }
        }
    }

    /// Keep the selected game valid and refresh its name from disk when it
    /// has no unsaved edits.
    fn after_load(&mut self) {
        let games: Vec<GameDoc> = self.mod_games().into_iter().cloned().collect();
        if !games.iter().any(|g| g.slug == self.selected_game) {
            self.selected_game = games.first().map(|g| g.slug.clone()).unwrap_or_default();
            self.form = games.first().map(GameForm::from_doc).unwrap_or_default();
            self.saved_form = self.form.clone();
        } else if !self.dirty() {
            if let Some(doc) = games.iter().find(|g| g.slug == self.selected_game) {
                self.form = GameForm::from_doc(doc);
                self.saved_form = self.form.clone();
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();
        // The server stopped by itself (rare: its socket failed): say so.
        if let Some(why) = self.server.as_ref().and_then(|s| s.failure()) {
            crate::log::error(format!("the server stopped: {why}"));
            self.server = None;
            self.server_error = Some(why);
        }
        match self.screen {
            Screen::Setup => draw_setup(self, ui),
            Screen::Mods => mods_page::draw(self, ui),
            Screen::Downloads => downloads_page::draw(self, ui),
            Screen::Minecraft => minecraft_page::draw(self, ui),
            Screen::Server => server_page::draw(self, ui),
            Screen::Builder => builder::draw(self, ui),
        }
    }

    /// Closing the window stops serving (the public address then can't be reached).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_server();
    }
}

// ----------------------------------------------------------- Shared chrome ---

/// Top bar: brand, a breadcrumb, and whatever goes on the right.
pub fn top_bar(ui: &mut egui::Ui, trail: &str, last: &str, right: impl FnOnce(&mut egui::Ui)) {
    egui::Panel::top("top")
        .exact_size(45.0)
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(16, 0)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                brand(ui);
                ui.add_space(8.0);
                ui.label(RichText::new(trail).font(regular(14.0)).color(MUTED));
                ui.label(RichText::new(last).font(regular(14.0)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
        });
}

/// "GET /manifests/a-long-pack-name.json 200", with a long path shortened.
fn last_request(log: &RequestLog) -> String {
    const MAX: usize = 28;
    let path = if log.path.chars().count() > MAX {
        format!("{}…", log.path.chars().take(MAX - 1).collect::<String>())
    } else {
        log.path.clone()
    };
    format!("{} {path} {}", log.method, log.status)
}

/// The left navigation and the status bar, shared by every page except
/// setup. `current` is the page to highlight.
pub fn chrome(ui: &mut egui::Ui, app: &mut App, current: Screen) {
    status_bar(ui, app);
    let mut go = None;
    let pending = server_page::changes(app).len();
    egui::Panel::left("nav")
        .exact_size(kit::NAV_WIDTH)
        .resizable(false)
        .frame(egui::Frame::new().fill(kit::NAV_BG).inner_margin(Margin::symmetric(12, 24)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                brand(ui);
            });
            ui.add_space(24.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            for (screen, label, dot) in [
                (Screen::Mods, "Mods", false),
                (Screen::Downloads, "Downloads", false),
                (Screen::Minecraft, "Minecraft", false),
                (Screen::Server, "Publish", pending > 0),
            ] {
                if kit::nav_item(ui, label, current == screen, dot).clicked() && app.screen != screen {
                    go = Some(screen);
                }
            }
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).font(mono(12.0)).color(MUTED));
                });
            });
        });
    if let Some(screen) = go {
        app.go(screen);
    }
}

impl App {
    /// Switch pages (leaving the builder saves what it still holds).
    pub fn go(&mut self, screen: Screen) {
        if self.screen == Screen::Builder {
            builder::leave(self);
        }
        self.screen = screen;
        self.new_pack = None;
        self.new_game = None;
        self.confirm_delete = None;
        self.status = None;
    }
}

/// What the public address says, in words, with a colour.
pub fn tunnel_text(app: &App) -> (egui::Color32, &'static str) {
    match app.tunnel {
        Some(Tunnel::Up) => (GREEN, "Online"),
        Some(Tunnel::NotPublished) => (AMBER, "Reachable, nothing published yet"),
        Some(Tunnel::Down) => (RED, "Can't be reached"),
        None => (MUTED, "Checking…"),
    }
}

/// Bottom status bar: this PC's server and the public address.
fn status_bar(ui: &mut egui::Ui, app: &mut App) {
    let (dot, text) = tunnel_text(app);
    let host = app
        .config
        .base_url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    let port = app.config.serve_port;
    let serving = app.server.is_some();
    let error = app.server_error.clone();
    let requests = if serving {
        app.server_stats.lock().ok().and_then(|s| {
            s.last.as_ref().map(|last| format!("{} requests · last {}", s.count, last_request(last)))
        })
    } else {
        None
    };
    let mut toggle = false;
    egui::Panel::bottom("status")
        .exact_size(32.0)
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(12, 0)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                status_dot(ui, dot);
                ui.label(RichText::new(format!("{host}: {text}")).color(MUTED));
                match (&error, serving) {
                    (_, true) => {
                        status_dot(ui, GREEN);
                        ui.label(RichText::new(format!("Serving on this PC, port {port}")).color(MUTED));
                        ui.add_space(-8.0);
                        toggle = link(ui, "Stop", MUTED, true);
                    }
                    (Some(e), false) => {
                        status_dot(ui, RED);
                        ui.add(egui::Label::new(RichText::new(e).color(RED)).truncate());
                        ui.add_space(-8.0);
                        toggle = link(ui, "Start", ACCENT, true);
                    }
                    (None, false) => {
                        status_dot(ui, MUTED);
                        ui.label(RichText::new("Not serving").color(MUTED));
                        ui.add_space(-8.0);
                        toggle = link(ui, "Start", ACCENT, true);
                    }
                }
                if let Some(r) = &requests {
                    ui.add(egui::Label::new(RichText::new(r).color(MUTED)).truncate());
                }
            });
        });
    if toggle {
        app.toggle_server();
    }
}

/// The small `●` before a status, tucked up against its text.
fn status_dot(ui: &mut egui::Ui, color: egui::Color32) {
    ui.label(RichText::new("●").color(color).size(9.0));
    ui.add_space(-10.0);
}

/// First run: pick the folder that will hold the packs.
fn draw_setup(app: &mut App, ui: &mut egui::Ui) {
    top_bar(ui, "", "Set up", |_| {});
    let mut chosen: Option<PathBuf> = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(24, 64)))
        .show(ui, |ui| {
            let width = ui.available_width().min(640.0);
            ui.horizontal_top(|ui| {
                ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.label(RichText::new("Where should your packs live?").font(bold(22.0)));
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            "This folder holds mock (the packs you build), site (what your server \
                             shares with friends) and build (test builds).",
                        )
                        .color(DESC),
                    );
                    ui.add_space(24.0);
                    let default = config::default_workspace();
                    ui.label(RichText::new(format!("Suggested: {}", default.display())).color(MUTED));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Use this folder", true) {
                            chosen = Some(default.clone());
                        }
                        if outline_button(ui, "Choose another folder…", true) {
                            chosen = rfd::FileDialog::new()
                                .set_title("Choose the workspace folder")
                                .pick_folder();
                        }
                    });
                    if let Some((text, true)) = &app.status {
                        ui.add_space(16.0);
                        ui.label(RichText::new(text).color(RED));
                    }
                });
            });
        });
    status_bar(ui, app);
    if let Some(root) = chosen {
        app.start_workspace(root);
    }
}

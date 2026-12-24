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
    inbox_page::{self, InboxUi},
    mcserver_page::{self, McServerUi},
    minecraft_page::{self, MinecraftUi, PendingImport},
    mods_page::{self, GameForm},
    server_page,
    usage_page,
    theme::{self, *},
    worker::{self, Ctx, Event, Handle, Tunnel},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Choosing the workspace folder, the first time.
    FirstRun,
    /// What needs doing, releasing and the message to friends.
    Today,
    Mods,
    Downloads,
    Minecraft,
    /// The Minecraft server friends join (nav label "Server").
    McServer,
    /// Friends who may need help.
    Inbox,
    Usage,
    /// Everyone's buddy and igloo, with gifts.
    Buddies,
    /// Banada Bot's panel.
    Bot,
    /// Checks the owner runs on this PC (see `testing_page`).
    Testing,
    /// The set-once things: server, keys, sign-in, music.
    Settings,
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
    /// Keeping packs and the server in step with Prism (on the Minecraft page).
    pub prism: crate::prism_page::PrismUi,
    /// The Server page: the Minecraft server folder and its mods.
    pub mcserver: McServerUi,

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
    /// The port is answered by the standalone `banada-server` (or another copy
    /// of the site server), so this window doesn't need to serve.
    pub server_elsewhere: bool,
    /// Filled in by the server's threads; read by the status bar.
    pub server_stats: Arc<Mutex<ServerStats>>,
    /// The usage page's rows; `None` = read them again.
    pub usage: Option<Vec<banada_admin::usage::Friend>>,
    /// The Health page's facts; `None` = look again.
    pub health: Option<crate::health_page::Health>,
    /// Friends' reports and failed installs.
    pub inbox: InboxUi,
    /// Who may get packs (`approved.json`), read with `usage`; `Err` says
    /// why the file couldn't be read (then nothing is written over it).
    pub access: Result<banada_admin::access::Access, String>,
    /// Who is blocked (`blocked.json`), read with `usage`; `Err` as for `access`.
    pub blocked: Result<banada_admin::block::Blocked, String>,
    /// "Block" was pressed: the Usage page asks to confirm.
    pub confirm_block: Option<crate::usage_page::ConfirmBlock>,
    /// The "approve a PC's code" field on the Usage page.
    pub approve_code: String,
    /// "Clear log" was pressed: the Usage page asks to confirm.
    pub confirm_clear: bool,
    /// Names being typed on the usage page, by install id.
    /// Friends' buddies as their apps last sent them, by install id (read with `usage`).
    pub buddies: std::collections::BTreeMap<String, banada_core::buddy::Buddy>,
    pub usage_names: std::collections::BTreeMap<String, String>,
    /// Which games are open, and whether a PC is picked as the owner's (read
    /// with `usage`).
    pub open_games: Result<banada_admin::open_games::Choice, String>,
    pub own_pcs: bool,
    /// PCs the owner has named, let in or signed in: his friends, and his own.
    pub known_pcs: std::collections::BTreeSet<String>,
    /// The PCs left out of the lists (`banada_admin::hidden`).
    pub hidden_pcs: std::collections::BTreeSet<String>,
    /// "Hide them" was pressed and not yet confirmed.
    pub hide_asking: bool,
    /// The buddy being picked for a friend, on the Usage page: (install id, buddy).
    pub buddy_pick: Option<(String, banada_core::buddy::Buddy)>,
    /// Which view the Friends page shows, and the PC picked there.
    pub usage_tab: usage_page::Tab,
    pub usage_selected: Option<String>,
    /// The install id to open on the Usage page (picked on Health).
    pub usage_focus: Option<String>,
    /// "Banada Admin X is ready" (see `self_update`).
    pub self_update: crate::self_update::SelfUpdate,
    /// Releasing Banada from the Health page (see `release_card`).
    pub release: crate::release_card::ReleaseUi,
    pub testing: crate::testing_page::TestingUi,
    /// Friends who pressed "Request help" (see `help`).
    pub help: crate::help::HelpDesk,
    /// The link token to the Discord bot (Bot page; status for /server).
    pub discord: crate::discord_card::DiscordUi,
    pub signin: crate::signin_card::SignInUi,
    pub owner: crate::owner_card::OwnerUi,
    /// The Bot page.
    pub bot: crate::bot_page::BotUi,
    /// The Buddies page.
    pub buddies_ui: crate::buddies_page::BuddiesUi,
    /// The people on the Usage page, read again with `usage`.
    pub accounts: crate::accounts_card::AccountsUi,
    /// Health's "what's new" box (for the packs about to change).
    pub publish_notes: String,
    /// Health's message to friends; `None` = read it again.
    pub site: Option<crate::server_page::SiteUi>,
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
        mcserver_page::init();
        crate::log::info(concat!("banada admin ", env!("CARGO_PKG_VERSION"), " started"));
        let config = config::load();
        let mut app = App {
            egui: cc.egui_ctx.clone(),
            config: config.clone(),
            ws: None,
            handle: None,
            screen: Screen::FirstRun,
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
            prism: Default::default(),
            mcserver: McServerUi::default(),
            busy: None,
            progress: None,
            status: None,
            tunnel: None,
            server: None,
            server_error: None,
            server_elsewhere: false,
            server_stats: Arc::default(),
            usage: None,
            buddies: Default::default(),
            usage_names: Default::default(),
            known_pcs: Default::default(),
            open_games: Ok(Default::default()),
            own_pcs: false,
            hidden_pcs: Default::default(),
            hide_asking: false,
            signin: Default::default(),
            owner: Default::default(),
            accounts: Default::default(),
            buddies_ui: Default::default(),
            bot: Default::default(),
            buddy_pick: None,
            usage_focus: None,
            usage_tab: Default::default(),
            usage_selected: None,
            self_update: Default::default(),
            release: Default::default(),
            testing: Default::default(),
            help: Default::default(),
            inbox: InboxUi::default(),
            discord: Default::default(),
            access: Ok(Default::default()),
            blocked: Ok(Default::default()),
            confirm_block: None,
            approve_code: String::new(),
            confirm_clear: false,
            health: None,
            publish_notes: String::new(),
            site: None,
        };
        if let Some(root) = config.workspace.filter(|p| p.is_dir()) {
            app.start_workspace(root);
        }
        app
    }

    /// Open (and if needed create) a workspace folder and load it.
    pub fn start_workspace(&mut self, root: PathBuf) {
        #[cfg(all(feature = "ui-testing", not(test)))]
        if let Err(why) = crate::ui_testing::workspace_allowed(&root) {
            self.status = Some((why, true));
            return;
        }
        let ws = Workspace::new(root.clone());
        if let Err(e) = ws.init() {
            self.status = Some((e.to_string(), true));
            return;
        }
        self.config.workspace = Some(root);
        config::save(&self.config);
        self.handle = Some(worker::spawn(ws.clone(), self.config.base_url.clone(), self.egui.clone()));
        self.ws = Some(ws);
        self.screen = Screen::Today;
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
        self.server_elsewhere = false;
        let Some(ws) = &self.ws else {
            self.server_error = Some("choose a workspace folder first".into());
            return;
        };
        let mut opts = ServerOptions::with_inbox(ws.site());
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
        // Every answered request also goes into the usage log beside `site`.
        let usage = Arc::new(banada_admin::usage::UsageLog::new(banada_admin::usage::dir_for_site(&opts.site)));
        match banada_admin::start_server(opts, usage.wrap(on_request)) {
            Ok(handle) => {
                crate::log::info(format!("serving on port {}", self.config.serve_port));
                self.server = Some(handle);
                self.server_error = None;
            }
            Err(_) if site_answers(self.config.serve_port) => {
                // The background server is already doing the job: not an error.
                crate::log::info("the background server is already serving this port");
                self.server_elsewhere = true;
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

    /// Start / Stop (status bar and Health page); remembered for next launch.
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
                    // The live pack list may have changed (a publish).
                    self.site = None;
                    self.prism.look_again();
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
                    self.minecraft.pending = Some(PendingImport { zip, preview, into, name, notes: String::new() });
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
    /// Also runs while the window is minimized, unlike `ui`.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::help::tick(self, ctx);
        crate::discord_card::tick(self, ctx);
        crate::accounts_card::tick(self, ctx);
        crate::signin_card::tick(self);
        // Backups and restarts carry on while minimized.
        mcserver_page::tick(self);
        if self.mcserver.panel.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.mcserver.panel.say_wait();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();
        kit::neon::set_compact(ui.ctx(), self.config.compact);
        let boost = kit::neon::boost(ui.ctx().content_rect().width() * ui.ctx().zoom_factor());
        if let Some(zoom) = kit::zoom::update_scaled(ui.ctx(), self.config.zoom, kit::zoom::ROOM, boost) {
            self.config.zoom = zoom;
            config::save(&self.config);
        }
        crate::prism_page::tick(self);
        inbox_page::tick(self);
        // The server stopped by itself (rare: its socket failed): say so.
        if let Some(why) = self.server.as_ref().and_then(|s| s.failure()) {
            crate::log::error(format!("the server stopped: {why}"));
            self.server = None;
            self.server_error = Some(why);
        }
        // The window has no Windows frame: this is its title bar.
        egui::Panel::top("admin-title-bar")
            .exact_size(kit::TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(BG))
            .show(ui, |ui| kit::window::title_bar(ui, |_| ()));
        crate::help::banner(self, ui);
        crate::release_card::tick(self, ui.ctx());
        self.update_banner(ui);
        crate::release_card::strip(self, ui);
        match self.screen {
            Screen::FirstRun => draw_setup(self, ui),
            Screen::Today => crate::today_page::draw(self, ui),
            Screen::Mods => mods_page::draw(self, ui),
            Screen::Downloads => downloads_page::draw(self, ui),
            Screen::Minecraft => minecraft_page::draw(self, ui),
            Screen::McServer => mcserver_page::draw(self, ui),
            Screen::Inbox => inbox_page::draw(self, ui),
            Screen::Usage => usage_page::draw(self, ui),
            Screen::Buddies => crate::buddies_page::draw(self, ui),
            Screen::Bot => crate::bot_page::draw(self, ui),
            Screen::Testing => crate::testing_page::draw(self, ui),
            Screen::Settings => crate::setup_page::draw(self, ui),
            Screen::Builder => builder::draw(self, ui),
        }
        // Last, so the window's edges sit on top of everything.
        kit::window::resize_edges(ui);
    }

    /// Closing the window stops serving (the public address then can't be reached).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_server();
        mcserver_page::shut_down(self);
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
                brand(ui, 28.0);
                ui.add_space(8.0);
                ui.label(RichText::new(trail).font(regular(14.0)).color(kit::pal::muted()));
                ui.label(RichText::new(last).font(regular(14.0)).color(kit::pal::text()));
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

/// The navigation's width, and in a narrow window.
const NAV_WIDE: f32 = 208.0;
const NAV_NARROW: f32 = 170.0;
/// Room kept under the navigation for the version.
const NAV_FOOTER: f32 = 28.0;
/// Between the groups: people, content, setting up.
const NAV_GAP: f32 = 10.0;

/// The left navigation and the status bar, shared by every page except
/// setup. `current` is the page to highlight.
pub fn chrome(ui: &mut egui::Ui, app: &mut App, current: Screen) {
    status_bar(ui, app);
    let mut go = None;
    let pending = server_page::changes(app).len();
    let waiting = app.inbox.needs_a_look() || app.help.len() > 0;
    let refused = usage_page::waiting_pcs(app) > 0;
    let setup_dot = crate::health_page::needs_attention(app);
    let crashed = app.mcserver.crashed();
    // In a narrow window (zoomed in) it gives the page its room.
    let narrow = ui.ctx().content_rect().width() < kit::zoom::NARROW;
    let (width, side, logo) = if narrow { (NAV_NARROW, 16, 28.0) } else { (NAV_WIDE, 20, 36.0) };
    let panel = egui::Panel::left("nav")
        .exact_size(width)
        .resizable(false)
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: side, right: side, top: 20, bottom: 16 }))
        .show(ui, |ui| {
            brand(ui, logo);
            ui.add_space(20.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            // (where it goes, its name, lit while there, its dot, a gap after)
            let on = |screen: Screen| current == screen;
            let entries = [
                (Screen::Today, "Today", on(Screen::Today), pending > 0, false),
                (Screen::Inbox, "Inbox", on(Screen::Inbox), waiting, false),
                (Screen::Usage, "Friends", on(Screen::Usage), refused, false),
                (Screen::Buddies, "Buddies", on(Screen::Buddies), false, true),
                (Screen::Mods, "Mods & files", on(Screen::Mods) || on(Screen::Downloads), false, false),
                (Screen::Minecraft, "Minecraft", on(Screen::Minecraft), false, false),
                (Screen::McServer, "Server", on(Screen::McServer), crashed, true),
                (Screen::Bot, "Bot", on(Screen::Bot), false, false),
                (Screen::Testing, "Testing", on(Screen::Testing), false, false),
                (Screen::Settings, "Setup", on(Screen::Settings), setup_dot, false),
            ];
            // In a low window the entries move closer together, clear of the
            // version under them.
            // The "Compact" line sits above the version.
            let footer = NAV_FOOTER + if narrow { 0.0 } else { 16.0 };
            let each = (ui.available_height() - footer - 2.0 * NAV_GAP) / entries.len() as f32 - ui.spacing().item_spacing.y;
            let height = each.min(kit::NAV_ENTRY_HEIGHT);
            for (n, (screen, label, lit, dot, gap)) in entries.into_iter().enumerate() {
                if kit::nav_entry_sized(ui, Some(n + 1), label, lit, dot, height).clicked() && app.screen != screen {
                    go = Some(screen);
                }
                if gap {
                    ui.add_space(NAV_GAP);
                }
            }
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                let name = if narrow { concat!("v", env!("CARGO_PKG_VERSION")) } else { concat!("Banada Admin ", env!("CARGO_PKG_VERSION")) };
                kit::mono_label(ui, name, 11.0, kit::pal::muted(), 0.06);
                if !narrow {
                    let words = if app.config.compact { "Compact: on" } else { "Compact: off" };
                    if kit::link(ui, words, kit::pal::muted(), true) {
                        app.config.compact = !app.config.compact;
                        config::save(&app.config);
                    }
                }
            });
        });
    // The sidebar's edge: a faint line.
    let edge = panel.response.rect;
    ui.painter()
        .vline(edge.right(), edge.y_range(), egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.2)));
    if let Some(screen) = go {
        app.go(screen);
    }
}

impl App {
    /// The admin tool's own update notice, under the title bar, like the
    /// app's: after a release, restart into the admin build made with it.
    fn update_banner(&mut self, ui: &mut egui::Ui) {
        let site = self.ws.as_ref().map(|ws| ws.site());
        self.self_update.watch(site, ui.ctx());
        // Not while releasing: the site offers the new version before the admin
        // build of it is ready.
        if self.release.releasing() {
            return;
        }
        let Some(found) = self.self_update.found() else { return };
        let mc_running = self.mcserver.alive();
        let busy = self.busy.is_some();
        let mut restart = None;
        egui::Panel::top("admin-update")
            .frame(
                egui::Frame::new()
                    .fill(ACCENT.gamma_multiply(0.05))
                    .stroke(egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.5)))
                    .inner_margin(Margin::symmetric(24, 8)),
            )
            .show(ui, |ui| {
                use crate::self_update::Found;
                let (words, exe) = match &found {
                    Found::Ready { version, exe } => {
                        let why = if mc_running {
                            " Stop the Minecraft server first: it runs inside this tool."
                        } else if busy {
                            " It can restart once the current job finishes."
                        } else {
                            ""
                        };
                        (format!("Banada Admin {version} is ready (you have {}).{why}", crate::self_update::MINE), Some(exe.clone()))
                    }
                    Found::NoBuild { version } => (
                        format!(
                            "Banada {version} is released, but there's no admin {version} build on this PC yet. \
                             Build it: cargo build --release -p banada-admin-gui"
                        ),
                        None,
                    ),
                };
                let version = match &found {
                    Found::Ready { version, .. } | Found::NoBuild { version } => version.clone(),
                };
                let ((), (l, r)) = kit::split_row(
                    ui,
                    |ui| {
                        // Level with the middle of the small buttons.
                        ui.add_space(5.0);
                        ui.label(egui::RichText::new(words).color(kit::pal::text()));
                    },
                    |ui| {
                        // Right to left: the first button added is the rightmost.
                        let l = kit::small_button(ui, "Later", true);
                        let r = exe.is_some() && kit::small_button(ui, "Restart to update", !mc_running && !busy);
                        (l, r)
                    },
                );
                if l {
                    self.self_update.dismiss(&version);
                }
                if r {
                    restart = exe;
                }
            });
        if let Some(exe) = restart {
            match crate::self_update::restart_into(&exe) {
                Ok(()) => {
                    crate::log::info(format!("restarting into {}", exe.display()));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => self.status = Some((format!("Couldn't start {}: {e}", exe.display()), true)),
            }
        }
    }

    /// Switch pages (leaving the builder saves what it still holds).
    pub fn go(&mut self, screen: Screen) {
        if self.screen == Screen::Builder {
            builder::leave(self);
        }
        self.screen = screen;
        // Today is read afresh each time it opens.
        if screen == Screen::Today {
            self.usage = None;
        }
        if screen == Screen::Buddies {
            self.buddies_ui.refresh();
        }
        if matches!(screen, Screen::Minecraft | Screen::McServer) {
            self.prism.look_again();
        }
        self.new_pack = None;
        self.new_game = None;
        self.confirm_delete = None;
        self.status = None;
    }
}

/// What the public address says, in words, with a colour.
pub fn tunnel_text(app: &App) -> (egui::Color32, &'static str) {
    match app.tunnel {
        Some(Tunnel::Up) => (kit::pal::mint(), "Online"),
        Some(Tunnel::NotPublished) => (kit::pal::amber(), "Reachable, nothing published yet"),
        Some(Tunnel::Down) => (kit::pal::error(), "Can't be reached"),
        None => (kit::pal::muted(), "Checking…"),
    }
}

/// Does something on this PC's `port` already answer `/catalog.json` with 200
/// (or 403: our server with access control on)?
/// A plain one-shot request (the site server closes every connection), short
/// timeouts, so the UI thread is never held up.
fn site_answers(port: u16) -> bool {
    use std::io::{Read, Write};
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(500)) else {
        return false;
    };
    let timeout = Some(std::time::Duration::from_millis(1000));
    let _ = stream.set_read_timeout(timeout);
    let _ = stream.set_write_timeout(timeout);
    if stream.write_all(b"GET /catalog.json HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").is_err() {
        return false;
    }
    let mut head = [0u8; 12];
    stream.read_exact(&mut head).is_ok() && matches!(&head, b"HTTP/1.1 200" | b"HTTP/1.0 200" | b"HTTP/1.1 403")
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
    let elsewhere = app.server_elsewhere;
    let error = app.server_error.clone();
    let requests = if serving {
        app.server_stats.lock().ok().and_then(|s| {
            s.last.as_ref().map(|last| format!("{} · last {}", banada_ui::plural(s.count as usize, "request"), last_request(last)))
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
                ui.label(RichText::new(format!("{host}: {text}")).color(kit::pal::muted()));
                match (&error, serving) {
                    _ if elsewhere && !serving => {
                        status_dot(ui, kit::pal::mint());
                        ui.label(RichText::new(format!("Served by the background server, port {port}")).color(kit::pal::muted()));
                    }
                    (_, true) => {
                        status_dot(ui, kit::pal::mint());
                        ui.label(RichText::new(format!("Serving on this PC, port {port}")).color(kit::pal::muted()));
                        ui.add_space(-8.0);
                        toggle = link(ui, "Stop", kit::pal::muted(), true);
                    }
                    (Some(e), false) => {
                        status_dot(ui, kit::pal::error());
                        ui.add(egui::Label::new(RichText::new(e).color(kit::pal::error())).truncate());
                        ui.add_space(-8.0);
                        toggle = link(ui, "Start", ACCENT, true);
                    }
                    (None, false) => {
                        status_dot(ui, kit::pal::muted());
                        ui.label(RichText::new("Not serving").color(kit::pal::muted()));
                        ui.add_space(-8.0);
                        toggle = link(ui, "Start", ACCENT, true);
                    }
                }
                if let Some(r) = &requests {
                    ui.add(egui::Label::new(RichText::new(r).color(kit::pal::muted())).truncate());
                }
            });
        });
    if toggle {
        app.toggle_server();
    }
}

/// The small glowing dot before a status, tucked up against its text.
fn status_dot(ui: &mut egui::Ui, color: egui::Color32) {
    kit::dot(ui, color, 7.0);
    ui.add_space(-8.0);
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
                        .color(kit::pal::text_body()),
                    );
                    ui.add_space(24.0);
                    let default = config::default_workspace();
                    ui.label(RichText::new(format!("Suggested: {}", default.display())).color(kit::pal::muted()));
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
                        ui.label(RichText::new(text).color(kit::pal::error()));
                    }
                });
            });
        });
    status_bar(ui, app);
    if let Some(root) = chosen {
        app.start_workspace(root);
    }
}

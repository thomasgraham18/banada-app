//! The link to Discord (drawn by `pages::bot`), and the Minecraft server's status
//! sent to the bot for its `/server` command (see `banada_admin::discord`).
//!
//! The settings live in `<workspace>\discord.json`, so the background site
//! server (which sends help alerts) reads the same ones.

use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use banada_admin::{
    discord::{self, BotLink, ServerStatus},
    mcprocess::State,
    motd::Motd,
};
use eframe::egui;

use crate::app::App;

/// How often the status goes to the bot when nothing changed. The bot calls
/// a status older than 3 minutes "can't tell", so this must stay well under.
const RESEND_EVERY: Duration = Duration::from_secs(60);
/// How often the server's state is looked at for a change.
const LOOK_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct DiscordUi {
    /// The workspace `form` was read from (`None`: read it again).
    loaded_for: Option<PathBuf>,
    /// What is being edited, and what is saved.
    pub(crate) form: BotLink,
    pub(crate) saved: BotLink,
    /// "Check" or "Send test" running, and what it said.
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    pub(crate) result: Option<Result<String, String>>,
    /// The last status sent, and when (or tried, when it failed).
    sent: Option<(ServerStatus, Instant)>,
    looked: Option<Instant>,
    /// A status send is running.
    sending: Option<mpsc::Receiver<Result<(), String>>>,
}

/// The workspace folder, when one is open.
fn workspace(app: &App) -> Option<PathBuf> {
    app.ws.as_ref().map(|ws| ws.root.clone())
}

/// Read the settings again when the workspace changed.
fn load(app: &mut App) {
    let ws = workspace(app);
    if app.discord.loaded_for == ws {
        return;
    }
    let link = ws.as_deref().map(discord::load).unwrap_or_default();
    let d = &mut app.discord;
    d.form = link.clone();
    d.saved = link;
    d.loaded_for = ws;
    d.result = None;
    d.sent = None;
}

/// The Minecraft server as the bot should show it.
fn server_status(app: &App) -> ServerStatus {
    let panel = &app.mcserver.panel;
    let info = panel.info();
    let property = |key: &str| info.and_then(|i| i.properties.as_ref()).and_then(|p| p.get(key).map(str::to_owned));
    ServerStatus {
        online: matches!(panel.state(), Some(State::Running)),
        players: panel.online(),
        max: property("max-players").and_then(|m| m.trim().parse().ok()),
        // The server list message without its colour codes, first line only.
        name: property("motd")
            .map(|m| Motd::parse(&m).plain().lines().next().unwrap_or("").trim().to_owned())
            .unwrap_or_default(),
        version: info.and_then(|i| i.minecraft_version.clone()).unwrap_or_default(),
    }
}

/// Runs every frame, even minimized: finish background calls, and send the
/// server's status when it changed or once a minute.
pub fn tick(app: &mut App, ctx: &egui::Context) {
    load(app);
    let d = &mut app.discord;
    if let Some(rx) = &d.pending {
        if let Ok(result) = rx.try_recv() {
            d.result = Some(result);
            d.pending = None;
        }
    }
    if let Some(rx) = &d.sending {
        match rx.try_recv() {
            Ok(Err(why)) => {
                crate::log::error(format!("couldn't send the server status to Discord: {why}"));
                d.sending = None;
            }
            Ok(Ok(())) | Err(mpsc::TryRecvError::Disconnected) => d.sending = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    if !d.saved.status || !d.saved.is_set_up() || d.sending.is_some() {
        return;
    }
    ctx.request_repaint_after(LOOK_EVERY);
    if d.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return;
    }
    d.looked = Some(Instant::now());
    let status = server_status(app);
    let d = &mut app.discord;
    let due = match &d.sent {
        None => true,
        Some((last, at)) => *last != status || at.elapsed() >= RESEND_EVERY,
    };
    if !due {
        return;
    }
    d.sent = Some((status.clone(), Instant::now()));
    let (tx, rx) = mpsc::channel();
    let link = d.saved.clone();
    std::thread::spawn(move || {
        let _ = tx.send(link.send_status(&status));
    });
    d.sending = Some(rx);
}

/// Run `call` on a thread; its answer shows under the buttons.
fn run(app: &mut App, call: fn(&BotLink) -> Result<String, String>) {
    let (tx, rx) = mpsc::channel();
    let link = app.discord.form.clone();
    let egui = app.egui.clone();
    std::thread::spawn(move || {
        let _ = tx.send(call(&link));
        egui.request_repaint();
    });
    app.discord.pending = Some(rx);
    app.discord.result = None;
}

/// The settings of the open workspace, read if they haven't been. `false`
/// without a workspace.
pub(crate) fn prepare(app: &mut App) -> bool {
    load(app);
    workspace(app).is_some()
}

/// Save what is in the form. The panel password is refused: this file is read
/// by more than this window, so only the link token may be written to it.
pub(crate) fn save_form(app: &mut App) -> bool {
    let Some(ws) = workspace(app) else { return false };
    let form = app.discord.form.clone();
    if app.bot.is_panel_password(&form.token) || form.has_panel_password() {
        app.discord.result = Some(Err("That is the panel password. This box takes the \"Banada link token\".".into()));
        return false;
    }
    if let Err(e) = discord::save(&ws, &form) {
        app.discord.result = Some(Err(format!("Couldn't save the Discord settings: {e}")));
        return false;
    }
    app.discord.saved = form;
    // Send the status again with the new settings.
    app.discord.sent = None;
    app.discord.looked = None;
    true
}

/// "Check": say hello to the bot with the form.
pub(crate) fn check(app: &mut App) {
    if save_form_is_allowed(app) {
        run(app, BotLink::hello);
    }
}

/// "Send a test" into the updates channel.
pub(crate) fn test(app: &mut App) {
    if save_form_is_allowed(app) {
        run(app, BotLink::test_post);
    }
}

/// The panel password must not leave this window as a link token either.
fn save_form_is_allowed(app: &mut App) -> bool {
    let form = &app.discord.form;
    if app.bot.is_panel_password(&form.token) || form.has_panel_password() {
        app.discord.result = Some(Err("That is the panel password. This box takes the \"Banada link token\".".into()));
        return false;
    }
    true
}

impl DiscordUi {
    /// Is a check or test still out?
    pub(crate) fn asking(&self) -> bool {
        self.pending.is_some()
    }

    /// Drop what was typed and not saved.
    pub(crate) fn revert(&mut self) {
        self.form = self.saved.clone();
    }
}

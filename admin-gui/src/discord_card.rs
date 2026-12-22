//! The link card on the Bot page, and the Minecraft server's status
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
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, RichText};

use crate::{app::App, theme::*};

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
    form: BotLink,
    saved: BotLink,
    /// "Check" or "Send test" running, and what it said.
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    result: Option<Result<String, String>>,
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

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    load(app);
    let Some(ws) = workspace(app) else { return };
    let mut save = false;
    let mut check = false;
    let mut test = false;
    kit::card(ui, |ui| {
        let d = &mut app.discord;
        ui.label(RichText::new("What the bot is told").font(bold(16.0)).color(kit::pal::text()));
        ui.label(
            RichText::new(
                "Banada Bot posts pack updates and new buddies in your updates channel, answers /server, and DMs you when a \
                 friend asks for help, sends a report or an install fails. It is told with the \"Banada link token\" from \
                 the bot's log, which can only do these things.",
            )
            .color(kit::pal::text_body()),
        );
        ui.add_space(8.0);
        field_label(ui, "Bot address");
        text_field_hint(ui, &mut d.form.url, true, "http://127.0.0.1:3000");
        ui.add_space(6.0);
        let label = field_label(ui, "Banada link token");
        ui.add(
            egui::TextEdit::singleline(&mut d.form.token)
                .password(true)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(14, 11)),
        )
        .labelled_by(label.id);
        ui.add_space(6.0);
        ui.checkbox(&mut d.form.announce, "Post pack updates when I publish");
        ui.checkbox(&mut d.form.hatches, "Tell about friends' buddies (new, grown up, achievements)");
        ui.checkbox(&mut d.form.alerts, "DM me about help requests, reports and failed installs");
        ui.checkbox(&mut d.form.status, "Tell the bot how the Minecraft server is doing (for /server)");
        ui.add_space(8.0);
        let busy = d.pending.is_some();
        let ready = d.form.is_set_up() && !busy;
        ui.horizontal(|ui| {
            save = primary_button(ui, "Save", d.form != d.saved);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                test = outline_button(ui, "Send test", ready);
                check = outline_button(ui, "Check", ready);
            });
        });
        match (&d.result, busy) {
            (_, true) => {
                ui.label(RichText::new("Asking the bot…").color(kit::pal::muted()));
            }
            (Some(Ok(words)), _) => {
                ui.horizontal(|ui| {
                    kit::dot(ui, kit::pal::mint(), 8.0);
                    ui.label(RichText::new(words).color(kit::pal::text()));
                });
            }
            (Some(Err(why)), _) => {
                ui.horizontal(|ui| {
                    kit::dot(ui, kit::pal::error(), 8.0);
                    ui.label(RichText::new(why).color(kit::pal::error()));
                });
            }
            (None, _) if !d.saved.is_set_up() => {
                ui.label(RichText::new("Off until the address and token are saved.").color(kit::pal::muted()));
            }
            (None, _) => {}
        }
    });
    if save || check || test {
        let form = app.discord.form.clone();
        // This file is read by more than this window: only the link token may
        // be written to it.
        if app.bot.is_panel_password(&form.token) || form.has_panel_password() {
            app.discord.result = Some(Err("That is the panel password. This box takes the \"Banada link token\".".into()));
            return;
        }
        match discord::save(&ws, &form) {
            Ok(()) => app.discord.saved = form,
            Err(e) => {
                app.discord.result = Some(Err(format!("Couldn't save the Discord settings: {e}")));
                return;
            }
        }
        // Send the status again with the new settings.
        app.discord.sent = None;
        app.discord.looked = None;
    }
    if check {
        run(app, BotLink::hello);
    } else if test {
        run(app, BotLink::test_post);
    }
}

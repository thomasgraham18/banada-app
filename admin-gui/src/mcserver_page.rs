//! The Server page: the Minecraft server friends join. The page itself is
//! the shared Server panel (`mccp_panel`, also the standalone server app);
//! this file plugs it into the admin tool: its settings live in the admin's
//! config.json, its log lines go to admin.log, and it gets Banada's own
//! Pack sync tab (`sync.rs`), which compares the server's mods with a
//! Minecraft pack in the workspace.

mod sync;

use mccp_panel::Header;

use crate::{
    app::{chrome, App, Screen},
    config,
};

#[derive(Default)]
pub struct McServerUi {
    /// The shared panel.
    pub panel: mccp_panel::McServerUi,
    /// Banada's Pack sync tab.
    sync: sync::SyncUi,
}

impl McServerUi {
    /// Did the server end without being asked to?
    pub fn crashed(&self) -> bool {
        matches!(self.panel.state(), Some(mccp_core::mcprocess::State::Stopped { crashed: true, .. }))
    }

    /// Is the server process alive (starting, running or stopping)?
    pub fn alive(&self) -> bool {
        self.panel.alive()
    }
}

/// Send the panel's log lines to admin.log and name the tool to Modrinth.
/// Called once at startup.
pub fn init() {
    mccp_panel::log::set_logger(|level, message| match level {
        "ERROR" => crate::log::error(message),
        _ => crate::log::info(message),
    });
    banada_admin::modrinth::set_user_agent(concat!("banada-admin/", env!("CARGO_PKG_VERSION")));
}

/// Give the sync tab this frame's packs and choice.
fn prepare_sync(app: &mut App) {
    app.mcserver.sync.ws = app.ws.clone();
    app.mcserver.sync.packs = sync::packs(app);
    app.mcserver.sync.chosen = app.config.mc_sync_pack.clone();
}

/// Save what the panel or the sync tab changed.
fn save_changes(app: &mut App) {
    let page = &mut app.mcserver;
    let mut changed = page.panel.take_settings_changed();
    if std::mem::take(&mut page.sync.chosen_changed) {
        app.config.mc_sync_pack = page.sync.chosen.clone();
        changed = true;
    }
    let pack_changed = std::mem::take(&mut page.sync.pack_changed);
    if changed {
        config::save(&app.config);
    }
    // The pack now has something to publish: show it as waiting.
    if pack_changed {
        app.reload();
    }
}

/// Runs every frame, whichever page is showing.
pub fn tick(app: &mut App) {
    prepare_sync(app);
    let page = &mut app.mcserver;
    page.panel.tick(&mut app.config.mc, &app.egui, Some(&mut page.sync));
    save_changes(app);
}

/// The admin tool is closing: stop the server properly (it saves the world).
pub fn shut_down(app: &mut App) {
    app.mcserver.panel.shut_down();
}

pub fn draw(app: &mut App, ui: &mut eframe::egui::Ui) {
    chrome(ui, app, Screen::McServer);
    prepare_sync(app);
    let header = Header {
        kicker: Some("Admin · Minecraft server"),
        title: "Server",
        subtitle: Some("The Minecraft server your friends join: run it, watch it, and choose its mods."),
    };
    let page = &mut app.mcserver;
    page.panel.draw(ui, &mut app.config.mc, &header, Some(&mut page.sync));
    save_changes(app);
}

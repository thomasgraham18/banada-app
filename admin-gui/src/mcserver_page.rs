//! The Server page: the Minecraft server friends join. The page itself is
//! the shared Server panel (`mccp_panel`, also the standalone server app);
//! this file plugs it into the admin tool: its settings live in the admin's
//! config.json, its log lines go to admin.log, Mod settings can copy a config
//! into the server's pack's Prism instance (`sync.rs`), and Start asks first
//! when friends are behind the server.

mod sync;

use mccp_panel::Header;

use crate::{
    app::{chrome, App, Screen},
    config, minecraft_page,
    prism_page::{self, PrismDo},
};

#[derive(Default)]
pub struct McServerUi {
    /// The shared panel.
    pub panel: mccp_panel::McServerUi,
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

/// Save what the panel changed, and give it this frame's warning.
fn after_panel(app: &mut App) {
    if app.mcserver.panel.take_settings_changed() {
        config::save(&app.config);
    }
    app.mcserver.panel.start_warning = prism_page::friends_warning(app);
    if app.mcserver.panel.take_fix_asked() {
        if let Some(pack) = app.prism.server_pack().map(str::to_owned) {
            app.go(Screen::Minecraft);
            prism_page::perform(app, PrismDo::Show(pack));
        }
    }
}

/// Runs every frame, whichever page is showing.
pub fn tick(app: &mut App) {
    app.mcserver.panel.tick(&mut app.config.mc, &app.egui);
    after_panel(app);
}

/// The admin tool is closing: stop the server properly (it saves the world).
pub fn shut_down(app: &mut App) {
    app.mcserver.panel.shut_down();
}

pub fn draw(app: &mut App, ui: &mut eframe::egui::Ui) {
    chrome(ui, app, Screen::McServer);
    // Compare with Prism here too, for the warning on Start.
    let packs = minecraft_page::packs(app);
    prism_page::update(app, &packs);
    app.mcserver.panel.start_warning = prism_page::friends_warning(app);
    let header = Header {
        kicker: None,
        title: "Server",
        subtitle: Some("The Minecraft server your friends join: run it, watch it, and choose its mods."),
    };
    let mut target = sync::ToPrism::new(app);
    app.mcserver.panel.draw(ui, &mut app.config.mc, &header, Some(&mut target));
    if target.copied {
        app.prism.look_again();
    }
    after_panel(app);
}

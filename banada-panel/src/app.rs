//! The window: its own title bar, an update banner when there is one, and
//! the Server panel filling the rest.

use banada_ui as kit;
use eframe::egui::{self, RichText};
use mccp_panel::{theme::*, Header, McServerUi};

use crate::{
    config::{self, Config},
    log,
    updates::{Status, Updates},
    APP_NAME,
};

pub struct App {
    config: Config,
    panel: McServerUi,
    updates: Updates,
}

/// The app's icon (256 x 256 RGBA) for the window and taskbar.
pub fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../../assets/icon/banada-panel-256.rgba").to_vec(),
        width: 256,
        height: 256,
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        log::init();
        log::info(format!("{APP_NAME} {} started", env!("CARGO_PKG_VERSION")));
        mccp_panel::log::set_logger(|level, message| match level {
            "ERROR" => log::error(message),
            _ => log::info(message),
        });
        mccp_core::modrinth::set_user_agent(concat!("banada-panel/", env!("CARGO_PKG_VERSION")));
        let config = config::load();
        kit::set_theme(config.theme);
        kit::setup(&cc.egui_ctx);
        // The panel's forms were made with the admin tool's taller controls.
        cc.egui_ctx.all_styles_mut(|style| {
            style.spacing.interact_size.y = 36.0;
            style.text_styles.insert(egui::TextStyle::Body, kit::text(13.0));
            style.text_styles.insert(egui::TextStyle::Button, kit::text(13.0));
        });
        App { config, panel: McServerUi::default(), updates: Updates::new() }
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        if !self.updates.show_banner() {
            return;
        }
        let running = self.panel.alive();
        let mut start = false;
        let mut later = false;
        egui::Panel::top("update-banner")
            .frame(egui::Frame::new().fill(kit::look().surface).inner_margin(egui::Margin::symmetric(24, 10)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    match self.updates.status() {
                        Status::Available(r) => {
                            ui.label(RichText::new(format!("Version {} is out.", r.version)).font(bold(14.0)).color(TEXT));
                            if let Some(first) = r.notes.lines().find(|l| !l.trim().is_empty()) {
                                ui.add(egui::Label::new(RichText::new(first).color(DESC)).truncate());
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                later = kit::small_button(ui, "Later", true);
                                let label = if config::is_portable() { "Download" } else { "Update" };
                                start = kit::small_button(ui, label, !running);
                                if running {
                                    ui.label(RichText::new("Stop the server to update.").color(MUTED));
                                }
                            });
                        }
                        Status::Downloading(r) => {
                            ui.spinner();
                            ui.label(RichText::new(format!("Downloading version {}…", r.version)).color(DESC));
                        }
                        Status::Saved(path) => {
                            ui.label(
                                RichText::new(format!("Saved {}. Unzip it over this copy to update.", path.display())).color(DESC),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                later = kit::small_button(ui, "OK", true);
                            });
                        }
                        Status::Failed(e) => {
                            ui.add(egui::Label::new(RichText::new(format!("The update didn't work: {e}")).color(AMBER)).wrap());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                later = kit::small_button(ui, "OK", true);
                            });
                        }
                        Status::Idle | Status::Checking | Status::UpToDate => {}
                    }
                });
            });
        if start && !running {
            self.updates.start(ui.ctx());
        } else if later {
            self.updates.dismiss();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(zoom) = kit::zoom::update(&ctx, self.config.zoom, kit::zoom::ROOM) {
            self.config.zoom = zoom;
            config::save(&self.config);
        }
        self.panel.tick(&mut self.config.mc, &ctx, None);
        if self.updates.tick(&ctx) {
            // The installer is running: close so it can replace the exe.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // The window has no Windows frame: this is its title bar.
        let mut switch = false;
        egui::Panel::top("title-bar")
            .exact_size(kit::TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(kit::look().ground).inner_margin(egui::Margin { left: 16, ..Default::default() }))
            .show(ui, |ui| {
                kit::window::title_bar(ui, |ui| {
                    kit::mono_label(ui, APP_NAME, 12.0, kit::accent(), 0.2);
                    ui.add_space(8.0);
                    kit::mono_label(ui, concat!("v", env!("CARGO_PKG_VERSION")), 11.0, MUTED, 0.1);
                    ui.add_space(16.0);
                    switch = kit::link(ui, &format!("Theme: {}", self.config.theme.label()), MUTED, true);
                });
            });
        if switch {
            self.config.theme = match self.config.theme {
                kit::Theme::Igloo => kit::Theme::Dark,
                kit::Theme::Dark => kit::Theme::Igloo,
            };
            config::save(&self.config);
            kit::switch_theme(&ctx, self.config.theme);
        }
        self.update_banner(ui);
        let header = Header {
            kicker: Some("Your Minecraft server"),
            title: "Server",
            subtitle: Some("Run your Minecraft server, watch it, and look after its mods, players and backups."),
        };
        self.panel.draw(ui, &mut self.config.mc, &header, None);
        if self.panel.take_settings_changed() {
            config::save(&self.config);
        }
        // Last, so the window's edges sit on top of everything.
        kit::window::resize_edges(ui);
    }

    /// Closing the window stops the server properly (it saves the world).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.panel.shut_down();
        log::info("closed");
    }
}

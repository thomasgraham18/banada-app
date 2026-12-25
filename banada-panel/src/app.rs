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
    /// One for each server in the list, in its order.
    panels: Vec<McServerUi>,
    /// The one on screen.
    shown: usize,
    updates: Updates,
    closing_for_update: bool,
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
        kit::neon::use_neon(&cc.egui_ctx);
        // The panel's forms were made with the admin tool's taller controls.
        cc.egui_ctx.all_styles_mut(|style| {
            style.spacing.interact_size.y = 36.0;
            style.text_styles.insert(egui::TextStyle::Body, kit::text(13.0));
            style.text_styles.insert(egui::TextStyle::Button, kit::text(13.0));
        });
        let panels = config.servers().map(|_| panel()).collect();
        App { config, panels, shown: 0, updates: Updates::new(), closing_for_update: false }
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        if !self.updates.show_banner() {
            return;
        }
        let running = self.panels.iter().any(|p| p.alive() || p.busy());
        let mut start = false;
        let mut later = false;
        egui::Panel::top("update-banner")
            .frame(egui::Frame::new().fill(kit::look().surface).inner_margin(egui::Margin::symmetric(24, 10)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    match self.updates.status() {
                        Status::Available(r) => {
                            ui.label(RichText::new(format!("Version {} is out.", r.version)).font(bold(14.0)).color(kit::pal::text()));
                            if let Some(first) = r.notes.lines().find(|l| !l.trim().is_empty()) {
                                ui.add(egui::Label::new(RichText::new(first).color(kit::pal::text_body())).truncate());
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                later = kit::small_button(ui, "Later", true);
                                let label = if config::is_portable() { "Download" } else { "Update" };
                                start = kit::small_button(ui, label, !running);
                                if running {
                                    ui.label(RichText::new("Stop the server to update.").color(kit::pal::muted()));
                                }
                            });
                        }
                        Status::Downloading(r) => {
                            ui.spinner();
                            ui.label(RichText::new(format!("Downloading version {}…", r.version)).color(kit::pal::text_body()));
                        }
                        Status::Saved(path) => {
                            ui.label(
                                RichText::new(format!("Saved {}. Unzip it over this copy to update.", path.display())).color(kit::pal::text_body()),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                later = kit::small_button(ui, "OK", true);
                            });
                        }
                        Status::Failed(e) => {
                            ui.add(egui::Label::new(RichText::new(format!("The update didn't work: {e}")).color(kit::pal::amber())).wrap());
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

/// A server's page, as this app sets it up.
fn panel() -> McServerUi {
    let mut panel = McServerUi::default();
    panel.many = true;
    panel
}

/// What a server is called in the list: its folder's name.
fn name_of(folder: Option<&std::path::Path>) -> String {
    folder.and_then(|f| f.file_name()).map_or_else(|| "New server".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// Another running server on the same port as server `i`.
fn clash(panels: &[(bool, Option<u16>)], i: usize) -> Option<usize> {
    let port = panels[i].1?;
    panels.iter().enumerate().position(|(j, (alive, p))| j != i && *alive && *p == Some(port))
}

impl App {
    fn tell_each_about_the_others(&mut self) {
        let folders: Vec<_> = self.config.servers().map(|s| s.server.clone()).collect();
        let ports: Vec<_> = self.panels.iter().map(McServerUi::port).collect();
        for (i, panel) in self.panels.iter_mut().enumerate() {
            panel.others.folders = folders.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, f)| f.clone()).collect();
            panel.others.ports = ports.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, p)| *p).collect();
        }
    }

    /// Add a blank entry, ready for a folder or a new server.
    fn add(&mut self) {
        // The blank first entry of a new install is used before adding another.
        let blank = self.config.servers().zip(&self.panels).position(|(s, p)| s.server.is_none() && !p.creating());
        if let Some(i) = blank {
            self.shown = i;
            return;
        }
        // Start from the Java and memory already chosen, not another server's folder.
        let like = &self.config.mc;
        let new = mccp_panel::Settings {
            java: like.java.clone(),
            me: like.me.clone(),
            memory_min_mb: like.memory_min_mb,
            memory_max_mb: like.memory_max_mb,
            ..Default::default()
        };
        self.config.more.push(new);
        self.panels.push(panel());
        self.shown = self.panels.len() - 1;
    }

    fn remove(&mut self, i: usize) {
        self.config.remove(i);
        if self.panels.len() > 1 {
            self.panels.remove(i);
        } else {
            self.panels[0] = panel();
        }
        self.shown = self.shown.min(self.panels.len() - 1);
        config::save(&self.config);
    }

    /// The servers down the left side.
    fn server_list(&mut self, ui: &mut egui::Ui) {
        let entries: Vec<(String, bool, Option<u16>)> = self
            .config
            .servers()
            .zip(&self.panels)
            .map(|(s, p)| (name_of(s.server.as_deref()), p.alive(), p.port()))
            .collect();
        let states: Vec<(bool, Option<u16>)> = entries.iter().map(|e| (e.1, e.2)).collect();
        let (mut show, mut add, mut create, mut remove) = (None, false, false, None);
        egui::Panel::left("server-list")
            .exact_size(200.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(kit::look().ground).inner_margin(egui::Margin::symmetric(14, 20)))
            .show(ui, |ui| {
                kit::mono_label(ui, "Your servers", 11.0, kit::pal::muted(), 0.14);
                ui.add_space(8.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, (name, alive, port)) in entries.iter().enumerate() {
                        if kit::nav_entry(ui, None, name, i == self.shown, *alive).clicked() {
                            show = Some(i);
                        }
                        if i == self.shown {
                            let state = if *alive { "Running" } else { "Stopped" };
                            let port = port.map_or_else(String::new, |p| format!(" · port {p}"));
                            ui.label(RichText::new(format!("{state}{port}")).font(mono(11.0)).color(kit::pal::muted()));
                            if let Some(j) = clash(&states, i) {
                                let other = &entries[j].0;
                                ui.label(
                                    RichText::new(format!("{other} is running on the same port. Change one under Settings."))
                                        .color(kit::pal::amber()),
                                );
                            }
                            if entries.len() > 1 && !alive && !self.panels[i].busy() && kit::link(ui, "Remove from list", kit::pal::muted(), true) {
                                remove = Some(i);
                            }
                        }
                    }
                    ui.add_space(12.0);
                    create = kit::secondary_button(ui, "New server…", true);
                    ui.add_space(6.0);
                    add = kit::secondary_button(ui, "Add a folder…", true);
                });
            });
        if let Some(i) = show {
            self.shown = i;
        }
        if let Some(i) = remove {
            self.remove(i);
        }
        if create {
            self.add();
            self.panels[self.shown].new_server();
        }
        if add {
            if let Some(folder) = rfd::FileDialog::new().set_title("Choose your Minecraft server's folder").pick_folder() {
                let listed =
                    self.config.servers().position(|s| s.server.as_ref().is_some_and(|f| mccp_panel::same_folder(f, &folder)));
                match listed {
                    Some(i) => self.shown = i,
                    None => {
                        self.add();
                        self.config.server_mut(self.shown).server = Some(folder);
                        config::save(&self.config);
                    }
                }
            }
        }
    }
}

impl eframe::App for App {
    /// Also runs while the window is minimized, unlike `ui`: backups and
    /// restarts carry on there.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tell_each_about_the_others();
        let mut changed = false;
        for (i, panel) in self.panels.iter_mut().enumerate() {
            let settings = self.config.server_mut(i);
            panel.tick(settings, ctx);
            // A server that isn't on screen still needs its folder read (for its port).
            if i != self.shown {
                panel.prepare(settings, ctx);
            }
            changed |= panel.take_settings_changed();
        }
        if changed {
            config::save(&self.config);
        }
        self.closing_for_update |= self.updates.tick(ctx);
        let busy = self.panels.iter().any(McServerUi::busy);
        if busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.panels.iter_mut().filter(|p| p.busy()).for_each(McServerUi::say_wait);
        } else if !busy && std::mem::take(&mut self.closing_for_update) {
            // The installer is running: close so it can replace the exe.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        kit::neon::set_compact(&ctx, self.config.compact);
        let boost = kit::neon::boost(ctx.content_rect().width() * ctx.zoom_factor());
        if let Some(zoom) = kit::zoom::update_scaled(&ctx, self.config.zoom, kit::zoom::ROOM, boost) {
            self.config.zoom = zoom;
            config::save(&self.config);
        }
        // The window has no Windows frame: this is its title bar.
        let mut switch = false;
        let mut tighten = false;
        egui::Panel::top("title-bar")
            .exact_size(kit::TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(kit::look().ground).inner_margin(egui::Margin { left: 16, ..Default::default() }))
            .show(ui, |ui| {
                kit::window::title_bar(ui, kit::window::Mark::Panel, |ui| {
                    kit::mono_label(ui, APP_NAME, 12.0, kit::accent(), 0.2);
                    ui.add_space(8.0);
                    kit::mono_label(ui, concat!("v", env!("CARGO_PKG_VERSION")), 11.0, kit::pal::muted(), 0.1);
                    ui.add_space(16.0);
                    switch = kit::link(ui, &format!("Theme: {}", self.config.theme.label()), kit::pal::muted(), true);
                    ui.add_space(12.0);
                    let words = if self.config.compact { "Compact: on" } else { "Compact: off" };
                    tighten = kit::link(ui, words, kit::pal::muted(), true);
                });
            });
        if switch {
            self.config.theme = self.config.theme.next();
            config::save(&self.config);
            kit::switch_theme(&ctx, self.config.theme);
            kit::neon::use_neon(&ctx);
        }
        if tighten {
            self.config.compact = !self.config.compact;
            config::save(&self.config);
        }
        self.update_banner(ui);
        self.server_list(ui);
        let header = Header {
            kicker: Some("Your Minecraft server"),
            title: "Server",
            subtitle: Some("Run your Minecraft server, watch it, and look after its mods, players and backups."),
        };
        self.panels[self.shown].draw(ui, self.config.server_mut(self.shown), &header, None);
        let mut changed = false;
        for panel in &mut self.panels {
            changed |= panel.take_settings_changed();
        }
        if changed {
            config::save(&self.config);
        }
        // Last, so the window's edges sit on top of everything.
        kit::window::resize_edges(ui);
    }

    /// Closing the window stops the server properly (it saves the world).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        for panel in &self.panels {
            panel.shut_down();
        }
        log::info("closed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_running_server_holds_its_port() {
        let list = [(false, Some(25565)), (true, Some(25565)), (false, Some(25566)), (false, None)];
        assert_eq!(clash(&list, 0), Some(1));
        assert_eq!(clash(&list, 1), None);
        assert_eq!(clash(&list, 2), None);
        assert_eq!(clash(&list, 3), None);
    }
}

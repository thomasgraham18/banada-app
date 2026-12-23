//! "Request help" on screen: the button in the sidebar, the bar at the top
//! of the window while a session is on (always with Stop), and a small
//! always-on-top bar while the owner is connected, so the friend can stop
//! it from inside a game too. The session itself is `services::help`.

use banada_ui::{self as kit, space};
use eframe::egui::{self, vec2, Color32, Margin, RichText, ViewportCommand, ViewportId};

use crate::services::{
    help::{megabytes, Help, Over, State},
    notify::{Level, Notifications},
};

const OVERLAY_SIZE: egui::Vec2 = egui::vec2(400.0, 48.0);

/// What the shell keeps between frames.
#[derive(Default)]
pub struct HelpBar {
    pub help: Help,
    /// The last end was put in Activity.
    noted: bool,
    /// Where the small bar opened (then the friend may drag it).
    overlay_at: Option<egui::Pos2>,
}

fn request(help: &mut Help, ctx: &egui::Context) {
    let ctx = ctx.clone();
    help.request(move || ctx.request_repaint());
}

/// How a session ended, for the friend: the text and whether it's a problem.
fn over_text(over: &Over, owner: &str) -> (String, bool) {
    match over {
        Over::Stopped => (format!("Stopped. {} can't see this PC.", capital(owner)), false),
        Over::Finished => (format!("{} disconnected and can't see this PC any more.", capital(owner)), false),
        Over::Declined => (format!("{} can't help right now. Try again later.", capital(owner)), false),
        Over::NoAnswer => (format!("{} didn't connect, so the request was closed. You can ask again.", capital(owner)), false),
        Over::Failed(why) => (why.clone(), true),
    }
}

/// Puts a line of text level with the middle of the small buttons beside it.
fn level(ui: &mut egui::Ui) {
    ui.add_space(5.0);
}

/// "the owner" at the start of a sentence.
fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

impl HelpBar {
    /// Is the owner helping right now?
    pub fn connected(&self) -> bool {
        self.help.state() == State::Connected
    }

    /// Every frame, even while the window is minimized.
    pub fn logic(&mut self, ctx: &egui::Context) {
        // A minimized window isn't drawn, but the small bar must still appear.
        if self.help.state() == State::Connected {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        }
    }

    /// At the bottom of the sidebar (a bottom-up layout: last line first).
    pub fn nav_button(&mut self, ui: &mut egui::Ui, owner: &str) {
        ui.label(
            RichText::new(format!("If you ask, {owner} can see and use this PC until you press Stop."))
                .size(12.0)
                .color(kit::pal::muted()),
        );
        ui.add_space(space::XS);
        if kit::secondary_button(ui, "Request help", self.help.ready()) {
            self.noted = false;
            request(&mut self.help, ui.ctx());
        }
    }

    /// The same in the folded sidebar: an icon. What it means has to be read
    /// first, so it opens the words and the button instead of asking at once.
    pub fn nav_icon(&mut self, ui: &mut egui::Ui, owner: &str) {
        let icon = kit::icon_button(ui, kit::Icon::Lifebuoy, vec2(ui.available_width(), 40.0), "Request help");
        egui::Popup::from_toggle_button_response(&icon)
            .align(egui::RectAlign::RIGHT_END)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let before = self.help.ready();
                ui.allocate_ui_with_layout(vec2(210.0, 96.0), egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    self.nav_button(ui, owner);
                });
                if before && !self.help.ready() {
                    ui.close();
                }
            });
    }

    /// The same from a button drawn elsewhere (the simple Banada's header):
    /// the words first, and then the asking.
    pub fn popup_from(&mut self, from: &egui::Response, owner: &str) {
        egui::Popup::from_toggle_button_response(from)
            .align(egui::RectAlign::BOTTOM_END)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let before = self.help.ready();
                ui.allocate_ui_with_layout(vec2(230.0, 96.0), egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    self.nav_button(ui, owner);
                });
                if before && !self.help.ready() {
                    ui.close();
                }
            });
    }

    /// The bar at the top of the window, and the small one on top of everything.
    pub fn show(&mut self, ui: &mut egui::Ui, owner: &str, notes: &mut Notifications) {
        let state = self.help.state();
        if let (State::Over(over), false) = (&state, self.noted) {
            self.noted = true;
            let (text, problem) = over_text(over, owner);
            notes.push(if problem { Level::Error } else { Level::Info }, "Request help", text);
        }
        if state == State::Connected {
            self.overlay(ui.ctx(), owner);
        } else {
            self.overlay_at = None;
        }
        let color = match &state {
            State::Idle => return,
            State::Connected => kit::pal::amber(),
            State::Over(Over::Failed(_)) => kit::pal::error(),
            _ => kit::accent(),
        };
        egui::Panel::top("shell-help")
            .frame(
                egui::Frame::new()
                    .fill(color.gamma_multiply(0.08))
                    .stroke(egui::Stroke::new(1.0, color.gamma_multiply(0.5)))
                    .inner_margin(Margin::symmetric(space::L as i8, space::S as i8)),
            )
            .show(ui, |ui| self.bar(ui, &state, owner));
    }

    fn bar(&mut self, ui: &mut egui::Ui, state: &State, owner: &str) {
        let stopping = self.help.stopping();
        let say = |ui: &mut egui::Ui, text: String| ui.label(RichText::new(text).color(kit::pal::text()));
        if let State::Over(over) = state {
            let (text, problem) = over_text(over, owner);
            let again = problem || matches!(over, Over::NoAnswer | Over::Declined);
            let ready = self.help.ready();
            let (_, (ok, retry)) = kit::split_row(
                ui,
                |ui| {
                    level(ui);
                    ui.label(RichText::new(text).color(if problem { kit::pal::error() } else { kit::pal::text() }))
                },
                |ui| (kit::small_button(ui, "OK", true), again && kit::small_button(ui, "Try again", ready)),
            );
            if ok {
                self.help.dismiss();
            }
            if retry {
                self.noted = false;
                request(&mut self.help, ui.ctx());
            }
            return;
        }
        let connected = *state == State::Connected;
        let (_, stop) = kit::split_row(
            ui,
            |ui| {
                level(ui);
                ui.horizontal_wrapped(|ui| match state {
                    _ if stopping => {
                        ui.spinner();
                        say(ui, "Stopping…".into());
                    }
                    State::Preparing(Some(done)) => {
                        let size = banada_core::remote_help::SIZE;
                        let here = (*done as f64 * size as f64) as u64;
                        say(ui, format!("Getting the remote help program (only the first time): {} of {} MB", megabytes(here), megabytes(size)));
                        kit::progress_bar(ui, *done, 160.0);
                    }
                    State::Preparing(None) => {
                        ui.spinner();
                        say(ui, "Getting ready… If Windows asks about RustDesk, press Allow.".into());
                    }
                    State::Connected => {
                        kit::dot(ui, kit::pal::amber(), 8.0);
                        say(ui, format!("{} is connected and can see and use this PC.", capital(owner)));
                    }
                    _ => {
                        ui.spinner();
                        say(ui, format!("Asked {owner} for help. Keep Banada open, the connection starts by itself."));
                    }
                });
            },
            |ui| kit::small_button(ui, if connected { "Stop" } else { "Cancel" }, !stopping),
        );
        if stop {
            self.help.stop();
        }
    }

    fn overlay(&mut self, ctx: &egui::Context, owner: &str) {
        // Top centre of the screen, where few games put anything.
        let at = *self.overlay_at.get_or_insert_with(|| {
            let width = ctx.input(|i| i.viewport().monitor_size).map_or(1280.0, |s| s.x);
            egui::pos2(((width - OVERLAY_SIZE.x) / 2.0).max(0.0), 0.0)
        });
        let builder = egui::ViewportBuilder::default()
            .with_title("Banada: remote help")
            .with_inner_size(OVERLAY_SIZE)
            .with_position(at)
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            // Don't take the keyboard from what the friend is doing.
            .with_active(false)
            .with_always_on_top()
            .with_icon(kit::window_icon());
        let stopper = self.help.stopper();
        let owner = capital(owner);
        // Deferred: it draws itself, whether or not the main window is drawn.
        // (An immediate one panics when it first opens while that is minimized.)
        ctx.show_viewport_deferred(ViewportId::from_hash_of("help-overlay"), builder, move |ui, _| {
            let stopping = stopper.stopping();
            let rect = ui.max_rect();
            ui.painter().rect_filled(rect, 0.0, kit::look().surface);
            ui.painter()
                .rect_stroke(rect, 0.0, egui::Stroke::new(2.0, kit::pal::amber()), egui::StrokeKind::Inside);
            let drag = ui.interact(rect, ui.scope_id().with("drag"), egui::Sense::drag());
            if drag.drag_started() {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
            let inner = rect.shrink2(vec2(space::M, space::S));
            let stop = ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                kit::split_row(
                    ui,
                    |ui| {
                        level(ui);
                        ui.horizontal(|ui| {
                            kit::dot(ui, kit::pal::amber(), 8.0);
                            let text = if stopping { "Stopping…".into() } else { format!("{owner} is connected") };
                            ui.add(egui::Label::new(RichText::new(text).color(Color32::WHITE)).selectable(false).truncate());
                        });
                    },
                    |ui| kit::small_button(ui, "Stop", !stopping),
                )
                .1
            })
            .inner
                // Alt+F4 on it can only mean one thing.
                || ui.input(|i| i.viewport().close_requested());
            if stop {
                stopper.stop();
                ui.ctx().request_repaint_of(ViewportId::ROOT);
            }
        });
    }

    /// Debug builds: `BANADA_HELP_PREVIEW` shows a state, to check its look.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&self) {
        let Ok(name) = std::env::var("BANADA_HELP_PREVIEW") else { return };
        self.help.pretend(match name.as_str() {
            "download" => State::Preparing(Some(0.4)),
            "preparing" => State::Preparing(None),
            "waiting" => State::Waiting,
            "connected" => State::Connected,
            "failed" => State::Over(Over::Failed("Couldn't reach the server, so nobody was told.".into())),
            "finished" => State::Over(Over::Finished),
            _ => State::Idle,
        });
    }
}

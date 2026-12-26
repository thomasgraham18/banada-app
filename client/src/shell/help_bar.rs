//! "Request help" on screen: the button in the sidebar, the bar at the top
//! of the window while a session is on (always with Stop), and a small
//! always-on-top bar while the owner is connected, so the friend can stop
//! it from inside a game too. The session itself is `services::help`.

use banada_ui::{
    self as kit, boxed,
    pieces::{Go, Shape, Size},
};
use eframe::egui::{self, pos2, text::LayoutJob, vec2, Align, Color32, Layout, Margin, Rect, RichText, Sense, TextFormat, Ui, ViewportCommand, ViewportId};

use crate::services::{
    help::{megabytes, Help, Over, State, Stopper},
    notify::{Level, Notifications},
};

/// How high the small bar over everything is.
const OVERLAY_HIGH: f32 = 40.0;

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

/// "the owner" at the start of a sentence.
fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn lifebuoy(ui: &mut Ui, color: Color32, across: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(across, across), Sense::hover());
    boxed::lifebuoy(ui.painter(), rect, color);
}

/// How much of the help program is here.
fn progress(ui: &mut Ui, done: f32, wide: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(wide, 12.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{:.0}%", done * 100.0)));
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, kit::look().ground);
    painter.rect_filled(Rect::from_min_size(rect.min, vec2((wide * done.clamp(0.0, 1.0)).max(12.0), 12.0)), 6.0, kit::accent());
    painter.rect_stroke(rect, 6.0, egui::Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
}

/// Words with what matters in them strong.
fn said(ui: &mut Ui, parts: &[(&str, bool)], size: f32) {
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    for &(words, strong) in parts {
        let (font_id, color) = if strong { (kit::text_strong(size), kit::pal::warm_white()) } else { (kit::text(size), kit::pal::text_body()) };
        job.append(words, 0.0, TextFormat { font_id, color, ..Default::default() });
    }
    ui.label(job);
}

/// The small window on top of everything while the owner is connected, with
/// Stop. `at`: where it opened (then they may drag it).
pub(in crate::shell) fn overlay(ctx: &egui::Context, words: String, stopper: Stopper, overlay_at: &mut Option<egui::Pos2>) {
    let text_wide = ctx.fonts_mut(|f| f.layout_no_wrap(words.clone(), kit::text_strong(15.0), Color32::WHITE).size().x);
    let size = vec2((text_wide + 150.0).ceil(), OVERLAY_HIGH);
    // Top centre of the screen, where few games put anything.
    let at = *overlay_at.get_or_insert_with(|| {
        let width = ctx.input(|i| i.viewport().monitor_size).map_or(1280.0, |s| s.x);
        pos2(((width - size.x) / 2.0).max(0.0), 0.0)
    });
    let builder = egui::ViewportBuilder::default()
        .with_title("Banada: remote help")
        .with_inner_size(size)
        .with_position(at)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        // Don't take the keyboard from what the friend is doing.
        .with_active(false)
        .with_always_on_top()
        .with_icon(kit::window_icon());
    // Deferred: it draws itself, whether or not the main window is drawn.
    // (An immediate one panics when it first opens while that is minimized.)
    ctx.show_viewport_deferred(ViewportId::from_hash_of("help-overlay"), builder, move |ui, _| {
        let stopping = stopper.stopping();
        let rect = ui.max_rect();
        let amber = kit::pal::amber();
        boxed::hanging(ui.painter(), rect, amber);
        let drag = ui.interact(rect, ui.scope_id().with("drag"), egui::Sense::drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let inner = Rect::from_min_max(rect.min + vec2(14.0, 2.0), rect.max - vec2(8.0, 5.0));
        let stop = ui
            .scope_builder(egui::UiBuilder::new().max_rect(inner).layout(Layout::right_to_left(Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let stop = boxed::small_key(ui, "Stop", kit::pal::coral(), !stopping);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    lifebuoy(ui, amber, 22.0);
                    let text = if stopping { "Stopping\u{2026}".into() } else { words.clone() };
                    ui.add(egui::Label::new(RichText::new(text).font(kit::text_strong(15.0)).color(kit::pal::text())).selectable(false).truncate());
                });
                stop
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

    /// What it means, and the button. `small`: in a small window.
    fn ask(&mut self, ui: &mut Ui, owner: &str, small: bool) {
        let coral = kit::pal::coral();
        let (title, words, buoy) = if small { (18.0, 14.0, 34.0) } else { (21.0, 16.0, 44.0) };
        ui.spacing_mut().item_spacing = vec2(14.0, if small { 9.0 } else { 15.0 });
        ui.horizontal(|ui| {
            lifebuoy(ui, coral, buoy);
            ui.add(egui::Label::new(RichText::new(format!("Get help from {owner}")).font(kit::text_strong(title)).color(kit::pal::text())).wrap());
        });
        let who = capital(owner);
        said(ui, &[(&format!("{who} will be able to "), false), ("see your screen", true), (" and ", false), ("use your PC", true), (", like sitting next to you.", false)], words);
        let then = if self.help.active() {
            "You already asked. See the top of Banada.".to_owned()
        } else {
            format!("You can end it whenever you like. While {owner} is connected, a Stop button stays on top of everything.")
        };
        said(ui, &[(&then, false)], words);
        let size = Size { u: if small { 0.74 } else { 0.9 }, shape: Shape::Narrow };
        let wide = ui.available_width() / size.u;
        let at = pos2(ui.cursor().center().x.min(ui.cursor().left() + ui.available_width() / 2.0), ui.cursor().top() + 2.0);
        let go = Go { words: "Request help", shells: None, name: "Request help", enabled: self.help.ready() };
        let pressed = go.show(ui, size, at, wide, wide);
        ui.allocate_space(vec2(ui.available_width(), size.px(Go::height(size)) + 2.0));
        if pressed {
            self.noted = false;
            request(&mut self.help, ui.ctx());
        }
    }

    /// Request help from an icon drawn elsewhere (on the signpost, and in the
    /// simple Banada's header). What it means has to be read first, so it opens
    /// the words and the button, `at` that side of it, instead of asking at once.
    pub fn popup_from(&mut self, from: &egui::Response, owner: &str, at: egui::RectAlign) {
        let ctx = from.ctx.clone();
        let window = ctx.content_rect();
        let small = window.width() < 1200.0 || window.height() < 800.0;
        let (wide, margin) = if small { (278.0, Margin { left: 14, right: 14, top: 12, bottom: 14 }) } else { (342.0, Margin { left: 22, right: 22, top: 20, bottom: 22 }) };
        let coral = kit::pal::coral();
        // Over the signpost's foot it starts left of the button, as the post does.
        let aside = if at == egui::RectAlign::TOP_START { if small { 31.0 } else { 24.0 } } else { 0.0 };
        let beside = ctx.layer_transform_to_global(from.layer_id).map_or(from.rect, |t| t * from.rect).translate(vec2(-aside, 0.0));
        let shown = egui::Popup::from_toggle_button_response(from)
            .anchor(beside)
            .align(at)
            .gap(16.0)
            .frame(boxed::frame(coral, boxed::ROUND).inner_margin(margin))
            .width(wide)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(wide);
                let before = self.help.ready();
                self.ask(ui, owner, small);
                if before && !self.help.ready() {
                    ui.close();
                }
            });
        if let Some(shown) = shown {
            let painter = ctx.layer_painter(shown.response.layer_id);
            let owner_at = ctx.layer_transform_to_global(from.layer_id).map_or(from.rect, |t| t * from.rect);
            boxed::lip(&painter, shown.response.rect, coral, boxed::ROUND);
            boxed::tail(&painter, shown.response.rect, owner_at, coral);
        }
    }

    /// The bar at the top of the window, and the small one on top of everything.
    pub fn show(&mut self, ui: &mut egui::Ui, owner: &str, notes: &mut Notifications, table: bool) {
        let state = self.help.state();
        if let (State::Over(over), false) = (&state, self.noted) {
            self.noted = true;
            let (text, problem) = over_text(over, owner);
            notes.push(if problem { Level::Error } else { Level::Info }, "Request help", text);
        }
        if state == State::Connected {
            self.overlay(ui.ctx(), owner);
            // A game table has the whole window: the small bar over it says
            // the same and has the Stop, so the table is not pushed down.
            if table {
                return;
            }
        } else {
            self.overlay_at = None;
        }
        let color = match &state {
            State::Idle => return,
            State::Connected => kit::pal::amber(),
            State::Over(Over::Failed(_)) => kit::pal::error(),
            State::Over(Over::Stopped | Over::Finished) => kit::pal::mint(),
            _ => kit::accent(),
        };
        egui::Panel::top("shell-help")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(kit::look().ground).inner_margin(Margin { left: 16, right: 16, top: 11, bottom: 14 }))
            .show(ui, |ui| {
                boxed::show(ui, color, boxed::ROUND, Margin { left: 20, right: 20, top: 10, bottom: 14 }, |ui| self.bar(ui, &state, color, owner));
            });
    }

    fn bar(&mut self, ui: &mut Ui, state: &State, color: Color32, owner: &str) {
        let stopping = self.help.stopping();
        let who = capital(owner);
        let (head, sub) = match state {
            State::Over(Over::Stopped) => ("Stopped".to_owned(), format!("{who} can't see your PC.")),
            State::Over(Over::Finished) => (format!("{who} can't see your PC any more"), format!("{who} disconnected.")),
            State::Over(Over::Declined) => (format!("{who} can't help right now"), "Try again later.".to_owned()),
            State::Over(Over::NoAnswer) => (format!("{who} didn't connect"), "The request was closed. You can ask again.".to_owned()),
            State::Over(Over::Failed(why)) => ("That didn't work".to_owned(), why.clone()),
            _ if stopping => ("Stopping\u{2026}".to_owned(), String::new()),
            State::Preparing(Some(done)) => {
                let size = banada_core::remote_help::SIZE;
                let here = (*done as f64 * size as f64) as u64;
                ("Getting the help program".to_owned(), format!("Only the first time. {} of {} MB", megabytes(here), megabytes(size)))
            }
            State::Preparing(None) => ("Getting ready".to_owned(), "If Windows asks about RustDesk, press Allow.".to_owned()),
            State::Connected => (format!("{who} can see your screen and use your PC"), "Press Stop to end it.".to_owned()),
            _ => (format!("Waiting for {owner}"), "Keep Banada open. It starts by itself.".to_owned()),
        };
        let ready = self.help.ready();
        let (mut ok, mut retry, mut stop) = (false, false, false);
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(14.0, 1.0);
        // As high as the two lines need, so all on it shares one middle.
        let room = (ui.available_width() - 520.0).max(240.0);
        let lines = |ui: &Ui, wrap: f32| {
            let head = ui.painter().layout(head.clone(), kit::text_strong(19.0), kit::pal::text(), wrap);
            let sub = (!sub.is_empty()).then(|| ui.painter().layout(sub.clone(), kit::text(15.5), kit::pal::text_body(), wrap));
            let high = head.size().y + sub.as_ref().map_or(0.0, |g| g.size().y + 1.0);
            (head, sub, high)
        };
        let high = lines(ui, room).2.max(58.0);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), high), Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_height(high);
            match state {
                State::Over(over) => {
                    ok = boxed::quiet(ui, "OK", true);
                    if matches!(over, Over::Failed(_) | Over::NoAnswer | Over::Declined) {
                        retry = boxed::key(ui, "Try again", kit::accent(), ready);
                    }
                }
                State::Connected => stop = boxed::key(ui, "Stop", kit::pal::coral(), !stopping),
                _ => stop = boxed::quiet(ui, "Cancel", !stopping),
            }
            if let State::Preparing(Some(done)) = state {
                ui.add_space(14.0);
                progress(ui, *done, 260.0_f32.min(ui.available_width() / 3.0));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                lifebuoy(ui, color, 40.0);
                ui.add_space(4.0);
                // Painted, not laid out: egui hangs a column from the top of a
                // row, a few points above the icon's middle.
                let wide = ui.available_width().max(120.0);
                let (first, second, block) = lines(ui, wide);
                let (rect, response) = ui.allocate_exact_size(vec2(wide, high), Sense::hover());
                let said = format!("{head}. {sub}");
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
                let mut at = pos2(rect.left(), (rect.center().y - block / 2.0).round());
                let below = first.size().y + 1.0;
                ui.painter().galley(at, first, kit::pal::text());
                if let Some(second) = second {
                    at.y += below;
                    ui.painter().galley(at, second, kit::pal::text_body());
                }
            });
        });
        if ok {
            self.help.dismiss();
        }
        if retry {
            self.noted = false;
            request(&mut self.help, ui.ctx());
        }
        if stop {
            self.help.stop();
        }
    }

    fn overlay(&mut self, ctx: &egui::Context, owner: &str) {
        let words = format!("{} can see your screen and use your PC", capital(owner));
        overlay(ctx, words, self.help.stopper(), &mut self.overlay_at);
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
            "stopped" => State::Over(Over::Stopped),
            "declined" => State::Over(Over::Declined),
            "noanswer" => State::Over(Over::NoAnswer),
            _ => State::Idle,
        });
    }
}

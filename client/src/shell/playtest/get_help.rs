//! "Get help", beside the note: the box that asks, the bar while a session is
//! on, and the small Stop window over everything while Thomas is connected.
//! The session is the friends' "Request help" (`services::help`), asked by the
//! guest's own route; only this box ever starts one.

use banada_core::{playtest::Place, remote_help};
use banada_ui::{
    self as kit, boxed,
    fit::{Button, Fit, Part},
    text, text_strong,
};
use eframe::egui::{self, pos2, text::LayoutJob, vec2, Align2, Event, Key, Modifiers, Rect, Stroke, TextFormat, UiBuilder, ViewportCommand};

use super::tell;
use crate::{
    services::{
        help::{megabytes, Help, Over, Post, State},
        playtest::site,
    },
    shell::help_bar,
};

pub(super) const ENDED: &str = "Ended. Thomas is out.";
const DECLINED: &str = "Thomas can\u{2019}t help right now.";
const NO_ANSWER: &str = "Thomas didn\u{2019}t connect. You can ask again.";

#[derive(Default)]
pub(super) struct GetHelp {
    pub(super) help: Help,
    /// The box is open, with the tick as it is.
    asking: Option<bool>,
    /// The session's tick.
    mouse: bool,
    /// Thomas was connected in this session.
    seen: bool,
    /// Its end has been said.
    said: bool,
    /// Where they dragged the bar, from its own place.
    moved: egui::Vec2,
    /// Where the small window opened.
    overlay_at: Option<egui::Pos2>,
}

/// The words for a session's end; `None`: nothing to say (they gave up before
/// anybody came). A failure stays in the bar instead.
fn over_words(over: &Over, seen: bool) -> Option<&'static str> {
    match over {
        _ if seen => Some(ENDED),
        Over::Declined => Some(DECLINED),
        Over::NoAnswer => Some(NO_ANSWER),
        Over::Stopped | Over::Finished | Over::Failed(_) => None,
    }
}

/// What the bar says: (the line, the one under it).
fn bar_words(state: &State, mouse: bool, stopping: bool) -> (String, String) {
    let (head, sub) = match state {
        _ if stopping => ("Stopping\u{2026}", String::new()),
        State::Preparing(Some(done)) => {
            let here = (f64::from(*done) * remote_help::SIZE as f64) as u64;
            ("Getting the help program", format!("Only the first time. {} of {} MB", megabytes(here), megabytes(remote_help::SIZE)))
        }
        State::Preparing(None) => ("Getting ready", "If Windows asks about RustDesk, press Allow.".to_owned()),
        State::Connected if mouse => ("Thomas can see your screen and use your PC", "Press Stop to end it.".to_owned()),
        State::Connected => ("Thomas can see your screen", "Press Stop to end it.".to_owned()),
        State::Over(Over::Failed(why)) => ("That didn\u{2019}t work", why.clone()),
        _ => ("Waiting for Thomas", "Keep Banada open. It starts by itself.".to_owned()),
    };
    (head.to_owned(), sub)
}

/// How the bar is drawn: the sketch's card, or a low one where the page has
/// no room for that.
struct Shape {
    at: egui::Pos2,
    /// `at` is its lower left corner, not its upper one.
    footed: bool,
    /// The words' left edge, their room, and the card's width.
    words: f32,
    wide: f32,
    head: f32,
    sub: f32,
    button: egui::Vec2,
    /// The button stands right of the words, not under them.
    low: bool,
}

/// Where the bar stands on the page at `place`, clear of the chips. At
/// Igloo 21 it is the sketch's card, left of the hands, ending above the
/// betting places. At Hold'em and Plinko
/// that height holds seats and chips, and in the game room the list of games,
/// so there it is a low bar at the top, over nothing that is pressed.
fn shape(screen: Rect, k: f32, place: Place, failed: bool) -> Shape {
    let at = |x: f32, y: f32| pos2(screen.left() + x, screen.top() + y);
    let card = Shape { at: at(77.0 * k, screen.height() * 0.59), footed: true, words: 73.0 * k, wide: 398.0 * k, head: 19.0 * k, sub: 16.0 * k, button: vec2(99.0, 44.0) * k, low: false };
    let low = |at| Shape { at, footed: false, words: 46.0, wide: 430.0, head: 15.0, sub: 12.5, button: vec2(82.0, 34.0), low: true };
    match place {
        Place::Igloo21 => card,
        // A failure has more to say, and is read and put away.
        _ if failed => Shape { at: at(77.0 * k, screen.height() * 0.2), footed: false, ..card },
        Place::Holdem | Place::Plinko => low(at(16.0, 104.0 * k)),
        Place::Room => low(at(16.0, 40.0)),
    }
}

impl GetHelp {
    /// Open the box; the tick is off every time.
    pub(super) fn ask(&mut self) {
        if self.help.ready() {
            self.help.dismiss();
            self.asking = Some(false);
        }
    }

    pub(super) fn shut_box(&mut self) {
        self.asking = None;
    }

    /// While the box is open, keys are not the game's. Escape shuts it.
    pub(super) fn hold_keys(&mut self, ctx: &egui::Context) -> Vec<Event> {
        if self.asking.is_none() {
            return Vec::new();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.asking = None;
            return Vec::new();
        }
        ctx.input_mut(|i| {
            let (held, rest) = std::mem::take(&mut i.events).into_iter().partition(|e| matches!(e, Event::Key { .. } | Event::Text(_) | Event::Paste(_)));
            i.events = rest;
            held
        })
    }

    pub(super) fn request(&mut self, post: Post, mouse: bool, ctx: &egui::Context) {
        (self.mouse, self.seen, self.said, self.asking) = (mouse, false, false, None);
        let ctx = ctx.clone();
        self.help.request_guest(mouse, post, move || ctx.request_repaint());
    }

    /// Every frame, also while minimized. `allowed`: the playtest still is.
    /// Gives the words to say once a session is over.
    pub(super) fn logic(&mut self, ctx: &egui::Context, allowed: bool) -> Option<&'static str> {
        if !allowed {
            self.asking = None;
            self.help.stop();
        }
        match self.help.state() {
            State::Connected => {
                self.seen = true;
                // The small window must appear also when this one is away.
                ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
                None
            }
            State::Over(over) if !self.said => {
                self.said = true;
                self.overlay_at = None;
                if !matches!(over, Over::Failed(_)) {
                    self.help.dismiss();
                }
                over_words(&over, self.seen)
            }
            _ => None,
        }
    }

    /// The box, under "Tell Thomas". Returns the tick when they pressed
    /// Request help.
    pub(super) fn boxed(&mut self, ctx: &egui::Context, title: Rect) -> Option<bool> {
        let mut mouse = self.asking?;
        let (card, k) = tell::card_at(ctx.content_rect(), title, vec2(470.0, 339.0));
        let (mut back, mut go) = (false, false);
        egui::Area::new(egui::Id::unique("get-help-box")).order(egui::Order::Foreground).fixed_pos(card.min).show(ctx, |ui| {
            ui.interact(card, ui.scope_id().with("card"), egui::Sense::click());
            ui.painter().rect(card, 22.0 * k, kit::look().ground, Stroke::new(2.0, kit::pal::violet()), egui::StrokeKind::Inside);
            let fit = Fit::new(card.min, k);
            ui.painter().text(fit.pos(30.0, 49.0), Align2::LEFT_CENTER, "Get help from Thomas", text_strong(28.0 * k), kit::pal::text());
            let parts = [Part::Words("Back")];
            back = fit.button(ui, fit.rect(360.0, 28.0, 80.0, 44.0), &Button { size: 14.0, ..Button::quiet("Back", &parts, kit::pal::text()) }).clicked();

            let mut job = LayoutJob::default();
            job.wrap.max_width = 415.0 * k;
            for (words, strong) in [
                ("Thomas will ", false),
                ("see your screen", true),
                (". Close anything private first. You can end it whenever you like: a Stop button stays on top of everything.", false),
            ] {
                let (font_id, color) = if strong { (text_strong(17.0 * k), kit::pal::warm_white()) } else { (text(17.0 * k), kit::pal::text_body()) };
                job.append(words, 0.0, TextFormat { font_id, color, line_height: Some(27.0 * k), ..Default::default() });
            }
            let mut words = ui.new_child(UiBuilder::new().max_rect(fit.rect(30.0, 88.0, 415.0, 100.0)));
            words.label(job);

            let mut child = ui.new_child(UiBuilder::new().max_rect(fit.rect(30.0, 193.0, 420.0, 30.0)));
            child.spacing_mut().icon_width = 22.0 * k;
            let widgets = &mut child.visuals_mut().widgets;
            for widget in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
                (widget.bg_stroke, widget.fg_stroke) = (Stroke::new(1.5, kit::pal::cyan()), Stroke::new(2.0, kit::pal::cyan()));
            }
            child.checkbox(&mut mouse, egui::RichText::new("Thomas can use my mouse and keyboard too").font(text(16.0 * k)).color(kit::pal::text()));

            let parts = [Part::Words("Request help")];
            let ready = self.help.ready();
            go = fit.button(ui, fit.rect(30.0, 244.0, 248.0, 60.0), &Button { size: 20.0, enabled: ready, ..Button::lit("Request help", &parts) }).clicked();
        });
        self.asking = (!back && !go).then_some(mouse);
        go.then_some(mouse)
    }

    /// The bar while a session is on (or didn't work), and the small window.
    pub(super) fn bar(&mut self, ctx: &egui::Context, place: Place) {
        let state = self.help.state();
        let failed = matches!(state, State::Over(Over::Failed(_)));
        if !self.help.active() && !failed {
            return;
        }
        let stopper = self.help.stopper();
        let stopping = stopper.stopping();
        let connected = state == State::Connected;
        if connected {
            let words = if self.mouse { "Thomas can see your screen and use your PC" } else { "Thomas can see your screen" };
            help_bar::overlay(ctx, words.to_owned(), self.help.stopper(), &mut self.overlay_at);
        }
        let color = match state {
            State::Connected => kit::pal::amber(),
            State::Over(_) => kit::pal::error(),
            _ => kit::pal::cyan(),
        };
        let screen = ctx.content_rect();
        let k = (screen.width() / 1600.0).clamp(0.82, 1.3);
        let (head, sub) = bar_words(&state, self.mouse, stopping);
        let shape = shape(screen, k, place, failed);
        let wrap = shape.wide - shape.words - if shape.low { shape.button.x + 20.0 } else { 16.0 * k };
        egui::Area::new(egui::Id::unique("get-help-bar")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let first = ui.painter().layout(head.clone(), text_strong(shape.head), kit::pal::text(), wrap);
            let second = ui.painter().layout(sub.clone(), text(shape.sub), kit::pal::text_body(), wrap);
            let lines = first.size().y + 2.0 + second.size().y;
            let high = if shape.low { (lines + 16.0).max(shape.button.y + 14.0) } else { 23.0 * k + lines + 14.0 * k + shape.button.y + 24.0 * k };
            let top = if shape.footed { shape.at - vec2(0.0, high) } else { shape.at };
            let mut card = Rect::from_min_size(top, vec2(shape.wide, high)).translate(self.moved);
            card = card.translate(vec2(
                (screen.left() - card.left()).max(0.0) - (card.right() - screen.right()).max(0.0),
                (screen.top() - card.top()).max(0.0) - (card.bottom() - screen.bottom()).max(0.0),
            ));
            let drag = ui.interact(card, ui.scope_id().with("drag"), egui::Sense::drag());
            self.moved += drag.drag_delta();
            ui.painter().add(boxed::frame(color, boxed::ROUND).shadow.as_shape(card, f32::from(boxed::ROUND)));
            ui.painter().rect(card, f32::from(boxed::ROUND), kit::look().surface.to_opaque(), Stroke::new(2.0, color), egui::StrokeKind::Inside);
            boxed::lip(ui.painter(), card, color, boxed::ROUND);
            let (buoy, at) = if shape.low {
                let buoy = Rect::from_center_size(pos2(card.left() + 25.0, card.center().y), vec2(22.0, 22.0));
                (buoy, pos2(card.left() + shape.words, card.center().y - lines / 2.0))
            } else {
                (Rect::from_min_size(card.min + vec2(26.0, 36.0) * k, vec2(28.0, 28.0) * k), card.min + vec2(shape.words, 23.0 * k))
            };
            boxed::lifebuoy(ui.painter(), buoy, color);
            let under = at + vec2(0.0, first.size().y + 2.0);
            let button_at = if shape.low {
                pos2(card.right() - shape.button.x - 10.0, card.center().y - shape.button.y / 2.0)
            } else {
                under + vec2(0.0, second.size().y + 14.0 * k)
            };
            let said = format!("{head}. {sub}");
            let words = Rect::from_min_size(at, vec2(wrap, lines));
            ui.painter().galley(at, first, kit::pal::text());
            ui.painter().galley(under, second, kit::pal::text_body());
            ui.interact(words, ui.scope_id().with("said"), egui::Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));

            let name = if connected { "Stop" } else if failed { "OK" } else { "Cancel" };
            let parts = [Part::Words(name)];
            let button = if connected {
                Button { size: 14.0, glow: true, ..Button::outline(name, &parts, kit::pal::coral()) }
            } else {
                Button { size: 14.0, ..Button::quiet(name, &parts, kit::pal::text()) }
            };
            let rect = Rect::from_min_size(button_at, shape.button);
            if Fit::new(card.min, if shape.low { 1.0 } else { k }).button(ui, rect, &Button { enabled: failed || !stopping, ..button }).clicked() {
                if failed {
                    self.help.dismiss();
                } else {
                    stopper.stop();
                }
            }
        });
    }
}

/// The post of a guest holding `token`, for one request.
pub(super) fn post(token: &str, mouse: bool, place: Place) -> Option<Post> {
    let id = crate::services::client_id()?;
    Some(site::help_post(crate::services::site_url(), id, token.to_owned(), mouse, place))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_say_what_thomas_can_do_and_when_he_is_out() {
        let line = |state: State, mouse| bar_words(&state, mouse, false).0;
        assert_eq!(line(State::Connected, false), "Thomas can see your screen");
        assert_eq!(line(State::Connected, true), "Thomas can see your screen and use your PC");
        assert_eq!(line(State::Waiting, true), "Waiting for Thomas");
        for over in [Over::Stopped, Over::Finished, Over::NoAnswer] {
            assert_eq!(over_words(&over, true), Some(ENDED));
        }
        assert_eq!(over_words(&Over::Stopped, false), None, "they gave up first");
        assert_eq!(over_words(&Over::Declined, false), Some(DECLINED));
        assert_eq!(over_words(&Over::NoAnswer, false), Some(NO_ANSWER));
    }

    /// Consent each time: the box opens with the tick off.
    #[test]
    fn the_tick_is_off_every_time() {
        let mut help = GetHelp::default();
        help.ask();
        assert_eq!(help.asking, Some(false));
        help.asking = Some(true);
        help.shut_box();
        help.ask();
        assert_eq!(help.asking, Some(false));
    }

    #[test]
    fn closing_shuts_the_box_and_stops_the_session() {
        let ctx = egui::Context::default();
        let mut help = GetHelp::default();
        help.help.pretend(State::Connected);
        help.ask();
        assert_eq!(help.asking, None, "not while one is on");
        help.logic(&ctx, false);
        assert!(help.help.stopping());
    }
}

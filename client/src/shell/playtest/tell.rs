//! "Tell Thomas": the key right of the page's title, and the box under it.
//! The picture that may go along is of Banada's own window only (egui's own
//! screenshot), taken just before the box opens.

use std::{
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

use banada_core::playtest::{Place, NOTE_CHARS};
use banada_ui::{
    self as kit,
    fit::{Button, Fit, Part},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align2, Event, Key, Modifiers, Rect, RichText, Stroke, UiBuilder};

use crate::services::playtest::site::Picture;

/// Longer than this for the picture and the box opens without one.
const SHOT: Duration = Duration::from_secs(1);

pub struct Note {
    pub text: String,
    pub picture: Option<Picture>,
}

/// What was pressed in the box.
pub enum Pressed {
    Send(Note),
    /// "Get help": the box is shut, its words are kept.
    Help,
}

/// Where the key right of the title at `at` stands, and the box's scale.
fn key_at(screen: Rect, at: Rect) -> (Rect, f32) {
    let k = (screen.width() / 1600.0).clamp(0.82, 1.3);
    let wide = 136.0 * k;
    let min = pos2((at.right() + 30.0 * k).min(screen.right() - wide - 8.0), at.center().y - 20.0 * k);
    (Rect::from_min_size(min, vec2(wide, 40.0 * k)), k)
}

/// Where a box of `size` (at 1600 wide) stands under that key, and the scale.
pub(super) fn card_at(screen: Rect, title: Rect, size: egui::Vec2) -> (Rect, f32) {
    let (key, k) = key_at(screen, title);
    let size = size * k;
    let min = pos2((key.left() - 160.0 * k).clamp(16.0, screen.right() - size.x - 16.0), (key.bottom() + 18.0 * k).min(screen.bottom() - size.y - 8.0));
    (Rect::from_min_size(min, size), k)
}

#[derive(Default)]
struct Box_ {
    text: String,
    with_picture: bool,
    picture: Option<Picture>,
    sending: bool,
    why: Option<&'static str>,
}

#[derive(Default)]
enum State {
    #[default]
    Shut,
    Shooting(Instant, mpsc::Receiver<Picture>),
    Open(Box_),
}

#[derive(Default)]
pub struct Tell {
    state: State,
    /// What was typed and not sent, when the box was shut.
    draft: String,
}

/// What the picture is of, as the tick says it.
fn of(place: Place) -> &'static str {
    match place {
        Place::Room => "the game room",
        Place::Igloo21 => "Igloo 21",
        Place::Holdem => "Igloo Hold\u{2019}em",
        Place::Plinko => "Plinko",
    }
}

impl Tell {
    #[cfg(test)]
    pub fn opened(text: &str) -> Tell {
        let picture = Picture { wide: 1, high: 1, rgba: Arc::new(vec![0; 4]) };
        Tell { state: State::Open(Box_ { text: text.to_owned(), with_picture: true, picture: Some(picture), why: Some("That's a lot of notes. Try again later."), ..Box_::default() }), draft: String::new() }
    }

    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Open(_))
    }

    /// While the box is open, keys are the box's: taken out before the page
    /// is drawn. Escape shuts it.
    pub fn hold_keys(&mut self, ctx: &egui::Context) -> Vec<Event> {
        if !self.is_open() {
            return Vec::new();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.shut();
            return Vec::new();
        }
        ctx.input_mut(|i| {
            let (held, rest) = std::mem::take(&mut i.events).into_iter().partition(|e| matches!(e, Event::Key { .. } | Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut | Event::Ime(_)));
            i.events = rest;
            held
        })
    }

    pub fn give_back(&self, ctx: &egui::Context, held: Vec<Event>) {
        ctx.input_mut(|i| i.events.extend(held));
    }

    pub fn shut(&mut self) {
        if let State::Open(open) = std::mem::take(&mut self.state) {
            self.draft = open.text;
        }
    }

    /// The note went. True when it was one of this box's.
    pub fn sent(&mut self) -> bool {
        if !matches!(&self.state, State::Open(open) if open.sending) {
            // Shut while it was on its way: it went all the same.
            self.draft.clear();
            return true;
        }
        self.state = State::Shut;
        self.draft.clear();
        true
    }

    /// It didn't go: the words are kept, and why is said.
    pub fn failed(&mut self, why: &'static str) {
        if let State::Open(open) = &mut self.state {
            (open.sending, open.why) = (false, Some(why));
        }
    }

    /// The key right of the title at `at`, and the box. `help`: may "Get
    /// help" be pressed now?
    pub fn show(&mut self, ctx: &egui::Context, at: Rect, place: Place, help: bool) -> Option<Pressed> {
        let (key_at, k) = key_at(ctx.content_rect(), at);
        let pressed = egui::Area::new(egui::Id::unique("tell-thomas-key"))
            .order(egui::Order::Middle)
            .fixed_pos(key_at.min)
            .show(ctx, |ui| {
                let parts = [Part::Words("Tell Thomas")];
                let key = Button { size: 14.0, glow: true, ..Button::outline("Tell Thomas", &parts, kit::pal::violet()) };
                ui.painter().rect_filled(key_at, 12.0 * k, kit::look().ground);
                Fit::new(key_at.min, k).button(ui, key_at, &key).clicked()
            })
            .inner;
        match &self.state {
            State::Shut if pressed => {
                let (tx, rx) = mpsc::channel();
                let wake = ctx.clone();
                let done = egui::ScreenshotCallback::new(move |image: Arc<egui::ColorImage>| {
                    let [wide, high] = image.size;
                    let rgba = image.pixels.iter().flat_map(|c| c.to_array()).collect::<Vec<u8>>();
                    let _ = tx.send(Picture { wide: wide as u32, high: high as u32, rgba: Arc::new(rgba) });
                    wake.request_repaint();
                });
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(done));
                ctx.request_repaint();
                self.state = State::Shooting(Instant::now(), rx);
            }
            State::Shooting(since, rx) => {
                let picture = rx.try_recv().ok();
                if picture.is_some() || since.elapsed() >= SHOT {
                    let text = std::mem::take(&mut self.draft);
                    self.state = State::Open(Box_ { text, with_picture: picture.is_some(), picture, ..Box_::default() });
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(SHOT);
                }
            }
            State::Open(_) if pressed => self.shut(),
            _ => {}
        }
        self.boxed(ctx, at, place, help)
    }

    fn boxed(&mut self, ctx: &egui::Context, title: Rect, place: Place, help: bool) -> Option<Pressed> {
        let State::Open(open) = &mut self.state else { return None };
        let (card, k) = card_at(ctx.content_rect(), title, vec2(470.0, 414.0));
        let (mut shut, mut send, mut ask) = (false, false, false);
        egui::Area::new(egui::Id::unique("tell-thomas-box")).order(egui::Order::Foreground).fixed_pos(card.min).show(ctx, |ui| {
            ui.interact(card, ui.scope_id().with("card"), egui::Sense::click());
            ui.painter().rect(card, 22.0 * k, kit::look().ground, Stroke::new(2.0, kit::pal::violet()), egui::StrokeKind::Inside);
            let fit = Fit::new(card.min, k);
            ui.painter().text(fit.pos(30.0, 49.0), Align2::LEFT_CENTER, "Tell Thomas", text_strong(28.0 * k), kit::pal::text());
            let parts = [Part::Words("Close")];
            shut = fit.button(ui, fit.rect(351.0, 28.0, 89.0, 44.0), &Button { size: 14.0, ..Button::quiet("Close", &parts, kit::pal::text()) }).clicked();

            let area = fit.rect(30.0, 90.0, 410.0, 156.0);
            ui.painter().rect_stroke(area, 14.0 * k, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
            let mut inner = ui.new_child(UiBuilder::new().max_rect(area.shrink(12.0 * k)));
            inner.set_clip_rect(area);
            egui::ScrollArea::vertical().id_salt("tell-text").show(&mut inner, |ui| {
                let edit = egui::TextEdit::multiline(&mut open.text)
                    .font(text(17.0 * k))
                    .hint_text(RichText::new("What\u{2019}s fun? What\u{2019}s confusing?").font(text(17.0 * k)).color(kit::pal::muted()))
                    .char_limit(NOTE_CHARS)
                    .frame(egui::Frame::NONE)
                    .desired_width(ui.available_width())
                    .desired_rows(5);
                let typed = ui.add_enabled(!open.sending, edit);
                typed.widget_info(|| egui::WidgetInfo::text_edit(true, open.text.as_str(), open.text.as_str(), "Your note"));
                if ui.memory(|m| m.focused().is_none()) {
                    typed.request_focus();
                }
            });

            if open.picture.is_some() {
                let row = fit.rect(30.0, 270.0, 410.0, 28.0);
                let mut child = ui.new_child(UiBuilder::new().max_rect(row));
                child.spacing_mut().icon_width = 22.0 * k;
                let widgets = &mut child.visuals_mut().widgets;
                for widget in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
                    (widget.bg_stroke, widget.fg_stroke) = (Stroke::new(1.5, kit::pal::cyan()), Stroke::new(2.0, kit::pal::cyan()));
                }
                child.checkbox(&mut open.with_picture, RichText::new(format!("Send a picture of {} too", of(place))).font(text(16.0 * k)).color(kit::pal::text()));
            }

            let parts = [Part::Words("Send")];
            let ready = !open.text.trim().is_empty() && !open.sending;
            send = fit.button(ui, fit.rect(30.0, 320.0, 128.0, 60.0), &Button { size: 20.0, enabled: ready, ..Button::lit("Send", &parts) }).clicked();
            let parts = [Part::Words("Get help")];
            let get = Button { size: 14.0, glow: true, enabled: help, ..Button::outline("Get help", &parts, kit::pal::cyan()) };
            ask = fit.button(ui, fit.rect(178.0, 326.0, 124.0, 52.0), &get).clicked();
            if let Some(why) = open.why {
                let mut job = egui::text::LayoutJob::simple(why.to_owned(), text(14.0 * k), kit::pal::amber(), 410.0 * k);
                job.halign = egui::Align::LEFT;
                let galley = ui.painter().layout_job(job);
                let at = fit.pos(30.0, 397.0) - vec2(0.0, galley.size().y / 2.0);
                let rect = Rect::from_min_size(at, galley.size());
                ui.painter().galley(at, galley, kit::pal::amber());
                ui.interact(rect, ui.scope_id().with("tell-why"), egui::Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, why));
            }
        });
        if shut || ask {
            self.shut();
            return ask.then_some(Pressed::Help);
        }
        if !send {
            return None;
        }
        (open.sending, open.why) = (true, None);
        Some(Pressed::Send(Note { text: open.text.clone(), picture: open.picture.clone().filter(|_| open.with_picture) }))
    }
}

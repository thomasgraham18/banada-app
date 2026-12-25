//! The emote wheel: a right click on your own buddy opens a ring of eight
//! round keys, each with your buddy in that move. Pick one with a click, or
//! hold the right button, slide to one and let go. Escape or a click beside
//! the keys closes it.
//!
//! Only on the buddy: a right click on a chip takes it off the bet. The moves
//! are `kit::emote`; this file opens the wheel, hears the pick and says how far
//! into its emote the buddy is (`hear`, for `Pose::emote`). Nothing here
//! touches a bet, a card or the save.

use std::f32::consts::{FRAC_PI_2, TAU};

use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Order, Pos2, Rect, Sense, Stroke};
use kit::{buddy::Dressed, emote::Emote, sprite::Pose};

use super::draw::rgb;

/// A key's own colour, clockwise from the top.
const COLOURS: [u32; 8] = [0x7ff0ff, 0xff7fb8, 0xffb36b, 0x5ef2c2, 0xb49cff, 0xff8a7a, 0xfff3e0, 0x8fb4ff];
/// A key's cap, and under the pointer.
const CAP: u32 = 0x0a1130;
const CAP_HOVER: u32 = 0x101a3d;
/// Seconds the wheel takes to open.
const OPENS: f64 = 0.16;
/// Seconds a buddy stands again after its emote before the next may start.
const AFTER: f64 = 0.3;

struct Open {
    /// The ring's middle: the buddy.
    at: Pos2,
    since: f64,
}

/// The wheel and the emote going on, between frames.
#[derive(Default)]
pub(in crate::shell::games) struct Emotes {
    open: Option<Open>,
    /// Picked, and still being worked out for this buddy.
    waits: Option<Emote>,
    /// What it does, and since when.
    plays: Option<(Emote, f64)>,
    warmed: bool,
    /// The last frame this was on the screen.
    frame: u64,
    /// Tests: where the buddy was last drawn.
    #[cfg(test)]
    pub rect: Option<Rect>,
}

fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * f).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The ring for a wheel opened at `at`: its middle (kept on the screen), how
/// far out the keys are and how big a key is.
pub(in crate::shell::games) fn ring(screen: Rect, at: Pos2) -> (Pos2, f32, f32) {
    let r = (0.25 * screen.width().min(screen.height())).clamp(96.0, 260.0);
    let key = r * 0.24;
    let room = r + key + 30.0;
    let fits = |v: f32, from: f32, to: f32| if to - from < 2.0 * room { (from + to) / 2.0 } else { v.clamp(from + room, to - room) };
    (pos2(fits(at.x, screen.left(), screen.right()), fits(at.y, screen.top(), screen.bottom())), r, key)
}

/// Where key `i` is on a ring that is fully open.
pub(in crate::shell::games) fn key_at(middle: Pos2, r: f32, i: usize) -> Pos2 {
    let angle = -FRAC_PI_2 + i as f32 * TAU / 8.0;
    middle + r * vec2(angle.cos(), angle.sin())
}

impl Emotes {
    /// Is the wheel up? Then no key is for the table.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// What was picked, playing or still waiting.
    #[cfg(test)]
    pub fn picked(&self) -> Option<Emote> {
        self.waits.or(self.plays.map(|p| p.0))
    }

    /// Something else has begun (a deal): what it does winds down, into how it
    /// stands, and a pick still being worked out is forgotten.
    pub fn stop(&mut self) {
        (self.open, self.waits, self.plays) = (None, None, None);
    }

    /// Hears a right click on your buddy, drawn in `rect`, and says what it
    /// does just now: the emote and how many seconds into it. `moves`: may
    /// things move at all? If not, there is no wheel.
    pub fn hear(&mut self, ui: &egui::Ui, rect: Rect, d: &Dressed, moves: bool, time: f64) -> Option<(Emote, f64)> {
        let frame = ui.ctx().cumulative_frame_nr();
        // Back from another page: the wheel isn't left standing open.
        if frame > self.frame + 1 {
            self.open = None;
        }
        self.frame = frame;
        #[cfg(test)]
        {
            self.rect = Some(rect);
        }
        if !moves {
            (self.open, self.waits, self.plays) = (None, None, None);
            return None;
        }
        if !self.warmed {
            // So a pick plays at once.
            kit::buddy3d::emote_warm(d);
            self.warmed = true;
        }
        if self.open.is_none() {
            let id = ui.scope_id().with("emote-buddy");
            let over = ui.interact(rect, id, Sense::hover()).on_hover_text("Right-click for emotes");
            let pressed = ui.input(|i| i.pointer.secondary_pressed().then(|| i.pointer.interact_pos()).flatten());
            let ours = |p: Pos2| ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id());
            if pressed.is_some_and(|p| rect.contains(p) && ours(p)) && ui.is_enabled() {
                over.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Emotes"));
                self.open = Some(Open { at: rect.center(), since: time });
            }
        }
        if let Some(emote) = self.waits {
            if kit::buddy3d::emote_ready(d, emote) {
                (self.waits, self.plays) = (None, Some((emote, time)));
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        let (emote, since) = self.plays?;
        let t = time - since;
        if t > f64::from(emote.long()) + AFTER {
            self.plays = None;
            return None;
        }
        kit::smooth::next(ui.ctx());
        Some((emote, t))
    }

    /// The open wheel, over everything else on the page. Call it after `hear`.
    pub fn wheel(&mut self, ui: &egui::Ui, d: &Dressed, time: f64) {
        let Some(open) = &self.open else { return };
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let (middle, r, key) = ring(screen, open.at);
        let shows = (((time - open.since) / OPENS) as f32).clamp(0.0, 1.0);
        let shows = shows * shows * (3.0 - 2.0 * shows);
        if shows < 1.0 {
            ctx.request_repaint();
        }
        let spot = |i: usize| key_at(middle, r * (0.6 + 0.4 * shows), i);
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let over = pointer.and_then(|p| (0..8).find(|&i| spot(i).distance(p) <= key * 1.08));
        let (mut picked, mut close) = (None, false);
        egui::Area::new(Id::unique("banada-emote-wheel")).order(Order::Foreground).fixed_pos(screen.min).show(&ctx, |ui| {
            let all = ui.allocate_rect(screen, Sense::click());
            let painter = ui.painter();
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha((165.0 * shows) as u8));
            let ground = rgb(0x070b1f);
            for (i, emote) in Emote::WHEEL.into_iter().enumerate() {
                let (at, colour, hot) = (spot(i), rgb(COLOURS[i]), over == Some(i));
                let radius = key * if hot { 1.08 } else { 1.0 };
                if hot {
                    // A steady glow in its own colour.
                    for (wide, strong) in [(14.0, 0.10), (8.0, 0.16), (4.0, 0.22)] {
                        painter.circle_filled(at, radius + wide, colour.gamma_multiply(strong));
                    }
                }
                // The key's lower edge, then its cap.
                painter.circle_filled(at + vec2(0.0, 5.0), radius, mix(ground, colour, if hot { 0.75 } else { 0.5 }));
                painter.circle_filled(at, radius, rgb(if hot { CAP_HOVER } else { CAP }));
                painter.circle_stroke(at, radius, Stroke::new(2.0, if hot { colour } else { mix(ground, colour, 0.8) }));
                let size = radius * 1.3;
                let pose = Pose { emote: Some((emote, f64::from(emote.peak()))), alpha: shows, ..Pose::default() };
                kit::buddy::paint_buddy(painter, d, at + vec2(0.0, size * 0.36), size, pose);
                let words = emote.name().to_uppercase();
                let r = painter.text(at + vec2(0.0, radius + 12.0), Align2::CENTER_TOP, &words, kit::mono((r * 0.055).clamp(9.5, 12.0)), if hot { colour } else { kit::pal::muted() }.gamma_multiply(shows));
                ui.interact(r, ui.scope_id().with(("emote", i)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, emote.name()));
            }
            let (title, colour) = over.map_or(("Emotes", kit::pal::text()), |i| (Emote::WHEEL[i].name(), rgb(COLOURS[i])));
            painter.text(middle - vec2(0.0, r * 0.04), Align2::CENTER_CENTER, title, kit::script((r * 0.2).max(18.0)), colour.gamma_multiply(shows));
            painter.text(middle + vec2(0.0, r * 0.14), Align2::CENTER_CENTER, "CLICK ONE  ·  ESC CLOSES", kit::mono((r * 0.048).clamp(9.0, 11.0)), kit::pal::muted().gamma_multiply(shows));
            // Held since it opened, slid to a key and let go: that one.
            let let_go = ui.input(|i| i.pointer.secondary_released());
            if let_go || all.clicked() {
                picked = over;
                close = picked.is_none() && all.clicked();
            }
            close |= all.secondary_clicked() && over.is_none();
            close |= ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        });
        if let Some(i) = picked {
            (self.waits, self.plays) = (Some(Emote::WHEEL[i]), None);
        }
        if picked.is_some() || close {
            self.open = None;
        }
    }
}

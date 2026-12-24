//! The music player: a strip at the bottom of the window while Spotify or
//! another player is playing or paused on this PC (`services::media`). It only
//! draws and says what was pressed; the shell passes that on.

use std::time::{Duration, Instant};

use banada_ui::{self as kit, space, Icon};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind};

use crate::services::media::{self, Command, Track};

/// The strip's height.
pub const HEIGHT: f32 = 78.0;
/// The cover's side.
const ART: f32 = 52.0;
/// A button's side.
const BUTTON: f32 = 30.0;
/// Between two buttons.
const GAP: f32 = 8.0;
/// The widest the buttons and the progress line get.
const MIDDLE: f32 = 520.0;
/// Room for a time beside the progress line.
const TIME: f32 = 46.0;
/// The volume knob's side, and the room for its number beside it.
const KNOB: f32 = 44.0;
const LEVEL: f32 = 40.0;
/// The least the buttons and the progress line can do with.
const LEAST: f32 = 230.0;
/// "Play in voice", or just "Voice" where that is all there is room for.
const VOICE: [f32; 2] = [108.0, 60.0];
/// "Share Jam" and "Stop Jam".
const JAM: f32 = 84.0;
/// The widest the cover and the names get.
const SIDE: f32 = 330.0;
/// The knob turns over three quarters of a circle, from bottom left.
const TURN_FROM: f32 = 0.75 * std::f32::consts::PI;
const TURN: f32 = 1.5 * std::f32::consts::PI;
/// How often the progress line moves on.
const STEP: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Player {
    /// The cover being shown, by `Art::id`.
    cover: Option<(u64, egui::TextureHandle)>,
    /// Where the progress line is being dragged to (0 to 1).
    dragged: Option<f32>,
    /// Where the volume knob is being turned to (0 to 1).
    turning: Option<f32>,
    /// "Play in voice", if it is offered; the shell sets it before `show`.
    pub voice: Option<VoiceButton>,
    /// It was pressed; the shell takes it.
    pub voice_pressed: bool,
    /// The Jam button, if it is offered: whether a Jam is being shared.
    pub jam: Option<bool>,
    /// What to say about the Jam, where the artist is.
    pub jam_note: Option<&'static str>,
    /// It was pressed; the shell takes it.
    pub jam_pressed: bool,
}

/// How the "Play in voice" button stands.
#[derive(Clone, Copy, Default)]
pub struct VoiceButton {
    /// Waiting for an answer.
    pub busy: bool,
    /// What happened, shown where the artist is.
    pub note: Option<&'static str>,
}

/// Where everything in the strip goes.
struct Places {
    art: Rect,
    words: Rect,
    /// Shuffle, previous, play or pause, next, repeat.
    buttons: [Rect; 5],
    /// The times and the progress line between them.
    progress: Rect,
    knob: Rect,
    /// The volume in figures, where there is room for it.
    level: Option<Rect>,
    /// "Play in voice". It takes the figures' place if both don't fit.
    voice: Option<Rect>,
    /// The Jam button, left of "Play in voice".
    jam: Option<Rect>,
}

fn places(strip: Rect, voice: bool, jam: bool) -> Places {
    let inside = strip.shrink2(vec2(space::L, 0.0));
    let art = Rect::from_min_size(
        pos2(inside.left(), inside.center().y - ART / 2.0),
        vec2(ART, ART),
    );
    // As much room on the left (cover and names) as on the right (volume),
    // so the buttons are in the middle of the strip.
    let side = ((inside.width() - LEAST) / 2.0 - space::M).clamp(ART, SIDE);
    let words = Rect::from_min_size(
        pos2(art.right() + space::M, art.top()),
        vec2((side - ART - space::M).max(0.0), ART),
    );
    let width = (inside.width() - 2.0 * (side + space::M)).clamp(0.0, MIDDLE);
    let x = inside.center().x - width / 2.0;
    let knob = Rect::from_min_size(
        pos2(inside.right() - KNOB, inside.center().y - KNOB / 2.0),
        vec2(KNOB, KNOB),
    );
    let level = (side >= KNOB + space::S + LEVEL).then(|| {
        Rect::from_min_size(
            pos2(knob.left() - space::S - LEVEL, knob.top()),
            vec2(LEVEL, KNOB),
        )
    });
    // Left of the figures, else left of the knob in their place.
    let left = inside.right() - side;
    let slot = |right: f32, w: f32| {
        Rect::from_min_size(
            pos2(right - w, inside.center().y - BUTTON / 2.0),
            vec2(w, BUTTON),
        )
    };
    // Voice against `right`, the Jam button left of it; `None` if they don't fit.
    let fit = |right: f32, wide: f32| {
        let v = voice.then(|| slot(right, wide));
        let j = jam.then(|| slot(v.map_or(right, |v| v.left() - space::S), JAM));
        j.or(v).is_some_and(|b| b.left() >= left).then_some((v, j))
    };
    let beside = level.and_then(|l| fit(l.left() - space::S, VOICE[0]));
    let (level, voice, jam) = match beside {
        Some((v, j)) => (level, v, j),
        None => {
            let under = knob.left() - space::S;
            // Where both can't be had, "Play in voice" stays.
            let alone = || {
                voice
                    .then(|| {
                        VOICE
                            .into_iter()
                            .find(|w| under - w >= left)
                            .map(|w| (Some(slot(under, w)), None))
                    })
                    .flatten()
            };
            match VOICE.into_iter().find_map(|w| fit(under, w)).or_else(alone) {
                Some((v, j)) => (None, v, j),
                None => (level, None, None),
            }
        }
    };
    let row = 5.0 * BUTTON + 4.0 * GAP;
    let first = x + (width - row) / 2.0;
    let buttons = std::array::from_fn(|i| {
        Rect::from_min_size(
            pos2(first + i as f32 * (BUTTON + GAP), strip.top() + 8.0),
            vec2(BUTTON, BUTTON),
        )
    });
    let progress =
        Rect::from_min_size(pos2(x, strip.top() + 8.0 + BUTTON + 8.0), vec2(width, 18.0));
    Places {
        art,
        words,
        buttons,
        progress,
        knob,
        level,
        voice,
        jam,
    }
}

/// "3:07", or "1:02:09".
fn clock(time: Duration) -> String {
    let s = time.as_secs();
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// One button. `on`: it is switched on, shown by the accent and a dot.
fn button(ui: &mut egui::Ui, rect: Rect, icon: Icon, label: &str, enabled: bool, on: bool) -> bool {
    let id = ui
        .scope_id()
        .with(("player", label.split(':').next().unwrap_or(label)));
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let play = matches!(icon, Icon::Play | Icon::Pause);
    let color = if !enabled {
        kit::pal::muted().gamma_multiply(0.4)
    } else if on {
        kit::accent()
    } else if response.hovered() {
        kit::pal::text()
    } else if play {
        kit::accent()
    } else {
        kit::pal::muted()
    };
    let painter = ui.painter();
    // Play is the one that matters here: a ring round it.
    if play {
        let ring = if response.hovered() && enabled {
            color
        } else {
            color.gamma_multiply(0.7)
        };
        if response.hovered() && enabled {
            painter.circle_filled(rect.center(), rect.width() / 2.0, kit::look().hover);
        }
        painter.circle_stroke(rect.center(), rect.width() / 2.0, Stroke::new(1.5, ring));
    }
    kit::paint::icon(
        painter,
        Rect::from_center_size(rect.center(), vec2(18.0, 18.0)),
        icon,
        color,
    );
    if on && enabled {
        painter.circle_filled(pos2(rect.center().x, rect.bottom() - 1.0), 2.0, color);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            0,
            Stroke::new(1.0, kit::accent()),
            StrokeKind::Outside,
        );
    }
    let response = if enabled {
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label)
    } else {
        response.on_hover_text("This player doesn't allow that")
    };
    enabled && response.clicked()
}

/// The outlined "Play in voice".
fn voice_button(ui: &mut egui::Ui, rect: Rect, busy: bool) -> bool {
    let id = ui.scope_id().with("player-voice");
    let response = ui.interact(rect, id, if busy { Sense::hover() } else { Sense::click() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !busy, "Play in voice"));
    let color = if busy {
        kit::pal::muted().gamma_multiply(0.4)
    } else {
        kit::accent()
    };
    let painter = ui.painter();
    if response.hovered() && !busy {
        painter.rect_filled(rect, rect.height() / 2.0, kit::look().hover);
    }
    painter.rect_stroke(
        rect,
        rect.height() / 2.0,
        Stroke::new(1.0, color),
        StrokeKind::Inside,
    );
    let words = if rect.width() >= VOICE[0] {
        "Play in voice"
    } else {
        "Voice"
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        words,
        kit::mono(11.0),
        color,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            0,
            Stroke::new(1.0, kit::accent()),
            StrokeKind::Outside,
        );
    }
    if busy {
        return false;
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(
            "Banada Bot plays this in the Discord voice channel you're in, and your player pauses",
        )
        .clicked()
}

/// "Share Jam", or "Stop Jam" (filled in) while one is shared.
fn jam_button(ui: &mut egui::Ui, rect: Rect, hosting: bool) -> bool {
    let id = ui.scope_id().with("player-jam");
    let response = ui.interact(rect, id, Sense::click());
    let words = if hosting { "Stop Jam" } else { "Share Jam" };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let color = if hosting {
        kit::accent()
    } else {
        kit::pal::muted()
    };
    let painter = ui.painter();
    if response.hovered() || hosting {
        painter.rect_filled(rect, rect.height() / 2.0, kit::look().hover);
    }
    painter.rect_stroke(
        rect,
        rect.height() / 2.0,
        Stroke::new(1.0, color),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        words,
        kit::mono(11.0),
        color,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            0,
            Stroke::new(1.0, kit::accent()),
            StrokeKind::Outside,
        );
    }
    let hover = if hosting {
        "Friends can't join from Banada any more. Your Jam goes on in Spotify."
    } else {
        "In Spotify: Start a Jam, Invite, copy the link. Then press this and friends can join."
    };
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover)
        .clicked()
}

impl Player {
    /// The strip, along the bottom of what is left of the window. Says what
    /// was pressed.
    pub fn show(&mut self, ui: &mut egui::Ui, track: &Track) -> Option<Command> {
        let panel = egui::Panel::bottom("shell-player")
            .exact_size(HEIGHT)
            .resizable(false)
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| self.strip(ui, ui.max_rect(), track));
        let edge = panel.response.rect;
        ui.painter().hline(
            edge.x_range(),
            edge.top(),
            Stroke::new(1.0, kit::accent().gamma_multiply(0.2)),
        );
        panel.inner
    }

    fn strip(&mut self, ui: &mut egui::Ui, strip: Rect, track: &Track) -> Option<Command> {
        let at = places(strip, self.voice.is_some(), self.jam.is_some());
        self.picture(ui, at.art, track);
        self.names(ui, at.words, track);
        let mut pressed = None;
        let can = track.controls;
        let [shuffle, previous, play, next, repeat] = at.buttons;
        let label = if track.shuffle {
            "Shuffle: on"
        } else {
            "Shuffle: off"
        };
        if button(
            ui,
            shuffle,
            Icon::Shuffle,
            label,
            can.shuffle,
            track.shuffle,
        ) {
            pressed = Some(Command::Shuffle(!track.shuffle));
        }
        if button(
            ui,
            previous,
            Icon::Previous,
            "Previous",
            can.previous,
            false,
        ) {
            pressed = Some(Command::Previous);
        }
        let (icon, label) = if track.playing {
            (Icon::Pause, "Pause")
        } else {
            (Icon::Play, "Play")
        };
        if button(ui, play, icon, label, can.play_pause, false) {
            pressed = Some(Command::PlayPause);
        }
        if button(ui, next, Icon::Next, "Next", can.next, false) {
            pressed = Some(Command::Next);
        }
        use crate::services::media::Repeat;
        let (icon, label) = match track.repeat {
            Repeat::Off => (Icon::Repeat, "Repeat: off"),
            Repeat::All => (Icon::Repeat, "Repeat: all"),
            Repeat::One => (Icon::RepeatOne, "Repeat: this song"),
        };
        if button(
            ui,
            repeat,
            icon,
            label,
            can.repeat,
            track.repeat != Repeat::Off,
        ) {
            pressed = Some(Command::Repeat(track.repeat.next()));
        }
        if let (Some(rect), Some(voice)) = (at.voice, self.voice) {
            self.voice_pressed |= voice_button(ui, rect, voice.busy);
        }
        if let (Some(rect), Some(hosting)) = (at.jam, self.jam) {
            self.jam_pressed |= jam_button(ui, rect, hosting);
        }
        let turned = self.volume(ui, at.knob, at.level, track);
        self.progress(ui, at.progress, track).or(turned).or(pressed)
    }

    /// The volume knob: turned by dragging (up or right is louder), with the
    /// wheel, or with the arrow keys.
    fn volume(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        figures: Option<Rect>,
        track: &Track,
    ) -> Option<Command> {
        let enabled = track.volume.is_some();
        let id = ui.scope_id().with("player-volume");
        let response = ui.interact(
            rect,
            id,
            if enabled {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        let was = self.turning.or(track.volume).unwrap_or(0.0);
        let mut turn = 0.0;
        if enabled {
            if response.dragged() {
                let by = response.drag_delta();
                turn += (by.x - by.y) / 150.0;
            }
            if response.clicked() || response.drag_started() {
                response.request_focus();
            }
            if response.hovered() {
                turn += ui.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|e| match e {
                            egui::Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Point,
                                delta,
                                ..
                            } => Some(delta.y / 500.0),
                            egui::Event::MouseWheel { delta, .. } => Some(delta.y * 0.05),
                            _ => None,
                        })
                        .sum::<f32>()
                });
            }
            if response.has_focus() {
                // The arrows turn the knob rather than move on to the next one.
                let filter = egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                };
                ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
                use egui::{Key, Modifiers};
                for (key, by) in [
                    (Key::ArrowUp, 0.05),
                    (Key::ArrowRight, 0.05),
                    (Key::ArrowDown, -0.05),
                    (Key::ArrowLeft, -0.05),
                ] {
                    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                        turn += by;
                    }
                }
            }
        }
        let level = (was + turn).clamp(0.0, 1.0);
        self.turning = response.dragged().then_some(level);

        let color = if !enabled {
            kit::pal::muted().gamma_multiply(0.4)
        } else if response.hovered() || response.dragged() {
            kit::pal::text()
        } else {
            kit::pal::muted()
        };
        let painter = ui.painter();
        let (center, radius) = (rect.center(), rect.width() / 2.0 - 3.0);
        let spot = |turned: f32, r: f32| center + r * egui::Vec2::angled(TURN_FROM + TURN * turned);
        let arc = |to: f32| {
            (0..=32)
                .map(|i| spot(to * i as f32 / 32.0, radius))
                .collect::<Vec<_>>()
        };
        painter.add(egui::Shape::line(
            arc(1.0),
            Stroke::new(3.0, kit::look().track),
        ));
        if enabled && level > 0.0 {
            painter.add(egui::Shape::line(
                arc(level),
                Stroke::new(3.0, kit::accent()),
            ));
        }
        painter.circle_stroke(center, radius - 6.0, Stroke::new(1.5, color));
        painter.line_segment(
            [spot(level, 3.0), spot(level, radius - 6.0)],
            Stroke::new(2.0, color),
        );
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                0,
                Stroke::new(1.0, kit::accent()),
                StrokeKind::Outside,
            );
        }
        let percent = media::percent(level);
        if let (Some(figures), true) = (figures, enabled) {
            painter.text(
                figures.right_center(),
                Align2::RIGHT_CENTER,
                format!("{percent}%"),
                kit::mono(11.0),
                kit::pal::muted(),
            );
        }
        response.widget_info(|| egui::WidgetInfo::slider(enabled, f64::from(percent), "Volume"));
        if enabled {
            response
                .on_hover_cursor(egui::CursorIcon::ResizeVertical)
                .on_hover_text(format!("Volume: {percent}%"));
        } else {
            response.on_hover_text("Banada can't find this player's volume");
        }
        (media::percent(level) != media::percent(was)).then_some(Command::Volume(level))
    }

    fn picture(&mut self, ui: &mut egui::Ui, rect: Rect, track: &Track) {
        match &track.art {
            Some(art) => {
                if self.cover.as_ref().is_none_or(|(id, _)| *id != art.id) {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [art.width, art.height],
                        &art.rgba,
                    );
                    self.cover = Some((
                        art.id,
                        ui.ctx()
                            .load_texture("player-cover", image, egui::TextureOptions::LINEAR),
                    ));
                }
                if let Some((_, texture)) = &self.cover {
                    // Whole, whatever its shape.
                    let size = vec2(art.width as f32, art.height as f32);
                    let size = size * (rect.width() / size.x.max(size.y).max(1.0));
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().image(
                        texture.id(),
                        Rect::from_center_size(rect.center(), size),
                        uv,
                        Color32::WHITE,
                    );
                }
            }
            None => {
                self.cover = None;
                kit::paint::icon(ui.painter(), rect.shrink(14.0), Icon::Note, kit::accent());
            }
        }
        ui.painter().rect_stroke(
            rect,
            0,
            Stroke::new(1.0, kit::accent().gamma_multiply(0.5)),
            StrokeKind::Outside,
        );
    }

    fn names(&self, ui: &mut egui::Ui, rect: Rect, track: &Track) {
        let painter = ui.painter();
        let note = self.jam_note.or_else(|| self.voice.and_then(|v| v.note));
        let under = note.unwrap_or(&track.artist);
        let top = if under.is_empty() {
            rect.center().y - 9.0
        } else {
            rect.top() + 7.0
        };
        kit::paint::text_elided(
            painter,
            pos2(rect.left(), top),
            &track.title,
            kit::text_strong(14.0),
            kit::pal::text(),
            rect.width(),
        );
        if !under.is_empty() {
            let below = pos2(rect.left(), rect.top() + 27.0);
            let color = if note.is_some() {
                kit::accent()
            } else {
                kit::pal::muted()
            };
            kit::paint::text_elided(painter, below, under, kit::text(12.5), color, rect.width());
        }
        // Read out as one line, and in full when a name is cut off.
        let whole = if track.artist.is_empty() {
            track.title.clone()
        } else {
            format!("{} by {}", track.title, track.artist)
        };
        let response = ui.interact(rect, ui.scope_id().with("player-song"), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &whole));
        response.on_hover_text(note.map_or(whole, str::to_owned));
    }

    /// The times and the line between them; pressing or dragging it seeks.
    fn progress(&mut self, ui: &mut egui::Ui, rect: Rect, track: &Track) -> Option<Command> {
        let (Some(time), Some(position)) = (track.time, track.position(Instant::now())) else {
            self.dragged = None;
            return None;
        };
        if track.playing {
            ui.ctx().request_repaint_after(STEP);
        }
        let line = Rect::from_min_max(
            pos2(rect.left() + TIME, rect.top()),
            pos2(rect.right() - TIME, rect.bottom()),
        );
        if line.width() <= 0.0 {
            return None;
        }
        let seek = track.controls.seek;
        let response = ui.interact(
            line,
            ui.scope_id().with("player-progress"),
            if seek {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        let pointed = response
            .interact_pointer_pos()
            .map(|p| ((p.x - line.left()) / line.width()).clamp(0.0, 1.0));
        let mut pressed = None;
        if seek {
            if response.dragged() {
                self.dragged = pointed.or(self.dragged);
            }
            if response.drag_stopped() || response.clicked() {
                if let Some(to) = self.dragged.take().or(pointed) {
                    pressed = Some(Command::Seek(time.length.mul_f32(to)));
                }
            }
        }
        if !response.dragged() {
            self.dragged = None;
        }
        let done = self.dragged.unwrap_or_else(|| {
            (position.as_secs_f64() / time.length.as_secs_f64().max(0.001)) as f32
        });
        let at = self.dragged.map_or(position, |to| time.length.mul_f32(to));
        let painter = ui.painter();
        let y = line.center().y;
        painter.hline(line.x_range(), y, Stroke::new(3.0, kit::look().track));
        let x = line.left() + line.width() * done.clamp(0.0, 1.0);
        painter.hline(line.left()..=x, y, Stroke::new(3.0, kit::accent()));
        if seek {
            response.widget_info(|| {
                egui::WidgetInfo::slider(true, at.as_secs_f64().floor(), "Position in the song")
            });
            if response.hovered() || response.dragged() {
                painter.circle_filled(pos2(x, y), 5.0, kit::accent());
            }
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        painter.text(
            pos2(line.left() - space::S, y),
            Align2::RIGHT_CENTER,
            clock(at),
            kit::mono(11.0),
            kit::pal::muted(),
        );
        painter.text(
            pos2(line.right() + space::S, y),
            Align2::LEFT_CENTER,
            clock(time.length),
            kit::mono(11.0),
            kit::pal::muted(),
        );
        pressed
    }
}

/// A made-up song for pictures (`BANADA_BUDDY_PREVIEW="music"`): `music-paused`,
/// and `music-bare` for a player that allows little and has no cover.
#[cfg(any(debug_assertions, test))]
pub fn sample(words: &str) -> Option<Track> {
    use crate::services::media::{Art, Controls, Repeat, Timeline};
    let has = |word: &str| words.split_whitespace().any(|w| w == word);
    let bare = has("music-bare");
    if !(bare || has("music") || has("music-paused")) {
        return None;
    }
    const SIDE: usize = 64;
    let rgba = (0..SIDE * SIDE)
        .flat_map(|i| {
            let (x, y) = ((i % SIDE) as u8 * 3, (i / SIDE) as u8 * 3);
            [40 + x / 2, 60 + y / 2, 200 - y / 2, 255]
        })
        .collect();
    let all = Controls {
        play_pause: true,
        previous: true,
        next: true,
        shuffle: true,
        repeat: true,
        seek: true,
    };
    Some(Track {
        title: if bare {
            "A video with a very long name that can't possibly fit in the space there is".into()
        } else {
            "Night Drive".into()
        },
        artist: if bare {
            String::new()
        } else {
            "The Floes".into()
        },
        art: (!bare).then(|| {
            std::sync::Arc::new(Art {
                id: 1,
                width: SIDE,
                height: SIDE,
                rgba,
            })
        }),
        playing: !has("music-paused"),
        time: (!bare).then(|| Timeline {
            position: Duration::from_secs(73),
            length: Duration::from_secs(214),
            speed: 1.0,
            at: Instant::now(),
        }),
        controls: if bare {
            Controls {
                play_pause: true,
                ..Controls::default()
            }
        } else {
            all
        },
        shuffle: !bare,
        repeat: Repeat::Off,
        volume: (!bare).then_some(0.6),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_like_a_player() {
        let at = |s| clock(Duration::from_secs(s));
        assert_eq!(
            (at(0), at(187), at(3729)),
            ("0:00".into(), "3:07".into(), "1:02:09".into())
        );
    }

    /// From the smallest window with the sidebar open to a wide one, and
    /// narrower still (zoomed in): nothing leaves the strip or covers anything.
    #[test]
    fn the_jam_button_fits_beside_the_others() {
        // The narrowest window (960 less the sidebar) has room for both.
        for width in [760.0, 900.0, 1200.0, 2400.0] {
            let strip = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, HEIGHT));
            let at = places(strip, true, true);
            let (voice, jam) = (at.voice.unwrap(), at.jam.unwrap());
            let all: Vec<Rect> = [at.art, at.words, at.progress, at.knob, voice, jam]
                .into_iter()
                .chain(at.level)
                .chain(at.buttons)
                .collect();
            for (i, a) in all.iter().enumerate() {
                assert!(strip.contains_rect(*a), "{width}: {a:?}");
                assert!(
                    all[i + 1..].iter().all(|b| !a.shrink(0.5).intersects(*b)),
                    "{width}: {a:?}"
                );
            }
        }
        // Too narrow for both: "Play in voice" stays.
        let tight = places(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(560.0, HEIGHT)),
            true,
            true,
        );
        assert!(tight.voice.is_some() && tight.jam.is_none());
    }

    #[test]
    fn everything_fits_the_strip() {
        for (width, voice) in [560.0, 700.0, 900.0, 1200.0, 2400.0]
            .into_iter()
            .flat_map(|w| [(w, false), (w, true)])
        {
            let strip = Rect::from_min_size(pos2(100.0, 500.0), vec2(width, HEIGHT));
            let at = places(strip, voice, false);
            assert_eq!(at.voice.is_some(), voice, "{width}");
            let all: Vec<Rect> = [at.art, at.words, at.progress, at.knob]
                .into_iter()
                .chain(at.level)
                .chain(at.voice)
                .chain(at.buttons)
                .collect();
            for (i, a) in all.iter().enumerate() {
                assert!(strip.contains_rect(*a), "{width}: {a:?} leaves the strip");
                for b in &all[i + 1..] {
                    assert!(!a.shrink(0.5).intersects(*b), "{width}: {a:?} covers {b:?}");
                }
            }
            // The buttons are in the middle.
            assert!(
                (at.buttons[2].center().x - strip.center().x).abs() < 0.5,
                "{width}: not centered"
            );
        }
    }

    /// Press at `spot` in a window of the smallest size, and say what was asked.
    fn press(track: &Track, spot: impl Fn(&Places) -> egui::Pos2) -> Option<Command> {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut player = Player::default();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(700.0, 660.0));
        let at = spot(&places(
            Rect::from_min_max(pos2(0.0, screen.bottom() - HEIGHT), screen.max),
            false,
            false,
        ));
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut asked = None;
        // Drawn once, then the pointer comes, goes down and up again.
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            vec![],
        ] {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut got = None;
            let mut drawn = ctx.run_ui(input, |ui| got = player.show(ui, track));
            // Nothing draws it here.
            drawn.textures_delta.clear();
            asked = asked.or(got);
        }
        asked
    }

    #[test]
    fn the_buttons_ask_for_what_they_say() {
        let track = sample("music").unwrap();
        let button = |n: usize| move |p: &Places| p.buttons[n].center();
        assert_eq!(press(&track, button(0)), Some(Command::Shuffle(false)));
        assert_eq!(press(&track, button(1)), Some(Command::Previous));
        assert_eq!(press(&track, button(2)), Some(Command::PlayPause));
        assert_eq!(press(&track, button(3)), Some(Command::Next));
        assert_eq!(
            press(&track, button(4)),
            Some(Command::Repeat(crate::services::media::Repeat::All))
        );
        let middle = |p: &Places| p.progress.center();
        let Some(Command::Seek(to)) = press(&track, middle) else {
            panic!("no seek")
        };
        assert!(
            to.abs_diff(Duration::from_secs(107)) < Duration::from_secs(2),
            "{to:?}"
        );
    }

    /// Turns the knob as a player would: a drag, then a notch of the wheel.
    #[test]
    fn the_knob_turns() {
        let turn = |track: &Track, events: &dyn Fn(egui::Pos2) -> Vec<Vec<egui::Event>>| {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let mut player = Player::default();
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 660.0));
            let at = places(
                Rect::from_min_max(pos2(0.0, screen.bottom() - HEIGHT), screen.max),
                false,
                false,
            )
            .knob
            .center();
            let mut asked = None;
            for events in events(at) {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                };
                let mut got = None;
                let mut drawn = ctx.run_ui(input, |ui| got = player.show(ui, track));
                drawn.textures_delta.clear();
                asked = got.or(asked);
            }
            asked
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let drag = |at: egui::Pos2| {
            let up = at - vec2(0.0, 30.0);
            vec![
                vec![],
                vec![egui::Event::PointerMoved(at)],
                vec![button(at, true)],
                vec![egui::Event::PointerMoved(up)],
                vec![button(up, false)],
            ]
        };
        let wheel = |at: egui::Pos2| {
            let notch = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: vec2(0.0, -1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Default::default(),
            };
            vec![
                vec![],
                vec![egui::Event::PointerMoved(at)],
                vec![],
                vec![notch],
            ]
        };
        let track = sample("music").unwrap();
        let Some(Command::Volume(louder)) = turn(&track, &drag) else {
            panic!("the drag did nothing")
        };
        assert!(louder > 0.7, "{louder}");
        let Some(Command::Volume(softer)) = turn(&track, &wheel) else {
            panic!("the wheel did nothing")
        };
        assert!((softer - 0.55).abs() < 0.001, "{softer}");
        let bare = sample("music-bare").unwrap();
        assert_eq!((turn(&bare, &drag), turn(&bare, &wheel)), (None, None));
    }

    #[test]
    fn what_the_player_cant_do_cant_be_pressed() {
        let track = sample("music-bare").unwrap();
        for n in [0, 1, 3, 4] {
            assert_eq!(press(&track, |p| p.buttons[n].center()), None, "button {n}");
        }
        assert_eq!(
            press(&track, |p| p.buttons[2].center()),
            Some(Command::PlayPause)
        );
        assert_eq!(press(&track, |p| p.progress.center()), None);
    }

    /// Presses the strip's buttons against the Spotify this PC is playing, and
    /// puts playback back after. It skips songs, so it only runs when asked:
    /// `cargo test -p client -- --ignored --nocapture --exact shell::player::tests::the_buttons_work_on_what_plays_here`.
    #[test]
    #[ignore = "takes over the player of this PC for a minute"]
    fn the_buttons_work_on_what_plays_here() {
        use crate::services::media::Media;
        let mut media = Media::default();
        media.listen(true, false, || Box::new(|| {}));
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        wait(3000);
        let Some(first) = media.track() else {
            panic!("nothing is loaded")
        };
        // A browser's video can't be shuffled: only a music player is pressed.
        assert!(
            first.controls.shuffle && first.controls.repeat,
            "not a music player: {first:?}"
        );
        let started = Instant::now();
        let was = first.position(started).unwrap_or_default();
        let mut failed: Vec<String> = Vec::new();
        let say = |step: &str, t: &Track| {
            let art = t.art.as_ref().map(|a| (a.width, a.height, a.id % 100_000));
            println!(
                "{step:<14} {} | {} | playing={} at={:?} of={:?} shuffle={} repeat={:?} art={art:?}",
                t.title,
                t.artist,
                t.playing,
                t.position(Instant::now()).map(|p| p.as_secs()),
                t.time.map(|t| t.length.as_secs()),
                t.shuffle,
                t.repeat
            );
        };
        say("start", &first);
        // Press where the strip has it, pass that on as the shell does, and
        // read what the player says once it has had time to answer.
        let click = |media: &mut Media, step: &str, spot: &dyn Fn(&Places) -> egui::Pos2, ms| {
            let track = media.track().expect("the player went away");
            assert!(
                track.controls.shuffle,
                "another player took over: {track:?}"
            );
            let command =
                press(&track, spot).unwrap_or_else(|| panic!("{step}: the button did nothing"));
            media.send(command);
            wait(ms);
            let now = media.track().expect("the player went away");
            say(step, &now);
            now
        };
        let button = |n: usize| move |p: &Places| p.buttons[n].center();
        let mut check = |ok: bool, what: &str| {
            if !ok {
                failed.push(what.to_owned());
            }
        };
        let at = |t: &Track| t.position(Instant::now()).unwrap_or_default().as_secs_f64();

        let a = at(&media.track().unwrap());
        wait(3000);
        check(
            at(&media.track().unwrap()) - a > 2.0,
            "progress doesn't move while playing",
        );

        let paused = click(&mut media, "pause", &button(2), 3500);
        check(!paused.playing, "pause");
        let a = at(&paused);
        wait(2500);
        check(
            (at(&media.track().unwrap()) - a).abs() < 0.5,
            "progress moves while paused",
        );
        check(click(&mut media, "play", &button(2), 3500).playing, "play");

        let middle = |p: &Places| p.progress.center();
        let sought = click(&mut media, "seek middle", &middle, 3500);
        let half = sought.time.map_or(0.0, |t| t.length.as_secs_f64() / 2.0);
        check((at(&sought) - half - 3.5).abs() < 5.0, "seek");

        let next = click(&mut media, "next", &button(3), 2500);
        check(next.title != first.title, "next: the same title");
        check(
            next.art.as_ref().map(|a| a.id) != first.art.as_ref().map(|a| a.id),
            "next: the same cover",
        );
        let mut back = click(&mut media, "previous", &button(1), 2500);
        if back.title == next.title {
            back = click(&mut media, "previous again", &button(1), 2500);
        }
        check(back.title == first.title, "previous");
        // Spotify has handed out one cover as different bytes: no ids compared.
        check(back.art.is_some(), "previous: no cover");

        check(
            click(&mut media, "shuffle", &button(0), 3000).shuffle != first.shuffle,
            "shuffle",
        );
        check(
            click(&mut media, "shuffle back", &button(0), 3000).shuffle == first.shuffle,
            "shuffle back",
        );

        let mut mode = first.repeat;
        for _ in 0..3 {
            mode = mode.next();
            let got = click(&mut media, "repeat", &button(4), 3000).repeat;
            check(got == mode, &format!("repeat {mode:?}, got {got:?}"));
        }

        // Put it back: the same song, as far on as it would be by now.
        let now = media.track().expect("the player went away");
        // Not past its end: that would only skip on to another song.
        let due = was + started.elapsed();
        let still_on = now
            .time
            .is_some_and(|t| due + Duration::from_secs(5) < t.length);
        if now.title == first.title && still_on {
            media.send(Command::Seek(due));
        }
        wait(1000);
        if now.playing != first.playing {
            media.send(Command::PlayPause);
        }
        if now.shuffle != first.shuffle {
            media.send(Command::Shuffle(first.shuffle));
        }
        if now.repeat != first.repeat {
            media.send(Command::Repeat(first.repeat));
        }
        wait(3500);
        say("restored", &media.track().expect("the player went away"));
        assert!(failed.is_empty(), "{failed:?}");
    }
}

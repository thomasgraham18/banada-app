//! Zoom, as in Discord or a browser: Ctrl and + or - make everything bigger or
//! smaller, Ctrl and 0 puts it back. Each app keeps the chosen [`Zoom`] in its
//! settings and calls [`update`] at the start of every frame.
//!
//! A window only has room for so much: the zoom in use never leaves less than
//! [`ROOM`] to lay a page out in. The choice is kept, so the same window made
//! bigger shows it in full.

use eframe::egui::{self, vec2, Align2, Key, Modifiers, RichText, Vec2};
use serde::{Deserialize, Serialize};

use crate::{card_frame, look, mono_bold, TITLE_BAR_HEIGHT};

/// The sizes to choose from, in percent.
const STEPS: [u16; 7] = [80, 90, 100, 110, 125, 150, 175];
/// The least room a page is laid out in, in points.
pub const ROOM: Vec2 = vec2(720.0, 500.0);
/// The room for a page that takes the whole window and doesn't scroll (the
/// first meeting, a Wrapped card). They are drawn to fit Banada's smallest
/// window, so zoom never leaves them less than that.
pub const WHOLE_WINDOW: Vec2 = vec2(960.0, 660.0);
/// Narrower than this (in points), a sidebar folds down to its icons by
/// itself. The smallest window at 100 % is wider.
pub const NARROW: f32 = 900.0;
/// How long the new size is shown after it changes, in seconds.
const SHOWN: f64 = 1.5;

/// The chosen size, in percent.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Zoom(u16);

impl Default for Zoom {
    fn default() -> Self {
        Zoom(100)
    }
}

impl Zoom {
    pub fn percent(self) -> u16 {
        self.0
    }

    fn factor(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    /// The next size up, or this one at the top.
    pub fn bigger(self) -> Zoom {
        Zoom(STEPS.into_iter().find(|&s| s > self.0).unwrap_or(STEPS[STEPS.len() - 1]))
    }

    /// The next size down, or this one at the bottom.
    pub fn smaller(self) -> Zoom {
        Zoom(STEPS.into_iter().rev().find(|&s| s < self.0).unwrap_or(STEPS[0]))
    }

    /// The factor to use in a window `size` points big at 100 %, leaving
    /// `room` for the page.
    fn fit(self, size: Vec2, room: Vec2) -> f32 {
        let most = (size.x / room.x).min(size.y / room.y).max(1.0);
        self.factor().clamp(f32::from(STEPS[0]) / 100.0, f32::from(STEPS[STEPS.len() - 1]) / 100.0).min(most)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Bigger,
    Smaller,
    Reset,
}

/// What `change` makes of `chosen`, where `shown` is the factor in use now.
/// In a window too small for the choice, bigger does nothing and smaller
/// starts from what is shown, so every press that counts can be seen.
fn changed(chosen: Zoom, change: Change, shown: f32) -> Zoom {
    let held_back = shown + 0.005 < chosen.factor();
    match change {
        Change::Reset => Zoom::default(),
        Change::Bigger if held_back => chosen,
        Change::Bigger => chosen.bigger(),
        Change::Smaller if held_back => Zoom((shown * 100.0).round() as u16).smaller(),
        Change::Smaller => chosen.smaller(),
    }
}

fn pressed(ctx: &egui::Context) -> Option<Change> {
    ctx.input_mut(|i| {
        let mut key = |key| i.consume_key(Modifiers::COMMAND, key);
        if key(Key::Num0) {
            Some(Change::Reset)
        } else if key(Key::Plus) | key(Key::Equals) {
            Some(Change::Bigger)
        } else if key(Key::Minus) {
            Some(Change::Smaller)
        } else {
            None
        }
    })
}

/// Call at the start of each frame with the size kept in the settings: takes
/// the keys, sizes the window's contents and shows the new size for a moment.
/// `room` is what the page needs: [`ROOM`] unless it is a fixed one.
/// Returns the new choice when a key changed it, to be saved.
pub fn update(ctx: &egui::Context, chosen: Zoom, room: Vec2) -> Option<Zoom> {
    let now = ctx.zoom_factor();
    let size = ctx.content_rect().size() * now;
    // Minimized or not laid out yet: leave it be.
    if size.x < 100.0 || size.y < 100.0 {
        return None;
    }
    let key = pressed(ctx);
    let new = key.map_or(chosen, |change| changed(chosen, change, chosen.fit(size, room)));
    let factor = new.fit(size, room);
    if (factor - now).abs() > 0.005 {
        ctx.set_zoom_factor(factor);
    }

    let note = egui::Id::unique("zoom-note");
    let time = ctx.input(|i| i.time);
    // Also when the same size is chosen again, from the settings or a key.
    let last: Option<(Zoom, f64)> = ctx.data(|d| d.get_temp(note));
    let at = match last {
        _ if key.is_some() => time,
        Some((size, _)) if size != new => time,
        Some((_, at)) => at,
        // The first frame says nothing.
        None => f64::MIN,
    };
    ctx.data_mut(|d| d.insert_temp(note, (new, at)));
    if time - at < SHOWN {
        show_note(ctx, new, factor);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(SHOWN - (time - at)));
    }
    (new != chosen).then_some(new)
}

fn show_note(ctx: &egui::Context, chosen: Zoom, factor: f32) {
    let shown = (factor * 100.0).round() as u16;
    let words = if shown + 1 < chosen.percent() {
        format!("Zoom {shown}%: as big as this window fits")
    } else {
        format!("Zoom {}%", chosen.percent())
    };
    egui::Area::new(egui::Id::unique("zoom-note-area"))
        .anchor(Align2::CENTER_TOP, vec2(0.0, TITLE_BAR_HEIGHT + 12.0))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
            card_frame().fill(look().ground).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(words).font(mono_bold(13.0)).color(crate::pal::text())).extend());
            });
        });
}

/// "-  100%  +" for a settings page. Returns the new choice.
pub fn picker(ui: &mut egui::Ui, chosen: Zoom) -> Option<Zoom> {
    let shown = ui.ctx().zoom_factor();
    let mut change = None;
    ui.horizontal(|ui| {
        if crate::small_button(ui, "Smaller", chosen.smaller() != chosen) {
            change = Some(Change::Smaller);
        }
        ui.label(RichText::new(format!("{}%", chosen.percent())).font(mono_bold(13.0)).color(crate::pal::text()));
        if crate::small_button(ui, "Bigger", chosen.bigger() != chosen) {
            change = Some(Change::Bigger);
        }
        if chosen != Zoom::default() && crate::small_button(ui, "Reset", true) {
            change = Some(Change::Reset);
        }
    });
    change.map(|change| changed(chosen, change, shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_stop_at_both_ends() {
        assert_eq!(Zoom::default().bigger(), Zoom(110));
        assert_eq!(Zoom::default().smaller(), Zoom(90));
        assert_eq!(Zoom(175).bigger(), Zoom(175));
        assert_eq!(Zoom(80).smaller(), Zoom(80));
        // A value from a hand-edited file finds its way back onto the steps.
        assert_eq!(Zoom(137).bigger(), Zoom(150));
        assert_eq!(Zoom(137).smaller(), Zoom(125));
    }

    #[test]
    fn a_page_always_has_room() {
        let usual = vec2(1280.0, 800.0);
        assert_eq!(Zoom(150).fit(usual, ROOM), 1.5);
        assert_eq!(Zoom(175).fit(usual, ROOM), 1.6);
        // The smallest window: 500 points of height are left.
        assert_eq!(Zoom(175).fit(vec2(960.0, 660.0), ROOM), 1.32);
        // Never made smaller than 100 % for lack of room, and never wild.
        assert_eq!(Zoom(125).fit(vec2(600.0, 400.0), ROOM), 1.0);
        assert_eq!(Zoom(0).fit(usual, ROOM), 0.8);
        assert_eq!(Zoom(u16::MAX).fit(vec2(9000.0, 9000.0), ROOM), 1.75);
        // A fixed page hardly zooms in the smallest window.
        assert_eq!(Zoom(150).fit(vec2(960.0, 660.0), WHOLE_WINDOW), 1.0);
    }

    #[test]
    fn every_press_that_counts_can_be_seen() {
        // In a window that only fits 132 %, the choice of 175 % is kept.
        assert_eq!(changed(Zoom(175), Change::Bigger, 1.32), Zoom(175));
        assert_eq!(changed(Zoom(175), Change::Smaller, 1.32), Zoom(125));
        assert_eq!(changed(Zoom(125), Change::Bigger, 1.25), Zoom(150));
        assert_eq!(changed(Zoom(150), Change::Reset, 1.32), Zoom(100));
    }
}

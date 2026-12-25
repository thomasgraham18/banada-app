//! The keyboard tap on Banada's buttons. The recordings may not lie in the
//! public repo, so `build.rs` packs them from the release PC's sounds folder; a
//! build without it is silent. No button asks for the sound: egui says at the
//! end of a frame what was clicked, and `heard` listens for that.

use std::{cell::RefCell, sync::Arc};

use eframe::egui::{self, output::OutputEvent, Role};

use super::{
    brick_sounds,
    card_sounds::{self, decode, level},
    sound::{Player, Song},
};

include!(concat!(env!("OUT_DIR"), "/clicks.rs"));

/// Whether this build has the sound at all.
pub const HAVE: bool = !CLICKS.is_empty();

/// Quieter than a card at the same notch.
const SOFT: f32 = 0.5;
/// Taps that may ring at the same time.
const VOICES: usize = 3;
/// A card or chip due this soon after a click is that click's sound.
const THEIRS: f64 = 0.15;

/// Text fields, sliders and labels are not buttons.
fn taps(event: &OutputEvent) -> bool {
    let (OutputEvent::Clicked(what) | OutputEvent::DoubleClicked(what) | OutputEvent::TripleClicked(what)) = event else {
        return false;
    };
    matches!(what.role, Role::Button | Role::CheckBox | Role::Switch | Role::RadioButton | Role::ComboBox | Role::Link)
}

#[derive(Default)]
struct Taps {
    players: Vec<Player>,
    next: usize,
    /// The takes, decoded at the notch they were last asked for.
    made: Option<(u8, Vec<Arc<Song>>)>,
}

impl Taps {
    fn play(&mut self, notch: u8) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
        }
        if self.players.is_empty() {
            return;
        }
        if self.made.as_ref().is_none_or(|m| m.0 != notch) {
            let gain = level(notch) * SOFT;
            let takes = CLICKS.iter().filter_map(|bytes| decode(bytes)).map(|mut song| {
                song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
                Arc::new(song)
            });
            self.made = Some((notch, takes.collect()));
        }
        let Some((_, takes)) = self.made.as_ref().filter(|m| !m.1.is_empty()) else { return };
        self.next = self.next.wrapping_add(1);
        let player = self.next % self.players.len();
        self.players[player].play(&takes[self.next % takes.len()], 0.0);
    }
}

thread_local! {
    static PLAYING: RefCell<Taps> = RefCell::default();
}

/// After a frame is drawn: tap if a button was clicked in it (`None`: switched
/// off). Cards and chips keep their own sound.
pub fn heard(ctx: &egui::Context, notch: Option<u8>) {
    let Some(notch) = notch.filter(|_| HAVE) else { return };
    let clicked = ctx.output(|o| o.events.iter().any(taps));
    if clicked && !brick_sounds::cube_heard() && !card_sounds::due_by(ctx.input(|i| i.time) + THEIRS) {
        PLAYING.with_borrow_mut(|t| t.play(notch));
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::WidgetInfo;

    use super::*;

    #[test]
    fn buttons_tap_and_the_rest_does_not() {
        let clicked = |role| OutputEvent::Clicked(WidgetInfo::labeled(role, true, "x"));
        assert!(taps(&clicked(Role::Button)) && taps(&clicked(Role::Switch)));
        assert!(!taps(&clicked(Role::TextInput)) && !taps(&clicked(Role::Label)));
        assert!(!taps(&OutputEvent::FocusGained(WidgetInfo::labeled(Role::Button, true, "x"))));
    }

    #[test]
    fn every_take_is_a_short_sound() {
        for take in CLICKS {
            let song = decode(take).expect("an ogg file");
            assert!(song.seconds() > 0.02 && song.seconds() < 0.5, "{}", song.seconds());
        }
    }
}

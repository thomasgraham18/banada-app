//! The Minecraft page's island: a block broken out, put down or picked. Made
//! by us from code. Takes are used in turn.

use std::{cell::RefCell, sync::Arc};

use banada_ui::island::{Heard, Kind};
use eframe::egui;

use super::{
    card_sounds::{decode, level},
    sound::{Player, Song},
};

macro_rules! takes {
    ($name:literal) => {
        [
            &include_bytes!(concat!("../../../assets/sounds/island/", $name, "-1.ogg"))[..],
            &include_bytes!(concat!("../../../assets/sounds/island/", $name, "-2.ogg"))[..],
            &include_bytes!(concat!("../../../assets/sounds/island/", $name, "-3.ogg"))[..],
        ]
    };
}

/// Sounds that may ring at the same time.
const VOICES: usize = 4;
/// A sound this late is not played any more (the page was left).
const STALE: f64 = 0.35;

/// The three takes of a sound.
fn takes(heard: Heard) -> [&'static [u8]; 3] {
    match (heard.dug, heard.kind) {
        (true, Kind::Ice | Kind::Stone | Kind::Lamp) => takes!("dig-hard"),
        (true, Kind::Snow | Kind::Earth | Kind::Wood) => takes!("dig-soft"),
        (false, Kind::Snow) => takes!("put-snow"),
        (false, Kind::Earth) => takes!("put-earth"),
        (false, Kind::Stone) => takes!("put-stone"),
        (false, Kind::Wood) => takes!("put-wood"),
        (false, Kind::Ice) => takes!("put-ice"),
        (false, Kind::Lamp) => takes!("put-lamp"),
    }
}

/// Breaking is quieter than putting down.
fn loudness(heard: Heard) -> f32 {
    if heard.dug { 0.5 } else { 0.75 }
}

#[derive(Default)]
struct Voices {
    /// What waits, with egui's time it is due.
    asked: Vec<(Heard, f64)>,
    players: Vec<Player>,
    next: usize,
}

impl Voices {
    fn play(&mut self, heard: Heard, notch: u8) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
        }
        if self.players.is_empty() {
            return;
        }
        self.next = self.next.wrapping_add(1);
        let Some(mut song): Option<Song> = decode(takes(heard)[self.next % 3]) else { return };
        let gain = level(notch) * loudness(heard);
        song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
        let player = self.next % self.players.len();
        self.players[player].play(&Arc::new(song), 0.0);
    }

    /// Takes out what is due at `now`, and says when the next one is.
    fn due(&mut self, now: f64) -> (Vec<Heard>, Option<f64>) {
        let due = self.asked.iter().filter(|a| a.1 <= now && now - a.1 < STALE).map(|a| a.0).collect();
        self.asked.retain(|a| a.1 > now);
        (due, self.asked.iter().map(|a| a.1).reduce(f64::min))
    }
}

thread_local! {
    // The UI thread's alone: the page is drawn and ticked there.
    static VOICES_NOW: RefCell<Voices> = RefCell::default();
}

/// Something is heard, `heard.after` seconds after `now` (egui's time).
pub fn play(heard: Heard, now: f64) {
    VOICES_NOW.with_borrow_mut(|v| v.asked.push((heard, now + heard.after)));
}

/// Every frame: play what is due at `notch` (`None`: switched off).
pub fn tick(ctx: &egui::Context, notch: Option<u8>) {
    let now = ctx.input(|i| i.time);
    let next = VOICES_NOW.with_borrow_mut(|v| {
        let (due, next) = v.due(now);
        if let Some(notch) = notch {
            due.into_iter().for_each(|heard| v.play(heard, notch));
        }
        next
    });
    if let Some(next) = next {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((next - now).max(0.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_take_is_a_short_sound() {
        for kind in [Kind::Snow, Kind::Earth, Kind::Ice, Kind::Stone, Kind::Wood, Kind::Lamp] {
            for dug in [false, true] {
                for take in takes(Heard { dug, kind, after: 0.0 }) {
                    let song = decode(take).expect("an ogg file");
                    assert!(song.seconds() > 0.02 && song.seconds() < 1.0, "{kind:?}: {}", song.seconds());
                }
            }
        }
    }

    #[test]
    fn a_block_is_heard_when_it_lands() {
        let mut voices = Voices::default();
        let heard = Heard { dug: false, kind: Kind::Wood, after: 0.11 };
        voices.asked.push((heard, 1.11));
        assert_eq!(voices.due(1.0), (Vec::new(), Some(1.11)));
        assert_eq!(voices.due(1.12), (vec![heard], None));
    }
}

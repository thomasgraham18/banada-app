//! Brick by Brick's sounds: Plinko's thock, soft notes and thump, so that a tap
//! can climb as the cube comes apart. A sound is made (`synth`) the first time
//! it is heard, and kept.

use std::{cell::RefCell, sync::Arc};

use eframe::egui;

use super::{
    card_sounds::level,
    sound::{Player, Song},
};

pub mod music;
mod synth;

use synth::{Way, RATE};

/// What is heard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// The cube is tapped, this many bricks into it.
    Tap(u8),
    /// A block of the arch is pressed, counted from the left.
    Spot(u8),
    /// The ice, or a brick that is taken hold of.
    Knock,
    /// Bricks meet, this hard (metres a second).
    Clack(f32),
    /// A brick is picked up.
    Lift,
    /// A brick is hit in the air, this many times running.
    Toss(u8),
    /// Something that can't be had yet.
    No,
    /// The cube bursts.
    Burst,
    /// The new cube lands.
    Slam,
    /// A landmark stands.
    Build,
    /// A kind of crew doubles, or a tool is bought.
    Double,
    /// Mr. Walrus signs a page.
    Page,
    /// Spring: the ice drips.
    Drip(u8),
    /// A friend is waved at.
    Hello,
}

/// Sounds that may ring at the same time.
const VOICES: usize = 10;
/// Bricks that meet closer together than this are heard as one, in seconds.
const APART: f64 = 0.028;
/// A row of bricks goes over at once: more than this a frame is only noise.
const MOST: usize = 5;
/// How many ways a clack differs in loudness, and each sound has takes.
const LOUD: u8 = 5;
const TAKES: u8 = 4;
/// Taps closer together than this are softer, so fast clicking stays easy.
const QUICK: f64 = 0.16;
/// Taps closer together than this don't sing.
const SUNG: f64 = 0.06;
/// The notch level the sounds were approved at.
const USUAL: f32 = 0.45;

/// A cue as it is kept: what it is, which of its kind, and which way.
type Key = (u8, u8, u8, u8);

/// What `cue` is kept as. `turn` picks between takes that are alike.
fn key(cue: Cue, turn: usize, way: Way) -> Key {
    let take = (turn % usize::from(TAKES)) as u8;
    let (kind, step) = match cue {
        Cue::Tap(n) => (0, n.min(24)),
        Cue::Spot(i) => (1, i.min(12)),
        Cue::Knock => (2, 0),
        Cue::Clack(hit) => (3, ((hit / 9.0).clamp(0.0, 1.0) * f32::from(LOUD)).ceil() as u8),
        Cue::Lift => (4, 0),
        Cue::Toss(n) => (5, n.min(14)),
        Cue::No => (6, 0),
        Cue::Burst => (7, 0),
        Cue::Slam => (8, 0),
        Cue::Build => (9, 0),
        Cue::Double => (10, 0),
        Cue::Page => (11, 0),
        Cue::Drip(i) => (12, i % 6),
        Cue::Hello => (13, 0),
    };
    // The big moments have one take: they are rare and long to make.
    let take = if matches!(kind, 7 | 8 | 9 | 11) { 0 } else { take };
    (kind, step, take, way.chord * 4 + u8::from(way.quick) * 2 + u8::from(way.sings))
}

#[derive(Default)]
struct Voices {
    asked: Vec<Cue>,
    players: Vec<Player>,
    next: usize,
    clacked: f64,
    tapped: Option<f64>,
    sung: Option<f64>,
    /// The notch the kept sounds were made at.
    notch: u8,
    made: Vec<(Key, Arc<Song>)>,
}

impl Voices {
    /// What `cue` sounds like `now`.
    fn song(&mut self, cue: Cue, now: f64) -> Arc<Song> {
        let mut way = Way::default();
        if matches!(cue, Cue::Tap(_)) {
            way.quick = self.tapped.is_some_and(|t| now - t < QUICK);
            way.sings = self.sung.is_none_or(|t| now - t > SUNG);
            self.tapped = Some(now);
            if way.sings {
                self.sung = Some(now);
            }
        }
        // What a brick sings is in tune with the music, where it plays.
        if matches!(cue, Cue::Tap(_) | Cue::Spot(_) | Cue::Toss(_)) {
            way.chord = music::chord();
        }
        self.next = self.next.wrapping_add(1);
        let key = key(cue, self.next, way);
        if let Some(m) = self.made.iter().find(|m| m.0 == key) {
            return m.1.clone();
        }
        let pcm = synth::make(cue, key.1, key.2, way, level(self.notch) / USUAL);
        let song = Arc::new(Song { pcm, rate: RATE, channels: 1 });
        self.made.push((key, song.clone()));
        song
    }

    fn play(&mut self, cue: Cue, now: f64) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
        }
        if self.players.is_empty() {
            return;
        }
        let song = self.song(cue, now);
        let player = self.next % self.players.len();
        self.players[player].play(&song, 0.0);
    }
}

thread_local! {
    // The UI thread's alone: the page is drawn and ticked there.
    static VOICES_NOW: RefCell<Voices> = RefCell::default();
}

/// Something is heard now.
pub fn play(cue: Cue) {
    if matches!(cue, Cue::Build) {
        super::table_music::built();
    }
    VOICES_NOW.with_borrow_mut(|v| {
        if v.asked.len() < MOST || !matches!(cue, Cue::Clack(_)) {
            v.asked.push(cue);
        }
    });
}

/// Whether the page has a sound of its own waiting, so that a button's tap
/// keeps quiet: the cube is one to screen readers.
pub fn cube_heard() -> bool {
    VOICES_NOW.with_borrow(|v| v.asked.iter().any(|c| matches!(c, Cue::Tap(_) | Cue::Burst)))
}

/// Every frame: play what was asked for at `notch` (`None`: switched off).
pub fn tick(ctx: &egui::Context, notch: Option<u8>) {
    let now = ctx.input(|i| i.time);
    VOICES_NOW.with_borrow_mut(|v| {
        let asked = std::mem::take(&mut v.asked);
        let Some(notch) = notch else { return };
        if v.notch != notch {
            (v.notch, v.made) = (notch, Vec::new());
        }
        for cue in asked {
            if matches!(cue, Cue::Clack(_)) {
                if now - v.clacked < APART {
                    continue;
                }
                v.clacked = now;
            }
            v.play(cue, now);
        }
    });
}

#[cfg(test)]
mod tests;

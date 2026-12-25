//! Brick by Brick's sounds, made here from a few notes, a little noise and the
//! tables' chips played slower, so that a tap can climb as the cube comes
//! apart. A sound is made the first time it is heard, and kept.

use std::{cell::RefCell, f32::consts::TAU, sync::Arc};

use eframe::egui;

use super::{
    card_sounds::{decode, level},
    sound::{Player, Song},
};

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

const RATE: u32 = 44_100;
/// All of it together, against a card at the same notch.
const SOFT: f32 = 0.8;
/// Sounds that may ring at the same time.
const VOICES: usize = 10;
/// Bricks that meet closer together than this are heard as one, in seconds.
const APART: f64 = 0.028;
/// A row of bricks goes over at once: more than this a frame is only noise.
const MOST: usize = 5;
/// How many ways a clack differs in loudness, and in pitch.
const LOUD: u8 = 5;
const TAKES: u8 = 4;

const CHIPS: [&[u8]; 4] = [
    include_bytes!("../../../assets/sounds/cards/chip-lay-1.ogg"),
    include_bytes!("../../../assets/sounds/cards/chip-lay-2.ogg"),
    include_bytes!("../../../assets/sounds/cards/chip-lay-3.ogg"),
    include_bytes!("../../../assets/sounds/cards/chips-collide-1.ogg"),
];

/// A cue as it is kept: what it is, and which of its kind.
type Key = (u8, u8, u8);

/// A pentatonic scale from `base`, so that no two notes ever clash.
fn hz(step: u8, base: f32) -> f32 {
    const SCALE: [f32; 5] = [0.0, 2.0, 4.0, 7.0, 9.0];
    base * 2f32.powf((SCALE[usize::from(step % 5)] + 12.0 * f32::from(step / 5)) / 12.0)
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Triangle,
}

/// A sound being put together.
#[derive(Default)]
struct Mix(Vec<f32>);

impl Mix {
    /// The samples from `at` for `long` seconds.
    fn room(&mut self, at: f32, long: f32) -> &mut [f32] {
        let from = (at * RATE as f32) as usize;
        let to = from + (long * RATE as f32) as usize;
        if self.0.len() < to {
            self.0.resize(to, 0.0);
        }
        &mut self.0[from..to]
    }

    /// A note that rings out over `long` seconds, sliding from `f` to `to`.
    fn note(&mut self, wave: Wave, (f, to): (f32, f32), loud: f32, long: f32, at: f32) {
        let mut turn = 0.0f32;
        for (i, out) in self.room(at, long).iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            turn = (turn + f * (to / f).powf(t / long) / RATE as f32).fract();
            let shape = match wave {
                Wave::Sine => (turn * TAU).sin(),
                Wave::Triangle => 1.0 - 4.0 * (turn - 0.5).abs(),
            };
            *out += shape * fade(t, long, loud);
        }
    }

    fn ring(&mut self, wave: Wave, f: f32, loud: f32, long: f32, at: f32) {
        self.note(wave, (f, f), loud, long, at);
    }

    /// A breath of noise round `f`; `q`: how narrow.
    fn hiss(&mut self, f: f32, q: f32, loud: f32, long: f32, at: f32) {
        let turn = TAU * f / RATE as f32;
        let alpha = turn.sin() / (2.0 * q);
        let (a0, a1, a2) = (1.0 + alpha, -2.0 * turn.cos(), 1.0 - alpha);
        let (mut x, mut y) = ([0.0f32; 2], [0.0f32; 2]);
        let mut seed = 0x9e37_79b9_u32 ^ f as u32;
        for (i, out) in self.room(at, long).iter_mut().enumerate() {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let now = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let heard = (alpha * now - alpha * x[1] - a1 * y[0] - a2 * y[1]) / a0;
            (x, y) = ([now, x[0]], [heard, y[0]]);
            *out += heard * fade(i as f32 / RATE as f32, long, loud);
        }
    }

    /// One of the tables' chips, `pace` times as fast: slower is heavier.
    fn chip(&mut self, which: usize, loud: f32, pace: f32) {
        let Some(song) = CHIPS.get(which).and_then(|bytes| decode(bytes)) else { return };
        let channels = usize::from(song.channels.max(1));
        let step = pace * song.rate as f32 / RATE as f32;
        let frames = song.pcm.len() / channels;
        let long = frames as f32 / step / RATE as f32;
        for (i, out) in self.room(0.0, long).iter_mut().enumerate() {
            let at = i as f32 * step;
            let frame = |n: usize| song.pcm.get(n.min(frames - 1) * channels).map_or(0.0, |s| f32::from(*s) / 32_768.0);
            let (a, b) = (frame(at as usize), frame(at as usize + 1));
            *out += (a + (b - a) * at.fract()) * loud;
        }
    }

    fn slam(&mut self) {
        self.note(Wave::Sine, (80.0, 34.0), 0.6, 0.28, 0.0);
        self.hiss(420.0, 0.5, 0.3, 0.16, 0.0);
    }

    /// Notes one after another.
    fn run(&mut self, wave: Wave, steps: &[u8], base: f32, loud: f32, long: f32, (from, apart): (f32, f32)) {
        for (i, &step) in steps.iter().enumerate() {
            self.ring(wave, hz(step, base), loud, long, from + i as f32 * apart);
        }
    }

    /// Loud moments are rounded off instead of cut.
    fn done(self, gain: f32) -> Song {
        let pcm = self.0.into_iter().map(|s| (s.tanh() * gain * f32::from(i16::MAX)) as i16).collect();
        Song { pcm, rate: RATE, channels: 1 }
    }
}

/// How loud a sound of `long` seconds is `t` seconds in: up at once, then out.
fn fade(t: f32, long: f32, loud: f32) -> f32 {
    const RISE: f32 = 0.004;
    if t < RISE {
        return loud * t / RISE;
    }
    loud * (0.0001 / loud.max(0.0002)).powf((t - RISE) / (long - RISE))
}

/// What `cue` is kept as. `turn` picks between takes that are alike.
fn key(cue: Cue, turn: usize) -> Key {
    let take = (turn % usize::from(TAKES)) as u8;
    match cue {
        Cue::Tap(n) => (0, n.min(24), 0),
        Cue::Spot(i) => (1, i.min(12), 0),
        Cue::Knock => (2, 0, 0),
        Cue::Clack(hit) => (3, ((hit / 9.0).clamp(0.0, 1.0) * f32::from(LOUD)).ceil() as u8, take),
        Cue::Lift => (4, 0, 0),
        Cue::Toss(n) => (5, n.min(14), 0),
        Cue::No => (6, 0, 0),
        Cue::Burst => (7, 0, 0),
        Cue::Slam => (8, 0, 0),
        Cue::Build => (9, 0, 0),
        Cue::Double => (10, 0, 0),
        Cue::Page => (11, 0, 0),
        Cue::Drip(i) => (12, i % 6, 0),
        Cue::Hello => (13, 0, 0),
    }
}

fn make(cue: Cue, (_, step, take): Key) -> Mix {
    use Wave::{Sine, Triangle};
    let mut m = Mix::default();
    match cue {
        // A wooden, icy tock.
        Cue::Tap(_) => {
            let f = hz(step, 196.0);
            m.ring(Triangle, f, 0.3, 0.16, 0.0);
            m.ring(Sine, f * 2.76, 0.08, 0.05, 0.0);
            m.note(Sine, (120.0, 62.0), 0.32, 0.07, 0.0);
            m.hiss(2_600.0, 0.8, 0.22, 0.035, 0.0);
        }
        Cue::Spot(_) => {
            m.ring(Sine, hz(step + 5, 220.0), 0.22, 0.5, 0.0);
            m.ring(Sine, hz(step + 5, 440.0), 0.06, 0.35, 0.0);
        }
        Cue::Knock => {
            m.note(Sine, (162.0, 90.0), 0.2, 0.08, 0.0);
            m.hiss(1_500.0, 0.8, 0.1, 0.03, 0.0);
        }
        Cue::Clack(_) => {
            let hard = f32::from(step) / f32::from(LOUD);
            m.chip(usize::from(take), 0.1 + 0.5 * hard, 0.62 + 0.06 * f32::from(take));
            if hard > 0.35 {
                m.note(Sine, (170.0 + 20.0 * f32::from(take), 110.0), 0.13 * hard, 0.07, 0.0);
            }
        }
        Cue::Lift => {
            m.chip(1, 0.35, 1.05);
            m.note(Sine, (330.0, 420.0), 0.08, 0.08, 0.0);
        }
        Cue::Toss(_) => {
            m.ring(Triangle, hz(step, 262.0), 0.2, 0.16, 0.0);
            m.note(Sine, (110.0, 70.0), 0.24, 0.06, 0.0);
        }
        Cue::No => m.note(Sine, (150.0, 120.0), 0.16, 0.09, 0.0),
        Cue::Burst => {
            m.note(Sine, (90.0, 38.0), 0.6, 0.5, 0.0);
            m.hiss(900.0, 0.4, 0.5, 0.4, 0.0);
            m.hiss(5_200.0, 0.6, 0.25, 0.7, 0.02);
            m.run(Triangle, &[3, 5, 7, 10, 12], 220.0, 0.13, 0.9, (0.05, 0.045));
        }
        Cue::Slam => m.slam(),
        Cue::Build => {
            m.slam();
            m.run(Sine, &[5, 7, 8, 10], 220.0, 0.14, 0.8, (0.1, 0.08));
        }
        Cue::Double => m.run(Triangle, &[5, 6, 7, 8, 10], 262.0, 0.13, 0.5, (0.0, 0.055)),
        Cue::Page => {
            m.slam();
            m.run(Triangle, &[0, 2, 3, 5, 7, 8, 10], 262.0, 0.13, 1.1, (0.12, 0.07));
        }
        Cue::Drip(_) => {
            let f = [1_180.0, 940.0, 1_420.0, 1_050.0, 1_500.0, 990.0][usize::from(step)];
            m.note(Sine, (f, f * 0.52), 0.07, 0.12, 0.0);
        }
        Cue::Hello => {
            m.ring(Sine, 523.0, 0.13, 0.12, 0.0);
            m.ring(Sine, 784.0, 0.13, 0.2, 0.09);
        }
    }
    m
}

#[derive(Default)]
struct Voices {
    asked: Vec<Cue>,
    players: Vec<Player>,
    next: usize,
    clacked: f64,
    /// The notch the kept sounds were made at.
    notch: u8,
    made: Vec<(Key, Arc<Song>)>,
}

impl Voices {
    fn play(&mut self, cue: Cue) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
        }
        if self.players.is_empty() {
            return;
        }
        self.next = self.next.wrapping_add(1);
        let key = key(cue, self.next);
        let song = match self.made.iter().find(|m| m.0 == key) {
            Some(m) => m.1.clone(),
            None => {
                let song = Arc::new(make(cue, key).done(level(self.notch) * SOFT));
                self.made.push((key, song.clone()));
                song
            }
        };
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
            v.play(cue);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Cue; 14] = [
        Cue::Tap(19), Cue::Spot(9), Cue::Knock, Cue::Clack(9.0), Cue::Lift, Cue::Toss(14), Cue::No,
        Cue::Burst, Cue::Slam, Cue::Build, Cue::Double, Cue::Page, Cue::Drip(3), Cue::Hello,
    ];

    #[test]
    fn every_sound_is_short_heard_and_ends_quietly() {
        for cue in ALL {
            let song = make(cue, key(cue, 0)).done(1.0);
            assert!(song.seconds() > 0.02 && song.seconds() < 2.0, "{cue:?}: {}", song.seconds());
            let loudest = song.pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((800..=32_767).contains(&loudest), "{cue:?}: {loudest}");
            let end = song.pcm[song.pcm.len() - 40..].iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!(end < 700, "{cue:?} clicks at its end: {end}");
        }
    }

    #[test]
    fn a_tap_climbs_and_clacks_differ() {
        assert!((0..19).all(|n| hz(n, 196.0) < hz(n + 1, 196.0)));
        assert_ne!(key(Cue::Clack(2.0), 0), key(Cue::Clack(8.0), 0));
        assert_ne!(key(Cue::Clack(8.0), 0), key(Cue::Clack(8.0), 1));
    }

    /// `BANADA_BRICK_SOUNDS=<folder> cargo test -p client brick_sounds -- --ignored`
    #[test]
    #[ignore = "writes files to listen to"]
    fn write_them_down() {
        let folder = std::path::PathBuf::from(std::env::var("BANADA_BRICK_SOUNDS").unwrap());
        for (i, cue) in ALL.into_iter().enumerate() {
            let song = make(cue, key(cue, 0)).done(1.0);
            std::fs::write(folder.join(format!("{i:02}.wav")), crate::services::sound::wav(&song.pcm)).unwrap();
        }
    }
}

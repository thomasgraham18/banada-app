//! Plinko's sounds: a heavy, soft keyboard (`thock`) under a tune. Every step
//! right a chip takes is one note up, every step left one down, so each path
//! has its own little melody; all of it is one pentatonic scale, so no two
//! notes clash. Nothing sharp and nothing that rings, so that an evening of it
//! stays kind to the ears, and the more chips fall the softer each is.
//!
//! A sound is made the first time it is heard, and kept.

use std::{cell::RefCell, collections::HashMap, f32::consts::TAU, sync::Arc};

use eframe::egui;

use super::{
    card_sounds::level,
    sound::{Player, Song},
    thock::{self, RATE},
};

/// What is heard. `side`: from -1 at the far left of the board to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// A chip on a block of row `row`, so many more steps right than left.
    Block { row: u8, steps: i8, side: f32 },
    /// It lands in a slot that pays this many tenths of it.
    Land { tenths: u64, side: f32 },
    /// Another block of the arch is lit, from 1.
    Arch(u32),
    /// The free chips come.
    Pour,
    /// The last rows, and it is still at the edge.
    Close,
}

/// All of it together, against a card at the same notch.
const SOFT: f32 = 0.62;
/// Sounds that may ring at the same time.
const VOICES: usize = 24;
/// Two thocks closer together than this are one, in seconds.
const APART: f64 = 0.03;
/// Notes keep this far apart, and up to `CROWD` more the more chips fall.
const NOTES: f64 = 0.045;
const CROWD: f64 = 0.05;
/// Places a sound is made for, from left to right.
const PANS: i8 = 2;

/// One kept sound: what, how loud (of `LOUD`), and where.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Made {
    what: What,
    loud: u8,
    pan: i8,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum What {
    /// A key: which, how many lifts up, and its weight in hundredths.
    Thock(u8, u8, u8),
    /// The soft note under a hit, and a fuller one for what a slot pays.
    Sing(i8),
    Tone(i8),
    Thump(u8),
}

/// Steps of loudness a sound is kept in.
const LOUD: f32 = 12.0;

/// The pentatonic scale from the D above middle C.
fn pitch(step: i32) -> f32 {
    const SCALE: [i32; 5] = [0, 2, 4, 7, 9];
    293.66 * 2f32.powf((SCALE[step.rem_euclid(5) as usize] + 12 * step.div_euclid(5)) as f32 / 12.0)
}

/// A few pure notes over one another: (times the pitch, loudness, seconds).
/// `start`: how long it takes to be there. `glide`: how far above its pitch it
/// begins.
fn notes(f: f32, modes: &[(f32, f32, f32)], start: f32, glide: f32) -> Vec<f32> {
    let long = modes.iter().fold(0.0f32, |m, n| m.max(n.2)) * 5.0 + 0.02;
    let count = (long.min(2.4) * RATE as f32) as usize;
    let mut turns = vec![0.0f32; modes.len()];
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let bend = 1.0 + glide * (-t / 0.012).exp();
            let sum: f32 = modes
                .iter()
                .zip(&mut turns)
                .map(|(&(times, loud, seconds), turn)| {
                    *turn = (*turn + f * times * bend / RATE as f32).fract();
                    (*turn * TAU).sin() * loud * (-t / seconds).exp()
                })
                .sum();
            let rise = if t < start { 0.5 - 0.5 * (t / start * TAU / 2.0).cos() } else { 1.0 };
            sum.tanh() * rise * ((count - i) as f32 / 200.0).min(1.0)
        })
        .collect()
}

fn wave(what: What) -> Vec<f32> {
    match what {
        What::Thock(which, lifts, weight) => thock::press(&thock::BIG, which.into(), 2f32.powf(f32::from(lifts) * 0.1), f32::from(weight) / 100.0),
        What::Sing(step) => notes(pitch(step.into()), &[(1.0, 0.62, 0.2), (2.0, 0.1, 0.09), (3.98, 0.045, 0.03)], 0.005, 0.0),
        What::Tone(step) => notes(pitch(step.into()), &[(1.0, 0.6, 0.24), (2.01, 0.2, 0.12)], 0.006, 0.0),
        What::Thump(size) => notes(46.0 + 6.0 * (3.0 - f32::from(size)), &[(1.0, 0.95, 0.05 + f32::from(size) * 0.05), (2.02, 0.25, 0.04)], 0.0015, 1.8),
    }
}

/// A small wooden room round it: a few soft, early echoes, not the same in
/// each ear. `wet`: how much of it.
fn stereo(dry: &[f32], loud: f32, pan: f32, wet: f32) -> Song {
    const LEFT: [(f32, f32); 5] = [(0.011, 0.3), (0.019, 0.24), (0.031, 0.17), (0.047, 0.1), (0.071, 0.06)];
    const RIGHT: [(f32, f32); 5] = [(0.013, 0.3), (0.023, 0.23), (0.029, 0.18), (0.053, 0.09), (0.067, 0.06)];
    let long = dry.len() + if wet > 0.0 { (0.08 * RATE as f32) as usize } else { 0 };
    let mut pcm = vec![0i16; long * 2];
    let turn = (pan.clamp(-1.0, 1.0) + 1.0) * TAU / 8.0;
    for (ear, (gain, echoes)) in [(turn.cos(), LEFT), (turn.sin(), RIGHT)].into_iter().enumerate() {
        let mut soft = vec![0.0f32; long];
        if wet > 0.0 {
            for (late, much) in echoes {
                let from = (late * RATE as f32) as usize;
                soft[from..].iter_mut().zip(dry).for_each(|(s, d)| *s += d * much * wet);
            }
            // The walls take the highs.
            let mut a = 0.0f32;
            soft.iter_mut().for_each(|s| {
                a += (*s - a) * 0.22;
                *s = a;
            });
        }
        for i in 0..long {
            let x = (dry.get(i).copied().unwrap_or(0.0) * gain * std::f32::consts::SQRT_2 + soft[i]) * loud;
            // Loud moments are rounded off instead of cut.
            pcm[2 * i + ear] = (x.tanh() * f32::from(i16::MAX)) as i16;
        }
    }
    Song { pcm, rate: RATE, channels: 2 }
}

/// How much of the room is on it.
fn wet(what: What) -> f32 {
    match what {
        What::Thock(..) => 0.25,
        What::Sing(_) => 0.7,
        What::Tone(_) => 1.0,
        What::Thump(_) => 0.4,
    }
}

/// Small dice for what should never sound quite the same twice.
#[derive(Default)]
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[derive(Default)]
struct Voices {
    asked: Vec<Cue>,
    /// Due later: a chord's notes come one after another.
    due: Vec<(f64, What, f32, f32)>,
    players: Vec<Player>,
    /// When each player is free again.
    busy: Vec<f64>,
    thocked: f64,
    sung: f64,
    /// Chips in the air.
    crowd: usize,
    notch: u8,
    made: HashMap<Made, Arc<Song>>,
    dice: Dice,
}

impl Voices {
    /// `cue`, as what is heard and when: (seconds from now, what, loudness, side).
    fn heard(&mut self, cue: Cue, now: f64) -> Vec<(f64, What, f32, f32)> {
        let crowd = self.crowd as f32;
        let mut out = Vec::new();
        match cue {
            Cue::Block { row, steps, side } => {
                if now - self.sung > NOTES + (f64::from(crowd) / 2000.0).min(CROWD) {
                    self.sung = now;
                    let step = steps.clamp(-9, 9) - 1;
                    let low = (300.0 / pitch(step.into())).powf(0.35).clamp(0.7, 1.25);
                    out.push((0.0, What::Sing(step), 0.3 * (0.85 + self.dice.roll() * 0.25) / (1.0 + crowd / 22.0) * low, side));
                }
                if now - self.thocked > APART {
                    self.thocked = now;
                    let which = (self.dice.roll() * thock::KEYS as f32) as u8;
                    out.push((0.0, What::Thock(which, row / 3, 100), 0.62 * (0.8 + self.dice.roll() * 0.3) / (1.0 + crowd / 26.0), side));
                }
            }
            Cue::Land { tenths, side } => {
                let size = match tenths {
                    100.. => 3,
                    20.. => 2,
                    _ => 1u8,
                };
                let calm = 1.0 / (1.0 + crowd / if tenths >= 40 { 200.0 } else { 40.0 });
                let which = (self.dice.roll() * thock::KEYS as f32) as u8;
                out.push((0.0, What::Thock(which, 0, 100 + size * 22), [0.5, 0.72, 0.9][usize::from(size) - 1] * calm, side * 0.5));
                if size > 1 {
                    out.push((0.0, What::Thump(size), if size == 3 { 0.6 } else { 0.4 } * calm, side * 0.5));
                }
                let (chord, apart, loud): (&[i8], f64, f32) = match tenths {
                    1000.. => (&[0, 2, 4, 5, 7, 9, 10, 12, 14], 0.08, 0.26),
                    100.. => (&[0, 2, 4, 5, 7], 0.06, 0.36),
                    40.. => (&[0, 2, 4], 0.06, 0.27),
                    20.. => (&[0, 2], 0.06, 0.15),
                    _ => (&[], 0.0, 0.0),
                };
                out.extend(chord.iter().enumerate().map(|(i, &s)| (0.03 + i as f64 * apart, What::Tone(s), loud * calm.sqrt(), side * 0.5)));
                if tenths >= 1000 {
                    out.extend([0, 2, 4, 5].map(|s| (0.82, What::Tone(s), 0.17, (f32::from(s) - 2.5) * 0.12)));
                    out.push((0.82, What::Thump(3), 0.6, 0.0));
                }
            }
            Cue::Arch(n) => out.push((0.0, What::Tone((n / 2) as i8), 0.2, 0.0)),
            Cue::Pour => {
                out.extend((0..12i8).map(|i| (f64::from(i) * 0.05, What::Tone(i), 0.24, f32::from(i - 6) * 0.07)));
                out.push((0.0, What::Thump(3), 1.0, 0.0));
            }
            Cue::Close => out.extend((0..5).map(|i| (f64::from(i) * 0.24, What::Thump(1), 0.35 + i as f32 * 0.08, 0.0))),
        }
        out
    }

    fn play(&mut self, now: f64, what: What, loud: f32, side: f32) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
            self.busy.resize(self.players.len(), 0.0);
        }
        if let Some((player, song)) = self.pick(now, what, loud, side) {
            self.players[player].play(&song, 0.0);
        }
    }

    /// Who plays it, and the sound itself.
    fn pick(&mut self, now: f64, what: What, loud: f32, side: f32) -> Option<(usize, Arc<Song>)> {
        // Whoever is free soonest. A full house drops what is quiet anyway.
        let player = (0..self.busy.len()).min_by(|a, b| self.busy[*a].total_cmp(&self.busy[*b]))?;
        if self.busy[player] > now && loud < 0.2 {
            return None;
        }
        let made = Made { what, loud: (loud * LOUD).round().clamp(1.0, 255.0) as u8, pan: (side * f32::from(PANS)).round() as i8 };
        let gain = level(self.notch) * SOFT;
        let song = self.made.entry(made).or_insert_with(|| {
            Arc::new(stereo(&wave(what), f32::from(made.loud) / LOUD * gain, f32::from(made.pan) / f32::from(PANS) * 0.75, wet(what)))
        });
        self.busy[player] = now + song.seconds() * 0.6;
        Some((player, song.clone()))
    }
}

thread_local! {
    // The UI thread's alone: the page is drawn and ticked there.
    static NOW: RefCell<Voices> = RefCell::default();
}

/// Something is heard now.
pub fn play(cue: Cue) {
    NOW.with_borrow_mut(|v| v.asked.push(cue));
}

/// How many chips are in the air: each is softer in a crowd.
pub fn crowd(chips: usize) {
    NOW.with_borrow_mut(|v| v.crowd = chips);
}

/// Every frame: play what was asked for at `notch` (`None`: switched off).
pub fn tick(ctx: &egui::Context, notch: Option<u8>) {
    NOW.with_borrow_mut(|v| {
        let asked = std::mem::take(&mut v.asked);
        if asked.is_empty() && v.due.is_empty() {
            return;
        }
        let Some(notch) = notch else {
            v.due.clear();
            return;
        };
        if v.notch != notch {
            (v.notch, v.made) = (notch, HashMap::new());
        }
        let now = ctx.input(|i| i.time);
        for cue in asked {
            let heard = v.heard(cue, now);
            v.due.extend(heard.into_iter().map(|(late, what, loud, side)| (now + late, what, loud, side)));
        }
        let (ready, later): (Vec<_>, Vec<_>) = v.due.drain(..).partition(|d| d.0 <= now);
        v.due = later;
        for (_, what, loud, side) in ready {
            v.play(now, what, loud, side);
        }
        if !v.due.is_empty() {
            ctx.request_repaint();
        }
    });
}

/// What the page plays, written down as Windows would mix it: to listen to
/// where there is no sound.
#[cfg(test)]
pub struct Tape {
    voices: Voices,
    /// Each player's own sound just now: which, and since what sample.
    playing: Vec<Option<(Arc<Song>, usize)>>,
    pub out: Vec<f32>,
}

#[cfg(test)]
impl Tape {
    pub fn new(notch: u8) -> Tape {
        Tape { voices: Voices { notch, busy: vec![0.0; VOICES], ..Voices::default() }, playing: vec![None; VOICES], out: Vec::new() }
    }

    /// One frame at `now`, with these heard in it.
    pub fn frame(&mut self, now: f64, chips: usize, cues: &[Cue]) {
        self.voices.crowd = chips;
        let mut due = std::mem::take(&mut self.voices.due);
        for &cue in cues {
            due.extend(self.voices.heard(cue, now).into_iter().map(|(late, what, loud, side)| (now + late, what, loud, side)));
        }
        let from = (now * f64::from(RATE)) as usize;
        self.upto(from);
        let (ready, later): (Vec<_>, Vec<_>) = due.into_iter().partition(|d| d.0 <= now);
        self.voices.due = later;
        for (_, what, loud, side) in ready {
            if let Some((player, song)) = self.voices.pick(now, what, loud, side) {
                self.playing[player] = Some((song, from));
            }
        }
    }

    fn upto(&mut self, to: usize) {
        for at in self.out.len() / 2..to {
            for ear in 0..2 {
                self.out.push(self.playing.iter().flatten().filter_map(|(song, from)| song.pcm.get(2 * (at - from) + ear)).map(|s| f32::from(*s) / 32768.0).sum());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tune_goes_up_to_the_right() {
        assert!((-10..15).all(|s| pitch(s) < pitch(s + 1)));
    }

    #[test]
    fn every_sound_is_heard_and_ends_quietly() {
        for what in [What::Thock(0, 0, 100), What::Thock(3, 3, 166), What::Sing(-10), What::Sing(8), What::Tone(14), What::Thump(1), What::Thump(3)] {
            let song = stereo(&wave(what), 0.9, 0.3, wet(what));
            assert!(song.seconds() > 0.05 && song.seconds() < 2.6, "{what:?}: {}", song.seconds());
            let loudest = song.pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((6_000..=30_000).contains(&loudest), "{what:?}: {loudest}");
            assert!(song.pcm[song.pcm.len() - 40..].iter().all(|s| s.unsigned_abs() < 700), "{what:?}");
        }
    }

    /// A hundred chips at once ask for no more than the ears can take.
    #[test]
    fn a_crowd_is_softer_not_louder() {
        let mut v = Voices::default();
        let loud = |v: &mut Voices, at: f64| v.heard(Cue::Block { row: 4, steps: 1, side: 0.0 }, at).iter().map(|h| h.2).sum::<f32>();
        let one = loud(&mut v, 10.0);
        v.crowd = 300;
        let many = loud(&mut v, 20.0);
        assert!(many < one * 0.2 && many > 0.0, "{one} {many}");
        // The same instant again is part of the same sound.
        assert!(v.heard(Cue::Block { row: 5, steps: 2, side: 0.0 }, 20.0).is_empty());
    }
}

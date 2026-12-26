//! Plinko's sounds: a heavy, soft keyboard (`thock`) under a tune. Every step
//! right a chip takes is one note up, every step left one down, so each path
//! has its own little melody; all of it is one pentatonic scale, so no two
//! notes clash. Nothing sharp and nothing that rings, so that an evening of it
//! stays kind to the ears, and the more chips fall the softer each is.
//!
//! Single drops and payouts keep the page's notes. Crowds leave more space
//! between pegs. Everything goes through the same mixing
//! desk (`banada_ui::sound_desk`): without that desk the notes drown under the
//! thocks. `plinko_sounds/page.txt` is what the page plays for the same falls,
//! and a test holds the two together (`scripts/plinko_page_sound.js`).
//!
//! Every sound is timed by when its chip touched, not by the frame it was
//! noticed in, so the tune stays whole on a slow PC. A thread of its own feeds
//! the output while the page is open.

use std::{
    cell::RefCell,
    collections::HashMap,
    f32::consts::TAU,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_ui::sound_desk::{Desk, Play, LOOKAHEAD};
use eframe::egui;

use super::{
    card_sounds::{level, USUAL_NOTCH},
    sound::{Stream, BLOCK},
    thock::{self, RATE},
};

/// What is heard. `side`: from -0.75 at the far left of the board to 0.75.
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

/// Two thocks closer together than this are one, in seconds.
const APART: f64 = 0.035; // At most three peg impacts per 105 ms.
/// Keep notes apart even on a quiet board. Retain the longer gap at maximum crowd.
const NOTES: f64 = 0.071;
const CROWD: f64 = 0.05;
/// The note for getting it back is heard this often at most, so that a long
/// queue of chips doesn't hammer on it. Auto's pace is under this.
const SETTLES: f64 = 0.12;
/// The output is fed 40 ms ahead: a little later than that, every sound can
/// start on the dot.
const LEAD: f64 = 0.045;
/// A sound this late is not played any more.
const LATE: f64 = 0.25;
/// The thread goes when the page has not been drawn for this long.
const GONE: Duration = Duration::from_secs(4);
/// No sound output, or it was taken away: look again after this long.
const RETRY: Duration = Duration::from_secs(3);
const STUCK: Duration = Duration::from_secs(2);

/// A sound that is made once and kept.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum What {
    /// A key: which, how many lifts up, and its weight in hundredths.
    Thock(u8, u8, u8),
    /// The soft note under a hit, and a fuller one for what a slot pays.
    Sing(i8),
    Tone(i8),
    Thump(u8),
}

/// One sound to play, this long after its cue.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Sound {
    late: f64,
    what: What,
    how: Play,
}

fn sound(late: f64, what: What, gain: f32, pan: f32) -> Sound {
    let room = match what {
        What::Thock(..) => 0.2,
        What::Sing(_) => 0.45,
        What::Tone(_) => 0.7,
        What::Thump(_) => 0.25,
    };
    Sound { late, what, how: Play { gain, rate: 1.0, pan, room } }
}

/// The pentatonic scale from the D above middle C.
fn pitch(step: i32) -> f32 {
    const SCALE: [i32; 5] = [0, 2, 4, 7, 9];
    293.66 * 2f32.powf((SCALE[step.rem_euclid(5) as usize] + 12 * step.div_euclid(5)) as f32 / 12.0)
}

/// A few pure notes over one another: (times the pitch, loudness, seconds).
/// `start`: how long it takes to be there. `glide`: how far above its pitch it
/// begins. `knock`: how loud the soft knock in front is.
fn notes(f: f32, modes: &[(f32, f32, f32)], start: f32, glide: f32, knock: f32) -> Vec<f32> {
    let long = modes.iter().fold(0.0f32, |m, n| m.max(n.2)) * 5.0 + 0.02;
    let count = (long.min(2.4) * RATE as f32) as usize;
    let mut turns = vec![0.0f32; modes.len()];
    let (mut dice, mut a, mut b) = (Dice(7), 0.0f32, 0.0f32);
    let drive = if knock > 0.0 { 1.3 } else { 1.0 };
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let bend = 1.0 + glide * (-t / 0.012).exp();
            a += (dice.roll() * 2.0 - 1.0 - a) * 0.16;
            b += (a - b) * 0.16;
            let sum: f32 = modes
                .iter()
                .zip(&mut turns)
                .map(|(&(times, loud, seconds), turn)| {
                    *turn = (*turn + f * times * bend / RATE as f32).fract();
                    (*turn * TAU).sin() * loud * (-t / seconds).exp()
                })
                .sum();
            let rise = if t < start { 0.5 - 0.5 * (t / start * TAU / 2.0).cos() } else { 1.0 };
            ((sum + b * knock * (-t / 0.007).exp()) * drive).tanh() * rise * ((count - i) as f32 / 200.0).min(1.0)
        })
        .collect()
}

fn wave(what: What) -> Vec<f32> {
    match what {
        What::Thock(which, lifts, weight) => thock::press(&thock::BIG, which.into(), 2f32.powf(f32::from(lifts) * 0.1), f32::from(weight) / 100.0),
        What::Sing(step) => notes(pitch(step.into()), &[(1.0, 0.62, 0.2), (2.0, 0.1, 0.09), (3.98, 0.045, 0.03)], 0.005, 0.0, 0.0),
        What::Tone(step) => notes(pitch(step.into()), &[(1.0, 0.6, 0.24), (2.01, 0.2, 0.12)], 0.006, 0.0, 0.0),
        What::Thump(size) => notes(46.0 + 6.0 * (3.0 - f32::from(size)), &[(1.0, 0.95, 0.05 + f32::from(size) * 0.05), (2.02, 0.25, 0.04)], 0.0015, 1.8, 1.1),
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

/// What the page's cues sound like, and how close together.
#[derive(Default)]
struct Ear {
    thocked: Option<f64>,
    sung: Option<f64>,
    settled: Option<f64>,
    /// Chips in the air.
    crowd: usize,
    dice: Dice,
}

impl Ear {
    /// What is heard of `cue` at `now`.
    fn hears(&mut self, cue: Cue, now: f64) -> Vec<Sound> {
        let crowd = self.crowd as f32;
        let mut out = Vec::new();
        match cue {
            Cue::Block { row, steps, side } => {
                if self.sung.is_none_or(|t| now - t >= NOTES.max(0.045 + (self.crowd as f64 / 2000.0).min(CROWD))) {
                    self.sung = Some(now);
                    let step = steps.clamp(-9, 9) - 1;
                    let low = (300.0 / pitch(step.into())).powf(0.35).clamp(0.7, 1.25);
                    out.push(sound(0.0, What::Sing(step), 0.3 * (0.85 + self.dice.roll() * 0.25) / (1.0 + crowd / 22.0) * low, side.clamp(-0.6, 0.6)));
                }
                if self.thocked.is_none_or(|t| now - t >= APART) {
                    self.thocked = Some(now);
                    let which = (self.dice.roll() * thock::KEYS as f32) as u8;
                    let mut key = sound(0.0, What::Thock(which, row / 3, 100), 0.62 * (0.8 + self.dice.roll() * 0.3) / (1.0 + crowd / 26.0), 0.0);
                    key.how.rate = 0.975 + self.dice.roll() * 0.05;
                    key.how.room = if self.crowd < 40 { 0.16 } else { 0.0 };
                    out.push(key);
                }
            }
            Cue::Land { tenths, side } => {
                let size = match tenths {
                    100.. => 3,
                    20.. => 2,
                    _ => 1u8,
                };
                let calm = 1.0 / (1.0 + crowd / if tenths >= 40 { 200.0 } else { 40.0 });
                let side = side * 0.5;
                let which = (self.dice.roll() * thock::KEYS as f32) as u8;
                out.push(sound(0.0, What::Thock(which, 0, 100 + size * 22), [0.5, 0.72, 0.9][usize::from(size) - 1] * calm, side));
                if size > 1 {
                    out.push(sound(0.0, What::Thump(size), if size == 3 { 0.6 } else { 0.4 } * calm, side));
                }
                let (chord, apart, loud): (&[i8], f64, f32) = match tenths {
                    1000.. => (&[0, 2, 4, 5, 7, 9, 10, 12, 14], 0.08, 0.26),
                    100.. => (&[0, 2, 4, 5, 7], 0.06, 0.36),
                    40.. => (&[0, 2, 4], 0.06, 0.27),
                    20.. => (&[0, 2], 0.06, 0.15),
                    _ => (&[], 0.0, 0.0),
                };
                // Getting it back ends on the low home note; less is silent.
                if (10..20).contains(&tenths) && self.settled.is_none_or(|t| now - t >= SETTLES) {
                    self.settled = Some(now);
                    out.push(sound(0.03, What::Tone(0), 0.17 * calm.sqrt(), side));
                }
                out.extend(chord.iter().enumerate().map(|(i, &s)| sound(0.03 + i as f64 * apart, What::Tone(s), loud * calm.sqrt(), side)));
                if tenths >= 1000 {
                    out.extend([0, 2, 4, 5].map(|s| sound(0.82, What::Tone(s), 0.17, (f32::from(s) - 2.5) * 0.12)));
                    out.push(sound(0.82, What::Thump(3), 0.6, 0.0));
                }
            }
            Cue::Arch(n) => out.push(sound(0.0, What::Tone((n / 2) as i8), 0.2, 0.0)),
            Cue::Pour => {
                out.extend((0..12i8).map(|i| sound(f64::from(i) * 0.05, What::Tone(i), 0.24, f32::from(i - 6) * 0.07)));
                out.push(sound(0.0, What::Thump(3), 1.0, 0.0));
            }
            Cue::Close => out.extend((0..5).map(|i| sound(f64::from(i) * 0.24, What::Thump(1), 0.35 + i as f32 * 0.08, 0.0))),
        }
        out
    }
}

/// The sounds made so far. One that is not there yet is made as it is
/// first heard; the rest are made while nothing else is to be done.
#[derive(Default)]
struct Shelf(HashMap<What, Arc<Vec<f32>>>);

impl Shelf {
    fn get(&mut self, what: What) -> Arc<Vec<f32>> {
        self.0.entry(what).or_insert_with(|| Arc::new(wave(what))).clone()
    }

    /// Make the next one that is missing. `false`: they are all there.
    fn stock(&mut self) -> bool {
        let keys = 0..thock::KEYS as u8;
        let mut all = keys
            .clone()
            .map(|k| What::Thock(k, 0, 100))
            .chain([-1, 0, -2, 1, -3, 2, -4, 3, -5, 4, -6, 5, -7, 6, -8, 7, -9, 8, -10].map(What::Sing))
            .chain(keys.flat_map(|k| [What::Thock(k, 1, 100), What::Thock(k, 2, 100), What::Thock(k, 3, 100), What::Thock(k, 0, 122), What::Thock(k, 0, 144), What::Thock(k, 0, 166)]))
            .chain((0..15).map(What::Tone))
            .chain((1..4).map(What::Thump));
        match all.find(|what| !self.0.contains_key(what)) {
            Some(what) => {
                self.get(what);
                true
            }
            None => false,
        }
    }
}

/// What the page tells the thread.
enum Word {
    /// Played this moment.
    Sound(What, Play, Instant),
    Volume(f32),
}

/// The page's side, on the UI thread alone.
#[derive(Default)]
struct Page {
    asked: Vec<(Cue, f32)>,
    ear: Ear,
    /// The volume's notch; `None`: switched off.
    notch: Option<u8>,
    thread: Option<Sender<Word>>,
    drawn: Option<Instant>,
    /// egui's time now, and the same on the clock.
    from: Option<Instant>,
}

impl Page {
    fn say(&self, word: Word) {
        if let Some(thread) = &self.thread {
            // A thread that could not be kept is silence.
            let _ = thread.send(word);
        }
    }
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::default();
}

/// Something happened `ago` seconds ago.
pub fn play(cue: Cue, ago: f32) {
    PAGE.with_borrow_mut(|p| p.asked.push((cue, ago)));
}

/// The page was drawn, `real` seconds after the last time, with this many
/// chips in the air: what was asked for is heard.
pub fn drawn(chips: usize, real: f32) {
    PAGE.with_borrow_mut(|p| {
        let now = Instant::now();
        let from = *p.from.get_or_insert(now);
        p.drawn = Some(now);
        p.ear.crowd = chips;
        let mut asked = std::mem::take(&mut p.asked);
        let Some(notch) = p.notch else {
            p.thread = None;
            return;
        };
        if p.thread.is_none() {
            let (say, heard) = mpsc::channel();
            if thread::Builder::new().name("plinko-sound".into()).spawn(move || run(&heard)).is_ok() {
                p.thread = Some(say);
                p.say(Word::Volume(volume(notch)));
            }
        }
        // In the order they happened, all of it one frame late.
        asked.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (cue, ago) in asked {
            let at = now + Duration::from_secs_f32((real - ago).max(0.0));
            for s in p.ear.hears(cue, (at - from).as_secs_f64()) {
                p.say(Word::Sound(s.what, s.how, at + Duration::from_secs_f64(s.late)));
            }
        }
    });
}

/// As loud as the page at the usual notch.
fn volume(notch: u8) -> f32 {
    level(notch) / level(USUAL_NOTCH)
}

/// Every frame of the app: how loud it may be (`None`: switched off).
pub fn tick(_ctx: &egui::Context, notch: Option<u8>) {
    PAGE.with_borrow_mut(|p| {
        if p.notch != notch {
            p.notch = notch;
            match notch {
                Some(notch) => p.say(Word::Volume(volume(notch))),
                None => p.thread = None,
            }
        }
        if p.drawn.is_some_and(|t| t.elapsed() > GONE) {
            (p.thread, p.drawn) = (None, None);
            p.asked.clear();
        }
    });
}

/// The output, and what the desk had made when it was opened.
struct Output {
    stream: Stream,
    from: u64,
    /// When it last took a block.
    took: Instant,
}

fn take(word: Word, desk: &mut Desk, shelf: &mut Shelf, out: Option<&mut Output>) {
    match word {
        Word::Volume(volume) => desk.volume(volume),
        Word::Sound(what, how, at) => {
            let Some(out) = out else { return };
            let now = Instant::now();
            let due = LEAD + at.saturating_duration_since(now).as_secs_f64() - now.saturating_duration_since(at).as_secs_f64();
            let heard = out.from + out.stream.played();
            let start = heard as i64 + (due * f64::from(RATE)) as i64 - LOOKAHEAD as i64;
            if start + (LATE * f64::from(RATE)) as i64 > desk.now() as i64 {
                desk.play(shelf.get(what), start.max(0) as u64, how);
            }
        }
    }
}

/// The desk's thread: until the page hangs up.
fn run(words: &Receiver<Word>) {
    let (mut desk, mut shelf) = (Desk::default(), Shelf::default());
    let mut output: Option<Output> = None;
    let mut tried: Option<Instant> = None;
    let mut stocked = false;
    loop {
        if output.is_none() && tried.is_none_or(|t| t.elapsed() >= RETRY) {
            tried = Some(Instant::now());
            output = Stream::open().map(|stream| Output { stream, from: desk.now(), took: Instant::now() });
        }
        loop {
            match words.try_recv() {
                Ok(word) => take(word, &mut desk, &mut shelf, output.as_mut()),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let Some(out) = &mut output else {
            // No sound card, or it was taken away: wait without spinning.
            match words.recv_timeout(RETRY) {
                Ok(word) => take(word, &mut desk, &mut shelf, None),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            continue;
        };
        let mut gone = out.took.elapsed() > STUCK;
        while !gone && out.stream.free() {
            let mut mix = [0.0f32; 2 * BLOCK];
            desk.render(&mut mix);
            gone = !out.stream.write(&mix.map(|s| (s * 32_767.0) as i16));
            out.took = Instant::now();
        }
        if gone {
            output = None;
            continue;
        }
        if stocked {
            out.stream.wait();
        } else {
            stocked = !shelf.stock();
        }
    }
}

/// What the page plays, written down: to listen to and to measure where there
/// is no sound.
#[cfg(test)]
#[derive(Default)]
pub struct Tape {
    ear: Ear,
    desk: Desk,
    shelf: Shelf,
    pub out: Vec<f32>,
    /// Everything played: when, what and how.
    log: Vec<(f64, What, Play)>,
}

#[cfg(test)]
impl Tape {
    /// As loud as it is heard at `notch`.
    pub fn at(notch: u8) -> Tape {
        let mut tape = Tape::default();
        tape.desk.volume(volume(notch));
        tape
    }

    /// One frame at `now`, with these heard in it, each so long ago.
    pub fn frame(&mut self, now: f64, chips: usize, cues: &[(Cue, f32)]) {
        let upto = 2 * (now * f64::from(RATE)) as usize;
        let from = self.out.len();
        self.out.resize(upto.max(from), 0.0);
        self.desk.render(&mut self.out[from..]);
        self.ear.crowd = chips;
        let mut cues = cues.to_vec();
        cues.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (cue, ago) in cues {
            for s in self.ear.hears(cue, now - f64::from(ago)) {
                let at = now + s.late;
                self.log.push((at, s.what, s.how));
                self.desk.play(self.shelf.get(s.what), (at * f64::from(RATE)) as u64, s.how);
            }
        }
    }
}

#[cfg(test)]
mod tests;

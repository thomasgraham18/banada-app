//! Brick by Brick's own music, made by rule as it plays: three songs that take
//! turns, each a little different every time. Each starts calm and gets fuller.
//! They are the samples Thomas approved on 2026-12-26 (the workshop beat first);
//! change how they sound only with his yes. `table_music` plays them and says
//! which chord is on, so that the notes a brick sings are in tune with it.

use std::{
    f32::consts::TAU,
    sync::atomic::{AtomicU8, Ordering},
};

use super::synth::{fft, RATE};

const SR: f32 = RATE as f32;
/// The chords of D major used here: the pitch classes that sound right in each
/// (three of its own, then one that colours it), and its bass note (midi).
const CHORDS: [([u8; 4], u8); 6] = [
    ([2, 6, 9, 4], 38),  // D
    ([7, 11, 2, 6], 43), // G
    ([9, 1, 4, 11], 45), // A
    ([11, 2, 6, 9], 47), // Bm
    ([4, 7, 11, 2], 40), // Em
    ([6, 9, 1, 4], 42),  // F#m
];
/// Where each chord may go, and how often.
const NEXT: [&[(u8, u8)]; 6] = [
    &[(1, 4), (3, 3), (5, 1), (4, 2), (2, 1)],
    &[(0, 3), (2, 3), (4, 2), (3, 2)],
    &[(0, 4), (3, 2), (1, 2), (5, 1)],
    &[(1, 4), (4, 2), (5, 2), (2, 1)],
    &[(2, 4), (1, 2), (3, 2)],
    &[(3, 3), (1, 3), (4, 1)],
];
/// The highest note a brick sings: Thomas finds anything above 1.8 kHz harsh.
const TOP: u8 = 93;
/// How long a song is on, in seconds (to the next whole four bars), and from
/// where it is full.
const LONG: f32 = 72.0;
const FULL_FROM: f32 = 24.0;
/// Every song is made this loud (the RMS of its louder half, against full
/// scale), so that at the usual notch it plays as it did in the samples.
const LOUDNESS: f32 = -18.0;

/// The chord that is heard now: 1 and up, 0 while this music isn't playing.
static NOW: AtomicU8 = AtomicU8::new(0);

/// Said by the music's thread.
pub fn set_chord(chord: u8) {
    NOW.store(chord, Ordering::Relaxed);
}

/// What `set_chord` said last.
pub fn chord() -> u8 {
    NOW.load(Ordering::Relaxed)
}

fn hz(midi: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0)
}

/// `f`, moved to the nearest note of `chord` (1 and up; 0: left as it is).
pub fn in_tune(f: f32, chord: u8) -> f32 {
    let Some((pcs, _)) = usize::from(chord).checked_sub(1).and_then(|c| CHORDS.get(c)) else { return f };
    let midi = 69.0 + 12.0 * (f / 440.0).log2();
    (36..=TOP).filter(|m| pcs.contains(&(m % 12))).min_by(|a, b| (f32::from(*a) - midi).abs().total_cmp(&(f32::from(*b) - midi).abs())).map_or(f, hz)
}

struct Dice(u64);

impl Dice {
    fn new(seed: u64) -> Self {
        Dice(seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / 16_777_216.0
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + self.next() * (b - a)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f32) as usize % n.max(1)
    }
}

/// Phrases of four chords: each starts somewhere settled and wanders.
fn progression(dice: &mut Dice, bars: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    while out.len() < bars {
        let mut now = if out.is_empty() { 0 } else { [0, 1, 3][dice.below(3)] };
        let mut before = now;
        out.push(now);
        for _ in 0..3 {
            let may: Vec<(u8, u8)> = NEXT[usize::from(now)].iter().copied().filter(|&(c, _)| c != before).collect();
            let mut left = dice.below(may.iter().map(|&(_, w)| usize::from(w)).sum());
            let next = may.iter().find(|&&(_, w)| {
                let here = left < usize::from(w);
                left = left.saturating_sub(usize::from(w));
                here
            });
            (before, now) = (now, next.map_or(0, |n| n.0));
            out.push(now);
        }
    }
    out.truncate(bars);
    out
}

/// The notes of `chord` (from 0) between `low` and `high`; with its colour.
fn tones(chord: u8, low: u8, high: u8, colour: bool) -> Vec<u8> {
    let pcs = &CHORDS[usize::from(chord)].0[..if colour { 4 } else { 3 }];
    (low..=high).filter(|m| pcs.contains(&(m % 12))).collect()
}

/// A note of the tune: which bar, which beat of it, the note, how many beats.
type Note = (usize, f32, u8, f32);
/// A bar's rhythm: (beat, how many beats).
type Rhythm = &'static [(f32, f32)];

/// A motif per phrase of four bars, said, answered and varied.
fn melody(dice: &mut Dice, chords: &[u8], beats: f32, (low, high): (u8, u8), rhythms: [Rhythm; 4], rest: f32) -> Vec<Note> {
    // All seven notes of D major.
    let scale: Vec<u8> = (low..=high).filter(|m| [1, 2, 4, 6, 7, 9, 11].contains(&(m % 12))).collect();
    let strong_every = if beats > 3.5 { 2.0 } else { 3.0 };
    let mut out = Vec::new();
    let mut last = low.midpoint(high);
    let (mut said, mut steps) = (0, [0i32; 8]);
    for (bar, &chord) in chords.iter().enumerate() {
        let place = bar % 4;
        if place == 0 {
            said = dice.below(4);
            steps = std::array::from_fn(|_| [-2, -1, 1, 2][dice.below(4)]);
        }
        let rhythm = rhythms[if place % 2 == 0 { said } else { dice.below(4) }];
        for (i, &(beat, mut long)) in rhythm.iter().enumerate() {
            if i > 0 && dice.next() < rest {
                continue;
            }
            let ends = place == 3 && i == rhythm.len() - 1;
            let strong = beat.fract() == 0.0 && beat % strong_every == 0.0;
            let step = steps[i % 8];
            // Held notes sit in the chord; the short ones walk the scale.
            let note = if strong || long >= 1.5 || ends {
                let aim = i32::from(last) + step;
                tones(chord, low, high, false).into_iter().min_by_key(|&m| (i32::from(m) - aim).abs()).unwrap_or(last)
            } else {
                let at = (0..scale.len()).min_by_key(|&k| scale[k].abs_diff(last)).unwrap_or(0) as i32;
                let mut step = if place == 1 { -step } else { step };
                if at + step < 0 || at + step >= scale.len() as i32 {
                    step = -step;
                }
                scale[(at + step).clamp(0, scale.len() as i32 - 1) as usize]
            };
            if ends {
                long = long.max(beats - beat);
            }
            out.push((bar, beat, note, long));
            last = note;
        }
    }
    out
}

// Instruments: soft attacks, nothing bright, nothing that wobbles.

/// Rises over `attack` seconds and ends over `release`.
fn shape(d: &mut [f32], attack: f32, release: f32) {
    let rise = ((attack * SR) as usize).clamp(1, d.len());
    for (i, v) in d.iter_mut().take(rise).enumerate() {
        *v *= 0.5 - 0.5 * (TAU / 2.0 * i as f32 / rise as f32).cos();
    }
    let fall = ((release * SR) as usize).clamp(1, d.len());
    for (i, v) in d.iter_mut().rev().take(fall).enumerate() {
        *v *= i as f32 / fall as f32;
    }
}

/// Ringing sines: (times the pitch, loudness, seconds to die away).
fn partials(f: f32, secs: f32, modes: &[(f32, f32, f32)], attack: f32, release: f32) -> Vec<f32> {
    let mut d = vec![0.0f32; (secs * SR) as usize];
    for &(k, loud, dies) in modes.iter().filter(|m| f * m.0 < 3200.0) {
        // A sine turned a step at a time: far quicker than asking for each.
        let (s, c) = (TAU * f * k / SR).sin_cos();
        let (mut x, mut y, mut level) = (0.0f32, 1.0f32, loud);
        let fade = (-1.0 / (dies * SR)).exp();
        for v in &mut d {
            *v += x * level;
            (x, y) = (x * c + y * s, y * c - x * s);
            level *= fade;
        }
    }
    shape(&mut d, attack, release);
    d
}

fn piano(m: u8, secs: f32) -> Vec<f32> {
    let f = hz(m);
    let dies = 1.7 * (262.0 / f).powf(0.4);
    let mut d = partials(f, secs, &[(1.0, 0.7, dies), (2.001, 0.26, dies * 0.55), (3.004, 0.09, dies * 0.3), (4.01, 0.04, dies * 0.2)], 0.007, 0.25);
    for (v, w) in d.iter_mut().zip(partials(f * 1.0016, secs, &[(1.0, 0.3, dies)], 0.012, 0.25)) {
        *v += w;
    }
    d
}

fn bass(m: u8, secs: f32) -> Vec<f32> {
    partials(hz(m), secs, &[(1.0, 0.9, 3.0), (2.0, 0.22, 0.9), (3.0, 0.05, 0.4)], 0.025, 0.12)
}

fn pad(m: u8, secs: f32) -> Vec<f32> {
    let slow = (secs / 3.0).min(1.2);
    let modes = [(1.0, 0.33, 1e3), (2.0, 0.07, 1e3), (3.0, 0.02, 1e3)];
    let mut d = partials(hz(m), secs, &modes, slow, slow.min(1.0));
    for apart in [0.997, 1.003] {
        for (v, w) in d.iter_mut().zip(partials(hz(m) * apart, secs, &modes, slow, slow.min(1.0))) {
            *v += w;
        }
    }
    d
}

fn marimba(m: u8, secs: f32) -> Vec<f32> {
    partials(hz(m), secs, &[(1.0, 0.8, 0.34), (3.93, 0.1, 0.045), (2.0, 0.06, 0.12)], 0.006, 0.08)
}

fn vibes(m: u8, secs: f32) -> Vec<f32> {
    partials(hz(m), secs, &[(1.0, 0.7, 1.5), (3.99, 0.08, 0.2), (2.0, 0.05, 0.5)], 0.012, 0.3)
}

fn lead(m: u8, secs: f32) -> Vec<f32> {
    partials(hz(m), secs, &[(1.0, 0.7, 2.5), (2.0, 0.14, 1.2), (3.0, 0.05, 0.6)], 0.05, 0.2)
}

/// A soft electric piano.
fn keys(m: u8, secs: f32) -> Vec<f32> {
    let f = hz(m);
    let mut d: Vec<f32> = (0..(secs * SR) as usize)
        .map(|i| {
            let t = i as f32 / SR;
            let turn = TAU * f * t;
            0.6 * (turn + (1.1 * (-t / 0.35).exp() + 0.25) * turn.sin()).sin() * (-t / 1.6).exp()
        })
        .collect();
    shape(&mut d, 0.009, 0.18);
    d
}

fn kick() -> Vec<f32> {
    let mut turn = 0.0f32;
    let mut d: Vec<f32> = (0..(0.3 * SR) as usize)
        .map(|i| {
            let t = i as f32 / SR;
            turn += TAU * (48.0 + 55.0 * (-t / 0.03).exp()) / SR;
            turn.sin() * (-t / 0.11).exp()
        })
        .collect();
    shape(&mut d, 0.006, 0.03);
    d
}

/// Noise between `low` and `high` Hz, for brushes and a shaker.
fn brush(dice: &mut Dice, secs: f32, (low, high): (f32, f32), attack: f32) -> Vec<f32> {
    let (up, down) = (1.0 - (-TAU * high / SR).exp(), 1.0 - (-TAU * low / SR).exp());
    let (mut a, mut b, mut c, mut e) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut d: Vec<f32> = (0..(secs * SR) as usize)
        .map(|_| {
            a += (dice.between(-1.0, 1.0) - a) * up;
            b += (a - b) * up;
            c += (b - c) * down;
            e += (c - e) * down;
            b - e
        })
        .collect();
    let top = d.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    for (i, v) in d.iter_mut().enumerate() {
        *v *= (-(i as f32) / SR / (secs / 3.0)).exp() / top;
    }
    shape(&mut d, attack, 0.02);
    d
}

/// Two sides, dry, and what of it goes to the room.
struct Band {
    dry: [Vec<f32>; 2],
    send: [Vec<f32>; 2],
}

impl Band {
    fn new(frames: usize) -> Band {
        let side = || [vec![0.0; frames], vec![0.0; frames]];
        Band { dry: side(), send: side() }
    }

    /// `d` from `at` seconds on; `pan` -1 (left) to 1.
    fn put(&mut self, d: &[f32], at: f32, gain: f32, pan: f32, wet: f32) {
        let from = (at * SR) as usize;
        for (side, towards) in [(0, 1.0 - pan), (1, 1.0 + pan)] {
            let g = gain * towards.min(1.0);
            let dry = self.dry[side].iter_mut().skip(from);
            let send = self.send[side].iter_mut().skip(from);
            for ((dry, send), v) in dry.zip(send).zip(d) {
                *dry += v * g;
                *send += v * g * wet;
            }
        }
    }
}

/// What the three songs are made from: their chords and where they are full.
struct Plan {
    chords: Vec<u8>,
    bar: f32,
    half: usize,
}

impl Plan {
    fn full(&self, bar: usize) -> bool {
        bar >= self.half
    }
}

// Follow the live harmony rather than looping a recording of a particular village.
// Keep the decorations on their own random stream so the tune stays the same.
fn buildings(band: &mut Band, plan: &Plan, beats: f32, mut dice: Dice) {
    let beat = plan.bar / beats;
    for (i, &chord) in plan.chords.iter().enumerate() {
        let at = i as f32 * plan.bar;
        let notes = tones(chord, 50, 74, false);
        if i > 0 && i % 8 < 6 {
            for j in 0..beats as usize {
                let sweep = brush(&mut dice, 0.18, (420.0, 1980.0), 0.06);
                band.put(&sweep, at + (j as f32 + 0.54) * beat, 0.018, -0.31, 0.18);
            }
        }
        if i % 4 == 3 {
            band.put(&vibes(notes[3], 1.7), at + plan.bar - beat, 0.033, 0.34, 0.26);
        }
        for (j, &m) in notes.iter().take(3).enumerate() {
            let pan = j as f32 - 1.0;
            if matches!(i % 4, 1 | 2) {
                band.put(&piano(m, 1.9), at + beat * 0.52 + 0.035 * j as f32, 0.022, 0.2 * pan, 0.26);
            }
            if i % 8 >= 4 {
                band.put(&pad(m, plan.bar + 0.54), at, 0.023, 0.28 * pan, 0.26);
            }
        }
    }
}

fn fireside(band: &mut Band, dice: &mut Dice, plan: &Plan) {
    let beat = plan.bar / 4.0;
    let tune = melody(dice, &plan.chords, 4.0, (66, 81), [&[(0.0, 1.5), (1.5, 0.5), (2.0, 2.0)], &[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0)], &[(0.0, 2.0), (2.5, 0.5), (3.0, 1.0)], &[(0.5, 0.5), (1.0, 2.0), (3.0, 1.0)]], 0.18);
    for (i, &chord) in plan.chords.iter().enumerate() {
        let at = i as f32 * plan.bar;
        let low = tones(chord, 50, 69, false);
        let roll: &[usize] = if plan.full(i) { &[0, 2, 3, 4, 3, 2] } else { &[0, 2, 3] };
        for (j, &k) in roll.iter().enumerate() {
            let when = j as f32 * beat * if plan.full(i) { 4.0 / 6.0 } else { 1.0 };
            band.put(&piano(low[k], plan.bar - when + 1.0), at + when + dice.between(0.0, 0.012), 0.15 * dice.between(0.85, 1.05), -0.2, 0.25);
        }
        band.put(&bass(CHORDS[usize::from(chord)].1, plan.bar + 0.2), at, if plan.full(i) { 0.2 } else { 0.14 }, 0.0, 0.05);
        if plan.full(i) {
            for m in tones(chord, 57, 67, false) {
                band.put(&pad(m, plan.bar + 0.8), at, 0.045, 0.25, 0.6);
            }
        }
    }
    for (bar, b, m, long) in tune {
        if !plan.full(bar) && b != 0.0 && b != 2.0 {
            continue;
        }
        let at = bar as f32 * plan.bar + b * beat + dice.between(0.0, 0.015);
        band.put(&piano(m, long * beat + 1.4), at, 0.25 * dice.between(0.85, 1.05), 0.15, 0.4);
        if plan.full(bar) && b == 0.0 {
            band.put(&piano(m - 12, 2.0), at, 0.08, 0.15, 0.25);
        }
    }
}

fn music_box(band: &mut Band, dice: &mut Dice, plan: &Plan) {
    let beat = plan.bar / 3.0;
    for (i, &chord) in plan.chords.iter().enumerate() {
        let at = i as f32 * plan.bar;
        let notes = tones(chord, 57, 76, false);
        let pattern = [[0, 2, 3, 4, 3, 2], [0, 3, 2, 4, 2, 3], [1, 3, 2, 4, 3, 2]][(i / 4) % 3];
        for (j, &k) in pattern.iter().enumerate() {
            if !plan.full(i) && (j == 3 || j == 5) {
                continue;
            }
            let loud = if j == 0 { 0.17 } else { 0.11 } * dice.between(0.85, 1.05);
            band.put(&marimba(notes[k], 0.9), at + j as f32 * beat / 2.0 + dice.between(0.0, 0.008), loud, -0.3 + 0.1 * k as f32, 0.25);
        }
        let root = CHORDS[usize::from(chord)].1;
        band.put(&bass(root, beat * 1.6), at, 0.2, 0.0, 0.08);
        if plan.full(i) {
            band.put(&bass(root + 7, beat * 0.9), at + 2.0 * beat, 0.11, 0.0, 0.08);
            for m in tones(chord, 62, 70, false) {
                band.put(&pad(m, plan.bar + 0.5), at, 0.035, 0.3, 0.7);
            }
            for j in [2.0, 4.0] {
                band.put(&brush(dice, 0.16, (900.0, 2600.0), 0.03), at + j * beat / 2.0, 0.022, 0.35, 0.2);
            }
        }
    }
    let tune = melody(dice, &plan.chords, 3.0, (69, 84), [&[(0.0, 2.0), (2.0, 1.0)], &[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)], &[(0.0, 3.0)], &[(0.0, 1.5), (1.5, 0.5), (2.0, 1.0)]], 0.1);
    for (bar, b, m, long) in tune {
        // Calm: the song asks, then listens.
        if !plan.full(bar) && bar % 4 > 1 {
            continue;
        }
        band.put(&vibes(m, long * beat + 1.2), bar as f32 * plan.bar + b * beat, 0.19 * dice.between(0.9, 1.05), 0.25, 0.45);
    }
}

fn workshop(band: &mut Band, dice: &mut Dice, plan: &Plan) {
    let beat = plan.bar / 4.0;
    let swung = |b: f32| if b % 1.0 == 0.5 { b + 0.12 } else { b };
    for (i, &chord) in plan.chords.iter().enumerate() {
        let at = i as f32 * plan.bar;
        let notes = tones(chord, 57, 73, true);
        let stabs: &[(f32, f32)] = if plan.full(i) { &[(0.0, 0.12), (1.5, 0.07), (2.5, 0.09)] } else { &[(0.0, 0.11)] };
        for &(when, loud) in stabs {
            for (j, &m) in notes.iter().take(4).enumerate() {
                let long = beat * if plan.full(i) { 2.4 } else { 4.0 };
                band.put(&keys(m, long), at + swung(when) * beat + j as f32 * 0.014, loud, -0.25 + 0.15 * j as f32, 0.3);
            }
        }
        let root = CHORDS[usize::from(chord)].1;
        let line = if plan.full(i) {
            vec![(0.0, root, 1.4), (1.5, root, 0.5), (2.5, root + 7, 1.0), (3.5, root + if dice.next() < 0.5 { 12 } else { 7 }, 0.5)]
        } else {
            vec![(0.0, root, 3.5)]
        };
        for (b, m, long) in line {
            band.put(&bass(m, long * beat), at + swung(b) * beat, 0.22, 0.0, 0.03);
        }
        if plan.full(i) || i % 4 == 3 {
            for b in [0.0, 2.5] {
                band.put(&kick(), at + swung(b) * beat, 0.24, 0.0, 0.02);
            }
            for b in [1.0, 3.0] {
                band.put(&brush(dice, 0.2, (500.0, 2000.0), 0.006), at + b * beat, 0.075, 0.1, 0.25);
            }
            for eighth in 0..8u8 {
                let b = f32::from(eighth) / 2.0;
                band.put(&brush(dice, 0.07, (1100.0, 2400.0), 0.012), at + swung(b) * beat, if eighth % 2 == 1 { 0.022 } else { 0.012 }, 0.3, 0.1);
            }
        }
    }
    let tune = melody(dice, &plan.chords, 4.0, (69, 83), [&[(0.0, 0.5), (0.5, 0.5), (1.0, 2.0)], &[(1.5, 0.5), (2.0, 1.0), (3.0, 1.0)], &[(0.0, 1.5), (2.5, 1.5)], &[(0.5, 0.5), (1.0, 0.5), (1.5, 2.0)]], 0.15);
    for (bar, b, m, long) in tune {
        if !plan.full(bar) && bar % 2 == 1 {
            continue;
        }
        band.put(&lead(m, long * beat + 0.35), bar as f32 * plan.bar + swung(b) * beat, 0.14, 0.2, 0.45);
    }
}

/// The room: softened noise dying away over 2.2 s, a little after the sound.
fn room(dice: &mut Dice) -> Vec<f32> {
    let long = (2.2 * SR) as usize;
    let k = 1.0 - (-TAU * 2200.0 / SR).exp();
    let mut ir: Vec<f32> = (0..long).map(|_| dice.between(-1.0, 1.0)).collect();
    // There and back again, so that it is dulled without being moved.
    let mut a = 0.0;
    ir.iter_mut().for_each(|v| {
        a += (*v - a) * k;
        *v = a;
    });
    ir.iter_mut().rev().for_each(|v| {
        a += (*v - a) * k;
        *v = a;
    });
    for (i, v) in ir.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *v *= if t < 0.012 { 0.0 } else { (-t / (2.2 / 6.0)).exp() };
    }
    let power = ir.iter().map(|v| v * v).sum::<f32>().sqrt();
    ir.iter_mut().for_each(|v| *v /= power);
    ir
}

/// `send` through the room, added to `dry`: in pieces, one transform each.
fn reverb(dry: &mut [f32], send: &[f32], ir: &[f32]) {
    let size = (ir.len() * 2).next_power_of_two();
    let piece = size - ir.len();
    let mut room: Vec<(f32, f32)> = ir.iter().map(|&v| (v, 0.0)).collect();
    room.resize(size, (0.0, 0.0));
    fft(&mut room, false);
    let mut work = vec![(0.0f32, 0.0f32); size];
    for (n, part) in send.chunks(piece).enumerate() {
        work.fill((0.0, 0.0));
        work.iter_mut().zip(part).for_each(|(w, &v)| w.0 = v);
        fft(&mut work, false);
        for (x, h) in work.iter_mut().zip(&room) {
            *x = (x.0 * h.0 - x.1 * h.1, x.0 * h.1 + x.1 * h.0);
        }
        fft(&mut work, true);
        for (out, w) in dry.iter_mut().skip(n * piece).zip(&work) {
            *out += w.0 / size as f32 * 0.7;
        }
    }
}

/// One song as it is played: stereo samples, the chord (1 and up) of each bar
/// and how many frames a bar is.
pub struct Piece {
    pub pcm: Vec<i16>,
    pub chords: Vec<u8>,
    pub bar: u64,
}

/// (beats a minute, beats a bar, how it is played).
type Song = (f32, f32, fn(&mut Band, &mut Dice, &Plan));

/// In the order they take turns.
const SONGS: [Song; 3] = [(82.0, 4.0, workshop), (70.0, 4.0, fireside), (104.0, 3.0, music_box)];

/// Turn `n` of this run of the music: the same `seed` and `n` make the same.
pub fn piece(seed: u64, n: usize) -> Piece {
    let (bpm, beats, play) = SONGS[n % SONGS.len()];
    let mut dice = Dice::new(seed ^ (n as u64).wrapping_mul(0x2545_f491_4f6c_dd1d));
    let bar = beats * 60.0 / bpm;
    let bars = ((LONG / bar).ceil() as usize).next_multiple_of(4);
    let half = ((FULL_FROM / bar).ceil() as usize).next_multiple_of(4);
    let plan = Plan { chords: progression(&mut dice, bars), bar, half };
    // Room for the last notes to ring out, which the next song comes in over.
    let frames = ((bars as f32 * bar + 3.0) * SR) as usize;
    let mut band = Band::new(frames);
    play(&mut band, &mut dice, &plan);
    buildings(&mut band, &plan, beats, Dice::new(seed ^ 0x42b7));
    let ir = room(&mut dice);
    for (dry, send) in band.dry.iter_mut().zip(&band.send) {
        reverb(dry, send, &ir);
    }
    let [left, right] = band.dry;
    // As loud as each other, by the louder half of its tenths of a second.
    let mut tenths: Vec<f32> = left.chunks(4410).zip(right.chunks(4410)).map(|(l, r)| l.iter().chain(r).map(|v| v * v).sum::<f32>() / (2 * l.len()) as f32).collect();
    tenths.sort_by(f32::total_cmp);
    let loud = &tenths[tenths.len() / 2..];
    let power = loud.iter().sum::<f32>() / loud.len() as f32;
    let peak = left.iter().chain(&right).fold(1e-6f32, |m, v| m.max(v.abs()));
    let gain = (10f32.powf(LOUDNESS / 20.0) / power.sqrt().max(1e-6)).min(0.9 / peak) * f32::from(i16::MAX);
    let pcm = left.iter().zip(&right).flat_map(|(l, r)| [(l * gain) as i16, (r * gain) as i16]).collect();
    Piece { pcm, chords: plan.chords.iter().map(|c| c + 1).collect(), bar: (bar * SR) as u64 }
}

#[cfg(test)]
mod tests;

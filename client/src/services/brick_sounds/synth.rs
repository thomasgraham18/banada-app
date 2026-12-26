//! How Brick by Brick's sounds are made: Plinko's big thock, its soft notes and
//! its thump, in a small wooden room. All of it is worked out here, with no
//! recordings. The recipes and levels are those of the listening page Thomas
//! approved on 2026-12-25; change none without asking him.

use std::{f32::consts::TAU, sync::OnceLock};

use super::{music::in_tune, Cue, LOUD};

pub const RATE: u32 = 44_100;
const SR: f32 = RATE as f32;
/// What the page's chain does to the sum (its pan, gain, limiter and trim).
const CHAIN: f32 = 0.330_75;

/// Numbers that are the same every run, from 0 to 1.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Dice(seed.wrapping_mul(0x9e37_79b9) | 1)
    }
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + self.next() * (b - a)
    }
}

/// A key press made from nothing: the cap touches, a moment later it lands on
/// the plate, and the case hums at about 200 Hz. Four keys side by side.
fn tap(which: usize) -> Vec<f32> {
    let mut seed: u64 = 7919 * (which as u64 + 3);
    let mut rnd = move || {
        seed = seed * 16807 % 2_147_483_647;
        seed as f32 / 2_147_483_647.0
    };
    let n = (SR * 0.14).ceil() as usize;
    let mut d = vec![0.0f32; n];
    let base = [206.0, 202.0, 193.0, 189.0][which % 4];
    let late = 0.0045 + rnd() * 0.002;
    let modes: [(f32, f32, f32); 6] =
        [(1.0, 1.0, 0.019), (2.04, 0.42, 0.013), (4.3, 0.11, 0.007), (6.4, 0.085, 0.0045), (8.9, 0.05, 0.003), (13.2, 0.035, 0.002)];
    for (at, v) in [(0.0, 0.62), (late, 1.0)] {
        let o = (at * SR) as usize;
        let (mut a, mut b) = (0.0f32, 0.0f32);
        for i in 0..n - o {
            let t = i as f32 / SR;
            let q = rnd() * 2.0 - 1.0;
            a += (q - a) * 0.3;
            b += (a - b) * 0.3;
            let mut x = b * 1.5 * (-t / 0.0035).exp() + (q - a) * 0.02 * (-t / 0.0012).exp();
            for (k, l, s) in modes {
                x += (TAU * base * k * (1.0 + 0.12 * (-t / 0.004).exp()) * t).sin() * l * (-t / s).exp();
            }
            d[o + i] += x * v * (t / 0.0004).min(1.0);
        }
    }
    let up = (0.078 * SR) as usize;
    let mut a = 0.0f32;
    for i in 0..n - up {
        let t = i as f32 / SR;
        a += (rnd() * 2.0 - 1.0 - a) * 0.35;
        d[up + i] += a * 0.16 * (-t / 0.004).exp() + (TAU * base * 1.5 * t).sin() * 0.15 * (-t / 0.009).exp();
    }
    let top = d.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    for (i, v) in d.iter_mut().enumerate() {
        *v *= 0.65 / top * ((n - i) as f32 / 300.0).min(1.0);
    }
    d
}

/// How a press sounds: the real key's pace and loudness, the low body (pitch,
/// loudness, seconds, how far above it starts), the case's own notes, where the
/// highs end, and when the key comes back.
struct Key {
    key: (f32, f32),
    body: (f32, f32, f32, f32),
    room: &'static [(f32, f32, f32)],
    top: f32,
    up: (f32, f32),
}

const THOCK: Key = Key {
    key: (0.72, 0.8),
    body: (110.0, 0.7, 0.042, 1.1),
    room: &[(215.0, 0.5, 0.022), (410.0, 0.5, 0.013), (820.0, 0.4, 0.006), (1450.0, 0.24, 0.0035)],
    top: 4200.0,
    up: (0.082, 0.16),
};
const CREAMY: Key = Key {
    key: (0.88, 0.55),
    body: (146.8, 0.65, 0.036, 0.5),
    room: &[(270.0, 0.5, 0.02), (500.0, 0.42, 0.011), (980.0, 0.22, 0.005)],
    top: 2600.0,
    up: (0.07, 0.1),
};
const CLICK: Key = Key {
    key: (0.94, 0.8),
    body: (128.0, 0.34, 0.02, 0.8),
    room: &[(250.0, 0.3, 0.014), (470.0, 0.26, 0.008), (930.0, 0.16, 0.004)],
    top: 3600.0,
    up: (0.062, 0.1),
};

/// One press. `lift` moves it all up, `weight` makes it last and sit lower.
fn press(rec: &[f32], how: &Key, lift: f32, weight: f32, dice: &mut Dice) -> Vec<f32> {
    let len = (SR * 0.42 * weight).ceil() as usize;
    let mut d = vec![0.0f32; len];
    let (slow, loud) = how.key;
    let jit = |dice: &mut Dice| 1.0 + (dice.next() - 0.5) * 0.05;
    let first = jit(dice).powf(0.4);
    for (at, v, up) in [(0.0, 1.0, first), (how.up.0 * weight, how.up.1, 1.35)] {
        let o = (at * SR) as usize;
        let sp = slow * lift * up / weight.sqrt();
        let (bf, bl, bs, bg) = how.body;
        let mut ph = 0.0f32;
        for i in 0..len - o {
            let t = i as f32 / SR;
            let p = i as f32 * sp;
            let k = p as usize;
            if k + 1 < rec.len() && t < 0.075 {
                d[o + i] += (rec[k] + (rec[k + 1] - rec[k]) * (p - k as f32)) * loud * v * ((0.075 - t) / 0.03).min(1.0);
            }
            ph += TAU * bf * lift * up / weight.powf(0.4) * (1.0 + bg * (-t / 0.009).exp()) / SR;
            d[o + i] += ph.sin() * bl * v * (-t / bs / weight).exp();
        }
        // A knock of noise let loose in a small box, for each of the case's notes.
        for &(f, l, s) in how.room {
            let w = TAU * f * lift * up * jit(dice) / weight.powf(0.3) / SR;
            let q = (-1.0 / (SR * s * weight)).exp();
            let c = 2.0 * q * w.cos();
            let (mut a, mut b, mut top) = (0.0f32, 0.0f32, 0.0f32);
            let mut boxed = vec![0.0f32; len - o];
            for (i, out) in boxed.iter_mut().enumerate() {
                let n = i as f32 / SR;
                let x = if n < 0.006 { dice.between(-1.0, 1.0) * (1.0 - n / 0.006) * 0.35 + if n < 0.0008 { 0.4 } else { 0.0 } } else { 0.0 };
                let y = x + c * a - q * q * b;
                (b, a) = (a, y);
                *out = y;
                top = top.max(y.abs());
            }
            for (i, y) in boxed.into_iter().enumerate() {
                d[o + i] += y / top * l * v;
            }
        }
    }
    let k = 1.0 - (-TAU * how.top / SR).exp();
    let (mut a, mut b, mut top) = (0.0f32, 0.0f32, 0.0f32);
    for (i, out) in d.iter_mut().enumerate() {
        a += (*out - a) * k;
        b += (a - b) * k;
        let t = i as f32 / SR;
        let rise = if t < 0.0012 { 0.5 - 0.5 * (TAU / 2.0 * t / 0.0012).cos() } else { 1.0 };
        *out = (b * 1.1).tanh() * rise * ((len - i) as f32 / 400.0).min(1.0);
        top = top.max(out.abs());
    }
    for v in &mut d {
        *v *= 0.9 / top;
    }
    d
}

/// Notes that ring: (times the pitch, loudness, seconds).
struct Strike {
    modes: &'static [(f32, f32, f32)],
    glide: f32,
    /// A tap of noise: loudness, seconds, softness.
    tap: (f32, f32, f32),
    start: f32,
    drive: f32,
}

const PLAIN: Strike = Strike { modes: &[], glide: 0.0, tap: (0.0, 0.01, 0.2), start: 0.0015, drive: 1.0 };
const SOFT_NOTE: Strike = Strike { modes: &[(1.0, 0.62, 0.2), (2.0, 0.1, 0.09), (3.98, 0.045, 0.03)], start: 0.005, ..PLAIN };
const TONE: Strike = Strike { modes: &[(1.0, 0.6, 0.24), (2.01, 0.2, 0.12)], start: 0.006, ..PLAIN };

fn strike(f: f32, how: &Strike, dice: &mut Dice) -> Vec<f32> {
    let longest = how.modes.iter().fold(0.0f32, |m, x| m.max(x.2));
    let n = (SR * (longest * 5.0 + 0.02).min(2.4)).ceil() as usize;
    let mut d = vec![0.0f32; n];
    let mut phases = vec![0.0f32; how.modes.len()];
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for (i, out) in d.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let bend = 1.0 + how.glide * (-t / 0.012).exp();
        let mut v = 0.0;
        for (phase, &(k, l, s)) in phases.iter_mut().zip(how.modes) {
            *phase += TAU * f * k * bend / SR;
            v += phase.sin() * l * (-t / s).exp();
        }
        a += (dice.between(-1.0, 1.0) - a) * how.tap.2;
        b += (a - b) * how.tap.2;
        v += b * how.tap.0 * (-t / how.tap.1).exp();
        let rise = if t < how.start { 0.5 - 0.5 * (TAU / 2.0 * t / how.start).cos() } else { 1.0 };
        *out = (v * how.drive).tanh() * rise * ((n - i) as f32 / 200.0).min(1.0);
    }
    d
}

/// The pentatonic step `s` above (or below) D4: no two ever clash.
pub fn pitch(s: i32) -> f32 {
    const SCALE: [f32; 5] = [0.0, 2.0, 4.0, 7.0, 9.0];
    293.66 * 2f32.powf((SCALE[s.rem_euclid(5) as usize] + 12.0 * s.div_euclid(5) as f32) / 12.0)
}

/// A sound being put together: what goes out dry, and what goes to the room.
struct Mix {
    dry: Vec<f32>,
    send: Vec<f32>,
    /// This action's level, set by measuring it against the old sound.
    level: f32,
    dice: Dice,
}

impl Mix {
    /// Lay `d` in at `at` seconds, played `rate` times as fast.
    fn lay(&mut self, d: &[f32], v: f32, rate: f32, wet: f32, at: f32) {
        let from = (at * SR) as usize;
        let long = ((d.len() - 1) as f32 / rate) as usize;
        if self.dry.len() < from + long {
            self.dry.resize(from + long, 0.0);
            self.send.resize(from + long, 0.0);
        }
        let v = v * self.level;
        for i in 0..long {
            let p = i as f32 * rate;
            let k = p as usize;
            let s = (d[k] + (d[(k + 1).min(d.len() - 1)] - d[k]) * (p - k as f32)) * v;
            self.dry[from + i] += s;
            self.send[from + i] += s * wet;
        }
    }

    /// One of the four keys, a hair faster or slower than the last.
    fn key(&mut self, how: &Key, lift: f32, weight: f32, v: f32, wet: f32, at: f32) {
        let which = (self.dice.next() * 4.0) as usize % 4;
        let d = press(&tap(which), how, lift, weight, &mut self.dice);
        let rate = self.dice.between(0.975, 1.025);
        self.lay(&d, v, rate, wet, at);
    }

    fn thock(&mut self, v: f32, lift: f32, weight: f32, at: f32) {
        self.key(&THOCK, lift, weight, v, 0.14, at);
    }

    fn click(&mut self, v: f32, lift: f32) {
        self.key(&CLICK, lift, 1.0, v, 0.14, 0.0);
    }

    fn note(&mut self, how: &Strike, step: i32, v: f32, wet: f32, at: f32) {
        self.note_at(how, pitch(step), v, wet, at);
    }

    fn note_at(&mut self, how: &Strike, f: f32, v: f32, wet: f32, at: f32) {
        let d = strike(f, how, &mut self.dice);
        self.lay(&d, v, 1.0, wet, at);
    }

    fn tone(&mut self, step: i32, v: f32, at: f32) {
        self.note(&TONE, step, v, 0.55, at);
    }

    fn chord(&mut self, steps: &[i32], at: f32, apart: f32, v: f32) {
        for (i, &step) in steps.iter().enumerate() {
            self.tone(step, v, at + i as f32 * apart);
        }
    }

    fn thump(&mut self, v: f32) {
        const DEEP: Strike = Strike { modes: &[(1.0, 0.95, 0.2), (2.02, 0.25, 0.04)], glide: 1.8, tap: (1.1, 0.007, 0.16), drive: 1.3, ..PLAIN };
        let d = strike(46.0, &DEEP, &mut self.dice);
        self.lay(&d, v, 1.0, 0.2, 0.0);
    }

    fn slam(&mut self) {
        self.level = 0.6;
        self.thump(0.6);
        self.thock(0.6, 0.86, 1.66, 0.0);
    }

    /// Through the room and the low cut, at `gain`; the silent tail is left off.
    fn done(mut self, gain: f32) -> Vec<i16> {
        let wet = through_room(&self.send);
        self.dry.resize(self.dry.len().max(wet.len()), 0.0);
        for (out, w) in self.dry.iter_mut().zip(&wet) {
            *out += w;
        }
        low_cut(&mut self.dry);
        let scale = CHAIN * gain * f32::from(i16::MAX);
        let mut pcm: Vec<i16> = self.dry.into_iter().map(|s| (s * scale) as i16).collect();
        let heard = pcm.iter().rposition(|s| s.unsigned_abs() > 6).map_or(0, |i| i + 1);
        pcm.truncate(heard.max(1));
        pcm
    }
}

/// A browser's `highpass` at 32 Hz.
fn low_cut(d: &mut [f32]) {
    let w = TAU * 32.0 / SR;
    let alpha = w.sin() / (2.0 * 10f32.powf(1.0 / 20.0));
    let cos = w.cos();
    let a0 = 1.0 + alpha;
    let (b0, b1, a1, a2) = ((1.0 + cos) / 2.0 / a0, -(1.0 + cos) / a0, -2.0 * cos / a0, (1.0 - alpha) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for v in d {
        let x = f64::from(*v);
        let y = f64::from(b0) * x + f64::from(b1) * x1 + f64::from(b0) * x2 - f64::from(a1) * y1 - f64::from(a2) * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        *v = y as f32;
    }
}

/// Long enough for the longest sound and the room's tail.
const SPAN: usize = 1 << 18;
type Spectrum = Vec<(f32, f32)>;

/// An in-place FFT of a power of two; `back` undoes it (unscaled).
pub(super) fn fft(d: &mut [(f32, f32)], back: bool) {
    let n = d.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            d.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let turn = f64::from(if back { 1.0f32 } else { -1.0 }) * std::f64::consts::TAU / len as f64;
        for i in 0..len / 2 {
            let (s, c) = (turn * i as f64).sin_cos();
            let (s, c) = (s as f32, c as f32);
            for start in (0..n).step_by(len) {
                let (u, v) = (d[start + i], d[start + i + len / 2]);
                let v = (v.0 * c - v.1 * s, v.0 * s + v.1 * c);
                d[start + i] = (u.0 + v.0, u.1 + v.1);
                d[start + i + len / 2] = (u.0 - v.0, u.1 - v.1);
            }
        }
        len *= 2;
    }
}

/// The small wooden room: 0.7 s of softened noise dying away, scaled as a
/// browser scales it.
fn room() -> &'static (Spectrum, usize) {
    static ROOM: OnceLock<(Spectrum, usize)> = OnceLock::new();
    ROOM.get_or_init(|| {
        let long = (SR * 0.7) as usize;
        let mut dice = Dice::new(41);
        let mut soft = 0.0f32;
        let ir: Vec<f32> = (0..long)
            .map(|i| {
                soft += (dice.between(-1.0, 1.0) - soft) * 0.22;
                soft * (-(i as f32) / long as f32 * 7.0).exp()
            })
            .collect();
        let power = (ir.iter().map(|v| v * v).sum::<f32>() / long as f32).sqrt();
        // 0.5 is what the room sends back to the rest.
        let scale = 0.001_25 / power * 0.5;
        let mut spectrum: Spectrum = ir.iter().map(|v| (v * scale, 0.0)).collect();
        spectrum.resize(SPAN, (0.0, 0.0));
        fft(&mut spectrum, false);
        (spectrum, long)
    })
}

fn through_room(send: &[f32]) -> Vec<f32> {
    let (ir, long) = room();
    let take = send.len().min(SPAN - long);
    let size = (take + long).next_power_of_two().min(SPAN);
    let mut d: Spectrum = send[..take].iter().map(|v| (*v, 0.0)).collect();
    d.resize(size, (0.0, 0.0));
    fft(&mut d, false);
    for (i, x) in d.iter_mut().enumerate() {
        let h = ir[i * (SPAN / size)];
        *x = (x.0 * h.0 - x.1 * h.1, x.0 * h.1 + x.1 * h.0);
    }
    fft(&mut d, true);
    d[..(take + long).min(size)].iter().map(|x| x.0 / size as f32).collect()
}

/// Which of a sound's kind: how soon it follows the last tap, and whether the
/// tap sings.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Way {
    pub quick: bool,
    pub sings: bool,
    /// The chord of the music that plays, which the note is then in tune with
    /// (0: none, and it is the note it always was).
    pub chord: u8,
}

/// `cue` as samples. `step` is the cue's own count, `take` picks between takes;
/// `gain` is 1 at the notch the page was measured at.
pub fn make(cue: Cue, step: u8, take: u8, way: Way, gain: f32) -> Vec<i16> {
    let seed = u32::from(step) << 16 | u32::from(take) << 8 | u32::from(way.quick) << 1 | u32::from(way.sings);
    let level = match cue {
        Cue::Spot(_) => 1.8,
        Cue::Knock => 1.5,
        Cue::Clack(_) => 2.1,
        Cue::No => 1.3,
        Cue::Burst => 0.62,
        Cue::Double => 0.65,
        Cue::Drip(_) => 1.1,
        Cue::Hello => 0.5,
        _ => 1.0,
    };
    let mut m = Mix { dry: Vec::new(), send: Vec::new(), level, dice: Dice::new(seed + 1) };
    let n = i32::from(step);
    match cue {
        Cue::Tap(_) => {
            let v = if way.quick { 0.27 } else { 0.62 } * m.dice.between(0.9, 1.08);
            m.thock(v, 2f32.powf(f32::from(step) / 90.0), 1.0, 0.0);
            if way.sings {
                let f = in_tune(pitch(n - 7), way.chord);
                let loud = (300.0 / f).powf(0.35).clamp(0.6, 1.25);
                m.note_at(&SOFT_NOTE, f, if way.quick { 0.08 } else { 0.22 } * loud, 0.4, 0.0);
            }
        }
        Cue::Spot(_) => {
            m.click(0.3, 0.9);
            m.note_at(&TONE, in_tune(pitch(n.min(11) - 1), way.chord), 0.2, 0.55, 0.0);
        }
        Cue::Knock => m.click(0.34, 0.72),
        Cue::Clack(_) => {
            let hard = f32::from(step) / f32::from(LOUD);
            let lift = 1.08 + 0.055 * f32::from(take) + m.dice.between(0.0, 0.05);
            m.key(&CREAMY, lift, 0.75, 0.12 + 0.34 * hard, 0.08, 0.0);
        }
        Cue::Lift => m.click(0.34, 1.2),
        Cue::Toss(_) => {
            m.thock(0.46, 1.0 + f32::from(step) * 0.02, 0.85, 0.0);
            m.note_at(&TONE, in_tune(pitch(n.min(14) - 5), way.chord), 0.14, 0.55, 0.0);
        }
        Cue::No => m.key(&CLICK, 0.55, 1.0, 0.26, 0.0, 0.0),
        Cue::Burst => {
            m.thump(0.7);
            for i in 0..7 {
                let i = i as f32;
                m.thock(0.42 - 0.03 * i, 1.0 + i * 0.035, 0.8, 0.02 + i * 0.047);
            }
            m.chord(&[0, 2, 4, 5, 7], 0.06, 0.06, 0.22);
        }
        Cue::Slam => m.slam(),
        Cue::Build => {
            m.slam();
            m.level = 0.57;
            m.chord(&[0, 2, 4, 5], 0.1, 0.08, 0.24);
        }
        Cue::Double => {
            m.click(0.36, 1.0);
            m.chord(&[0, 1, 2, 4], 0.02, 0.06, 0.22);
        }
        Cue::Page => {
            m.slam();
            m.level = 0.57;
            m.chord(&[0, 2, 4, 5, 7, 8, 9], 0.12, 0.07, 0.22);
        }
        Cue::Drip(_) => m.note(&SOFT_NOTE, [7, 5, 8, 6, 9, 4][usize::from(step % 6)], 0.07, 0.8, 0.0),
        Cue::Hello => {
            m.note(&SOFT_NOTE, 2, 0.22, 0.4, 0.0);
            m.note(&SOFT_NOTE, 5, 0.22, 0.4, 0.09);
        }
    }
    m.done(gain)
}

//! The instruments: one note's sound, added to a bus. All worked out from
//! waves, noise and plucked delay lines.

use std::f32::consts::TAU;

use super::super::tune::{Inst, Kick};
use super::{Note, Part, Sounds, RATE};

fn hertz(pitch: f32) -> f32 {
    440.0 * 2f32.powf((pitch - 69.0) / 12.0)
}

/// Noise, the same every time.
pub struct Hiss(pub u32);

impl Hiss {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Takes the edge off a jump in a saw or square, so it doesn't ring false.
fn smooth(phase: f32, turn: f32) -> f32 {
    if phase < turn {
        let t = phase / turn;
        2.0 * t - t * t - 1.0
    } else if phase > 1.0 - turn {
        let t = (phase - 1.0) / turn;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

fn saw(phase: f32, turn: f32) -> f32 {
    2.0 * phase - 1.0 - smooth(phase, turn)
}

fn square(phase: f32, turn: f32) -> f32 {
    let naive = if phase < 0.5 { 1.0 } else { -1.0 };
    naive + smooth(phase, turn) - smooth((phase + 0.5).fract(), turn)
}

fn sine(phase: f32) -> f32 {
    (TAU * phase).sin()
}

/// A resonant filter (state variable). `set` it, then feed it.
#[derive(Clone, Copy, Default)]
pub struct Filter {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    one: f32,
    two: f32,
}

impl Filter {
    pub fn set(&mut self, hz: f32, q: f32) {
        let g = (std::f32::consts::PI * hz.clamp(30.0, RATE as f32 * 0.45) / RATE as f32).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// (low, band, high)
    pub fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let v3 = x - self.two;
        let v1 = self.a1 * self.one + self.a2 * v3;
        let v2 = self.two + self.a2 * self.one + self.a3 * v3;
        self.one = 2.0 * v1 - self.one;
        self.two = 2.0 * v2 - self.two;
        (v2, v1, x - self.k * v1 - v2)
    }
}

/// How loud each player is, how long it takes to speak and to stop, how fast
/// it fades while held (seconds, 0: not at all), and how long it can ring.
fn shape(by: Sounds, len: f32) -> (f32, f32, f32, f32, f32) {
    match by {
        Sounds::Tone(i) => match i {
            Inst::Supersaw => (0.058, 0.025, 0.15, 2.5, len + 0.15),
            Inst::SoftSaw => (0.061, 0.11, 0.30, 3.0, len + 0.3),
            Inst::Pad => (0.052, 0.15, 0.3, 0.0, len + 0.25),
            Inst::Pluck => (0.145, 0.004, 0.05, 0.18, len.min(0.4) + 0.2),
            Inst::Funk => (0.123, 0.01, 0.05, 0.7, len + 0.05),
            Inst::Marimba => (0.189, 0.003, 0.05, 0.18, 0.55),
            Inst::Acid => (0.317, 0.006, 0.03, 1.2, len + 0.03),
            Inst::Square => (0.087, 0.02, 0.08, 1.5, len + 0.08),
            Inst::Bell => (0.102, 0.004, 0.05, 0.30, len.max(0.9)),
            Inst::Glass => (0.116, 0.004, 0.08, 0.55, len.max(1.2)),
            Inst::Organ => (0.072, 0.01, 0.05, 0.8, len + 0.05),
            Inst::Strings => (0.072, 0.13, 0.35, 0.0, len + 0.35),
            Inst::Spicc => (0.123, 0.008, 0.04, 0.11, 0.3),
            Inst::Cello => (0.123, 0.07, 0.2, 0.0, len + 0.2),
            Inst::Pizz => (0.290, 0.001, 0.05, 0.0, 0.6),
            Inst::Harp => (0.217, 0.001, 0.2, 0.0, 1.4),
            Inst::Kalimba => (0.174, 0.002, 0.05, 0.35, 0.9),
            Inst::Piano => (0.160, 0.004, 0.15, 1.1, len.max(0.5) + 0.15),
            Inst::Felt => (0.174, 0.008, 0.2, 1.2, len.max(0.6) + 0.2),
            Inst::Rhodes => (0.123, 0.006, 0.12, 1.3, len.max(0.4) + 0.12),
            Inst::Brass => (0.113, 0.035, 0.12, 0.0, len + 0.12),
            Inst::Horn => (0.123, 0.09, 0.2, 0.0, len + 0.2),
            Inst::Choir => (0.123, 0.2, 0.4, 0.0, len + 0.4),
            Inst::Flute => (0.102, 0.06, 0.12, 0.0, len + 0.12),
            // The basses.
            Inst::Sub => (0.310, 0.008, 0.04, 2.5, len + 0.04),
            Inst::Reese => (0.135, 0.006, 0.04, 2.0, len + 0.04),
            Inst::SawBass => (0.095, 0.006, 0.04, 2.0, len + 0.04),
            Inst::PluckBass => (0.155, 0.004, 0.04, 0.8, len + 0.04),
            Inst::Upright => (0.161, 0.008, 0.06, 0.9, len + 0.06),
            Inst::Boom => (0.464, 0.004, 0.08, 1.0, len + 0.08),
        },
        Sounds::Kick(k) => match k {
            Kick::Punch => (0.508, 0.001, 0.05, 0.0, 0.42),
            Kick::Thud => (0.426, 0.004, 0.05, 0.0, 0.36),
            Kick::Long => (0.492, 0.001, 0.08, 0.0, 0.6),
            Kick::Rumble => (0.406, 0.001, 0.08, 0.0, 0.5),
        },
        Sounds::Heart => (0.294, 0.006, 0.05, 0.10, 0.35),
        Sounds::Snare => (0.413, 0.001, 0.02, 0.08, 0.26),
        Sounds::Clap => (0.459, 0.001, 0.02, 0.07, 0.24),
        Sounds::Hat => (0.277, 0.001, 0.01, 0.022, 0.07),
        Sounds::OpenHat => (0.277, 0.002, 0.04, 0.10, 0.24),
        Sounds::Shaker => (0.252, 0.012, 0.03, 0.04, 0.09),
        Sounds::Ride => (0.050, 0.001, 0.05, 0.28, 0.55),
        Sounds::Crash => (0.102, 0.004, 0.2, 0.5, 1.5),
        Sounds::Tom => (0.30, 0.002, 0.04, 0.14, 0.35),
        Sounds::Snap => (0.413, 0.001, 0.01, 0.025, 0.09),
        Sounds::Rim => (0.321, 0.001, 0.01, 0.012, 0.05),
        Sounds::Taiko => (0.38, 0.002, 0.05, 0.16, 0.45),
        Sounds::Timp => (0.30, 0.002, 0.08, 0.24, 0.6),
        Sounds::CongaHigh | Sounds::CongaLow => (0.17, 0.001, 0.02, 0.06, 0.16),
        Sounds::Tamb => (0.202, 0.004, 0.02, 0.05, 0.14),
        Sounds::Brush => (0.252, 0.02, 0.05, 0.07, 0.2),
        Sounds::Riser => (0.07, 0.5, 0.02, 0.0, len),
        Sounds::Faller => (0.06, 0.005, 0.3, 0.6, len),
        Sounds::Boom => (0.42, 0.002, 0.2, 0.4, 1.4),
        Sounds::Wind => (0.040, 1.0, 1.0, 0.0, len),
    }
}

/// Seven saws a little apart: the wide sound.
const APART: [f32; 7] = [-0.0185, -0.0112, -0.0038, 0.0, 0.0041, 0.0109, 0.0180];
/// Four players in a string section.
const BOWS: [f32; 4] = [-0.0075, -0.004, 0.0042, 0.0076];

/// Move a phase on, keeping it under one.
fn turned(phase: &mut f32, by: f32) -> f32 {
    let now = *phase;
    *phase = (*phase + by).fract();
    now
}

/// Add one note to its bus.
pub(super) fn play(out: &mut [f32], from: usize, len: f32, note: &Note, hiss: &mut Hiss) {
    let rate = RATE as f32;
    let (mut gain, mut attack, release, fade, seconds) = shape(note.by, len);
    // Tunes are asked to speak more gently than chords need to.
    if matches!(note.part, Part::Lead | Part::Lead2) {
        gain *= 1.5;
        if matches!(note.by, Sounds::Tone(Inst::Strings | Inst::Choir | Inst::SoftSaw)) {
            attack = 0.05;
        }
    }
    // The cue has to be heard over the band.
    if note.part == Part::Cue {
        gain *= 1.3;
        attack = attack.min(0.01);
    }
    let total = (seconds * rate) as usize;
    let (attack, release) = ((attack * rate).min(total as f32 * 0.6), (release * rate).max(1.0));
    let shrink = if fade > 0.0 { (-1.0 / (fade * rate)).exp() } else { 1.0 };
    let mut level = gain * note.loud;

    let pitch = note.pitch as f32 + note.cents / 100.0;
    let goal = hertz(pitch) / rate;
    let mut turn = goal;
    let start = note.from.map_or(goal, |p| hertz(p as f32) / rate);
    let mut phases = [0.0f32; 7];
    if let Sounds::Tone(Inst::Supersaw | Inst::SoftSaw | Inst::Reese | Inst::Strings | Inst::Spicc | Inst::Brass | Inst::Horn | Inst::Choir) = note.by {
        phases.iter_mut().for_each(|p| *p = hiss.next() * 0.5 + 0.5);
    }
    // A plucked string: a loop of noise that mellows as it goes round.
    let mut string = Vec::new();
    if let Sounds::Tone(Inst::Pizz | Inst::Harp) = note.by {
        let mut held = 0.0;
        string = (0..(1.0 / goal) as usize).map(|_| {
            held += (hiss.next() - held) * 0.5;
            held * 1.6
        }).collect();
    }
    let (mut one, mut two) = (Filter::default(), Filter::default());
    let mut vibrato = 0.0f32;
    for (i, sample) in out.iter_mut().skip(from).take(total).enumerate() {
        let n = i as f32;
        let t = n / rate;
        let edge = (n / attack).min(1.0) * ((total - i) as f32 / release).min(1.0);
        // Filters and slides move slowly enough to be set now and then.
        let settle = i % 16 == 0;
        if settle {
            if note.from.is_some() {
                turn = start + (goal - start) * (t / 0.07).min(1.0);
            }
            // Vibrato arrives once a note has been held a moment.
            vibrato = 1.0 + 0.004 * sine(5.3 * t) * ((t - 0.2) / 0.25).clamp(0.0, 1.0);
        }
        let step = turn * vibrato;
        let wave = match note.by {
            Sounds::Tone(inst) => match inst {
                Inst::Supersaw | Inst::SoftSaw => {
                    let mut sum = 0.0;
                    for (p, apart) in phases.iter_mut().zip(APART) {
                        let s = turn * (1.0 + apart);
                        sum += saw(turned(p, s), s);
                    }
                    if settle {
                        let bright = if inst == Inst::SoftSaw { 1100.0 + 1300.0 * (t / 0.6).min(1.0) } else { 2200.0 + 2200.0 * (-t / 0.25).exp() };
                        one.set(bright * (1.0 + 0.15 * sine(0.3 * t)), 0.7);
                    }
                    one.run(sum * 0.6).0
                }
                Inst::Strings | Inst::Spicc => {
                    let mut sum = 0.0;
                    for (p, apart) in phases.iter_mut().zip(BOWS) {
                        let s = step * (1.0 + apart);
                        sum += saw(turned(p, s), s);
                    }
                    if settle {
                        one.set((1600.0 + 3.0 * hertz(pitch)).min(4000.0) * (1.0 + 0.1 * sine(0.25 * t)), 0.6);
                    }
                    one.run(sum * 0.6).0
                }
                Inst::Cello => {
                    if i == 0 {
                        one.set(1100.0, 0.7);
                        two.set(420.0, 2.0);
                    }
                    let raw = saw(phases[0], step) + 0.3 * square(phases[1], step);
                    turned(&mut phases[0], step);
                    turned(&mut phases[1], step);
                    one.run(raw).0 + 0.4 * two.run(raw).1
                }
                Inst::Pizz | Inst::Harp => {
                    let size = string.len();
                    let here = i % size;
                    let next = string[(here + 1) % size];
                    let out = string[here];
                    let keep = if inst == Inst::Pizz { 0.988 } else { 0.997 };
                    string[here] = (out + next) * 0.5 * keep;
                    out
                }
                Inst::Kalimba => sine(turned(&mut phases[0], turn)) + 0.18 * sine(turned(&mut phases[1], turn * 3.0)) * (-t / 0.05).exp(),
                Inst::Piano | Inst::Felt => {
                    let partials = if inst == Inst::Piano { 6 } else { 4 };
                    let mut sum = 0.0;
                    let first = turned(&mut phases[0], turn);
                    let second = turned(&mut phases[1], turn * 1.0009);
                    for k in 1..=partials {
                        let k = k as f32;
                        sum += (sine(first * k) + sine(second * k)) * 0.5 / k * (-t * (k - 1.0) * 1.1).exp();
                    }
                    if i == 0 {
                        one.set(700.0, 0.7);
                    }
                    let thump = if t < 0.01 { one.run(hiss.next()).0 * 0.6 } else { 0.0 };
                    sum + thump
                }
                Inst::Rhodes => {
                    let bend = 1.1 * (-t / 0.3).exp() * sine(turned(&mut phases[1], turn));
                    sine(turned(&mut phases[0], turn) + bend / TAU) * (1.0 + 0.12 * sine(4.5 * t))
                }
                Inst::Brass | Inst::Horn => {
                    // Scoops up into the note.
                    let s = step * (1.0 - 0.017 * (1.0 - (t / 0.04).min(1.0)));
                    let mut sum = 0.0;
                    for (p, apart) in phases.iter_mut().zip([-0.004, 0.0, 0.0045]) {
                        let s = s * (1.0 + apart);
                        sum += saw(turned(p, s), s);
                    }
                    if settle {
                        let top = if inst == Inst::Horn { 900.0 } else { 3200.0 };
                        let swell = (t / 0.08).min(1.0);
                        one.set(350.0 + (top - 350.0) * swell * (0.7 + 0.3 * (-t / 0.4).exp()), 0.8);
                    }
                    one.run(sum * 0.7).0
                }
                Inst::Choir => {
                    let mut sum = 0.0;
                    for (p, apart) in phases.iter_mut().zip([-0.006, 0.0, 0.0065]) {
                        let s = step * (1.0 + apart);
                        sum += saw(turned(p, s), s);
                    }
                    if i == 0 {
                        // An open "ah".
                        one.set(650.0, 4.0);
                        two.set(1080.0, 5.0);
                    }
                    let voice = sum * 0.5 + hiss.next() * 0.04;
                    one.run(voice).1 * 0.5 + two.run(voice).1 * 0.3 + sine(turned(&mut phases[3], step)) * 0.3
                }
                Inst::Flute => {
                    if i == 0 {
                        one.set(hertz(pitch) * 2.0, 2.0);
                    }
                    let p = turned(&mut phases[0], step);
                    sine(p) + 0.08 * sine(2.0 * p) + 0.12 * one.run(hiss.next()).1
                }
                Inst::Pad => sine(turned(&mut phases[0], turn)) + sine(turned(&mut phases[1], turn * 1.004)) + 0.2 * sine(2.0 * phases[0]),
                Inst::Pluck => {
                    if settle {
                        one.set(700.0 + 3600.0 * (-t / 0.06).exp() + 1.5 * hertz(pitch), 0.9);
                    }
                    one.run(saw(turned(&mut phases[0], turn), turn)).0
                }
                Inst::Funk => {
                    if settle {
                        one.set(1300.0 + 2400.0 * (-t / 0.1).exp(), 1.6);
                    }
                    let raw = square(turned(&mut phases[0], step), step) * 0.6 + saw(turned(&mut phases[1], step * 1.005), step) * 0.45;
                    one.run(raw).0
                }
                Inst::Marimba => {
                    let p = turned(&mut phases[0], turn);
                    sine(p) + 0.25 * sine(4.0 * p) * (-t / 0.025).exp()
                }
                Inst::Acid => {
                    if settle {
                        let base = 150.0 + 700.0 * note.open * note.open;
                        one.set((base + (250.0 + 900.0 * note.open) * (-t / 0.09).exp()).min(1800.0), 3.0);
                    }
                    (one.run(saw(turned(&mut phases[0], turn), turn)).0 * 1.4).tanh()
                }
                Inst::Square => {
                    if settle {
                        one.set(1800.0 + 1600.0 * (-t / 0.12).exp(), 0.7);
                    }
                    one.run(square(turned(&mut phases[0], step), step)).0
                }
                Inst::Bell => {
                    let p = turned(&mut phases[0], turn);
                    sine(p) + 0.22 * sine(turned(&mut phases[1], turn * 2.76)) * (-t / 0.18).exp()
                }
                Inst::Glass => {
                    let bend = 1.0 * (-t / 0.25).exp() * sine(turned(&mut phases[1], turn * 2.0));
                    sine(turned(&mut phases[0], turn) + bend / TAU)
                }
                Inst::Organ => {
                    let p = turned(&mut phases[0], step);
                    sine(p) + 0.5 * sine(2.0 * p) + 0.25 * sine(3.0 * p)
                }
                // Three layers: the sub you feel, its own overtones pushed out
                // so small speakers have it too, and each one's own colour.
                Inst::Sub | Inst::Reese | Inst::SawBass | Inst::PluckBass | Inst::Upright | Inst::Boom => {
                    let drop = if inst == Inst::Boom { 1.0 + (-t / 0.025).exp() } else { 1.0 };
                    let p = turned(&mut phases[0], turn * drop);
                    let sub = sine(p);
                    let grit = (2.5 * sine(2.0 * p)).tanh() * 0.22 + (3.0 * sub).tanh() * 0.18;
                    let colour = match inst {
                        Inst::Reese => {
                            if settle {
                                one.set(330.0 + 250.0 * sine(0.35 * t).abs(), 1.1);
                            }
                            let pair = saw(turned(&mut phases[1], turn * 1.982), turn * 2.0) + saw(turned(&mut phases[2], turn * 2.018), turn * 2.0);
                            one.run(pair * 0.5).0 * 0.45
                        }
                        Inst::Sub => 0.0,
                        Inst::Upright => {
                            if settle {
                                one.set(180.0 + 900.0 * (-t / 0.03).exp(), 0.9);
                            }
                            one.run(saw(turned(&mut phases[1], turn * 2.0), turn * 2.0)).0 * 0.45
                        }
                        _ => {
                            if settle {
                                let snap = if inst == Inst::PluckBass { 800.0 } else { 550.0 };
                                one.set(220.0 + snap * (-t / 0.08).exp(), 1.1);
                            }
                            one.run(saw(turned(&mut phases[1], turn * 2.0), turn * 2.0)).0 * 0.5
                        }
                    };
                    0.85 * sub + grit + colour
                }
            },
            Sounds::Kick(kind) => {
                // Falls from 200 Hz to 48, driven so that it grows overtones.
                let low = if kind == Kick::Thud { 55.0 } else { 48.0 };
                let cycles = low * t + 150.0 * 0.016 * (1.0 - (-t / 0.016).exp()) + 30.0 * 0.08 * (1.0 - (-t / 0.08).exp());
                let ring = match kind {
                    Kick::Long => 0.24,
                    Kick::Thud => 0.12,
                    _ => 0.17,
                };
                let held = if t < 0.025 { 1.0 } else { (-(t - 0.025) / ring).exp() };
                let drive = if kind == Kick::Thud { 1.2 } else { 1.8 };
                let body = (drive * sine(cycles)).tanh() * held;
                if i == 0 {
                    one.set(2200.0, 1.0);
                }
                let click = if kind != Kick::Thud && t < 0.006 { one.run(hiss.next()).1 * 0.35 } else { 0.0 };
                let tail = if kind == Kick::Rumble { 0.12 * sine(44.0 * t) * (t / 0.1).min(1.0) * (-t / 0.25).exp() } else { 0.0 };
                body + click + tail
            }
            Sounds::Heart => sine(46.0 * t + 60.0 * 0.03 * (1.0 - (-t / 0.03).exp())),
            Sounds::Snare => {
                if i == 0 {
                    one.set(1900.0, 0.7);
                    two.set(6500.0, 0.7);
                }
                let (_, band, high) = one.run(hiss.next());
                two.run(band * 0.9 + high * 0.3).0 + 0.8 * sine(180.0 * t) * (-t / 0.05).exp()
            }
            Sounds::Clap => {
                if i == 0 {
                    one.set(1300.0, 1.3);
                }
                // Three hands, not quite together.
                let burst = if t < 0.033 { (-(t % 0.011) / 0.004).exp() } else { 0.8 };
                one.run(hiss.next()).1 * burst * 2.0
            }
            Sounds::Hat | Sounds::OpenHat | Sounds::Crash => {
                if i == 0 {
                    one.set(if note.by == Sounds::Crash { 3500.0 } else { 5500.0 }, 0.7);
                    two.set(if note.by == Sounds::Crash { 6500.0 } else { 8500.0 }, 0.7);
                }
                two.run(one.run(hiss.next()).2).0
            }
            Sounds::Shaker | Sounds::Tamb => {
                if i == 0 {
                    one.set(if note.by == Sounds::Tamb { 6000.0 } else { 4800.0 }, 1.5);
                }
                one.run(hiss.next()).1 * 1.6
            }
            Sounds::Ride => {
                if i == 0 {
                    one.set(3800.0, 0.8);
                    two.set(6000.0, 0.7);
                }
                let metal: f32 = [2710.0, 3620.0, 4730.0].iter().map(|f| if (t * f).fract() < 0.5 { 0.5 } else { -0.5 }).sum();
                two.run(one.run(metal + hiss.next() * 0.4).2).0
            }
            Sounds::Tom => sine(95.0 * t + 70.0 * 0.05 * (1.0 - (-t / 0.05).exp())),
            Sounds::Taiko => {
                if i == 0 {
                    one.set(420.0, 0.9);
                }
                let skin = sine(62.0 * t + 80.0 * 0.03 * (1.0 - (-t / 0.03).exp()));
                (1.5 * skin).tanh() + one.run(hiss.next()).1 * 1.2 * (-t / 0.02).exp()
            }
            Sounds::Timp => {
                let f = hertz(note.pitch as f32);
                let cycles = f * t + 0.5 * f * 0.03 * (1.0 - (-t / 0.03).exp());
                sine(cycles) + 0.4 * sine(1.5 * cycles) * (-t / 0.1).exp()
            }
            Sounds::CongaHigh | Sounds::CongaLow => {
                let f = if note.by == Sounds::CongaHigh { 250.0 } else { 175.0 };
                sine(f * t + f * 0.3 * 0.012 * (1.0 - (-t / 0.012).exp()))
            }
            Sounds::Brush => {
                if i == 0 {
                    one.set(1400.0, 0.8);
                }
                one.run(hiss.next()).1 * 1.4
            }
            Sounds::Snap => {
                if i == 0 {
                    one.set(1700.0, 3.0);
                }
                one.run(hiss.next()).1 * 1.5
            }
            Sounds::Rim => sine(1150.0 * t) * 0.7 + sine(460.0 * t) * 0.5,
            Sounds::Riser | Sounds::Faller => {
                let way = if note.by == Sounds::Riser { n / total as f32 } else { 1.0 - n / total as f32 };
                if settle {
                    one.set(250.0 * 2f32.powf(4.0 * way), 1.6);
                }
                one.run(hiss.next()).1 * if note.by == Sounds::Riser { way * way * 1.4 } else { way }
            }
            Sounds::Boom => {
                if i == 0 {
                    one.set(900.0, 0.7);
                }
                sine(38.0 * t + 50.0 * 0.12 * (1.0 - (-t / 0.12).exp())) + one.run(hiss.next()).0 * 0.35 * (-t / 0.15).exp()
            }
            Sounds::Wind => {
                if settle {
                    one.set(450.0 + 300.0 * sine(0.13 * t) + 150.0 * sine(0.37 * t), 2.5);
                }
                one.run(hiss.next()).1 * (0.75 + 0.25 * sine(0.21 * t))
            }
        };
        *sample += wave * level * edge;
        level *= shrink;
    }
}

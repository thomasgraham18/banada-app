//! Polar Pulse's band: plays a Night's tunes from the same grid its
//! obstacles are on. Everything is worked out here, note by note; there are
//! no recordings. A whole Night becomes one stretch of samples, so the
//! sound card keeps the beat.
//!
//! `notes` says who plays what when; `play` makes one note's sound into its
//! bus; `mix` puts the buses together (pump, filter sweeps, echo, room).

use std::f32::consts::TAU;

use super::level::{Night, BAR};
use super::tune::{step, Inst, Tune, STEPS};
use super::world::CELL;

/// Samples a second, one channel.
pub const RATE: u32 = 32_000;
/// How much is left to ring after the last bar, in seconds.
const TAIL: f32 = 1.5;
/// Cells (eighths) in a group.
const GROUP: usize = 4 * BAR;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Lead,
    Lead2,
    Acid,
    Chord,
    Bass,
    Arp,
    /// Rings on every cue: the hops are part of the tune.
    Cue,
    Drum,
    Fx,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sounds {
    Tone(Inst),
    Kick,
    Heart,
    Snare,
    Clap,
    Hat,
    OpenHat,
    Shaker,
    Ride,
    Crash,
    Tom,
    Snap,
    Rim,
    /// Noise that climbs into the next part, and one that falls away.
    Riser,
    Faller,
    Boom,
    Wind,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Note {
    part: Part,
    by: Sounds,
    /// In cells (eighths).
    at: f32,
    len: f32,
    /// As a MIDI number (drums have none).
    pitch: i32,
    /// The pitch it slides in from.
    from: Option<i32>,
    loud: f32,
    /// How open its filter is, 0 to 1.
    open: f32,
}

impl Note {
    fn new(part: Part, by: Sounds, at: f32, len: f32, pitch: i32) -> Note {
        Note { part, by, at, len, pitch, from: None, loud: 1.0, open: 0.5 }
    }
}

/// The cells a sixteenth step of a group starts at, with the swing.
fn at(group: usize, step: usize, swing: f32) -> f32 {
    (group * GROUP) as f32 + step as f32 / 2.0 + if step % 2 == 1 { swing / 2.0 } else { 0.0 }
}

/// A chord high in the key is played from below, or it would squeal.
fn down(chord_root: i32) -> i32 {
    if chord_root > 6 { 12 } else { 0 }
}

/// A melody lane's notes: (step, how many steps it rings, scale step, slides in).
fn melody(lane: &[u8]) -> Vec<(usize, usize, i32, bool)> {
    let mut out: Vec<(usize, usize, i32, bool)> = vec![];
    let mut ringing = false;
    let mut slide = false;
    for (i, c) in lane.iter().enumerate() {
        match (step(*c), c) {
            (Some(s), _) => {
                if let Some(last) = out.last_mut().filter(|_| ringing) {
                    last.1 = i - last.0;
                }
                out.push((i, lane.len() - i, s, slide));
                (ringing, slide) = (true, false);
            }
            (None, b'-') => {
                if let Some(last) = out.last_mut().filter(|_| ringing) {
                    last.1 = i - last.0;
                }
                (ringing, slide) = (false, false);
            }
            (None, b'_') => slide = ringing,
            _ => {}
        }
    }
    out
}

/// A chord-tone or stab lane's hits: (step, how many steps, character).
fn hits(lane: &[u8]) -> Vec<(usize, usize, u8)> {
    lane.iter()
        .enumerate()
        .filter(|(_, c)| !matches!(c, b'.' | b'_'))
        .map(|(i, c)| (i, 1 + lane[i + 1..].iter().take_while(|n| **n == b'_').count(), *c))
        .collect()
}

/// Everything one group plays.
fn group_notes(night: &Night, group: usize, tune: &Tune, out: &mut Vec<Note>) {
    let swing = night.echo.swing;
    let pitch = |s: i32| night.key + night.scale[s.rem_euclid(7) as usize] + 12 * s.div_euclid(7);
    let tone = |part, inst, lane: &[u8], octave: i32, out: &mut Vec<Note>| {
        let notes = melody(lane);
        let mut last = None;
        for (i, len, s, slide) in notes {
            let p = pitch(s) + octave;
            let mut note = Note::new(part, Sounds::Tone(inst), at(group, i, swing), len as f32 / 2.0, p);
            note.from = last.filter(|_| slide);
            note.open = tune.open;
            out.push(note);
            last = Some(p);
        }
    };
    tone(Part::Lead, tune.kit.lead, &tune.lead, 12, out);
    tone(Part::Lead2, tune.kit.lead2, &tune.lead2, 12, out);
    tone(Part::Acid, Inst::Acid, &tune.acid, -12, out);

    for bar in 0..4 {
        let Some(chord) = tune.chords.get(bar) else { continue };
        let base = night.key - down(chord.notes[0]);
        let from = bar * STEPS;
        // The chord: held, or stabbed where the lane says.
        let stabs = if tune.chd.is_empty() { vec![(0, STEPS, b'x')] } else { hits(&tune.chd[from..from + STEPS]) };
        for (i, len, c) in stabs {
            for n in &chord.notes {
                let mut note = Note::new(Part::Chord, Sounds::Tone(tune.kit.chords), at(group, from + i, swing), len as f32 / 2.0, base + n);
                note.loud = if c == b'X' { 1.3 } else { 1.0 };
                out.push(note);
            }
        }
        for (lane, part, inst, octave) in [(&tune.bass, Part::Bass, tune.kit.bass, -24), (&tune.arp, Part::Arp, tune.kit.arp, 12)] {
            if lane.is_empty() {
                continue;
            }
            for (i, len, c) in hits(&lane[from..from + STEPS]) {
                if let Some(t) = chord.tone(c, part == Part::Bass) {
                    // Off the beat a little softer, so the beat leads.
                    let mut note = Note::new(part, Sounds::Tone(inst), at(group, from + i, swing), len as f32 / 2.0, base + octave + t);
                    note.loud = if i % 4 == 0 { 1.0 } else { 0.76 };
                    out.push(note);
                }
            }
        }
    }

    for lane in &tune.drums {
        for (i, c) in lane.iter().enumerate() {
            let by = match c {
                b'k' => Sounds::Kick,
                b'b' => Sounds::Heart,
                b's' => Sounds::Snare,
                b'c' => Sounds::Clap,
                b'h' => Sounds::Hat,
                b'o' => Sounds::OpenHat,
                b'q' => Sounds::Shaker,
                b'r' => Sounds::Ride,
                b'C' => Sounds::Crash,
                b't' => Sounds::Tom,
                b'n' => Sounds::Snap,
                b'm' => Sounds::Rim,
                _ => continue,
            };
            let mut note = Note::new(Part::Drum, by, at(group, i, swing), 0.5, 0);
            note.loud = if i % 2 == 1 { 0.7 } else { 1.0 };
            out.push(note);
        }
    }

    let start = (group * GROUP) as f32;
    let whole = GROUP as f32;
    if tune.hit {
        out.push(Note::new(Part::Fx, Sounds::Boom, start, 4.0, 0));
        out.push(Note::new(Part::Drum, Sounds::Crash, start, 0.5, 0));
    }
    if tune.under {
        out.push(Note::new(Part::Fx, Sounds::Faller, start, 8.0, 0));
    }
    if tune.wind {
        out.push(Note::new(Part::Fx, Sounds::Wind, start, whole, 0));
    }
    if tune.rise {
        // Two bars: noise climbs while a snare roll goes eighths, sixteenths,
        // then twice as fast again.
        out.push(Note::new(Part::Fx, Sounds::Riser, start + whole - 16.0, 16.0, 0));
        let roll = (0..8).map(|i| i as f32).chain((0..8).map(|i| 8.0 + i as f32 / 2.0)).chain((0..16).map(|i| 12.0 + i as f32 / 4.0));
        for r in roll {
            let mut note = Note::new(Part::Drum, Sounds::Snare, start + whole - 16.0 + r, 0.25, 0);
            note.loud = 0.25 + 0.7 * r / 16.0;
            out.push(note);
        }
    }
}

fn tune_of(night: &Night, group: usize) -> &Tune {
    &night.tunes[night.song[group.min(night.song.len() - 1)]]
}

/// Everything the band plays, in no particular order.
fn notes(night: &Night) -> Vec<Note> {
    let mut out = vec![];
    for group in 0..night.song.len() {
        group_notes(night, group, tune_of(night, group), &mut out);
    }
    for cue in &night.cues {
        let cell = *cue as usize / CELL as usize;
        let tune = tune_of(night, cell / GROUP);
        // Up and down the chord, bar by bar.
        let tone = tune.chords.get(cell / BAR % 4).map_or(0, |c| c.notes[cell / 2 % 3]);
        out.push(Note::new(Part::Cue, Sounds::Tone(tune.kit.cue), cell as f32, 2.0, night.key + 24 + tone.rem_euclid(12)));
    }
    out
}

fn hertz(pitch: f32) -> f32 {
    440.0 * 2f32.powf((pitch - 69.0) / 12.0)
}

/// Noise, the same every time.
struct Hiss(u32);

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

/// A resonant filter (state variable). `set` it, then feed it.
#[derive(Clone, Copy, Default)]
struct Filter {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    one: f32,
    two: f32,
}

impl Filter {
    fn set(&mut self, hz: f32, q: f32) {
        let g = (std::f32::consts::PI * hz.clamp(30.0, RATE as f32 * 0.45) / RATE as f32).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// (low, band, high)
    fn run(&mut self, x: f32) -> (f32, f32, f32) {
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
            Inst::Supersaw => (0.052, 0.012, 0.12, 2.5, len + 0.12),
            Inst::SoftSaw => (0.052, 0.09, 0.30, 3.0, len + 0.3),
            Inst::Pad => (0.045, 0.12, 0.25, 0.0, len + 0.2),
            Inst::Pluck => (0.14, 0.002, 0.05, 0.16, len.min(0.4) + 0.2),
            Inst::Funk => (0.11, 0.004, 0.04, 0.6, len + 0.04),
            Inst::Marimba => (0.15, 0.002, 0.05, 0.14, 0.45),
            Inst::Acid => (0.105, 0.003, 0.02, 1.2, len + 0.02),
            Inst::Reese => (0.085, 0.008, 0.05, 2.0, len + 0.05),
            Inst::SawBass => (0.078, 0.004, 0.03, 0.5, len + 0.03),
            Inst::Sub => (0.125, 0.006, 0.05, 1.5, len + 0.05),
            Inst::PluckBass => (0.145, 0.003, 0.04, 0.6, len + 0.04),
            Inst::Square => (0.075, 0.008, 0.06, 1.5, len + 0.06),
            Inst::Bell => (0.11, 0.002, 0.05, 0.30, len.max(0.9)),
            Inst::Glass => (0.11, 0.002, 0.08, 0.55, len.max(1.2)),
            Inst::Organ => (0.07, 0.004, 0.03, 0.8, len + 0.03),
        },
        Sounds::Kick => (0.345, 0.001, 0.02, 0.11, 0.35),
        Sounds::Heart => (0.34, 0.004, 0.05, 0.09, 0.3),
        Sounds::Snare => (0.24, 0.001, 0.02, 0.07, 0.24),
        Sounds::Clap => (0.30, 0.001, 0.02, 0.07, 0.24),
        Sounds::Hat => (0.12, 0.001, 0.01, 0.022, 0.07),
        Sounds::OpenHat => (0.11, 0.002, 0.04, 0.11, 0.26),
        Sounds::Shaker => (0.085, 0.012, 0.03, 0.04, 0.09),
        Sounds::Ride => (0.038, 0.001, 0.05, 0.30, 0.6),
        Sounds::Crash => (0.12, 0.002, 0.2, 0.55, 1.6),
        Sounds::Tom => (0.28, 0.002, 0.04, 0.12, 0.3),
        Sounds::Snap => (0.26, 0.001, 0.01, 0.025, 0.09),
        Sounds::Rim => (0.20, 0.001, 0.01, 0.012, 0.05),
        Sounds::Riser => (0.13, 0.5, 0.02, 0.0, len),
        Sounds::Faller => (0.10, 0.005, 0.3, 0.6, len),
        Sounds::Boom => (0.38, 0.002, 0.2, 0.35, 1.4),
        Sounds::Wind => (0.055, 1.0, 1.0, 0.0, len),
    }
}

/// Seven saws a little apart: the wide sound.
const APART: [f32; 7] = [-0.0185, -0.0112, -0.0038, 0.0, 0.0041, 0.0109, 0.0180];

/// Add one note to its bus.
fn play(out: &mut [f32], from: usize, len: f32, note: &Note, hiss: &mut Hiss) {
    let rate = RATE as f32;
    let (gain, attack, release, fade, seconds) = shape(note.by, len);
    let total = (seconds * rate) as usize;
    let (attack, release) = ((attack * rate).min(total as f32 * 0.6), (release * rate).max(1.0));
    let shrink = if fade > 0.0 { (-1.0 / (fade * rate)).exp() } else { 1.0 };
    let mut level = gain * note.loud;

    let pitch = note.pitch as f32;
    let mut turn = hertz(pitch) / rate;
    let start = note.from.map_or(turn, |p| hertz(p as f32) / rate);
    let mut phases = [0.0f32; 7];
    if matches!(note.by, Sounds::Tone(Inst::Supersaw | Inst::SoftSaw | Inst::Reese)) {
        phases.iter_mut().for_each(|p| *p = hiss.next() * 0.5 + 0.5);
    }
    let (mut filter, mut air) = (Filter::default(), Filter::default());
    for (i, sample) in out.iter_mut().skip(from).take(total).enumerate() {
        let n = i as f32;
        let t = n / rate;
        let edge = (n / attack).min(1.0) * ((total - i) as f32 / release).min(1.0);
        // Filters and slides move slowly enough to be set now and then.
        let settle = i % 16 == 0;
        if note.from.is_some() && settle {
            let slid = (t / 0.07).min(1.0);
            turn = start + (hertz(pitch) / rate - start) * slid;
        }
        let wave = match note.by {
            Sounds::Tone(inst) => match inst {
                Inst::Supersaw | Inst::SoftSaw => {
                    let mut sum = 0.0;
                    for (p, apart) in phases.iter_mut().zip(APART) {
                        let step = turn * (1.0 + apart);
                        sum += saw(*p, step);
                        *p += step;
                        if *p >= 1.0 {
                            *p -= 1.0;
                        }
                    }
                    if settle {
                        let bright = if inst == Inst::SoftSaw { 1600.0 + 1800.0 * (t / 0.6).min(1.0) } else { 3200.0 + 4200.0 * (-t / 0.25).exp() };
                        filter.set(bright, 0.8);
                    }
                    filter.run(sum * 0.6).0
                }
                Inst::Pad => (TAU * phases[0]).sin() + (TAU * phases[1]).sin() + 0.25 * (TAU * 2.0 * phases[0]).sin(),
                Inst::Pluck => {
                    if settle {
                        filter.set(500.0 + 7000.0 * (-t / 0.05).exp() + 2.0 * hertz(pitch), 1.4);
                    }
                    filter.run(saw(phases[0], turn)).0
                }
                Inst::Funk => {
                    if settle {
                        filter.set(900.0 + 3800.0 * (-t / 0.09).exp(), 2.6);
                    }
                    filter.run(square(phases[0], turn) * 0.7 + saw(phases[1], turn * 1.005) * 0.4).0
                }
                Inst::Marimba => (TAU * phases[0]).sin() + 0.45 * (TAU * 4.0 * phases[0]).sin() * (-t / 0.025).exp() + 0.15 * (TAU * 10.0 * phases[0]).sin() * (-t / 0.008).exp(),
                Inst::Acid => {
                    if settle {
                        let base = 180.0 + 1800.0 * note.open * note.open;
                        filter.set(base + (600.0 + 3600.0 * note.open) * (-t / 0.09).exp(), 6.0);
                    }
                    (filter.run(saw(phases[0], turn)).0 * 1.3).tanh()
                }
                Inst::Reese => {
                    if settle {
                        filter.set(520.0 + 500.0 * (TAU * 0.7 * t).sin().abs(), 1.3);
                    }
                    let two = saw(phases[0], turn * 0.991) + saw(phases[1], turn * 1.009);
                    filter.run(two * 0.6).0 + 0.7 * (TAU * phases[2]).sin()
                }
                Inst::SawBass => {
                    if settle {
                        filter.set(250.0 + 2400.0 * (-t / 0.08).exp(), 1.5);
                    }
                    0.85 * filter.run(saw(phases[0], turn)).0 + 0.52 * (TAU * phases[1]).sin()
                }
                Inst::Sub => (TAU * phases[0]).sin() + 0.12 * (TAU * 2.0 * phases[0]).sin(),
                Inst::PluckBass => {
                    if settle {
                        filter.set(200.0 + 2500.0 * (-t / 0.04).exp(), 1.2);
                    }
                    (TAU * phases[0]).sin() + 0.6 * filter.run(saw(phases[1], turn * 2.0)).0 * (-t / 0.12).exp()
                }
                Inst::Square => {
                    if settle {
                        filter.set(2600.0 + 2200.0 * (-t / 0.1).exp(), 0.9);
                    }
                    filter.run(square(phases[0], turn)).0
                }
                Inst::Bell => (TAU * phases[0]).sin() + 0.35 * (TAU * phases[1]).sin() * (-t / 0.18).exp() + 0.12 * (TAU * phases[2]).sin() * (-t / 0.06).exp(),
                Inst::Glass => {
                    let bend = 1.8 * (-t / 0.25).exp() * (TAU * phases[1]).sin();
                    (TAU * phases[0] + bend).sin()
                }
                Inst::Organ => {
                    let p = TAU * phases[0];
                    p.sin() + 0.6 * (2.0 * p).sin() + 0.35 * (3.0 * p).sin() + 0.25 * (4.0 * p).sin()
                }
            },
            Sounds::Kick | Sounds::Heart => {
                // From 165 Hz down to 46, with a click in front.
                let body = (TAU * (46.0 * t + 120.0 * 0.028 * (1.0 - (-t / 0.028).exp()))).sin();
                let click = if note.by == Sounds::Kick && t < 0.004 { hiss.next() * 0.6 } else { 0.0 };
                body + click
            }
            Sounds::Snare => {
                if i == 0 {
                    filter.set(2400.0, 0.7);
                }
                let (_, band, high) = filter.run(hiss.next());
                band * 0.9 + high * 0.5 + 0.6 * (TAU * 190.0 * t).sin() * (-t / 0.04).exp()
            }
            Sounds::Clap => {
                if i == 0 {
                    filter.set(1500.0, 1.3);
                }
                // Three hands, not quite together.
                let burst = if t < 0.033 { (-(t % 0.011) / 0.004).exp() } else { 0.8 };
                filter.run(hiss.next()).1 * burst * 2.0
            }
            Sounds::Hat | Sounds::OpenHat | Sounds::Crash => {
                if i == 0 {
                    filter.set(if note.by == Sounds::Crash { 4200.0 } else { 7600.0 }, 0.8);
                }
                filter.run(hiss.next()).2
            }
            Sounds::Shaker => {
                if i == 0 {
                    filter.set(6200.0, 1.5);
                }
                filter.run(hiss.next()).1 * 1.6
            }
            Sounds::Ride => {
                if i == 0 {
                    filter.set(5200.0, 0.8);
                }
                let metal: f32 = [3520.0, 4710.0, 6130.0, 7340.0].iter().map(|f| if (t * f).fract() < 0.5 { 0.5 } else { -0.5 }).sum();
                filter.run(metal + hiss.next() * 0.4).2
            }
            Sounds::Tom => (TAU * (105.0 * t + 70.0 * 0.05 * (1.0 - (-t / 0.05).exp()))).sin(),
            Sounds::Snap => {
                if i == 0 {
                    filter.set(2100.0, 3.0);
                }
                filter.run(hiss.next()).1 * 1.5
            }
            Sounds::Rim => (TAU * 1750.0 * t).sin() * 0.7 + (TAU * 460.0 * t).sin() * 0.5,
            Sounds::Riser | Sounds::Faller => {
                let way = if note.by == Sounds::Riser { n / total as f32 } else { 1.0 - n / total as f32 };
                if settle {
                    filter.set(300.0 * 2f32.powf(4.8 * way), 2.2);
                }
                filter.run(hiss.next()).1 * if note.by == Sounds::Riser { way * way * 1.4 } else { way }
            }
            Sounds::Boom => {
                if i == 0 {
                    filter.set(1800.0, 0.7);
                }
                (TAU * (38.0 * t + 50.0 * 0.12 * (1.0 - (-t / 0.12).exp()))).sin() + filter.run(hiss.next()).0 * 0.35 * (-t / 0.15).exp()
            }
            Sounds::Wind => {
                if settle {
                    air.set(700.0 + 500.0 * (TAU * 0.13 * t).sin() + 250.0 * (TAU * 0.37 * t).sin(), 3.0);
                }
                air.run(hiss.next()).1 * (0.75 + 0.25 * (TAU * 0.21 * t).sin())
            }
        };
        *sample += wave * level * edge;
        level *= shrink;
        // The extra phases are for players with more than one wave.
        match note.by {
            Sounds::Tone(Inst::Bell) => {
                for (p, times) in phases.iter_mut().zip([1.0, 2.76, 5.4]) {
                    *p = (*p + turn * times).fract();
                }
            }
            Sounds::Tone(Inst::Glass) => {
                phases[0] = (phases[0] + turn).fract();
                phases[1] = (phases[1] + turn * 3.5).fract();
            }
            Sounds::Tone(Inst::Pad) => {
                phases[0] = (phases[0] + turn).fract();
                phases[1] = (phases[1] + turn * 1.004).fract();
            }
            Sounds::Tone(Inst::Funk) => {
                phases[0] = (phases[0] + turn).fract();
                phases[1] = (phases[1] + turn * 1.005).fract();
            }
            Sounds::Tone(Inst::Reese) => {
                phases[0] = (phases[0] + turn * 0.991).fract();
                phases[1] = (phases[1] + turn * 1.009).fract();
                phases[2] = (phases[2] + turn).fract();
            }
            Sounds::Tone(Inst::PluckBass) => {
                phases[0] = (phases[0] + turn).fract();
                phases[1] = (phases[1] + turn * 2.0).fract();
            }
            Sounds::Tone(Inst::Supersaw | Inst::SoftSaw) => {}
            Sounds::Tone(Inst::Square) => {
                // A little wobble once the note has settled.
                let wobble = 1.0 + 0.006 * (TAU * 5.5 * t).sin() * (t / 0.3).min(1.0);
                phases[0] = (phases[0] + turn * wobble).fract();
            }
            _ => phases.iter_mut().take(2).for_each(|p| *p = (*p + turn).fract()),
        }
    }
}

/// The buses the notes are played into.
struct Buses {
    drums: Vec<f32>,
    bass: Vec<f32>,
    /// Chords, arp and acid.
    music: Vec<f32>,
    /// Leads and the cues.
    lead: Vec<f32>,
    fx: Vec<f32>,
}

impl Buses {
    fn of(&mut self, part: Part) -> &mut Vec<f32> {
        match part {
            Part::Drum => &mut self.drums,
            Part::Bass => &mut self.bass,
            Part::Chord | Part::Arp | Part::Acid => &mut self.music,
            Part::Lead | Part::Lead2 | Part::Cue => &mut self.lead,
            Part::Fx => &mut self.fx,
        }
    }
}

/// A small room: four ringing delays side by side, then two that smear them.
struct Room {
    combs: [(Vec<f32>, usize, f32); 4],
    passes: [(Vec<f32>, usize); 2],
}

impl Room {
    fn new() -> Room {
        let comb = |n: usize| (vec![0.0; n], 0, 0.0);
        Room { combs: [comb(1116), comb(1277), comb(1422), comb(1557)], passes: [(vec![0.0; 341], 0), (vec![0.0; 113], 0)] }
    }

    fn run(&mut self, x: f32) -> f32 {
        let mut sum = 0.0;
        for (line, at, held) in &mut self.combs {
            let y = line[*at];
            // Highs die first, as in a real room.
            *held = y * 0.7 + *held * 0.3;
            line[*at] = x + *held * 0.82;
            *at = (*at + 1) % line.len();
            sum += y;
        }
        let mut y = sum * 0.25;
        for (line, at) in &mut self.passes {
            let old = line[*at];
            line[*at] = y + old * 0.5;
            *at = (*at + 1) % line.len();
            y = old - y * 0.5;
        }
        y
    }
}

/// How far the music is pushed down at each sample: every kick ducks it, and
/// it swells back over a bit more than an eighth.
fn pump(night: &Night, all: &[Note], cell: f64, total: usize) -> Vec<f32> {
    let mut duck = vec![1.0f32; total];
    let back = (1.5 * cell * f64::from(RATE)) as usize;
    for note in all.iter().filter(|n| n.by == Sounds::Kick) {
        let depth = tune_of(night, note.at as usize / GROUP).duck;
        let from = (f64::from(note.at) * cell * f64::from(RATE)) as usize;
        for (i, gain) in duck.iter_mut().skip(from).take(back).enumerate() {
            let left = 1.0 - i as f32 / back as f32;
            *gain = gain.min(1.0 - depth * left * left);
        }
    }
    duck
}

/// The buses into one: filter sweeps and the pump, then echo, room, and the
/// muffle of being under water.
fn mix(night: &Night, buses: Buses, duck: &[f32], cell: f64) -> Vec<f32> {
    let total = duck.len();
    let group = GROUP as f64 * cell * f64::from(RATE);
    let echo = &night.echo;
    let late = ((f64::from(echo.time) / 2.0 * cell * f64::from(RATE)) as usize).max(1);
    let mut line = vec![0.0f32; late];
    let mut room = Room::new();
    let (mut sweep, mut muffle) = (Filter::default(), Filter::default());
    let mut sweeping = false;
    let (mut under, mut covered) = (false, 0.0f32);
    let mut out = vec![0.0; total];
    for i in 0..total {
        if i % 64 == 0 {
            let here = (i as f64 / group) as usize;
            let tune = tune_of(night, here);
            let through = ((i as f64 / group) - here as f64).min(1.0) as f32;
            sweeping = tune.sweep.is_some();
            if let Some((from, to)) = tune.sweep {
                let open = from + (to - from) * through;
                sweep.set(180.0 * 2f32.powf(6.2 * open), 1.1);
            }
            under = tune.under && here < night.song.len();
            muffle.set(900.0, 0.8);
        }
        let held = duck[i];
        let mut body = buses.music[i] + buses.bass[i];
        if sweeping {
            body = sweep.run(body).0;
        }
        body *= held;
        let lead = buses.lead[i] * (1.0 + held) / 2.0;
        let echoed = line[i % late];
        line[i % late] = lead + echoed * echo.back;
        let wet = room.run(0.6 * lead + 0.3 * buses.music[i] * held + 0.12 * buses.drums[i] + 0.3 * echoed);
        let room_now = if under { echo.reverb * 1.8 + 0.2 } else { echo.reverb };
        let mut all = body + lead + echoed * echo.back * 1.4 + buses.drums[i] + buses.fx[i] * (1.0 + held) / 2.0 + wet * room_now * 2.0;
        // Going under and coming up take a blink, so nothing clicks.
        covered += ((if under { 1.0 } else { 0.0 }) - covered) * 0.004;
        let low = muffle.run(all).0;
        // Down there everything is a little further away too.
        all += (low * 0.88 - all) * covered;
        out[i] = all;
    }
    out
}

fn to_samples(mix: &[f32]) -> Vec<i16> {
    // Softly held back where it gets loud, instead of cut off.
    mix.iter().map(|s| ((s * 1.1).tanh() * 26_000.0) as i16).collect()
}

/// The whole Night's music. Takes a moment: not for the window's thread.
pub fn render(night: &Night) -> Vec<i16> {
    let cell = f64::from(CELL) / night.ticks_a_second();
    let total = ((f64::from(night.len()) / night.ticks_a_second() + f64::from(TAIL)) * f64::from(RATE)) as usize;
    let all = notes(night);
    let empty = || vec![0.0f32; total];
    let mut buses = Buses { drums: empty(), bass: empty(), music: empty(), lead: empty(), fx: empty() };
    let mut hiss = Hiss(0x1234_5678);
    for note in &all {
        let from = (f64::from(note.at) * cell * f64::from(RATE)) as usize;
        play(buses.of(note.part), from, note.len * cell as f32, note, &mut hiss);
    }
    let duck = pump(night, &all, cell, total);
    let mixed = mix(night, buses, &duck, cell);
    to_samples(&mixed)
}

/// Short sounds for what happens in a run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    Crash,
    Pearl,
    Home,
}

#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
pub fn sound(which: Sound) -> Vec<i16> {
    let bells = |pitches: &[i32], gap: f32| -> Vec<Note> {
        pitches.iter().enumerate().map(|(i, p)| Note::new(Part::Cue, Sounds::Tone(Inst::Bell), i as f32 * gap, 0.9, *p)).collect()
    };
    let notes = match which {
        Sound::Crash => vec![
            Note::new(Part::Drum, Sounds::Snare, 0.0, 0.2, 0),
            Note::new(Part::Drum, Sounds::Kick, 0.03, 0.3, 0),
            Note::new(Part::Bass, Sounds::Tone(Inst::SawBass), 0.05, 0.3, 40),
        ],
        Sound::Pearl => bells(&[88, 95], 0.07),
        Sound::Home => bells(&[69, 73, 76, 81, 85, 88], 0.09),
    };
    let mut mix = vec![0.0; (RATE as f32 * 1.4) as usize];
    let mut hiss = Hiss(0x0bad_cafe);
    for n in &notes {
        // Here `at` and `len` are seconds.
        play(&mut mix, (n.at * RATE as f32) as usize, n.len, n, &mut hiss);
    }
    mix.iter_mut().for_each(|s| *s *= if which == Sound::Crash { 1.15 } else { 1.8 });
    to_samples(&mix)
}

#[cfg(test)]
#[path = "synth_tests.rs"]
mod tests;

//! Polar Pulse's band: plays a Night's tunes from the same grid its
//! obstacles are on. Everything is worked out here, note by note; there are
//! no recordings. A whole Night becomes one stretch of samples, so the
//! sound card keeps the beat.
//!
//! `notes` says who plays what when (and in which register); `play`, in
//! `voices.rs`, makes one note's sound into its bus; `mix` puts the buses
//! together in stereo (pump, filter sweeps, chorus, echo, room and hall).

use std::f32::consts::TAU;

use super::level::{Night, BAR};
use super::tune::{step, Inst, Kick, Tune, STEPS};

mod voices;
use voices::{play, Filter, Hiss};
use super::world::CELL;

/// Samples a second on each side.
pub const RATE: u32 = 32_000;
/// Left and right, taking turns.
pub const SIDES: usize = 2;
/// Nothing melodic is written higher than this (A5); it comes down an octave.
const CEILING: i32 = 81;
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
    Kick(Kick),
    Heart,
    Taiko,
    /// Pitched, like the other drums are not.
    Timp,
    CongaHigh,
    CongaLow,
    Tamb,
    Brush,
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
    /// A hair off the pitch, for layers.
    cents: f32,
}

impl Note {
    fn new(part: Part, by: Sounds, at: f32, len: f32, pitch: i32) -> Note {
        Note { part, by, at, len, pitch, from: None, loud: 1.0, open: 0.5, cents: 0.0 }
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

/// Brought down (or up) by octaves until it sits between the two.
fn fold(mut pitch: i32, low: i32, high: i32) -> i32 {
    while pitch > high {
        pitch -= 12;
    }
    while pitch < low {
        pitch += 12;
    }
    pitch
}

/// Which voices hold long enough to be worth doubling an octave under.
fn deep(inst: Inst) -> bool {
    matches!(inst, Inst::Supersaw | Inst::SoftSaw | Inst::Square | Inst::Funk | Inst::Strings | Inst::Choir | Inst::Brass | Inst::Horn | Inst::Felt | Inst::Piano)
}

/// Everything one group plays.
fn group_notes(night: &Night, group: usize, tune: &Tune, out: &mut Vec<Note>) {
    let swing = night.echo.swing;
    let pitch = |s: i32| night.key + night.scale[s.rem_euclid(7) as usize] + 12 * s.div_euclid(7);
    // A high key sings an octave down, or its tunes would squeal.
    let sing = if night.key > 62 { -12 } else { 0 };
    let tone = |part, inst, lane: &[u8], octave: i32, out: &mut Vec<Note>| {
        let notes = melody(lane);
        let mut last = None;
        for (i, len, s, slide) in notes {
            let p = fold(pitch(s) + octave, 24, CEILING);
            let mut note = Note::new(part, Sounds::Tone(inst), at(group, i, swing), len as f32 / 2.0, p);
            note.from = last.filter(|_| slide);
            note.open = tune.open;
            out.push(note);
            // Body: the same line again, an octave under and a hair sharp.
            if part == Part::Lead && deep(inst) && p >= 55 {
                out.push(Note { pitch: p - 12, loud: 0.45, cents: 6.0, from: note.from.map(|f| f - 12), ..note });
            }
            last = Some(p);
        }
    };
    tone(Part::Lead, tune.kit.lead, &tune.lead, sing, out);
    tone(Part::Lead2, tune.kit.lead2, &tune.lead2, sing - 12, out);
    tone(Part::Acid, Inst::Acid, &tune.acid, -24, out);

    for bar in 0..4 {
        let Some(chord) = tune.chords.get(bar) else { continue };
        let base = night.key - down(chord.notes[0]);
        let from = bar * STEPS;
        // Spread wide and low: the root an octave under, the rest close above.
        let voicing: Vec<i32> = std::iter::once(base + chord.notes[0] - 12).chain(chord.notes.iter().map(|n| fold(base + n, 50, 76))).collect();
        // The chord: held, or stabbed where the lane says.
        let stabs = if tune.chd.is_empty() { vec![(0, STEPS, b'x')] } else { hits(&tune.chd[from..from + STEPS]) };
        for (i, len, c) in stabs {
            for p in &voicing {
                let mut note = Note::new(Part::Chord, Sounds::Tone(tune.kit.chords), at(group, from + i, swing), len as f32 / 2.0, *p);
                note.loud = if c == b'X' { 1.3 } else { 1.0 };
                out.push(note);
            }
        }
        if let Some(pad) = tune.kit.pad {
            for p in &voicing {
                out.push(Note::new(Part::Chord, Sounds::Tone(pad), at(group, from, swing), 8.0, *p));
            }
        }
        if !tune.bass.is_empty() {
            // The root down where it is felt (E1 to E2), the rest above it.
            let root = fold(night.key + chord.bass, 28, 39);
            for (i, len, c) in hits(&tune.bass[from..from + STEPS]) {
                let above = match c {
                    b'8' => 12,
                    b'1' => 0,
                    _ => chord.tone(c, false).map_or(0, |t| (t - chord.notes[0]).rem_euclid(12)),
                };
                let mut note = Note::new(Part::Bass, Sounds::Tone(tune.kit.bass), at(group, from + i, swing), len as f32 / 2.0, root + above);
                note.loud = if i % 4 == 0 { 1.0 } else { 0.85 };
                out.push(note);
            }
        }
        if !tune.arp.is_empty() {
            for (i, len, c) in hits(&tune.arp[from..from + STEPS]) {
                if let Some(t) = chord.tone(c, false) {
                    // Off the beat a little softer, so the beat leads.
                    let mut note = Note::new(Part::Arp, Sounds::Tone(tune.kit.arp), at(group, from + i, swing), len as f32 / 2.0, fold(base + sing.min(0) + t, 45, 76));
                    note.loud = if i % 4 == 0 { 1.0 } else { 0.76 };
                    out.push(note);
                }
            }
        }
    }

    for lane in &tune.drums {
        for (i, c) in lane.iter().enumerate() {
            let by = match c {
                b'k' => Sounds::Kick(tune.kit.kick),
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
                b'T' => Sounds::Taiko,
                b'P' => Sounds::Timp,
                b'g' => Sounds::CongaHigh,
                b'j' => Sounds::CongaLow,
                b'a' => Sounds::Tamb,
                b'u' => Sounds::Brush,
                _ => continue,
            };
            let root = tune.chords.get(i / STEPS).map_or(0, |c| c.bass);
            let mut note = Note::new(Part::Drum, by, at(group, i, swing), 0.5, fold(night.key + root, 36, 47));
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
        out.push(Note::new(Part::Cue, Sounds::Tone(tune.kit.cue), cell as f32, 2.0, fold(night.key + tone, 67, 78)));
    }
    out
}

/// The buses the notes are played into.
struct Buses {
    kick: Vec<f32>,
    drums: Vec<f32>,
    bass: Vec<f32>,
    /// Chords, arp and acid, on the left and on the right.
    music: [Vec<f32>; 2],
    lead: Vec<f32>,
    cue: Vec<f32>,
    fx: Vec<f32>,
}

/// A space: four ringing delays side by side, then two that smear them.
struct Room {
    combs: [(Vec<f32>, usize, f32); 4],
    passes: [(Vec<f32>, usize); 2],
    before: (Vec<f32>, usize),
    back: f32,
}

impl Room {
    /// `size` stretches the delays; `wait` is the hush before it answers.
    fn new(size: f32, wait: usize, back: f32) -> Room {
        let n = |x: usize| (x as f32 * size) as usize;
        let comb = |x: usize| (vec![0.0; n(x)], 0, 0.0);
        Room { combs: [comb(1116), comb(1277), comb(1422), comb(1557)], passes: [(vec![0.0; n(341)], 0), (vec![0.0; n(113)], 0)], before: (vec![0.0; wait.max(1)], 0), back }
    }

    fn run(&mut self, x: f32) -> f32 {
        let (line, at) = &mut self.before;
        let x = std::mem::replace(&mut line[*at], x);
        *at = (*at + 1) % line.len();
        let mut sum = 0.0;
        for (line, at, held) in &mut self.combs {
            let y = line[*at];
            // Highs die first, as in a real room.
            *held = y * 0.45 + *held * 0.55;
            line[*at] = x + *held * self.back;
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

/// A second voice a moment late, the moment slowly changing: width and body.
struct Chorus {
    line: Vec<f32>,
    at: usize,
    turn: f32,
}

impl Chorus {
    fn run(&mut self, x: f32) -> f32 {
        self.line[self.at] = x;
        self.turn = (self.turn + 0.6 / RATE as f32).fract();
        let late = RATE as f32 * (0.0185 + 0.0065 * (TAU * self.turn).sin());
        let from = (self.at as f32 + self.line.len() as f32 - late) % self.line.len() as f32;
        let (i, part) = (from as usize, from.fract());
        let y = self.line[i] * (1.0 - part) + self.line[(i + 1) % self.line.len()] * part;
        self.at = (self.at + 1) % self.line.len();
        y
    }
}

/// How far something is pushed down at each sample by the kicks, swelling
/// back over `cells`.
fn pump(night: &Night, all: &[Note], cell: f64, total: usize, cells: f64, depth: Option<f32>) -> Vec<f32> {
    let mut duck = vec![1.0f32; total];
    let back = (cells * cell * f64::from(RATE)) as usize;
    for note in all.iter().filter(|n| matches!(n.by, Sounds::Kick(_))) {
        let depth = depth.unwrap_or_else(|| tune_of(night, note.at as usize / GROUP).duck);
        let from = (f64::from(note.at) * cell * f64::from(RATE)) as usize;
        for (i, gain) in duck.iter_mut().skip(from).take(back).enumerate() {
            let left = 1.0 - i as f32 / back as f32;
            *gain = gain.min(1.0 - depth * left * left);
        }
    }
    duck
}

/// The buses into two sides: filter sweeps and the pump, chorus, echo, room
/// and hall, and the muffle of being under water.
fn mix(night: &Night, buses: Buses, all: &[Note], cell: f64, total: usize) -> Vec<f32> {
    // The chords breathe with the tune; the bass always gets out of the kick's way.
    let duck = pump(night, all, cell, total, 1.5, None);
    let dip = pump(night, all, cell, total, 1.0, Some(0.92));
    let group = GROUP as f64 * cell * f64::from(RATE);
    let echo = &night.echo;
    let late = ((f64::from(echo.time) / 2.0 * cell * f64::from(RATE)) as usize).max(1);
    // Bounces from side to side.
    let mut lines = [vec![0.0f32; late], vec![0.0f32; late]];
    let mut drum_room = Room::new(0.5, 1, 0.7);
    let mut halls = [Room::new(1.3, RATE as usize / 40, 0.85), Room::new(1.37, RATE as usize / 36, 0.85)];
    let mut chorus = [Chorus { line: vec![0.0; 1600], at: 0, turn: 0.0 }, Chorus { line: vec![0.0; 1600], at: 0, turn: 0.5 }];
    let mut sweeps = [Filter::default(), Filter::default()];
    // Takes the glare off everything that sings.
    let mut soft = [Filter::default(), Filter::default()];
    let mut muffle = [Filter::default(), Filter::default()];
    soft.iter_mut().for_each(|f| f.set(9000.0, 0.7));
    muffle.iter_mut().for_each(|f| f.set(900.0, 0.8));
    let (mut sweeping, mut under, mut covered, mut hush) = (false, false, 0.0f32, 1.0f32);
    let mut ease = 1.0f32;
    let mut echo_soft = [0.0f32; 2];
    let mut out = vec![0.0; total * SIDES];
    let beat = 2.0 * cell * f64::from(RATE);
    for i in 0..total {
        let here = (i as f64 / group) as usize;
        let tune = tune_of(night, here);
        if i % 64 == 0 {
            let through = ((i as f64 / group) - here as f64).min(1.0) as f32;
            sweeping = tune.sweep.is_some();
            if let Some((from, to)) = tune.sweep {
                let open = from + (to - from) * through;
                sweeps.iter_mut().for_each(|f| f.set(220.0 * 2f32.powf(4.8 * open), 0.9));
            }
            under = tune.under && here < night.song.len();
        }
        // The held breath before a drop: all but the hop.
        let silent = tune.cut && here < night.song.len() && (here + 1) as f64 * group - (i as f64) < beat;
        hush += ((if silent { 0.0 } else { 1.0 }) - hush) * 0.02;
        covered += ((if under { 1.0 } else { 0.0 }) - covered) * 0.004;

        let lead = buses.lead[i] * (0.6 + 0.4 * duck[i]);
        let echoed = [lines[0][i % late], lines[1][i % late]];
        for (held, e) in echo_soft.iter_mut().zip(echoed) {
            *held += (e - *held) * 0.35;
        }
        lines[0][i % late] = lead + echo_soft[1] * echo.back;
        lines[1][i % late] = echo_soft[0] * echo.back;
        let room = drum_room.run(buses.drums[i]) * 0.12;
        let wet = if under { echo.reverb * 1.6 + 0.2 } else { echo.reverb };
        // A break steps back, so the drop after it has somewhere to come from.
        ease += ((if tune.name.starts_with("break") { 0.76 } else { 1.0 }) - ease) * 0.002;
        let bass = buses.bass[i] * dip[i] * (1.0 - 0.55 * covered);
        for side in 0..2 {
            let mut body = buses.music[side][i];
            if sweeping {
                body = sweeps[side].run(body).0;
            }
            body = (0.75 * body + 0.5 * chorus[side].run(body)) * duck[i];
            let sing = soft[side].run(body + lead + buses.cue[i] + echo_soft[side] * 0.9).0;
            let hall = halls[side].run(0.35 * lead + 0.6 * body + 0.3 * buses.cue[i] + 0.25 * echo_soft[side]) * wet * 2.2;
            let mut top = sing + hall + buses.drums[i] + room + buses.fx[i] * (0.5 + 0.5 * duck[i]);
            // Going under and coming up take a blink, so nothing clicks.
            let low = muffle[side].run(top).0;
            top += (low * 0.85 - top) * covered;
            out[i * SIDES + side] = (top + bass + buses.kick[i]) * hush * ease * echo.level + buses.cue[i] * (1.0 - hush);
        }
    }
    out
}

fn to_samples(mix: &[f32]) -> Vec<i16> {
    // Softly held back where it gets loud, instead of cut off.
    mix.iter().map(|s| (s.tanh() * 26_000.0) as i16).collect()
}

/// The whole Night's music, left and right taking turns. Takes a moment: not
/// for the window's thread.
pub fn render(night: &Night) -> Vec<i16> {
    let cell = f64::from(CELL) / night.ticks_a_second();
    let total = ((f64::from(night.len()) / night.ticks_a_second() + f64::from(TAIL)) * f64::from(RATE)) as usize;
    let all = notes(night);
    // Which bus each note goes to; chords and arp take turns left and right.
    let mut turn = 0usize;
    let buses: Vec<usize> = all
        .iter()
        .map(|note| match note.part {
            Part::Drum if matches!(note.by, Sounds::Kick(_) | Sounds::Heart) => 0,
            Part::Drum => 1,
            Part::Bass => 2,
            Part::Chord | Part::Arp => {
                turn += 1;
                3 + turn % 2
            }
            // The acid line sits in the middle with the tunes.
            Part::Lead | Part::Lead2 | Part::Acid => 5,
            Part::Cue => 6,
            Part::Fx => 7,
        })
        .collect();
    // A bus to a thread: the voices are most of the work.
    let [kick, drums, bass, left, right, lead, cue, fx] = std::thread::scope(|s| {
        let (all, buses) = (&all, &buses);
        let threads: [_; 8] = std::array::from_fn(|bus| {
            s.spawn(move || {
                let mut out = vec![0.0f32; total];
                for (i, note) in all.iter().enumerate().filter(|(i, _)| buses[*i] == bus) {
                    // Each note its own noise, so the order doesn't matter.
                    let mut hiss = Hiss((i as u32 + 1).wrapping_mul(0x9E37_79B9));
                    let from = (f64::from(note.at) * cell * f64::from(RATE)) as usize;
                    play(&mut out, from, note.len * cell as f32, note, &mut hiss);
                }
                out
            })
        });
        threads.map(|t| t.join().unwrap_or_else(|_| vec![0.0; total]))
    });
    let buses = Buses { kick, drums, bass, music: [left, right], lead, cue, fx };
    let mixed = mix(night, buses, &all, cell, total);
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
            Note::new(Part::Drum, Sounds::Kick(Kick::Punch), 0.03, 0.3, 0),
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
    to_samples(&mix).into_iter().flat_map(|s| [s; SIDES]).collect()
}

#[cfg(test)]
#[path = "synth_tests.rs"]
mod tests;

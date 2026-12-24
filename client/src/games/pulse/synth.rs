//! Polar Pulse's band: plays a Night's tunes from the same grid its
//! obstacles are on. Everything is worked out here, note by note; there are
//! no recordings. A whole Night becomes one stretch of samples, so the
//! sound card keeps the beat.

use std::f32::consts::TAU;

use super::level::{scale, Night, BAR};

/// Samples a second, one channel.
pub const RATE: u32 = 32_000;
/// How much is left to ring after the last bar, in seconds.
const TAIL: f32 = 1.5;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Voice {
    Lead,
    Bass,
    Arp,
    /// The chord, held softly under everything.
    Pad,
    /// Rings on every cue: the hops are part of the tune.
    Bell,
    Kick,
    Snare,
    Hat,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Note {
    voice: Voice,
    /// In cells.
    at: f32,
    len: f32,
    /// As a MIDI number (drums have none).
    pitch: i32,
}

/// Everything the band plays, in no particular order.
fn notes(night: &Night) -> Vec<Note> {
    let steps = scale(night.minor);
    let mut out = vec![];
    let digit = |c: u8| c.is_ascii_digit().then(|| i32::from(c - b'1'));
    for (group, tune) in night.song.iter().enumerate() {
        let tune = &night.tunes[*tune];
        let start = group * 4 * BAR;
        // The lead holds each note until its next one.
        let mut lead = tune
            .lead
            .iter()
            .enumerate()
            .filter_map(|(i, c)| Some((i, digit(*c)?)))
            .peekable();
        while let Some((i, step)) = lead.next() {
            let end = lead.peek().map_or(tune.lead.len(), |n| n.0);
            let pitch = night.key + 12 + steps[step as usize % 7] + 12 * (step / 7);
            out.push(Note {
                voice: Voice::Lead,
                at: (start + i) as f32,
                len: (end - i) as f32,
                pitch,
            });
        }
        for bar in 0..4 {
            let at = (start + bar * BAR) as f32;
            let chord = tune.chords.get(bar).copied().unwrap_or([0, 3, 7]);
            // 1 3 5 8: the chord's notes; anything else rests.
            let tone = |c: u8| match c {
                b'1' => Some(chord[0]),
                b'3' => Some(chord[1]),
                b'5' => Some(chord[2]),
                b'8' => Some(chord[0] + 12),
                _ => None,
            };
            // Chords high in the key are played from below, or they'd squeal.
            let down = if chord[0] > 6 { 12 } else { 0 };
            for semitones in chord {
                out.push(Note {
                    voice: Voice::Pad,
                    at,
                    len: BAR as f32,
                    pitch: night.key - down + semitones,
                });
            }
            for i in 0..BAR {
                let at = at + i as f32;
                if let Some(t) = tune.bass.get(i).and_then(|c| tone(*c)) {
                    out.push(Note {
                        voice: Voice::Bass,
                        at,
                        len: 1.6,
                        pitch: night.key - 24 - down + t,
                    });
                }
                if let Some(t) = tune.arp.get(i).and_then(|c| tone(*c)) {
                    out.push(Note {
                        voice: Voice::Arp,
                        at,
                        len: 1.5,
                        pitch: night.key + 12 - down + t,
                    });
                }
                let drum = match tune.drum.get(i) {
                    Some(b'k') => Voice::Kick,
                    Some(b's') => Voice::Snare,
                    Some(b'h') => Voice::Hat,
                    _ => continue,
                };
                out.push(Note {
                    voice: drum,
                    at,
                    len: 1.0,
                    pitch: 0,
                });
            }
        }
    }
    for cue in &night.cues {
        let cell = *cue as usize / super::world::CELL as usize;
        let tune = &night.tunes[night.song[(cell / (4 * BAR)).min(night.song.len() - 1)]];
        let chord = tune
            .chords
            .get(cell / BAR % 4)
            .copied()
            .unwrap_or([0, 3, 7]);
        // Up and down the chord, bar by bar.
        let tone = chord[cell / 2 % 3];
        out.push(Note {
            voice: Voice::Bell,
            at: cell as f32,
            len: 2.0,
            pitch: night.key + 24 + tone % 12,
        });
    }
    out
}

fn hertz(pitch: i32) -> f32 {
    440.0 * 2f32.powf((pitch - 69) as f32 / 12.0)
}

/// Add one note to the mix.
fn play(out: &mut [f32], from: usize, len: f32, note: &Note, noise: &mut u32) {
    let rate = RATE as f32;
    let turn = hertz(note.pitch) / rate;
    // How long it is heard, and how fast it fades (in seconds).
    let (seconds, fade, gain) = match note.voice {
        Voice::Lead => (len + 0.08, 0.9, 0.17),
        Voice::Bass => (len + 0.03, 0.35, 0.30),
        Voice::Arp => (0.5, 0.14, 0.085),
        Voice::Pad => (len + 0.2, 9.0, 0.030),
        Voice::Bell => (0.9, 0.22, 0.10),
        Voice::Kick => (0.30, 0.09, 0.55),
        Voice::Snare => (0.22, 0.06, 0.20),
        Voice::Hat => (0.07, 0.018, 0.11),
    };
    let total = (seconds * rate) as usize;
    let attack = match note.voice {
        Voice::Pad => 0.12,
        Voice::Lead => 0.012,
        _ => 0.002,
    } * rate;
    let release = (if note.voice == Voice::Pad { 0.2 } else { 0.03 }) * rate;
    let shrink = (-1.0 / (fade * rate)).exp();
    let (mut level, mut phase, mut last) = (gain, 0.0f32, 0.0f32);
    for (i, sample) in out.iter_mut().skip(from).take(total).enumerate() {
        let t = i as f32;
        let edge = (t / attack).min(1.0) * ((total - i) as f32 / release).min(1.0);
        let p = phase * TAU;
        let mut hiss = || {
            *noise ^= *noise << 13;
            *noise ^= *noise >> 17;
            *noise ^= *noise << 5;
            *noise as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        let wave = match note.voice {
            Voice::Lead => p.sin() + 0.34 * (2.0 * p).sin() + 0.16 * (3.0 * p).sin(),
            Voice::Bass => p.sin() + 0.45 * (2.0 * p).sin() + 0.18 * (3.0 * p).sin(),
            Voice::Arp => p.sin() + 0.5 * (2.0 * p).sin(),
            // Two a hair apart, slowly drifting.
            Voice::Pad => p.sin() + (p * 1.004).sin() + 0.25 * (2.0 * p).sin(),
            Voice::Bell => p.sin() + 0.35 * (p * 2.76).sin(),
            Voice::Kick => {
                let seconds = t / rate;
                // From 150 Hz down to 45.
                (TAU * (45.0 * seconds + 105.0 * 0.03 * (1.0 - (-seconds / 0.03).exp()))).sin()
            }
            Voice::Snare => 0.8 * hiss() + 0.6 * (TAU * 185.0 * t / rate).sin(),
            Voice::Hat => {
                // Only what changes fast is left: a high tick.
                let now = hiss();
                now - std::mem::replace(&mut last, now)
            }
        };
        *sample += wave * level * edge;
        level *= shrink;
        phase += turn;
        // Whole turns of every overtone above fit in a thousand.
        if phase >= 1000.0 {
            phase -= 1000.0;
        }
    }
}

fn to_samples(mix: &[f32]) -> Vec<i16> {
    // Softly held back where it gets loud, instead of cut off.
    mix.iter()
        .map(|s| ((s * 1.15).tanh() * 26_000.0) as i16)
        .collect()
}

/// The whole Night's music. Takes a moment: not for the window's thread.
pub fn render(night: &Night) -> Vec<i16> {
    let cell = f64::from(super::world::CELL) / night.ticks_a_second();
    let total = ((f64::from(night.len()) / night.ticks_a_second() + f64::from(TAIL))
        * f64::from(RATE)) as usize;
    let (mut dry, mut wet) = (vec![0.0f32; total], vec![0.0f32; total]);
    let mut noise = 0x1234_5678;
    for note in notes(night) {
        let from = (f64::from(note.at) * cell * f64::from(RATE)) as usize;
        let bus = if matches!(note.voice, Voice::Lead | Voice::Arp | Voice::Bell) {
            &mut wet
        } else {
            &mut dry
        };
        play(bus, from, note.len * cell as f32, &note, &mut noise);
    }
    // An echo three cells later, like over a frozen bay.
    let late = (3.0 * cell * f64::from(RATE)) as usize;
    for i in late..total {
        wet[i] += 0.28 * wet[i - late];
    }
    dry.iter_mut().zip(&wet).for_each(|(d, w)| *d += w);
    to_samples(&dry)
}

/// Only the bells on the hops, all on one note: laid over a recording, which
/// has none of its own.
pub fn cue_bells(night: &Night, pitch: i32) -> Vec<f32> {
    let total = ((f64::from(night.len()) / night.ticks_a_second() + f64::from(TAIL))
        * f64::from(RATE)) as usize;
    let mut out = vec![0.0f32; total];
    let mut noise = 0x1234_5678;
    for cue in &night.cues {
        let from = (f64::from(*cue) / night.ticks_a_second() * f64::from(RATE)) as usize;
        play(
            &mut out,
            from,
            0.5,
            &Note {
                voice: Voice::Bell,
                at: 0.0,
                len: 2.0,
                pitch,
            },
            &mut noise,
        );
    }
    out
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
        pitches
            .iter()
            .enumerate()
            .map(|(i, p)| Note {
                voice: Voice::Bell,
                at: i as f32 * gap,
                len: 1.0,
                pitch: *p,
            })
            .collect()
    };
    let notes = match which {
        Sound::Crash => vec![
            Note {
                voice: Voice::Snare,
                at: 0.0,
                len: 1.0,
                pitch: 0,
            },
            Note {
                voice: Voice::Kick,
                at: 0.03,
                len: 1.0,
                pitch: 0,
            },
            Note {
                voice: Voice::Bass,
                at: 0.05,
                len: 0.3,
                pitch: 40,
            },
        ],
        Sound::Pearl => bells(&[88, 95], 0.07),
        Sound::Home => bells(&[69, 73, 76, 81, 85, 88], 0.09),
    };
    let mut mix = vec![0.0; (RATE as f32 * 1.4) as usize];
    let mut noise = 0x0bad_cafe;
    for n in &notes {
        play(
            &mut mix,
            (n.at * RATE as f32) as usize,
            n.len,
            n,
            &mut noise,
        );
    }
    if which != Sound::Crash {
        mix.iter_mut().for_each(|s| *s *= 1.6);
    }
    to_samples(&mix)
}

#[cfg(test)]
mod tests {
    use super::{super::level::nights, *};

    #[test]
    fn every_night_has_its_own_tune() {
        let mut tunes = std::collections::HashSet::new();
        for n in nights() {
            let all = notes(n);
            let of = |v: Voice| {
                all.iter()
                    .filter(|n| n.voice == v)
                    .map(|n| (n.at as u32, n.pitch))
                    .collect::<Vec<_>>()
            };
            assert!(of(Voice::Lead).len() > 60, "{}", n.name);
            assert_eq!(of(Voice::Bell).len(), n.cues.len(), "a bell for each hop");
            assert!(tunes.insert(of(Voice::Lead)));
            // Nothing too low for small speakers or too high for ears.
            assert!(
                all.iter()
                    .filter(|n| n.pitch != 0)
                    .all(|n| (24..=100).contains(&n.pitch)),
                "{}",
                n.name
            );
            // Every lead note is in the key.
            let steps = scale(n.minor);
            assert!(of(Voice::Lead)
                .iter()
                .all(|(_, p)| steps.contains(&(p - n.key).rem_euclid(12))));
        }
    }

    #[test]
    fn it_is_as_long_as_the_night_and_never_too_loud() {
        // One is enough: they are all made the same way, and it takes a while.
        let n = &nights()[2];
        let pcm = render(n);
        let seconds = pcm.len() as f64 / f64::from(RATE);
        assert!((seconds - f64::from(n.len()) / n.ticks_a_second() - f64::from(TAIL)).abs() < 0.01);
        let loudest = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!((12_000..=26_000).contains(&loudest), "{loudest}");
        // No bar is silent, and none is pressed flat against the ceiling.
        let bar = (f64::from(8 * super::super::world::CELL) / n.ticks_a_second() * f64::from(RATE))
            as usize;
        for (i, bar) in pcm.chunks(bar).take(n.ground.len() / BAR).enumerate() {
            let mean =
                (bar.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / bar.len() as f64).sqrt();
            assert!(
                (700.0..11_000.0).contains(&mean),
                "bar {}: {mean:.0}",
                i + 1
            );
        }
    }

    #[test]
    fn short_sounds_ring_out() {
        for s in [Sound::Crash, Sound::Pearl, Sound::Home] {
            let pcm = sound(s);
            assert!(pcm.iter().any(|s| s.unsigned_abs() > 3000));
            assert!(
                pcm[pcm.len() - 200..]
                    .iter()
                    .all(|s| s.unsigned_abs() < 900),
                "{s:?} is cut off"
            );
        }
    }

    /// `BANADA_TUNES=<folder> cargo test -p client write_tunes -- --ignored`: to listen to them.
    #[test]
    #[ignore = "writes six WAV files"]
    fn write_tunes() {
        let Some(dir) = std::env::var_os("BANADA_TUNES").map(std::path::PathBuf::from) else {
            return;
        };
        for (i, n) in nights().iter().enumerate() {
            std::fs::write(
                dir.join(format!("night-{}.wav", i + 1)),
                crate::services::sound::wav(&render(n)),
            )
            .unwrap();
        }
    }
}

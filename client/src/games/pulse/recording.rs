//! A Night's recording, when there is one: it plays instead of the synth, from
//! the same start (its first sample is tick 0), with the hop bells laid over it
//! quietly. No recording, or one that can't be used, means the synth as ever.
//!
//! The recordings are a music pack of their own: `night-1.ogg` (or `.wav`) to
//! `night-6` in `pulse-music` in Banada's data folder. They are never part of
//! this repo, of the app or of its installer (the sounds in them are not ours
//! to publish). Debug builds can point `BANADA_PULSE_RECORDINGS` elsewhere.

use std::{io::Cursor, path::Path, path::PathBuf};

use lewton::inside_ogg::OggStreamReader;

use super::{
    level::Night,
    synth::{self, RATE},
};
use crate::services::sound::Song;

/// The key note of each recording, high up: what its hop bell rings. The
/// recordings are not in the keys of the synth's tunes.
const BELL_NOTES: [i32; 6] = [81, 86, 88, 83, 84, 81];
/// How loud the hop bells are over a recording, against the synth's own.
const BELL_LEVEL: f32 = 0.4;
/// No Night is longer than this: a file that decodes to more is not one.
const MOST_SECONDS: usize = 180;

/// The music pack's folder, in Banada's data folder.
pub const FOLDER: &str = "pulse-music";

/// Where recordings are looked for.
pub fn folder(data: Option<&Path>) -> Option<PathBuf> {
    let other = std::env::var_os("BANADA_PULSE_RECORDINGS").filter(|_| cfg!(debug_assertions));
    other.map(PathBuf::from).or_else(|| data.map(|d| d.join(FOLDER)))
}

/// A Night's music: its recording in `folder`, else the synth. Takes a moment.
pub fn song(folder: Option<&Path>, index: usize, night: &Night) -> Song {
    folder.and_then(|f| load(f, index, night)).unwrap_or_else(|| Song { pcm: synth::render(night), rate: RATE, channels: 1 })
}

// Static trims to -23 LUFS, before the hop bells. Only these particular
// recordings were measured. Never boost a friend's replacement or the synth.
fn trim(song: &mut Song, bytes: &[u8], index: usize) {
    use sha2::{Digest, Sha256};
    const MIXES: [(&str, f32); 6] = [
        ("a9480df15d35033ab9354cfb6e21125ea700912c0a133d5c7650d697c39010ae", -3.99),
        ("099c085139a83ccc8799ce21967a8b0b77babc87b43b836cbcfc1e1bce47a0bc", 1.77),
        ("0c493860de1b8136e785f35563fefc374720459e3ad91ebe241470756e4e73bf", 4.08),
        ("4492a6ee98b6b2af90fc659dbb6dcb14b17008d1a3f2d8a57d2876f4a34e028b", 5.66),
        ("4da8befff3a300544e26884dc4799fa6201793c75b2686e9b8e0f7755107641f", -5.19),
        ("e29edd386b95f552f29faee31783bb076883a8ae921346e5af398d3a412d8d95", -0.13),
    ];
    let Some(&(expected, db)) = MIXES.get(index) else { return };
    if format!("{:x}", Sha256::digest(bytes)) == expected {
        let gain = 10f32.powf(db / 20.0);
        for sample in &mut song.pcm {
            *sample = (f32::from(*sample) * gain).round() as i16;
        }
    }
}

fn load(folder: &Path, index: usize, night: &Night) -> Option<Song> {
    let level = f64::from(night.len()) / night.ticks_a_second();
    for kind in ["ogg", "wav"] {
        let Ok(bytes) = std::fs::read(folder.join(format!("night-{}.{kind}", index + 1))) else {
            continue;
        };
        // A broken file must not take the Night's music with it.
        let decoded = std::panic::catch_unwind(|| if kind == "ogg" { ogg(&bytes) } else { wav(&bytes) }).ok().flatten();
        let Some(mut song) =
            decoded.filter(|s| usable(s.rate, s.channels))
        else {
            continue;
        };
        // One that ends before the level does is the wrong file.
        if song.seconds() < level - 0.05 {
            continue;
        }
        trim(&mut song, &bytes, index);
        // A little quiet at the end, as the synth has.
        let least = ((level + 1.5) * f64::from(song.rate)) as usize * usize::from(song.channels);
        if song.pcm.len() < least {
            song.pcm.resize(least, 0);
        }
        add_bells(
            &mut song,
            night,
            BELL_NOTES[index.min(BELL_NOTES.len() - 1)],
        );
        return Some(song);
    }
    None
}

fn add_bells(song: &mut Song, night: &Night, pitch: i32) {
    let bells = synth::cue_bells(night, pitch);
    let step = f64::from(RATE) / f64::from(song.rate);
    for (i, frame) in song.pcm.chunks_mut(usize::from(song.channels)).enumerate() {
        let at = i as f64 * step;
        let (from, part) = (at as usize, at.fract() as f32);
        let Some(a) = bells.get(from) else { break };
        let b = bells.get(from + 1).unwrap_or(a);
        let add = ((a + (b - a) * part) * BELL_LEVEL * 30_000.0) as i16;
        frame.iter_mut().for_each(|s| *s = s.saturating_add(add));
    }
}

/// Ogg Vorbis: it says how long it is to the sample, so nothing is added at
/// either end.
/// The formats the player takes.
fn usable(rate: u32, channels: u16) -> bool {
    (1..=2).contains(&channels) && (8_000..=96_000).contains(&rate)
}

fn ogg(bytes: &[u8]) -> Option<Song> {
    let mut read = OggStreamReader::new(Cursor::new(bytes)).ok()?;
    let (rate, channels) = (
        read.ident_hdr.audio_sample_rate,
        u16::from(read.ident_hdr.audio_channels),
    );
    // Before decoding: the size limit below is counted from these.
    if !usable(rate, channels) {
        return None;
    }
    let mut pcm = vec![];
    while let Some(packet) = read.read_dec_packet_itl().ok()? {
        pcm.extend(packet);
        if pcm.len() > MOST_SECONDS * rate as usize * usize::from(channels) {
            return None;
        }
    }
    // The last block runs on past the end; the last page says where that is.
    let page = bytes.windows(4).rposition(|w| w == b"OggS")?;
    let frames = u64::from_le_bytes(bytes.get(page + 6..page + 14)?.try_into().ok()?);
    pcm.truncate(usize::try_from(frames).ok()?.saturating_mul(usize::from(channels)));
    Some(Song {
        pcm,
        rate,
        channels,
    })
}

/// A WAV as Live exports it: 16 or 24 bits.
fn wav(bytes: &[u8]) -> Option<Song> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut rest = &bytes[12..];
    let mut format = None;
    loop {
        let (name, size) = (
            rest.get(..4)?,
            u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?) as usize,
        );
        let body = rest.get(8..8 + size)?;
        if name == b"fmt " {
            let two = |i: usize| Some(u16::from_le_bytes(body.get(i..i + 2)?.try_into().ok()?));
            let rate = u32::from_le_bytes(body.get(4..8)?.try_into().ok()?);
            // Plain or "extensible" PCM.
            if !matches!(two(0)?, 1 | 0xFFFE) {
                return None;
            }
            format = Some((rate, two(2)?, two(14)?));
        } else if name == b"data" {
            let (rate, channels, bits) = format?;
            let pcm = match bits {
                16 => body
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|s| i16::from_le_bytes([s[0], s[1]]))
                    .collect(),
                24 => body
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|s| i16::from_le_bytes([s[1], s[2]]))
                    .collect(),
                _ => return None,
            };
            return Some(Song {
                pcm,
                rate,
                channels,
            });
        }
        // Chunks are padded to even lengths.
        rest = rest.get(8 + size + size % 2..)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::pulse::{
        level::{nights, BAR},
        world::CELL,
    };

    /// 30123 stereo frames at 44100 Hz with a click at frame 1000, encoded
    /// with libvorbis.
    const CLICK: &[u8] = include_bytes!("../../../testdata/click.ogg");

    fn wav_file(rate: u32, channels: u16, frames: usize) -> Vec<u8> {
        let data = vec![0u8; frames * usize::from(channels) * 2];
        let mut out = b"RIFF".to_vec();
        out.extend((36 + data.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(channels) * 2).to_le_bytes());
        out.extend((channels * 2).to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-pulse-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_ogg_starts_and_ends_where_its_wav_did() {
        let song = ogg(CLICK).expect("decodes");
        assert_eq!((song.rate, song.channels), (44_100, 2));
        // Within two milliseconds, at both ends.
        let near = 88;
        let frames = song.pcm.len() / 2;
        assert!(frames.abs_diff(30_123) <= near, "{frames} frames");
        let click = song
            .pcm
            .iter()
            .position(|s| s.unsigned_abs() > 12_000)
            .expect("a click")
            / 2;
        assert!(click.abs_diff(1000) <= near, "click at {click}");
    }

    #[test]
    fn the_nights_are_as_long_as_the_recordings_are_made() {
        for (night, bars) in nights().iter().zip([32, 36, 36, 40, 44, 52]) {
            assert_eq!(night.len(), bars * BAR as u32 * CELL, "{}", night.name);
        }
    }

    #[test]
    fn a_recording_plays_with_quiet_bells_on_the_hops() {
        let night = &nights()[0];
        let dir = folder("plays");
        std::fs::write(dir.join("night-1.wav"), wav_file(44_100, 2, 80 * 44_100)).unwrap();
        let made = song(Some(&dir), 0, night);
        assert_eq!((made.rate, made.channels), (44_100, 2));
        assert!(made.seconds() >= 80.0);
        // Silence until the first hop, then its bell, the same on both sides.
        let first = (f64::from(night.cues[0]) / night.ticks_a_second() * 44_100.0) as usize;
        assert!(made.pcm[..(first - 2) * 2].iter().all(|s| *s == 0));
        let bell = &made.pcm[first * 2..(first + 4410) * 2];
        assert!(bell.iter().any(|s| s.unsigned_abs() > 200));
        assert!(bell.iter().all(|s| s.unsigned_abs() < 3000));
        assert!(bell.chunks(2).all(|f| f[0] == f[1]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn without_a_usable_recording_the_synth_plays() {
        let night = &nights()[0];
        let synth = synth::render(night);
        let dir = folder("falls-back");
        let is_synth = |s: Song| s.rate == RATE && s.channels == 1 && s.pcm == synth;
        assert!(is_synth(song(None, 0, night)));
        assert!(is_synth(song(Some(&dir), 0, night)), "nothing there");
        std::fs::write(dir.join("night-1.ogg"), b"not music").unwrap();
        assert!(is_synth(song(Some(&dir), 0, night)), "not an Ogg");
        std::fs::write(dir.join("night-1.wav"), wav_file(44_100, 2, 44_100)).unwrap();
        assert!(is_synth(song(Some(&dir), 0, night)), "ends too soon");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

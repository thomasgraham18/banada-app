//! Sound for the buddy's games, straight through Windows: a long stretch of
//! samples that can start anywhere and says how far it has played, and short
//! sounds on top. Stereo, `synth::RATE` samples a second for each side, left and
//! right taking turns; places in a song are counted in pairs. A PC without a
//! sound card just stays silent.

use std::sync::Arc;
#[cfg(windows)]
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

#[cfg(windows)]
use windows_sys::Win32::Media::{
    Audio::{
        waveOutClose, waveOutGetPosition, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite, PlaySoundW,
        CALLBACK_NULL, HWAVEOUT, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER,
    },
    MMTIME, TIME_BYTES, TIME_SAMPLES,
};

#[cfg(windows)]
use crate::games::pulse::synth::{self, RATE};
#[cfg(not(windows))]
use crate::games::pulse::synth::RATE;
use crate::games::pulse::synth::{Sound, SIDES};

#[cfg(windows)]
fn format() -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: SIDES as u16,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * SIDES as u32 * 2,
        nBlockAlign: SIDES as u16 * 2,
        wBitsPerSample: 16,
        cbSize: 0,
    }
}

#[cfg(windows)]
const HEADER: u32 = size_of::<WAVEHDR>() as u32;

/// No sound outside Windows: there is never a player.
#[cfg(not(windows))]
pub struct Player(std::convert::Infallible);

#[cfg(not(windows))]
impl Player {
    pub fn open() -> Option<Player> {
        None
    }

    pub fn play(&mut self, _pcm: &Arc<Vec<i16>>, _from: usize) -> bool {
        match self.0 {}
    }

    pub fn stop(&mut self) {
        match self.0 {}
    }

    pub fn position(&self) -> Option<usize> {
        match self.0 {}
    }
}

/// The music: one sound output, kept open while the game is.
#[cfg(windows)]
pub struct Player {
    out: HWAVEOUT,
    /// What Windows is playing now: its header and the samples it points
    /// into. Both must stay put until `stop`.
    playing: Option<(Box<WAVEHDR>, Arc<Vec<i16>>)>,
    /// The sample it started from.
    from: usize,
}

#[cfg(windows)]
impl Player {
    pub fn open() -> Option<Player> {
        let mut out: HWAVEOUT = std::ptr::null_mut();
        let format = format();
        // SAFETY: both pointers are valid for the call; no callback is used.
        let failed = unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        (failed == 0).then_some(Player { out, playing: None, from: 0 })
    }

    /// Play from this sample on, instead of whatever was playing.
    pub fn play(&mut self, pcm: &Arc<Vec<i16>>, from: usize) -> bool {
        self.stop();
        let Some(rest) = pcm.get(from * SIDES..).filter(|r| !r.is_empty()) else { return false };
        let mut header = Box::new(WAVEHDR {
            // Windows only reads it.
            lpData: rest.as_ptr().cast_mut().cast(),
            dwBufferLength: size_of_val(rest) as u32,
            ..Default::default()
        });
        // SAFETY: `out` is open; the header is boxed and the samples are kept
        // alive by `playing` until `stop` took the header back from Windows.
        let started = unsafe {
            waveOutPrepareHeader(self.out, &mut *header, HEADER) == 0 && {
                let ok = waveOutWrite(self.out, &mut *header, HEADER) == 0;
                if !ok {
                    waveOutUnprepareHeader(self.out, &mut *header, HEADER);
                }
                ok
            }
        };
        if started {
            self.from = from;
            self.playing = Some((header, pcm.clone()));
        }
        started
    }

    pub fn stop(&mut self) {
        let Some((mut header, pcm)) = self.playing.take() else { return };
        // SAFETY: `out` is open. After the reset Windows is done with the header.
        unsafe {
            waveOutReset(self.out);
            waveOutUnprepareHeader(self.out, &mut *header, HEADER);
        }
        drop(pcm);
    }

    /// The sample that is heard now. `None` while nothing plays.
    pub fn position(&self) -> Option<usize> {
        self.playing.as_ref()?;
        let mut time = MMTIME { wType: TIME_SAMPLES, ..Default::default() };
        // SAFETY: `out` is open and `time` is a whole MMTIME; which part of the
        // union is filled in is what `wType` says afterwards.
        let played = unsafe {
            if waveOutGetPosition(self.out, &mut time, size_of::<MMTIME>() as u32) != 0 {
                return None;
            }
            match time.wType {
                TIME_SAMPLES => time.u.sample,
                TIME_BYTES => time.u.cb / (2 * SIDES as u32),
                _ => return None,
            }
        };
        Some(self.from + played as usize)
    }
}

#[cfg(windows)]
impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
        // SAFETY: open, and nothing plays any more.
        unsafe { waveOutClose(self.out) };
    }
}

/// The samples as a WAV file.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let bytes = size_of_val(pcm) as u32;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend((SIDES as u16).to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * SIDES as u32 * 2).to_le_bytes());
    out.extend((SIDES as u16 * 2).to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(pcm.iter().flat_map(|s| s.to_le_bytes()));
    out
}

#[cfg(not(windows))]
pub fn play_once(_sound: Sound) {}

/// Play a short sound over the music (a new one ends the last).
#[cfg(windows)]
pub fn play_once(sound: Sound) {
    static MADE: OnceLock<Mutex<HashMap<u8, &'static [u8]>>> = OnceLock::new();
    let Ok(mut made) = MADE.get_or_init(Mutex::default).lock() else { return };
    // Windows reads it while it plays, so the three of them are never freed.
    let wav = *made.entry(sound as u8).or_insert_with(|| wav(&synth::sound(sound)).leak());
    // SAFETY: with SND_MEMORY the "name" is a whole WAV file in memory, and
    // it lives as long as the program.
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_file_says_what_is_in_it() {
        let file = wav(&[1, -2, 3]);
        assert_eq!(file.len(), 50);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize, file.len() - 8);
        assert_eq!(&file[44..46], &1i16.to_le_bytes());
    }

    /// On a real sound output, and silent. `cargo test -p client sound_output -- --ignored`
    #[test]
    #[cfg(windows)]
    #[ignore = "needs a sound output"]
    fn a_sound_output_says_how_far_it_is() {
        let mut player = Player::open().expect("no sound output");
        assert!(player.play(&Arc::new(vec![0; 3 * SIDES * RATE as usize]), RATE as usize));
        std::thread::sleep(std::time::Duration::from_millis(1000));
        let at = player.position().expect("no position") as f32 / RATE as f32;
        assert!((1.4..2.2).contains(&at), "{at}");
        // From somewhere else, and stopped.
        assert!(player.play(&Arc::new(vec![0; 3 * SIDES * RATE as usize]), 0));
        std::thread::sleep(std::time::Duration::from_millis(500));
        let at = player.position().expect("no position") as f32 / RATE as f32;
        assert!((0.1..0.8).contains(&at), "{at}");
        player.stop();
    }
}

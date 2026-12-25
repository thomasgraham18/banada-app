//! Sound for the buddy's games, straight through Windows: a long stretch of
//! samples that can start anywhere and says how far it has played, and short
//! sounds on top. The music says its own rate and channels; the short sounds
//! are one channel, `synth::RATE` samples a second. A PC without a sound card
//! just stays silent.

#[cfg(not(all(not(windows), any(test, feature = "ui-testing"))))]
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
        CALLBACK_EVENT, CALLBACK_NULL, HWAVEOUT, WHDR_BEGINLOOP, WHDR_ENDLOOP, WHDR_INQUEUE, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, WAVEFORMATEX, WAVEHDR,
        WAVE_FORMAT_PCM, WAVE_MAPPER,
    },
    MMTIME, TIME_BYTES, TIME_SAMPLES,
};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Threading::{CreateEventW, GetCurrentThread, SetThreadPriority, WaitForSingleObject, THREAD_PRIORITY_HIGHEST},
};

#[cfg(windows)]
use crate::games::pulse::synth::{self, RATE};
#[cfg(not(windows))]
use crate::games::pulse::synth::RATE;
use crate::games::pulse::synth::Sound;

/// A stretch of music: its samples, the channels taking turns.
#[derive(Default)]
pub struct Song {
    pub pcm: Vec<i16>,
    /// Frames a second.
    pub rate: u32,
    pub channels: u16,
}

impl Song {
    pub fn seconds(&self) -> f64 {
        let a_second = f64::from(self.rate) * f64::from(self.channels);
        if a_second > 0.0 {
            self.pcm.len() as f64 / a_second
        } else {
            0.0
        }
    }
}

#[cfg(windows)]
fn open_output((rate, channels): (u32, u16)) -> Option<HWAVEOUT> {
    open_with((rate, channels), 0, CALLBACK_NULL)
}

/// `told` is what `how` says Windows tells when it is done with a buffer.
#[cfg(windows)]
fn open_with((rate, channels): (u32, u16), told: usize, how: u32) -> Option<HWAVEOUT> {
    let mut out: HWAVEOUT = std::ptr::null_mut();
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: channels,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * u32::from(channels) * 2,
        nBlockAlign: channels * 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    // SAFETY: both pointers are valid for the call; `told` is nothing or an
    // event that outlives the output, never a function.
    let failed = unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, told, 0, how) };
    (failed == 0).then_some(out)
}

#[cfg(windows)]
const HEADER: u32 = size_of::<WAVEHDR>() as u32;

/// Tests and screen testing on Linux write down what would be heard.
#[cfg(any(test, all(not(windows), feature = "ui-testing")))]
pub use super::tape::Player;
#[cfg(all(windows, not(test)))]
pub use WavePlayer as Player;

/// No sound outside Windows: there is never a player.
#[cfg(all(not(windows), not(test), not(feature = "ui-testing")))]
pub struct Player(std::convert::Infallible);

#[cfg(all(not(windows), not(test), not(feature = "ui-testing")))]
impl Player {
    pub fn open() -> Option<Player> {
        None
    }

    pub fn play(&mut self, _song: &Arc<Song>, _from: f64) -> bool {
        match self.0 {}
    }

    pub fn play_looped(&mut self, _first: &Arc<Song>, _around: &Arc<Song>) -> bool {
        match self.0 {}
    }

    pub fn stop(&mut self) {
        match self.0 {}
    }

    pub fn position(&self) -> Option<f64> {
        match self.0 {}
    }
}

/// The music: one sound output, kept open while the game is.
#[cfg(windows)]
pub struct WavePlayer {
    out: HWAVEOUT,
    /// The rate and channels `out` was opened for.
    format: (u32, u16),
    /// What Windows is playing now: its header and the samples it points
    /// into. Both must stay put until `stop`.
    playing: Option<(Box<WAVEHDR>, Arc<Song>)>,
    /// A loop queued behind it.
    looping: Option<(Box<WAVEHDR>, Arc<Song>)>,
    /// The frame it started from.
    from: usize,
}

#[cfg(windows)]
impl WavePlayer {
    pub fn open() -> Option<WavePlayer> {
        let format = (RATE, 1);
        open_output(format).map(|out| WavePlayer { out, format, playing: None, looping: None, from: 0 })
    }

    /// Play from this many seconds in, instead of whatever was playing.
    pub fn play(&mut self, song: &Arc<Song>, from: f64) -> bool {
        self.stop();
        let channels = usize::from(song.channels);
        let frame = (from.max(0.0) * f64::from(song.rate)) as usize;
        let Some(rest) = song.pcm.get(frame * channels..).filter(|r| !r.is_empty()) else { return false };
        let format = (song.rate, song.channels);
        if format != self.format {
            let Some(out) = open_output(format) else { return false };
            // SAFETY: open, and nothing plays on it: it was stopped above.
            unsafe { waveOutClose(self.out) };
            (self.out, self.format) = (out, format);
        }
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
            self.from = frame;
            self.playing = Some((header, song.clone()));
        }
        started
    }

    /// Play `first` once, then `around` over and over until `stop`. Both have
    /// the same rate and channels.
    pub fn play_looped(&mut self, first: &Arc<Song>, around: &Arc<Song>) -> bool {
        if (first.rate, first.channels) != (around.rate, around.channels) || around.pcm.is_empty() || !self.play(first, 0.0) {
            return false;
        }
        let mut header = Box::new(WAVEHDR {
            // Windows only reads it.
            lpData: around.pcm.as_ptr().cast_mut().cast(),
            dwBufferLength: size_of_val(around.pcm.as_slice()) as u32,
            dwLoops: u32::MAX,
            ..Default::default()
        });
        // SAFETY: as in `play`; `looping` keeps both alive until `stop`.
        let queued = unsafe {
            waveOutPrepareHeader(self.out, &mut *header, HEADER) == 0 && {
                header.dwFlags |= WHDR_BEGINLOOP | WHDR_ENDLOOP;
                let ok = waveOutWrite(self.out, &mut *header, HEADER) == 0;
                if !ok {
                    waveOutUnprepareHeader(self.out, &mut *header, HEADER);
                }
                ok
            }
        };
        if queued {
            self.looping = Some((header, around.clone()));
        } else {
            self.stop();
        }
        queued
    }

    pub fn stop(&mut self) {
        let (first, around) = (self.playing.take(), self.looping.take());
        if first.is_none() && around.is_none() {
            return;
        }
        // SAFETY: `out` is open. After the reset Windows is done with the
        // headers, and their samples are still held here.
        unsafe {
            waveOutReset(self.out);
            for (mut header, _song) in first.into_iter().chain(around) {
                waveOutUnprepareHeader(self.out, &mut *header, HEADER);
            }
        }
    }

    /// How many seconds into the song is heard now. `None` while nothing plays.
    pub fn position(&self) -> Option<f64> {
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
                TIME_BYTES => time.u.cb / (2 * u32::from(self.format.1)),
                _ => return None,
            }
        };
        Some((self.from as f64 + f64::from(played)) / f64::from(self.format.0))
    }
}

#[cfg(windows)]
impl Drop for WavePlayer {
    fn drop(&mut self) {
        self.stop();
        // SAFETY: open, and nothing plays any more.
        unsafe { waveOutClose(self.out) };
    }
}

/// Stereo frames in one of a `Stream`'s blocks: 10 ms.
pub const BLOCK: usize = 441;
/// Blocks queued at most: what is written is heard 40 ms later.
#[cfg(windows)]
const BLOCKS: usize = 4;

/// Screen testing on Linux has no sound output either, but can write down what
/// would have been heard: with `BANADA_SOUND_TAP=<folder>` every `Stream`
/// leaves a file of raw 16-bit stereo at 44100 frames a second, named after
/// the millisecond it was opened, taken as fast as a real output would.
#[cfg(all(not(windows), feature = "ui-testing"))]
pub struct Stream {
    file: std::fs::File,
    opened: std::time::Instant,
    written: u64,
}

#[cfg(all(not(windows), feature = "ui-testing"))]
impl Stream {
    pub fn open() -> Option<Stream> {
        let folder = std::path::PathBuf::from(std::env::var_os("BANADA_SOUND_TAP")?);
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        let file = std::fs::File::create(folder.join(format!("{at}.raw"))).ok()?;
        Some(Stream { file, opened: std::time::Instant::now(), written: 0 })
    }

    fn due(&self) -> u64 {
        (self.opened.elapsed().as_secs_f64() * 44_100.0) as u64
    }

    pub fn free(&self) -> bool {
        self.written < self.due() + 4 * BLOCK as u64
    }

    pub fn write(&mut self, block: &[i16; 2 * BLOCK]) -> bool {
        self.written += BLOCK as u64;
        let bytes: Vec<u8> = block.iter().flat_map(|s| s.to_le_bytes()).collect();
        std::io::Write::write_all(&mut self.file, &bytes).is_ok()
    }

    pub fn wait(&self) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    pub fn played(&mut self) -> u64 {
        self.due().min(self.written)
    }
}

/// No sound outside Windows: there is never a stream.
#[cfg(all(not(windows), not(feature = "ui-testing")))]
pub struct Stream(std::convert::Infallible);

#[cfg(all(not(windows), not(feature = "ui-testing")))]
impl Stream {
    pub fn open() -> Option<Stream> {
        None
    }

    pub fn free(&self) -> bool {
        match self.0 {}
    }

    pub fn write(&mut self, _block: &[i16; 2 * BLOCK]) -> bool {
        match self.0 {}
    }

    pub fn wait(&self) {
        match self.0 {}
    }

    pub fn played(&mut self) -> u64 {
        match self.0 {}
    }
}

/// An output that never ends: small blocks of 16-bit stereo, 44100 frames a
/// second, filled as fast as they are played. For the thread that feeds it,
/// which it puts ahead of the others.
#[cfg(windows)]
pub struct Stream {
    out: HWAVEOUT,
    /// Set by Windows each time it is done with a block.
    done: HANDLE,
    /// Boxed and never moved while Windows has them: each header points into
    /// its samples.
    blocks: Vec<(Box<WAVEHDR>, Box<[i16; 2 * BLOCK]>)>,
    next: usize,
    /// Frames heard, and the device's own count when last asked (it wraps).
    played: u64,
    position: u32,
}

#[cfg(windows)]
impl Stream {
    pub fn open() -> Option<Stream> {
        // SAFETY: no name and no security attributes; an event that resets itself.
        let done = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        if done.is_null() {
            return None;
        }
        let Some(out) = open_with((44_100, 2), done as usize, CALLBACK_EVENT) else {
            // SAFETY: made above and given to nothing.
            unsafe { CloseHandle(done) };
            return None;
        };
        // Dropping it from here on closes both.
        let mut stream = Stream { out, done, blocks: Vec::new(), next: 0, played: 0, position: 0 };
        for _ in 0..BLOCKS {
            let mut pcm = Box::new([0i16; 2 * BLOCK]);
            let mut header = Box::new(WAVEHDR { lpData: pcm.as_mut_ptr().cast(), dwBufferLength: (4 * BLOCK) as u32, ..Default::default() });
            // SAFETY: `out` is open; header and samples are boxed and stay in
            // `blocks` until `drop` took them back.
            if unsafe { waveOutPrepareHeader(stream.out, &mut *header, HEADER) } != 0 {
                return None;
            }
            stream.blocks.push((header, pcm));
        }
        // SAFETY: the pseudo handle of the calling thread is always valid.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        Some(stream)
    }

    /// Is the next block Windows' no longer?
    pub fn free(&self) -> bool {
        let header: *const WAVEHDR = &*self.blocks[self.next].0;
        // SAFETY: the header is alive; Windows writes its flags from another
        // thread, hence the volatile read of that one field.
        let flags = unsafe { std::ptr::addr_of!((*header).dwFlags).read_volatile() };
        flags & WHDR_INQUEUE == 0
    }

    /// Queue the next block. `false`: the device is gone.
    pub fn write(&mut self, block: &[i16; 2 * BLOCK]) -> bool {
        if !self.free() {
            return true;
        }
        let (header, _) = &mut self.blocks[self.next];
        // SAFETY: the block is not queued, so its samples are ours to fill,
        // through the very pointer Windows was given; `lpData` holds exactly
        // one block. The header was prepared in `open`.
        let queued = unsafe {
            std::ptr::copy_nonoverlapping(block.as_ptr(), header.lpData.cast::<i16>(), block.len());
            waveOutWrite(self.out, &mut **header, HEADER) == 0
        };
        self.next = (self.next + 1) % self.blocks.len();
        queued
    }

    /// Until a block is done, or 20 ms.
    pub fn wait(&self) {
        // SAFETY: the event is ours and open.
        unsafe { WaitForSingleObject(self.done, 20) };
    }

    /// Frames heard since it was opened.
    pub fn played(&mut self) -> u64 {
        let mut time = MMTIME { wType: TIME_SAMPLES, ..Default::default() };
        // SAFETY: as in `Player::position`.
        let now = unsafe {
            if waveOutGetPosition(self.out, &mut time, size_of::<MMTIME>() as u32) != 0 {
                return self.played;
            }
            match time.wType {
                TIME_SAMPLES => time.u.sample,
                TIME_BYTES => time.u.cb / 4,
                _ => return self.played,
            }
        };
        self.played += u64::from(now.wrapping_sub(self.position));
        self.position = now;
        self.played
    }
}

#[cfg(windows)]
impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: `out` is open. After the reset Windows is done with the
        // headers, whose samples are still held here; then the event is
        // nobody's but ours.
        unsafe {
            waveOutReset(self.out);
            for (header, _pcm) in &mut self.blocks {
                waveOutUnprepareHeader(self.out, &mut **header, HEADER);
            }
            waveOutClose(self.out);
            CloseHandle(self.done);
        }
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
    out.extend(1u16.to_le_bytes()); // one channel
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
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
        let mut player = WavePlayer::open().expect("no sound output");
        // The synth's kind of song, then a stereo recording's.
        for (rate, channels) in [(RATE, 1), (44_100, 2)] {
            let song = Arc::new(Song { pcm: vec![0; 3 * rate as usize * usize::from(channels)], rate, channels });
            assert!((song.seconds() - 3.0).abs() < 1e-9);
            assert!(player.play(&song, 1.0));
            std::thread::sleep(std::time::Duration::from_millis(1000));
            let at = player.position().expect("no position");
            assert!((1.4..2.2).contains(&at), "{at}");
            // From somewhere else.
            assert!(player.play(&song, 0.0));
            std::thread::sleep(std::time::Duration::from_millis(500));
            let at = player.position().expect("no position");
            assert!((0.1..0.8).contains(&at), "{at}");
        }
        player.stop();
    }
}

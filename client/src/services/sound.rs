//! Sound for the buddy's games, straight through Windows: a long stretch of
//! samples that can start anywhere and says how far it has played, and short
//! sounds on top. The music says its own rate and channels; the short sounds
//! are one channel, `synth::RATE` samples a second. A PC without a sound card
//! just stays silent.
//!
//! Everything Banada plays leaves through this file, and here alone: `Player`,
//! `Stream` and `play_once` carry the volume of the whole app (`set_volume`)
//! over the outputs under them, which nothing else can reach.

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    sync::Arc,
};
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

#[cfg(not(windows))]
mod tape;
#[cfg(not(windows))]
use tape::Stream as StreamOut;
#[cfg(all(not(windows), not(test)))]
use tape::Player as PlayerOut;
/// The tests hear every page through this one (`balance`).
#[cfg(test)]
use super::tape::Player as PlayerOut;
#[cfg(all(windows, not(test)))]
use WavePlayer as PlayerOut;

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

// ------------------------------------------------ The whole app's volume ---

/// Until a setting says otherwise everything is as loud as it was mixed.
#[cfg(not(test))]
static VOLUME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1.0f32.to_bits());

#[cfg(not(test))]
fn volume() -> f32 {
    f32::from_bits(VOLUME.load(std::sync::atomic::Ordering::Relaxed))
}

// Each test has its own: they run side by side.
#[cfg(test)]
thread_local! {
    static VOLUME: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

#[cfg(test)]
fn volume() -> f32 {
    VOLUME.get()
}

thread_local! {
    /// Every `Player` of this thread, to turn what plays now up and down too.
    static PLAYERS: RefCell<Vec<Weak<RefCell<Playing>>>> = RefCell::default();
}

/// How loud the whole of Banada is: 0 is silent, 1 (or more) as it was mixed.
/// It goes for what plays already, too. For the UI thread, which owns the
/// players; the threads of the streams ask for it with every block.
pub fn set_volume(to: f32) {
    let to = to.clamp(0.0, 1.0);
    if to == volume() {
        return;
    }
    #[cfg(not(test))]
    VOLUME.store(to.to_bits(), std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    VOLUME.set(to);
    let players = PLAYERS.with_borrow_mut(|all| {
        all.retain(|p| p.strong_count() > 0);
        all.iter().filter_map(Weak::upgrade).collect::<Vec<_>>()
    });
    for player in players {
        player.borrow_mut().again();
    }
}

/// Do Windows' own pop-ups come without their sound? They know loud and silent
/// only.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has them"))]
pub fn popups_muted() -> bool {
    volume() == 0.0 || !POPUPS.load(std::sync::atomic::Ordering::Relaxed)
}

static POPUPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// May Windows' pop-ups be heard while Banada is?
pub fn set_popups(heard: bool) {
    POPUPS.store(heard, std::sync::atomic::Ordering::Relaxed);
}

fn scaled(sample: i16, by: f32) -> i16 {
    (f32::from(sample) * by) as i16
}

/// `song` at the app's volume: itself while that is full.
fn at_volume(song: &Arc<Song>) -> Arc<Song> {
    let by = volume();
    if by == 1.0 {
        return song.clone();
    }
    Arc::new(Song { pcm: song.pcm.iter().map(|&s| scaled(s, by)).collect(), rate: song.rate, channels: song.channels })
}

/// `song` from `secs` on, rising out of nothing for 5 ms: no tick where it
/// goes on.
fn rest(song: &Song, secs: f64) -> Song {
    let channels = usize::from(song.channels).max(1);
    let from = ((secs.max(0.0) * f64::from(song.rate)) as usize * channels).min(song.pcm.len());
    let mut pcm = song.pcm[from..].to_vec();
    let over = (song.rate as usize / 200).max(1);
    for (i, sample) in pcm.iter_mut().take(over * channels).enumerate() {
        *sample = scaled(*sample, (i / channels) as f32 / over as f32);
    }
    Song { pcm, rate: song.rate, channels: song.channels }
}

struct Playing {
    out: PlayerOut,
    /// As it was given, at full volume: what is played first, and what goes
    /// round after it.
    song: Option<(Arc<Song>, Option<Arc<Song>>)>,
    /// How far into it `out` was started. Only for what goes round.
    from: f64,
}

impl Playing {
    /// The same from where it is, at the volume as it is now.
    fn again(&mut self) {
        let (Some((first, around)), Some(at)) = (self.song.clone(), self.out.position()) else { return };
        let Some(around) = around else {
            if at < first.seconds() {
                self.out.play(&at_volume(&first), at);
            }
            return;
        };
        let at = self.from + at;
        let left = if at < first.seconds() { rest(&first, at) } else { rest(&around, (at - first.seconds()) % around.seconds()) };
        if self.out.play_looped(&at_volume(&Arc::new(left)), &at_volume(&around)) {
            self.from = at;
        }
    }
}

/// Plays one sound or song at a time, or one that goes round.
pub struct Player(Rc<RefCell<Playing>>);

impl Player {
    pub fn open() -> Option<Player> {
        let playing = Rc::new(RefCell::new(Playing { out: PlayerOut::open()?, song: None, from: 0.0 }));
        PLAYERS.with_borrow_mut(|all| {
            all.retain(|p| p.strong_count() > 0);
            all.push(Rc::downgrade(&playing));
        });
        Some(Player(playing))
    }

    /// Play from this many seconds in, instead of whatever was playing.
    pub fn play(&mut self, song: &Arc<Song>, from: f64) -> bool {
        let mut p = self.0.borrow_mut();
        (p.song, p.from) = (Some((song.clone(), None)), 0.0);
        p.out.play(&at_volume(song), from)
    }

    /// Play `first` once, then `around` over and over until `stop`. Both have
    /// the same rate and channels.
    pub fn play_looped(&mut self, first: &Arc<Song>, around: &Arc<Song>) -> bool {
        let mut p = self.0.borrow_mut();
        (p.song, p.from) = (Some((first.clone(), Some(around.clone()))), 0.0);
        p.out.play_looped(&at_volume(first), &at_volume(around))
    }

    pub fn stop(&mut self) {
        let mut p = self.0.borrow_mut();
        p.song = None;
        p.out.stop();
    }

    /// How many seconds into the song is heard now. `None` while nothing plays.
    pub fn position(&self) -> Option<f64> {
        let p = self.0.borrow();
        p.out.position().map(|at| p.from + at)
    }
}

/// An output that never ends, fed block by block by a thread of its own.
pub struct Stream {
    out: StreamOut,
    /// How loud the last block ended.
    volume: f32,
}

impl Stream {
    pub fn open() -> Option<Stream> {
        StreamOut::open().map(|out| Stream { out, volume: volume() })
    }

    /// Is there room for the next block?
    pub fn free(&self) -> bool {
        self.out.free()
    }

    /// Queue the next block. `false`: the device is gone.
    pub fn write(&mut self, block: &[i16; 2 * BLOCK]) -> bool {
        match turned(block, &mut self.volume, volume()) {
            Some(block) => self.out.write(&block),
            None => self.out.write(block),
        }
    }

    /// Until a block is done, or 20 ms.
    pub fn wait(&self) {
        self.out.wait();
    }

    /// Frames heard since it was opened.
    pub fn played(&mut self) -> u64 {
        self.out.played()
    }
}

/// The block on its way from volume `was` to volume `to`, evenly, so that a
/// slider makes no ticks. `None`: full, as it is.
fn turned(block: &[i16; 2 * BLOCK], was: &mut f32, to: f32) -> Option<Box<[i16; 2 * BLOCK]>> {
    let from = std::mem::replace(was, to);
    if from == 1.0 && to == 1.0 {
        return None;
    }
    let mut out = Box::new(*block);
    for (i, sample) in out.iter_mut().enumerate() {
        *sample = scaled(*sample, from + (to - from) * ((i / 2 + 1) as f32 / BLOCK as f32));
    }
    Some(out)
}

// ------------------------------------------------------ Windows' outputs ---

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

/// The music: one sound output, kept open while the game is.
#[cfg(windows)]
struct WavePlayer {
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
    #[cfg_attr(test, allow(dead_code, reason = "the tests hear loops through `tape`"))]
    fn play_looped(&mut self, first: &Arc<Song>, around: &Arc<Song>) -> bool {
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

/// An output that never ends: small blocks of 16-bit stereo, 44100 frames a
/// second, filled as fast as they are played. For the thread that feeds it,
/// which it puts ahead of the others.
#[cfg(windows)]
struct StreamOut {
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
impl StreamOut {
    pub fn open() -> Option<StreamOut> {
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
        let mut stream = StreamOut { out, done, blocks: Vec::new(), next: 0, played: 0, position: 0 };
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
impl Drop for StreamOut {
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
    type Made = HashMap<(u8, u32), &'static [u8]>;
    static MADE: OnceLock<Mutex<Made>> = OnceLock::new();
    let Ok(mut made) = MADE.get_or_init(Mutex::default).lock() else { return };
    let by = volume();
    if by == 0.0 {
        return;
    }
    // Windows reads it while it plays, so none is ever freed: the three of
    // them, at each of the slider's few volumes that was used.
    let made_at = || -> &'static [u8] { wav(&synth::sound(sound).iter().map(|&s| scaled(s, by)).collect::<Vec<_>>()).leak() };
    let wav = *made.entry((sound as u8, by.to_bits())).or_insert_with(made_at);
    // SAFETY: with SND_MEMORY the "name" is a whole WAV file in memory, and
    // it lives as long as the program.
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::tape as heard;

    /// Every way out of the program: a sound that went round this file would
    /// not follow the volume of the app, or its mute.
    #[test]
    fn nothing_makes_a_sound_but_this_file() {
        const OUTPUTS: [&str; 11] = ["waveOutOpen", "PlaySound", "MessageBeep", "IAudioRenderClient", "XAudio2", "mciSend", "MediaPlayer::", "rodio", "cpal", "WavePlayer", "StreamOut"];
        fn look(folder: &std::path::Path, seen: &mut usize) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    look(&path, seen);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    *seen += 1;
                    let code = std::fs::read_to_string(&path).unwrap();
                    if !path.ends_with("services/sound.rs") {
                        for way in OUTPUTS {
                            assert!(!code.contains(way), "{} uses {way}: play it through services::sound", path.display());
                        }
                    }
                    if code.contains("Toast::new(") {
                        assert!(code.contains("sound(None)"), "{}: a pop-up that mute doesn't reach", path.display());
                    }
                }
            }
        }
        let mut seen = 0;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        look(&root.join("src"), &mut seen);
        look(&root.join("../ui/src"), &mut seen);
        assert!(seen > 300, "{seen} files looked at");
    }

    fn flat(value: i16, secs: usize) -> Arc<Song> {
        Arc::new(Song { pcm: vec![value; 44_100 * secs], rate: 44_100, channels: 1 })
    }

    /// What is heard `secs` in.
    fn level(tape: &heard::Tape, secs: f64) -> f32 {
        tape.buses["x"][(secs * 44_100.0) as usize][0] * 32768.0
    }

    #[test]
    fn what_plays_already_follows_the_volume_too() {
        heard::start();
        heard::at(0.0, "x");
        let mut round = Player::open().unwrap();
        assert!(round.play_looped(&flat(1000, 1), &flat(1000, 2)));
        heard::at(1.0, "x");
        set_volume(0.5);
        heard::at(2.0, "x");
        set_volume(0.0);
        assert!(popups_muted());
        heard::at(3.0, "x");
        set_volume(1.0);
        heard::at(4.0, "x");
        // A stopped one stays stopped, and a new one starts at the volume.
        round.stop();
        set_volume(0.25);
        heard::at(5.0, "x");
        let mut once = Player::open().unwrap();
        assert!(once.play(&flat(1000, 9), 0.0));
        heard::at(6.0, "x");
        let tape = heard::take();
        let heard: Vec<f32> = (0..6).map(|s| level(&tape, f64::from(s) + 0.5).round()).collect();
        assert_eq!(heard, [1000.0, 500.0, 0.0, 1000.0, 0.0, 250.0]);
        set_volume(1.0);
    }

    #[test]
    fn a_stream_slides_to_a_new_volume() {
        let block = [1000i16; 2 * BLOCK];
        let mut at = 1.0;
        // Full: the very same samples.
        assert!(turned(&block, &mut at, 1.0).is_none());
        let down = turned(&block, &mut at, 0.0).unwrap();
        assert!(down[0] > 990 && down[2 * BLOCK - 1] == 0 && down.windows(3).all(|w| w[0] >= w[2]));
        assert!(turned(&block, &mut at, 0.0).unwrap().iter().all(|s| *s == 0));
        let up = turned(&block, &mut at, 0.5).unwrap();
        assert!(up[0] < 10 && up[2 * BLOCK - 1] == 500);
    }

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

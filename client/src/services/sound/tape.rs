//! Outside Windows there is no sound output. A build for UI testing can write
//! down what it would have played instead: with `BANADA_UI_TEST_TAPE` naming a
//! folder, every start and stop goes there with its time and its samples, and
//! `scripts/ui_tape.py` makes one recording of it. So a cloud PC without a
//! sound card can still hand over the app's own sound.

use std::{
    fs::File,
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
#[cfg(not(test))]
use std::sync::Arc;

#[cfg(not(test))]
use super::Song;
use super::BLOCK;

/// The mixer is kept this far ahead, as on Windows.
const AHEAD: u64 = 4 * BLOCK as u64;

struct Tape {
    folder: PathBuf,
    from: Instant,
    log: Mutex<File>,
    outputs: AtomicUsize,
    files: AtomicUsize,
}

fn tape() -> Option<&'static Tape> {
    static TAPE: OnceLock<Option<Tape>> = OnceLock::new();
    let open = || {
        let folder = PathBuf::from(std::env::var_os("BANADA_UI_TEST_TAPE").filter(|_| cfg!(feature = "ui-testing"))?);
        std::fs::create_dir_all(&folder).ok()?;
        let log = Mutex::new(File::create(folder.join("log.txt")).ok()?);
        Some(Tape { folder, from: Instant::now(), log, outputs: AtomicUsize::new(0), files: AtomicUsize::new(0) })
    };
    TAPE.get_or_init(open).as_ref()
}

impl Tape {
    /// One line: when, which output, and what it does.
    fn note(&self, output: usize, what: &str) {
        if let Ok(mut log) = self.log.lock() {
            let _ = writeln!(log, "{:.4} {output} {what}", self.from.elapsed().as_secs_f64());
        }
    }

    #[cfg(not(test))]
    fn keep(&self, song: &Song, from: usize) -> Option<String> {
        let name = format!("{}.raw", self.files.fetch_add(1, Ordering::Relaxed));
        let pcm = song.pcm.get(from..)?;
        std::fs::write(self.folder.join(&name), bytes(pcm)).ok()?;
        Some(format!("{name} {} {}", song.rate, song.channels))
    }
}

fn bytes(pcm: &[i16]) -> Vec<u8> {
    pcm.iter().flat_map(|s| s.to_le_bytes()).collect()
}

/// What plays one sound at a time. (The tests have their own: `services/tape.rs`.)
#[cfg(not(test))]
pub struct Player {
    tape: &'static Tape,
    output: usize,
    /// Since when, from where, and until where it plays (seconds; no end: a loop).
    playing: Option<(Instant, f64, Option<f64>)>,
}

#[cfg(not(test))]
impl Player {
    pub fn open() -> Option<Player> {
        tape().map(|tape| Player { tape, output: tape.outputs.fetch_add(1, Ordering::Relaxed), playing: None })
    }

    pub fn play(&mut self, song: &Arc<Song>, from: f64) -> bool {
        self.stop();
        let frame = (from.max(0.0) * f64::from(song.rate)) as usize;
        let Some(kept) = self.tape.keep(song, frame * usize::from(song.channels)) else { return false };
        self.tape.note(self.output, &format!("play {kept}"));
        self.playing = Some((Instant::now(), from, Some(song.seconds())));
        true
    }

    pub fn play_looped(&mut self, first: &Arc<Song>, around: &Arc<Song>) -> bool {
        if (first.rate, first.channels) != (around.rate, around.channels) || around.pcm.is_empty() || !self.play(first, 0.0) {
            return false;
        }
        let Some(kept) = self.tape.keep(around, 0) else { return false };
        self.tape.note(self.output, &format!("loop {kept}"));
        self.playing = Some((Instant::now(), 0.0, None));
        true
    }

    pub fn stop(&mut self) {
        if self.playing.take().is_some() {
            self.tape.note(self.output, "stop");
        }
    }

    pub fn position(&self) -> Option<f64> {
        let (since, from, end) = self.playing?;
        let at = from + since.elapsed().as_secs_f64();
        Some(end.map_or(at, |end| at.min(end)))
    }
}

#[cfg(not(test))]
impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The output that never ends, taking blocks as fast as they would be heard.
pub struct Stream {
    file: File,
    since: Instant,
    written: u64,
}

impl Stream {
    pub fn open() -> Option<Stream> {
        let tape = tape()?;
        let name = format!("{}.raw", tape.files.fetch_add(1, Ordering::Relaxed));
        let file = File::create(tape.folder.join(&name)).ok()?;
        tape.note(tape.outputs.fetch_add(1, Ordering::Relaxed), &format!("play {name} 44100 2"));
        Some(Stream { file, since: Instant::now(), written: 0 })
    }

    fn clock(&self) -> u64 {
        (self.since.elapsed().as_secs_f64() * 44_100.0) as u64
    }

    pub fn free(&self) -> bool {
        self.written < self.clock() + AHEAD
    }

    pub fn write(&mut self, block: &[i16; 2 * BLOCK]) -> bool {
        self.written += BLOCK as u64;
        self.file.write_all(&bytes(block)).is_ok()
    }

    pub fn wait(&self) {
        std::thread::sleep(Duration::from_millis(5));
    }

    pub fn played(&mut self) -> u64 {
        self.clock().min(self.written)
    }
}

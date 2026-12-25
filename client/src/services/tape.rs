//! What would come out of the speakers, written down instead: every sound that
//! goes through a `Player` is added up here just as Windows adds them up, on the
//! test's own clock, so that the balance can be measured (`balance`). (The
//! running app is recorded by `sound/tape.rs`.)

use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

use super::sound::Song;

/// Frames a second of the tape.
pub const RATE: u32 = 44_100;

/// One player's sound: `song`, then `around` over and over.
struct Voice {
    player: u64,
    bus: &'static str,
    song: Arc<Song>,
    around: Option<Arc<Song>>,
    /// Frames of `song` heard.
    at: f64,
}

impl Voice {
    /// The next frame, or `None` once it is over.
    fn next(&mut self) -> Option<[f32; 2]> {
        let frames = |s: &Song| s.pcm.len() / usize::from(s.channels.max(1));
        while self.at as usize >= frames(&self.song) {
            let around = self.around.clone().filter(|a| !a.pcm.is_empty())?;
            self.at -= frames(&self.song) as f64;
            self.song = around;
        }
        let (n, part) = (self.at as usize, self.at.fract() as f32);
        let channels = usize::from(self.song.channels);
        let sample = |frame: usize, side: usize| {
            let at = frame * channels + side.min(channels - 1);
            f32::from(self.song.pcm.get(at).copied().unwrap_or(0)) / 32768.0
        };
        let out = [0, 1].map(|side| sample(n, side) + (sample(n + 1, side) - sample(n, side)) * part);
        self.at += f64::from(self.song.rate) / f64::from(RATE);
        Some(out)
    }
}

/// The tape: what each group of sounds (`bus`) gave, apart.
#[derive(Default)]
pub struct Tape {
    pub buses: BTreeMap<&'static str, Vec<[f32; 2]>>,
    voices: Vec<Voice>,
    bus: &'static str,
    players: u64,
    made: usize,
}

impl Tape {
    /// Write down everything until `frame`.
    fn upto(&mut self, frame: usize) {
        for voice in &mut self.voices {
            let bus = self.buses.entry(voice.bus).or_default();
            bus.resize(bus.len().max(frame), [0.0; 2]);
            for out in &mut bus[self.made.min(frame)..frame] {
                let Some([l, r]) = voice.next() else {
                    voice.player = 0;
                    break;
                };
                (out[0], out[1]) = (out[0] + l, out[1] + r);
            }
        }
        self.voices.retain(|v| v.player != 0);
        self.made = self.made.max(frame);
    }
}

thread_local! {
    static TAPE: RefCell<Option<Tape>> = RefCell::default();
}

fn with<T>(f: impl FnOnce(&mut Tape) -> T) -> Option<T> {
    TAPE.with_borrow_mut(|t| t.as_mut().map(f))
}

/// From here on this thread's players are heard by a new tape.
pub fn start() {
    TAPE.set(Some(Tape::default()));
}

/// The clock: everything until `secs` has been heard. What follows is written
/// on `bus`.
pub fn at(secs: f64, bus: &'static str) {
    with(|t| {
        t.upto((secs * f64::from(RATE)).round() as usize);
        t.bus = bus;
    });
}

pub fn take() -> Tape {
    TAPE.take().unwrap_or_default()
}

/// Stands in for a sound output (`sound::Player`): there is one only while a
/// tape runs.
pub struct Player {
    id: u64,
    from: f64,
    playing: bool,
}

impl Player {
    pub fn open() -> Option<Player> {
        with(|t| {
            t.players += 1;
            Player { id: t.players, from: 0.0, playing: false }
        })
    }

    fn put(&mut self, song: &Arc<Song>, around: Option<Arc<Song>>, from: f64) -> bool {
        self.stop();
        self.from = from;
        self.playing = with(|t| {
            let at = from.max(0.0) * f64::from(song.rate);
            t.voices.push(Voice { player: self.id, bus: t.bus, song: song.clone(), around, at });
        })
        .is_some();
        self.playing
    }

    pub fn play(&mut self, song: &Arc<Song>, from: f64) -> bool {
        self.put(song, None, from)
    }

    pub fn play_looped(&mut self, first: &Arc<Song>, around: &Arc<Song>) -> bool {
        self.put(first, Some(around.clone()), 0.0)
    }

    pub fn stop(&mut self) {
        self.playing = false;
        with(|t| t.voices.retain(|v| v.player != self.id));
    }

    pub fn position(&self) -> Option<f64> {
        self.playing.then_some(self.from)
    }
}

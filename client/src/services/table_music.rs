//! Quiet music: on Banada's pages and at the card tables, one set of tracks,
//! so that there are never two of them. The shell says each frame whether it
//! may be heard (`tick`): at the window, switched on, not paused, not on a page
//! with music of its own (Igloo 21's song, Polar Pulse) and nothing else
//! playing on this PC. It comes in and goes out softly, and goes on from where
//! it was. The tracks may not lie in the public repo, so `build.rs` packs them
//! from the release PC's sounds folder; a build without them is silent.
//!
//! `Desk` is the mixing, in plain numbers. It runs on a thread of its own with
//! an output of its own; another thread decodes the track that comes next.

use std::{
    cell::RefCell,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
        Arc,
    },
    thread,
    time::Duration,
};

use eframe::egui;

use super::{
    brick_sounds::music as bricks,
    card_sounds::{decode, level},
    sound::{Song, Stream, BLOCK},
};

include!(concat!(env!("OUT_DIR"), "/music.rs"));

/// Is there anything to hear?
pub const HAVE: bool = !MUSIC.is_empty();

/// Under the cards and the voices, and over Home's wind and fire.
const SOFT: f32 = 0.44;
/// At Plinko it is this much louder (2 dB), over the igloo's wind and fire.
pub const AT_PLINKO: f32 = 1.26;
/// Brick by Brick's own songs: 1.5 dB over the samples' level, so slightly
/// louder, as Thomas asked on hearing them in the app (2026-12-26).
const AT_BRICKS: f32 = 1.19;
/// What is left of it while somebody speaks.
const ASIDE: f32 = 0.6;
/// This long with nothing else playing before it starts, so that a player that
/// is only just heard of isn't talked over, and so that a game's own song has
/// gone before this one comes back.
const WAIT: f64 = 2.5;
/// Frames a second. The tracks are all at this rate, in stereo.
const RATE: u64 = 44_100;
/// It comes in over this long, and goes over this long.
const IN_SECS: f32 = 2.0;
const OUT_SECS: f32 = 0.8;
/// A lower volume is reached over this long, and a higher one over this long.
const DOWN_SECS: f32 = 0.3;
const UP_SECS: f32 = 1.5;
/// A track goes round until it has played this long, then the next comes.
const TURN: u64 = 180 * RATE;
/// Two tracks cross over this long.
const CROSS: u64 = 3 * RATE;
/// The next one is unpacked this long before it is wanted.
const AHEAD: u64 = 15 * RATE;
/// Between tries for a sound output.
const RETRY: Duration = Duration::from_secs(3);

fn frames(song: &Song) -> u64 {
    (song.pcm.len() / 2) as u64
}

fn frame_of(song: &Song, at: u64) -> [f32; 2] {
    let first = (at % frames(song)) as usize * 2;
    [f32::from(song.pcm[first]), f32::from(song.pcm[first + 1])]
}

/// How long a track is on: whole rounds of it, at least `TURN`.
fn turn_of(song: &Song) -> u64 {
    frames(song) * TURN.div_ceil(frames(song).max(1)).max(1)
}

/// Something that plays for a while: a packed track, going round, or a song of
/// Brick by Brick's, once.
struct Track {
    song: Arc<Song>,
    /// Frames it is on for.
    turn: u64,
    /// The chord of each bar and the frames a bar is, where the notes of the
    /// page are to be in tune with it.
    chords: Vec<u8>,
    bar: u64,
}

impl Track {
    fn around(song: Arc<Song>) -> Track {
        Track { turn: turn_of(&song), song, chords: Vec::new(), bar: 0 }
    }

    fn chord(&self, at: u64) -> u8 {
        at.checked_div(self.bar).and_then(|bar| self.chords.get(bar as usize).or(self.chords.last())).copied().unwrap_or(0)
    }
}

/// What a band plays: the packed tracks, or Brick by Brick's own songs, made
/// from this run's seed.
#[derive(Clone, Copy)]
enum Source {
    Tracks,
    Bricks(u64),
}

impl Source {
    fn get(self, n: usize) -> Option<Track> {
        match self {
            Source::Tracks => track(n).map(Track::around),
            Source::Bricks(seed) => {
                let p = bricks::piece(seed, n);
                let song = Arc::new(Song { pcm: p.pcm, rate: RATE as u32, channels: 2 });
                Some(Track { turn: frames(&song), song, chords: p.chords, bar: p.bar })
            }
        }
    }

    /// Where the count of turns goes on to. The songs never start over.
    fn after(self, n: usize) -> usize {
        match self {
            Source::Tracks => (n + 1) % MUSIC.len().max(1),
            Source::Bricks(_) => n + 1,
        }
    }
}

/// One quiet phrase on the music bus. It follows the same duck, pause and
/// fade as the page, and cannot stack with another phrase.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phrase {
    Felt,
    Strings,
    Hatch,
    Maple,
}

impl Phrase {
    fn decode(self) -> Option<Arc<Song>> {
        use super::signatures::*;
        let bytes = match self {
            Self::Felt => FELT,
            Self::Strings => STRINGS,
            Self::Hatch => HATCH,
            Self::Maple => MAPLE,
        };
        let song = decode(bytes?)?;
        (u64::from(song.rate) == RATE && song.channels == 2 && frames(&song) > 0).then(|| Arc::new(song))
    }
}

/// What plays, how far it got and how loud.
struct Desk {
    now: Track,
    phrase: Option<(Arc<Song>, u64)>,
    /// Frames of `now` played, over all its rounds.
    at: u64,
    next: Option<Track>,
    /// Frames into the cross to `next`.
    cross: u64,
    /// 0 is silent, 1 is all the way in.
    fade: f32,
    /// The volume it is on the way to, and where it is.
    level: f32,
    to: f32,
    wanted: bool,
}

impl Desk {
    fn new(now: Track, at: u64) -> Desk {
        Desk { now, at, phrase: None, next: None, cross: 0, fade: 0.0, level: 0.0, to: 0.0, wanted: false }
    }

    /// `level`: how loud (1: the recording), `None` to fade away.
    fn set(&mut self, level: Option<f32>) {
        self.wanted = level.is_some();
        if let Some(level) = level {
            self.to = level;
            if self.fade == 0.0 {
                self.level = level;
            }
        }
    }

    fn silent(&self) -> bool {
        !self.wanted && self.fade == 0.0
    }

    /// Should the next track be on its way?
    fn wants_next(&self) -> bool {
        self.next.is_none() && self.at + AHEAD >= self.now.turn
    }

    /// The chord that is on.
    fn chord(&self) -> u8 {
        if self.silent() {
            0
        } else {
            self.now.chord(self.at)
        }
    }

    /// The next frames, left and right taking turns. `true`: the next track has
    /// taken over.
    fn render(&mut self, out: &mut [i16]) -> bool {
        let second = RATE as f32;
        let mut moved = false;
        for pair in out.as_chunks_mut::<2>().0 {
            self.fade = if self.wanted {
                (self.fade + 1.0 / (IN_SECS * second)).min(1.0)
            } else {
                (self.fade - 1.0 / (OUT_SECS * second)).max(0.0)
            };
            let over = if self.to < self.level { DOWN_SECS } else { UP_SECS };
            self.level += (self.to - self.level) / (over / 3.0 * second);
            if self.silent() {
                *pair = [0, 0];
                continue;
            }
            let mut sound = frame_of(&self.now.song, self.at);
            // A track that is late unpacking: this one goes round once more.
            let crossing = self.cross > 0 || self.at + CROSS >= self.now.turn;
            if let Some(next) = self.next.as_ref().filter(|_| crossing) {
                let over = self.cross as f32 / CROSS as f32;
                let coming = frame_of(&next.song, self.cross);
                sound = [0, 1].map(|i| sound[i] * (1.0 - over) + coming[i] * over);
                self.cross += 1;
            }
            if let Some((clip, pos)) = &mut self.phrase {
                let note = frame_of(clip, *pos);
                sound = [0, 1].map(|i| sound[i] + note[i] * 0.34);
                *pos += 1;
                if *pos == frames(clip) {
                    self.phrase = None;
                }
            }
            self.at += 1;
            if self.cross >= CROSS {
                if let Some(next) = self.next.take() {
                    (self.now, self.at, self.cross, moved) = (next, CROSS, 0, true);
                }
            }
            let gain = self.fade * self.level;
            *pair = sound.map(|s| (s * gain) as i16);
        }
        moved
    }
}

/// A packed track, if it is one that can be mixed.
fn track(n: usize) -> Option<Arc<Song>> {
    let song = decode(MUSIC.get(n % MUSIC.len().max(1))?)?;
    (u64::from(song.rate) == RATE && song.channels == 2 && song.pcm.len() >= 2).then(|| Arc::new(song))
}

type Request = (Option<f32>, Option<Phrase>);

/// The music's thread. It holds the output and a track only while there is
/// something to hear, and remembers where it was.
fn run(words: Receiver<Request>, source: Source) {
    // Decode before opening the stream, never on a UI frame or in render.
    let phrases = [Phrase::Felt, Phrase::Strings, Phrase::Hatch, Phrase::Maple].map(|cue| {
        if (cue == Phrase::Maple) == matches!(source, Source::Bricks(_)) { cue.decode() } else { None }
    });
    let mut pending = None;
    let mut want: Option<f32> = None;
    // Where to go on: which track, and how far into its turn.
    let (mut which, mut from) = (0, 0);
    let mut on: Option<(Stream, Desk)> = None;
    let mut unpacking: Option<Receiver<Option<Track>>> = None;
    loop {
        loop {
            match words.try_recv() {
                Ok((level, cue)) => {
                    want = level;
                    pending = level.and(cue.or(pending));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let Some((stream, desk)) = &mut on else {
            if want.is_some() {
                on = source.get(which).and_then(|track| Stream::open().map(|stream| (stream, Desk::new(track, from))));
            }
            if on.is_none() {
                // Nothing to play, or no sound card: wait without spinning.
                match words.recv_timeout(RETRY) {
                    Ok((level, cue)) => (want, pending) = (level, cue),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            continue;
        };
        desk.set(want);
        if let Some(phrase) = pending.take() {
            if desk.phrase.is_none() {
                desk.phrase = phrases[phrase as usize].clone().map(|song| (song, 0));
            }
        }
        if desk.wants_next() && unpacking.is_none() {
            let (give, given) = mpsc::channel();
            let n = source.after(which);
            let _ = thread::Builder::new().name("music-unpack".into()).spawn(move || give.send(source.get(n)));
            unpacking = Some(given);
        }
        if let Some(Ok(song)) = unpacking.as_ref().map(Receiver::try_recv) {
            (desk.next, unpacking) = (song, None);
        }
        let mut gone = false;
        let mut block = [0i16; 2 * BLOCK];
        while stream.free() && !desk.silent() {
            if desk.render(&mut block) {
                which = source.after(which);
            }
            if !stream.write(&block) {
                gone = true;
                break;
            }
        }
        if matches!(source, Source::Bricks(_)) {
            bricks::set_chord(if gone { 0 } else { desk.chord() });
        }
        if gone || desk.silent() {
            from = desk.at;
            (on, unpacking) = (None, None);
        } else {
            stream.wait();
        }
    }
}

#[derive(Default)]
struct Band {
    say: Option<Sender<Request>>,
    pending: Option<Phrase>,
    home: bool,
    last_home: Option<f64>,
    /// Since when it may be heard.
    since: Option<f64>,
    level: Option<f32>,
}

impl Band {
    fn tick(&mut self, ctx: &egui::Context, source: Source, notch: Option<u8>, lift: f32, paused: bool, talking: bool) {
        let now = ctx.input(|i| i.time);
        let free = notch.filter(|_| HAVE || matches!(source, Source::Bricks(_)));
        if free.is_none() {
            self.since = None;
        }
        let waits = free.map_or(0.0, |_| WAIT - (now - *self.since.get_or_insert(now)));
        if waits > 0.0 && !paused {
            ctx.request_repaint_after(Duration::from_secs_f64(waits));
        }
        // Pausing isn't leaving: the key starts it again at once.
        let heard = free.filter(|_| !paused && waits <= 0.0).map(|notch| level(notch) * SOFT * lift * if talking { ASIDE } else { 1.0 });
        // A cue on a muted page expires. Do not replay it on unmute.
        let cue = if waits > 0.0 && !paused && self.home && matches!(self.pending, Some(Phrase::Felt | Phrase::Strings)) {
            None
        } else {
            self.pending.take().filter(|_| heard.is_some())
        };
        if matches!(cue, Some(Phrase::Felt | Phrase::Strings)) {
            self.last_home = Some(now);
        }
        if heard == self.level && cue.is_none() {
            return;
        }
        self.level = heard;
        if self.say.is_none() && heard.is_some() {
            let (say, words) = mpsc::channel();
            if thread::Builder::new().name("music".into()).spawn(move || run(words, source)).is_ok() {
                self.say = Some(say);
            }
        }
        if let Some(say) = &self.say {
            // A thread that could not be kept is silence.
            let _ = say.send((heard, cue));
        }
    }
}

thread_local! {
    // The UI thread's alone.
    static BAND: RefCell<Band> = RefCell::default();
    static BRICK_BAND: RefCell<Band> = RefCell::default();
    /// This run's: Brick by Brick's songs are new every time Banada starts.
    static SEED: u64 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
}

/// A first visit and the occasional return home. Moving between pages
/// quickly must not keep restarting the signature.
pub fn home(ctx: &egui::Context, here: bool) {
    BAND.with_borrow_mut(|band| {
        let now = ctx.input(|i| i.time);
        if here && !band.home && band.last_home.is_none_or(|last| now - last > 90.0) {
            band.pending = Some(if band.last_home.is_none() { Phrase::Felt } else { Phrase::Strings });
        }
        if !here && matches!(band.pending, Some(Phrase::Felt | Phrase::Strings)) {
            band.pending = None;
        }
        band.home = here;
    });
}

pub fn hatch() {
    BAND.with_borrow_mut(|band| band.pending = Some(Phrase::Hatch));
}

pub fn built() {
    BRICK_BAND.with_borrow_mut(|band| band.pending = Some(Phrase::Maple));
}

/// Every frame: `notch` is its volume, `None` when it may not be heard here and
/// now. `lift`: 1, or `AT_PLINKO`. `paused`: the player's own pause. `talking`: somebody speaks, and it
/// gives way.
pub fn tick(ctx: &egui::Context, notch: Option<u8>, lift: f32, paused: bool, talking: bool) {
    BAND.with_borrow_mut(|b| b.tick(ctx, Source::Tracks, notch, lift, paused, talking));
}

/// The same for Brick by Brick's own music, which is heard in its place.
pub fn tick_bricks(ctx: &egui::Context, notch: Option<u8>, paused: bool, talking: bool) {
    let source = Source::Bricks(SEED.with(|s| *s));
    BRICK_BAND.with_borrow_mut(|b| b.tick(ctx, source, notch, AT_BRICKS, paused, talking));
}

/// Track `n` from `from` seconds in, as it is heard at `notch` once it has come
/// in, with somebody speaking or not in each 60th of a second: for `balance`.
#[cfg(test)]
pub fn heard(n: usize, from: f64, talking: &[bool], notch: u8, lift: f32, home: bool) -> Option<Vec<i16>> {
    Some(hear(Track::around(track(n)?), from, talking, notch, lift, home.then_some((0, Phrase::Felt))))
}

/// Brick by Brick's first song, the same way.
#[cfg(test)]
pub fn heard_bricks(from: f64, talking: &[bool], notch: u8) -> Option<Vec<i16>> {
    Some(hear(Source::Bricks(3).get(0)?, from, talking, notch, AT_BRICKS, Some((16 * 60, Phrase::Maple))))
}

#[cfg(test)]
fn hear(track: Track, from: f64, talking: &[bool], notch: u8, lift: f32, phrase: Option<(usize, Phrase)>) -> Vec<i16> {
    let mut desk = Desk::new(track, (from * RATE as f64) as u64);
    desk.set(Some(level(notch) * SOFT * lift));
    desk.fade = 1.0;
    let mut out = vec![0; talking.len() * RATE as usize / 60 * 2];
    for (i, (block, &talking)) in out.chunks_mut(RATE as usize / 60 * 2).zip(talking).enumerate() {
        if let Some((_, cue)) = phrase.filter(|(at, _)| i == *at) {
            desk.phrase = cue.decode().map(|song| (song, 0));
        }
        desk.set(Some(level(notch) * SOFT * lift * if talking { ASIDE } else { 1.0 }));
        desk.render(block);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(value: i16, secs: u64) -> Track {
        Track::around(Arc::new(Song { pcm: vec![value; (secs * RATE) as usize * 2], rate: RATE as u32, channels: 2 }))
    }

    fn run_for(desk: &mut Desk, secs: f64) -> (Vec<i16>, bool) {
        let mut out = vec![0; (secs * RATE as f64) as usize * 2];
        let moved = desk.render(&mut out);
        (out, moved)
    }

    #[test]
    fn every_packed_signature_is_a_stereo_phrase() {
        use super::super::signatures::*;
        for bytes in [FELT, STRINGS, HATCH, MAPLE, RARE_HAND].into_iter().flatten() {
            let phrase = decode(bytes).unwrap();
            assert_eq!((phrase.channels, u64::from(phrase.rate)), (2, RATE));
            assert!((phrase.seconds() - 4.8).abs() < 0.01);
        }
    }

    #[test]
    fn windowlight_shares_the_music_fader_and_ends_once() {
        let mut desk = Desk::new(flat(0, 10), 0);
        desk.phrase = Some((flat(10_000, 1).song, 0));
        let (silent, _) = run_for(&mut desk, 0.1);
        assert!(silent.iter().all(|&v| v == 0));
        desk.set(Some(0.5));
        desk.fade = 1.0;
        let (heard, _) = run_for(&mut desk, 1.1);
        assert_eq!(heard[0], 1700);
        assert!(heard[(RATE * 2) as usize..].iter().all(|&v| v == 0));
        assert!(desk.phrase.is_none());
    }

    #[test]
    fn the_packed_tracks_are_sounds_it_can_mix() {
        for n in 0..MUSIC.len() {
            assert!(track(n).is_some_and(|song| song.seconds() > 5.0), "not a track");
        }
    }

    #[test]
    fn it_comes_in_and_goes_out_softly_and_goes_on_from_there() {
        let mut desk = Desk::new(flat(1000, 10), 0);
        desk.set(Some(1.0));
        let (out, _) = run_for(&mut desk, 3.0);
        let at = |secs: f64| out[(secs * RATE as f64) as usize * 2];
        assert!(at(0.0) == 0 && (450..550).contains(&at(1.0)) && at(2.5) >= 999, "{} {} {}", at(0.0), at(1.0), at(2.5));
        desk.set(None);
        let (out, _) = run_for(&mut desk, 1.0);
        assert!(out[0] >= 990 && out[out.len() - 1] == 0 && desk.silent());
        // Three seconds in, and 0.8 of fading.
        assert!(desk.at.abs_diff((3.8 * RATE as f64) as u64) < 100, "{}", desk.at);
    }

    #[test]
    fn a_new_volume_is_slid_to() {
        let mut desk = Desk::new(flat(1000, 10), 0);
        desk.set(Some(1.0));
        run_for(&mut desk, 3.0);
        desk.set(Some(0.5));
        let (out, _) = run_for(&mut desk, 1.0);
        assert!(out[0] >= 990 && (495..505).contains(&out[out.len() - 1]));
    }

    #[test]
    fn the_next_track_is_crossed_into() {
        let turn = flat(0, 10).turn;
        assert_eq!(turn, TURN);
        let mut desk = Desk::new(flat(1000, 10), turn - AHEAD);
        assert!(desk.wants_next());
        desk.next = Some(flat(-1000, 10));
        desk.fade = 1.0;
        desk.set(Some(1.0));
        desk.level = 1.0;
        let (out, moved) = run_for(&mut desk, 16.0);
        let at = |secs: f64| out[(secs * RATE as f64) as usize * 2];
        assert!(at(11.0) == 1000 && at(13.5).abs() < 20 && at(15.5) == -1000, "{} {} {}", at(11.0), at(13.5), at(15.5));
        assert!(moved && desk.next.is_none());
    }

    #[test]
    fn a_song_of_the_bricks_says_the_chord_of_the_bar_it_is_in() {
        let mut track = flat(1000, 10);
        (track.chords, track.bar) = (vec![1, 4], RATE);
        let mut desk = Desk::new(track, 0);
        assert_eq!(desk.chord(), 0, "not heard yet");
        desk.set(Some(1.0));
        run_for(&mut desk, 0.5);
        assert_eq!(desk.chord(), 1);
        run_for(&mut desk, 1.0);
        assert_eq!(desk.chord(), 4);
        desk.set(None);
        run_for(&mut desk, 1.0);
        assert_eq!(desk.chord(), 0);
    }
}

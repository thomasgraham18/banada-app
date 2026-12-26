//! What Home sounds like: wind over the village, the campfire while it is out,
//! and the buddy's steps in the snow. (The recording of the room inside the
//! igloo is packed here too; `igloo_sound` plays it.) Home says each frame what there is to
//! hear with `home`; the shell's `tick` starts and stops it, so leaving the
//! page or the window is enough to quiet it. The wind and the fire have a thread
//! and an output of their own, so that they can step back while somebody speaks. A PC without a sound card stays
//! silent, and so does a build without the recordings.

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
    card_sounds::{decode, level},
    mixer::{Ease, ASIDE, RATE},
    sound::{Player, Song, Stream, BLOCK},
};

// The recordings (`WIND`, `FIRE`, `ROOM`, and `STEPS`, played in turn), as OGG files.
// They may not lie in the public repo, so `build.rs` packs in what it finds
// on the PC that builds.
include!(concat!(env!("OUT_DIR"), "/places.rs"));

/// Is there anything to hear?
pub const HAVE: bool = WIND.is_some() || FIRE.is_some() || !STEPS.is_empty();
/// Is there a room to hear in the igloo?
pub const HAVE_ROOM: bool = ROOM.is_some();

/// A loop's end runs into its start over this long.
const JOIN_SECS: f64 = 1.0;
/// A loop comes in over this long.
const IN_SECS: f64 = 1.5;
/// And goes over this long: no more than it takes to leave no tick.
const OUT_SECS: f32 = 0.05;
/// Between tries for a sound output.
const RETRY: Duration = Duration::from_secs(3);
/// This far along (stage units) is another step.
const STRIDE: f32 = 8.0;
/// Steps are never closer than this.
const STEP_APART: f64 = 0.4;
/// Home is drawn at least this often while it sounds, so that `tick` hears of
/// it when it is gone.
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// What Home last said.
#[derive(Clone, Copy, Default)]
struct Heard {
    pass: u64,
    fire: bool,
}

/// Tells steps from standing about.
#[derive(Default)]
struct Walker {
    /// Where the last step was, and when.
    last: Option<(f32, f64)>,
}

impl Walker {
    /// The buddy is `x` along at `now`, `up` off the ground: is that a step?
    fn step(&mut self, x: f32, up: f32, now: f64) -> bool {
        let Some((from, when)) = self.last else {
            self.last = Some((x, now));
            return false;
        };
        let stepped = up < 1.0 && (x - from).abs() >= STRIDE && now - when >= STEP_APART;
        // Far off after a long while is another visit, not a walk.
        let back = now - when > 2.0 && (x - from).abs() >= STRIDE;
        if stepped || back {
            self.last = Some((x, now));
        }
        stepped && !back
    }
}

/// The song made to go round: its last second is mixed into its first, so the
/// end leads straight on to the start.
pub(super) fn seamless(mut song: Song) -> Song {
    let channels = usize::from(song.channels).max(1);
    let frames = song.pcm.len() / channels;
    let join = ((f64::from(song.rate) * JOIN_SECS) as usize).min(frames / 4);
    let tail = song.pcm.split_off((frames - join) * channels);
    for (i, (head, end)) in song.pcm.iter_mut().zip(&tail).enumerate() {
        // Equal power: two unlike stretches of noise keep their loudness.
        let into = (i / channels) as f32 / join as f32 * std::f32::consts::FRAC_PI_2;
        *head = (f32::from(*head) * into.sin() + f32::from(*end) * into.cos()) as i16;
    }
    song
}

/// What of Home is to be heard, and how loud (1: the recording).
#[derive(Clone, Copy, Default, PartialEq)]
struct Want {
    wind: Option<f32>,
    fire: Option<f32>,
    /// Somebody speaks: both give way.
    talking: bool,
}

/// One recording going round.
struct Loop {
    song: Song,
    at: usize,
    /// 0 is silent, 1 is all the way in.
    fade: f32,
    level: Ease,
    wanted: bool,
}

impl Loop {
    fn new(song: Song) -> Loop {
        Loop { song: seamless(song), at: 0, fade: 0.0, level: Ease::at(0.0), wanted: false }
    }

    fn set(&mut self, want: Option<f32>) {
        self.wanted = want.is_some();
        if let Some(level) = want {
            if self.fade == 0.0 {
                (self.at, self.level) = (0, Ease::at(level));
            }
            self.level.to(level, 0.1);
        }
    }

    fn next(&mut self) -> [f32; 2] {
        let step = 1.0 / RATE as f32;
        self.fade = if self.wanted { (self.fade + step / IN_SECS as f32).min(1.0) } else { (self.fade - step / OUT_SECS).max(0.0) };
        let channels = usize::from(self.song.channels).max(1);
        if self.fade == 0.0 || self.song.pcm.len() < channels {
            return [0.0; 2];
        }
        let first = self.at * channels;
        self.at = (self.at + 1) % (self.song.pcm.len() / channels);
        let gain = self.fade * self.level.next();
        [first, first + channels - 1].map(|i| f32::from(self.song.pcm[i]) * gain)
    }
}

/// Home's wind and fire, mixed.
struct Desk {
    wind: Option<Loop>,
    fire: Option<Loop>,
    talk: Ease,
    wanted: bool,
}

impl Desk {
    fn new() -> Desk {
        let unpack = |bytes: Option<&[u8]>| bytes.and_then(decode).filter(|s| s.rate == RATE).map(Loop::new);
        Desk { wind: unpack(WIND), fire: unpack(FIRE), talk: Ease::at(1.0), wanted: false }
    }

    fn set(&mut self, want: Want) {
        for (one, level) in [(&mut self.wind, want.wind), (&mut self.fire, want.fire)] {
            if let Some(one) = one {
                one.set(level);
            }
        }
        self.wanted = want.wind.is_some() || want.fire.is_some();
        // As the igloo's fire does (`mixer`): down at once, back slowly.
        self.talk.to(if want.talking { ASIDE } else { 1.0 }, if want.talking { 0.1 } else { 0.5 });
    }

    fn silent(&self) -> bool {
        !self.wanted && [&self.wind, &self.fire].into_iter().flatten().all(|l| l.fade == 0.0)
    }

    fn render(&mut self, out: &mut [i16]) {
        for pair in out.as_chunks_mut::<2>().0 {
            let aside = self.talk.next();
            let mut sum = [0.0; 2];
            for one in [&mut self.wind, &mut self.fire].into_iter().flatten() {
                let [l, r] = one.next();
                sum = [sum[0] + l, sum[1] + r];
            }
            *pair = sum.map(|s| (s * aside) as i16);
        }
    }
}

/// The thread of the wind and the fire. It holds the output and the recordings
/// only while there is something to hear.
fn run(words: Receiver<Want>) {
    let mut want = Want::default();
    let mut on: Option<(Stream, Desk)> = None;
    loop {
        loop {
            match words.try_recv() {
                Ok(word) => want = word,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let Some((stream, desk)) = &mut on else {
            if want.wind.is_some() || want.fire.is_some() {
                on = Stream::open().map(|stream| (stream, Desk::new()));
            }
            if on.is_none() {
                // Nothing to play, or no sound card: wait without spinning.
                match words.recv_timeout(RETRY) {
                    Ok(word) => want = word,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            continue;
        };
        desk.set(want);
        let mut gone = false;
        let mut block = [0i16; 2 * BLOCK];
        while stream.free() && !desk.silent() {
            desk.render(&mut block);
            if !stream.write(&block) {
                gone = true;
                break;
            }
        }
        if gone || desk.silent() {
            on = None;
        } else {
            stream.wait();
        }
    }
}

/// The UI thread's end of it.
#[derive(Default)]
struct Bed {
    say: Option<Sender<Want>>,
    want: Want,
}

impl Bed {
    fn set(&mut self, want: Want) {
        if std::mem::replace(&mut self.want, want) == want {
            return;
        }
        if self.say.is_none() {
            if want.wind.is_none() && want.fire.is_none() {
                return;
            }
            let (say, words) = mpsc::channel();
            if thread::Builder::new().name("village".into()).spawn(move || run(words)).is_ok() {
                self.say = Some(say);
            }
        }
        if let Some(say) = &self.say {
            // A thread that could not be kept is silence.
            let _ = say.send(want);
        }
    }
}

#[derive(Default)]
struct Playing {
    bed: Bed,
    step: Option<Player>,
    next_step: usize,
}

impl Playing {
    fn step(&mut self, notch: u8, talking: bool) {
        if STEPS.is_empty() {
            return;
        }
        self.step = self.step.take().or_else(Player::open);
        let Some(player) = &mut self.step else { return };
        let Some(mut song) = decode(STEPS[self.next_step % STEPS.len()]) else { return };
        self.next_step += 1;
        let gain = level(notch) * if talking { ASIDE } else { 1.0 };
        song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
        player.play(&Arc::new(song), 0.0);
    }
}

thread_local! {
    // The UI thread's alone.
    static HEARD: RefCell<Option<Heard>> = RefCell::default();
    static WALKER: RefCell<Walker> = RefCell::default();
    static STEPPED: RefCell<bool> = RefCell::default();
    static PLAYING: RefCell<Playing> = RefCell::default();
}

/// Home is on screen: `fire` if the campfire is out, and where the buddy is
/// (`x` along, `up` off the ground).
pub fn home(ctx: &egui::Context, fire: bool, x: f32, up: f32) {
    if !HAVE {
        return;
    }
    let (pass, now) = (ctx.cumulative_pass_nr(), ctx.input(|i| i.time));
    HEARD.set(Some(Heard { pass, fire }));
    if WALKER.with_borrow_mut(|w| w.step(x, up, now)) {
        STEPPED.set(true);
        ctx.request_repaint();
    }
    ctx.request_repaint_after(LOOK_AGAIN);
}

/// Let one step be heard, at a newly picked volume.
pub fn sample() {
    STEPPED.set(true);
}

/// Every frame: start and stop to match, at `notch` (`None`: switched off, or
/// nobody is at the window). `talking`: somebody speaks, and it gives way.
pub fn tick(ctx: &egui::Context, notch: Option<u8>, talking: bool) {
    let pass = ctx.cumulative_pass_nr();
    let here = HEARD.with_borrow(|h| h.filter(|h| pass.saturating_sub(h.pass) <= 1));
    let stepped = STEPPED.replace(false);
    PLAYING.with_borrow_mut(|p| {
        let home = notch.filter(|_| here.is_some());
        let wind = home.filter(|_| WIND.is_some()).map(level);
        let fire = home.filter(|_| FIRE.is_some() && here.is_some_and(|h| h.fire)).map(level);
        p.bed.set(Want { wind, fire, talking });
        if let Some(notch) = notch.filter(|_| stepped) {
            p.step(notch, talking);
        }
    });
}

/// Home's wind and fire as they are heard at `notch` from the moment they
/// start, with somebody speaking or not in each 60th of a second: for `balance`.
#[cfg(test)]
pub fn heard(talking: &[bool], notch: u8) -> Vec<i16> {
    let mut desk = Desk::new();
    let mut out = vec![0; talking.len() * RATE as usize / 60 * 2];
    for (block, &talking) in out.chunks_mut(RATE as usize / 60 * 2).zip(talking) {
        desk.set(Want { wind: Some(level(notch)), fire: Some(level(notch)), talking });
        desk.render(block);
    }
    out
}

/// Was a recording of the room packed into this build?
pub fn has_room() -> bool {
    ROOM.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the recordings are packed in, each must be one that plays.
    #[test]
    fn the_packed_recordings_are_sounds() {
        for recording in WIND.into_iter().chain(FIRE).chain(ROOM).chain(STEPS.iter().copied()) {
            assert!(decode(recording).is_some_and(|song| song.seconds() > 0.05), "not an OGG sound");
        }
    }

    #[test]
    fn a_loop_ends_where_it_starts() {
        // A slow ramp: unjoined, it would jump from 4000 back to 0.
        let ramp = Song { pcm: (0..4000).collect(), rate: 1000, channels: 1 };
        let around = seamless(ramp);
        assert_eq!(around.pcm.len(), 3000);
        assert_eq!(around.pcm[0], 3000);
        assert_eq!(around.pcm[1000], 1000);
    }

    #[test]
    fn the_wind_comes_in_steps_aside_for_a_voice_and_goes() {
        let flat = Song { pcm: vec![1000; 5 * RATE as usize], rate: RATE, channels: 1 };
        let mut desk = Desk { wind: Some(Loop::new(flat)), fire: None, talk: Ease::at(1.0), wanted: false };
        let mut hear = |wind, talking, secs: f64| {
            desk.set(Want { wind, fire: None, talking });
            let mut out = vec![0i16; (secs * f64::from(RATE)) as usize * 2];
            desk.render(&mut out);
            (out[0], out[out.len() - 1], desk.silent())
        };
        let (from, to, _) = hear(Some(1.0), false, 2.0);
        assert!(from == 0 && to >= 998, "{from} {to}");
        let (from, to, _) = hear(Some(1.0), true, 1.0);
        assert!(from >= 998 && (548..=552).contains(&to), "{from} {to}");
        assert!(hear(Some(1.0), false, 4.0).1 >= 998, "and back");
        let (_, to, silent) = hear(None, false, 0.1);
        assert!(to == 0 && silent);
    }

    #[test]
    fn walking_makes_steps_and_standing_does_not() {
        let mut walker = Walker::default();
        assert!(!walker.step(0.0, 0.0, 0.0));
        assert!(!walker.step(2.0, 0.0, 0.5), "a sway is no step");
        assert!(walker.step(9.0, 0.0, 0.6));
        assert!(!walker.step(20.0, 0.0, 0.7), "too soon");
        assert!(walker.step(20.0, 0.0, 1.1));
        assert!(!walker.step(40.0, 30.0, 1.6), "in the air");
        assert!(!walker.step(90.0, 0.0, 60.0), "somewhere else after a long while");
    }
}

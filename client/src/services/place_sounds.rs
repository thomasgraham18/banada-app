//! What Home sounds like: wind over the village, the campfire while it is out,
//! and the buddy's steps in the snow; and the quiet room inside the igloo at
//! Igloo 21 (`room`). Home says each frame what there is to
//! hear with `home`; the shell's `tick` starts and stops it, so leaving the
//! page or the window is enough to quiet it. A PC without a sound card stays
//! silent, and so does a build without the recordings.

use std::{cell::RefCell, sync::Arc, time::Duration};

use eframe::egui;

use super::{
    card_sounds::{decode, level},
    sound::{Player, Song},
};

// The recordings (`WIND`, `FIRE`, `ROOM`, and `STEPS`, played in turn), as OGG files.
// They may not lie in the public repo, so `build.rs` packs in what it finds
// on the PC that builds.
include!(concat!(env!("OUT_DIR"), "/places.rs"));

/// Is there anything to hear?
pub const HAVE: bool = WIND.is_some() || FIRE.is_some() || !STEPS.is_empty();
/// Is there a room to hear at Igloo 21?
pub const HAVE_ROOM: bool = ROOM.is_some();
/// The room lies well under the cards and voices.
const ROOM_SOFT: f32 = 0.6;

/// A loop's end runs into its start over this long.
const JOIN_SECS: f64 = 1.0;
/// A loop comes in over this long.
const IN_SECS: f64 = 1.5;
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

#[derive(Default)]
struct Bed {
    player: Option<Player>,
    on: bool,
}

impl Bed {
    fn set(&mut self, recording: Option<&[u8]>, want: Option<u8>, soft: f32) {
        match (recording, want) {
            (Some(bytes), Some(notch)) if !self.on => {
                self.player = self.player.take().or_else(Player::open);
                let (Some(player), Some(mut song)) = (&mut self.player, decode(bytes)) else { return };
                let gain = level(notch) * soft;
                song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
                let around = seamless(song);
                let first = Arc::new(faded_in(&around));
                self.on = player.play_looped(&first, &Arc::new(around));
            }
            (_, None) if self.on => {
                if let Some(player) = &mut self.player {
                    player.stop();
                }
                self.on = false;
            }
            _ => {}
        }
    }
}

/// The song made to go round: its last second is mixed into its first, so the
/// end leads straight on to the start.
fn seamless(mut song: Song) -> Song {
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

/// The first time round, rising from silence.
fn faded_in(song: &Song) -> Song {
    let channels = usize::from(song.channels).max(1);
    let over = f64::from(song.rate) * IN_SECS;
    let pcm = song.pcm.iter().enumerate();
    let pcm = pcm.map(|(i, &s)| (f64::from(s) * ((i / channels) as f64 / over).min(1.0)) as i16).collect();
    Song { pcm, rate: song.rate, channels: song.channels }
}

#[derive(Default)]
struct Playing {
    wind: Bed,
    fire: Bed,
    room: Bed,
    step: Option<Player>,
    next_step: usize,
}

impl Playing {
    fn step(&mut self, notch: u8) {
        if STEPS.is_empty() {
            return;
        }
        self.step = self.step.take().or_else(Player::open);
        let Some(player) = &mut self.step else { return };
        let Some(mut song) = decode(STEPS[self.next_step % STEPS.len()]) else { return };
        self.next_step += 1;
        let gain = level(notch);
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
/// nobody is at the window).
pub fn tick(ctx: &egui::Context, notch: Option<u8>) {
    let pass = ctx.cumulative_pass_nr();
    let here = HEARD.with_borrow(|h| h.filter(|h| pass.saturating_sub(h.pass) <= 1));
    let stepped = STEPPED.replace(false);
    PLAYING.with_borrow_mut(|p| {
        let home = notch.filter(|_| here.is_some());
        p.wind.set(WIND, home, 1.0);
        p.fire.set(FIRE, home.filter(|_| here.is_some_and(|h| h.fire)), 1.0);
        if let Some(notch) = notch.filter(|_| stepped) {
            p.step(notch);
        }
    });
}

/// Was a recording of the room packed into this build?
pub fn has_room() -> bool {
    ROOM.is_some()
}

/// Every frame: the room at Igloo 21, at `notch` (`None`: not there, switched
/// off, or nobody is at the window).
pub fn room(notch: Option<u8>) {
    PLAYING.with_borrow_mut(|p| p.room.set(ROOM, notch, ROOM_SOFT));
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
        let first = faded_in(&around);
        assert_eq!((first.pcm[0], first.pcm[2999]), (0, around.pcm[2999]));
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

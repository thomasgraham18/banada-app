//! How often the window is drawn while something in it moves, and how fine the
//! 3D buddies' edges are: the player's Graphics setting. It lives here, not in
//! a parameter, because every moving thing on every page goes by it.

use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering},
        Mutex,
    },
    time::Duration,
};

use eframe::egui::Context;
use serde::{Deserialize, Serialize};

/// The Graphics setting.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Graphics {
    Potato,
    #[default]
    Medium,
    HighEnd,
}

impl Graphics {
    pub const ALL: [Graphics; 3] = [Graphics::Potato, Graphics::Medium, Graphics::HighEnd];

    pub fn label(self) -> &'static str {
        match self {
            Graphics::Potato => "Potato",
            Graphics::Medium => "Medium",
            Graphics::HighEnd => "High end",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Graphics::Potato => "30 frames a second and simpler edges, for a PC that struggles.",
            Graphics::Medium => "60 frames a second. Right for most PCs.",
            Graphics::HighEnd => "As many frames as your screen can show, and the smoothest edges.",
        }
    }

    /// Frames a second. `None`: every one the screen can show.
    fn frames(self) -> Option<f32> {
        match self {
            Graphics::Potato => Some(30.0),
            Graphics::Medium => Some(60.0),
            Graphics::HighEnd => None,
        }
    }

    /// Pixels are worked out this much finer each way.
    pub(crate) fn fine(self) -> u32 {
        match self {
            Graphics::Potato => 2,
            Graphics::Medium => 3,
            Graphics::HighEnd => 4,
        }
    }
}

static GRAPHICS: AtomicU8 = AtomicU8::new(Graphics::Medium as u8);
/// The screen's own frames a second; 0: not known.
static SCREEN: AtomicU32 = AtomicU32::new(0);
/// Nothing fills the screen in front of the window.
static CLEAR: AtomicBool = AtomicBool::new(true);
/// The player wants things still while another window is in use.
static RESTS: AtomicBool = AtomicBool::new(false);
/// Windows' animations are on.
static ANIMATIONS: AtomicBool = AtomicBool::new(true);

pub fn set_animations(on: bool) {
    ANIMATIONS.store(on, Ordering::Relaxed);
}

/// May the extras move: the wind-ups, springs and shakes (`feel`)? Not with
/// Windows' animations off, nor on Potato.
pub fn lively() -> bool {
    ANIMATIONS.load(Ordering::Relaxed) && graphics() != Graphics::Potato
}

pub fn set(graphics: Graphics) {
    // Picked anew: it may try again.
    if GRAPHICS.swap(graphics as u8, Ordering::Relaxed) != graphics as u8 {
        SLOW.store(false, Ordering::Relaxed);
    }
}

pub fn graphics() -> Graphics {
    Graphics::ALL[usize::from(GRAPHICS.load(Ordering::Relaxed)).min(2)]
}

/// Scene light and ice light left out: only for timing what they cost
/// (`examples/home_speed.rs`).
static PLAIN: AtomicBool = AtomicBool::new(false);

#[doc(hidden)]
pub fn try_plain(plain: bool) {
    PLAIN.store(plain, Ordering::Relaxed);
}

/// Whether places are lit: not on Potato, nor on Medium once this PC has shown
/// it can't keep up (`drawn`).
pub fn effects() -> bool {
    let graphics = graphics();
    graphics != Graphics::Potato && !(graphics == Graphics::Medium && SLOW.load(Ordering::Relaxed)) && !PLAIN.load(Ordering::Relaxed)
}

/// Medium turned out too slow here. Until Banada is closed, or the setting is
/// picked again.
static SLOW: AtomicBool = AtomicBool::new(false);
/// The frames counted so far.
static PACE: Mutex<Pace> = Mutex::new(Pace { last: 0.0, frames: 0, late: 0, bad: 0 });
/// Frames judged together, and how many such runs in a row must be slow.
const RUN: u32 = 120;
const RUNS: u32 = 2;

struct Pace {
    last: f64,
    frames: u32,
    late: u32,
    bad: u32,
}

impl Pace {
    /// A moving picture was drawn at `now`, where one is due every `due`
    /// seconds. True: it has been slow for long enough.
    fn slow(&mut self, now: f64, due: f64) -> bool {
        let took = now - self.last;
        self.last = now;
        // A page left and come back to, or a picture that stood still.
        if !(0.0..0.25).contains(&took) {
            return false;
        }
        self.frames += 1;
        self.late += u32::from(took > due * 1.4);
        if self.frames < RUN {
            return false;
        }
        self.bad = if self.late * 2 > self.frames { self.bad + 1 } else { 0 };
        (self.frames, self.late) = (0, 0);
        self.bad >= RUNS
    }
}

/// How often a picture is due at Medium, on a screen of `screen` frames a
/// second (0: unknown).
fn due(screen: u32) -> f64 {
    if screen == 0 {
        return 1.0 / 60.0;
    }
    (screen as f64 / 60.0).round().max(1.0) / screen as f64
}

/// Call once for each frame of a page with moving scenery, while it moves: a PC
/// that can't keep up at Medium loses the light and shadows. True: just now.
pub fn drawn(ctx: &Context) -> bool {
    // Behind another window Windows may slow a program down of its own accord.
    if graphics() != Graphics::Medium || SLOW.load(Ordering::Relaxed) || !ctx.input(|i| i.focused) {
        return false;
    }
    let now = ctx.input(|i| i.time);
    let slow = PACE.lock().is_ok_and(|mut pace| pace.slow(now, due(SCREEN.load(Ordering::Relaxed))));
    if slow {
        SLOW.store(true, Ordering::Relaxed);
    }
    slow
}

/// What only the program knows: how many frames a second the screen shows (0:
/// unknown), and whether the window may be seen while another one is in use.
pub fn set_screen(frames: u32, clear: bool) {
    SCREEN.store(frames, Ordering::Relaxed);
    CLEAR.store(clear, Ordering::Relaxed);
}

/// Whether things stand still while another window is in use.
pub fn rest_when_away(rest: bool) {
    RESTS.store(rest, Ordering::Relaxed);
}

/// May things move: is anybody able to look? Not while it is minimised, nor
/// behind a game. Beside another window they go on, unless the player says no.
pub fn watched(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().minimized != Some(true) && (i.focused || CLEAR.load(Ordering::Relaxed) && !RESTS.load(Ordering::Relaxed)))
}

/// Something moves: ask for the next frame of it.
pub fn next(ctx: &Context) {
    match wait(graphics(), SCREEN.load(Ordering::Relaxed)) {
        None => ctx.request_repaint(),
        Some(wait) => ctx.request_repaint_after(wait),
    }
}

/// How long until the next frame is begun. `None`: at once; showing it waits
/// for the screen.
fn wait(graphics: Graphics, screen: u32) -> Option<Duration> {
    let frames = graphics.frames()?;
    if screen == 0 {
        return Some(Duration::from_secs_f32(0.9 / frames));
    }
    // A whole number of the screen's own frames, or it would stutter. Begun
    // half a frame early, so it is never just too late.
    let every = (screen as f32 / frames).round();
    (every >= 2.0).then(|| Duration::from_secs_f32((every - 0.5) / screen as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_pc_that_stays_slow_steps_down() {
        let run = |every: f64, frames: u32| {
            let mut pace = Pace { last: 0.0, frames: 0, late: 0, bad: 0 };
            (1..=frames).any(|i| pace.slow(f64::from(i) * every, due(60)))
        };
        assert!(!run(1.0 / 60.0, 2000));
        assert!(run(1.0 / 30.0, 2 * RUN + 1));
        assert!(!run(1.0 / 30.0, RUN), "one bad stretch is not enough");
        assert!(!run(1.0, 2000), "a still page is not a slow one");
        assert_eq!(due(144), 2.0 / 144.0);
        assert_eq!(due(50), 1.0 / 50.0);
    }

    #[test]
    fn frames_go_with_the_screens_own() {
        let ms = |g, screen| wait(g, screen).map(|d| d.as_millis());
        assert_eq!(ms(Graphics::HighEnd, 240), None);
        assert_eq!(ms(Graphics::Medium, 60), None);
        assert_eq!(ms(Graphics::Medium, 144), Some(10), "every second one: 72");
        assert_eq!(ms(Graphics::Medium, 75), None);
        assert_eq!(ms(Graphics::Potato, 60), Some(25), "every second one: 30");
        assert_eq!(ms(Graphics::Potato, 0), Some(29));
    }
}

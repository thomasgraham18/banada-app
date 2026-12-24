//! How often the window is drawn while something in it moves, and how fine the
//! 3D buddies' edges are: the player's Graphics setting. It lives here, not in
//! a parameter, because every moving thing on every page goes by it.

use std::{
    sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering},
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
    GRAPHICS.store(graphics as u8, Ordering::Relaxed);
}

pub fn graphics() -> Graphics {
    Graphics::ALL[usize::from(GRAPHICS.load(Ordering::Relaxed)).min(2)]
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

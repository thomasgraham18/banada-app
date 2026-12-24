//! The beat of what this PC is playing, for the buddy to dance to.
//!
//! Windows lets a program hear what goes to the speakers ("loopback"): no
//! microphone, no permission. It is asked only while something plays and the
//! buddy would dance (`Settings::skip_buddy_dance`). On a new enough Windows
//! only the player's own sound is taken, so a game on top doesn't throw it
//! off. The sound is turned into how loud it got, moment by moment, for the
//! last few seconds; **nothing of it is saved, logged or sent**. Where it
//! can't be heard there is no beat, and the buddy keeps its own.

#![cfg_attr(not(windows), allow(dead_code))] // only Windows hears anything

#[cfg(windows)]
mod ear;
mod track;

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

/// A beat heard: how fast, and a moment one fell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub bpm: f64,
    pub at: Instant,
}

impl Beat {
    /// How far into a beat `now` is, 0 to 1.
    pub fn phase(&self, now: Instant) -> f64 {
        let since = now.saturating_duration_since(self.at).as_secs_f64() - self.at.saturating_duration_since(now).as_secs_f64();
        (since * self.bpm / 60.0).rem_euclid(1.0)
    }
}

/// A beat not heard again for this long is gone.
const STALE: Duration = Duration::from_secs(3);

type Heard = Arc<Mutex<Option<(Beat, Instant)>>>;

struct Listening {
    player: String,
    stop: Arc<AtomicBool>,
    heard: Heard,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct Beats(Option<Listening>);

impl Beats {
    /// Listen to `player` (as Windows names the app that plays), or stop.
    /// Cheap to call every frame.
    pub fn listen(&mut self, player: Option<String>) {
        let Some(player) = player else {
            self.0 = None;
            return;
        };
        if self.0.as_ref().is_some_and(|l| l.player == player) {
            return;
        }
        let (stop, heard) = (Arc::new(AtomicBool::new(false)), Heard::default());
        let (stopped, tell, app) = (stop.clone(), heard.clone(), player.clone());
        let _ = thread::Builder::new().name("beat".into()).spawn(move || run(&app, &stopped, &tell));
        self.0 = Some(Listening { player, stop, heard });
    }

    pub fn heard(&self) -> Option<Beat> {
        let heard = self.0.as_ref()?.heard.lock().unwrap_or_else(PoisonError::into_inner);
        heard.filter(|(_, when)| when.elapsed() < STALE).map(|(beat, _)| beat)
    }
}

#[cfg(windows)]
fn run(player: &str, stop: &AtomicBool, heard: &Heard) {
    let mut tracker = track::Tracker::new(ear::RATE);
    // Another pair of headphones ends the listening: start again.
    while !stop.load(Ordering::Relaxed) {
        let listened = ear::listen(player, stop, &mut |samples| {
            if let Some(found) = tracker.hear(samples) {
                let now = Instant::now();
                let beat = found.and_then(|f| Some(Beat { bpm: f.bpm, at: now.checked_sub(Duration::from_secs_f64(f.ago))? }));
                if let Some(beat) = beat {
                    *heard.lock().unwrap_or_else(PoisonError::into_inner) = Some((beat, now));
                }
            }
        });
        if listened.is_err() {
            thread::sleep(Duration::from_secs(2));
        }
    }
}

/// Elsewhere nothing is heard.
#[cfg(not(windows))]
fn run(_player: &str, _stop: &AtomicBool, _heard: &Heard) {}

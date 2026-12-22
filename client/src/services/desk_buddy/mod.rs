//! The buddy on the desktop: a small see-through window of its own that
//! strolls along the bottom of the main screen, while Banada is open or in the
//! tray (`Settings::desk_buddy`, off until the player turns it on).
//!
//! **Keep it game safe** (the owner's firm rule: nothing that could get a
//! friend banned): no hooks, no injection, no global input, no look inside
//! another program (program *names* only, never `OpenProcess`), never the
//! keyboard, and its window is destroyed, not hidden, whenever `safety` sees a
//! reason. A check that can't be made is a reason too.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};

use banada_ui::{buddy, sprite};

pub mod safety;
pub use safety::Reason;
#[cfg(windows)]
mod window;

/// What the player asked of it, on the window.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    /// Right-click: off the desktop.
    Home,
    /// Double-click: show Banada.
    Open,
}

/// What the worker thread and the app share.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Shared {
    dressed: Mutex<buddy::Dressed>,
    /// Why it isn't on screen; `None`: it is.
    away: Mutex<Option<safety::Reason>>,
    stop: AtomicBool,
}

#[cfg_attr(not(windows), allow(dead_code))]
struct Worker {
    shared: Arc<Shared>,
    asked: mpsc::Receiver<Asked>,
    thread: std::thread::JoinHandle<()>,
}

impl Drop for Worker {
    /// The thread sees this within a moment, and takes its window with it.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct DeskBuddy {
    worker: Option<Worker>,
    /// When the thread last ended by itself, so it isn't restarted at once.
    failed: Option<Instant>,
}

impl DeskBuddy {
    /// Called with what is wanted now: `None` takes it off the desktop. `wake`
    /// is called (from the thread) when there is something to `poll`.
    pub fn sync(&mut self, wanted: Option<buddy::Dressed>, wake: impl FnOnce() -> Box<dyn Fn() + Send>) {
        if self.worker.as_ref().is_some_and(|w| w.thread.is_finished()) {
            self.worker = None;
            self.failed = Some(Instant::now());
        }
        let wanted = wanted.filter(|_| self.failed.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)));
        match (wanted, &self.worker) {
            (None, _) => self.worker = None,
            (Some(dressed), Some(worker)) => *worker.shared.dressed.lock().unwrap_or_else(|e| e.into_inner()) = dressed,
            (Some(dressed), None) => self.worker = start(dressed, wake),
        }
    }

    /// What was asked for on the window since the last look.
    pub fn poll(&self) -> Option<Asked> {
        self.worker.as_ref()?.asked.try_recv().ok()
    }

    /// Why it is staying in although switched on. `None`: it is out (or off).
    pub fn away(&self) -> Option<safety::Reason> {
        *self.worker.as_ref()?.shared.away.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(windows)]
fn start(dressed: buddy::Dressed, wake: impl FnOnce() -> Box<dyn Fn() + Send>) -> Option<Worker> {
    let shared = Arc::new(Shared {
        dressed: Mutex::new(dressed),
        away: Mutex::new(Some(safety::Reason::Starting)),
        stop: AtomicBool::new(false),
    });
    let (tell, asked) = mpsc::channel();
    let (theirs, wake) = (shared.clone(), wake());
    let thread = std::thread::Builder::new()
        .name("desk-buddy".into())
        .spawn(move || window::run(theirs, tell, wake))
        .map_err(|e| crate::services::log::error(format!("desktop buddy: {e}")))
        .ok()?;
    Some(Worker { shared, asked, thread })
}

/// Only Windows has a desktop for it (Banada ships there).
#[cfg(not(windows))]
fn start(_: buddy::Dressed, _: impl FnOnce() -> Box<dyn Fn() + Send>) -> Option<Worker> {
    None
}

/// One picture of it: premultiplied RGBA, `side` pixels square, with `under`
/// rows below its feet.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Picture {
    pub side: u32,
    pub rgba: Vec<u8>,
    pub under: i32,
}

/// The buddy `size` pixels high, mirrored or not, tipped `angle` degrees and
/// squashed to `tall` (1 = as drawn), around its feet. A grown one is `size`;
/// younger ones come out smaller, as at Home.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn picture(d: &buddy::Dressed, size: f32, flip: bool, angle: f32, tall: f32) -> Option<Picture> {
    let size = (size * d.relative_size()).round();
    let pad = (size * 0.2).round();
    let side = size + 2.0 * pad;
    let feet = buddy::feet(d, size);
    let (x, y) = (size / 2.0, size - feet);
    let wide = (2.0 - tall) * if flip { -1.0 } else { 1.0 };
    let body = format!(
        r#"<filter id="glow" filterUnits="userSpaceOnUse" x="{edge}" y="{edge}" width="{side}" height="{side}" color-interpolation-filters="sRGB"><feDropShadow dx="0" dy="0" stdDeviation="{blur}" flood-color="{glow}"/></filter><g filter="url(#glow)"><g transform="translate({x} {y}) rotate({angle}) scale({wide} {tall}) translate(-{x} -{y})">{art}</g></g>"#,
        edge = -pad,
        blur = 4.0 * size / 96.0,
        glow = sprite::hex(buddy::glow_color(d.buddy.glow)),
        art = buddy::svg(d, 0.0, 0.0, size),
    );
    let side = side as u32;
    let mut rgba = sprite::render([-pad, -pad, side as f32, side as f32], &body, [side, side])?;
    // The faintest of the glow is dropped, so it doesn't swallow clicks.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        if pixel[3] < 24 {
            pixel.fill(0);
        }
    }
    Some(Picture { side, rgba, under: (pad + feet).round() as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Buddy, Stage};

    #[test]
    fn it_is_drawn_with_room_around_its_feet() {
        let mut d = buddy::Dressed::plain(Buddy::of("x"));
        for stage in Stage::ALL {
            d.stage = stage;
            let p = picture(&d, 128.0, true, 6.0, 0.9).unwrap();
            assert_eq!(p.rgba.len(), (p.side * p.side * 4) as usize);
            assert!(p.under > 0 && (p.under as u32) < p.side / 2, "{stage:?}");
            assert!(p.rgba.as_chunks::<4>().0.iter().any(|px| px[3] == 255), "{stage:?}");
            assert!(p.rgba[..4] == [0, 0, 0, 0], "the corner is see-through");
        }
    }

    /// Opens the real window: run by hand, or under Wine.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn it_comes_out_and_goes_home() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible};
        let mut desk = DeskBuddy::default();
        // Is its window there, and to be seen?
        let out = || {
            let class: Vec<u16> = "BanadaDeskBuddy\0".encode_utf16().collect();
            // SAFETY: a terminated class name; no window name.
            unsafe {
                let window = FindWindowW(class.as_ptr(), std::ptr::null());
                !window.is_null() && IsWindowVisible(window) != 0
            }
        };
        assert!(!out(), "none before it is asked for");
        desk.sync(Some(buddy::Dressed::plain(Buddy::of("x"))), || Box::new(|| ()));
        let start = Instant::now();
        while desk.away().is_some() && start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(desk.away(), None);
        std::thread::sleep(Duration::from_secs(5));
        assert!(desk.away().is_none() && out(), "it stays out: {:?}", desk.away());
        desk.sync(None, || Box::new(|| ()));
        std::thread::sleep(Duration::from_secs(1));
        assert!(!out(), "its window is gone");
    }
}

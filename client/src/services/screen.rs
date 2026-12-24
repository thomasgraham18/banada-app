//! What the player's screen can show, for `banada_ui::smooth`: how many frames
//! a second it has, and whether a game or a film fills it in front of
//! Banada. Then nothing in the window moves: nobody can see it.

use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Screen {
    looked: Option<Instant>,
    frames: u32,
    /// Banada's own window, once it has been in use.
    own: Option<isize>,
}

impl Screen {
    /// Cheap to call every frame. `focused`: Banada's is the window in use.
    pub fn look(&mut self, focused: bool) {
        if self.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return;
        }
        self.looked = Some(Instant::now());
        if focused {
            // Banada's own window is in front now, so its screen can be asked.
            self.frames = frames().unwrap_or(self.frames);
            self.own = in_front();
        }
        banada_ui::smooth::set_screen(self.frames, focused || !self.own.is_some_and(covered));
    }
}

/// Frames a second of the screen the window in use is on.
#[cfg(windows)]
fn frames() -> Option<u32> {
    use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::GetForegroundWindow};
    // SAFETY: both are plain structs whose size is given, as Windows asks.
    unsafe {
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, (&mut info as *mut MONITORINFOEXW).cast()) == 0 {
            return None;
        }
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        // 0 and 1 mean "whatever it is".
        (EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0
            && mode.dmDisplayFrequency > 1)
            .then_some(mode.dmDisplayFrequency)
    }
}

/// The window in use.
#[cfg(windows)]
fn in_front() -> Option<isize> {
    // SAFETY: takes nothing; null when there is none.
    let window = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    (!window.is_null()).then_some(window as isize)
}

/// Something full screen lies over all of the window `own`. On another screen
/// it doesn't count.
#[cfg(windows)]
fn covered(own: isize) -> bool {
    use windows_sys::Win32::UI::{
        Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_QUIET_TIME},
        WindowsAndMessaging::GetWindowRect,
    };
    let mut state = 0;
    // SAFETY: a plain out value.
    let asked = unsafe { SHQueryUserNotificationState(&mut state) } >= 0;
    if !asked || [QUNS_ACCEPTS_NOTIFICATIONS, QUNS_QUIET_TIME].contains(&state) {
        return false;
    }
    let place = |window: isize| {
        // SAFETY: a plain struct to fill; a window that is gone is an error.
        unsafe {
            let mut rect = std::mem::zeroed();
            (GetWindowRect(window as _, &mut rect) != 0).then_some(rect)
        }
    };
    let Some(front) = in_front().filter(|w| *w != own) else {
        return false;
    };
    let (Some(own), Some(front)) = (place(own), place(front)) else {
        return false;
    };
    front.left <= own.left
        && front.top <= own.top
        && front.right >= own.right
        && front.bottom >= own.bottom
}

#[cfg(not(windows))]
fn frames() -> Option<u32> {
    None
}

#[cfg(not(windows))]
fn in_front() -> Option<isize> {
    None
}

#[cfg(not(windows))]
fn covered(_own: isize) -> bool {
    false
}

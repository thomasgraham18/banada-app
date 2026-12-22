//! What the player's screen can show, for `banada_ui::smooth`: how many frames
//! a second it has, and whether anything fills it in front of Banada. Then
//! nothing in the window moves: a game keeps the graphics card to itself.

use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Screen {
    looked: Option<Instant>,
    frames: u32,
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
        }
        banada_ui::smooth::set_screen(self.frames, clear());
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
        (EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0 && mode.dmDisplayFrequency > 1).then_some(mode.dmDisplayFrequency)
    }
}

#[cfg(windows)]
fn clear() -> bool {
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_QUIET_TIME};
    let mut state = 0;
    // SAFETY: a plain out value.
    let asked = unsafe { SHQueryUserNotificationState(&mut state) } >= 0;
    asked && [QUNS_ACCEPTS_NOTIFICATIONS, QUNS_QUIET_TIME].contains(&state) && !super::pc::on_battery()
}

#[cfg(not(windows))]
fn frames() -> Option<u32> {
    None
}

#[cfg(not(windows))]
fn clear() -> bool {
    true
}

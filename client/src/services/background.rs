//! Banada in the background: closing the window keeps it running in the
//! tray (by the clock), so it can still check for new pack versions and say
//! so with a Windows pop-up. The tray menu's Quit really ends it.
//!
//! * `claim_instance`: only one Banada runs. A second start (the Start menu
//!   shortcut while Banada sits in the tray) asks the first to show itself,
//!   then exits.
//! * `Tray`: the icon and its menu.
//! * `pop_up`: a Windows pop-up; clicking it opens Banada. None while Do Not
//!   Disturb is on.
//! * `start_with_windows`: an entry under the user's `Run` key that starts
//!   Banada hidden in the tray (`--tray`) when they sign in.
//!
//! Everything here is Windows only; elsewhere these do nothing, so the rest
//! of the app (and its tests) doesn't need to care.

use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
};

use banada_core::appdirs::Mode;
use eframe::egui;

/// The command-line switch that starts Banada hidden in the tray.
pub const TRAY_ARG: &str = "--tray";

/// Started with `--tray` (at sign-in): begin hidden. Never without a tray
/// icon to come back from.
pub fn started_in_tray() -> bool {
    has_tray() && std::env::args().any(|a| a == TRAY_ARG)
}

/// May this copy put an icon by the clock? Windows remembers one entry in its
/// taskbar settings for every exe path that ever did, so test copies don't:
/// theirs close for real when the window is closed.
pub fn has_tray() -> bool {
    !cfg!(any(debug_assertions, feature = "ui-testing"))
        && !crate::services::pretend::on()
        && crate::services::dirs::get().is_some_and(|d| {
            std::env::current_exe().is_ok_and(|exe| stays_put(d.mode(), &exe, &std::env::temp_dir()))
        })
}

/// An installed copy, or a portable one that is someone's own: still called
/// `banada.exe` and not in the temporary folder.
fn stays_put(mode: Mode, exe: &Path, temp: &Path) -> bool {
    match mode {
        Mode::Installed => true,
        Mode::Portable => {
            exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("banada.exe")) && !exe.starts_with(temp)
        }
        Mode::Loose => false,
    }
}

/// Raised by another Banada start, a pop-up click or the tray: show the window.
#[derive(Clone, Default)]
pub struct ShowRequest(Arc<AtomicBool>);

impl ShowRequest {
    pub fn raise(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Was it raised since the last look?
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

/// What the tray asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
pub enum TrayAsk {
    Open,
    CheckNow,
    Quit,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use tray_icon::{
        menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem},
        MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
        System::{
            Registry::{
                RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
                HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
            },
            Threading::{CreateEventW, ResetEvent, SetEvent, WaitForSingleObject, INFINITE},
        },
        UI::Shell::SetCurrentProcessExplicitAppUserModelID,
    };

    /// Windows knows Banada by this name for its pop-ups. The installer gives
    /// the Start menu shortcut the same id (`installer/banada.iss`); without
    /// that shortcut (portable copies) pop-ups use PowerShell's id instead.
    pub const APP_ID: &str = "Banada.App";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The event a second start sets. Per user ("Local\"), and debug builds
    /// use their own so a test copy never steals the real one's window.
    fn event_name() -> Vec<u16> {
        // Beside the real Banada, never instead of it.
        if crate::services::pretend::on() {
            return wide("Local\\Banada-show-pretend");
        }
        if cfg!(feature = "ui-testing") {
            return wide("Local\\Banada-show-ui-test");
        }
        // A playtest in its own folder is not the Banada that is in use.
        if crate::services::playtest::aside() {
            return wide("Local\\Banada-show-playtest");
        }
        wide(if cfg!(debug_assertions) { "Local\\Banada-show-debug" } else { "Local\\Banada-show" })
    }

    /// How long a second start waits for the open Banada to answer.
    const ANSWER: u32 = 3_000;

    /// Where a later start's ask goes, once there is a window to show.
    static WINDOW: std::sync::OnceLock<(ShowRequest, egui::Context)> = std::sync::OnceLock::new();
    static ASKED: AtomicBool = AtomicBool::new(false);

    pub struct Instance(HANDLE);

    fn event(name: &[u16]) -> HANDLE {
        // SAFETY: a plain auto-reset event; the name is a valid NUL-terminated string.
        unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) }
    }

    /// Answer every later start, on a thread of its own: from the first moment,
    /// so a Banada that is still opening its window counts as open.
    fn answer(asked: HANDLE, answers: HANDLE) {
        // A handle is just a number to Windows; carried across as one.
        let (asked, answers) = (asked as usize, answers as usize);
        std::thread::spawn(move || loop {
            // SAFETY: both events stay open for the whole run (never closed).
            unsafe {
                if WaitForSingleObject(asked as HANDLE, INFINITE) != 0 {
                    return;
                }
                SetEvent(answers as HANDLE);
            }
            ASKED.store(true, Ordering::SeqCst);
            if let Some((show, ctx)) = WINDOW.get() {
                show.raise();
                ctx.request_repaint();
            }
        });
    }

    /// `Some` when this is the only Banada; `None` when another one runs
    /// (it was asked to show its window, so this one should just exit). One
    /// that doesn't answer is a leftover that never ended: this one takes over.
    pub fn claim_instance() -> Option<Instance> {
        let name = event_name();
        let mut answers = name[..name.len() - 1].to_vec();
        answers.extend(wide("-answers"));
        let asked = event(&name);
        // SAFETY: called right after CreateEventW, as its documentation says.
        let open = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let answers = event(&answers);
        if asked.is_null() || answers.is_null() {
            return Some(Instance(std::ptr::null_mut())); // Can't tell: better two windows than none.
        }
        if open {
            // SAFETY: both events are open.
            let answered = unsafe {
                ResetEvent(answers);
                SetEvent(asked);
                WaitForSingleObject(answers, ANSWER) == 0
            };
            if answered {
                return None;
            }
            crate::services::log::info("the Banada that was open didn't answer; this one takes over");
        }
        answer(asked, answers);
        Some(Instance(asked))
    }

    impl Instance {
        /// The window is there: later starts show it.
        pub fn watch(self, show: ShowRequest, ctx: egui::Context) {
            if self.0.is_null() {
                return;
            }
            let _ = WINDOW.set((show.clone(), ctx));
            if ASKED.swap(false, Ordering::SeqCst) {
                show.raise();
            }
        }
    }

    /// Name this process for pop-ups (only when the installer's shortcut carries the id).
    pub fn set_app_id() {
        if !crate::services::dirs::is_portable() {
            let id = wide(APP_ID);
            // SAFETY: a valid NUL-terminated string.
            unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
        }
    }

    pub struct Tray {
        icon: TrayIcon,
        open: MenuId,
        check: MenuId,
        quit: MenuId,
    }

    impl Tray {
        pub fn new(ctx: &egui::Context) -> Option<Tray> {
            if !has_tray() {
                return None;
            }
            let menu = Menu::new();
            let open = MenuItem::new("Open Banada", true, None);
            let check = MenuItem::new("Check for new versions", true, None);
            let quit = MenuItem::new("Quit Banada", true, None);
            menu.append_items(&[&open, &check, &PredefinedMenuItem::separator(), &quit]).ok()?;
            let picture = banada_ui::tray_icon();
            let icon = tray_icon::Icon::from_rgba(picture.rgba, picture.width, picture.height).ok()?;
            let tray = TrayIconBuilder::new()
                .with_tooltip("Banada")
                .with_icon(icon)
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .map_err(|e| crate::services::log::error(format!("tray icon: {e}")))
                .ok()?;
            // Clicks arrive between frames: wake the app to handle them.
            let wake = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |e| {
                let _ = TRAY.0.send(e);
                wake.request_repaint();
            }));
            let wake = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let _ = MENU.0.send(e);
                wake.request_repaint();
            })));
            Some(Tray { icon: tray, open: open.id().clone(), check: check.id().clone(), quit: quit.id().clone() })
        }

        /// The buddy's head (a square of straight RGBA) instead of the logo.
        pub fn set_picture(&self, rgba: Vec<u8>, size: u32) {
            if let Ok(icon) = tray_icon::Icon::from_rgba(rgba, size, size) {
                let _ = self.icon.set_icon(Some(icon));
            }
        }

        pub fn set_words(&self, words: &str) {
            let _ = self.icon.set_tooltip(Some(words));
        }

        /// What was clicked since the last look.
        pub fn poll(&self) -> Vec<TrayAsk> {
            let mut asks = Vec::new();
            while let Ok(e) = TRAY.1.lock().map(|rx| rx.try_recv()).unwrap_or(Err(std::sync::mpsc::TryRecvError::Empty)) {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = e
                {
                    asks.push(TrayAsk::Open);
                }
            }
            while let Ok(e) = MENU.1.lock().map(|rx| rx.try_recv()).unwrap_or(Err(std::sync::mpsc::TryRecvError::Empty)) {
                if e.id == self.open {
                    asks.push(TrayAsk::Open);
                } else if e.id == self.check {
                    asks.push(TrayAsk::CheckNow);
                } else if e.id == self.quit {
                    asks.push(TrayAsk::Quit);
                }
            }
            asks
        }
    }

    type Channel<T> = (std::sync::mpsc::Sender<T>, std::sync::Mutex<std::sync::mpsc::Receiver<T>>);

    fn channel<T>() -> Channel<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        (tx, std::sync::Mutex::new(rx))
    }

    static TRAY: std::sync::LazyLock<Channel<TrayIconEvent>> = std::sync::LazyLock::new(channel);
    static MENU: std::sync::LazyLock<Channel<MenuEvent>> = std::sync::LazyLock::new(channel);

    /// A Windows pop-up. Clicking it raises `show`.
    pub(super) fn toast(title: &str, body: &str, show: &ShowRequest, ctx: &egui::Context) {
        use tauri_winrt_notification::Toast;
        if crate::services::pretend::on() {
            return;
        }
        let id = if crate::services::dirs::is_portable() { Toast::POWERSHELL_APP_ID } else { APP_ID };
        let (show, ctx) = (show.clone(), ctx.clone());
        let toast = Toast::new(id).title(title).text1(body);
        // With Banada or its pop-ups muted it comes without Windows' sound.
        let toast = if crate::services::sound::popups_muted() { toast.sound(None) } else { toast };
        let result = toast
            .on_activated(move |_| {
                show.raise();
                ctx.request_repaint();
                Ok(())
            })
            .show();
        if let Err(e) = result {
            crate::services::log::error(format!("couldn't show a Windows pop-up: {e}"));
        }
    }

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_VALUE: &str = "Banada";

    fn open_run(access: u32) -> Option<HKEY> {
        let key = wide(RUN_KEY);
        let mut handle: HKEY = std::ptr::null_mut();
        // SAFETY: valid strings and an out pointer.
        (unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, access, &mut handle) } == 0).then_some(handle)
    }

    /// Does Banada start when the user signs in?
    pub fn starts_with_windows() -> bool {
        if crate::services::pretend::on() {
            return false;
        }
        let Some(key) = open_run(KEY_QUERY_VALUE) else { return false };
        let name = wide(RUN_VALUE);
        // SAFETY: only asks whether the value exists.
        let found = unsafe {
            RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
        } == 0;
        // SAFETY: `key` is open.
        unsafe { RegCloseKey(key) };
        found
    }

    /// Start (hidden, in the tray) when the user signs in, or stop doing so.
    pub fn set_start_with_windows(on: bool) -> Result<(), String> {
        // Would put the test copy in the real start-up list.
        if cfg!(feature = "ui-testing") {
            return Err("Not in a UI-testing build.".into());
        }
        if crate::services::pretend::on() {
            return Err("A pretend friend doesn't start with Windows.".into());
        }
        let key = open_run(KEY_SET_VALUE).ok_or("Couldn't open the Windows start-up list.")?;
        let name = wide(RUN_VALUE);
        let status = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let command = wide(&format!("\"{}\" {TRAY_ARG}", exe.display()));
            // SAFETY: `command` is a NUL-terminated UTF-16 string; the size counts its bytes.
            unsafe {
                RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, command.as_ptr() as *const u8, (command.len() * 2) as u32)
            }
        } else {
            // SAFETY: valid key and name; a missing value is fine.
            let s = unsafe { RegDeleteValueW(key, name.as_ptr()) };
            if s == 2 { 0 } else { s } // ERROR_FILE_NOT_FOUND: already off
        };
        // SAFETY: `key` is open.
        unsafe { RegCloseKey(key) };
        if status == 0 { Ok(()) } else { Err(format!("Windows refused the change (error {status}).")) }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct Instance;

    pub fn claim_instance() -> Option<Instance> {
        Some(Instance)
    }

    impl Instance {
        pub fn watch(self, _: ShowRequest, _: egui::Context) {}
    }

    pub fn set_app_id() {}

    pub struct Tray;

    impl Tray {
        pub fn new(_: &egui::Context) -> Option<Tray> {
            None
        }

        pub fn set_picture(&self, _: Vec<u8>, _: u32) {}

        pub fn set_words(&self, _: &str) {}

        pub fn poll(&self) -> Vec<TrayAsk> {
            Vec::new()
        }
    }

    pub(super) fn toast(_: &str, _: &str, _: &ShowRequest, _: &egui::Context) {}

    pub fn starts_with_windows() -> bool {
        false
    }

    pub fn set_start_with_windows(_: bool) -> Result<(), String> {
        Err("Only on Windows.".into())
    }
}

pub use imp::*;

/// Someone back after a long while gets one summary, not a pop-up for each
/// thing that waited: until this moment `pop_up` only notes that it was asked.
static HUSHED_UNTIL: AtomicU64 = AtomicU64::new(0);
static HELD_BACK: AtomicBool = AtomicBool::new(false);

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn hush(secs: u64) {
    HUSHED_UNTIL.store(now_secs() + secs, Ordering::Relaxed);
}

/// Were pop-ups held back, and is the hush over? True once.
pub fn hush_over() -> bool {
    now_secs() >= HUSHED_UNTIL.load(Ordering::Relaxed) && HELD_BACK.swap(false, Ordering::Relaxed)
}

/// A Windows pop-up, unless Do Not Disturb is on. Returns whether it went out.
pub fn pop_up(settings: &super::settings::Settings, title: &str, body: &str, show: &ShowRequest, ctx: &egui::Context) -> bool {
    if now_secs() < HUSHED_UNTIL.load(Ordering::Relaxed) {
        HELD_BACK.store(true, Ordering::Relaxed);
        return false;
    }
    let may = settings.may_disturb();
    if may {
        toast(title, body, show, ctx);
    }
    may
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_copies_get_no_tray_icon() {
        let temp = Path::new("temp");
        let has = |mode, exe: &str| stays_put(mode, Path::new(exe), temp);
        assert!(has(Mode::Installed, "programs/banada.exe"));
        assert!(has(Mode::Portable, "usb/Banada.exe"));
        assert!(!has(Mode::Portable, "temp/run/banada.exe"));
        assert!(!has(Mode::Portable, "usb/banada-shot.exe"));
        assert!(!has(Mode::Loose, "target/release/banada.exe"));
    }

    #[test]
    fn do_not_disturb_stops_a_pop_up() {
        // A visit's pop-up goes through here; with it on, nothing is shown.
        let settings = crate::services::settings::Settings { do_not_disturb: true, ..Default::default() };
        assert!(!pop_up(&settings, "Sam sent Pixel over", "Pixel left footprints in the snow.", &ShowRequest::default(), &egui::Context::default()));
    }

    #[test]
    fn a_show_request_is_taken_once() {
        let show = ShowRequest::default();
        assert!(!show.take());
        show.clone().raise();
        assert!(show.take());
        assert!(!show.take());
    }
}

//! Previous, play or pause and next on Banada's preview in the Windows taskbar
//! (the "thumbnail toolbar"), for what the music player shows.
//!
//! Windows lets a window add these once per taskbar button and never take them
//! away, only hide them. A new taskbar button (Explorer restarted, or the
//! window came back from the tray) starts without them: Windows says so with
//! the "TaskbarButtonCreated" message, and they are added again. The presses
//! arrive as messages to the window too, so its window procedure is wrapped;
//! it only notes what happened and wakes the app.
//!
//! In the tray there is no taskbar button, so nothing to add to. Windows only.

use crate::services::media::{Command, Track};

/// How the three buttons should stand: which can be pressed, and whether the
/// middle one says Pause or Play.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))] // only Windows reads it
pub struct Buttons {
    previous: bool,
    play_pause: bool,
    next: bool,
    playing: bool,
}

impl Buttons {
    pub fn of(track: &Track) -> Buttons {
        let can = track.controls;
        Buttons {
            previous: can.previous,
            play_pause: can.play_pause,
            next: can.next,
            playing: track.playing,
        }
    }
}

/// The buttons' numbers, as a press reports them.
const PREVIOUS: u16 = 1;
const PLAY_PAUSE: u16 = 2;
const NEXT: u16 = 3;

#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn command(button: u16) -> Option<Command> {
    match button {
        PREVIOUS => Some(Command::Previous),
        PLAY_PAUSE => Some(Command::PlayPause),
        NEXT => Some(Command::Next),
        _ => None,
    }
}

#[derive(Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
enum Glyph {
    Previous,
    Play,
    Pause,
    Next,
}

/// Is `(x, y)`, in a square of side 1, part of the glyph?
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn inside(glyph: Glyph, x: f32, y: f32) -> bool {
    let off = (y - 0.5).abs();
    let bar = |left: f32, right: f32| x >= left && x <= right && off <= 0.3;
    // A triangle pointing right, from its flat side at `left` to its tip.
    let point = |x: f32, left: f32, tip: f32| {
        x >= left && x <= tip && off <= 0.32 * (tip - x) / (tip - left)
    };
    match glyph {
        Glyph::Play => point(x, 0.27, 0.83),
        Glyph::Pause => bar(0.27, 0.42) || bar(0.58, 0.73),
        Glyph::Next => point(x, 0.2, 0.68) || bar(0.68, 0.8),
        Glyph::Previous => inside(Glyph::Next, 1.0 - x, y),
    }
}

/// The glyph as `side * side` pixels, blue, green, red, how solid (what a
/// Windows icon holds): white for a dark taskbar, near black for a light one.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn picture(glyph: Glyph, side: usize, light: bool) -> Vec<u8> {
    const FINE: usize = 4;
    let shade = if light { 0x1a } else { 0xff };
    let step = 1.0 / (side * FINE) as f32;
    (0..side * side)
        .flat_map(|at| {
            let (left, top) = (at % side * FINE, at / side * FINE);
            let hit = (0..FINE * FINE)
                .filter(|s| {
                    inside(
                        glyph,
                        ((left + s % FINE) as f32 + 0.5) * step,
                        ((top + s / FINE) as f32 + 0.5) * step,
                    )
                })
                .count();
            [shade, shade, shade, (hit * 255 / (FINE * FINE)) as u8]
        })
        .collect()
}

#[cfg(windows)]
mod imp {
    use std::{
        ffi::c_void,
        sync::{
            atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
            Mutex, OnceLock, PoisonError,
        },
    };

    use eframe::egui;
    use windows::Win32::{
        Foundation::HWND,
        System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED},
        UI::{
            Shell::{
                ITaskbarList3, TaskbarList, THBF_DISABLED, THBF_ENABLED, THBF_HIDDEN, THBN_CLICKED,
                THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
            },
            WindowsAndMessaging::HICON,
        },
    };
    use windows_sys::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            WindowsAndMessaging::{
                CallWindowProcW, ChangeWindowMessageFilterEx, CreateIcon, DefWindowProcW,
                DestroyIcon, RegisterWindowMessageW, SetWindowLongPtrW, GWLP_WNDPROC, MSGFLT_ALLOW,
                SM_CXSMICON, WM_COMMAND, WM_DPICHANGED, WM_SETTINGCHANGE, WNDPROC,
            },
        },
    };

    use super::{command, picture, Buttons, Command, Glyph, NEXT, PLAY_PAUSE, PREVIOUS};

    /// What the window procedure notes for the app. There is one window.
    static OLD: AtomicIsize = AtomicIsize::new(0);
    static NEW_BUTTON: AtomicU32 = AtomicU32::new(0);
    static LOST: AtomicBool = AtomicBool::new(false);
    static RESTYLE: AtomicBool = AtomicBool::new(false);
    static PRESSED: Mutex<Vec<u16>> = Mutex::new(Vec::new());
    static WAKE: OnceLock<egui::Context> = OnceLock::new();

    unsafe extern "system" fn on_message(
        window: *mut c_void,
        message: u32,
        w: WPARAM,
        l: LPARAM,
    ) -> LRESULT {
        let wake = || {
            if let Some(ctx) = WAKE.get() {
                ctx.request_repaint();
            }
        };
        if message == NEW_BUTTON.load(Ordering::Relaxed) && message != 0 {
            LOST.store(true, Ordering::Relaxed);
            wake();
        } else if message == WM_COMMAND && ((w >> 16) & 0xffff) as u32 == THBN_CLICKED {
            PRESSED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((w & 0xffff) as u16);
            wake();
            return 0;
        } else if message == WM_SETTINGCHANGE || message == WM_DPICHANGED {
            // The taskbar may have turned light or dark, or the screen's scale changed.
            RESTYLE.store(true, Ordering::Relaxed);
            wake();
        }
        // SAFETY: `OLD` is the procedure this one replaced, stored before any
        // message can arrive (the window's messages come on the thread that
        // replaced it).
        unsafe {
            match std::mem::transmute::<isize, WNDPROC>(OLD.load(Ordering::Relaxed)) {
                Some(old) => CallWindowProcW(Some(old), window, message, w, l),
                None => DefWindowProcW(window, message, w, l),
            }
        }
    }

    /// Is the taskbar light? (Windows' own setting, apart from the apps' one.)
    fn light_taskbar() -> bool {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let name = wide("SystemUsesLightTheme");
        let (mut value, mut size) = (0u32, 4u32);
        // SAFETY: valid strings, and `value` holds the four bytes asked for.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut value as *mut u32).cast(),
                &mut size,
            )
        };
        read == 0 && value == 1
    }

    /// Previous, play, pause and next, at the size and shade the taskbar wants.
    struct Icons([HICON; 4]);

    impl Icons {
        fn new(window: *mut c_void) -> Icons {
            // SAFETY: plain questions about a live window.
            let side = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(window)) }
                .clamp(16, 64);
            let light = light_taskbar();
            // The mask is not used by pictures that say how solid they are;
            // its rows are whole words.
            let mask = vec![0u8; (side as usize).div_ceil(16) * 2 * side as usize];
            Icons(
                [Glyph::Previous, Glyph::Play, Glyph::Pause, Glyph::Next].map(|glyph| {
                    let pixels = picture(glyph, side as usize, light);
                    // SAFETY: both buffers hold `side` rows of the sizes said.
                    HICON(unsafe {
                        CreateIcon(
                            std::ptr::null_mut(),
                            side,
                            side,
                            1,
                            32,
                            mask.as_ptr(),
                            pixels.as_ptr(),
                        )
                    })
                }),
            )
        }
    }

    impl Drop for Icons {
        fn drop(&mut self) {
            for icon in self.0 {
                // SAFETY: made by `CreateIcon` above, destroyed once.
                unsafe { DestroyIcon(icon.0) };
            }
        }
    }

    pub struct Taskbar {
        window: *mut c_void,
        list: Option<ITaskbarList3>,
        icons: Option<Icons>,
        /// The taskbar button has its three buttons.
        added: bool,
        /// What they show now; `None`: hidden.
        shown: Option<Buttons>,
    }

    impl Taskbar {
        /// `window`: Banada's own, on the thread that runs it.
        pub fn new(window: isize, ctx: &egui::Context) -> Option<Taskbar> {
            let window = window as *mut c_void;
            if WAKE.set(ctx.clone()).is_err() {
                return None;
            }
            let created: Vec<u16> = "TaskbarButtonCreated".encode_utf16().chain([0]).collect();
            // SAFETY: a valid string; `window` is this thread's live window, and
            // the procedure put in passes everything on to the one it replaces.
            unsafe {
                let message = RegisterWindowMessageW(created.as_ptr());
                NEW_BUTTON.store(message, Ordering::Relaxed);
                // Also if Banada runs as administrator and Explorer doesn't.
                ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, std::ptr::null_mut());
                ChangeWindowMessageFilterEx(window, WM_COMMAND, MSGFLT_ALLOW, std::ptr::null_mut());
                let old = SetWindowLongPtrW(window, GWLP_WNDPROC, on_message as *const () as isize);
                OLD.store(old, Ordering::Relaxed);
            }
            Some(Taskbar {
                window,
                list: None,
                icons: None,
                added: false,
                shown: None,
            })
        }

        /// What was pressed since the last look.
        pub fn pressed(&self) -> Vec<Command> {
            let pressed =
                std::mem::take(&mut *PRESSED.lock().unwrap_or_else(PoisonError::into_inner));
            pressed.into_iter().filter_map(command).collect()
        }

        /// Show them so, or hide them. Cheap to call often.
        pub fn show(&mut self, wanted: Option<Buttons>) {
            if LOST.swap(false, Ordering::Relaxed) {
                (self.added, self.shown, self.list) = (false, None, None);
            }
            let restyle = RESTYLE.swap(false, Ordering::Relaxed);
            if wanted == self.shown && !restyle {
                return;
            }
            // Nothing to hide where nothing was added.
            if !self.added && wanted.is_none() {
                if restyle {
                    self.icons = None;
                }
                return;
            }
            // The old pictures stay until the taskbar has the new ones.
            let old = if restyle { self.icons.take() } else { None };
            // A refusal (no taskbar button yet) is tried again next time.
            if self.put(wanted).is_ok() {
                (self.added, self.shown) = (true, wanted);
            } else if restyle {
                RESTYLE.store(true, Ordering::Relaxed);
            }
            drop(old);
        }

        fn put(&mut self, wanted: Option<Buttons>) -> windows::core::Result<()> {
            let list = match &self.list {
                Some(list) => list,
                // SAFETY: COM on the window's own thread (saying so twice is
                // harmless); the object is only used there.
                None => unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_ALL)?;
                    list.HrInit()?;
                    self.list.insert(list)
                },
            };
            let [previous, play, pause, next] =
                self.icons.get_or_insert_with(|| Icons::new(self.window)).0;
            // Hidden ones keep a picture and words: Windows wants them when adding.
            let now = wanted.unwrap_or(Buttons {
                previous: false,
                play_pause: false,
                next: false,
                playing: false,
            });
            let (middle, words) = if now.playing {
                (pause, "Pause")
            } else {
                (play, "Play")
            };
            let buttons = [
                (PREVIOUS, previous, "Previous", now.previous),
                (PLAY_PAUSE, middle, words, now.play_pause),
                (NEXT, next, "Next", now.next),
            ]
            .map(|(id, icon, words, enabled)| {
                let mut tip = [0u16; 260];
                for (to, from) in tip.iter_mut().zip(words.encode_utf16()) {
                    *to = from;
                }
                let flags = match wanted {
                    None => THBF_HIDDEN,
                    Some(_) if enabled => THBF_ENABLED,
                    Some(_) => THBF_DISABLED,
                };
                THUMBBUTTON {
                    dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                    iId: u32::from(id),
                    hIcon: icon,
                    szTip: tip,
                    dwFlags: flags,
                    ..Default::default()
                }
            });
            let window = HWND(self.window);
            // SAFETY: a live window of this thread and three whole buttons.
            unsafe {
                if self.added {
                    list.ThumbBarUpdateButtons(window, &buttons)
                } else {
                    list.ThumbBarAddButtons(window, &buttons)
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use eframe::egui;

    use super::{Buttons, Command};

    pub struct Taskbar;

    impl Taskbar {
        pub fn new(_: isize, _: &egui::Context) -> Option<Taskbar> {
            None
        }

        pub fn pressed(&self) -> Vec<Command> {
            Vec::new()
        }

        pub fn show(&mut self, _: Option<Buttons>) {}
    }
}

pub use imp::Taskbar;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_asks_for_its_own_thing() {
        assert_eq!(
            [PREVIOUS, PLAY_PAUSE, NEXT].map(command),
            [
                Some(Command::Previous),
                Some(Command::PlayPause),
                Some(Command::Next)
            ]
        );
        assert_eq!(command(0), None);
    }

    #[test]
    fn the_glyphs_are_drawn() {
        for glyph in [Glyph::Previous, Glyph::Play, Glyph::Pause, Glyph::Next] {
            let pixels = picture(glyph, 32, false);
            assert_eq!(pixels.len(), 32 * 32 * 4);
            let solid = pixels.chunks(4).filter(|p| p[3] == 255).count();
            assert!((100..600).contains(&solid), "{solid}");
            assert_eq!(pixels[3], 0, "the corner is clear");
        }
        // Previous is next, the other way round.
        let (back, on) = (
            picture(Glyph::Previous, 16, true),
            picture(Glyph::Next, 16, true),
        );
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(back[(y * 16 + x) * 4 + 3], on[(y * 16 + 15 - x) * 4 + 3]);
            }
        }
    }
}

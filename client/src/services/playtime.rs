//! Counting game hours: a thread of its own looks every 15 s for a game, while
//! Banada runs (in the tray too) and unless the player switched it off. Each
//! full minute goes into this PC's year (`services::year`) and nowhere else:
//! never to Banada's site, reports or the log.
//!
//! A game is: a running Steam or Epic game; Minecraft (Java) with its window
//! open; or, for what neither store installed, a window filling its screen, in
//! front, that Windows itself or `desk_buddy::safety` knows as a game. A film
//! or a browser filling the screen is neither.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};

#[derive(Default)]
pub struct Playtime {
    watch: Option<Watch>,
}

struct Watch {
    /// Dropping it ends the thread.
    _stop: Sender<()>,
    minutes: Receiver<String>,
}

impl Playtime {
    /// Count, or stop. Cheap to call every frame. `wake` makes what is called
    /// when a minute is ready.
    pub fn watch(&mut self, on: bool, wake: impl FnOnce() -> Box<dyn Fn() + Send>) {
        // A test run or a pretend friend doesn't count this PC's games.
        if !on || cfg!(feature = "ui-testing") || super::pretend::on() {
            self.watch = None;
        } else if self.watch.is_none() {
            let (stop, stopped) = mpsc::channel();
            let (tell, minutes) = mpsc::channel();
            let wake = wake();
            let _ = std::thread::Builder::new()
                .name("playtime".into())
                .spawn(move || run(&stopped, &tell, &*wake));
            self.watch = Some(Watch {
                _stop: stop,
                minutes,
            });
        }
    }

    /// A game's name for each minute of it since last asked.
    pub fn minutes(&self) -> impl Iterator<Item = String> + '_ {
        self.watch.iter().flat_map(|w| w.minutes.try_iter())
    }
}

#[cfg(not(windows))]
fn run(stopped: &Receiver<()>, _tell: &Sender<String>, _wake: &dyn Fn()) {
    // Only Windows is asked.
    let _: Result<(), RecvTimeoutError> = stopped.recv_timeout(std::time::Duration::ZERO);
}

#[cfg(windows)]
fn run(stopped: &Receiver<()>, tell: &Sender<String>, wake: &dyn Fn()) {
    use std::{
        collections::HashSet,
        path::PathBuf,
        time::{Duration, Instant},
    };

    use banada_core::detect::{
        playtime::{choose, Meter},
        running::{self, Installed},
        steam,
    };

    use super::processes;

    const LOOK: Duration = Duration::from_secs(15);
    /// How often the lists of installed and known games are read again.
    const LISTS: Duration = Duration::from_secs(5 * 60);

    let epic =
        PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into()))
            .join(r"Epic\EpicGamesLauncher\Data\Manifests");
    let started = Instant::now();
    let mut meter = Meter::default();
    let mut lists: Option<(Instant, Vec<Installed>, HashSet<String>)> = None;
    loop {
        if lists.as_ref().is_none_or(|(at, ..)| at.elapsed() >= LISTS) {
            let mut known = HashSet::new();
            super::desk_buddy::windows_games(&mut known);
            lists = Some((
                Instant::now(),
                running::installed(steam::steam_path().as_deref(), &epic),
                known,
            ));
        }
        if let Some((_, installed, known)) = &lists {
            let mut open = running::running(&processes::paths(), installed);
            if windows::minecraft_open() {
                open.push("Minecraft");
            }
            let front =
                windows::in_front().and_then(|f| windows::name_in_front(&f, installed, known));
            let game = choose(meter.playing(), front.as_deref(), &open);
            if let Some(minute) = meter.look(started.elapsed().as_secs(), game) {
                if tell.send(minute).is_ok() {
                    wake();
                }
            }
        }
        if stopped.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::collections::HashSet;

    use banada_core::detect::{
        playtime::name_of,
        running::{self, Installed},
    };
    use windows_sys::{
        core::BOOL,
        Win32::{
            Foundation::{CloseHandle, FALSE, HWND, LPARAM, RECT, TRUE},
            Graphics::Gdi::{
                GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
            },
            System::Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
            UI::WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowRect,
                GetWindowThreadProcessId, IsWindowVisible,
            },
        },
    };

    use crate::services::desk_buddy::safety;

    /// The window in use: its program's full path, and whether it fills its
    /// screen.
    pub struct Front {
        program: String,
        class: String,
        fills: bool,
    }

    fn program_of(window: HWND) -> Option<String> {
        // SAFETY: the handle is checked and closed here; the buffer's real
        // length is passed, and `len` says how much of it was filled.
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            let read = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                buffer.as_mut_ptr(),
                &mut len,
            ) != 0;
            CloseHandle(process);
            read.then(|| String::from_utf16_lossy(&buffer[..len as usize]))
        }
    }

    fn class_of(window: HWND) -> String {
        let mut buffer = [0u16; 128];
        // SAFETY: the buffer's real length is passed.
        let len = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..len.max(0) as usize])
    }

    fn file_of(program: &str) -> String {
        program
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or_default()
            .to_lowercase()
    }

    pub fn in_front() -> Option<Front> {
        // SAFETY: plain structs, sized as Windows asks; a window that is gone
        // is an error.
        unsafe {
            let window = GetForegroundWindow();
            if window.is_null() {
                return None;
            }
            let mut place: RECT = std::mem::zeroed();
            let mut screen: MONITORINFO = std::mem::zeroed();
            screen.cbSize = size_of::<MONITORINFO>() as u32;
            let fills = GetWindowRect(window, &mut place) != 0
                && GetMonitorInfoW(
                    MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                    &mut screen,
                ) != 0
                && place.left <= screen.rcMonitor.left
                && place.top <= screen.rcMonitor.top
                && place.right >= screen.rcMonitor.right
                && place.bottom >= screen.rcMonitor.bottom;
            Some(Front {
                program: program_of(window)?,
                class: class_of(window),
                fills,
            })
        }
    }

    fn is_minecraft(program: &str, class: &str) -> bool {
        matches!(file_of(program).as_str(), "javaw.exe" | "java.exe")
            && safety::is_game_window(class, &file_of(program))
    }

    /// The game the window in front belongs to, if it is one.
    pub fn name_in_front(
        front: &Front,
        installed: &[Installed],
        known: &HashSet<String>,
    ) -> Option<String> {
        if let Some(name) =
            running::running(std::slice::from_ref(&front.program), installed).first()
        {
            return Some((*name).to_owned());
        }
        if is_minecraft(&front.program, &front.class) {
            return Some("Minecraft".to_owned());
        }
        let file = file_of(&front.program);
        // A Java program is only Minecraft by its window, above.
        let game = safety::counts(&file)
            && file != "javaw.exe"
            && (safety::is_game(&file, known)
                || front.program.to_lowercase().contains("\\xboxgames\\"));
        (front.fills && game).then(|| name_of(&front.program))
    }

    /// Looks for a Java window of a game's kind, anywhere.
    unsafe extern "system" fn look_at(window: HWND, found: LPARAM) -> BOOL {
        if IsWindowVisible(window) != 0 {
            let class = class_of(window);
            // The class first: opening a program for every window is not needed.
            if safety::is_game_window(&class, "java.exe")
                && program_of(window).is_some_and(|p| is_minecraft(&p, &class))
            {
                *(found as *mut bool) = true;
                return FALSE;
            }
        }
        TRUE
    }

    pub fn minecraft_open() -> bool {
        let mut found = false;
        // SAFETY: the pointer lives for the whole call, which is synchronous.
        unsafe { EnumWindows(Some(look_at), (&mut found as *mut bool) as LPARAM) };
        found
    }
}

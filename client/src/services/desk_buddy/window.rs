//! The window itself (a layered popup, see-through per pixel) and the thread
//! that moves it. Read the rules at the top of `mod.rs` first.

use std::{
    cell::Cell,
    collections::{hash_map::Entry, HashMap, HashSet},
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{atomic::Ordering, mpsc::Sender, Arc},
    time::{Duration, Instant},
};

use banada_core::detect::running;
use windows_sys::{
    core::BOOL,
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, POINT, RECT, SIZE, TRUE, FALSE, WPARAM},
        Graphics::Gdi::*,
        System::{Diagnostics::ToolHelp::*, LibraryLoader::GetModuleHandleW, Registry::*, SystemInformation::GetTickCount, Threading::GetCurrentProcessId},
        UI::{HiDpi::GetDpiForSystem, Shell::*, WindowsAndMessaging::*},
    },
};

use super::{picture, safety, safety::Reason, Asked, Picture, Shared};
use crate::services::log;

/// How long everything has to be gone before it comes back.
const COOLDOWN: Duration = Duration::from_secs(15);
const FRAME_MS: u32 = 33;
/// A grown buddy's height at 100 % scaling.
const SIZE_AT_96: f32 = 128.0;

thread_local! {
    static CLICKED: Cell<bool> = const { Cell::new(false) };
    static ASKED: Cell<Option<Asked>> = const { Cell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn text(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|c| *c == 0).unwrap_or(w.len())])
}

fn registry_string(key: HKEY, sub: &str, value: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = size_of::<[u16; 1024]>() as u32;
    // SAFETY: the buffer's real length is passed.
    let ok = unsafe { RegGetValueW(key, wide(sub).as_ptr(), wide(value).as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    (ok == ERROR_SUCCESS).then(|| text(&buf))
}

const STEAM: &str = "Software\\Valve\\Steam";

/// Steam says which of its games is running. Wallpaper Engine isn't one.
fn steam_game() -> bool {
    let (mut id, mut len) = (0u32, 4u32);
    // SAFETY: a four byte value into a u32.
    let ok = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(STEAM).as_ptr(), wide("RunningAppID").as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut id as *mut u32).cast(), &mut len)
    };
    ok == ERROR_SUCCESS && id != 0 && id != 431_960
}

/// The exes in every Steam and Epic game folder. Reads folders: slow the first
/// time, so only this thread asks.
fn store_games() -> HashSet<String> {
    let steam_root = registry_string(HKEY_CURRENT_USER, STEAM, "SteamPath")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("ProgramFiles(x86)")?).join("Steam")))
        .filter(|root| root.is_dir());
    let epic = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join("Epic\\EpicGamesLauncher\\Data\\Manifests");
    let mut names = HashSet::new();
    for game in running::installed(steam_root.as_deref(), &epic) {
        let tool = ["steam", "wallpaper engine", "soundpad", "lossless scaling", "obs studio", "borderless gaming", "rtss", "banada"];
        if !tool.iter().any(|t| game.name.to_lowercase().starts_with(t)) {
            exes_in(Path::new(&game.folder), 4, &mut names);
        }
    }
    names
}

fn exes_in(dir: &Path, depth: u32, names: &mut HashSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if depth > 0 && !["_commonredist", "redist", "directx", "__installer"].contains(&name.as_str()) {
                exes_in(&entry.path(), depth - 1, names);
            }
        } else if safety::counts(&name) {
            names.insert(name);
        }
    }
}

/// What Windows itself has seen run as a game (Game Bar's list): this catches
/// games from outside the two stores.
fn windows_games(names: &mut HashSet<String>) {
    let mut list: HKEY = null_mut();
    // SAFETY: the key is closed below, and every buffer comes with its length.
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide("System\\GameConfigStore\\Children").as_ptr(), 0, KEY_READ, &mut list) != ERROR_SUCCESS {
            return;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = 256u32;
            if RegEnumKeyExW(list, i, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut()) != ERROR_SUCCESS {
                break;
            }
            let exe = registry_string(list, &text(&name), "MatchedExeFullPath")
                .and_then(|path| Some(Path::new(&path).file_name()?.to_string_lossy().to_lowercase()));
            if let Some(exe) = exe.filter(|exe| safety::counts(exe)) {
                names.insert(exe);
            }
        }
        RegCloseKey(list);
    }
}

/// Is any running program a game? `None`: Windows wouldn't list them.
fn game_process(known: &HashSet<String>) -> Option<Option<String>> {
    // SAFETY: the snapshot is closed below; the entry is sized and zeroed.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if list == INVALID_HANDLE_VALUE || list.is_null() {
            return None;
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        let mut more = Process32FirstW(list, &mut entry) != 0;
        if !more {
            CloseHandle(list);
            return None;
        }
        while more && found.is_none() {
            let name = text(&entry.szExeFile);
            found = safety::is_game(&name, known).then_some(name);
            more = Process32NextW(list, &mut entry) != 0;
        }
        CloseHandle(list);
        Some(found)
    }
}

/// Looks for another program's window that covers a whole screen without a
/// title bar. See-through helpers (graphics overlays and such) don't count.
unsafe extern "system" fn covering(window: HWND, found: LPARAM) -> BOOL {
    if IsWindowVisible(window) == 0 || IsIconic(window) != 0 {
        return TRUE;
    }
    let mut process = 0u32;
    GetWindowThreadProcessId(window, &mut process);
    let style = GetWindowLongW(window, GWL_STYLE) as u32;
    let ex = GetWindowLongW(window, GWL_EXSTYLE) as u32;
    if process == GetCurrentProcessId() || style & WS_CAPTION == WS_CAPTION || ex & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 {
        return TRUE;
    }
    let mut class = [0u16; 64];
    GetClassNameW(window, class.as_mut_ptr(), 64);
    let shell = ["Progman", "WorkerW", "Shell_TrayWnd", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow"];
    if shell.contains(&text(&class).as_str()) {
        return TRUE;
    }
    let mut r: RECT = zeroed();
    let mut screen: MONITORINFO = zeroed();
    screen.cbSize = size_of::<MONITORINFO>() as u32;
    if GetWindowRect(window, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen) == 0 {
        return TRUE;
    }
    let s = screen.rcMonitor;
    if r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom {
        *(found as *mut bool) = true;
        return FALSE;
    }
    TRUE
}

/// Why it must not be on screen now, if there is a reason. (Do Not Disturb is
/// the app's to say: it takes the buddy off altogether.)
fn reason(known: &HashSet<String>) -> Option<(Reason, String)> {
    // SAFETY: a plain out value.
    let mut state = 0;
    if unsafe { SHQueryUserNotificationState(&mut state) } < 0 {
        return Some((Reason::Unsure, "Windows couldn't say whether something is fullscreen".into()));
    }
    if [QUNS_NOT_PRESENT, QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE, QUNS_APP].contains(&state) {
        return Some((Reason::Fullscreen, format!("Windows reports fullscreen, locked or presenting ({state})")));
    }
    if crate::services::pc::on_battery() {
        return Some((Reason::Battery, "on battery".into()));
    }
    if steam_game() {
        return Some((Reason::Game, "Steam says a game is running".into()));
    }
    match game_process(known) {
        None => return Some((Reason::Unsure, "couldn't list running programs".into())),
        // The name stays in this PC's log, to explain a buddy that won't come.
        Some(Some(name)) => return Some((Reason::Game, format!("{name} is running"))),
        Some(None) => {}
    }
    let mut found = false;
    // SAFETY: `found` outlives the call, which is synchronous.
    unsafe { EnumWindows(Some(covering), &mut found as *mut bool as LPARAM) };
    found.then(|| (Reason::Fullscreen, "a window covers a whole screen".into()))
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        // Clicking it never moves the keyboard away from what you're doing.
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            CLICKED.set(true);
            0
        }
        WM_LBUTTONDBLCLK => {
            ASKED.set(Some(Asked::Open));
            0
        }
        WM_RBUTTONUP => {
            ASKED.set(Some(Asked::Home));
            0
        }
        _ => DefWindowProcW(window, message, w, l),
    }
}

const CLASS: &str = "BanadaDeskBuddy";

fn create() -> HWND {
    // SAFETY: the class is registered before this; all strings are terminated.
    unsafe {
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide(CLASS).as_ptr(),
            wide("Banada buddy").as_ptr(),
            WS_POPUP,
            0, 0, 1, 1,
            null_mut(), null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if !window.is_null() {
            ShowWindow(window, SW_SHOWNOACTIVATE);
        }
        window
    }
}

fn destroy(window: &mut HWND) {
    if !window.is_null() {
        // SAFETY: made by this thread.
        unsafe { DestroyWindow(*window) };
        *window = null_mut();
    }
}

/// Put the picture on the window, its top left at (x, y). `false`: Windows
/// refused.
fn draw(window: HWND, picture: &Picture, x: i32, y: i32, alpha: u8) -> bool {
    // SAFETY: the bitmap is `side` square, 32 bits, which is the picture's
    // length; every handle made here is released here.
    unsafe {
        let side = picture.side as i32;
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..zeroed()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut drawn = false;
        if !bitmap.is_null() {
            let out = std::slice::from_raw_parts_mut(bits.cast::<u8>(), picture.rgba.len());
            for (to, from) in out.chunks_exact_mut(4).zip(picture.rgba.chunks_exact(4)) {
                to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
            }
            let old = SelectObject(memory, bitmap);
            let (at, from, size) = (POINT { x, y }, POINT { x: 0, y: 0 }, SIZE { cx: side, cy: side });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            drawn = UpdateLayeredWindow(window, screen, &at, &size, memory, &from, 0, &blend, ULW_ALPHA) != 0;
            SelectObject(memory, old);
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        drawn
    }
}

struct Rng(u64);
impl Rng {
    /// 0..1
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 10_000) as f32 / 10_000.0
    }
}

#[derive(Clone, Copy)]
enum Act {
    Standing(f32),
    Walking(f32),
    Napping(f32),
}

/// The stroll: where it is and what it is up to.
struct Stroll {
    x: f32,
    target: f32,
    act: Act,
    left: bool,
    hop: f32,
    clock: f32,
    rng: Rng,
}

/// How to draw it this frame: mirrored, tipped (degrees), squashed (percent).
struct Frame {
    pose: (bool, i32, i32),
    lift: f32,
    alpha: u8,
}

impl Stroll {
    fn step(&mut self, dt: f32, min: f32, max: f32, scale: f32) -> Frame {
        self.clock += dt;
        let (mut angle, mut tall, mut lift, mut alpha) = (0i32, 100i32, 0.0f32, 255u8);
        self.act = match self.act {
            Act::Standing(left) if left > 0.0 => {
                tall = if (self.clock * 2.0).sin() > 0.6 { 97 } else { 100 };
                Act::Standing(left - dt)
            }
            Act::Standing(_) if self.rng.next() < 0.2 => Act::Napping(15.0 + 30.0 * self.rng.next()),
            Act::Standing(_) => {
                // A stroll, not a dash across an ultrawide.
                self.target = (self.x + (self.rng.next() - 0.5) * 900.0 * scale).clamp(min, max);
                Act::Walking(0.0)
            }
            Act::Walking(t) => {
                let step = 45.0 * scale * dt;
                self.left = self.target < self.x;
                angle = ((t * 9.0).sin() * 3.0).round() as i32 * 2;
                lift = (t * 9.0).sin().abs() * 4.0 * scale;
                if (self.target - self.x).abs() <= step {
                    self.x = self.target;
                    Act::Standing(4.0 + 10.0 * self.rng.next())
                } else {
                    self.x += step.copysign(self.target - self.x);
                    Act::Walking(t + dt)
                }
            }
            Act::Napping(left) if left > 0.0 => {
                alpha = 160;
                tall = if (self.clock * 1.2).sin() > 0.0 { 90 } else { 93 };
                Act::Napping(left - dt)
            }
            Act::Napping(_) => Act::Standing(3.0),
        };
        if self.hop > 0.0 {
            lift = ((0.6 - self.hop) / 0.6 * std::f32::consts::PI).sin() * 30.0 * scale;
            self.hop -= dt;
            alpha = 255;
        }
        self.x = self.x.clamp(min, max);
        Frame { pose: (self.left, angle, tall), lift, alpha }
    }

    fn poked(&mut self) {
        self.hop = 0.6;
        if matches!(self.act, Act::Napping(_)) {
            self.act = Act::Standing(2.0);
        }
    }
}

pub(super) fn run(shared: Arc<Shared>, tell: Sender<Asked>, wake: Box<dyn Fn() + Send>) {
    // SAFETY: registering twice (switched off and on) just fails quietly; the
    // thread timer and every window are this thread's own.
    unsafe {
        let class = wide(CLASS);
        let mut wc: WNDCLASSW = zeroed();
        wc.style = CS_DBLCLKS;
        wc.lpfnWndProc = Some(on_message);
        wc.hInstance = GetModuleHandleW(null());
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
        RegisterClassW(&wc);

        let mut known = store_games();
        let mut listed = Instant::now();
        let mut asked_windows: Option<Instant> = None;
        let scale = GetDpiForSystem() as f32 / 96.0;
        let mut pictures: HashMap<(bool, i32, i32), Picture> = HashMap::new();
        let mut drawn_for = None;
        let mut window: HWND = null_mut();
        let mut why: Option<String> = None;
        let mut clear_since: Option<Instant> = None;
        let mut waited = false;
        let mut checked: Option<Instant> = None;
        let mut refused = false;
        let mut stroll = Stroll {
            x: 200.0 * scale,
            target: 200.0 * scale,
            act: Act::Standing(3.0),
            left: false,
            hop: 0.0,
            clock: 0.0,
            rng: Rng(u64::from(GetTickCount()) | 1),
        };

        let timer = SetTimer(null_mut(), 0, FRAME_MS, None);
        let mut msg: MSG = zeroed();
        while !shared.stop.load(Ordering::Relaxed) && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message != WM_TIMER || !msg.hwnd.is_null() {
                DispatchMessageW(&msg);
                if let Some(asked) = ASKED.take() {
                    if tell.send(asked).is_ok() {
                        wake();
                    }
                    if asked == Asked::Home {
                        break;
                    }
                }
                continue;
            }
            if checked.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
                checked = Some(Instant::now());
                // Newly installed games, and ones Windows has just noticed.
                if listed.elapsed() >= Duration::from_secs(600) {
                    asked_windows = None;
                    known = store_games();
                    listed = Instant::now();
                }
                if asked_windows.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
                    windows_games(&mut known);
                    asked_windows = Some(Instant::now());
                }
                let now = reason(&known);
                match &now {
                    Some((_, words)) => {
                        clear_since = None;
                        waited = true;
                        destroy(&mut window);
                        if why.as_deref() != Some(words.as_str()) {
                            log::info(format!("desktop buddy staying in: {words}"));
                            why = Some(words.clone());
                        }
                    }
                    None => {
                        let since = *clear_since.get_or_insert_with(Instant::now);
                        if window.is_null() && (!waited || since.elapsed() >= COOLDOWN) {
                            window = create();
                            why = None;
                            log::info("desktop buddy out");
                        }
                    }
                }
                let away = match now {
                    Some((reason, _)) => Some(reason),
                    None => window.is_null().then_some(Reason::Starting),
                };
                let mut shown = shared.away.lock().unwrap_or_else(|e| e.into_inner());
                if *shown != away {
                    *shown = away;
                    wake();
                }
            }
            if window.is_null() {
                continue;
            }

            let dressed = *shared.dressed.lock().unwrap_or_else(|e| e.into_inner());
            if drawn_for != Some(dressed) {
                drawn_for = Some(dressed);
                pictures.clear();
            }
            // The main screen, above the taskbar.
            let mut area: RECT = zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
            // With the taskbar hidden away, not flat against the very edge.
            let raise = if area.bottom >= GetSystemMetrics(SM_CYSCREEN) { 6.0 * scale } else { 0.0 };
            if CLICKED.take() {
                stroll.poked();
            }
            let size = SIZE_AT_96 * scale;
            let (min, max) = (area.left as f32 + size / 2.0, area.right as f32 - size / 2.0);
            let frame = stroll.step(FRAME_MS as f32 / 1000.0, min, max.max(min), scale);
            let (left, angle, tall) = frame.pose;
            if let Entry::Vacant(free) = pictures.entry(frame.pose) {
                if let Some(p) = picture(&dressed, size, left, angle as f32, tall as f32 / 100.0) {
                    free.insert(p);
                }
            }
            if let Some(p) = pictures.get(&frame.pose) {
                let top = area.bottom - p.side as i32 + p.under - (frame.lift + raise).round() as i32;
                if !draw(window, p, (stroll.x - p.side as f32 / 2.0).round() as i32, top, frame.alpha) && !refused {
                    refused = true;
                    log::error("desktop buddy: Windows refused to draw it");
                }
            }
        }
        KillTimer(null_mut(), timer);
        destroy(&mut window);
    }
}

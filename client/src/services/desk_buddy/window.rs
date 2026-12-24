//! The window itself (a layered popup, see-through per pixel) and the thread
//! that moves it. Read the rules at the top of `mod.rs` first.

use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

use banada_core::detect::running;
use windows_sys::{
    core::BOOL,
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, ERROR_SUCCESS,
            FALSE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, POINT, RECT, SIZE, TRUE, WPARAM,
        },
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
            Gdi::*,
        },
        System::{
            Diagnostics::ToolHelp::*, LibraryLoader::GetModuleHandleW, Registry::*,
            SystemInformation::GetTickCount, Threading::GetCurrentProcessId,
        },
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

use banada_ui::{buddy3d, sprite::Play};

use super::{picture, safety, safety::Reason, Asked, Picture, Shared};
use crate::services::log;

/// How long everything has to be gone before it comes back.
const COOLDOWN: Duration = Duration::from_secs(15);
/// As often as a Windows timer goes: about 64 times a second.
const FRAME_MS: u32 = 15;
/// Pictures a second of its moves.
const PICTURES: f64 = 60.0;
/// Bytes of pictures kept before those of its other moves go.
const KEEP: usize = 96 << 20;
/// Seconds one move takes to become the next.
const BLEND: f64 = 0.25;
/// How often it looks around while there is no window.
const IDLE_MS: u32 = 250;
/// The clear spell it wants before coming out at all: a launcher may just have
/// closed, with its game not there yet.
const SETTLE: Duration = Duration::from_secs(3);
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
    let ok = unsafe {
        RegGetValueW(
            key,
            wide(sub).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    (ok == ERROR_SUCCESS).then(|| text(&buf))
}

const STEAM: &str = "Software\\Valve\\Steam";

/// The number of the game Steam says is running (0: none). `None`: the
/// registry wouldn't say.
fn steam_game() -> Option<u32> {
    let (mut id, mut len) = (0u32, 4u32);
    // SAFETY: a four byte value into a u32.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(STEAM).as_ptr(),
            wide("RunningAppID").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut id as *mut u32).cast(),
            &mut len,
        )
    };
    match result {
        ERROR_SUCCESS => Some(id),
        ERROR_FILE_NOT_FOUND => Some(0),
        _ => None,
    }
}

/// The exes in every Steam, Epic and Xbox game folder. Reads folders, which can
/// take long: a thread of its own does it, so the checks never wait for it.
fn store_games(stop: &AtomicBool) -> HashSet<String> {
    let steam_root = registry_string(HKEY_CURRENT_USER, STEAM, "SteamPath")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("ProgramFiles(x86)")?).join("Steam")))
        .filter(|root| root.is_dir());
    let epic = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default())
        .join("Epic\\EpicGamesLauncher\\Data\\Manifests");
    let mut names = HashSet::new();
    for game in running::installed(steam_root.as_deref(), &epic) {
        let tool = [
            "steam",
            "steamvr",
            "steamworks common redistributables",
            "epic games launcher",
            "epic online services",
            "banada",
            "wallpaper engine",
            "lossless scaling",
            "soundpad",
            "borderless gaming",
            "rtss",
            "obs studio",
        ];
        if !tool.contains(&game.name.to_lowercase().as_str()) {
            exes_in(Path::new(&game.folder), 4, &mut names, stop);
        }
    }
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    exes_in(
        Path::new(&format!("{system}\\XboxGames")),
        5,
        &mut names,
        stop,
    );
    names
}

fn exes_in(dir: &Path, depth: u32, names: &mut HashSet<String>, stop: &AtomicBool) {
    if stop.load(Ordering::Relaxed) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if depth > 0
                && !["_commonredist", "redist", "directx", "__installer"].contains(&name.as_str())
            {
                exes_in(&entry.path(), depth - 1, names, stop);
            }
        } else if safety::counts(&name) {
            names.insert(name);
        }
    }
}

/// What Windows itself has seen run as a game (Game Bar's list): this catches
/// games from outside the stores. `false`: the list is there and can't be read.
pub(crate) fn windows_games(names: &mut HashSet<String>) -> bool {
    let mut list: HKEY = null_mut();
    // SAFETY: the key is closed below, and every buffer comes with its length.
    unsafe {
        match RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide("System\\GameConfigStore\\Children").as_ptr(),
            0,
            KEY_READ,
            &mut list,
        ) {
            ERROR_SUCCESS => {}
            result => return result == ERROR_FILE_NOT_FOUND,
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = 256u32;
            if RegEnumKeyExW(
                list,
                i,
                name.as_mut_ptr(),
                &mut len,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            ) != ERROR_SUCCESS
            {
                break;
            }
            let exe = registry_string(list, &text(&name), "MatchedExeFullPath").and_then(|path| {
                Some(
                    Path::new(&path)
                        .file_name()?
                        .to_string_lossy()
                        .to_lowercase(),
                )
            });
            if let Some(exe) = exe.filter(|exe| safety::counts(exe)) {
                names.insert(exe);
            }
        }
        RegCloseKey(list);
    }
    true
}

/// The running programs: the name of the first that is a game, and every
/// program's name by its number (for the windows below).
struct Programs {
    game: Option<String>,
    names: HashMap<u32, String>,
}

/// `None`: Windows wouldn't list them all.
fn programs(known: &HashSet<String>) -> Option<Programs> {
    // SAFETY: the snapshot is closed below; the entry is sized and zeroed.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if list == INVALID_HANDLE_VALUE || list.is_null() {
            return None;
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = Programs {
            game: None,
            names: HashMap::new(),
        };
        let mut more = Process32FirstW(list, &mut entry) != 0;
        while more {
            let name = text(&entry.szExeFile);
            if found.game.is_none() && safety::is_game(&name, known) {
                found.game = Some(name.clone());
            }
            found.names.insert(entry.th32ProcessID, name);
            more = Process32NextW(list, &mut entry) != 0;
        }
        let complete = GetLastError() == ERROR_NO_MORE_FILES && !found.names.is_empty();
        CloseHandle(list);
        complete.then_some(found)
    }
}

struct Look<'a> {
    names: &'a HashMap<u32, String>,
    found: Option<(Reason, String)>,
}

/// Looks for another program's window that is a game's, or that covers a whole
/// screen without a title bar (see-through helpers, such as graphics overlays,
/// don't count).
unsafe extern "system" fn look_at(window: HWND, look: LPARAM) -> BOOL {
    let look = &mut *(look as *mut Look);
    if IsWindowVisible(window) == 0 || IsIconic(window) != 0 {
        return TRUE;
    }
    let mut process = 0u32;
    GetWindowThreadProcessId(window, &mut process);
    if process == GetCurrentProcessId() {
        return TRUE;
    }
    // Suspended Store apps and other virtual desktops: "visible", but not shown.
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        window,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    if cloaked != 0 {
        return TRUE;
    }
    let mut class = [0u16; 64];
    GetClassNameW(window, class.as_mut_ptr(), 64);
    let class = text(&class);
    let program = look.names.get(&process).map(String::as_str).unwrap_or("");
    if safety::is_game_window(&class, program) {
        look.found = Some((
            Reason::Game,
            format!("{program} has a game window ({class})"),
        ));
        return FALSE;
    }
    let style = GetWindowLongW(window, GWL_STYLE) as u32;
    let ex = GetWindowLongW(window, GWL_EXSTYLE) as u32;
    if style & WS_CAPTION == WS_CAPTION
        || ex & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0
    {
        return TRUE;
    }
    let shell = [
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "XamlExplorerHostIslandWindow",
        "Windows.UI.Core.CoreWindow",
    ];
    if shell.contains(&class.as_str()) {
        return TRUE;
    }
    let mut r: RECT = zeroed();
    let mut screen: MONITORINFO = zeroed();
    screen.cbSize = size_of::<MONITORINFO>() as u32;
    if GetWindowRect(window, &mut r) == 0
        || GetMonitorInfoW(
            MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
            &mut screen,
        ) == 0
    {
        return TRUE;
    }
    let s = screen.rcMonitor;
    if r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom {
        look.found = Some((
            Reason::Fullscreen,
            format!("a window covers a whole screen ({class})"),
        ));
        return FALSE;
    }
    TRUE
}

/// Why it must not be on screen now, if there is a reason. (Do Not Disturb is
/// the app's to say: it takes the buddy off altogether.) The words stay in this
/// PC's log, to explain a buddy that won't come.
fn reason(known: &HashSet<String>) -> Option<(Reason, String)> {
    let unsure = |words: &str| Some((Reason::Unsure, words.to_owned()));
    // SAFETY: a plain out value.
    let mut state = 0;
    if unsafe { SHQueryUserNotificationState(&mut state) } < 0 {
        return unsure("Windows couldn't say whether something is fullscreen");
    }
    if [
        QUNS_NOT_PRESENT,
        QUNS_BUSY,
        QUNS_RUNNING_D3D_FULL_SCREEN,
        QUNS_PRESENTATION_MODE,
        QUNS_APP,
    ]
    .contains(&state)
    {
        return Some((
            Reason::Fullscreen,
            format!("Windows reports fullscreen, locked or presenting ({state})"),
        ));
    }
    if crate::services::pc::on_battery() {
        return Some((Reason::Battery, "on battery".into()));
    }
    let Some(programs) = programs(known) else {
        return unsure("couldn't list running programs");
    };
    if let Some(name) = &programs.game {
        return Some((Reason::Game, format!("{name} is running")));
    }
    let Some(steam_id) = steam_game() else {
        return unsure("couldn't ask Steam's registry");
    };
    // Without Steam running, the number is what a crash left behind.
    let steam = programs
        .names
        .values()
        .any(|n| n.eq_ignore_ascii_case("steam.exe"));
    if steam && steam_id != 0 && !safety::STEAM_TOOLS.contains(&steam_id) {
        return Some((
            Reason::Game,
            format!("Steam says a game is running ({steam_id})"),
        ));
    }
    let mut look = Look {
        names: &programs.names,
        found: None,
    };
    // SAFETY: `look` outlives the call, which is synchronous.
    let all = unsafe { EnumWindows(Some(look_at), &mut look as *mut Look as LPARAM) } != 0;
    match look.found {
        Some(found) => Some(found),
        None if !all => unsure("couldn't look at the windows"),
        None => None,
    }
}

/// For work that must wait its turn (`services::pc_watch`): the same reasons
/// that keep the buddy in.
pub(super) fn game_or_fullscreen() -> bool {
    let mut known = store_games(&AtomicBool::new(false));
    !windows_games(&mut known) || reason(&known).is_some()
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
        // Closed from outside (or by a right-click): the same thing.
        WM_RBUTTONUP | WM_CLOSE => {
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
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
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
/// `left`: mirrored, looking left.
fn draw(window: HWND, picture: &Picture, left: bool, x: i32, y: i32, alpha: u8) -> bool {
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
            for (to, from) in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(picture.rgba.as_chunks::<4>().0)
            {
                *to = [from[2], from[1], from[0], from[3]];
            }
            if left {
                for row in out.chunks_exact_mut(picture.side as usize * 4) {
                    row.as_chunks_mut::<4>().0.reverse();
                }
            }
            let old = SelectObject(memory, bitmap);
            let (at, from, size) = (
                POINT { x, y },
                POINT { x: 0, y: 0 },
                SIZE { cx: side, cy: side },
            );
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            drawn = UpdateLayeredWindow(
                window, screen, &at, &size, memory, &from, 0, &blend, ULW_ALPHA,
            ) != 0;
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
    clock: f64,
    rng: Rng,
}

/// How to draw it this frame: looking left, its move, and which picture of it.
struct Frame {
    left: bool,
    play: Play,
    clock: f64,
    lift: f32,
    alpha: u8,
}

impl Stroll {
    fn step(&mut self, dt: f32, min: f32, max: f32, scale: f32) -> Frame {
        self.clock += f64::from(dt);
        let (mut play, mut lift, mut alpha) = (Play::Idle, 0.0f32, 255u8);
        self.act = match self.act {
            Act::Standing(left) if left > 0.0 => Act::Standing(left - dt),
            Act::Standing(_) if self.rng.next() < 0.2 => {
                Act::Napping(15.0 + 30.0 * self.rng.next())
            }
            Act::Standing(_) => {
                // A stroll, not a dash across an ultrawide.
                self.target = (self.x + (self.rng.next() - 0.5) * 900.0 * scale).clamp(min, max);
                Act::Walking(0.0)
            }
            Act::Walking(t) => {
                let step = 45.0 * scale * dt;
                self.left = self.target < self.x;
                play = Play::Walk;
                if (self.target - self.x).abs() <= step {
                    self.x = self.target;
                    Act::Standing(4.0 + 10.0 * self.rng.next())
                } else {
                    self.x += step.copysign(self.target - self.x);
                    Act::Walking(t + dt)
                }
            }
            Act::Napping(left) if left > 0.0 => {
                alpha = 200;
                play = Play::Sleep;
                Act::Napping(left - dt)
            }
            Act::Napping(_) => Act::Standing(3.0),
        };
        if self.hop > 0.0 {
            lift = ((0.6 - self.hop) / 0.6 * std::f32::consts::PI).sin() * 30.0 * scale;
            self.hop -= dt;
            play = Play::Happy;
            alpha = 255;
        }
        self.x = self.x.clamp(min, max);
        Frame {
            left: self.left,
            play,
            clock: self.clock,
            lift,
            alpha,
        }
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

        // The game folders are read beside the checks, and only ever added to:
        // a drive that is away for a moment forgets nothing.
        let (found, scans) = mpsc::channel();
        let scan = || {
            let (found, shared) = (found.clone(), shared.clone());
            std::thread::spawn(move || {
                let _ = found.send(store_games(&shared.stop));
            });
        };
        scan();
        let mut listed = Instant::now();
        let mut scanned = false;
        let mut known = HashSet::new();
        let mut asked_windows: Option<Instant> = None;
        let mut windows_ok = true;
        let mut scale = 0.0f32;
        let mut pictures: HashMap<(Play, u32), Picture> = HashMap::new();
        // What it does and since when; and the moment it came out of, and when.
        let mut doing = (Play::Idle, 0.0f64);
        let mut leaving: Option<((Play, f64), f64)> = None;
        let mut stepped = Instant::now();
        let mut drawn_for = None;
        let mut shown = None;
        let mut window: HWND = null_mut();
        let mut why: Option<String> = None;
        let mut clear_since: Option<Instant> = None;
        let mut wanted_clear = SETTLE;
        let mut in_a_game = false;
        let mut checked: Option<Instant> = None;
        let mut refused = false;
        let mut every = IDLE_MS;
        let mut stroll = Stroll {
            x: 300.0,
            target: 300.0,
            act: Act::Standing(3.0),
            left: false,
            hop: 0.0,
            clock: 0.0,
            rng: Rng(u64::from(GetTickCount()) | 1),
        };

        let timer = SetTimer(null_mut(), 0, every, None);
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
            if checked.is_none_or(|t| t.elapsed() >= Duration::from_millis(u64::from(IDLE_MS) - 50))
            {
                checked = Some(Instant::now());
                if let Ok(names) = scans.try_recv() {
                    known.extend(names);
                    scanned = true;
                    asked_windows = None;
                }
                // Newly installed games (not while one is being played).
                if scanned && !in_a_game && listed.elapsed() >= Duration::from_secs(600) {
                    scan();
                    listed = Instant::now();
                }
                if asked_windows.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
                    windows_ok = windows_games(&mut known);
                    asked_windows = Some(Instant::now());
                }
                let now = if !scanned {
                    Some((Reason::Starting, "still reading the game folders".into()))
                } else if !windows_ok {
                    Some((
                        Reason::Unsure,
                        "couldn't read Windows' list of games".into(),
                    ))
                } else {
                    reason(&known)
                };
                in_a_game = matches!(now, Some((Reason::Game | Reason::Fullscreen, _)));
                match &now {
                    Some((reason, words)) => {
                        clear_since = None;
                        if *reason != Reason::Starting {
                            wanted_clear = COOLDOWN;
                        }
                        destroy(&mut window);
                        if why.as_deref() != Some(words.as_str()) {
                            // Which game or program stays on this PC.
                            log::info_local(format!("desktop buddy staying in: {words}"));
                            log::info(format!("desktop buddy staying in ({reason:?})"));
                            why = Some(words.clone());
                        }
                    }
                    None => {
                        let since = *clear_since.get_or_insert_with(Instant::now);
                        if window.is_null() && since.elapsed() >= wanted_clear {
                            window = create();
                            shown = None;
                            why = None;
                            log::info("desktop buddy out");
                        }
                    }
                }
                // The main screen's scaling, which can change while it is out.
                let (mut dpi, mut other) = (96u32, 96u32);
                GetDpiForMonitor(
                    MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
                    MDT_EFFECTIVE_DPI,
                    &mut dpi,
                    &mut other,
                );
                if scale != dpi as f32 / 96.0 {
                    scale = dpi as f32 / 96.0;
                    pictures.clear();
                }
                // Frames only while there is something to move.
                let wanted = if window.is_null() { IDLE_MS } else { FRAME_MS };
                if every != wanted {
                    every = wanted;
                    SetTimer(null_mut(), timer, every, None);
                }
                let away = match now {
                    Some((reason, _)) => Some(reason),
                    None => window.is_null().then_some(Reason::Starting),
                };
                let changed = {
                    let mut seen = shared.away.lock().unwrap_or_else(|e| e.into_inner());
                    std::mem::replace(&mut *seen, away) != away
                };
                if changed {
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
                shown = None;
            }
            // The main screen, above the taskbar.
            let mut area: RECT = zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
            // With the taskbar hidden away, not flat against the very edge.
            let raise = if area.bottom >= GetSystemMetrics(SM_CYSCREEN) {
                6.0 * scale
            } else {
                0.0
            };
            if CLICKED.take() {
                stroll.poked();
            }
            let size = SIZE_AT_96 * scale;
            let (min, max) = (
                area.left as f32 + size / 2.0,
                area.right as f32 - size / 2.0,
            );
            // As long as it really was, or it would walk unevenly.
            let passed = stepped.elapsed().as_secs_f32().min(0.1);
            stepped = Instant::now();
            let frame = stroll.step(passed, min, max.max(min), scale);
            if doing.0 != frame.play {
                leaving = Some(((doing.0, frame.clock - doing.1), frame.clock));
                doing = (frame.play, frame.clock);
            }
            // The moves go round, so every picture is drawn once.
            let step = ((frame.clock - doing.1) * PICTURES) as u32
                % ((buddy3d::length(&dressed, frame.play) * PICTURES).round() as u32).max(1);
            let at = (frame.play, f64::from(step) / PICTURES);
            leaving = leaving.filter(|(_, since)| frame.clock - since < BLEND);
            // On the way from one move to another none of them is kept.
            let passing = leaving.and_then(|(was, since)| {
                let left = 1.0 - ((frame.clock - since) / BLEND) as f32;
                picture(
                    &dressed,
                    size,
                    at,
                    Some((was, left * left * (3.0 - 2.0 * left))),
                )
            });
            let key = (frame.play, step);
            if passing.is_none() && !pictures.contains_key(&key) {
                if pictures.values().map(|p| p.rgba.len()).sum::<usize>() > KEEP {
                    pictures.retain(|(play, _), _| *play == frame.play);
                }
                if let Some(p) = picture(&dressed, size, at, None) {
                    pictures.insert(key, p);
                }
            }
            let mixed = passing.as_ref().map(|_| frame.clock.to_bits());
            if let Some(p) = passing.as_ref().or_else(|| pictures.get(&key)) {
                let top =
                    area.bottom - p.side as i32 + p.under - (frame.lift + raise).round() as i32;
                let x = (stroll.x - p.side as f32 / 2.0).round() as i32;
                // Standing still costs nothing.
                let now = (key, mixed, frame.left, x, top, frame.alpha, p.side);
                if shown != Some(now) {
                    shown = Some(now);
                    if !draw(window, p, frame.left, x, top, frame.alpha) && !refused {
                        refused = true;
                        log::error("desktop buddy: Windows refused to draw it");
                    }
                }
            }
        }
        KillTimer(null_mut(), timer);
        destroy(&mut window);
    }
}

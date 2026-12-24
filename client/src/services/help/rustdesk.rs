//! Running RustDesk for one help session, from the outside: it is an
//! unmodified, separate program (see `banada_core::remote_help`), so Banada
//! only starts it, edits its settings files, and reads its log.
//!
//! * **Start:** the portable exe unpacks itself to `%LOCALAPPDATA%\rustdesk`;
//!   running that with `--server` lets others connect, with no window of its
//!   own until someone does. Nothing is installed.
//! * **Password:** written into RustDesk's settings just before it starts
//!   (RustDesk encrypts it there within a second or two).
//! * **Stop:** everything RustDesk started is in a Windows job object that
//!   dies with Banada, however Banada ends. Then the settings we changed are
//!   put back, so the password is worthless and a friend's own RustDesk
//!   settings are as they were. After a crash that happens when Banada next
//!   starts (`clean_up`).
//! * **Always in sight:** what would let someone in unseen (terminal, camera,
//!   tunnels), or keep the friend from seeing or pressing Stop (privacy mode,
//!   blocked input), is off during a session.

use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Seek, SeekFrom},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::remote_help::{is_remote_id, network_options};
use serde::{Deserialize, Serialize};

use super::Desk;
use crate::services::{log, processes};

const EXE: &str = "rustdesk.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const BLOCKED: &str = "The remote help program couldn't start. Your antivirus may have blocked it.";
const NO_JOB: &str = "Windows wouldn't let Banada run the remote help program safely.";

/// Held while a session uses RustDesk's settings, so `clean_up` leaves them be.
static IN_USE: Mutex<()> = Mutex::new(());

/// A running RustDesk others can connect to. Dropping it closes RustDesk and
/// puts its settings back.
pub struct Host {
    child: Child,
    job: Job,
    exe: PathBuf,
    settings: SettingsFiles,
    sessions: Sessions,
    /// Last, so it is let go after the settings are back.
    _in_use: MutexGuard<'static, ()>,
}

impl Host {
    /// Start RustDesk (`portable`: the checked download) so that only
    /// `password` gets in. Errors are for the player.
    pub fn start(
        portable: &Path,
        data_dir: &Path,
        password: &str,
        stop: &AtomicBool,
    ) -> Result<Host, String> {
        let in_use = IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let roaming = roaming()?;
        let unpacked = dirs::data_local_dir()
            .ok_or("Windows didn't say where programs are kept.")?
            .join("rustdesk")
            .join(EXE);
        let settings = SettingsFiles::new(&roaming, data_dir);
        if processes::running(EXE) == Some(true) {
            return Err("RustDesk is already open on this PC. Close it (look for its icon near the clock), then try again.".into());
        }
        settings.put_back()?;
        // Unpacks the program, and makes its settings and ID the first time.
        ask_id(portable, stop).ok_or(BLOCKED)?;
        let sessions = Sessions::new(
            roaming
                .join("log")
                .join("server")
                .join("rustdesk_rCURRENT.log"),
        );
        let job = Job::new().ok_or(NO_JOB)?;
        settings.apply(password)?;
        let started = Command::new(&unpacked)
            .arg("--server")
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match started {
            Ok(child) => child,
            Err(e) => {
                log::error(format!("couldn't start RustDesk: {e}"));
                let _ = settings.put_back();
                return Err(BLOCKED.into());
            }
        };
        if !job.add(&child) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = settings.put_back();
            return Err(NO_JOB.into());
        }
        Ok(Host {
            child,
            job,
            exe: unpacked,
            settings,
            sessions,
            _in_use: in_use,
        })
    }

    /// Has RustDesk's server accepted this PC, so it can be reached?
    pub fn online(&self) -> bool {
        self.settings.is_registered()
    }

    /// This PC's RustDesk ID. Ask once `online`: the server may have changed it.
    pub fn id(&self, stop: &AtomicBool) -> Option<String> {
        ask_id(&self.exe, stop)
    }
}

fn roaming() -> Result<PathBuf, String> {
    Ok(dirs::config_dir()
        .ok_or("Windows didn't say where settings are kept.")?
        .join("RustDesk"))
}

/// Put RustDesk's settings back if Banada crashed or the PC lost power during
/// a session. Not while a RustDesk is open: it would write its own copy back
/// (or it is another Banada's session), so then it waits for the next time.
pub fn clean_up(data_dir: &Path) {
    let Ok(roaming) = roaming() else { return };
    let settings = SettingsFiles::new(&roaming, data_dir);
    let Ok(_in_use) = IN_USE.try_lock() else {
        return;
    };
    if settings.saved.exists() && processes::running(EXE) == Some(false) {
        match settings.put_back() {
            Ok(()) => log::info("put RustDesk's settings back after an interrupted help session"),
            Err(e) => log::error(format!("couldn't put RustDesk's settings back: {e}")),
        }
    }
}

impl Desk for Host {
    fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn connected(&mut self) -> bool {
        self.sessions.connected()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.job.kill();
        let _ = self.child.kill();
        let _ = self.child.wait();
        // A virus scanner may hold a file for a moment.
        for _ in 0..10 {
            match self.settings.put_back() {
                Ok(()) => return,
                Err(e) => log::error(format!("couldn't put RustDesk's settings back: {e}")),
            }
            thread::sleep(Duration::from_millis(200));
        }
        // `clean_up` keeps trying.
    }
}

/// `rustdesk --get-id`, in a job of its own so it can't hang around. `None`
/// also when the friend pressed Stop meanwhile.
fn ask_id(exe: &Path, stop: &AtomicBool) -> Option<String> {
    let job = Job::new()?;
    let mut child = Command::new(exe)
        .arg("--get-id")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| log::error(format!("couldn't run RustDesk: {e}")))
        .ok()?;
    if !job.add(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    let mut out = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    // The portable exe hands its output on to the program it unpacks and
    // quits first, so read until both have closed it.
    thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.read_to_end(&mut text);
        let _ = tx.send(text);
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    let text = loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(text) => break Some(text),
            Err(mpsc::RecvTimeoutError::Timeout)
                if Instant::now() < deadline && !stop.load(Ordering::SeqCst) => {}
            Err(_) => break None,
        }
    };
    job.kill();
    let _ = child.wait();
    find_id(&String::from_utf8_lossy(&text?))
}

/// The ID is on a line of its own, after some chatter.
fn find_id(output: &str) -> Option<String> {
    output
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| is_remote_id(l))
        .map(str::to_owned)
}

// ------------------------------------------------------------ Job object ---

/// A Windows job object: closing it (or Banada ending in any way) ends every
/// process in it, and whatever those started.
struct Job(windows_sys::Win32::Foundation::HANDLE);

// SAFETY: a job handle may be used from any thread.
unsafe impl Send for Job {}

impl Job {
    fn new() -> Option<Job> {
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        // SAFETY: plain Win32 calls with a correctly sized, zeroed struct;
        // `Job` closes the handle.
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return None;
            }
            let job = Job(handle);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = std::mem::size_of_val(&info) as u32;
            let ok = SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            );
            (ok != 0).then_some(job)
        }
    }

    fn add(&self, child: &Child) -> bool {
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        // SAFETY: both handles are open.
        unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) != 0 }
    }

    fn kill(&self) {
        use windows_sys::Win32::System::JobObjects::TerminateJobObject;
        // SAFETY: the handle is open.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: closed exactly once.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

// -------------------------------------------------------------- Settings ---

/// RustDesk's two settings files, and where we keep what they said before.
struct SettingsFiles {
    /// `%APPDATA%\RustDesk\config`: `RustDesk.toml` (ID, keys, password) and
    /// `RustDesk2.toml` (options).
    dir: PathBuf,
    saved: PathBuf,
}

/// The settings we change, as they were (`None`: not there).
#[derive(Serialize, Deserialize)]
struct Before {
    main: BTreeMap<String, Option<String>>,
    options: BTreeMap<String, Option<String>>,
}

type Table = toml::Table;

const DAMAGED: &str = "RustDesk's settings on this PC are damaged.";

fn text_in(table: &Table, key: &str) -> Option<String> {
    table.get(key)?.as_str().map(str::to_owned)
}

fn put(table: &mut Table, key: &str, value: Option<&str>) {
    match value {
        Some(v) => table.insert(key.into(), v.into()),
        None => table.remove(key),
    };
}

fn options_mut(table: &mut Table) -> Result<&mut Table, String> {
    table
        .entry("options")
        .or_insert_with(|| Table::new().into())
        .as_table_mut()
        .ok_or_else(|| DAMAGED.into())
}

fn read(path: &Path) -> Result<Table, String> {
    match fs::read_to_string(path) {
        Ok(text) => text.parse().map_err(|_| DAMAGED.to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Table::new()),
        Err(e) => Err(format!(
            "RustDesk's settings on this PC can't be read ({e})."
        )),
    }
}

fn write(path: &Path, table: &Table) -> Result<(), String> {
    let text = toml::to_string(table).map_err(|e| e.to_string())?;
    // Beside it, then renamed, so a crash can't leave half a file.
    let tmp = path.with_extension("toml.banada");
    fs::write(&tmp, text)
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| format!("RustDesk's settings on this PC can't be changed ({e})."))
}

impl SettingsFiles {
    fn new(roaming: &Path, data_dir: &Path) -> SettingsFiles {
        SettingsFiles {
            dir: roaming.join("config"),
            saved: data_dir.join("rustdesk-settings.json"),
        }
    }

    fn main(&self) -> PathBuf {
        self.dir.join("RustDesk.toml")
    }

    fn options(&self) -> PathBuf {
        self.dir.join("RustDesk2.toml")
    }

    /// Only this password gets in, with nothing to accept, through the
    /// servers Banada uses. What was there is saved first.
    fn apply(&self, password: &str) -> Result<(), String> {
        let mut new_options = vec![
            ("verification-method", "use-permanent-password"),
            ("approve-mode", "password"),
            // "Y" would mean: let nobody connect.
            ("stop-service", ""),
            // The friend's own limits on who gets in and what they may do.
            ("access-mode", ""),
            ("whitelist", ""),
            ("id-whitelist", ""),
            ("enable-keyboard", ""),
            // Nothing unseen, and Stop always in reach (see the top).
            ("enable-terminal", "N"),
            ("enable-camera", "N"),
            ("enable-tunnel", "N"),
            ("enable-privacy-mode", "N"),
            ("enable-block-input", "N"),
        ];
        new_options.extend(network_options());
        let mut main = read(&self.main())?;
        let mut second = read(&self.options())?;
        let options = options_mut(&mut second)?;
        let before = Before {
            main: ["password", "salt"]
                .into_iter()
                .map(|k| (k.to_owned(), text_in(&main, k)))
                .collect(),
            options: new_options
                .iter()
                .map(|(k, _)| ((*k).to_owned(), text_in(options, k)))
                .collect(),
        };
        let json = serde_json::to_vec(&before).map_err(|e| e.to_string())?;
        // Whole or not at all: `put_back` relies on it.
        let tmp = self.saved.with_extension("tmp");
        fs::write(&tmp, json)
            .and_then(|()| fs::rename(&tmp, &self.saved))
            .map_err(|e| format!("Banada couldn't save a file it needs ({e})."))?;

        for (key, value) in new_options {
            put(options, key, Some(value).filter(|v| !v.is_empty()));
        }
        put(&mut main, "password", Some(password));
        // Makes RustDesk register again, which is how `is_registered` knows
        // it is online now, not last week.
        main.insert("key_confirmed".into(), false.into());
        main.remove("keys_confirmed");
        let done = write(&self.options(), &second).and_then(|()| write(&self.main(), &main));
        if done.is_err() {
            let _ = self.put_back();
        }
        done
    }

    /// Undo `apply` (nothing to do if it was undone already). Only while
    /// RustDesk isn't running: it would write its own copy back.
    fn put_back(&self) -> Result<(), String> {
        let before: Before = match fs::read(&self.saved) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| Before {
                // Can't tell what was there: at least the password goes.
                main: [("password".to_owned(), None)].into(),
                options: BTreeMap::new(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("Banada can't read a file it needs ({e}).")),
        };
        let mut main = read(&self.main())?;
        for (key, value) in &before.main {
            put(&mut main, key, value.as_deref());
        }
        write(&self.main(), &main)?;
        let mut second = read(&self.options())?;
        let options = options_mut(&mut second)?;
        for (key, value) in &before.options {
            put(options, key, value.as_deref());
        }
        write(&self.options(), &second)?;
        fs::remove_file(&self.saved)
            .map_err(|e| format!("Banada can't delete a file it made ({e})."))
    }

    fn is_registered(&self) -> bool {
        // RustDesk may be writing it right now: then just look again later.
        read(&self.main())
            .is_ok_and(|t| t.get("key_confirmed").and_then(toml::Value::as_bool) == Some(true))
    }
}

// -------------------------------------------------------------- Sessions ---

/// Whether someone is connected, from RustDesk's log. (Its local pipe only
/// talks to RustDesk itself.) The lines, checked with the pinned version:
///
/// ```text
/// … #1503 Connection opened from 203.0.113.7:39951.
/// … peer info supported_encoding: …            the right password was given
/// … #1503 Connection closed: Reset by the peer
/// ```
struct Sessions {
    log: PathBuf,
    /// The log's first line when last read: while it is the same file,
    /// everything up to `at` is old.
    first_line: Vec<u8>,
    at: u64,
    /// The start of a line not finished yet.
    partial: Vec<u8>,
    open: Vec<u32>,
    let_in: bool,
}

impl Sessions {
    fn new(log: PathBuf) -> Sessions {
        let first_line = first_line(&log);
        let at = if first_line.is_empty() {
            0
        } else {
            fs::metadata(&log).map_or(0, |m| m.len())
        };
        Sessions {
            log,
            first_line,
            at,
            partial: Vec::new(),
            open: Vec::new(),
            let_in: false,
        }
    }

    fn connected(&mut self) -> bool {
        self.read_new();
        self.let_in
    }

    fn read_new(&mut self) {
        let first = first_line(&self.log);
        if first.is_empty() {
            return;
        }
        if first != self.first_line {
            // A new file (RustDesk starts one each time, and at midnight).
            self.first_line = first;
            self.at = 0;
            self.partial.clear();
        }
        let mut fresh = Vec::new();
        let read = fs::File::open(&self.log).and_then(|mut f| {
            f.seek(SeekFrom::Start(self.at))?;
            f.read_to_end(&mut fresh)
        });
        if read.is_err() {
            return;
        }
        self.at += fresh.len() as u64;
        self.partial.append(&mut fresh);
        while let Some(end) = self.partial.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            self.line(&String::from_utf8_lossy(&line));
        }
    }

    fn line(&mut self, line: &str) {
        // After "[time] LEVEL [file:line] ".
        let Some((_, text)) = line
            .split_once(".rs:")
            .and_then(|(_, rest)| rest.split_once("] "))
        else {
            return;
        };
        if text.starts_with("peer info supported_encoding") {
            self.let_in = !self.open.is_empty();
            return;
        }
        let Some((number, what)) = text.strip_prefix('#').and_then(|t| t.split_once(' ')) else {
            return;
        };
        let Ok(number) = number.parse::<u32>() else {
            return;
        };
        if what.starts_with("Connection opened") {
            self.open.push(number);
        } else if what.starts_with("Connection closed") {
            self.open.retain(|n| *n != number);
            self.let_in &= !self.open.is_empty();
        }
    }
}

/// The first line (or 200 bytes of it); empty until it is complete, since
/// half of one would look different later.
fn first_line(path: &Path) -> Vec<u8> {
    let mut start = Vec::new();
    if let Ok(f) = fs::File::open(path) {
        let _ = f.take(200).read_to_end(&mut start);
    }
    match start.iter().position(|&b| b == b'\n') {
        Some(end) => start.truncate(end),
        None if start.len() < 200 => start.clear(),
        None => {}
    }
    start
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("banada-rustdesk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn files(dir: &Path) -> SettingsFiles {
        SettingsFiles {
            dir: dir.to_path_buf(),
            saved: dir.join("saved.json"),
        }
    }

    #[test]
    fn finds_the_id_after_the_chatter() {
        let out = "executing C:\\x\\rustdesk.exe\nWindows version: 10.0\nis windows7: false\r\n241992467\r\n";
        assert_eq!(find_id(out).as_deref(), Some("241992467"));
        assert_eq!(find_id("Windows version: 10.0\n"), None);
    }

    #[test]
    fn a_friends_own_settings_come_back() {
        let dir = tmp("settings");
        let files = files(&dir);
        let main = "enc_id = '00abc'\npassword = '01mine'\nsalt = 'pepper'\nkey_pair = [[1, 2], [3]]\nkey_confirmed = true\n\n[keys_confirmed]\nrs-ny = true\n";
        let second = "nat_type = 2\n\n[options]\nstop-service = 'Y'\ncustom-rendezvous-server = 'example.org'\ntheme = 'dark'\n";
        fs::write(files.main(), main).unwrap();
        fs::write(files.options(), second).unwrap();

        files.apply("onetimepassword").unwrap();
        let now = read(&files.main()).unwrap();
        assert_eq!(
            text_in(&now, "password").as_deref(),
            Some("onetimepassword")
        );
        assert_eq!(text_in(&now, "enc_id").as_deref(), Some("00abc"));
        assert!(!files.is_registered());
        let options = read(&files.options()).unwrap()["options"]
            .as_table()
            .unwrap()
            .clone();
        assert_eq!(
            text_in(&options, "approve-mode").as_deref(),
            Some("password")
        );
        assert_eq!(
            text_in(&options, "verification-method").as_deref(),
            Some("use-permanent-password")
        );
        assert!(
            !options.contains_key("stop-service")
                && !options.contains_key("custom-rendezvous-server")
        );

        files.put_back().unwrap();
        files.put_back().unwrap();
        let mut expected: Table = main.parse().unwrap();
        expected.remove("keys_confirmed");
        expected.insert("key_confirmed".into(), false.into());
        assert_eq!(read(&files.main()).unwrap(), expected);
        assert_eq!(read(&files.options()).unwrap(), second.parse().unwrap());
        assert!(!files.saved.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_password_goes_even_after_a_crash_or_from_nothing() {
        let dir = tmp("crash");
        let files = files(&dir);
        // No settings at all before.
        files.apply("onetimepassword").unwrap();
        files.put_back().unwrap();
        assert!(!fs::read_to_string(files.main())
            .unwrap()
            .contains("password"));
        // Our note of what was there got damaged.
        files.apply("onetimepassword").unwrap();
        fs::write(&files.saved, "{").unwrap();
        files.put_back().unwrap();
        assert!(!fs::read_to_string(files.main())
            .unwrap()
            .contains("password"));
        // A damaged RustDesk file is reported, not replaced.
        fs::write(files.main(), "= nonsense").unwrap();
        assert!(files.apply("onetimepassword").is_err());
        assert_eq!(fs::read_to_string(files.main()).unwrap(), "= nonsense");
        let _ = fs::remove_dir_all(&dir);
    }

    // Copied from a real 1.5.5 session.
    const OPENED: &str = "[2026-12-21 01:24:57.443770 +00:00] DEBUG [src/server/connection.rs:1602] #1503 Connection opened from 172.17.0.7:39951.\n";
    const LET_IN: &str = "[2026-12-21 01:24:57.469464 +00:00] INFO [src/server/connection.rs:2260] peer info supported_encoding: SupportedEncoding { h264: false }\n";
    const CLOSED: &str = "[2026-12-21 01:25:19.988549 +00:00] INFO [src/server/connection.rs:5561] #1503 Connection closed: Reset by the peer\n";

    #[test]
    fn follows_connections_in_the_log() {
        let dir = tmp("log");
        let log = dir.join("rustdesk_rCURRENT.log");
        // Last time's log ends with an open session: not ours.
        fs::write(
            &log,
            format!("[old] INFO [src/x.rs:1] start\n{OPENED}{LET_IN}"),
        )
        .unwrap();
        let mut sessions = Sessions::new(log.clone());
        assert!(!sessions.connected());

        // RustDesk starts a new file. Someone without the password isn't in.
        let mut text = format!("[new] INFO [src/x.rs:1] start\n{OPENED}");
        fs::write(&log, &text).unwrap();
        assert!(!sessions.connected());
        // A line is only read once it is whole.
        let (half, rest) = LET_IN.split_at(90);
        text.push_str(half);
        fs::write(&log, &text).unwrap();
        assert!(!sessions.connected());
        text.push_str(rest);
        fs::write(&log, &text).unwrap();
        assert!(sessions.connected() && sessions.connected());
        text.push_str(CLOSED);
        fs::write(&log, &text).unwrap();
        assert!(!sessions.connected());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_job_ends_what_is_in_it() {
        let mut child = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let job = Job::new().unwrap();
        assert!(job.add(&child));
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        let start = std::time::Instant::now();
        child.wait().unwrap();
        assert!(start.elapsed() < Duration::from_secs(10));
    }
}

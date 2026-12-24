//! Releasing Banada from Banada Admin: starting `scripts\release-now.ps1` as a
//! process of its own, and reading how it is going. No screen here (that is
//! `release_card`).
//!
//! The release is never run inside this tool or the site server. Each step the
//! owner starts has a folder under `<config>\releases\`: the script writes
//! `plan.json` and `events.jsonl` there, this tool writes `request.json` when
//! he confirms. Everything shown is read back from those files and from the
//! script's lock (`<repo>\target\release.lock`), so a release carries on when
//! Admin is closed and shows up again when it opens.

use std::{
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

/// A plan older than this is checked again before it can be released.
const PLAN_GOOD_FOR: u64 = 3600;
/// A run that hasn't said anything after this long never started.
const START_WITHIN: u64 = 60;
/// The script writes `start` before it takes the lock.
const LOCK_WITHIN: u64 = 15;
/// No output for this long: say so.
const QUIET_FOR: u64 = 900;
/// Run folders kept.
const KEEP_RUNS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Plan,
    Run,
    Undo,
    Finish,
}

impl Mode {
    fn word(self) -> &'static str {
        match self {
            Mode::Plan => "plan",
            Mode::Run => "run",
            Mode::Undo => "undo",
            Mode::Finish => "finish",
        }
    }

    fn from_word(word: &str) -> Option<Mode> {
        [Mode::Plan, Mode::Run, Mode::Undo, Mode::Finish].into_iter().find(|m| m.word() == word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Choice {
    pub version: String,
    pub label: String,
}

/// `plan.json`: what would ship.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Plan {
    pub protocol: u32,
    pub head: String,
    pub live_version: String,
    pub resume: bool,
    pub versions: Vec<Choice>,
    pub picked: usize,
    pub notes: String,
    #[serde(default)]
    pub commits: Vec<String>,
    #[serde(default)]
    pub bot_plan: String,
    #[serde(default)]
    pub warnings: Vec<String>,
    /// What everyone has, and what only the owner's PCs have on top of it
    /// ("" when nothing). From a script before private releases: both "".
    #[serde(default)]
    pub public_version: String,
    #[serde(default)]
    pub private_version: String,
    #[serde(default)]
    pub private_notes: String,
    #[serde(default)]
    pub new_commits: u32,
}

impl Plan {
    /// Is there anything to build? (Else only the private release is left to give out.)
    pub fn can_build(&self) -> bool {
        self.resume || self.new_commits > 0 || self.private_version.is_empty()
    }
}

/// Who a release is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Audience {
    /// Only the owner's PCs.
    #[default]
    Me,
    Everyone,
    /// Give everyone the private release.
    Promote,
}

/// `request.json`: what the owner confirmed. The script releases exactly this
/// or nothing.
#[derive(Serialize)]
struct Request<'a> {
    protocol: u32,
    head: &'a str,
    live_version: &'a str,
    resume: bool,
    version: &'a str,
    notes: &'a str,
    audience: Audience,
    confirmed_at: u64,
}

/// One line of `events.jsonl`. Unknown events and fields are ignored.
#[derive(Clone, Debug, Default, Deserialize)]
struct Event {
    #[serde(default)]
    t: u64,
    event: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    result: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    data: serde_json::Value,
}

/// What a release that stopped without saying why left behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// Nothing was changed.
    Nothing,
    /// The version files were edited but not pushed: they can be put back.
    Files,
    /// It is on GitHub but friends don't have it: checking again offers to finish it.
    Pushed,
    /// Friends have it; the steps after publishing can be run again.
    Published,
}

/// What the card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)] // One of them, held by one card.
pub enum State {
    Idle,
    Checking,
    Nothing(String),
    Ready(Plan),
    Running { mode: Mode, step: String, version: String, started: u64, quiet: bool },
    Done(String),
    /// Out, but some steps after publishing failed: (step, what happened).
    Problems { text: String, list: Vec<(String, String)> },
    Stopped { code: String, text: String, left: Left },
    /// The desktop shortcut is releasing.
    Elsewhere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// The run folder the state is about.
    pub run: Option<PathBuf>,
    pub state: State,
    /// The last lines the script printed.
    pub log: String,
    /// Each step the newest start has begun, with when.
    pub taken: Vec<(String, u64)>,
}

impl Default for Status {
    fn default() -> Self {
        Status { run: None, state: State::Idle, log: String::new(), taken: Vec::new() }
    }
}

impl Status {
    /// A release (not just a check) is going on.
    pub fn releasing(&self) -> bool {
        matches!(self.state, State::Running { .. } | State::Elsewhere)
    }

    pub fn busy(&self) -> bool {
        self.releasing() || self.state == State::Checking
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The steps in the order the script takes them, with their words and how
/// much of the bar each is worth.
const STEPS: [(&str, &str, u32); 14] = [
    ("check", "Checking", 1),
    ("version", "Setting the version", 1),
    ("tests", "Running the tests", 25),
    ("clippy", "Running clippy", 10),
    ("push", "Sending it to GitHub", 2),
    ("build_app", "Building Banada", 25),
    ("package", "Making the installer", 5),
    ("publish", "Publishing to your site", 2),
    ("build_admin", "Building Banada Admin", 18),
    ("server", "Updating the site server", 3),
    ("live", "Checking the live downloads", 4),
    ("github", "Putting it on GitHub for the website", 5),
    ("bot", "Updating Banada Bot", 4),
    ("discord", "Telling Discord", 1),
];

/// The button for the failed steps that can be run again by themselves;
/// `None` when none of them can.
pub fn retry_words(list: &[(String, String)]) -> Option<&'static str> {
    let can: Vec<&str> = list
        .iter()
        .filter_map(|(id, _)| match id.as_str() {
            "github" => Some("Try the GitHub upload again"),
            "server" => Some("Try the server restart again"),
            "live" => Some("Check the downloads again"),
            _ => None,
        })
        .collect();
    match can.as_slice() {
        [] => None,
        [one] => Some(one),
        _ => Some("Try the failed steps again"),
    }
}

/// Every step's id and words, in the script's order.
pub fn all_steps() -> impl Iterator<Item = (&'static str, &'static str)> {
    STEPS.iter().map(|s| (s.0, s.1))
}

pub fn step_words(id: &str) -> &'static str {
    STEPS.iter().find(|s| s.0 == id).map_or("Starting", |s| s.1)
}

/// How far along the bar is when step `id` begins.
pub fn progress(id: &str) -> f32 {
    let total: u32 = STEPS.iter().map(|s| s.2).sum();
    let before: u32 = STEPS.iter().take_while(|s| s.0 != id).map(|s| s.2).sum();
    if before >= total { 0.0 } else { before as f32 / total as f32 }
}

// ---------------------------------------------------------------- Reading ---

/// A line that isn't whole (it is still being written) is left for later.
fn read_events(run: &Path) -> Vec<Event> {
    let text = std::fs::read_to_string(run.join("events.jsonl")).unwrap_or_default();
    text.lines().filter_map(|line| serde_json::from_str(line.trim_start_matches('\u{feff}')).ok()).collect()
}

fn modified(path: &Path) -> Option<u64> {
    let t = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

/// What [`judge`] is told about a run folder.
struct Run {
    mode: Mode,
    events: Vec<Event>,
    plan: Option<Plan>,
    /// When this tool started it, and when it last printed something.
    spawned: u64,
    printed: u64,
}

fn read_run(dir: &Path) -> Option<Run> {
    let mode_file = dir.join("mode");
    let mode = Mode::from_word(std::fs::read_to_string(&mode_file).ok()?.trim())?;
    let spawned = modified(&mode_file).unwrap_or(0);
    Some(Run {
        mode,
        events: read_events(dir),
        plan: std::fs::read(dir.join("plan.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Plan>(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok())
            .filter(|p| p.protocol == 1 && !p.versions.is_empty()),
        spawned,
        printed: modified(&dir.join("output.log")).unwrap_or(spawned),
    })
}

fn left_behind(events: &[Event]) -> Left {
    let last = |id: &str| events.iter().rposition(|e| e.event == "mark" && e.id == id);
    let marked = |id: &str| last(id).is_some();
    if marked("published") {
        Left::Published
    } else if marked("pushed") {
        Left::Pushed
    } else if last("files_set") > last("files_back") {
        Left::Files
    } else {
        Left::Nothing
    }
}

/// What a run says about itself. `locked`: its process still holds the lock.
fn judge(run: &Run, locked: bool, now: u64) -> State {
    let (mode, events) = (run.mode, &run.events);
    // Undo and finish add to the run's file: only what came after their own start counts.
    // Nor an earlier attempt of the same kind, from before the newest was started.
    let from = events.iter().rposition(|e| e.event == "start" && e.mode == mode.word() && e.t + 2 >= run.spawned);
    let mine = from.map_or(&events[..0], |i| &events[i..]);
    let version = events
        .iter()
        .rev()
        .find(|e| e.event == "version" || (e.event == "mark" && e.id == "published"))
        .map(|e| if e.version.is_empty() { e.data["version"].as_str().unwrap_or_default().to_owned() } else { e.version.clone() })
        .unwrap_or_default();
    let running = |step: String, started: u64| State::Running {
        mode,
        step,
        version: version.clone(),
        started,
        quiet: now.saturating_sub(run.printed) > QUIET_FOR,
    };

    if let Some(end) = mine.iter().rev().find(|e| e.event == "end") {
        let left = left_behind(events);
        return match end.result.as_str() {
            "nothing" => State::Nothing(end.text.clone()),
            "problems" => State::Problems {
                text: end.text.clone(),
                list: mine.iter().filter(|e| e.event == "problem").map(|e| (e.id.clone(), e.text.clone())).collect(),
            },
            "done" if mode == Mode::Plan => match &run.plan {
                Some(plan) if now.saturating_sub(end.t) < PLAN_GOOD_FOR => State::Ready(plan.clone()),
                _ => State::Idle,
            },
            "done" => State::Done(end.text.clone()),
            _ => State::Stopped { code: end.code.clone(), text: end.text.clone(), left },
        };
    }

    let started = mine.first().map_or(run.spawned, |e| e.t);
    let step = mine.iter().rev().find(|e| e.event == "step").map(|e| e.id.clone()).unwrap_or_default();
    let still_starting = match from {
        None => now.saturating_sub(run.spawned) < START_WITHIN,
        Some(_) => now.saturating_sub(started) < LOCK_WITHIN,
    };
    if locked || still_starting {
        if mode == Mode::Plan { State::Checking } else { running(step, started) }
    } else {
        let text = if from.is_none() {
            "PowerShell didn't start the release script. The log may say why."
        } else {
            "It was cut off before it finished (was the PC restarted?)."
        };
        State::Stopped { code: "cut_off".into(), text: text.into(), left: left_behind(events) }
    }
}

/// Who holds the script's lock: `None` when nobody does.
fn lock_owner(repo: &Path) -> Option<String> {
    let target = repo.join("target");
    // Windows refuses to open it while the script has it; elsewhere (tests) the
    // script's lock is an flock.
    let held = match std::fs::File::open(target.join("release.lock")) {
        Err(e) => e.kind() != io::ErrorKind::NotFound,
        Ok(file) => cfg!(unix) && matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
    };
    held.then(|| std::fs::read_to_string(target.join("release.owner")).unwrap_or_default().trim().to_owned())
}

/// The run folders, newest first (their names begin with the time).
fn runs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("mode").is_file())
        .collect();
    out.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    out
}

/// The end of the script's output (at most 8 KB).
fn tail(run: &Path) -> String {
    let Ok(mut file) = std::fs::File::open(run.join("output.log")) else { return String::new() };
    let length = file.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = file.seek(SeekFrom::Start(length.saturating_sub(8192)));
    let mut bytes = Vec::new();
    let _ = file.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Read everything again. `seen` is the run whose result was dismissed.
pub fn status(runs_dir: &Path, repo: &Path, seen: Option<&str>) -> Status {
    // The lock first: it is let go of after the last event is written.
    let owner = lock_owner(repo);
    if owner.as_deref() == Some("shortcut") {
        return Status { state: State::Elsewhere, ..Status::default() };
    }
    let all = runs(runs_dir);
    let named = |p: &&PathBuf| p.file_name().and_then(|n| n.to_str()) == owner.as_deref();
    let holder = all.iter().find(named);
    let Some(dir) = holder.or_else(|| all.first()) else { return Status::default() };
    let Some(run) = read_run(dir) else { return Status::default() };
    let locked = owner.is_some() && holder.is_some();
    let mut state = judge(&run, locked, now());
    let dismissed = dir.file_name().and_then(|n| n.to_str()) == seen;
    if dismissed && !matches!(state, State::Running { .. } | State::Checking) {
        state = State::Idle;
    }
    let from = run.events.iter().rposition(|e| e.event == "start").unwrap_or(0);
    let taken = run.events[from..].iter().filter(|e| e.event == "step").map(|e| (e.id.clone(), e.t)).collect();
    Status { run: Some(dir.clone()), state, log: tail(dir), taken }
}

// --------------------------------------------------------------- Starting ---

/// Where to release from and to.
#[derive(Clone, Debug)]
pub struct Target {
    pub repo: PathBuf,
    pub site: PathBuf,
    /// Debug builds only ever try a release out: a test key, a local site,
    /// nothing installed or posted.
    pub scratch_live: Option<String>,
}

/// A new run folder. Old ones beyond [`KEEP_RUNS`] are removed.
pub fn new_run(runs_dir: &Path) -> io::Result<PathBuf> {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let dir = runs_dir.join(format!("{:011}{:03}-{}", since.as_secs(), since.subsec_millis(), std::process::id()));
    std::fs::create_dir_all(&dir)?;
    for old in runs(runs_dir).into_iter().skip(KEEP_RUNS - 1) {
        let _ = std::fs::remove_dir_all(old);
    }
    Ok(dir)
}

/// The owner pressed Release: write what he confirmed, in a new run folder.
pub fn confirm(runs_dir: &Path, plan: &Plan, version: &str, notes: &str, audience: Audience) -> io::Result<PathBuf> {
    let dir = new_run(runs_dir)?;
    let request = Request {
        protocol: 1,
        head: &plan.head,
        live_version: &plan.live_version,
        resume: plan.resume,
        version,
        notes,
        audience,
        confirmed_at: now(),
    };
    std::fs::write(dir.join("request.json"), serde_json::to_vec_pretty(&request)?)?;
    Ok(dir)
}

/// The script's command line, without the program.
fn arguments(target: &Target, mode: Mode, run: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> =
        ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"].into_iter().map(Into::into).collect();
    args.push(target.repo.join("scripts").join("release-now.ps1").into());
    args.extend(["-Admin".into(), mode.word().into(), "-RunDir".into(), run.into(), "-Site".into(), target.site.clone().into()]);
    if let Some(live) = &target.scratch_live {
        args.extend(["-Scratch".into(), "-Live".into(), live.into()]);
    }
    args
}

fn powershell() -> PathBuf {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")
    } else {
        PathBuf::from("pwsh")
    }
}

/// Variables that would make git or gh ask questions, write secrets into the
/// log, or build somewhere the scripts don't look.
const REMOVED: [&str; 8] = [
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_TRACE",
    "GIT_TRACE_CURL",
    "GIT_TRACE_PACKET",
    "GIT_CURL_VERBOSE",
    "GH_DEBUG",
    "CARGO_TARGET_DIR",
];

/// Start the script as a process that outlives this tool.
pub fn start(target: &Target, mode: Mode, run: &Path) -> Result<(), String> {
    let fail = |e: io::Error| format!("Couldn't start the release: {e}");
    let before = std::fs::read(run.join("mode")).ok();
    std::fs::write(run.join("mode"), mode.word()).map_err(fail)?;
    let command = |_breakaway: bool| -> io::Result<Command> {
        // One file for both, so what went wrong sits where it happened.
        let out = std::fs::OpenOptions::new().create(true).append(true).open(run.join("output.log"))?;
        let mut command = Command::new(powershell());
        command
            .args(arguments(target, mode, run))
            .current_dir(&target.repo)
            .stdin(Stdio::null())
            .stderr(out.try_clone()?)
            .stdout(out);
        for name in REMOVED {
            command.env_remove(name);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let away = if _breakaway { CREATE_BREAKAWAY_FROM_JOB } else { 0 };
            command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | away);
        }
        Ok(command)
    };
    // A start that fails leaves the folder as it was.
    let forget = || match &before {
        Some(mode) => _ = std::fs::write(run.join("mode"), mode),
        None => _ = std::fs::remove_file(run.join("mode")),
    };
    let child = command(true).and_then(|mut c| c.spawn());
    let child = match child {
        // "Access denied": the group of processes this tool is in doesn't let one leave.
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(5) => {
            // A debug build's own tests run inside such a group on GitHub's machines.
            let tests = cfg!(debug_assertions) && std::env::var_os("BANADA_RELEASE_IN_JOB").is_some();
            if !tests && job_kills_its_processes() {
                forget();
                return Err("Banada Admin was opened from inside another app, which would end the release when it \
                            closes. Close Admin, open it from the Start menu, then release."
                    .into());
            }
            command(false).and_then(|mut c| c.spawn())
        }
        other => other,
    };
    let mut child = child.map_err(|e| {
        forget();
        fail(e)
    })?;
    // Only so it doesn't stay behind as a finished process while Admin is open.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    crate::log::info(format!("release: started \"{}\" in {}", mode.word(), run.display()));
    Ok(())
}

/// Is this tool in a job that ends its processes when it is closed?
#[cfg(windows)]
fn job_kills_its_processes() -> bool {
    use windows_sys::Win32::System::JobObjects::{
        JobObjectExtendedLimitInformation, QueryInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    // SAFETY: a zeroed struct of plain numbers, filled in by the call, whose
    // size is passed with it; a null job means "the one this process is in".
    unsafe {
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        let ok = QueryInformationJobObject(
            std::ptr::null_mut(),
            JobObjectExtendedLimitInformation,
            (&raw mut info).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            std::ptr::null_mut(),
        );
        ok == 0 || info.BasicLimitInformation.LimitFlags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(lines: &str) -> Vec<Event> {
        lines.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    fn run(mode: Mode, lines: &str) -> Run {
        Run { mode, events: events(lines), plan: None, spawned: 1000, printed: 1000 }
    }

    const STARTED: &str = r#"{"v":1,"t":1000,"event":"start","mode":"run"}
{"v":1,"t":1001,"event":"version","version":"0.31.0"}
{"v":1,"t":1002,"event":"mark","id":"files_set","data":{}}
{"v":1,"t":1003,"event":"step","id":"tests"}
{"v":1,"t":1004,"event":"st"#;

    #[test]
    fn running_while_locked_and_cut_off_after() {
        let r = run(Mode::Run, STARTED);
        assert_eq!(
            judge(&r, true, 1100),
            State::Running { mode: Mode::Run, step: "tests".into(), version: "0.31.0".into(), started: 1000, quiet: false }
        );
        assert!(matches!(judge(&r, true, 1000 + QUIET_FOR + 1), State::Running { quiet: true, .. }));
        assert!(matches!(judge(&r, false, 1100), State::Stopped { left: Left::Files, .. }));
        // Just started: the lock comes a moment after the first line.
        assert!(matches!(judge(&r, false, 1005), State::Running { .. }));
    }

    const STARTED_AND_BACK: &str = r#"{"t":1000,"event":"start","mode":"run"}
{"t":1001,"event":"mark","id":"files_set"}
{"t":1002,"event":"mark","id":"files_back"}
{"t":1003,"event":"end","result":"stopped","text":"a test failed"}"#;

    #[test]
    fn a_run_that_never_started() {
        let r = run(Mode::Run, "");
        assert!(matches!(judge(&r, false, 1010), State::Running { .. }));
        assert!(matches!(judge(&r, false, 2000), State::Stopped { left: Left::Nothing, .. }));
    }

    #[test]
    fn undo_reads_its_own_end_only() {
        let lines = concat!(
            r#"{"t":1000,"event":"start","mode":"run"}"#, "\n",
            r#"{"t":1001,"event":"mark","id":"files_set"}"#, "\n",
            r#"{"t":1002,"event":"end","result":"stopped","text":"a"}"#, "\n",
            r#"{"t":2000,"event":"start","mode":"undo"}"#, "\n",
        );
        assert!(matches!(judge(&run(Mode::Undo, lines), true, 2001), State::Running { mode: Mode::Undo, .. }));
        let done = format!("{lines}{}", r#"{"t":2002,"event":"end","result":"done","text":"Back."}"#);
        assert_eq!(judge(&run(Mode::Undo, &done), false, 2003), State::Done("Back.".into()));
        // Pressed again: the old attempt's end is not this one's.
        let again = Run { spawned: 3000, ..run(Mode::Undo, &done) };
        assert!(matches!(judge(&again, false, 3001), State::Running { .. }));
        // Once put back, there is nothing left to put back.
        assert!(matches!(judge(&run(Mode::Run, STARTED_AND_BACK), false, 2000), State::Stopped { left: Left::Nothing, .. }));
    }

    #[test]
    fn a_plan_is_good_for_an_hour() {
        let mut r = run(
            Mode::Plan,
            "{\"t\":1000,\"event\":\"start\",\"mode\":\"plan\"}\n{\"t\":1001,\"event\":\"end\",\"result\":\"done\"}",
        );
        assert_eq!(judge(&r, false, 1002), State::Idle, "no plan.json");
        let plan: Plan = serde_json::from_str(
            r#"{"protocol":1,"head":"abc","live_version":"0.30.0","resume":false,"picked":0,"notes":"- x",
                "versions":[{"version":"0.31.0","label":"0.31.0 medium"}]}"#,
        )
        .unwrap();
        r.plan = Some(plan.clone());
        assert_eq!(judge(&r, false, 1002), State::Ready(plan));
        assert_eq!(judge(&r, false, 1001 + PLAN_GOOD_FOR), State::Idle);
    }

    #[test]
    fn problems_are_listed() {
        let lines = "{\"t\":1000,\"event\":\"start\",\"mode\":\"run\"}\n{\"t\":2,\"event\":\"problem\",\"id\":\"server\",\"text\":\"No server.\"}\n\
                     {\"t\":3,\"event\":\"end\",\"result\":\"problems\",\"text\":\"Out, but:\"}";
        assert_eq!(
            judge(&run(Mode::Run, lines), false, 4),
            State::Problems { text: "Out, but:".into(), list: vec![("server".into(), "No server.".into())] }
        );
        let item = |id: &str| (id.to_owned(), String::new());
        assert_eq!(retry_words(&[item("github")]), Some("Try the GitHub upload again"));
        assert_eq!(retry_words(&[item("github"), item("server")]), Some("Try the failed steps again"));
        assert_eq!(retry_words(&[item("bot")]), None);
    }

    #[test]
    fn the_bar_only_goes_forward() {
        let mut last = -1.0;
        for (id, ..) in STEPS {
            assert!(progress(id) > last);
            last = progress(id);
        }
        assert!(last < 1.0);
        assert_eq!(progress("something new"), 0.0);
    }

    #[test]
    fn folders_lock_and_request() {
        let dir = std::env::temp_dir().join(format!("banada-release-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (runs_dir, repo) = (dir.join("releases"), dir.join("repo"));
        std::fs::create_dir_all(repo.join("target")).unwrap();
        assert_eq!(status(&runs_dir, &repo, None).state, State::Idle);

        let plan: Plan = serde_json::from_str(
            r#"{"protocol":1,"head":"abc","live_version":"0.30.0","resume":false,"picked":0,"notes":"",
                "versions":[{"version":"0.31.0","label":"x"}]}"#,
        )
        .unwrap();
        let run = confirm(&runs_dir, &plan, "0.31.0", "- \"Café\"", Audience::Everyone).unwrap();
        let request: serde_json::Value = serde_json::from_slice(&std::fs::read(run.join("request.json")).unwrap()).unwrap();
        assert_eq!(request["head"], "abc");
        assert_eq!(request["notes"], "- \"Café\"");
        assert!(request["confirmed_at"].as_u64().unwrap() > 0);

        std::fs::write(run.join("mode"), "run").unwrap();
        let name = run.file_name().unwrap().to_str().unwrap().to_owned();
        assert!(matches!(status(&runs_dir, &repo, Some(&name)).state, State::Running { .. }), "can't be dismissed");

        let lock = std::fs::File::create(repo.join("target").join("release.lock")).unwrap();
        assert_eq!(lock_owner(&repo), None);
        if cfg!(unix) {
            lock.try_lock().unwrap();
            std::fs::write(repo.join("target").join("release.owner"), "shortcut").unwrap();
            assert_eq!(status(&runs_dir, &repo, None).state, State::Elsewhere);
        }
        drop(lock);
        #[cfg(windows)]
        {
            // As the script holds it: shared with nobody.
            use std::os::windows::fs::OpenOptionsExt;
            let held = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(repo.join("target").join("release.lock")).unwrap();
            std::fs::write(repo.join("target").join("release.owner"), "shortcut").unwrap();
            assert_eq!(status(&runs_dir, &repo, None).state, State::Elsewhere);
            drop(held);
        }
        for _ in 0..KEEP_RUNS + 3 {
            let next = new_run(&runs_dir).unwrap();
            std::fs::write(next.join("mode"), "plan").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(runs(&runs_dir).len() <= KEEP_RUNS);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Started by `scripts/test_release.py` (BANADA_ADMIN_E2E=1), in its
    /// scratch repository: this code starts the real script and follows it.
    #[test]
    #[ignore]
    fn drives_the_real_script() {
        let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("run through test_release.py: no {name}"));
        let target = Target {
            repo: var("BANADA_RELEASE_REPO").into(),
            site: var("BANADA_RELEASE_SITE").into(),
            scratch_live: Some(var("BANADA_RELEASE_LIVE")),
        };
        let runs_dir = target.repo.parent().unwrap().join("admin-runs");
        let wait = |done: &dyn Fn(&State) -> bool| {
            let mut seen = Vec::new();
            for _ in 0..2400 {
                let now = status(&runs_dir, &target.repo, None);
                if done(&now.state) {
                    return (now.state, seen);
                }
                if let State::Running { step, .. } = now.state {
                    if seen.last() != Some(&step) {
                        seen.push(step);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            panic!("still waiting: {:?}", status(&runs_dir, &target.repo, None));
        };

        let dir = new_run(&runs_dir).unwrap();
        start(&target, Mode::Plan, &dir).unwrap();
        let (state, _) = wait(&|s| !matches!(s, State::Checking));
        let State::Ready(plan) = state else { panic!("no plan: {state:?} {}", tail(&dir)) };

        let dir = confirm(&runs_dir, &plan, &plan.versions[plan.picked].version, &plan.notes, Audience::Everyone).unwrap();
        start(&target, Mode::Run, &dir).unwrap();
        // Ready until the started script has said something.
        let (state, steps) = wait(&|s| !matches!(s, State::Running { .. } | State::Ready(_)));
        assert!(matches!(state, State::Done(_)), "{state:?} {}", tail(&dir));
        println!("steps seen: {steps:?}");
    }

    #[test]
    fn a_trial_run_says_so_on_its_command_line() {
        let mut target = Target { repo: "/r".into(), site: "/s".into(), scratch_live: None };
        let real = arguments(&target, Mode::Run, Path::new("/runs/1"));
        assert!(!real.iter().any(|a| a == "-Scratch" || a == "-Unattended"));
        target.scratch_live = Some("http://127.0.0.1:8790".into());
        assert!(arguments(&target, Mode::Run, Path::new("/runs/1")).iter().any(|a| a == "-Scratch"));
    }
}

//! What the Testing page runs: the checks a person can run on this PC's copy of
//! the code, one at a time, on a thread of its own. Each one is a plain command
//! (the same ones `TESTING.md` lists), its output kept in a log file.

use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use eframe::egui;

/// In the order "Run all" takes them: the quick to judge first, the one that
/// opens a window last.
pub const ALL: [Check; 5] = [Check::Tests, Check::Warnings, Check::Economy, Check::ReleaseScript, Check::Pictures];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// `git pull`, not a check: it goes through the same queue so that nothing
    /// changes under a running one.
    Update,
    Tests,
    Warnings,
    Economy,
    ReleaseScript,
    Pictures,
}

impl Check {
    pub fn title(self) -> &'static str {
        match self {
            Check::Update => "Get the newest code",
            Check::Tests => "Does the code still work?",
            Check::Warnings => "Is the code tidy?",
            Check::Economy => "Does the economy still add up?",
            Check::ReleaseScript => "Does releasing still work?",
            Check::Pictures => "Do the screens look right?",
        }
    }

    pub fn line(self) -> &'static str {
        match self {
            Check::Update => "",
            Check::Tests => "Every automatic test, including the pages that check for overlapping or cut-off words.",
            Check::Warnings => "The compiler's extra checks (clippy). It should find nothing.",
            Check::Economy => "Made-up friends play a year and a report opens. A few minutes.",
            Check::ReleaseScript => "Runs the release script on a scratch copy: nothing is built, signed or published.",
            Check::Pictures => {
                "Photographs Banada's pages at many window sizes, for you to look through. A Banada window \
                 opens and resizes itself: leave it be until it closes."
            }
        }
    }

    /// The name of its log file.
    fn file(self) -> &'static str {
        match self {
            Check::Update => "update",
            Check::Tests => "tests",
            Check::Warnings => "clippy",
            Check::Economy => "economy",
            Check::ReleaseScript => "release-script",
            Check::Pictures => "pictures",
        }
    }

    /// The page it leaves behind, if it leaves one.
    pub fn report(self, repo: &Path) -> Option<PathBuf> {
        match self {
            Check::Economy => Some(economy_folder(repo).join("report.html")),
            Check::Pictures => Some(repo.join("target").join("ui-test").join("sizes").join("index.html")),
            _ => None,
        }
    }

    fn needs_python(self) -> bool {
        matches!(self, Check::ReleaseScript | Check::Pictures)
    }
}

fn economy_folder(repo: &Path) -> PathBuf {
    repo.join("target").join("economy-report")
}

/// One command of a check.
#[derive(Debug, PartialEq, Eq)]
struct Step {
    program: String,
    args: Vec<String>,
    env: Vec<(&'static str, String)>,
    unset: Vec<&'static str>,
}

fn step(program: &str, args: &[&str]) -> Step {
    Step { program: program.into(), args: args.iter().map(|a| (*a).to_owned()).collect(), env: Vec::new(), unset: Vec::new() }
}

/// What `check` runs. `python` is how Python is started here.
fn command(check: Check, repo: &Path, python: &[String], all_sizes: bool) -> Step {
    let script = |name: &str, more: &[&str]| {
        let mut args: Vec<&str> = python.iter().skip(1).map(String::as_str).collect();
        args.push(name);
        args.extend(more);
        let mut s = step(python.first().map_or("python", String::as_str), &args);
        s.env.push(("PYTHONUTF8", "1".into()));
        s.env.push(("PYTHONUNBUFFERED", "1".into()));
        s
    };
    // As on GitHub: no test may reach the real site.
    let offline = ("BANADA_SERVER_URL", "http://127.0.0.1:9".to_owned());
    match check {
        Check::Update => step("git", &["pull", "--ff-only"]),
        Check::Tests => {
            let mut s = step("cargo", &["test", "--workspace", "--locked", "--no-fail-fast", "-j", "2"]);
            s.env.push(offline);
            s
        }
        Check::Warnings => {
            let mut s = step("cargo", &["clippy", "--workspace", "--all-targets", "--locked", "-j", "2", "--", "-D", "warnings"]);
            s.env.push(offline);
            s
        }
        Check::Economy => {
            let mut s = step("cargo", &["economy"]);
            s.env.push(offline);
            s.env.push(("BANADA_SIM_OUT", economy_folder(repo).display().to_string()));
            s
        }
        Check::ReleaseScript => {
            let mut s = script("scripts/test_release.py", &[]);
            s.env.push(("PWSH", if cfg!(windows) { "powershell" } else { "pwsh" }.into()));
            s
        }
        Check::Pictures => {
            let mut s = script("scripts/ui_sizes.py", if all_sizes { &[] } else { &["--quick"] });
            // The script points its test copy at this PC itself.
            s.unset.push("BANADA_SERVER_URL");
            s
        }
    }
}

/// The first of these that says it is a Python 3. (Windows has a `python` that
/// only opens the Store: it fails this.)
fn find_python() -> Option<Vec<String>> {
    let tries: [&[&str]; 3] = [&["py", "-3"], &["python"], &["python3"]];
    tries.iter().find_map(|words| {
        let mut command = quiet(words[0]);
        let out = command.args(&words[1..]).arg("--version").output().ok()?;
        (out.status.success() && out.stdout.starts_with(b"Python 3")).then(|| words.iter().map(|w| (*w).to_owned()).collect())
    })
}

/// A program started without a console window of its own.
fn quiet(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// The build folder: the one the environment names, else the shared cache on
/// the owner's PC when there is one (never a new folder), else cargo's own.
fn build_folder() -> Option<PathBuf> {
    if let Some(set) = std::env::var_os("CARGO_TARGET_DIR") {
        return Some(set.into());
    }
    dirs::data_local_dir().map(|d| d.join("banada-build-cache")).filter(|d| d.is_dir())
}

/// End a command and everything it started.
fn end(child: &mut Child) {
    let id = child.id().to_string();
    let _ = if cfg!(windows) {
        quiet("taskkill").args(["/PID", &id, "/T", "/F"]).output()
    } else {
        // It leads a group of its own (see `start`).
        quiet("kill").args(["-KILL", "--", &format!("-{id}")]).output()
    };
    let _ = child.kill();
    let _ = child.wait();
}

fn start(step: &Step, repo: &Path, log: &Path) -> Result<Child, String> {
    let out = File::create(log).map_err(|e| format!("Couldn't write {}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| format!("Couldn't write {}: {e}", log.display()))?;
    let mut command = quiet(&step.program);
    command.args(&step.args).current_dir(repo).stdin(Stdio::null()).stdout(out).stderr(err).env("GIT_TERMINAL_PROMPT", "0");
    if let Some(folder) = build_folder() {
        command.env("CARGO_TARGET_DIR", folder);
    }
    for name in &step.unset {
        command.env_remove(name);
    }
    command.envs(step.env.iter().map(|(k, v)| (k, v)));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("{} isn't installed on this PC.", step.program),
        _ => format!("Couldn't start {}: {e}", step.program),
    })
}

/// The last 200 KB of a log.
fn tail(log: &Path) -> String {
    let Ok(mut file) = File::open(log) else { return String::new() };
    let long = file.metadata().map_or(0, |m| m.len());
    let _ = file.seek(SeekFrom::Start(long.saturating_sub(200_000)));
    let mut bytes = Vec::new();
    let _ = file.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What to show of a failed run: the lines that name what broke, or else how it
/// ended.
pub fn what_broke(log: &str) -> Vec<String> {
    const SHOWN: usize = 12;
    let names_it = |line: &&str| {
        let line = line.trim_start();
        ["error:", "error[", "warning:", "ui_test:", "FAIL:", "ERROR:", "fatal:", "---- "].iter().any(|start| line.starts_with(start))
            || line.contains("... FAILED")
            || line.contains("panicked at")
    };
    let named: Vec<&str> = log.lines().filter(names_it).collect();
    let lines = if named.is_empty() {
        let all: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
        all[all.len().saturating_sub(SHOWN)..].to_vec()
    } else {
        // The first ones: what follows usually follows from them.
        named.into_iter().take(SHOWN).collect()
    };
    lines.into_iter().map(|l| l.chars().take(220).collect()).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed(Vec<String>),
    Stopped,
}

#[derive(Debug, Clone)]
pub struct Done {
    pub outcome: Outcome,
    pub took: Duration,
}

#[derive(Default)]
pub struct State {
    pub running: Option<(Check, Instant)>,
    pub queue: VecDeque<Check>,
    pub done: Vec<(Check, Done)>,
    /// What this PC's copy of the code is: branch, commit and its words.
    pub copy: Option<String>,
    /// A thread is taking from the queue.
    working: bool,
    stop: bool,
}

impl State {
    pub fn done(&self, check: Check) -> Option<&Done> {
        self.done.iter().find(|(c, _)| *c == check).map(|(_, d)| d)
    }
}

#[derive(Default)]
pub struct Runner {
    state: Arc<Mutex<State>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl Runner {
    pub fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    pub fn log(logs: &Path, check: Check) -> PathBuf {
        logs.join(format!("{}.log", check.file()))
    }

    /// Read what this copy of the code is, on a thread.
    pub fn look(&self, repo: &Path, egui: &egui::Context) {
        let (state, repo, egui) = (self.state.clone(), repo.to_owned(), egui.clone());
        std::thread::spawn(move || {
            lock(&state).copy = Some(copy_words(&repo));
            egui.request_repaint();
        });
    }

    /// Put `checks` in the queue; one already there or running is left alone.
    pub fn run(&mut self, checks: &[Check], repo: &Path, logs: &Path, all_sizes: bool, egui: &egui::Context) {
        {
            let mut s = lock(&self.state);
            for check in checks {
                if s.running.is_some_and(|(c, _)| c == *check) || s.queue.contains(check) {
                    continue;
                }
                s.done.retain(|(c, _)| c != check);
                s.queue.push_back(*check);
            }
            if s.working {
                return;
            }
            s.working = true;
            s.stop = false;
        }
        let (state, repo, logs, egui) = (self.state.clone(), repo.to_owned(), logs.to_owned(), egui.clone());
        self.thread = Some(std::thread::spawn(move || work(&state, &repo, &logs, all_sizes, &egui)));
    }

    /// End what runs and forget what waits.
    pub fn stop(&self) {
        let mut s = lock(&self.state);
        s.queue.clear();
        s.stop = s.working;
    }
}

/// Admin closing ends what it started.
impl Drop for Runner {
    fn drop(&mut self) {
        self.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn work(state: &Mutex<State>, repo: &Path, logs: &Path, all_sizes: bool, egui: &egui::Context) {
    let _ = std::fs::create_dir_all(logs);
    loop {
        let check = {
            let mut s = lock(state);
            s.stop = false;
            let Some(check) = s.queue.pop_front() else {
                s.working = false;
                return;
            };
            s.running = Some((check, Instant::now()));
            check
        };
        egui.request_repaint();
        let began = Instant::now();
        let outcome = one(state, check, repo, logs, all_sizes);
        if check == Check::Update {
            lock(state).copy = Some(copy_words(repo));
        }
        {
            let mut s = lock(state);
            s.running = None;
            s.done.push((check, Done { outcome, took: began.elapsed() }));
        }
        egui.request_repaint();
    }
}

fn one(state: &Mutex<State>, check: Check, repo: &Path, logs: &Path, all_sizes: bool) -> Outcome {
    let python = if check.needs_python() {
        match find_python() {
            Some(python) => python,
            None => return Outcome::Failed(vec!["Python 3 isn't installed on this PC. Get it from python.org, then run this again.".into()]),
        }
    } else {
        Vec::new()
    };
    let step = command(check, repo, &python, all_sizes);
    let log = Runner::log(logs, check);
    let mut child = match start(&step, repo, &log) {
        Ok(child) => child,
        Err(why) => return Outcome::Failed(vec![why]),
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Outcome::Passed,
            Ok(Some(_)) => return Outcome::Failed(what_broke(&tail(&log))),
            Ok(None) => {}
            Err(e) => return Outcome::Failed(vec![format!("Lost track of it: {e}")]),
        }
        if lock(state).stop {
            end(&mut child);
            // The pictures' Banada runs apart from the script that opened it.
            if check == Check::Pictures {
                let mut args: Vec<&str> = python.iter().skip(1).map(String::as_str).collect();
                args.extend(["scripts/ui_test.py", "stop"]);
                let mut tidy = quiet(&python[0]);
                if let Some(folder) = build_folder() {
                    tidy.env("CARGO_TARGET_DIR", folder);
                }
                let _ = tidy.args(args).current_dir(repo).output();
            }
            return Outcome::Stopped;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// "main at 1a2b3c4: what that commit says".
fn copy_words(repo: &Path) -> String {
    let git = |args: &[&str]| {
        let out = quiet("git").args(args).current_dir(repo).output().ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    match (git(&["rev-parse", "--abbrev-ref", "HEAD"]), git(&["log", "-1", "--format=%h: %s"])) {
        (Some(branch), Some(commit)) => {
            let commit: String = commit.chars().take(90).collect();
            format!("{branch} at {commit}")
        }
        _ => "unknown (git didn't answer)".into(),
    }
}

/// "45 s", "3 min 5 s".
pub fn time_words(took: Duration) -> String {
    let s = took.as_secs();
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min {} s", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn python() -> Vec<String> {
        vec!["py".into(), "-3".into()]
    }

    #[test]
    fn no_check_reaches_the_real_site() {
        for check in [Check::Tests, Check::Warnings, Check::Economy] {
            let step = command(check, Path::new("repo"), &[], false);
            assert!(step.env.contains(&("BANADA_SERVER_URL", "http://127.0.0.1:9".to_owned())), "{check:?}");
        }
        let pictures = command(Check::Pictures, Path::new("repo"), &python(), false);
        assert_eq!(pictures.unset, ["BANADA_SERVER_URL"]);
    }

    #[test]
    fn scripts_go_through_the_python_found() {
        let quick = command(Check::Pictures, Path::new("repo"), &python(), false);
        assert_eq!(quick.program, "py");
        assert_eq!(quick.args, ["-3", "scripts/ui_sizes.py", "--quick"]);
        assert_eq!(command(Check::Pictures, Path::new("repo"), &python(), true).args, ["-3", "scripts/ui_sizes.py"]);
    }

    #[test]
    fn a_failure_shows_what_broke() {
        let log = "Compiling x\ntest a::b ... ok\ntest a::c ... FAILED\n\n---- a::c stdout ----\nthread 'a::c' panicked at src/a.rs:3\n";
        assert_eq!(what_broke(log), ["test a::c ... FAILED", "---- a::c stdout ----", "thread 'a::c' panicked at src/a.rs:3"]);
        assert_eq!(what_broke("one\n\ntwo\n"), ["one", "two"]);
    }

    #[test]
    fn times_read_as_words() {
        assert_eq!(time_words(Duration::from_secs(45)), "45 s");
        assert_eq!(time_words(Duration::from_secs(185)), "3 min 5 s");
    }
}

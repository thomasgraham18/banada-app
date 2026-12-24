//! Running chosen things through WinUtil: writes a request, starts
//! `runner.ps1` as administrator (Windows asks the person), and follows its
//! progress file until it ends.
//!
//! The elevated side trusts nothing on disk: the small command it starts
//! with carries the SHA-256 of the runner and of the request, and the
//! request carries WinUtil's. A file swapped in between is refused.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use banada_core::winutil::Saved;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::services::tasks::{Ended, Reporter};

const RUNNER: &str = include_str!("runner.ps1");
/// WinUtil's restore point tweak; always run before anything else.
pub const RESTORE_POINT: &str = "WPFTweaksRestorePoint";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Tweaks,
    Undo,
    TogglesOn,
    Features,
    Install,
    Uninstall,
    RemoveBuiltIn,
    Dns,
    Choice,
    Button,
    #[cfg(test)]
    #[cfg_attr(not(windows), allow(dead_code))] // only the Windows-only tests ask for it
    Selftest,
}

/// One call into WinUtil.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub kind: StepKind,
    pub keys: Vec<String>,
    pub value: String,
    /// For the progress line, e.g. "Installing apps".
    #[serde(skip)]
    pub label: String,
}

impl Step {
    pub fn new(kind: StepKind, keys: Vec<String>, label: &str) -> Step {
        Step {
            kind,
            keys,
            value: String::new(),
            label: label.to_owned(),
        }
    }

    pub fn with_value(mut self, value: &str) -> Step {
        value.clone_into(&mut self.value);
        self
    }
}

#[derive(Serialize)]
struct Request<'a> {
    script: &'a Path,
    sha256: String,
    out: &'a Path,
    log: &'a Path,
    stop: &'a Path,
    steps: &'a [Step],
}

/// One line of the progress file.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Line {
    step: usize,
    status: String,
    percent: Option<i32>,
    ended: bool,
    errors: Vec<String>,
    done: bool,
    stopped: bool,
    failed: Option<String>,
}

/// What the progress file says so far.
#[derive(Default, Debug, PartialEq)]
struct Progress {
    step: usize,
    status: String,
    percent: i32,
    /// "Installing apps: ..." for each error.
    errors: Vec<String>,
    finished_steps: usize,
    done: bool,
    stopped: bool,
    failed: Option<String>,
}

/// Read the progress file's text. A last line still being written is left
/// for the next look.
fn read_progress(text: &str, steps: &[Step]) -> Progress {
    let mut p = Progress::default();
    let whole = text.rfind('\n').map_or("", |end| &text[..end]);
    for line in whole.lines() {
        let Ok(l) = serde_json::from_str::<Line>(line) else {
            continue;
        };
        if l.done {
            p.done = true;
            p.stopped = l.stopped;
            p.failed = l.failed;
        } else if l.ended {
            p.finished_steps += 1;
            p.percent = 100;
            let label = steps.get(l.step).map_or("", |s| s.label.as_str());
            p.errors
                .extend(l.errors.iter().map(|e| format!("{label}: {e}")));
        } else {
            if l.step != p.step {
                p.percent = 0;
            }
            p.step = l.step;
            p.status = l.status;
            if let Some(percent) = l.percent.filter(|p| (0..=100).contains(p)) {
                p.percent = percent;
            }
        }
    }
    p
}

fn hex(bytes: &[u8]) -> String {
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A PowerShell single-quoted string.
fn quoted(path: &Path) -> String {
    // PowerShell takes the curly quotes for `'` too.
    let mut out = String::from("'");
    for c in path.display().to_string().chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

/// The files of one run, and the command that starts it.
struct Prepared {
    out: PathBuf,
    stop: PathBuf,
    log: PathBuf,
    arguments: String,
}

fn prepare(saved: &Saved, steps: &[Step], dir: &Path) -> std::io::Result<Prepared> {
    fs::create_dir_all(dir)?;
    let (out, stop, log) = (
        dir.join("progress.jsonl"),
        dir.join("stop"),
        dir.join("winutil.log"),
    );
    let request = Request {
        script: &saved.path,
        sha256: saved.sha256.to_hex(),
        out: &out,
        log: &log,
        stop: &stop,
        steps,
    };
    let request = serde_json::to_vec(&request)?;
    let (runner_path, request_path) = (dir.join("runner.ps1"), dir.join("request.json"));
    fs::write(&runner_path, RUNNER)?;
    fs::write(&request_path, &request)?;
    let bootstrap = format!(
        "$ErrorActionPreference='Stop';\
         function Read-Checked($p,$h){{$b=[IO.File]::ReadAllBytes($p);\
         $s=([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($b)) -replace '-','').ToLowerInvariant();\
         if($s -ne $h){{exit 3}};[Text.Encoding]::UTF8.GetString($b)}};\
         $run=Read-Checked {} '{}';\
         $BanadaRequest=Read-Checked {} '{}'|ConvertFrom-Json;\
         . ([scriptblock]::Create($run))",
        quoted(&runner_path),
        hex(RUNNER.as_bytes()),
        quoted(&request_path),
        hex(&request),
    );
    let utf16: Vec<u8> = bootstrap
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let arguments = format!("-NoProfile -ExecutionPolicy Bypass -EncodedCommand {encoded}");
    Ok(Prepared {
        out,
        stop,
        log,
        arguments,
    })
}

/// Do `steps`, reporting to `r`. Blocks until WinUtil is finished.
pub fn run(saved: &Saved, steps: &[Step], dir: &Path, r: &Reporter) -> Ended {
    // Its changes are to the real Windows: never from a test run.
    if cfg!(all(feature = "ui-testing", not(test))) {
        return Ended::Failed("Not in a UI-testing build.".into());
    }
    let prepared = match prepare(saved, steps, dir) {
        Ok(p) => p,
        Err(e) => {
            crate::services::log::error(format!("winutil: preparing: {e}"));
            return Ended::Failed(
                "Couldn't write the files WinUtil needs. Is the disk full?".into(),
            );
        }
    };
    r.progress(None, "Waiting for Windows to ask for permission…");
    let process = match elevated::start(&prepared.arguments) {
        Ok(p) => p,
        Err(elevated::Refused::ByPerson) => {
            return Ended::Cancelled(
                "Windows wasn't given permission, so nothing was changed.".into(),
            )
        }
        Err(elevated::Refused::ByWindows(code)) => {
            crate::services::log::error(format!(
                "winutil: couldn't start PowerShell (error {code})"
            ));
            return Ended::Failed("Windows couldn't start WinUtil, so nothing was changed.".into());
        }
    };
    r.progress(None, "Starting WinUtil…");
    follow(steps, &prepared, r, || process.running())
}

/// Watch the progress file until it says done or the process is gone.
fn follow(steps: &[Step], files: &Prepared, r: &Reporter, running: impl Fn() -> bool) -> Ended {
    let mut shown = (usize::MAX, String::new(), -1);
    let mut stop_sent = false;
    loop {
        // Asked before reading, so nothing written just before the end is missed.
        let alive = running();
        let text = fs::read(&files.out)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let p = read_progress(&text, steps);
        if p.done || !alive {
            return ending(&p, steps.len(), &files.log);
        }
        if r.is_cancelled() && !stop_sent {
            stop_sent = fs::write(&files.stop, b"").is_ok();
        }
        let now = (p.step, p.status.clone(), p.percent);
        if now != shown && !text.is_empty() {
            let label = steps.get(p.step).map_or("", |s| s.label.as_str());
            let status = if p.status.is_empty() {
                format!("{label}…")
            } else {
                format!("{label}: {}", p.status)
            };
            let fraction = (p.step as f32 + p.percent as f32 / 100.0) / steps.len().max(1) as f32;
            r.progress(Some(fraction.min(1.0)), status);
            shown = now;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn ending(p: &Progress, steps: usize, log: &Path) -> Ended {
    for e in &p.errors {
        crate::services::log::error(format!("winutil: {e}"));
    }
    let see = format!("WinUtil's log: {}", log.display());
    if let Some(why) = &p.failed {
        return Ended::Failed(format!(
            "WinUtil couldn't run: {why} Nothing more was changed."
        ));
    }
    if p.stopped {
        return Ended::Cancelled(format!("Stopped. What was already done stays done. {see}"));
    }
    if !p.done {
        return Ended::Failed(format!(
            "WinUtil ended before it was finished ({} of {steps} parts done). {see}",
            p.finished_steps
        ));
    }
    match p.errors.as_slice() {
        [] => Ended::Finished("All done. Some changes only show after you restart the PC.".into()),
        [one] => Ended::Failed(format!("Finished, but one thing went wrong. {one}. {see}")),
        [first, rest @ ..] => Ended::Failed(format!(
            "Finished, but {} things went wrong. The first: {first}. {see}",
            rest.len() + 1
        )),
    }
}

#[cfg(windows)]
mod elevated {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED, HANDLE, WAIT_TIMEOUT},
        System::Threading::WaitForSingleObject,
        UI::{
            Shell::{
                ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            },
            WindowsAndMessaging::SW_HIDE,
        },
    };

    pub enum Refused {
        ByPerson,
        ByWindows(u32),
    }

    pub struct Process(HANDLE);

    impl Process {
        pub fn running(&self) -> bool {
            // SAFETY: the handle is ours until drop.
            unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: closed exactly once.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Start Windows PowerShell as administrator, without a window. Windows
    /// shows its own permission question first.
    pub fn start(arguments: &str) -> Result<Process, Refused> {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        // The full path: never a powershell.exe from somewhere else.
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let file = wide(&format!(
            r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe"
        ));
        let (verb, arguments) = (wide("runas"), wide(arguments));
        // SAFETY: a plain struct for which all zeroes is valid.
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.hwnd = null_mut();
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = arguments.as_ptr();
        info.lpDirectory = null();
        info.nShow = SW_HIDE;
        // SAFETY: every pointer above outlives the call.
        unsafe {
            if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
                return Err(match GetLastError() {
                    ERROR_CANCELLED => Refused::ByPerson,
                    code => Refused::ByWindows(code),
                });
            }
        }
        Ok(Process(info.hProcess))
    }
}

#[cfg(not(windows))]
mod elevated {
    #[allow(dead_code)]
    pub enum Refused {
        ByPerson,
        ByWindows(u32),
    }
    pub struct Process;
    impl Process {
        pub fn running(&self) -> bool {
            false
        }
    }
    pub fn start(_arguments: &str) -> Result<Process, Refused> {
        Err(Refused::ByWindows(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps() -> Vec<Step> {
        vec![
            Step::new(StepKind::Tweaks, vec!["A".into()], "Tweaks"),
            Step::new(StepKind::Install, vec!["B".into()], "Apps"),
        ]
    }

    #[test]
    fn progress_is_read_line_by_line() {
        let text = "{\"step\":0,\"status\":\"One\",\"percent\":40}\n\
                    {\"step\":0,\"ended\":true,\"errors\":[\"no luck\"],\"warnings\":0}\n\
                    {\"step\":1,\"status\":\"Two\",\"percent\":-1}\n{\"step\":1,\"sta";
        let p = read_progress(text, &steps());
        assert_eq!(
            (p.step, p.status.as_str(), p.percent, p.finished_steps),
            (1, "Two", 0, 1)
        );
        assert_eq!(p.errors, ["Tweaks: no luck"]);
        assert!(!p.done);
    }

    #[test]
    fn the_ending_says_what_really_happened() {
        let log = Path::new("x.log");
        let done = Progress {
            done: true,
            ..Default::default()
        };
        assert!(matches!(ending(&done, 2, log), Ended::Finished(_)));
        let errors = Progress {
            done: true,
            errors: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        assert!(matches!(ending(&errors, 2, log), Ended::Failed(m) if m.contains("2 things")));
        // The process went away without saying done.
        assert!(
            matches!(ending(&Progress::default(), 2, log), Ended::Failed(m) if m.contains("0 of 2"))
        );
        let stopped = Progress {
            done: true,
            stopped: true,
            ..Default::default()
        };
        assert!(matches!(ending(&stopped, 2, log), Ended::Cancelled(_)));
    }

    #[test]
    fn quotes_in_a_path_stay_text() {
        assert_eq!(
            quoted(Path::new("C:\\it's\\\u{2019}x")),
            "'C:\\it''s\\\u{2019}\u{2019}x'"
        );
    }

    /// The runner against the real checked release, not as administrator and
    /// with a step that changes nothing. Needs the internet:
    /// `cargo test -p client the_runner -- --ignored`.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn the_runner_works_with_the_checked_release() {
        use banada_core::winutil;
        let dir = std::env::temp_dir().join(format!("banada it's a test {}", std::process::id()));
        let release = winutil::checked();
        let mut saved = winutil::download(
            &release,
            &dir,
            &std::sync::atomic::AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        let test = [Step::new(StepKind::Selftest, vec![], "Test")];
        let go = |saved: &Saved, name: &str| {
            let p = prepare(saved, &test, &dir.join(name)).unwrap();
            let status = std::process::Command::new("powershell.exe")
                .args(p.arguments.split(' '))
                .output()
                .unwrap();
            let text = fs::read_to_string(&p.out).unwrap_or_default();
            println!(
                "{name}: {:?}\n{text}{}",
                status.status,
                String::from_utf8_lossy(&status.stderr)
            );
            read_progress(&text, &test)
        };
        let p = go(&saved, "good");
        assert!(
            p.done && p.failed.is_none() && p.errors.is_empty() && p.finished_steps == 1,
            "{p:?}"
        );
        // Changed after it was checked: refused before anything runs.
        fs::write(&saved.path, "Write-Host hi").unwrap();
        saved.version.push('x');
        assert!(go(&saved, "changed").failed.is_some());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// What a line of PowerShell prints.
    #[cfg(windows)]
    fn powershell(script: &str) -> String {
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", script])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// Real tweaks, installs and fixes, checked in Windows afterwards. This
    /// changes the PC it runs on, so it refuses to run anywhere but on a
    /// throwaway GitHub machine (`.github/workflows/winutil.yml`) or in
    /// Windows Sandbox.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn real_changes_on_a_throwaway_pc() {
        use crate::services::tasks::Tasks;
        use banada_core::winutil;
        use std::{sync::Arc, time::Instant};
        let is = |name: &str, value: &str| std::env::var(name).as_deref() == Ok(value);
        let github = is("GITHUB_ACTIONS", "true") && is("RUNNER_ENVIRONMENT", "github-hosted");
        // The one user Windows Sandbox has.
        let sandbox = is("USERNAME", "WDAGUtilityAccount");
        if !github && !sandbox {
            println!("skipped: this is not a throwaway PC");
            return;
        }
        let dir = std::env::temp_dir().join("banada-real");
        let release = winutil::checked();
        let saved = winutil::download(
            &release,
            &dir,
            &std::sync::atomic::AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        let mut problems = Vec::new();
        let mut go =
            |name: &str, steps: Vec<Step>, stop_after: Option<u64>, check: &str, want: &str| {
                let started = Instant::now();
                let (files, saved) = (dir.join("runs").join(name.replace(' ', "-")), saved.clone());
                let mut tasks = Tasks::new(Arc::new(|| {}));
                let id = tasks.spawn("WinUtil", move |r| run(&saved, &steps, &files, r));
                let ended = loop {
                    if let Some((_, ended)) = tasks.poll().pop() {
                        break ended;
                    }
                    if stop_after.is_some_and(|s| started.elapsed().as_secs() >= s) {
                        tasks.cancel(id);
                    }
                    std::thread::sleep(Duration::from_millis(100));
                };
                let found = if check.is_empty() {
                    String::new()
                } else {
                    powershell(check)
                };
                let ok = found == want
                    && match ended {
                        Ended::Finished(_) => stop_after.is_none(),
                        Ended::Cancelled(_) => stop_after.is_some(),
                        Ended::Failed(_) => false,
                    };
                println!(
                    "{} {name} ({} s): {ended:?}; found {found:?}, wanted {want:?}",
                    if ok { "PASS" } else { "FAIL" },
                    started.elapsed().as_secs()
                );
                if !ok {
                    problems.push(name.to_owned());
                }
            };
        let one = |kind, key: &str| vec![Step::new(kind, vec![key.to_owned()], "Test")];
        let app = saved
            .lists
            .apps
            .iter()
            .find(|a| a.name == "WinDirStat")
            .unwrap()
            .key
            .clone();
        let built_in = saved
            .lists
            .built_in
            .iter()
            .find(|b| b.name == "Get Help")
            .unwrap()
            .key
            .clone();
        let activity = "(Get-ItemProperty 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\System' -EA 0).PublishUserActivities";
        let hidden = "(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced' -EA 0).Hidden";
        let overlay =
            "(Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\Dwm' -EA 0).OverlayTestMode";
        let dns = "[string]((Get-DnsClientServerAddress -AddressFamily IPv4).ServerAddresses -contains '8.8.8.8')";
        let windirstat = "[string][bool](winget list --id WinDirStat.WinDirStat -e --accept-source-agreements | Select-String WinDirStat.WinDirStat)";

        use StepKind::*;
        // Windows Server has no restore points.
        if powershell("(Get-CimInstance Win32_OperatingSystem).ProductType") == "1" {
            go(
                "restore point",
                one(Tweaks, RESTORE_POINT),
                None,
                "[string](@(Get-ComputerRestorePoint).Count -gt 0)",
                "True",
            );
        }
        go(
            "tweak",
            vec![Step::new(
                Tweaks,
                vec![
                    "WPFTweaksActivity".into(),
                    "WPFTweaksDeliveryOptimization".into(),
                ],
                "Test",
            )],
            None,
            activity,
            "0",
        );
        go(
            "tweak undo",
            vec![Step::new(
                Undo,
                vec![
                    "WPFTweaksActivity".into(),
                    "WPFTweaksDeliveryOptimization".into(),
                ],
                "Test",
            )],
            None,
            activity,
            "",
        );
        go(
            "preference on",
            one(TogglesOn, "WPFToggleHiddenFiles"),
            None,
            hidden,
            "1",
        );
        go(
            "preference off",
            one(Undo, "WPFToggleHiddenFiles"),
            None,
            hidden,
            "0",
        );
        go(
            "choice",
            vec![one(Choice, "WPFMultiplaneOverlay")
                .remove(0)
                .with_value("Fully Disabled")],
            None,
            overlay,
            "5",
        );
        go(
            "choice back",
            vec![one(Choice, "WPFMultiplaneOverlay")
                .remove(0)
                .with_value("Enabled")],
            None,
            overlay,
            "",
        );
        go(
            "feature",
            one(Features, "WPFFeatureRegBackup"),
            None,
            "[string][bool](Get-ScheduledTask -TaskName AutoRegBackup -EA 0)",
            "True",
        );
        go(
            "fix",
            one(Button, "WPFFixesNTPPool"),
            None,
            "[string]((w32tm /query /configuration) -match 'pool.ntp.org').Count",
            "1",
        );
        go("updates security", one(Button, "WPFUpdatessecurity"), None, "[string](Get-ItemProperty 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsUpdate' -EA 0).DeferFeatureUpdatesPeriodInDays", "365");
        go(
            "updates default",
            one(Button, "WPFUpdatesdefault"),
            None,
            "",
            "",
        );
        // GitHub's Windows 11 machine comes without winget, and WinUtil can't
        // add it there. In the Sandbox it has to.
        if sandbox || powershell("[string][bool](Get-Command winget -EA 0)") == "True" {
            go("install", one(Install, &app), None, windirstat, "True");
            go("uninstall", one(Uninstall, &app), None, windirstat, "False");
        } else {
            println!("SKIP install and uninstall: no winget here");
        }
        go(
            "built-in app",
            one(RemoveBuiltIn, &built_in),
            None,
            "[string]@(Get-AppxPackage -AllUsers Microsoft.GetHelp).Count",
            "0",
        );
        go(
            "dns",
            vec![one(Dns, "WPFchangedns").remove(0).with_value("Google")],
            None,
            dns,
            "True",
        );
        go(
            "dns back",
            vec![one(Dns, "WPFchangedns").remove(0).with_value("DHCP")],
            None,
            dns,
            "False",
        );
        go(
            "stop",
            vec![
                one(Install, &app).remove(0),
                one(Tweaks, "WPFTweaksActivity").remove(0),
            ],
            Some(2),
            activity,
            "",
        );
        assert!(problems.is_empty(), "went wrong: {problems:?}");
    }
}

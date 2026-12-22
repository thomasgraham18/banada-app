//! "Banada Admin X is ready": the admin tool's own update notice.
//!
//! The admin tool is never published (it is the owner's alone), so it has no
//! download to fetch. Its updates come from the same release as the app: the
//! version the site offers friends (`site\app\latest.json`, what the
//! background server serves) says a release happened, and `release.ps1`
//! rebuilt the admin tool beside it (`<repo>\target\release`, with a copy and
//! an installer in `target\admin-gui\<version>\`). When the site's version is
//! newer than this tool, the banner offers to restart into that build. An
//! installed copy (`%LOCALAPPDATA%\Programs\Banada Admin`, found through its
//! `repo.txt`) updates by running that installer silently, which starts the
//! new version when it's done.
//!
//! The look-up runs on its own thread once a minute: it reads one small file
//! and asks the candidate exe for its version (`--version`).

use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use banada_admin::health;

/// This tool's version.
pub const MINE: &str = env!("CARGO_PKG_VERSION");

/// What the look-up found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The site offers `version`, newer than this tool, and `exe` is an
    /// admin build of that version (or newer).
    Ready { version: String, exe: PathBuf },
    /// The site offers `version`, but no admin build of it was found.
    NoBuild { version: String },
}

/// Shared between the look-up thread and the UI.
#[derive(Default)]
pub struct SelfUpdate {
    found: Arc<Mutex<Option<Found>>>,
    site: Arc<Mutex<Option<PathBuf>>>,
    started: bool,
    again: Arc<AtomicBool>,
    /// "Later" was pressed for this version.
    dismissed: Option<String>,
}

impl SelfUpdate {
    /// Start the look-up thread (once) and tell it which site to read.
    pub fn watch(&mut self, site: Option<PathBuf>, egui: &eframe::egui::Context) {
        *self.site.lock().unwrap_or_else(|e| e.into_inner()) = site;
        if self.started {
            return;
        }
        self.started = true;
        let (found, site, again, egui) = (self.found.clone(), self.site.clone(), self.again.clone(), egui.clone());
        std::thread::spawn(move || loop {
            let at = site.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let now = at.as_deref().and_then(look);
            let mut slot = found.lock().unwrap_or_else(|e| e.into_inner());
            if *slot != now {
                *slot = now;
                egui.request_repaint();
            }
            drop(slot);
            for _ in 0..600 {
                if again.swap(false, Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }

    /// Look now rather than at the next minute (a release just ended).
    pub fn look_again(&self) {
        self.again.store(true, Ordering::Relaxed);
    }

    /// What to show, unless "Later" was pressed for it.
    pub fn found(&self) -> Option<Found> {
        let found = self.found.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        let version = match &found {
            Found::Ready { version, .. } | Found::NoBuild { version } => version,
        };
        (self.dismissed.as_deref() != Some(version.as_str())).then_some(found)
    }

    pub fn dismiss(&mut self, version: &str) {
        self.dismissed = Some(version.to_owned());
    }
}

/// Is there a newer release, and an admin build to restart into?
fn look(site: &Path) -> Option<Found> {
    look_from(site, std::env::current_exe().ok())
}

/// [`look`] for a tool running from `here`.
fn look_from(site: &Path, here: Option<PathBuf>) -> Option<Found> {
    // A private release counts: this tool is the owner's.
    let latest = banada_admin::private::pending(site).map(|v| v.to_string()).or_else(|| health::latest_released(site))?;
    if !health::is_behind(MINE, &latest) {
        return None;
    }
    let exe = match here.as_deref().filter(|exe| health::is_installed_copy(exe)) {
        // An installed copy updates only through the installer of that version.
        Some(installed) => health::repo_for_exe(installed)
            .map(|repo| health::admin_installer(&repo, &latest))
            .filter(|setup| setup.is_file()),
        None => candidates(here.as_deref(), &latest)
            .into_iter()
            .filter(|exe| exe.is_file() && !same_file(here.as_deref(), exe))
            .find(|exe| exe_version(exe).is_some_and(|v| !health::is_behind(&v, &latest))),
    };
    Some(match exe {
        Some(exe) => Found::Ready { version: latest, exe },
        None => Found::NoBuild { version: latest },
    })
}

/// Where a newer build may be: the usual exe beside this one (release.ps1
/// renames a running copy to `banada-admin-gui.old.exe` and builds the new
/// one in its place), then the repository's `target\release` and its kept
/// copy for that version.
fn candidates(here: Option<&Path>, version: &str) -> Vec<PathBuf> {
    const NAME: &str = "banada-admin-gui.exe";
    let mut out = Vec::new();
    if let Some(dir) = here.and_then(Path::parent) {
        out.push(dir.join(NAME));
    }
    if let Some(root) = here.and_then(health::find_repo) {
        out.push(root.join("target").join("release").join(NAME));
        out.push(root.join("target").join("admin-gui").join(version).join(NAME));
    }
    out.dedup();
    out
}

fn same_file(a: Option<&Path>, b: &Path) -> bool {
    let canon = |p: &Path| std::fs::canonicalize(p).ok();
    a.is_some_and(|a| canon(a).is_some() && canon(a) == canon(b))
}

/// Ask an admin exe its version (`banada-admin-gui.exe --version` prints
/// "banada-admin-gui 0.9.0" and quits without opening a window).
fn exe_version(exe: &Path) -> Option<String> {
    let mut command = Command::new(exe);
    command.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    // An admin build from before 0.8.1 doesn't know --version and would
    // open a window (hidden here) and never quit: give it 5 s, then stop it.
    command.stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null());
    let mut child = command.spawn().ok()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    version_from(&text)
}

/// "banada-admin-gui 0.9.0" -> "0.9.0".
fn version_from(text: &str) -> Option<String> {
    let rest = text.trim().strip_prefix("banada-admin-gui ")?;
    let v = rest.split_whitespace().next()?;
    v.chars().next().is_some_and(|c| c.is_ascii_digit()).then(|| v.to_owned())
}

/// Is `exe` an admin installer (`banada-admin-<v>-setup.exe`) rather than
/// the tool itself?
pub fn is_installer(exe: &Path) -> bool {
    exe.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("banada-admin-") && n.ends_with("-setup.exe"))
}

/// Start `exe` with this tool's arguments and environment (a scratch config
/// stays a scratch config), or run the installer silently: it waits for this
/// window to close, updates the installed copy and starts it again. The
/// caller then closes this window.
pub fn restart_into(exe: &Path) -> std::io::Result<()> {
    let mut command = Command::new(exe);
    if is_installer(exe) {
        command.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/LAUNCH=1"]);
    } else {
        command.args(std::env::args_os().skip(1));
    }
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    command.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_line() {
        assert_eq!(version_from("banada-admin-gui 0.9.0\n").as_deref(), Some("0.9.0"));
        assert_eq!(version_from("something else 0.9.0"), None);
        assert_eq!(version_from("banada-admin-gui x"), None);
    }

    #[test]
    fn tells_an_installer_from_the_tool() {
        assert!(is_installer(Path::new("/r/target/admin-gui/0.9.0/banada-admin-0.9.0-setup.exe")));
        assert!(!is_installer(Path::new("/r/target/release/banada-admin-gui.exe")));
        assert!(!is_installer(Path::new("/r/banada-0.9.0-setup.exe")));
    }

    #[test]
    fn looks_beside_itself_first() {
        let c = candidates(Some(Path::new("/r/target/release/banada-admin-gui.old.exe")), "0.9.0");
        assert_eq!(c[0], PathBuf::from("/r/target/release/banada-admin-gui.exe"));
    }

    #[test]
    fn nothing_without_a_newer_release() {
        let dir = std::env::temp_dir().join(format!("banada-selfupdate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Pretend to run from an empty folder, so no real exe is asked anything.
        let here = Some(dir.join("bin").join("banada-admin-gui.exe"));
        assert_eq!(look_from(&dir, here.clone()), None);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app").join("latest.json"), format!(r#"{{"version":"{MINE}"}}"#)).unwrap();
        assert_eq!(look_from(&dir, here.clone()), None);
        std::fs::write(dir.join("app").join("latest.json"), r#"{"version":"999.0.0"}"#).unwrap();
        assert_eq!(look_from(&dir, here), Some(Found::NoBuild { version: "999.0.0".into() }));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

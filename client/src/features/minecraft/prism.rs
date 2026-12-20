//! Talking to Prism Launcher from the outside: is it running, start it on
//! an instance, run its official installer. Banada never edits Prism's
//! settings or any instance but its own `Banada-<pack id>` ones.

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use banada_core::{detect::prism::EXE, minecraft::is_server_address};

/// Is any copy of Prism Launcher running right now? (Prism rewrites an
/// instance's files while it is open, so installs wait until it's closed.)
/// `None` when Windows wouldn't say.
pub fn running() -> Option<bool> {
    running_named(EXE)
}

#[cfg(windows)]
fn running_named(exe: &str) -> Option<bool> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
    };
    // SAFETY: plain Win32 calls; the snapshot handle is closed below and the
    // entry is a correctly sized, zeroed PROCESSENTRY32W.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        let mut ok = Process32FirstW(snapshot, &mut entry) != 0;
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case(exe) {
                found = true;
                break;
            }
            ok = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        Some(found)
    }
}

#[cfg(not(windows))]
fn running_named(_exe: &str) -> Option<bool> {
    None
}

/// Ask Prism to close, the way clicking its window's X does (never a forced
/// kill: it may be saving), and wait up to `wait` for it to go. Returns
/// whether Prism is closed now. It stays open if it asks the player
/// something first (for instance because Minecraft is still running).
pub fn close(wait: Duration) -> bool {
    request_close(EXE);
    let start = Instant::now();
    loop {
        match running() {
            Some(false) => return true,
            None => return false,
            Some(true) if start.elapsed() >= wait => return false,
            Some(true) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
}

#[cfg(windows)]
fn request_close(exe: &str) {
    use std::os::windows::process::CommandExt;
    // `taskkill` without /F posts a normal close request to the program's
    // windows. Called by full path so nothing else can stand in for it.
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let taskkill = Path::new(&root).join("System32").join("taskkill.exe");
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = Command::new(taskkill).args(["/IM", exe]).creation_flags(CREATE_NO_WINDOW).status();
}

#[cfg(not(windows))]
fn request_close(_exe: &str) {}

/// The command line that starts Prism on an instance (and, if the pack
/// names a server, joins it): `prismlauncher -l <folder> [-s <server>]`.
/// A server address that doesn't look like one is left out.
pub fn launch_args(instance_folder: &str, server: Option<&str>) -> Vec<String> {
    let mut args = vec!["-l".to_owned(), instance_folder.to_owned()];
    if let Some(server) = server.map(str::trim).filter(|s| is_server_address(s)) {
        args.push("-s".to_owned());
        args.push(server.to_owned());
    }
    args
}

/// Start Prism on an instance. Prism takes it from there (sign-in, Java,
/// downloading Minecraft itself); if it's open already, the running copy
/// gets the request.
pub fn launch(exe: &Path, instance_folder: &str, server: Option<&str>) -> std::io::Result<()> {
    let mut command = Command::new(exe);
    command.args(launch_args(instance_folder, server));
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    command.spawn().map(drop)
}

/// Run Prism's official installer, the normal way (it installs for this
/// Windows user and asks its own questions), and wait for it to close.
pub fn run_installer(setup: &Path) -> std::io::Result<std::process::ExitStatus> {
    Command::new(setup).current_dir(setup.parent().unwrap_or(Path::new("."))).status()
}

/// The first of these files that some program has open right now (a
/// running Minecraft keeps its mod jars open). Files that don't exist are
/// skipped; only "in use by another program" counts.
pub fn first_in_use(paths: &[PathBuf]) -> Option<&Path> {
    paths.iter().map(PathBuf::as_path).find(|p| in_use(p))
}

#[cfg(windows)]
fn in_use(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    // Share nothing: opening fails with a sharing violation (32) or lock
    // violation (33) if anyone else has the file open.
    match std::fs::OpenOptions::new().read(true).share_mode(0).open(path) {
        Ok(_) => false,
        Err(e) => matches!(e.raw_os_error(), Some(32 | 33)),
    }
}

#[cfg(not(windows))]
fn in_use(_path: &Path) -> bool {
    false
}

/// Prism's own files in an instance folder: it writes them itself, so after
/// Banada's files are gone they are no sign of the player's things.
const PRISM_FILES: &[&str] = &["instance.cfg", "mmc-pack.json"];

/// Remove an instance folder that holds nothing but Prism's own two files
/// and empty folders. Anything else (a world, a screenshot, a config the
/// player changed) keeps the whole folder. Returns whether it was removed.
pub fn remove_if_only_prism_files(dir: &Path) -> bool {
    fn only_empty_dirs(dir: &Path) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else { return false };
        entries.flatten().all(|e| match e.file_type() {
            Ok(t) if t.is_dir() => only_empty_dirs(&e.path()),
            _ => false,
        })
    }
    fn remove_empty_dirs(dir: &Path) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    remove_empty_dirs(&e.path());
                    let _ = std::fs::remove_dir(e.path());
                }
            }
        }
    }
    let Ok(meta) = std::fs::symlink_metadata(dir) else { return false };
    if !meta.is_dir() {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    let mut prism_files = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        match e.file_type() {
            Ok(t) if t.is_file() && PRISM_FILES.iter().any(|f| f.eq_ignore_ascii_case(&name)) => prism_files.push(e.path()),
            Ok(t) if t.is_dir() && only_empty_dirs(&e.path()) => {}
            _ => return false,
        }
    }
    for f in prism_files {
        if std::fs::remove_file(&f).is_err() {
            return false;
        }
    }
    remove_empty_dirs(dir);
    std::fs::remove_dir(dir).is_ok()
}

/// Where Prism's installer is downloaded to before it runs.
pub fn setup_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("prism-setup")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_command_line() {
        assert_eq!(launch_args("Banada-pack", None), ["-l", "Banada-pack"]);
        assert_eq!(
            launch_args("Banada-pack", Some(" mc.example.com:25565 ")),
            ["-l", "Banada-pack", "-s", "mc.example.com:25565"]
        );
        // Anything that isn't a plain address never reaches the command line.
        for bad in ["-d C:\\x", "a b", "", "x:0"] {
            assert_eq!(launch_args("Banada-pack", Some(bad)), ["-l", "Banada-pack"], "{bad}");
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("banada-mc-prism-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_left_over_instance_goes_only_if_nothing_of_the_players_is_in_it() {
        let d = tmp("leftover");
        let only = d.join("Banada-a");
        std::fs::create_dir_all(only.join("minecraft/mods")).unwrap();
        std::fs::write(only.join("instance.cfg"), "x").unwrap();
        std::fs::write(only.join("mmc-pack.json"), "x").unwrap();
        assert!(remove_if_only_prism_files(&only));
        assert!(!only.exists());

        let world = d.join("Banada-b");
        std::fs::create_dir_all(world.join("minecraft/saves/W")).unwrap();
        std::fs::write(world.join("instance.cfg"), "x").unwrap();
        std::fs::write(world.join("minecraft/saves/W/level.dat"), "x").unwrap();
        assert!(!remove_if_only_prism_files(&world));
        assert!(world.join("instance.cfg").is_file() && world.join("minecraft/saves/W/level.dat").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_another_program_has_open_is_in_use() {
        let d = tmp("inuse");
        let f = d.join("mod.jar");
        std::fs::write(&f, "x").unwrap();
        let files = vec![d.join("missing.jar"), f.clone()];
        assert_eq!(first_in_use(&files), None);
        let held = std::fs::File::open(&f).unwrap();
        assert_eq!(first_in_use(&files), Some(f.as_path()));
        drop(held);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn spots_a_running_program() {
        // This test runs inside some exe; a made-up name is never running.
        assert_eq!(running_named("banada-no-such-program-1234.exe"), Some(false));
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_str().unwrap();
        assert_eq!(running_named(me), Some(true));
    }
}

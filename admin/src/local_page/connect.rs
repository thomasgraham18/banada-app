//! Connect: the owner's RustDesk, on a playtester's PC.
//!
//! **Here the owner's PC connects to a stranger's**, whose RustDesk may not be
//! the one Banada started, so what keeps the owner's clipboard and files to
//! himself has to be set on this side. It is set in the settings RustDesk
//! keeps for that one PC (`config\peers\<id>.toml`), so it holds for these
//! sessions and changes nothing else. The names are RustDesk 1.5.5's
//! (`PeerConfig`, `libs/hbb_common/src/config.rs`).
//!
//! Only the pinned download is started, never an installed RustDesk. (If a
//! RustDesk window is already open, Windows hands the connection to it: it
//! reads the same settings.)

use std::{fs, path::Path};

use banada_core::remote_help;

use crate::playtest::help::Connect;

/// Starts the connection. `Err`: words for the owner.
pub type Launch = Box<dyn Fn(&Path, &Connect) -> Result<(), String> + Send>;

const GETTING: &str = "Getting RustDesk for the first time. Press Connect again in a minute.";

/// Set what the owner's RustDesk may do with the PC `id`, keeping whatever
/// else is in its file. `config`: `%APPDATA%\RustDesk\config`. Without the
/// guest's tick it only watches (`view_only`, which alone stops input,
/// clipboard and files); the clipboard and file copying are off either way.
pub fn guard(config: &Path, id: &str, mouse: bool) -> Result<(), String> {
    if !remote_help::is_remote_id(id) {
        return Err("That isn't a RustDesk number.".into());
    }
    let dir = config.join("peers");
    let path = dir.join(format!("{id}.toml"));
    let trouble = |e: std::io::Error| format!("RustDesk's settings on this PC can't be changed ({e}), so nothing was started.");
    let mut table: toml::Table = match fs::read_to_string(&path) {
        Ok(text) => text.parse().map_err(|_| "RustDesk's settings for this PC are damaged, so nothing was started.".to_owned())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
        Err(e) => return Err(trouble(e)),
    };
    for (key, value) in [
        ("disable_clipboard", true),
        ("enable-file-copy-paste", false),
        ("view_only", !mouse),
        ("disable_audio", true),
        ("sync-init-clipboard", false),
        ("lock_after_session_end", false),
    ] {
        table.insert(key.into(), value.into());
    }
    let text = toml::to_string(&table).map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).and_then(|()| fs::write(&path, text)).map_err(trouble)
}

/// The real thing.
#[cfg(windows)]
pub fn rustdesk(workspace: &Path, to: &Connect) -> Result<(), String> {
    use std::{
        process::{Command, Stdio},
        sync::atomic::{AtomicBool, Ordering},
    };
    static GETTING_IT: AtomicBool = AtomicBool::new(false);
    let dir = workspace.join("remote-help");
    if !remote_help::downloaded(&dir) {
        // Not on the page's one thread: it takes a while.
        if !GETTING_IT.swap(true, Ordering::SeqCst) {
            std::thread::spawn(move || {
                let _ = remote_help::ensure(&dir, &AtomicBool::new(false), &mut |_| {});
                GETTING_IT.store(false, Ordering::SeqCst);
            });
        }
        return Err(GETTING.into());
    }
    let exe = remote_help::ensure(&dir, &AtomicBool::new(false), &mut |_| {}).map_err(|e| e.user_message())?;
    let appdata = std::env::var_os("APPDATA").ok_or("Windows didn't say where settings are kept.")?;
    guard(&Path::new(&appdata).join("RustDesk").join("config"), &to.remote_id, to.mouse)?;
    // The password is on the command line, as for a friend's help.
    Command::new(exe)
        .arg("--connect")
        .arg(remote_help::connect_target(&to.remote_id))
        .arg("--password")
        .arg(&to.password)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| format!("RustDesk couldn't be started ({e})."))
}

#[cfg(not(windows))]
pub fn rustdesk(_workspace: &Path, _to: &Connect) -> Result<(), String> {
    let _ = GETTING;
    Err("Connect works only on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owners_clipboard_and_files_stay_his_and_watching_is_only_watching() {
        let dir = std::env::temp_dir().join(format!("banada-guard-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("peers").join("123456789.toml");
        // The settings file is named after what is connected to. A server of
        // our own would change that, and the file with it.
        assert_eq!(remote_help::connect_target("123456789"), "123456789");
        for mouse in [false, true] {
            guard(&dir, "123456789", mouse).unwrap();
            let table: toml::Table = fs::read_to_string(&file).unwrap().parse().unwrap();
            let on = |key: &str| table[key].as_bool().unwrap();
            assert!(on("disable_clipboard") && !on("enable-file-copy-paste") && on("disable_audio") && !on("sync-init-clipboard"));
            assert_eq!(on("view_only"), !mouse);
        }
        // What was there stays; what was on is turned off.
        fs::write(&file, "view_style = 'adaptive'\ndisable_clipboard = false\n\n[options]\nx = 'y'\n").unwrap();
        guard(&dir, "123456789", false).unwrap();
        let table: toml::Table = fs::read_to_string(&file).unwrap().parse().unwrap();
        assert_eq!((table["view_style"].as_str(), table["options"]["x"].as_str()), (Some("adaptive"), Some("y")));
        assert_eq!(table["disable_clipboard"].as_bool(), Some(true));
        // No file of ours outside the folder, and no guessing at a damaged one.
        assert!(guard(&dir, "../x", false).is_err());
        fs::write(&file, "= nonsense").unwrap();
        assert!(guard(&dir, "123456789", false).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}

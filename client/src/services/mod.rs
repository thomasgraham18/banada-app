//! Services shared by every feature: background tasks, notifications,
//! settings, the app's folders and its log file. Features reach the first
//! three through `features::Cx`.

pub mod content;
pub mod diagnostics;
pub mod dirs;
pub mod log;
pub mod notify;
#[cfg(debug_assertions)]
pub mod screenshot;
pub mod settings;
pub mod tasks;
pub mod updates;

/// Where the Banada site lives (content, and for now the app's own update
/// feed). Set `BANADA_SERVER_URL` when building to test against a local
/// server, e.g. `http://localhost:8000`.
pub const SERVER_URL: &str = match option_env!("BANADA_SERVER_URL") {
    Some(url) => url,
    None => "https://banadaapp.thomasg.ca",
};

/// The public key the pack list and manifests must be signed with
/// (`banada-admin keygen`; the owner's content key). Test builds set
/// `BANADA_TEST_CONTENT_PUBKEY` to a test key instead.
const CONTENT_KEY: &str = match option_env!("BANADA_TEST_CONTENT_PUBKEY") {
    Some(key) => key,
    None => include_str!("../../content_pubkey.txt"),
};

/// The Banada site, accepting only content signed with the content key.
pub fn server() -> banada_core::error::Result<banada_core::net::Server> {
    let key = banada_core::signed::parse_key(CONTENT_KEY)?;
    Ok(banada_core::net::Server::new(SERVER_URL)?.verified(key))
}

#[cfg(test)]
#[test]
fn the_built_in_content_key_is_valid() {
    assert!(banada_core::signed::parse_key(CONTENT_KEY).is_ok());
}

/// Show a folder in Explorer. Only ever called with our own folders.
pub fn open_folder(dir: &std::path::Path) {
    if let Err(e) = std::process::Command::new("explorer.exe").arg(dir).spawn() {
        log::error(format!("couldn't open Explorer: {e}"));
    }
}

/// Show a file selected in Explorer. Only ever called with our own files.
pub fn reveal_file(path: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    // Explorer wants `/select,"<path>"` as one argument, quoted its own way.
    let result = std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn();
    if let Err(e) = result {
        log::error(format!("couldn't open Explorer: {e}"));
    }
}

/// Local wall-clock time as "HH:MM:SS".
pub fn local_time_hms() -> String {
    let t = local_time();
    format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
}

/// Local wall-clock time as "HH:MM".
pub fn local_time_hm() -> String {
    let t = local_time();
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}

/// The local hour, 0 to 23 (for Home's greeting).
pub fn local_hour() -> u16 {
    local_time().wHour
}

/// Local date and time as "YYYY-MM-DD HH:MM:SS" (for the log).
pub fn local_timestamp() -> String {
    let t = local_time();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

fn local_time() -> windows_sys::Win32::Foundation::SYSTEMTIME {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: GetLocalTime only writes into the struct we hand it.
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    }
}

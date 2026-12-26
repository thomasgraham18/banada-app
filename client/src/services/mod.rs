//! Services shared by every feature: background tasks, notifications,
//! settings, the app's folders and its log file. Features reach the first
//! three through `features::Cx`.

pub mod account;
pub mod background;
pub mod beat;
pub mod closed;
pub mod content;
pub mod deeds;
pub mod desk_buddy;
pub mod diagnostics;
pub mod dirs;
pub mod discord;
pub mod doorbell;
#[cfg_attr(not(windows), path = "health_other.rs")]
mod health;
pub mod friends;
pub mod games_running;
pub mod hands;
pub mod hatch;
pub mod help;
pub mod holdem;
pub mod igloo_sound;
pub mod jam;
mod live;
pub mod log;
pub mod media;
pub mod mixer;
pub mod music;
pub mod memories;
pub mod notify;
pub mod cuts;
pub mod optins;
pub mod processes;
pub mod pc;
pub mod pc_watch;
pub mod playtest;
pub mod playtime;
pub mod quit;
pub mod pretend;
pub mod report;
pub mod rooms;
pub mod screen;
#[cfg(debug_assertions)]
pub mod screenshot;
pub mod settings;
pub mod sound;
#[cfg(test)]
mod tape;
#[cfg(test)]
mod balance;
pub mod table_music;
mod signatures {
    include!(concat!(env!("OUT_DIR"), "/signatures.rs"));
}
pub mod thock;
pub mod felt_knock;
pub mod brick_sounds;
pub mod island_sounds;
pub mod card_sounds;
pub mod chip_sounds;
pub mod clicks;
mod said;
pub mod voices;
pub mod volumes;
pub mod place_sounds;
pub mod plinko_sounds;
pub mod space;
pub mod stall;
pub mod table;
pub mod talk;
pub mod taskbar;
pub mod tasks;
pub mod telemetry;
pub mod updates;
pub mod village;
pub mod voice;
pub mod weather;
pub mod year;

/// Where the Banada site lives (content, and for now the app's own update
/// feed). Set `BANADA_SERVER_URL` when building to test against a local
/// server, e.g. `http://localhost:8000`.
pub const SERVER_URL: &str = match option_env!("BANADA_SERVER_URL") {
    Some(url) => url,
    // A debug copy (a test run) must not turn up among the owner's friends.
    None if cfg!(debug_assertions) => "http://127.0.0.1:9",
    None => "https://banadaapp.thomasg.ca",
};

/// The site this run talks to: `SERVER_URL`, or Banada Admin's pretend one
/// on this PC. Signatures are checked the same either way.
pub fn site_url() -> &'static str {
    static PRETEND: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    PRETEND.get_or_init(|| pretend::get().map(|p| p.site())).as_deref().unwrap_or(SERVER_URL)
}

/// The public key the pack list and manifests must be signed with
/// (`banada-admin keygen`; the owner's content key). Test builds set
/// `BANADA_TEST_CONTENT_PUBKEY` to a test key instead.
const CONTENT_KEY: &str = match option_env!("BANADA_TEST_CONTENT_PUBKEY") {
    Some(key) => key,
    None => include_str!("../../content_pubkey.txt"),
};

/// The content key, for what is checked again when read from disk.
pub(crate) fn content_key() -> banada_core::error::Result<banada_core::signed::VerifyingKey> {
    banada_core::signed::parse_key(CONTENT_KEY)
}

/// When the newest pack list this build knows of was published
/// (`Catalog::issued`; 0: none): anything older is refused, also on a PC that
/// never saw a list. `scripts/release-now.ps1` writes it.
const CONTENT_FLOOR: &str = include_str!("../../content_floor.txt");

fn content_floor() -> Option<u64> {
    CONTENT_FLOOR.trim().parse().ok()
}

/// The label sent with requests to Banada's own site (`None` until it is
/// made at startup). The id always goes: it is what lets this PC in when the
/// owner turns access control on. The player's switch only adds "don't log me".
static CLIENT_ID: std::sync::RwLock<Option<banada_core::identity::ClientId>> = std::sync::RwLock::new(None);

/// Make sure the install has an id (saving a new one), and set the label
/// sent from now on. Call at startup and when the setting changes.
pub fn apply_usage_setting(settings: &mut settings::SettingsStore) {
    if !banada_core::identity::is_valid_install_id(&settings.get().install_id) {
        let id = banada_core::identity::new_install_id();
        settings.update(|s| s.install_id = id);
    }
    let label = banada_core::identity::ClientId {
        install_id: settings.get().install_id.clone(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        usage: !settings.get().skip_usage_id,
    };
    *CLIENT_ID.write().unwrap_or_else(|e| e.into_inner()) = Some(label);
}

/// `server()` for showing the lists: when the site can't be reached (the
/// owner's PC is off), it answers from the last saved copies, checked again,
/// so installed packs can still be launched and removed. Never use it to
/// install: an install needs the live site.
pub fn server_for_lists() -> banada_core::error::Result<banada_core::net::Server> {
    Ok(server()?.or_saved())
}

pub(crate) fn client_id() -> Option<banada_core::identity::ClientId> {
    CLIENT_ID.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The Banada site, accepting only content signed with the content key.
/// Every verified pack list and manifest is also saved in the data folder
/// (`saved\`), for `server_for_lists`.
pub fn server() -> banada_core::error::Result<banada_core::net::Server> {
    let key = banada_core::signed::parse_key(CONTENT_KEY)?;
    let mut server = banada_core::net::Server::new(site_url())?.verified(key).not_before(content_floor().unwrap_or(0));
    if let Ok(dir) = dirs::data_dir() {
        server = server.saving_to(dir.join("saved"));
    }
    // The real site's pack list names the real site: a pretend friend asks
    // the pretend one for those files too.
    if pretend::on() {
        server = server.only_here();
    }
    match client_id() {
        Some(id) => server.identified(&id),
        None => Ok(server),
    }
}

#[cfg(test)]
#[test]
fn the_built_in_content_key_is_valid() {
    assert!(banada_core::signed::parse_key(CONTENT_KEY).is_ok());
}

#[cfg(test)]
#[test]
fn the_built_in_content_floor_is_a_number() {
    assert!(content_floor().is_some());
}

/// Show a folder in Explorer. Only ever called with our own folders.
pub fn open_folder(dir: &std::path::Path) {
    if let Err(e) = std::process::Command::new("explorer.exe").arg(dir).spawn() {
        log::error(format!("couldn't open Explorer: {e}"));
    }
}

/// Open a web page or a page of Windows' settings. Only ever called with
/// addresses written in Banada's own code.
pub fn open_link(target: &'static str) {
    if pretend::on() {
        return;
    }
    if let Err(e) = std::process::Command::new("explorer.exe").arg(target).spawn() {
        log::error(format!("couldn't open {target}: {e}"));
    }
}

/// Join a friend's Spotify Jam. A `JamLink` can only be a Jam's own https
/// link. Not through Explorer, which mishandles an address with a `?`.
pub fn open_jam(link: &banada_core::jam::JamLink) {
    if pretend::on() {
        return;
    }
    if let Err(e) = std::process::Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(link.url()).spawn() {
        log::error(format!("couldn't open the Jam link: {e}"));
    }
}

/// Show a file selected in Explorer. Only ever called with our own files.
#[cfg(not(windows))]
pub fn reveal_file(_path: &std::path::Path) {}

/// Show a file selected in Explorer. Only ever called with our own files.
#[cfg(windows)]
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

/// Seconds left until the next local midnight (at least 1).
pub fn secs_to_midnight() -> u32 {
    let t = local_time();
    (86_400 - (u32::from(t.wHour) * 3600 + u32::from(t.wMinute) * 60 + u32::from(t.wSecond)).min(86_399)).max(1)
}

/// Today's local date, "YYYY-MM-DD".
pub fn local_date() -> String {
    let t = local_time();
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// Does the player want things to move? Windows' "Animation effects" switch
/// (Settings, Accessibility, Visual effects).
/// Elsewhere, for the tests in the real app: off with `BANADA_STILL` set.
#[cfg(not(windows))]
pub fn animations_on() -> bool {
    std::env::var_os("BANADA_STILL").is_none()
}

/// Does the player want things to move? Windows' "Animation effects" switch
/// (Settings, Accessibility, Visual effects).
#[cfg(windows)]
pub fn animations_on() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut on: windows_sys::core::BOOL = 1;
    // SAFETY: this query writes one BOOL into the variable we hand it.
    let asked = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    asked == 0 || on != 0
}

/// Local date and time as "YYYY-MM-DD HH:MM:SS" (for the log).
pub fn local_timestamp() -> String {
    let t = local_time();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

/// Only Windows is asked for the local time zone; elsewhere (development and
/// tests) the clock is read as UTC.
#[cfg(not(windows))]
#[allow(non_snake_case)] // the field names of Windows' SYSTEMTIME
struct Utc {
    wYear: u16,
    wMonth: u16,
    wDay: u16,
    wHour: u16,
    wMinute: u16,
    wSecond: u16,
}

#[cfg(not(windows))]
fn local_time() -> Utc {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (mut days, rest) = (secs / 86_400, secs % 86_400);
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let mut year = 1970;
    while days >= if leap(year) { 366 } else { 365 } {
        days -= if leap(year) { 366 } else { 365 };
        year += 1;
    }
    let mut month = 1;
    for length in [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    Utc {
        wYear: year as u16,
        wMonth: month,
        wDay: days as u16 + 1,
        wHour: (rest / 3600) as u16,
        wMinute: (rest / 60 % 60) as u16,
        wSecond: (rest % 60) as u16,
    }
}

#[cfg(windows)]
fn local_time() -> windows_sys::Win32::Foundation::SYSTEMTIME {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: GetLocalTime only writes into the struct we hand it.
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    }
}

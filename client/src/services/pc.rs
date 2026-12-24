//! Looks over this PC for `banada_core::pc`: Windows, memory, graphics cards
//! and their drivers, free disk space and Java. Everything is only read, and
//! nothing is run (a Java's version comes from the `release` file beside it).
//!
//! What Windows itself knows about the PC's health is in `health`. It takes a
//! few seconds (disks may be asleep, Windows Update is slow), so call `gather`
//! on a background thread only.
//!
//! `card` is the opt-in PC card friends see: four facts, gathered once without
//! the slow health half.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, OnceLock, RwLock,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    detect::prism::{cfg_value, Prism},
    pc::{java_major, Disk, Graphics, PcInfo},
    pc_card::PcCard,
};

use super::{
    diagnostics::{registry_string, windows_version},
    health,
};

/// The longest `gather` waits for Windows' slow parts; what isn't there by
/// then is left out.
const WAIT: Duration = Duration::from_secs(12);

/// What the Minecraft feature found out, so the check fits this player.
#[derive(Clone, Default)]
struct Game {
    prism: Option<Prism>,
    needs_java: Option<u32>,
}

static GAME: RwLock<Game> = RwLock::new(Game {
    prism: None,
    needs_java: None,
});

/// Called by the Minecraft feature when it has looked: the Prism in use, and
/// the Java the installed packs need.
pub fn set_game(prism: Option<Prism>, needs_java: Option<u32>) {
    *GAME.write().unwrap_or_else(|e| e.into_inner()) = Game { prism, needs_java };
}

fn game() -> Game {
    GAME.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The Java the player's Minecraft packs need, if they have any.
pub fn needs_java() -> Option<u32> {
    game().needs_java
}

/// The longest the card waits to hear whether Windows is on an SSD.
const CARD_WAIT: Duration = Duration::from_secs(10);

/// This PC's card (`banada_core::pc_card`), once it has been looked at. The
/// first call starts that on a thread of its own and calls `ready` when done;
/// until then it is `None`.
pub fn card(ready: impl FnOnce() + Send + 'static) -> Option<PcCard> {
    static CARD: OnceLock<PcCard> = OnceLock::new();
    static STARTED: AtomicBool = AtomicBool::new(false);
    if CARD.get().is_none() && !STARTED.swap(true, Ordering::Relaxed) {
        thread::spawn(move || {
            let _ = CARD.set(look_for_card());
            ready();
        });
    }
    CARD.get().cloned()
}

/// Only the processor, the graphics cards, the memory and the kind of drive
/// Windows is on.
fn look_for_card() -> PcCard {
    let drives = aside(health::drives);
    let system = std::env::var_os("SystemDrive").and_then(|d| drive(Path::new(&d)));
    let number = system
        .as_deref()
        .and_then(health::disk_of)
        .map(|(number, _)| number);
    let drives = wait(drives, Instant::now() + CARD_WAIT).unwrap_or_default();
    let hard_disk = drives
        .iter()
        .find(|d| Some(d.number) == number)
        .and_then(|d| d.hard_disk);
    PcCard::from_pc(&PcInfo {
        processor: processor(),
        memory_mb: memory().0,
        graphics: graphics(),
        disks: vec![Disk {
            hard_disk,
            ..Disk::default()
        }],
        ..PcInfo::default()
    })
}

fn processor() -> String {
    registry_string(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_default()
}

pub fn gather() -> PcInfo {
    let until = Instant::now() + WAIT;
    let updates = aside(|| health::updates(restart_waiting()));
    let trouble = aside(health::trouble);
    let antivirus = aside(health::antivirus);
    let drives = aside(health::drives);
    let errors = aside(health::disk_errors);
    let cards = aside(health::card_temperatures);
    let prism = game().prism;
    let (memory_mb, memory_used_percent) = memory();
    let mut pc = PcInfo {
        windows: windows_version(),
        memory_mb,
        graphics: graphics(),
        disks: disks(prism.as_ref()),
        java: java(prism.as_ref()),
        prism_gets_java: prism.as_ref().is_some_and(prism_gets_java),
        processor: processor(),
        memory_used_percent,
        up_days: up_days(),
        on_battery: on_battery(),
        screens: health::screens(),
        updates: wait(updates, until).flatten(),
        trouble: wait(trouble, until).flatten(),
        antivirus: wait(antivirus, until).flatten(),
    };
    let cards = wait(cards, until).unwrap_or_default();
    for g in &mut pc.graphics {
        g.temperature = cards
            .iter()
            .find(|(name, _)| *name == g.name)
            .map(|(_, t)| *t);
    }
    let drives = wait(drives, until).unwrap_or_default();
    let errors = wait(errors, until).unwrap_or_default();
    for d in &mut pc.disks {
        let Some((number, temperature)) = health::disk_of(&d.name) else {
            continue;
        };
        d.temperature = temperature;
        d.errors = errors.iter().filter(|n| **n == number).count() as u32;
        if let Some(drive) = drives.iter().find(|x| x.number == number) {
            (d.hard_disk, d.failing) = (drive.hard_disk, drive.failing);
        }
    }
    pc.cleaned()
}

/// Run `work` on a thread of its own, so one slow part can't hold up the rest.
fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(work());
    });
    rx
}

fn wait<T>(rx: mpsc::Receiver<T>, until: Instant) -> Option<T> {
    rx.recv_timeout(until.saturating_duration_since(Instant::now()))
        .ok()
}

#[cfg(not(windows))]
fn restart_waiting() -> bool {
    false
}

/// Windows installed something and needs a restart to finish: this key is
/// there exactly as long as that is so.
#[cfg(windows)]
fn restart_waiting() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY_LOCAL_MACHINE, KEY_READ,
    };
    let key = r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired";
    let key: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
    let mut opened = std::ptr::null_mut();
    // SAFETY: the name is NUL-terminated, and an opened key is closed.
    unsafe {
        let there = RegOpenKeyExW(HKEY_LOCAL_MACHINE, key.as_ptr(), 0, KEY_READ, &mut opened) == 0;
        if there {
            RegCloseKey(opened);
        }
        there
    }
}

#[cfg(not(windows))]
fn up_days() -> u32 {
    0
}

#[cfg(windows)]
fn up_days() -> u32 {
    // SAFETY: takes nothing, returns milliseconds.
    let milliseconds = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
    (milliseconds / 86_400_000) as u32
}

#[cfg(not(windows))]
pub(crate) fn on_battery() -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn on_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: the struct is plain data.
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        // Line status 0 is "not plugged in"; 128 in the flag is "has no battery".
        GetSystemPowerStatus(&mut status) != 0
            && status.ACLineStatus == 0
            && status.BatteryFlag & 128 == 0
    }
}

/// How much memory the PC has, in MB; 0 if Windows won't say.
pub fn installed_memory_mb() -> u64 {
    memory().0
}

#[cfg(not(windows))]
fn memory() -> (u64, u8) {
    (0, 0)
}

/// (installed MB, percent in use), zeros if Windows won't say.
#[cfg(windows)]
fn memory() -> (u64, u8) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: the struct is plain data, and says its own size as asked.
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        match GlobalMemoryStatusEx(&mut status) {
            0 => (0, 0),
            _ => (
                status.ullTotalPhys / (1024 * 1024),
                status.dwMemoryLoad.min(100) as u8,
            ),
        }
    }
}

#[cfg(not(windows))]
fn graphics() -> Vec<Graphics> {
    Vec::new()
}

/// The graphics cards Windows can show a picture with, and their drivers.
#[cfg(windows)]
fn graphics() -> Vec<Graphics> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_MIRRORING_DRIVER,
    };
    let mut names: Vec<String> = Vec::new();
    for i in 0..64 {
        // SAFETY: the struct is plain data, and says its own size as asked.
        let device = unsafe {
            let mut device: DISPLAY_DEVICEW = std::mem::zeroed();
            device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(std::ptr::null(), i, &mut device, 0) == 0 {
                break;
            }
            device
        };
        if device.StateFlags & DISPLAY_DEVICE_MIRRORING_DRIVER != 0 {
            continue;
        }
        let len = device
            .DeviceString
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(device.DeviceString.len());
        let name = String::from_utf16_lossy(&device.DeviceString[..len])
            .trim()
            .to_owned();
        // Once per card, not per plug; screen-sharing programs' pretend cards don't count.
        let pretend = ["virtual", "remote", "mirror"]
            .iter()
            .any(|w| name.to_ascii_lowercase().contains(w));
        if !name.is_empty() && !pretend && !names.contains(&name) {
            names.push(name);
        }
    }
    names
        .into_iter()
        .map(|name| {
            let key = (0..64)
                .map(|n| format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{n:04}"))
                .find(|key| registry_string(key, "DriverDesc").as_deref() == Some(name.as_str()));
            let read = |value: &str| key.as_deref().and_then(|k| registry_string(k, value));
            Graphics {
                driver: read("DriverVersion").unwrap_or_default(),
                driver_date: read("DriverDate").and_then(|d| iso_date(&d)),
                name,
                temperature: None,
            }
        })
        .collect()
}

/// "2026-09-17" from the registry's "9-17-2026".
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn iso_date(text: &str) -> Option<String> {
    let nums: Vec<u32> = text
        .split('-')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let [month, day, year] = nums[..] else {
        return None;
    };
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// A drive smaller than this is a recovery or boot partition, not a place for games.
const SMALLEST_DRIVE_MB: u64 = 16 * 1024;

/// The drives built into this PC and how full they are, for the Disk space page.
pub fn drives() -> Vec<Disk> {
    disks(None)
}

/// Windows' own drive, the ones Banada and Prism keep their files on, then
/// every other drive built into the PC. USB sticks, discs and network drives
/// only count when they are in use.
fn disks(prism: Option<&Prism>) -> Vec<Disk> {
    let mut drives: Vec<String> = Vec::new();
    let windows = std::env::var_os("SystemDrive").map(PathBuf::from);
    let banada = super::dirs::data_dir().ok();
    for path in [windows, banada, prism.map(Prism::instances_dir)]
        .into_iter()
        .flatten()
    {
        if let Some(name) = drive(&path) {
            if !drives.contains(&name) {
                drives.push(name);
            }
        }
    }
    let in_use = drives.len();
    for name in built_in_drives() {
        if !drives.contains(&name) {
            drives.push(name);
        }
    }
    drives
        .into_iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let (free, total) = space(&name)?;
            const MB: u64 = 1024 * 1024;
            let disk = Disk {
                name,
                free_mb: free / MB,
                total_mb: total / MB,
                ..Disk::default()
            };
            (i < in_use || disk.total_mb >= SMALLEST_DRIVE_MB).then_some(disk)
        })
        .collect()
}

#[cfg(not(windows))]
fn built_in_drives() -> Vec<String> {
    Vec::new()
}

/// "C:", "D:", ...: the drives Windows calls fixed.
#[cfg(windows)]
fn built_in_drives() -> Vec<String> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_FIXED: u32 = 3;
    // SAFETY: takes nothing and returns one bit per letter.
    let letters = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|n| letters & (1 << n) != 0)
        .map(|n| format!("{}:", char::from(b'A' + n)))
        .filter(|name| {
            let root: Vec<u16> = format!("{name}\\").encode_utf16().chain(Some(0)).collect();
            // SAFETY: `root` is NUL-terminated and outlives the call.
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
        })
        .collect()
}

/// "C:" for a path on drive C.
fn drive(path: &Path) -> Option<String> {
    use std::path::{Component, Prefix};
    match path.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                Some(format!("{}:", letter.to_ascii_uppercase() as char))
            }
            _ => None,
        },
        _ => None,
    }
}

#[cfg(not(windows))]
fn space(_drive: &str) -> Option<(u64, u64)> {
    None
}

/// (free for this player, total) bytes of a drive.
#[cfg(windows)]
fn space(drive: &str) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let root: Vec<u16> = format!("{drive}\\").encode_utf16().chain(Some(0)).collect();
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: `root` is NUL-terminated and the numbers outlive the call.
    let ok =
        unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (ok != 0).then_some((free, total))
}

/// Every Java in the usual places (and Prism's own), newest first.
fn java(prism: Option<&Prism>) -> Vec<String> {
    let mut homes: Vec<PathBuf> = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(path) = std::env::var_os("PATH") {
        let bins = std::env::split_paths(&path).filter(|dir| dir.join("java.exe").is_file());
        homes.extend(bins.filter_map(|dir| dir.parent().map(Path::to_owned)));
    }
    let mut roots: Vec<PathBuf> = prism.map(prism_java_dir).into_iter().collect();
    for programs in ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
    {
        for vendor in [
            "Java",
            "Eclipse Adoptium",
            "Microsoft",
            "Zulu",
            "Amazon Corretto",
            "BellSoft",
            "Semeru",
        ] {
            roots.push(Path::new(&programs).join(vendor));
        }
    }
    for root in roots {
        homes.extend(
            std::fs::read_dir(root)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path()),
        );
    }
    let found: BTreeSet<String> = homes
        .iter()
        .filter(|home| home.join("bin").join("java.exe").is_file())
        .filter_map(|home| java_version(&std::fs::read_to_string(home.join("release")).ok()?))
        .collect();
    let mut found: Vec<String> = found.into_iter().collect();
    found.sort_by_key(|v| std::cmp::Reverse(java_major(v)));
    found
}

/// The version in a Java's `release` file (`JAVA_VERSION="25.0.5"`).
fn java_version(release: &str) -> Option<String> {
    let version = release
        .lines()
        .find_map(|l| l.strip_prefix("JAVA_VERSION="))?
        .trim()
        .trim_matches('"');
    java_major(version).map(|_| version.to_owned())
}

fn prism_cfg(prism: &Prism) -> String {
    std::fs::read_to_string(prism.data_dir.join("prismlauncher.cfg")).unwrap_or_default()
}

fn prism_java_dir(prism: &Prism) -> PathBuf {
    let dir = cfg_value(&prism_cfg(prism), "JavaDir").filter(|d| !d.trim().is_empty());
    // An absolute path replaces the data folder.
    prism.data_dir.join(dir.as_deref().unwrap_or("java"))
}

/// Will Prism download the Java a pack needs? Its own rule: yes, unless
/// turned off, or a Java was picked before the choice existed.
fn prism_gets_java(prism: &Prism) -> bool {
    gets_java(&prism_cfg(prism))
}

fn gets_java(cfg: &str) -> bool {
    match cfg_value(cfg, "AutomaticJavaDownload") {
        Some(on) => on.eq_ignore_ascii_case("true"),
        None => cfg_value(cfg, "JavaPath").is_none_or(|p| p.trim().is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)] // asks Windows itself
    #[test]
    fn this_pc_can_be_described() {
        let pc = gather();
        assert!(pc.windows.starts_with("Windows"));
        assert!(pc.memory_mb > 512, "{}", pc.memory_mb);
        assert!(
            pc.disks
                .first()
                .is_some_and(|d| d.total_mb > 0 && d.free_mb <= d.total_mb),
            "{pc:?}"
        );
        for name in built_in_drives()
            .iter()
            .filter(|n| space(n).is_some_and(|(_, total)| total >> 20 >= SMALLEST_DRIVE_MB))
            .take(8)
        {
            assert!(
                pc.disks.iter().any(|d| d.name == *name),
                "{name} is missing: {:?}",
                pc.disks
            );
        }
        assert!(!pc.processor.is_empty() && pc.memory_used_percent > 0);
        // Small enough for the events and help requests it travels with (4 KB).
        assert!(serde_json::to_string(&pc).unwrap().len() < 2_500);
    }

    #[cfg(windows)] // Windows paths
    #[test]
    fn reads_the_registrys_dates_and_java_versions() {
        assert_eq!(iso_date("9-17-2026").as_deref(), Some("2026-09-17"));
        assert_eq!(iso_date("nope"), None);
        assert_eq!(
            java_version("IMPLEMENTOR=\"X\"\r\nJAVA_VERSION=\"1.8.0_402\"\r\n").as_deref(),
            Some("1.8.0_402")
        );
        assert_eq!(java_version("JAVA_VERSION=\"\""), None);
        assert_eq!(drive(Path::new(r"d:\games")).as_deref(), Some("D:"));
        assert_eq!(drive(Path::new(r"\\nas\games")), None);
    }

    #[test]
    fn knows_when_prism_gets_java_itself() {
        assert!(gets_java(
            "[General]\nAutomaticJavaDownload=true\nJavaPath=C:/java.exe"
        ));
        assert!(!gets_java("AutomaticJavaDownload=false"));
        assert!(gets_java(""));
        assert!(!gets_java("JavaPath=C:/java/bin/javaw.exe"));
    }
}

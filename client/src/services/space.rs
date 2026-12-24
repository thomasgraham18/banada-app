//! The Disk space page's work, off the UI thread: how much room the usual
//! places take, and clearing the few things that are safe to clear. The list of
//! what may be cleared is written here and nowhere else: nothing from the site
//! or a settings file can add to it. Nothing found here is sent or logged.

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::{Duration, SystemTime},
};

use banada_core::{
    detect::{prism, steam},
    pc::Disk,
    space::{self, CleanDir, Cleared, Measure},
};
use eframe::egui;

/// Temporary files are only taken once they have been left alone this long.
const TEMP_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// How many of a place's biggest things are listed.
const BIGGEST: usize = 8;

/// How long ago Windows started (with fast startup, the last full restart).
fn uptime() -> Duration {
    #[cfg(windows)]
    {
        // SAFETY: takes nothing and only returns a number.
        Duration::from_millis(unsafe {
            windows_sys::Win32::System::SystemInformation::GetTickCount64()
        })
    }
    #[cfg(not(windows))]
    Duration::ZERO
}

/// Something that can be cleared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Junk {
    Shaders,
    Temp,
    Crashes,
    RecycleBin,
}

impl Junk {
    pub const ALL: [Junk; 4] = [Junk::Shaders, Junk::Temp, Junk::Crashes, Junk::RecycleBin];

    pub fn title(self) -> &'static str {
        match self {
            Junk::Shaders => "Graphics shader cache",
            Junk::Temp => "Old temporary files",
            Junk::Crashes => "Crash reports",
            Junk::RecycleBin => "Recycle Bin",
        }
    }

    /// What happens if it is cleared. Shown before and while asking.
    pub fn consequence(self) -> &'static str {
        match self {
            Junk::Shaders => "Games start slower and may stutter for a while as they rebuild it, and it fills up again as you play. Close your games first.",
            Junk::Temp => "Only things untouched for a week, from before the PC last started. A file you opened straight from a zip and saved changes to may be in here, and an installer you paused might download again.",
            Junk::Crashes => "If a game or app has been crashing, this is the record of it. Those crashes can't be looked into afterwards.",
            Junk::RecycleBin => "Everything in it, from every drive, is gone for good.",
        }
    }

    /// How long something must have been left alone to be taken. Temporary
    /// files must also be from before the PC started: a program that has been
    /// running for weeks may still be using what it unpacked back then.
    fn age(self) -> Option<Duration> {
        (self == Junk::Temp).then(|| TEMP_AGE.max(uptime()))
    }

    /// Its folders, given the player's `AppData\Local`.
    fn dirs(self, local: &Path) -> Vec<CleanDir> {
        let below = |base: &Path, subs: &[&'static str]| {
            subs.iter()
                .map(|&sub| CleanDir {
                    base: base.to_path_buf(),
                    sub,
                })
                .collect::<Vec<_>>()
        };
        match self {
            Junk::Shaders => {
                let mut dirs = below(
                    local,
                    &[
                        "NVIDIA/DXCache",
                        "NVIDIA/GLCache",
                        "AMD/DxCache",
                        "AMD/DxcCache",
                        "AMD/VkCache",
                        "AMD/GLCache",
                        "D3DSCache",
                    ],
                );
                if let Some(app_data) = local.parent() {
                    let low = app_data.join("LocalLow");
                    dirs.extend(below(
                        &low,
                        &[
                            "NVIDIA/PerDriverVersion/DXCache",
                            "NVIDIA/PerDriverVersion/GLCache",
                            "Intel/ShaderCache",
                        ],
                    ));
                }
                dirs
            }
            // The usual folder, never whatever %TEMP% happens to say.
            Junk::Temp => below(local, &["Temp"]),
            Junk::Crashes => below(
                local,
                &[
                    "CrashDumps",
                    "Microsoft/Windows/WER/ReportArchive",
                    "Microsoft/Windows/WER/ReportQueue",
                ],
            ),
            Junk::RecycleBin => Vec::new(),
        }
    }
}

/// One thing inside a place.
pub struct Item {
    pub name: String,
    /// The folder "Open" shows.
    pub folder: PathBuf,
    pub bytes: u64,
}

/// A usual place for big things, measured.
pub struct Place {
    pub name: &'static str,
    pub bytes: u64,
    /// Its own folder, when it is just one.
    pub folder: Option<PathBuf>,
    pub biggest: Vec<Item>,
}

pub enum Found {
    Drives(Vec<Disk>),
    Junk(Junk, Measure),
    Place(Place),
}

/// Where this PC keeps things.
struct Pc {
    local: Option<PathBuf>,
    /// Name and folder.
    folders: Vec<(&'static str, PathBuf)>,
    /// Folder and name of every Steam game.
    games: Vec<(PathBuf, String)>,
}

#[cfg(not(feature = "ui-testing"))]
fn local_data() -> Option<PathBuf> {
    dirs::data_local_dir()
}

#[cfg(not(feature = "ui-testing"))]
fn this_pc(prism_exe: Option<&Path>) -> Pc {
    let mut folders: Vec<(&'static str, PathBuf)> = [
        ("Downloads", dirs::download_dir()),
        ("Desktop", dirs::desktop_dir()),
        ("Documents", dirs::document_dir()),
        ("Videos", dirs::video_dir()),
        ("Pictures", dirs::picture_dir()),
        ("Music", dirs::audio_dir()),
        (
            "Minecraft (official launcher)",
            dirs::data_dir().map(|d| d.join(".minecraft")),
        ),
    ]
    .into_iter()
    .filter_map(|(name, dir)| Some((name, dir?)))
    .collect();
    if let Some(prism) = prism::find(&prism::Lookup::real(), prism_exe) {
        folders.push(("Minecraft (Prism Launcher)", prism.instances_dir()));
    }
    let games = steam::steam_path()
        .map(|root| steam::installed_games_in(&root))
        .unwrap_or_default();
    Pc {
        local: local_data(),
        folders,
        games,
    }
}

/// A UI-testing build only ever sees a made-up PC in its scratch folder.
#[cfg(feature = "ui-testing")]
fn local_data() -> Option<PathBuf> {
    let pc = crate::ui_testing::dir()?.join("fake-pc");
    if !pc.exists() {
        for (file, megabytes) in [
            ("AppData/Local/NVIDIA/DXCache/a.bin", 180),
            (
                "AppData/LocalLow/NVIDIA/PerDriverVersion/DXCache/b.bin",
                240,
            ),
            ("AppData/Local/CrashDumps/game.dmp", 35),
            ("Downloads/setup/big.iso", 900),
            ("Downloads/holiday.mp4", 320),
            ("Documents/save.dat", 12),
            ("Games/Deep Rock Galactic/data.pak", 700),
            ("Games/Valheim/data.pak", 210),
        ] {
            let path = pc.join(file);
            let _ = std::fs::create_dir_all(path.parent()?);
            // Sparse: the size is there, the room isn't taken.
            let _ = std::fs::File::create(path).and_then(|f| f.set_len(megabytes * 1024 * 1024));
        }
    }
    Some(pc.join("AppData").join("Local"))
}

#[cfg(feature = "ui-testing")]
fn this_pc(_prism_exe: Option<&Path>) -> Pc {
    let local = local_data();
    let pc = local
        .as_deref()
        .and_then(|l| l.parent()?.parent())
        .map(Path::to_path_buf);
    let folders = pc
        .iter()
        .flat_map(|pc| ["Downloads", "Documents"].map(|name| (name, pc.join(name))))
        .collect();
    let games = pc
        .iter()
        .flat_map(|pc| {
            ["Deep Rock Galactic", "Valheim"].map(|g| (pc.join("Games").join(g), g.to_owned()))
        })
        .collect();
    Pc {
        local,
        folders,
        games,
    }
}

fn measure_junk(junk: Junk, local: Option<&Path>, cancel: &AtomicBool) -> Measure {
    if junk == Junk::RecycleBin {
        return recycle_bin::size();
    }
    let mut total = Measure::default();
    for dir in local.into_iter().flat_map(|l| junk.dirs(l)) {
        let size = space::survey(&dir, junk.age(), SystemTime::now(), cancel);
        total.bytes += size.bytes;
        total.files += size.files;
    }
    total
}

fn shown_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn folder_place(name: &'static str, dir: PathBuf, cancel: &AtomicBool) -> Place {
    let (total, biggest) = space::biggest(&dir, BIGGEST, cancel);
    let biggest = biggest
        .into_iter()
        .map(|c| Item {
            name: shown_name(&c.path),
            folder: if c.folder { c.path } else { dir.clone() },
            bytes: c.size.bytes,
        })
        .collect();
    Place {
        name,
        bytes: total.bytes,
        folder: Some(dir),
        biggest,
    }
}

fn games_place(games: Vec<(PathBuf, String)>, cancel: &AtomicBool) -> Place {
    let mut items: Vec<Item> = games
        .into_iter()
        .map(|(folder, name)| Item {
            bytes: space::measure(&folder, cancel).bytes,
            name,
            folder,
        })
        .collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    let bytes = items.iter().map(|i| i.bytes).sum();
    items.truncate(BIGGEST);
    Place {
        name: "Steam games",
        bytes,
        folder: None,
        biggest: items,
    }
}

/// Look at everything, sending each part as soon as it is known. The channel
/// closes when done.
pub fn look(
    ctx: &egui::Context,
    prism_exe: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
) -> Receiver<Found> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let send = |found| {
            let listening = !cancel.load(Ordering::Relaxed) && tx.send(found).is_ok();
            ctx.request_repaint();
            listening
        };
        if !send(Found::Drives(super::pc::drives())) {
            return;
        }
        let pc = this_pc(prism_exe.as_deref());
        for junk in Junk::ALL {
            if !send(Found::Junk(
                junk,
                measure_junk(junk, pc.local.as_deref(), &cancel),
            )) {
                return;
            }
        }
        if !pc.games.is_empty() && !send(Found::Place(games_place(pc.games, &cancel))) {
            return;
        }
        for (name, dir) in pc.folders {
            if dir.is_dir() && !send(Found::Place(folder_place(name, dir, &cancel))) {
                return;
            }
        }
    });
    rx
}

/// Measure these again, right before asking about them: what is in them may
/// have changed since the page was first looked at.
pub fn recheck(ctx: &egui::Context, ticked: Vec<Junk>) -> Receiver<Vec<(Junk, Measure)>> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let local = local_data();
        let cancel = AtomicBool::new(false);
        let sizes = ticked
            .into_iter()
            .map(|j| (j, measure_junk(j, local.as_deref(), &cancel)))
            .collect();
        let _ = tx.send(sizes);
        ctx.request_repaint();
    });
    rx
}

/// Clear what the player ticked. Sends one total when done.
pub fn clean(ctx: &egui::Context, ticked: Vec<Junk>) -> Receiver<Cleared> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let local = local_data();
        let mut done = Cleared::default();
        for junk in ticked {
            if junk == Junk::RecycleBin {
                done.add(recycle_bin::empty());
            }
            for dir in local.iter().flat_map(|l| junk.dirs(l)) {
                done.add(space::clear(&dir, junk.age(), SystemTime::now()));
            }
        }
        let _ = tx.send(done);
        ctx.request_repaint();
    });
    rx
}

/// Windows' own Recycle Bin, over all drives.
#[cfg(all(windows, not(feature = "ui-testing")))]
mod recycle_bin {
    use banada_core::space::{Cleared, Measure};
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
        SHERB_NOSOUND, SHQUERYRBINFO,
    };

    pub fn size() -> Measure {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            i64Size: 0,
            i64NumItems: 0,
        };
        // SAFETY: a null path means every drive; `info` is sized and writable.
        let ok = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) } >= 0;
        let (bytes, files) = (info.i64Size, info.i64NumItems);
        if !ok {
            return Measure::default();
        }
        Measure {
            bytes: bytes.max(0) as u64,
            files: files.max(0) as u64,
        }
    }

    pub fn empty() -> Cleared {
        let before = size();
        // Banada has already asked, so Windows doesn't again.
        // SAFETY: no window and a null path (every drive) are both allowed.
        let ok = unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(),
                std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        } >= 0;
        if ok {
            Cleared {
                freed: before,
                left: 0,
            }
        } else {
            Cleared {
                freed: Measure::default(),
                left: before.files,
            }
        }
    }
}

/// No Recycle Bin here (and a UI-testing build must not touch the real one).
#[cfg(not(all(windows, not(feature = "ui-testing"))))]
mod recycle_bin {
    use banada_core::space::{Cleared, Measure};

    pub fn size() -> Measure {
        Measure::default()
    }

    pub fn empty() -> Cleared {
        Cleared::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every folder offered for cleaning is a throwaway one inside AppData.
    #[test]
    fn only_caches_temp_and_crash_reports_can_be_cleared() {
        let local = std::env::temp_dir().join("AppData").join("Local");
        let app_data = local.parent().unwrap();
        let mut all = Vec::new();
        for junk in Junk::ALL {
            for dir in junk.dirs(&local) {
                assert!(dir.base.starts_with(app_data), "{dir:?}");
                let last = dir.sub.rsplit('/').next().unwrap().to_ascii_lowercase();
                assert!(
                    ["cache", "temp", "dumps", "reportarchive", "reportqueue"]
                        .iter()
                        .any(|w| last.ends_with(w)),
                    "{dir:?}"
                );
                all.push(dir.sub);
            }
        }
        assert_eq!(all.len(), 14);
        assert!(Junk::Temp.age().is_some_and(|a| a >= TEMP_AGE));
    }
}

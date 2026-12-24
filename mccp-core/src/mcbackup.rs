//! World backups for the owner's Minecraft server, and its crash reports.
//!
//! A backup is a zip of the world folders (`<level-name>`, and the
//! `_nether` / `_the_end` folders Paper keeps beside it) in
//! `<server>/banada-backups/`. It is written as `.part` and renamed when
//! complete, so a half-written backup never looks finished. Restoring moves
//! the current world folders aside into `banada-backups/replaced-<time>/`
//! first: nothing is deleted or overwritten.
//!
//! Backups made by the schedule end in `-auto` and are the only ones [`prune`]
//! ever deletes. A backup made by hand is kept until the owner removes it.

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

use crate::{Error, Result};

/// The folder (inside the server folder) backups go to.
pub const BACKUPS_FOLDER: &str = "banada-backups";
/// Minecraft holds this open while it runs; it is never needed in a backup.
const SKIP: &[&str] = &["session.lock"];
/// Ends the name of a backup the schedule made.
const AUTO: &str = "-auto";
/// [`prune`] keeps the newest automatic backup of this many days.
pub const KEEP_DAYS: usize = 7;

/// One backup zip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub file: String,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// The world's folders that exist: the level itself, then Paper's
/// `_nether` and `_the_end` beside it.
pub fn world_folders(server: &Path, level_name: &str) -> Vec<String> {
    [level_name.to_owned(), format!("{level_name}_nether"), format!("{level_name}_the_end")]
        .into_iter()
        .filter(|name| plain_name(name) && fs::symlink_metadata(server.join(name)).is_ok_and(|m| m.is_dir()))
        .collect()
}

fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
}

/// Zip the world into `banada-backups/<level>-<stamp>.zip` (`-auto.zip` when
/// `auto`). `progress` hears each file's path. Returns the backup's path.
pub fn backup(server: &Path, level_name: &str, stamp: &str, auto: bool, progress: &mut dyn FnMut(&str)) -> Result<PathBuf> {
    if !plain_name(level_name) {
        return Err(Error::Invalid(format!("The world name \"{level_name}\" isn't a plain folder name")));
    }
    let worlds = world_folders(server, level_name);
    if worlds.is_empty() {
        return Err(Error::Invalid(format!("There's no world folder \"{level_name}\" yet: start the server once to make one.")));
    }
    let dir = server.join(BACKUPS_FOLDER);
    fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let tag = if auto { AUTO } else { "" };
    let mut name = format!("{level_name}-{stamp}{tag}.zip");
    let mut n = 1;
    while fs::symlink_metadata(dir.join(&name)).is_ok() {
        name = format!("{level_name}-{stamp}{tag}-{n}.zip");
        n += 1;
    }
    let target = dir.join(&name);
    let part = dir.join(format!("{name}.part"));
    let result = (|| -> Result<()> {
        let file = File::create(&part).map_err(|e| Error::io(&part, e))?;
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(true);
        for world in &worlds {
            add_dir(&mut zip, server, Path::new(world), options, progress)?;
        }
        zip.finish().map_err(|e| Error::Invalid(format!("Couldn't finish the backup zip: {e}")))?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    fs::rename(&part, &target).map_err(|e| Error::io(&target, e))?;
    Ok(target)
}

fn add_dir(
    zip: &mut zip::ZipWriter<File>,
    server: &Path,
    rel: &Path,
    options: zip::write::SimpleFileOptions,
    progress: &mut dyn FnMut(&str),
) -> Result<()> {
    let dir = server.join(rel);
    let mut entries: Vec<_> = fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    let name = zip_name(rel);
    zip.add_directory(format!("{name}/"), options).map_err(|e| Error::Invalid(format!("Couldn't write the backup zip: {e}")))?;
    for entry in entries {
        let Ok(kind) = entry.file_type() else { continue };
        let child = rel.join(entry.file_name());
        if kind.is_dir() {
            add_dir(zip, server, &child, options, progress)?;
        } else if kind.is_file() {
            if SKIP.iter().any(|s| entry.file_name() == *s) {
                continue;
            }
            let name = zip_name(&child);
            progress(&name);
            let path = server.join(&child);
            let mut file = File::open(&path).map_err(|e| Error::io(&path, e))?;
            zip.start_file(name.as_str(), options).map_err(|e| Error::Invalid(format!("Couldn't write the backup zip: {e}")))?;
            io::copy(&mut file, zip).map_err(|e| Error::io(&path, e))?;
        }
        // Links are left out: a backup holds the world's own files only.
    }
    Ok(())
}

fn zip_name(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// Room kept free on top of the world's own size.
const SPARE: u64 = 256 * 1024 * 1024;

/// The size of the world's files. A backup is at most about this big.
pub fn world_size(server: &Path, level_name: &str) -> u64 {
    fn size(dir: &Path) -> u64 {
        let Ok(entries) = fs::read_dir(dir) else { return 0 };
        entries
            .flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => size(&e.path()),
                Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
                _ => 0,
            })
            .sum()
    }
    world_folders(server, level_name).iter().map(|w| size(&server.join(w))).sum()
}

/// Is there room for a backup of this world, with `free` bytes left on the
/// drive? (`None`: not known, so it is tried.)
pub fn check_room(server: &Path, level_name: &str, free: Option<u64>) -> Result<()> {
    let need = world_size(server, level_name).saturating_add(SPARE);
    match free {
        Some(free) if free < need => {
            let gb = |b: u64| format!("{:.1} GB", b as f64 / (1024.0 * 1024.0 * 1024.0));
            Err(Error::Invalid(format!(
                "There isn't enough free disk space to back up the world: it needs about {}, and {} is free.",
                gb(need),
                gb(free)
            )))
        }
        _ => Ok(()),
    }
}

/// Free space on the drive the folder is on, if Windows says.
#[cfg(windows)]
pub fn free_space(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: a zero-terminated path and one valid out pointer; the rest may be null.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub fn free_space(_folder: &Path) -> Option<u64> {
    None
}

/// (stamp, number) of a backup of this world that the schedule made, from its
/// name alone: `<level>-YYYY-MM-DD_HH-MM-SS-auto[-n].zip`.
fn auto_stamp<'a>(file: &'a str, level_name: &str) -> Option<(&'a str, u32)> {
    let rest = file.strip_prefix(level_name)?.strip_prefix('-')?.strip_suffix(".zip")?;
    let stamp = rest.get(..19)?;
    let shaped = stamp.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 | 13 | 16 => b == b'-',
        10 => b == b'_',
        _ => b.is_ascii_digit(),
    });
    let tail = rest.get(19..)?.strip_prefix(AUTO)?;
    let n = if tail.is_empty() { 0 } else { tail.strip_prefix('-')?.parse().ok()? };
    shaped.then_some((stamp, n))
}

/// Was this backup of this world made by the schedule?
pub fn is_auto(file: &str, level_name: &str) -> bool {
    auto_stamp(file, level_name).is_some()
}

/// Delete old automatic backups of this world. Kept: the newest `latest`
/// (at least one), and the newest of each of the last [`KEEP_DAYS`] days that
/// have one. Nothing else in the folder is touched. Returns what was deleted.
pub fn prune(server: &Path, level_name: &str, latest: usize) -> Vec<String> {
    prune_days(server, level_name, latest, KEEP_DAYS)
}

/// [`prune`], keeping one a day for `keep_days` days.
pub fn prune_days(server: &Path, level_name: &str, latest: usize, keep_days: usize) -> Vec<String> {
    prune_kind(server, level_name, latest, keep_days, false)
}

/// [`prune_days`] for the backups taken because a restart asked for one. The
/// two kinds are counted apart (by the note beside each), so that restarting
/// never costs a backup the schedule made, nor the other way round.
pub fn prune_restarts(server: &Path, level_name: &str, latest: usize, keep_days: usize) -> Vec<String> {
    prune_kind(server, level_name, latest, keep_days, true)
}

fn prune_kind(server: &Path, level_name: &str, latest: usize, keep_days: usize, restarts: bool) -> Vec<String> {
    let dir = server.join(BACKUPS_FOLDER);
    let before_restart = |f: &str| crate::mcnotes::read(server, f).is_some_and(|n| n.why == crate::mcnotes::Why::BeforeRestart);
    let files: Vec<String> = list_backups(server).into_iter().map(|b| b.file).collect();
    let mut auto: Vec<(&str, u32, &String)> =
        files.iter().filter_map(|f| auto_stamp(f, level_name).map(|(stamp, n)| (stamp, n, f))).collect();
    auto.retain(|(_, _, f)| before_restart(f) == restarts);
    auto.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    let mut days: Vec<&str> = Vec::new();
    let mut deleted = Vec::new();
    for (i, (stamp, _, file)) in auto.into_iter().enumerate() {
        let day = &stamp[..10];
        let newest_of_day = !days.contains(&day) && days.len() < keep_days;
        if newest_of_day {
            days.push(day);
        }
        if i < latest.max(1) || newest_of_day {
            continue;
        }
        if fs::remove_file(dir.join(file)).is_ok() {
            crate::mcnotes::remove(server, file);
            deleted.push(file.clone());
        }
    }
    deleted
}

/// Every finished backup, newest first.
pub fn list_backups(server: &Path) -> Vec<Backup> {
    let Ok(entries) = fs::read_dir(server.join(BACKUPS_FOLDER)) else { return Vec::new() };
    let mut list: Vec<Backup> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            if !file.to_ascii_lowercase().ends_with(".zip") {
                return None;
            }
            let meta = e.metadata().ok()?;
            Some(Backup { file, size: meta.len(), modified: meta.modified().ok() })
        })
        .collect();
    list.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| b.file.cmp(&a.file)));
    list
}

/// Put a backup back. The server must be stopped. The current world folders
/// move to `banada-backups/replaced-<stamp>/` first; then the zip is unpacked.
/// Only folders named after the world are unpacked, and no entry may leave them.
pub fn restore(server: &Path, backup_file: &str, level_name: &str, stamp: &str) -> Result<()> {
    if !plain_name(backup_file) || !plain_name(level_name) {
        return Err(Error::Invalid("That backup or world name isn't a plain file name".into()));
    }
    let zip_path = server.join(BACKUPS_FOLDER).join(backup_file);
    let file = File::open(&zip_path).map_err(|e| Error::io(&zip_path, e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| Error::Invalid(format!("{backup_file} isn't a readable zip: {e}")))?;
    let allowed = [level_name.to_owned(), format!("{level_name}_nether"), format!("{level_name}_the_end")];

    // Check every entry before changing anything.
    let mut tops: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| Error::Invalid(format!("{backup_file} is damaged: {e}")))?;
        let Some(path) = entry.enclosed_name() else {
            return Err(Error::Invalid(format!("{backup_file} has an entry that would land outside the world")));
        };
        let top = match path.components().next() {
            Some(Component::Normal(top)) => top.to_string_lossy().into_owned(),
            _ => return Err(Error::Invalid(format!("{backup_file} has an odd entry: {}", path.display()))),
        };
        if !allowed.contains(&top) {
            return Err(Error::Invalid(format!(
                "{backup_file} holds \"{top}\", which isn't this world ({level_name}). Was it made for another world?"
            )));
        }
        if entry.is_symlink() {
            return Err(Error::Invalid(format!("{backup_file} contains a link, so it wasn't restored")));
        }
        if !tops.contains(&top) {
            tops.push(top);
        }
    }
    if tops.is_empty() {
        return Err(Error::Invalid(format!("{backup_file} is empty")));
    }

    // Unpack beside the world first: a full disk or a bad file then changes nothing.
    let backups = server.join(BACKUPS_FOLDER);
    let unpacked = backups.join(format!("restoring-{stamp}"));
    fs::create_dir(&unpacked).map_err(|e| Error::io(&unpacked, e))?;
    let result = unpack(&mut archive, backup_file, &unpacked).and_then(|()| swap_world(server, level_name, stamp, &tops, &unpacked));
    // Only our own half-finished copy is in there.
    let _ = fs::remove_dir_all(&unpacked);
    result
}

fn unpack(archive: &mut zip::ZipArchive<File>, backup_file: &str, into: &Path) -> Result<()> {
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| Error::Invalid(format!("{backup_file} is damaged: {e}")))?;
        let Some(rel) = entry.enclosed_name() else { continue };
        let out = into.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| Error::io(&out, e))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let mut f = File::options().write(true).create_new(true).open(&out).map_err(|e| Error::io(&out, e))?;
        io::copy(&mut entry, &mut f).map_err(|e| Error::io(&out, e))?;
    }
    Ok(())
}

/// Move the world folders aside and the unpacked ones in, or neither.
fn swap_world(server: &Path, level_name: &str, stamp: &str, tops: &[String], unpacked: &Path) -> Result<()> {
    let olds = world_folders(server, level_name);
    for top in tops {
        let there = server.join(top);
        if fs::symlink_metadata(&there).is_ok() && !olds.contains(top) {
            return Err(Error::Invalid(format!("{} is a link or a file, so nothing was restored", there.display())));
        }
    }
    // Move what's there now aside (all world folders, so nothing mixes).
    let aside = server.join(BACKUPS_FOLDER).join(format!("replaced-{stamp}"));
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut steps = || -> Result<()> {
        for name in &olds {
            fs::create_dir_all(&aside).map_err(|e| Error::io(&aside, e))?;
            let (from, to) = (server.join(name), aside.join(name));
            if fs::symlink_metadata(&to).is_ok() {
                return Err(Error::Invalid(format!("{} already exists; try again in a moment", to.display())));
            }
            fs::rename(&from, &to).map_err(|e| Error::io(&from, e))?;
            moved.push((from, to));
        }
        for top in tops {
            let (from, to) = (unpacked.join(top), server.join(top));
            fs::rename(&from, &to).map_err(|e| Error::io(&to, e))?;
            moved.push((from, to));
        }
        Ok(())
    };
    let result = steps();
    if result.is_err() {
        for (from, to) in moved.iter().rev() {
            let _ = fs::rename(to, from);
        }
    }
    result
}

/// The newest crash report written since `since`: its path and first lines.
pub fn crash_report_since(server: &Path, since: SystemTime) -> Option<(PathBuf, Vec<String>)> {
    let dir = server.join("crash-reports");
    let newest = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(m, _)| *m >= since)
        .max_by_key(|(m, _)| *m)?;
    let lines = BufReader::new(File::open(&newest.1).ok()?).lines().map_while(|l| l.ok()).take(60).collect();
    Some((newest.1, lines))
}

/// The "Description:" line and the first line of the error, from a crash report.
pub fn crash_summary(lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(i) = lines.iter().position(|l| l.starts_with("Description:")) {
        out.push(lines[i].clone());
        if let Some(err) = lines[i + 1..].iter().find(|l| !l.trim().is_empty()) {
            out.push(err.trim().to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-mcbackup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, rel: &str, text: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    #[test]
    fn backs_up_and_restores_a_world() {
        let s = temp("roundtrip");
        write(&s, "igloo/level.dat", "L1");
        write(&s, "igloo/region/r.0.0.mca", "R1");
        write(&s, "igloo/session.lock", "lock");
        write(&s, "igloo_nether/DIM-1/region/r.mca", "N1");
        write(&s, "other/keep.txt", "not the world");
        let mut seen = Vec::new();
        let zip = backup(&s, "igloo", "2026-12-20_10-00-00", false, &mut |p| seen.push(p.to_owned())).unwrap();
        assert_eq!(zip, s.join("banada-backups/igloo-2026-12-20_10-00-00.zip"));
        assert!(seen.contains(&"igloo/region/r.0.0.mca".to_owned()));
        assert!(!seen.iter().any(|p| p.ends_with("session.lock")));
        assert!(!s.join("banada-backups/igloo-2026-12-20_10-00-00.zip.part").exists());
        // Same stamp again: a new name, never replacing.
        let second = backup(&s, "igloo", "2026-12-20_10-00-00", false, &mut |_| {}).unwrap();
        assert!(second.ends_with("igloo-2026-12-20_10-00-00-1.zip"));
        assert_eq!(list_backups(&s).len(), 2);

        // The world changes; restore puts the backup back and keeps the changed one.
        write(&s, "igloo/level.dat", "L2");
        write(&s, "igloo/new.dat", "new");
        restore(&s, "igloo-2026-12-20_10-00-00.zip", "igloo", "2026-12-20_11-00-00").unwrap();
        assert_eq!(fs::read_to_string(s.join("igloo/level.dat")).unwrap(), "L1");
        assert!(!s.join("igloo/new.dat").exists());
        assert_eq!(fs::read_to_string(s.join("igloo_nether/DIM-1/region/r.mca")).unwrap(), "N1");
        assert_eq!(fs::read_to_string(s.join("banada-backups/replaced-2026-12-20_11-00-00/igloo/level.dat")).unwrap(), "L2");
        assert_eq!(fs::read_to_string(s.join("banada-backups/replaced-2026-12-20_11-00-00/igloo/new.dat")).unwrap(), "new");
        assert_eq!(fs::read_to_string(s.join("other/keep.txt")).unwrap(), "not the world");
        let _ = fs::remove_dir_all(s);
    }

    #[test]
    fn refuses_bad_backups() {
        let s = temp("bad");
        write(&s, "world/level.dat", "W");
        fs::create_dir_all(s.join(BACKUPS_FOLDER)).unwrap();
        let make = |name: &str, entries: &[&str]| {
            let mut w = zip::ZipWriter::new(File::create(s.join(BACKUPS_FOLDER).join(name)).unwrap());
            for e in entries {
                w.start_file(*e, zip::write::SimpleFileOptions::default()).unwrap();
            }
            w.finish().unwrap();
        };
        make("escape.zip", &["world/../../evil.txt"]);
        make("other.zip", &["mods/evil.jar"]);
        make("empty.zip", &[]);
        for bad in ["escape.zip", "other.zip", "empty.zip", "missing.zip", "../x.zip"] {
            assert!(restore(&s, bad, "world", "t").is_err(), "{bad}");
        }
        // Nothing was moved.
        assert_eq!(fs::read_to_string(s.join("world/level.dat")).unwrap(), "W");
        assert!(!s.join(BACKUPS_FOLDER).join("replaced-t").exists());
        assert!(backup(&s, "nope", "t", false, &mut |_| {}).is_err());
        assert!(backup(&s, "../world", "t", false, &mut |_| {}).is_err());
        let _ = fs::remove_dir_all(s);
    }

    #[test]
    fn a_backup_needs_room() {
        let s = temp("room");
        write(&s, "world/level.dat", "12345");
        write(&s, "world_nether/DIM-1/r.mca", "123");
        write(&s, "mods/a.jar", "not the world");
        assert_eq!(world_size(&s, "world"), 8);
        assert!(check_room(&s, "world", None).is_ok());
        assert!(check_room(&s, "world", Some(u64::MAX)).is_ok());
        assert!(check_room(&s, "world", Some(1000)).unwrap_err().to_string().contains("enough free disk space"));
        let _ = fs::remove_dir_all(s);
    }

    #[test]
    fn finds_new_crash_reports() {
        let s = temp("crash");
        let before = SystemTime::now() - std::time::Duration::from_secs(5);
        assert!(crash_report_since(&s, before).is_none());
        write(
            &s,
            "crash-reports/crash-2026-12-20_10.00.00-server.txt",
            "---- Minecraft Crash Report ----\n// Oops.\n\nTime: today\nDescription: Exception in server tick loop\n\njava.lang.NullPointerException: boom\n\tat x.y\n",
        );
        let (path, lines) = crash_report_since(&s, before).unwrap();
        assert!(path.ends_with("crash-2026-12-20_10.00.00-server.txt"));
        assert_eq!(crash_summary(&lines), ["Description: Exception in server tick loop", "java.lang.NullPointerException: boom"]);
        assert!(crash_report_since(&s, SystemTime::now() + std::time::Duration::from_secs(60)).is_none());
        let _ = fs::remove_dir_all(s);
    }

    #[test]
    fn a_restarts_backups_and_the_schedules_are_tidied_apart() {
        use crate::mcnotes::{self, Note, Why};
        let s = temp("prune-restarts");
        let dir = s.join(BACKUPS_FOLDER);
        fs::create_dir_all(&dir).unwrap();
        let name = |hour: u32| format!("world-2026-02-01_{hour:02}-00-00-auto.zip");
        for hour in 0..6 {
            fs::write(dir.join(name(hour)), b"zip").unwrap();
            let why = if hour < 3 { Why::Schedule } else { Why::BeforeRestart };
            mcnotes::write(&s, &name(hour), &Note { why, minecraft: None, mods: Vec::new() }).unwrap();
        }
        // The newest of all are restarts: they cost the schedule nothing.
        assert!(prune_days(&s, "world", 3, 0).is_empty());
        assert_eq!(prune_restarts(&s, "world", 1, 0), [name(4), name(3)]);
        assert_eq!(prune_days(&s, "world", 1, 0), [name(1), name(0)]);
        assert_eq!(list_backups(&s).len(), 2);
        assert!(mcnotes::read(&s, &name(3)).is_none() && mcnotes::read(&s, &name(0)).is_none());
        let _ = fs::remove_dir_all(&s);
    }

    #[test]
    fn prune_deletes_only_old_automatic_backups() {
        let s = temp("prune");
        let dir = s.join(BACKUPS_FOLDER);
        fs::create_dir_all(&dir).unwrap();
        let mut names = vec![
            "world-2026-01-01_10-00-00.zip".to_owned(),
            "world-2026-01-01_10-00-00-mine.zip".to_owned(),
            "other-2026-01-01_10-00-00-auto.zip".to_owned(),
            "world-auto.zip".to_owned(),
        ];
        // Three a day for ten days.
        for day in 1..=10 {
            for hour in [8, 12, 16] {
                names.push(format!("world-2026-02-{day:02}_{hour:02}-00-00-auto.zip"));
            }
        }
        for n in &names {
            fs::write(dir.join(n), "x").unwrap();
        }
        let deleted = prune(&s, "world", 4);
        let left = |n: &str| dir.join(n).exists();
        for n in &names[..4] {
            assert!(left(n), "{n}");
        }
        // The last four, then one a day back to seven days.
        for n in ["10_16", "10_12", "10_08", "09_16", "08_16", "04_16"] {
            assert!(left(&format!("world-2026-02-{n}-00-00-auto.zip")), "{n}");
        }
        assert!(!left("world-2026-02-09_12-00-00-auto.zip"));
        assert!(!left("world-2026-02-03_16-00-00-auto.zip"));
        assert_eq!(deleted.len(), 30 - 9);
        assert!(is_auto("world-2026-02-10_16-00-00-auto-2.zip", "world"));
        assert!(!is_auto("world-2026-02-10_16-00-00.zip", "world"));
    }

}

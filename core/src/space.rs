//! Disk space: how big folders are, and clearing the few throwaway ones the
//! app offers to clean. Nothing here ever follows a link or a junction, so a
//! walk can't wander out of the folder it was given.

use std::{
    fs::{self, Metadata},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

use crate::paths::is_redirect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measure {
    pub bytes: u64,
    pub files: u64,
}

impl Measure {
    fn add(&mut self, other: Measure) {
        self.bytes += other.bytes;
        self.files += other.files;
    }
}

/// One thing inside a measured folder.
#[derive(Clone, Debug)]
pub struct Child {
    pub path: PathBuf,
    pub folder: bool,
    pub size: Measure,
}

/// The size a file takes here. A cloud file that isn't downloaded (OneDrive's
/// "online only") says how big it is but takes no room.
fn on_disk(meta: &Metadata) -> u64 {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
        if meta.file_attributes() & (OFFLINE | RECALL_ON_DATA_ACCESS) != 0 {
            return 0;
        }
    }
    meta.len()
}

/// What is in `dir`, without links. Folders that can't be read count as empty.
fn entries(dir: &Path) -> impl Iterator<Item = (PathBuf, Metadata)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        // `DirEntry::metadata` describes a link itself, never its target.
        .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
        .filter(|(_, meta)| !is_redirect(meta))
}

/// How big `dir` is, all the way down. Stops early once `cancel` is set.
pub fn measure(dir: &Path, cancel: &AtomicBool) -> Measure {
    let mut total = Measure::default();
    let mut open = vec![dir.to_path_buf()];
    while let Some(dir) = open.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        for (path, meta) in entries(&dir) {
            if meta.is_dir() {
                open.push(path);
            } else {
                total.add(Measure { bytes: on_disk(&meta), files: 1 });
            }
        }
    }
    total
}

/// The size of `dir` and of its `keep` biggest things.
pub fn biggest(dir: &Path, keep: usize, cancel: &AtomicBool) -> (Measure, Vec<Child>) {
    let mut total = Measure::default();
    let mut children = Vec::new();
    for (path, meta) in entries(dir) {
        let folder = meta.is_dir();
        let size = if folder { measure(&path, cancel) } else { Measure { bytes: on_disk(&meta), files: 1 } };
        total.add(size);
        children.push(Child { path, folder, size });
    }
    children.sort_by_key(|c| std::cmp::Reverse(c.size.bytes));
    children.truncate(keep);
    (total, children)
}

/// A folder whose contents may be deleted: `sub` below `base`. The folder
/// itself always stays.
#[derive(Clone, Debug)]
pub struct CleanDir {
    pub base: PathBuf,
    /// Written in the app, with `/` between the names; never from outside.
    pub sub: &'static str,
}

impl CleanDir {
    /// The folder, if it is there and safe to empty: below a real base (not a
    /// drive's root), and no step down to it is a link to somewhere else.
    pub fn resolve(&self) -> Option<PathBuf> {
        use std::path::Component;
        let names = self.base.components().filter(|c| matches!(c, Component::Normal(_))).count();
        if !self.base.is_absolute() || names == 0 || self.sub.is_empty() {
            return None;
        }
        let mut dir = self.base.clone();
        for part in self.sub.split('/') {
            if part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':']) {
                return None;
            }
            dir.push(part);
            let meta = fs::symlink_metadata(&dir).ok()?;
            if is_redirect(&meta) || !meta.is_dir() {
                return None;
            }
        }
        // The exact form of the path: on Windows the usual one drops a dot or
        // space at the end of a name, which could mean a different file.
        fs::canonicalize(dir).ok()
    }
}

/// When something was last made or changed. A file unpacked today keeps its old
/// "changed" date, so the later of the two counts.
fn touched(meta: &Metadata) -> Option<SystemTime> {
    let changed = meta.modified().ok()?;
    Some(meta.created().map_or(changed, |made| made.max(changed)))
}

/// Was everything in this file or folder left alone for `age`? A folder with
/// anything newer in it (or anything that can't be read) is still in use.
fn untouched(path: &Path, meta: &Metadata, age: Duration, now: SystemTime) -> bool {
    let old = touched(meta).and_then(|t| now.duration_since(t).ok()).is_some_and(|d| d >= age);
    if !old || !meta.is_dir() {
        return old;
    }
    let Ok(inside) = fs::read_dir(path) else { return false };
    inside.into_iter().all(|entry| {
        let Ok((path, meta)) = entry.and_then(|e| Ok((e.path(), e.metadata()?))) else { return false };
        // A link is never followed; its own date still counts.
        if is_redirect(&meta) {
            return touched(&meta).and_then(|t| now.duration_since(t).ok()).is_some_and(|d| d >= age);
        }
        untouched(&path, &meta, age, now)
    })
}

/// The things directly in `dir` that a cleaning would take.
fn due(dir: &Path, age: Option<Duration>, now: SystemTime) -> impl Iterator<Item = (PathBuf, Metadata)> + '_ {
    entries(dir).filter(move |(path, meta)| age.is_none_or(|age| untouched(path, meta, age, now)))
}

/// What [`clear`] would delete. With `age`, only what was left alone that long.
pub fn survey(target: &CleanDir, age: Option<Duration>, now: SystemTime, cancel: &AtomicBool) -> Measure {
    let mut total = Measure::default();
    let Some(dir) = target.resolve() else { return total };
    for (path, meta) in due(&dir, age, now) {
        total.add(if meta.is_dir() { measure(&path, cancel) } else { Measure { bytes: on_disk(&meta), files: 1 } });
    }
    total
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleared {
    pub freed: Measure,
    /// Files that wouldn't go: in use, or not ours to delete.
    pub left: u64,
}

impl Cleared {
    pub fn add(&mut self, other: Cleared) {
        self.freed.add(other.freed);
        self.left += other.left;
    }
}

/// Delete what is in the folder, one file at a time. What is in use stays, and
/// so do links and the folders that hold them.
pub fn clear(target: &CleanDir, age: Option<Duration>, now: SystemTime) -> Cleared {
    let mut done = Cleared::default();
    let Some(dir) = target.resolve() else { return done };
    let due: Vec<_> = due(&dir, age, now).collect();
    for (path, _) in due {
        // Looked at again: it may have come into use since the list was made.
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if !is_redirect(&meta) && age.is_none_or(|age| untouched(&path, &meta, age, now)) {
            remove(&path, &meta, age.map(|age| (age, now)), &mut done);
        }
    }
    done
}

fn remove(path: &Path, meta: &Metadata, keep_new: Option<(Duration, SystemTime)>, done: &mut Cleared) {
    if meta.is_dir() {
        // Looked at again right before going in, in case it was swapped.
        if fs::symlink_metadata(path).map_or(true, |m| is_redirect(&m) || !m.is_dir()) {
            return;
        }
        for (inside, meta) in entries(path) {
            remove(&inside, &meta, keep_new, done);
        }
        // Only goes once it is empty.
        let _ = fs::remove_dir(path);
    } else {
        // Written to while the rest was being cleared: it stays.
        if keep_new.is_some_and(|(age, now)| fs::symlink_metadata(path).map_or(true, |m| !untouched(path, &m, age, now))) {
            done.left += 1;
            return;
        }
        let bytes = on_disk(meta);
        match fs::remove_file(path) {
            Ok(()) => done.freed.add(Measure { bytes, files: 1 }),
            Err(_) => done.left += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

    /// A throwaway folder under the system temp dir, deleted on drop.
    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("banada-space-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }

        fn file(&self, rel: &str, bytes: usize) -> PathBuf {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![0; bytes]).unwrap();
            path
        }

        fn cache(&self) -> CleanDir {
            CleanDir { base: self.0.clone(), sub: "app/cache" }
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn no() -> AtomicBool {
        AtomicBool::new(false)
    }

    /// A link to a folder: a junction on Windows (needs no special rights).
    fn link(from: &Path, to: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(to, from).unwrap();
        #[cfg(windows)]
        {
            // `cmd` reads a `/` in a path as a switch.
            let [from, to] = [from, to].map(|p| p.components().collect::<PathBuf>());
            let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(from).arg(to).output().unwrap();
            assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        }
    }

    #[test]
    fn measures_and_finds_the_biggest() {
        let tmp = Tmp::new("measure");
        tmp.file("a/one", 10);
        tmp.file("a/deep/two", 20);
        tmp.file("b", 5);
        tmp.file("c", 1);
        let (total, children) = biggest(&tmp.0, 2, &no());
        assert_eq!(total, Measure { bytes: 36, files: 4 });
        assert_eq!(children.iter().map(|c| (c.folder, c.size.bytes)).collect::<Vec<_>>(), [(true, 30), (false, 5)]);
    }

    #[test]
    fn clearing_empties_the_folder_and_keeps_it() {
        let tmp = Tmp::new("clear");
        tmp.file("app/cache/one", 10);
        tmp.file("app/cache/deep/two", 20);
        let beside = tmp.file("app/settings", 3);
        let size = survey(&tmp.cache(), None, SystemTime::now(), &no());
        let done = clear(&tmp.cache(), None, SystemTime::now());
        assert_eq!(done, Cleared { freed: size, left: 0 });
        assert_eq!(size, Measure { bytes: 30, files: 2 });
        assert!(tmp.0.join("app/cache").is_dir() && beside.exists());
        assert_eq!(fs::read_dir(tmp.0.join("app/cache")).unwrap().count(), 0);
    }

    #[test]
    fn links_are_never_followed() {
        let tmp = Tmp::new("links");
        let kept = tmp.file("mine/keep", 100);
        tmp.file("app/cache/junk", 1);
        tmp.file("app/cache/folder/junk", 1);
        link(&tmp.0.join("app/cache/out"), &tmp.0.join("mine"));
        link(&tmp.0.join("app/cache/folder/out"), &tmp.0.join("mine"));
        assert_eq!(survey(&tmp.cache(), None, SystemTime::now(), &no()).files, 2);
        assert_eq!(measure(&tmp.0.join("app"), &no()).files, 2);
        clear(&tmp.cache(), None, SystemTime::now());
        assert!(kept.exists());
        assert!(!tmp.0.join("app/cache/junk").exists());
    }

    #[test]
    fn a_linked_way_down_is_refused() {
        let tmp = Tmp::new("linked-root");
        let kept = tmp.file("mine/cache/keep", 100);
        link(&tmp.0.join("app"), &tmp.0.join("mine"));
        assert_eq!(tmp.cache().resolve(), None);
        assert_eq!(clear(&tmp.cache(), None, SystemTime::now()), Cleared::default());
        assert!(kept.exists());
    }

    #[test]
    fn odd_targets_are_refused() {
        let tmp = Tmp::new("odd");
        tmp.file("app/cache/x", 1);
        for sub in ["", ".", "..", "app/..", "app//cache", "app\\cache"] {
            assert_eq!(CleanDir { base: tmp.0.clone(), sub }.resolve(), None, "{sub:?}");
        }
        let root = tmp.0.ancestors().last().unwrap().to_path_buf();
        assert_eq!(CleanDir { base: root, sub: "tmp" }.resolve(), None);
        assert_eq!(CleanDir { base: PathBuf::from("relative"), sub: "cache" }.resolve(), None);
    }

    /// Windows reads `x.` as `x` unless the path is in its exact form.
    #[cfg(windows)]
    #[test]
    fn a_name_ending_in_a_dot_is_not_its_neighbour() {
        let tmp = Tmp::new("dot");
        let plain = tmp.file("app/cache/x", 1);
        let exact = fs::canonicalize(tmp.0.join("app/cache")).unwrap();
        fs::write(exact.join("x."), [0; 2]).unwrap();
        let done = clear(&tmp.cache(), None, SystemTime::now());
        assert_eq!(done, Cleared { freed: Measure { bytes: 3, files: 2 }, left: 0 });
        assert!(!plain.exists());
    }

    #[test]
    fn only_what_was_left_alone_is_old_enough() {
        let tmp = Tmp::new("age");
        tmp.file("app/cache/old", 4);
        tmp.file("app/cache/folder/old", 4);
        let now = SystemTime::now();
        assert_eq!(survey(&tmp.cache(), Some(WEEK), now, &no()), Measure::default());
        assert_eq!(clear(&tmp.cache(), Some(WEEK), now), Cleared::default());
        // Eight days on, the same files count as forgotten.
        let later = now + WEEK + Duration::from_secs(24 * 60 * 60);
        assert_eq!(survey(&tmp.cache(), Some(WEEK), later, &no()).files, 2);
        // Something new in a folder keeps all of it.
        let fresh = tmp.file("app/cache/folder/new", 4);
        let ahead = fs::File::options().write(true).open(&fresh).unwrap();
        ahead.set_modified(later).unwrap();
        let done = clear(&tmp.cache(), Some(WEEK), later);
        assert_eq!(done.freed.files, 1);
        assert!(!tmp.0.join("app/cache/old").exists());
        assert!(tmp.0.join("app/cache/folder/old").exists() && fresh.exists());
    }
}

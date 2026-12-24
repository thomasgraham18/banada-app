//! One download: fetch the picked files into the destination folder.
//!
//! Nothing that's already there is ever overwritten. Each pick claims a free
//! name first ("Kit", else "Kit (1)", "Kit (2)", ...): a folder by creating
//! it, a file by creating its `.part`. Two downloads running at once can't
//! claim the same name, because creating fails if it already exists.
//!
//! Every file is downloaded with `banada_core::fetch` (resumes a transfer
//! that broke off, checks size and SHA-256) and only renamed to its real
//! name once it checks out. If the download fails or is cancelled,
//! everything it created is removed again.

use std::{
    fs::{self, OpenOptions},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use banada_core::{
    fetch::{self, BlobSource, Want},
    Error,
};

use super::tree::Pick;

/// How a download failed, in words for the player.
#[derive(Debug)]
pub enum JobError {
    /// The destination folder isn't there.
    NoFolder(PathBuf),
    Core(Error),
}

impl JobError {
    pub fn cancelled(&self) -> bool {
        matches!(self, JobError::Core(Error::Cancelled))
    }

    pub fn user_message(&self) -> String {
        match self {
            JobError::NoFolder(dir) => format!(
                "The folder {} isn't there anymore. Choose another folder on the Downloads page and try again.",
                dir.display()
            ),
            JobError::Core(Error::Cancelled) => "Cancelled. Nothing was kept.".into(),
            JobError::Core(Error::Network { .. }) => {
                "The download stopped because Banada couldn't get a file from the server. \
                 Check your internet connection and try again; if it keeps happening, tell the \
                 person who runs the server."
                    .into()
            }
            JobError::Core(Error::HashMismatch { .. } | Error::SizeMismatch { .. }) => {
                "A file didn't arrive intact, so it wasn't kept. Please try again, and tell the \
                 person who runs the server if it keeps happening."
                    .into()
            }
            JobError::Core(Error::PermissionDenied { .. }) => {
                "Windows wouldn't let Banada save into that folder. Choose another folder and try again.".into()
            }
            JobError::Core(e) => e.user_message(),
        }
    }
}

impl From<Error> for JobError {
    fn from(e: Error) -> Self {
        JobError::Core(e)
    }
}

/// Where a finished download put things: one path per pick.
#[derive(Debug, PartialEq, Eq)]
pub struct Done {
    pub paths: Vec<PathBuf>,
}

/// "name (n)", with the number before a file's extension.
pub fn numbered(name: &str, n: u32, is_file: bool) -> String {
    if n == 0 {
        return name.to_owned();
    }
    if is_file {
        if let Some((stem, ext)) = name.rsplit_once('.') {
            if !stem.is_empty() {
                return format!("{stem} ({n}).{ext}");
            }
        }
    }
    format!("{name} ({n})")
}

/// Highest " (n)" tried before giving up.
const MAX_COPIES: u32 = 999;

/// Everything created so far, to remove if the download doesn't finish.
#[derive(Default)]
struct Created {
    files: Vec<PathBuf>,
    /// In creation order: removed newest first, and only if empty.
    dirs: Vec<PathBuf>,
}

impl Created {
    fn undo(&mut self) {
        for file in self.files.drain(..).rev() {
            let _ = fs::remove_file(file);
        }
        for dir in self.dirs.drain(..).rev() {
            let _ = fs::remove_dir(dir);
        }
    }
}

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::io(path, e)
}

/// Claim a free folder name in `dest` by creating it.
fn claim_folder(dest: &Path, name: &str, created: &mut Created) -> Result<PathBuf, Error> {
    for n in 0..=MAX_COPIES {
        let path = dest.join(numbered(name, n, false));
        match fs::create_dir(&path) {
            Ok(()) => {
                created.dirs.push(path.clone());
                return Ok(path);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io(&path, e)),
        }
    }
    Err(io(&dest.join(name), ErrorKind::AlreadyExists.into()))
}

/// Move `from` to `to`, failing with `AlreadyExists` instead of replacing
/// a file that's already at `to` (plain `fs::rename` replaces on Windows).
fn rename_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
        let (from_w, to_w) = (wide(from), wide(to));
        // Flags 0: no MOVEFILE_REPLACE_EXISTING, so an existing `to` fails.
        // SAFETY: both are NUL-terminated wide strings that outlive the call.
        if unsafe { MoveFileExW(from_w.as_ptr(), to_w.as_ptr(), 0) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        fs::hard_link(from, to)?;
        fs::remove_file(from)
    }
}

/// A new, empty part file for `target` inside our own folder:
/// `<target>.part`, or `<target>.part1`, ... if a file of the pack already
/// has that name. Created with `create_new`, so it's always ours.
fn claim_part(target: &Path, created: &mut Created) -> Result<PathBuf, Error> {
    let first = fetch::part_path(target);
    for n in 0..=MAX_COPIES {
        let part = if n == 0 {
            first.clone()
        } else {
            let mut name = first.as_os_str().to_owned();
            name.push(n.to_string());
            PathBuf::from(name)
        };
        match OpenOptions::new().write(true).create_new(true).open(&part) {
            Ok(_) => {
                created.files.push(part.clone());
                return Ok(part);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io(&part, e)),
        }
    }
    Err(io(&first, ErrorKind::AlreadyExists.into()))
}

/// Claim a free file name in `dest`: one where neither the file nor its
/// `.part` exists, claimed by creating the `.part`. Returns the final path.
fn claim_file(dest: &Path, name: &str, created: &mut Created) -> Result<PathBuf, Error> {
    for n in 0..=MAX_COPIES {
        let path = dest.join(numbered(name, n, true));
        if fs::symlink_metadata(&path).is_ok() {
            continue;
        }
        let part = fetch::part_path(&path);
        match OpenOptions::new().write(true).create_new(true).open(&part) {
            Ok(_) => {
                created.files.push(part);
                return Ok(path);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io(&part, e)),
        }
    }
    Err(io(&dest.join(name), ErrorKind::AlreadyExists.into()))
}

/// Run a download. `progress` gets (bytes done, bytes total, what it's
/// doing: "Downloading x" or "Checking x").
pub fn run(
    source: &dyn BlobSource,
    dest: &Path,
    picks: &[Pick],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<Done, JobError> {
    if !dest.is_dir() {
        return Err(JobError::NoFolder(dest.to_path_buf()));
    }
    let mut created = Created::default();
    let result = run_inner(source, dest, picks, cancel, progress, &mut created);
    if result.is_err() {
        created.undo();
    }
    result.map_err(JobError::from)
}

fn run_inner(
    source: &dyn BlobSource,
    dest: &Path,
    picks: &[Pick],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64, &str),
    created: &mut Created,
) -> Result<Done, Error> {
    let total = picks
        .iter()
        .flat_map(|p| &p.files)
        .fold(0u64, |sum, (_, f)| sum.saturating_add(f.size));
    let mut done = 0u64;
    let mut paths = Vec::new();
    for pick in picks {
        if pick.is_folder {
            let folder = claim_folder(dest, &pick.name, created)?;
            for (rel, entry) in &pick.files {
                let target = folder.join(rel);
                // Sub-folders inside our own new folder.
                if let Some(parent) = target.parent() {
                    let mut missing = Vec::new();
                    let mut dir = parent;
                    while !dir.exists() {
                        missing.push(dir.to_path_buf());
                        match dir.parent() {
                            Some(up) => dir = up,
                            None => break,
                        }
                    }
                    for dir in missing.into_iter().rev() {
                        fs::create_dir(&dir).map_err(|e| io(&dir, e))?;
                        created.dirs.push(dir);
                    }
                }
                let part = claim_part(&target, created)?;
                fetch_one(source, entry, &part, cancel, done, total, progress)?;
                // Our own new folder, so the name is free unless the pack
                // itself names one file twice: then fail, never replace.
                rename_no_replace(&part, &target).map_err(|e| io(&target, e))?;
                created.files.push(target);
                done = done.saturating_add(entry.size);
            }
            paths.push(folder);
        } else {
            let (_, entry) = &pick.files[0];
            let mut target = claim_file(dest, &pick.name, created)?;
            let mut part = fetch::part_path(&target);
            fetch_one(source, entry, &part, cancel, done, total, progress)?;
            // Something else may take the name meanwhile: never replace
            // it, move to the next free name instead.
            loop {
                match rename_no_replace(&part, &target) {
                    Ok(()) => break,
                    // A folder in the way can fail as "access denied".
                    Err(e)
                        if e.kind() == ErrorKind::AlreadyExists
                            || fs::symlink_metadata(&target).is_ok() =>
                    {
                        let next = claim_file(dest, &pick.name, created)?;
                        let next_part = fetch::part_path(&next);
                        // Replaces only the empty claim we just made.
                        fs::rename(&part, &next_part).map_err(|e| io(&next_part, e))?;
                        (target, part) = (next, next_part);
                    }
                    Err(e) => return Err(io(&target, e)),
                }
            }
            created.files.push(target.clone());
            done = done.saturating_add(entry.size);
            paths.push(target);
        }
    }
    Ok(Done { paths })
}

fn fetch_one(
    source: &dyn BlobSource,
    entry: &banada_core::manifest::FileEntry,
    part: &Path,
    cancel: &AtomicBool,
    done: u64,
    total: u64,
    progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(), Error> {
    let name = entry
        .path
        .as_str()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    let want = Want {
        sha256: &entry.sha256,
        size: entry.size,
        what: entry.path.as_str(),
    };
    let downloading = format!("Downloading {name}");
    let checking = format!("Checking {name}");
    progress(done, total, &downloading);
    fetch::download_blob(source, want, part, cancel, &mut |have| {
        // Once every byte is here, the file is being checked.
        let status = if have == entry.size {
            &checking
        } else {
            &downloading
        };
        progress(done.saturating_add(have), total, status);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::downloads::tree::Tree;
    use banada_core::{
        fetch::DirBlobSource,
        manifest::{Manifest, Sha256},
    };
    use std::{collections::BTreeSet, sync::atomic::Ordering};

    struct Env {
        dir: PathBuf,
        source: DirBlobSource,
        tree: Tree,
    }

    impl Env {
        /// A pack with these files (path, content), blobs in a folder.
        fn new(name: &str, files: &[(&str, &[u8])]) -> Env {
            let dir = std::env::temp_dir().join(format!("banada-dl-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            let blobs = dir.join("blobs");
            let mut entries = Vec::new();
            for (path, bytes) in files {
                let hash = Sha256::of_bytes(bytes);
                let at = blobs.join(hash.prefix());
                fs::create_dir_all(&at).unwrap();
                fs::write(at.join(hash.to_hex()), bytes).unwrap();
                entries.push(format!(
                    r#"{{"location":"D","path":"{path}","sha256":"{hash}","size":{}}}"#,
                    bytes.len()
                ));
            }
            let json = format!(
                r#"{{"schema_version":3,"id":"t","game_id":"g","name":"T","version":"1.0.0",
                    "locations":{{"D":{{"kind":"downloads"}}}},"files":[{}]}}"#,
                entries.join(",")
            );
            let tree = Tree::new(&Manifest::parse(json.as_bytes()).unwrap()).unwrap();
            fs::create_dir_all(dir.join("out")).unwrap();
            Env {
                source: DirBlobSource(blobs),
                dir,
                tree,
            }
        }

        fn out(&self) -> PathBuf {
            self.dir.join("out")
        }

        fn run(&self, selected: &BTreeSet<String>) -> Result<Done, JobError> {
            let picks = self.tree.picks(selected);
            run(
                &self.source,
                &self.out(),
                &picks,
                &AtomicBool::new(false),
                &mut |_, _, _| {},
            )
        }

        /// Everything in the output folder, as sorted relative paths.
        fn listing(&self) -> Vec<String> {
            fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
                for e in fs::read_dir(dir).unwrap() {
                    let p = e.unwrap().path();
                    let rel = p
                        .strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    if p.is_dir() {
                        out.push(format!("{rel}/"));
                        walk(base, &p, out);
                    } else {
                        out.push(rel);
                    }
                }
            }
            let mut out = Vec::new();
            walk(&self.out(), &self.out(), &mut out);
            out.sort();
            out
        }
    }

    impl Drop for Env {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    const KIT: &[(&str, &[u8])] = &[
        ("Kit/README.txt", b"read me"),
        ("Kit/docs/guide.txt", b"a guide"),
    ];

    #[test]
    fn numbered_names() {
        assert_eq!(numbered("Kit", 0, false), "Kit");
        assert_eq!(numbered("Kit", 2, false), "Kit (2)");
        assert_eq!(numbered("v1.2", 1, false), "v1.2 (1)");
        assert_eq!(numbered("a.tar.gz", 1, true), "a.tar (1).gz");
        assert_eq!(numbered("README", 1, true), "README (1)");
        assert_eq!(numbered(".hidden", 1, true), ".hidden (1)");
    }

    #[test]
    fn a_whole_pack_keeps_its_folders_and_never_overwrites() {
        let env = Env::new("whole", KIT);
        let all = env.tree.all_paths();
        let done = env.run(&all).unwrap();
        assert_eq!(done.paths, [env.out().join("Kit")]);
        assert_eq!(
            fs::read(env.out().join("Kit/docs/guide.txt")).unwrap(),
            b"a guide"
        );

        // Again: a copy next to it, the first one untouched.
        fs::write(env.out().join("Kit/README.txt"), b"mine").unwrap();
        let again = env.run(&all).unwrap();
        assert_eq!(again.paths, [env.out().join("Kit (1)")]);
        assert_eq!(fs::read(env.out().join("Kit/README.txt")).unwrap(), b"mine");
        assert_eq!(
            env.listing(),
            [
                "Kit (1)/",
                "Kit (1)/README.txt",
                "Kit (1)/docs/",
                "Kit (1)/docs/guide.txt",
                "Kit/",
                "Kit/README.txt",
                "Kit/docs/",
                "Kit/docs/guide.txt"
            ]
        );
    }

    #[test]
    fn a_single_file_lands_on_its_own_and_gets_a_numbered_copy() {
        let env = Env::new("single", KIT);
        let one: BTreeSet<String> = ["Kit/README.txt".to_owned()].into();
        fs::write(env.out().join("README.txt"), b"mine").unwrap();
        // A stray part from something else blocks its name too.
        fs::write(env.out().join("README (1).txt.part"), b"x").unwrap();
        let done = env.run(&one).unwrap();
        assert_eq!(done.paths, [env.out().join("README (2).txt")]);
        assert_eq!(
            fs::read(env.out().join("README (2).txt")).unwrap(),
            b"read me"
        );
        assert_eq!(fs::read(env.out().join("README.txt")).unwrap(), b"mine");
        assert_eq!(
            env.listing(),
            ["README (1).txt.part", "README (2).txt", "README.txt"]
        );
    }

    #[test]
    fn a_failed_download_leaves_nothing_behind() {
        let env = Env::new("fails", KIT);
        // Break the second file's blob.
        let guide = &env
            .tree
            .files
            .iter()
            .find(|f| f.path.as_str().ends_with("guide.txt"))
            .unwrap()
            .sha256;
        fs::write(
            env.source.0.join(guide.prefix()).join(guide.to_hex()),
            b"tampered",
        )
        .unwrap();
        let err = env.run(&env.tree.all_paths()).unwrap_err();
        assert!(
            matches!(
                err,
                JobError::Core(Error::SizeMismatch { .. } | Error::HashMismatch { .. })
            ),
            "{err:?}"
        );
        assert!(err.user_message().contains("didn't arrive intact"));
        assert!(env.listing().is_empty(), "{:?}", env.listing());
    }

    #[test]
    fn cancel_removes_what_was_started() {
        let env = Env::new("cancel", KIT);
        let picks = env.tree.picks(&env.tree.all_paths());
        let cancel = AtomicBool::new(false);
        let err = run(
            &env.source,
            &env.out(),
            &picks,
            &cancel,
            &mut |done, _, _| {
                if done > 0 {
                    cancel.store(true, Ordering::Relaxed);
                }
            },
        )
        .unwrap_err();
        assert!(err.cancelled());
        assert!(env.listing().is_empty(), "{:?}", env.listing());
    }

    #[test]
    fn empty_files_download_in_folders_and_alone() {
        let env = Env::new("empty", &[("Kit/empty.txt", b""), ("Kit/a.txt", b"a")]);
        let done = env.run(&env.tree.all_paths()).unwrap();
        assert_eq!(done.paths, [env.out().join("Kit")]);
        assert_eq!(fs::read(env.out().join("Kit/empty.txt")).unwrap(), b"");
        let one: BTreeSet<String> = ["Kit/empty.txt".to_owned()].into();
        env.run(&one).unwrap();
        assert_eq!(fs::read(env.out().join("empty.txt")).unwrap(), b"");
    }

    #[test]
    fn a_file_named_like_another_files_part_is_kept() {
        // "X.part" sorts first and is placed; then "x" must not use it as
        // its part file ("x.part" is the same name on Windows).
        let env = Env::new(
            "partname",
            &[("Kit/X.part", b"first"), ("Kit/x", b"second")],
        );
        env.run(&env.tree.all_paths()).unwrap();
        assert_eq!(fs::read(env.out().join("Kit/X.part")).unwrap(), b"first");
        assert_eq!(fs::read(env.out().join("Kit/x")).unwrap(), b"second");
        assert_eq!(env.listing(), ["Kit/", "Kit/X.part", "Kit/x"]);
    }

    #[test]
    fn rename_no_replace_never_replaces() {
        let env = Env::new("noreplace", KIT);
        let (a, b) = (env.out().join("a"), env.out().join("b"));
        fs::write(&a, b"new").unwrap();
        fs::write(&b, b"mine").unwrap();
        let err = rename_no_replace(&a, &b).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&b).unwrap(), b"mine");
        fs::remove_file(&b).unwrap();
        rename_no_replace(&a, &b).unwrap();
        assert_eq!(fs::read(&b).unwrap(), b"new");
        assert!(!a.exists());
    }

    #[test]
    fn a_missing_destination_is_a_plain_error() {
        let env = Env::new("nodest", KIT);
        let picks = env.tree.picks(&env.tree.all_paths());
        let gone = env.dir.join("not-there");
        let err = run(
            &env.source,
            &gone,
            &picks,
            &AtomicBool::new(false),
            &mut |_, _, _| {},
        )
        .unwrap_err();
        assert!(matches!(err, JobError::NoFolder(_)));
        assert!(err.user_message().contains("isn't there anymore"));
    }
}

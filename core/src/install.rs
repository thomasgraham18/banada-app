//! Installing a manifest.
//!
//! Phases (so that a bad download never leaves the game half-modified):
//!  1. Resolve every target path. Any unsafe path fails here, before any change.
//!  2. Download every blob into a temp folder, a few at a time
//!     (`DOWNLOAD_WORKERS`), verifying size and SHA-256.
//!  3. Apply: for each file, back up what's there, record it in the receipt,
//!     then copy the verified file next to its target and rename it into place
//!     (the rename is atomic, so a target is never half-written).
//!
//! If phase 3 fails part-way, everything applied so far is rolled back.
//! Cancelling an update or repair before the first game file changes keeps
//! the installed version; cancelling a first install leaves nothing.

use std::{
    collections::HashSet,
    ffi::OsString,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256 as Hasher};

use crate::{
    error::{Error, Result},
    fetch,
    manifest::{Location, LocationKind, Manifest, RelPath, Sha256, SUPPORTED_SCHEMA_VERSION},
    paths::{same_path, Places},
    receipt::{self, CreatedDir, PreviousFile, Receipt, ReceiptFile, ReceiptState},
    uninstall::{self, UninstallReport},
};

pub use crate::fetch::{BlobSource, DirBlobSource};

/// What `install` is doing, for the progress screen. The phases always arrive
/// in this order: Downloading, Verifying, Extracting, Copying. `file` is the
/// pack-relative path currently being worked on (cheap to clone).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Bytes downloaded so far out of the total for all files. `reusing`:
    /// this file is being copied from the version already installed and
    /// checked, not downloaded.
    Downloading { done: u64, total: u64, file: Arc<str>, reusing: bool },
    /// Downloaded files whose size and SHA-256 have been checked.
    Verifying { done: usize, total: usize, file: Arc<str> },
    /// Backing up originals and preparing each file next to its destination.
    /// Nothing in the game is changed yet.
    Extracting { done: usize, total: usize, file: Arc<str> },
    /// Moving the prepared files into the game (the point of no return).
    Copying { done: usize, total: usize, file: Arc<str> },
    /// An existing file was copied into the backup folder (an event, not a phase).
    BackedUp { file: Arc<str> },
}

/// Everything `install` needs from the outside world, bundled so the function
/// signature stays small and tests can supply fakes.
pub struct InstallContext<'a> {
    /// Where each of the manifest's locations is (`Places::for_manifest`).
    pub places: &'a Places,
    /// App data folder (receipts, backups, temp downloads).
    pub data_dir: &'a Path,
    /// Shared by the download workers, so it must be `Sync`.
    pub blobs: &'a (dyn BlobSource + Sync),
    /// Set from the UI thread to stop, up to the first change to a game file.
    pub cancel: &'a AtomicBool,
    pub on_progress: &'a dyn Fn(Progress),
}

/// Hash a file by streaming it (mod files can be large).
pub fn hash_file(path: &Path) -> std::io::Result<Sha256> {
    let mut file = File::open(path)?;
    let mut hasher = Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(Sha256::from_bytes(hasher.finalize().into()))
}

/// Deletes a folder when dropped, so temp downloads are cleaned up on every exit path.
struct TempDir(PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Case-insensitive identity of a file within a manifest/receipt.
fn key(location: &str, path: &str) -> (String, String) {
    (location.to_lowercase(), path.to_lowercase())
}

/// Install `manifest`. `previous` is the existing receipt for this mod pack,
/// if any (an upgrade or a retry after a crash); it lets us keep the *original*
/// backups instead of backing up our own old files.
pub fn install(
    ctx: &InstallContext,
    manifest: &Manifest,
    manifest_sha256: Sha256,
    previous: Option<Receipt>,
) -> Result<Receipt> {
    if manifest.schema_version > SUPPORTED_SCHEMA_VERSION {
        return Err(Error::UnsupportedVersion {
            what: "manifest",
            found: manifest.schema_version,
            supported: SUPPORTED_SCHEMA_VERSION,
        });
    }

    // Phase 1: check every path up front, so a bad manifest fails before any
    // download or change. (Paths are checked again right before each write.)
    ctx.places.recheck()?;
    let mut targets = Vec::with_capacity(manifest.files.len());
    for f in &manifest.files {
        targets.push(ctx.places.resolve(&f.location, &f.path)?);
    }
    // Two locations can be the same folder (or one inside the other), so two
    // entries could land on one file: refuse, or the second would clobber
    // the first and its backup.
    check_no_overlap(&targets)?;
    // The folders the pack expects (e.g. a program's AppData folder) must be there.
    check_verify_files(ctx.places, manifest)?;
    if let Some(prev) = &previous {
        if prev.manifest_id != manifest.id {
            return Err(Error::Receipt("record belongs to a different mod".into()));
        }
    }

    // Phase 2: download and verify everything into a temp folder.
    let tmp = tmp_dir_for(ctx, manifest)?;
    download_all(ctx, manifest, &tmp.0, previous.as_ref())?;
    verify_all(ctx, manifest, &tmp.0)?;
    // Some updates change things straight away (below), so look once more.
    if ctx.cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let updating = previous.is_some();
    // False once something of the old version is gone: it can't be put back,
    // so finishing is the only way to leave the player a working one.
    let mut may_cancel = true;

    // The old install, with the folders it used (from its own record).
    let previous = match previous {
        // It wrote to other folders than this one will (the player picked a
        // different folder, or a location moved), so it is unrelated: undo
        // it fully first. (Folders that no longer exist are skipped.)
        Some(prev) if !same_places(&prev, ctx.places) => {
            uninstall::uninstall(ctx.data_dir, &prev)?;
            may_cancel = false;
            None
        }
        other => other,
    };

    // The new receipt starts out listing everything the old one owned, so at
    // every moment the receipt on disk accounts for every file we may have
    // changed (and every original we are holding a backup of).
    let mut owned: Vec<ReceiptFile> = Vec::new();
    // Files this version no longer has. They go at the end of `owned`, so
    // taking them out later doesn't move the others.
    let mut dropped: Vec<ReceiptFile> = Vec::new();
    if let Some(prev) = &previous {
        let wanted: HashSet<_> = manifest
            .files
            .iter()
            .map(|f| key(&f.location, f.path.as_str()))
            .collect();
        for file in &prev.files {
            if wanted.contains(&key(&file.location, file.path.as_str())) {
                owned.push(file.clone());
            } else {
                dropped.push(file.clone());
            }
        }
    }
    owned.extend(dropped.iter().cloned());

    // Phase 3: apply, journaling into the receipt as we go.
    let mut receipt = Receipt::new(&manifest.id, &manifest.game_id, &manifest.version, manifest_sha256, unix_now());
    // Every folder a recorded file lives in: this install's, plus the old
    // install's for files it still owns in a location this version dropped.
    receipt.locations = ctx.places.bases();
    if let Some(prev) = &previous {
        for file in &owned {
            let k = file.location.to_lowercase();
            if let (false, Some(base)) = (receipt.locations.contains_key(&k), prev.location(&k)) {
                receipt.locations.insert(k, base.to_path_buf());
            }
        }
    }
    receipt.files = owned;
    // Folders made by the install being upgraded are still ours to tidy (an
    // old record without the list keeps working the old way).
    if let Some(prev) = &previous {
        // Only those still in the same folder: if the player picked another
        // game folder, `mods` there is not the one we made.
        let now = ctx.places.bases();
        receipt.created_dirs = prev.created_dirs.as_ref().map(|dirs| {
            dirs.iter()
                .filter(|d| {
                    let k = d.location.to_lowercase();
                    match (now.get(&k), prev.location(&k)) {
                        (Some(new), Some(old)) => same_path(new, old),
                        _ => true,
                    }
                })
                .cloned()
                .collect()
        });
        // Their location may be one this version no longer uses: keep its folder.
        for dir in receipt.created_dirs.iter().flatten() {
            let k = dir.location.to_lowercase();
            if let (false, Some(base)) = (receipt.locations.contains_key(&k), prev.location(&k)) {
                receipt.locations.insert(k, base.to_path_buf());
            }
        }
    }
    // Dropped files are removed as late as possible, so Cancel still works
    // until then. One that is where a new file goes (or a folder of it) has
    // to go first.
    let remove_first = previous.as_ref().is_some_and(|prev| in_the_way(prev, &dropped, &targets));
    let backups_before = backup_names(ctx.data_dir, &manifest.id);
    let mut made_dirs = Vec::new();
    receipt::save(ctx.data_dir, &receipt)?;

    let mut removal_failed = false;
    let mut remove = |receipt: &mut Receipt| {
        let Some(prev) = &previous else { return Ok(()) };
        remove_dropped(ctx, prev, &dropped, receipt).inspect_err(|_| removal_failed = true)
    };
    let result = if remove_first {
        may_cancel = false;
        remove(&mut receipt).and_then(|()| apply(ctx, manifest, &tmp.0, &mut receipt, may_cancel, &mut made_dirs, &mut |_| Ok(())))
    } else {
        apply(ctx, manifest, &tmp.0, &mut receipt, may_cancel, &mut made_dirs, &mut remove)
    };

    match result {
        Ok(()) => {
            // Folders we made that this version no longer uses (it dropped
            // their files) are empty now: take them away.
            if let Some(created) = receipt.created_dirs.take() {
                let places = receipt.places();
                receipt.created_dirs = Some(uninstall::remove_created_dirs(&places, created));
            }
            // Forget old folders nothing recorded is in any more.
            let current = ctx.places.bases();
            let Receipt { locations, files, created_dirs, .. } = &mut receipt;
            locations.retain(|k, _| {
                current.contains_key(k)
                    || files.iter().any(|f| f.location.eq_ignore_ascii_case(k))
                    || created_dirs.iter().flatten().any(|d| d.location.eq_ignore_ascii_case(k))
            });
            receipt.state = ReceiptState::Complete;
            receipt::save(ctx.data_dir, &receipt)?;
            Ok(receipt)
        }
        Err(e) => {
            // Cancelled, or an old file couldn't be removed: no new file is in
            // the game yet, so the old version's record stands.
            if let Some(prev) = &previous {
                if removal_failed || matches!(e, Error::Cancelled) {
                    back_to(ctx, prev, &receipt, made_dirs, &backups_before)?;
                    return Err(e);
                }
            }
            // Put things back how we found them (for an upgrade that means the
            // original files, not the previous mod version). If even that fails,
            // the InProgress receipt and backups stay so a retry or uninstall
            // can finish the job.
            let _ = uninstall::uninstall(ctx.data_dir, &receipt);
            Err(match e {
                // Its usual message says nothing was changed.
                Error::PermissionDenied { path } if updating => Error::UpdateUndone { path },
                e => e,
            })
        }
    }
}

/// Is a file the new version drops where one of `targets` goes, or on the way
/// to it (or the other way round)?
fn in_the_way(prev: &Receipt, dropped: &[ReceiptFile], targets: &[PathBuf]) -> bool {
    let places = prev.places();
    let norm = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let targets: Vec<PathBuf> = targets.iter().map(|t| norm(t)).collect();
    dropped
        .iter()
        .filter_map(|f| places.resolve(&f.location, &f.path).ok())
        .map(|old| norm(&old))
        .any(|old| targets.iter().any(|new| new.starts_with(&old) || old.starts_with(new)))
}

/// Remove the files this version dropped and restore their originals, taking
/// them out of `receipt`.
fn remove_dropped(ctx: &InstallContext, prev: &Receipt, dropped: &[ReceiptFile], receipt: &mut Receipt) -> Result<()> {
    let places = prev.places();
    for file in dropped {
        let mut report = UninstallReport::default();
        uninstall::undo_file(&places, ctx.data_dir, prev, file, &mut report)?;
        // If the user had changed it (or its folder can't be reached now), it
        // stays ours so its backup isn't lost.
        if report.kept_modified.is_empty() && report.folder_missing.is_empty() {
            receipt.files.retain(|f| f != file);
        }
    }
    receipt::save(ctx.data_dir, receipt)
}

/// The files in the pack's backup folder.
fn backup_names(data_dir: &Path, manifest_id: &str) -> HashSet<OsString> {
    let dir = receipt::backups_dir(data_dir, manifest_id);
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name()).collect()
}

/// An update stopped before any new file went into the game: record the old
/// version again, then take away the folders and backups this run made.
fn back_to(
    ctx: &InstallContext,
    prev: &Receipt,
    receipt: &Receipt,
    made_dirs: Vec<CreatedDir>,
    backups_before: &HashSet<OsString>,
) -> Result<()> {
    // The record first: if this fails, the InProgress one still has its backups.
    receipt::save(ctx.data_dir, prev)?;
    uninstall::remove_created_dirs(&receipt.places(), made_dirs);
    let dir = receipt::backups_dir(ctx.data_dir, &prev.manifest_id);
    for name in backup_names(ctx.data_dir, &prev.manifest_id).difference(backups_before) {
        let _ = fs::remove_file(dir.join(name));
    }
    let _ = fs::remove_dir(&dir); // only if empty
    Ok(())
}

/// The folders above `rel` (in its location) that don't exist yet, as they
/// will be recorded once created.
fn missing_dirs(ctx: &InstallContext, location: &str, rel: &RelPath) -> Vec<CreatedDir> {
    let parts: Vec<&str> = rel.as_str().split('/').collect();
    let mut out = Vec::new();
    for depth in 1..parts.len() {
        let dir = parts[..depth].join("/");
        let Ok(dir_rel) = RelPath::new(&dir) else { return Vec::new() };
        match ctx.places.resolve(location, &dir_rel) {
            Ok(path) if !path.exists() => out.push(CreatedDir { location: location.to_lowercase(), path: dir_rel }),
            Ok(_) => {}
            Err(_) => return Vec::new(),
        }
    }
    out
}

fn tmp_dir_for(ctx: &InstallContext, manifest: &Manifest) -> Result<TempDir> {
    let dir = receipt::tmp_dir(ctx.data_dir, &manifest.id);
    let _ = fs::remove_dir_all(&dir); // leftovers from a crashed run
    fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    Ok(TempDir(dir))
}

/// Copy a file this pack installed before (per `previous`) into `part`,
/// if one with `want`'s hash is still in place: an update then only
/// downloads what changed. The copy is checked like any download, so a
/// file the player edited since is simply not used. Returns whether `part`
/// now holds the right bytes. `on_copied` gets the bytes copied so far.
fn reuse_installed(
    previous: Option<&Receipt>,
    want: fetch::Want,
    part: &Path,
    cancel: &AtomicBool,
    on_copied: &mut dyn FnMut(u64),
) -> Result<bool> {
    let Some(prev) = previous else { return Ok(false) };
    // Re-resolved from the record's own folders, never `resolved_path`.
    let places = prev.places();
    for old in prev.files.iter().filter(|f| f.installed_sha256 == *want.sha256) {
        let Ok(src) = places.resolve(&old.location, &old.path) else { continue };
        // Only a plain file of the right size is worth reading at all.
        match fs::symlink_metadata(&src) {
            Ok(m) if m.is_file() && m.len() == want.size => {}
            _ => continue,
        }
        match copy_checked(&src, part, want, cancel, on_copied) {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(e) => {
                let _ = fs::remove_file(part);
                if matches!(e, Error::Cancelled) {
                    return Err(e);
                }
            }
        }
        let _ = fs::remove_file(part);
    }
    Ok(false)
}

/// Copy `src` to `part` in one pass, hashing as it goes. Returns whether the
/// copy has exactly `want`'s size and hash.
fn copy_checked(
    src: &Path,
    part: &Path,
    want: fetch::Want,
    cancel: &AtomicBool,
    on_copied: &mut dyn FnMut(u64),
) -> Result<bool> {
    use std::io::Write;
    let mut from = File::open(src).map_err(|e| Error::io(src, e))?;
    let mut to = File::create(part).map_err(|e| Error::io(part, e))?;
    let mut hasher = Hasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut copied = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = from.read(&mut buf).map_err(|e| Error::io(src, e))?;
        if n == 0 {
            break;
        }
        copied += n as u64;
        if copied > want.size {
            return Ok(false); // grew since it was looked at
        }
        hasher.update(&buf[..n]);
        to.write_all(&buf[..n]).map_err(|e| Error::io(part, e))?;
        on_copied(copied);
    }
    to.sync_all().map_err(|e| Error::io(part, e))?;
    let hash = Sha256::from_bytes(hasher.finalize().into());
    Ok(copied == want.size && hash == *want.sha256)
}

/// How many files `download_all` fetches at the same time. Each file is its
/// own request through the tunnel, so a pack of many small files is limited by
/// the wait for each reply, not by bandwidth; a few at once hides that wait.
/// Kept small so a few friends installing together stay well under the admin
/// server's limit (32 responses at once; past it, requests are retried).
pub const DOWNLOAD_WORKERS: usize = 6;

/// What a download worker tells the thread running `download_all`.
enum WorkerNews {
    /// Worker `worker` has `have` bytes of `file` on disk.
    Bytes { worker: usize, have: u64, file: Arc<str> },
    /// Worker `worker` finished a file of `size` bytes.
    Done { worker: usize, size: u64 },
    /// Worker `worker` stopped with this error.
    Failed { worker: usize, error: Error },
}

fn download_all(ctx: &InstallContext, manifest: &Manifest, tmp: &Path, previous: Option<&Receipt>) -> Result<()> {
    let total = manifest
        .files
        .iter()
        .try_fold(0u64, |sum, f| sum.checked_add(f.size))
        .ok_or_else(|| Error::InvalidManifest("file sizes are impossibly large".into()))?;
    let mut done = 0u64;
    let first: Arc<str> = manifest.files.first().map_or("", |f| f.path.as_str()).into();
    (ctx.on_progress)(Progress::Downloading { done, total, file: first, reusing: false });

    // 1. Copy what the installed version already has (local, one at a time),
    // and list the rest. Two entries can share one blob (same content): it is
    // fetched once and the copy counts as done straight away.
    let mut seen: HashSet<Sha256> = HashSet::new();
    let mut to_fetch = Vec::new();
    for entry in &manifest.files {
        if !seen.insert(entry.sha256) {
            done += entry.size;
            continue;
        }
        if ctx.cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let dest = tmp.join(entry.sha256.to_hex());
        let part = fetch::part_path(&dest);
        let file: Arc<str> = entry.path.as_str().into();
        let want = fetch::Want {
            sha256: &entry.sha256,
            size: entry.size,
            what: entry.path.as_str(),
        };
        let base = done;
        let reused = reuse_installed(previous, want, &part, ctx.cancel, &mut |copied| {
            (ctx.on_progress)(Progress::Downloading {
                done: base + copied,
                total,
                file: file.clone(),
                reusing: true,
            });
        })?;
        if reused {
            fs::rename(&part, &dest).map_err(|e| Error::io(&dest, e))?;
            done += entry.size;
            (ctx.on_progress)(Progress::Downloading { done, total, file, reusing: true });
        } else {
            to_fetch.push(entry);
        }
    }
    if to_fetch.is_empty() {
        return Ok(());
    }

    // 2. Download the rest, several at once. Every file is still checked
    // against the manifest's size and SHA-256 by `download_blob` (and again by
    // `verify_all`), so the order they arrive in changes nothing.
    // Workers stop on `stop`, which mirrors the player's cancel and is also
    // set when any worker fails, so one bad file ends the whole download.
    let stop = AtomicBool::new(false);
    let next = AtomicUsize::new(0);
    let workers = DOWNLOAD_WORKERS.min(to_fetch.len());
    let (tx, rx) = mpsc::channel::<WorkerNews>();
    let blobs = ctx.blobs;
    let mut failure: Option<Error> = None;
    thread::scope(|scope| {
        for worker in 0..workers {
            let tx = tx.clone();
            let (stop, next, to_fetch) = (&stop, &next, &to_fetch);
            scope.spawn(move || loop {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let Some(entry) = to_fetch.get(next.fetch_add(1, Ordering::Relaxed)) else {
                    return;
                };
                let dest = tmp.join(entry.sha256.to_hex());
                let part = fetch::part_path(&dest);
                let file: Arc<str> = entry.path.as_str().into();
                let want = fetch::Want {
                    sha256: &entry.sha256,
                    size: entry.size,
                    what: entry.path.as_str(),
                };
                let result = fetch::download_blob(blobs, want, &part, stop, &mut |have| {
                    let _ = tx.send(WorkerNews::Bytes { worker, have, file: file.clone() });
                })
                .and_then(|()| fs::rename(&part, &dest).map_err(|e| Error::io(&dest, e)));
                let news = match result {
                    Ok(()) => WorkerNews::Done { worker, size: entry.size },
                    Err(error) => WorkerNews::Failed { worker, error },
                };
                let failed = matches!(news, WorkerNews::Failed { .. });
                let _ = tx.send(news);
                if failed {
                    return;
                }
            });
        }
        // Only the workers hold senders now, so `rx` ends when they all have.
        drop(tx);

        // Progress is reported from this thread only (`on_progress` need not
        // be shareable): bytes of finished files plus each worker's current one.
        let mut in_flight = vec![0u64; workers];
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(WorkerNews::Bytes { worker, have, file }) => {
                    in_flight[worker] = have;
                    let now = done + in_flight.iter().sum::<u64>();
                    (ctx.on_progress)(Progress::Downloading { done: now, total, file, reusing: false });
                }
                Ok(WorkerNews::Done { worker, size }) => {
                    in_flight[worker] = 0;
                    done += size;
                }
                Ok(WorkerNews::Failed { worker, error }) => {
                    in_flight[worker] = 0;
                    stop.store(true, Ordering::Relaxed);
                    // Keep the first real error: the others stopped because of it.
                    if failure.is_none() || matches!(failure, Some(Error::Cancelled)) {
                        failure = Some(error);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if ctx.cancel.load(Ordering::Relaxed) {
                stop.store(true, Ordering::Relaxed);
            }
        }
    });
    if ctx.cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    match failure {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Re-read every downloaded file from disk and check its SHA-256, so what we
/// verify is exactly what we are about to install.
fn verify_all(ctx: &InstallContext, manifest: &Manifest, tmp: &Path) -> Result<()> {
    let total = manifest.files.len();
    for (i, entry) in manifest.files.iter().enumerate() {
        if ctx.cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let what = entry.path.as_str();
        (ctx.on_progress)(Progress::Verifying {
            done: i,
            total,
            file: what.into(),
        });
        let path = tmp.join(entry.sha256.to_hex());
        let actual = hash_file(&path).map_err(|e| Error::io(&path, e))?;
        if actual != entry.sha256 {
            return Err(Error::HashMismatch {
                what: what.to_owned(),
                expected: entry.sha256.to_hex(),
                actual: actual.to_hex(),
            });
        }
    }
    (ctx.on_progress)(Progress::Verifying {
        done: total,
        total,
        file: "".into(),
    });
    Ok(())
}

/// A file prepared next to its destination, waiting to be moved into place.
struct Staged {
    part: PathBuf,
    target: PathBuf,
    /// For an upgrade: which receipt entry to replace once the file is in place.
    update: Option<(usize, ReceiptFile)>,
}

fn apply(
    ctx: &InstallContext,
    manifest: &Manifest,
    tmp: &Path,
    receipt: &mut Receipt,
    may_cancel: bool,
    made_dirs: &mut Vec<CreatedDir>,
    before_copy: &mut dyn FnMut(&mut Receipt) -> Result<()>,
) -> Result<()> {
    let mut staged: Vec<Staged> = Vec::new();
    let result = apply_inner(ctx, manifest, tmp, receipt, &mut staged, may_cancel, made_dirs, before_copy);
    if result.is_err() {
        // Don't leave prepared-but-unplaced files lying around the game folder.
        for s in &staged {
            let _ = fs::remove_file(&s.part);
        }
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn apply_inner(
    ctx: &InstallContext,
    manifest: &Manifest,
    tmp: &Path,
    receipt: &mut Receipt,
    staged: &mut Vec<Staged>,
    may_cancel: bool,
    made_dirs: &mut Vec<CreatedDir>,
    before_copy: &mut dyn FnMut(&mut Receipt) -> Result<()>,
) -> Result<()> {
    let cancelled = || may_cancel && ctx.cancel.load(Ordering::Relaxed);
    let total = manifest.files.len();

    // Pass 1 ("extract"): back up originals and copy each verified file next
    // to its destination. The game's own files are not touched in this pass.
    for (i, entry) in manifest.files.iter().enumerate() {
        if cancelled() {
            return Err(Error::Cancelled);
        }
        (ctx.on_progress)(Progress::Extracting {
            done: i,
            total,
            file: entry.path.as_str().into(),
        });

        // Resolve again right before writing: downloading took a while, and
        // the folders could have changed since the first check.
        ctx.places.recheck()?;
        let target = ctx.places.resolve(&entry.location, &entry.path)?;
        if let Some(parent) = target.parent() {
            let new_dirs = missing_dirs(ctx, &entry.location, &entry.path);
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
            // create_dir_all may have walked through something new; check again.
            ctx.places.resolve(&entry.location, &entry.path)?;
            // Remember the folders made just now (saved with the next record).
            made_dirs.extend(new_dirs.iter().cloned());
            if let Some(created) = &mut receipt.created_dirs {
                for dir in new_dirs {
                    if !created.contains(&dir) {
                        created.push(dir);
                    }
                }
            }
        }

        let k = key(&entry.location, entry.path.as_str());
        let existing = receipt
            .files
            .iter()
            .position(|f| key(&f.location, f.path.as_str()) == k);
        let had_backup_before = existing.is_some_and(|i| receipt.files[i].previous.is_some());
        let previous = decide_previous(
            ctx,
            &manifest.id,
            &target,
            entry.sha256,
            existing.map(|i| &receipt.files[i]),
        )?;
        // Tell the screen about backups made right now (not ones held from before).
        if previous.is_some() && !had_backup_before {
            (ctx.on_progress)(Progress::BackedUp {
                file: entry.path.as_str().into(),
            });
        }

        let record = ReceiptFile {
            location: entry.location.clone(),
            path: entry.path.clone(),
            resolved_path: target.clone(),
            installed_sha256: entry.sha256,
            size: entry.size,
            previous,
        };

        // New file: record BEFORE changing anything, so a crash right after
        // still leaves a record of the backup we just made. (An owned file's
        // old record keeps describing it until the new one is in place.)
        let update = match existing {
            Some(idx) => Some((idx, record)),
            None => {
                receipt.files.push(record);
                receipt::save(ctx.data_dir, receipt)?;
                None
            }
        };
        let part = stage_file(&tmp.join(entry.sha256.to_hex()), &target)?;
        staged.push(Staged {
            part,
            target,
            update,
        });
    }
    (ctx.on_progress)(Progress::Extracting {
        done: total,
        total,
        file: "".into(),
    });
    // The last chance to cancel.
    if cancelled() {
        return Err(Error::Cancelled);
    }
    before_copy(receipt)?;

    // Pass 2 ("copy"): rename each prepared file over its destination. Each
    // rename is atomic, so a target is never half-written. No cancelling here.
    for (i, (entry, s)) in manifest.files.iter().zip(staged.iter_mut()).enumerate() {
        (ctx.on_progress)(Progress::Copying {
            done: i,
            total,
            file: entry.path.as_str().into(),
        });
        // Staging took a while: check the folders once more before the move.
        ctx.places.recheck()?;
        ctx.places.resolve(&entry.location, &entry.path)?;
        fs::rename(&s.part, &s.target).map_err(|e| Error::io(&s.target, e))?;
        if let Some((idx, record)) = s.update.take() {
            receipt.files[idx] = record;
            receipt::save(ctx.data_dir, receipt)?;
        }
    }
    (ctx.on_progress)(Progress::Copying {
        done: total,
        total,
        file: "".into(),
    });
    Ok(())
}

/// What should uninstall restore for this file?
///
/// If an earlier install of ours owns the file, it already holds the true
/// original, and we keep pointing at it, but only if the file on disk is
/// still something we put there (or the original). If the user has edited it
/// since, their version is backed up instead so we never destroy it.
fn decide_previous(
    ctx: &InstallContext,
    manifest_id: &str,
    target: &Path,
    new_hash: Sha256,
    old: Option<&ReceiptFile>,
) -> Result<Option<PreviousFile>> {
    let current = match hash_file(target) {
        Ok(h) => Some(h),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(Error::io(target, e)),
    };
    if let Some(old) = old {
        let still_ours = match current {
            None => true,
            Some(h) => {
                h == old.installed_sha256
                    || h == new_hash // an earlier attempt already placed it
                    || old.previous.as_ref().is_some_and(|p| p.sha256 == h)
            }
        };
        if still_ours {
            return Ok(old.previous.clone());
        }
    }
    match current {
        Some(hash) => backup_existing(ctx, manifest_id, target, hash).map(Some),
        None => Ok(None),
    }
}

/// Copy an existing target into the backup folder (named by its hash).
fn backup_existing(
    ctx: &InstallContext,
    manifest_id: &str,
    target: &Path,
    hash: Sha256,
) -> Result<PreviousFile> {
    let backup = receipt::backup_path(ctx.data_dir, manifest_id, &hash);
    if !backup.exists() {
        if let Some(parent) = backup.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        // Copy to a temp name, verify, then rename: a crash mid-copy can't
        // leave a truncated file that later looks like a good backup.
        // (Copy, not move: the original stays put until it's replaced.)
        let part = backup.with_extension("part");
        fs::copy(target, &part).map_err(|e| Error::io(&part, e))?;
        let copied = hash_file(&part).map_err(|e| Error::io(&part, e))?;
        if copied != hash {
            let _ = fs::remove_file(&part);
            return Err(Error::Receipt(
                "the file changed while it was being backed up".into(),
            ));
        }
        fs::rename(&part, &backup).map_err(|e| Error::io(&backup, e))?;
    }
    Ok(PreviousFile { sha256: hash })
}

/// For each location the pack uses whose folder is found rather than picked:
/// if it names a verify file, that file must exist, or we've got the wrong
/// place (or the program it belongs to isn't installed). Checked before
/// anything is downloaded or changed. (Picked folders, `game` and `ask`, are
/// checked by whoever picks them, and the player may overrule that.)
fn check_verify_files(places: &Places, manifest: &Manifest) -> Result<()> {
    for (key, location) in manifest.used_locations() {
        let Some(verify) = &location.verify_file else {
            continue;
        };
        if location.kind.is_chosen() {
            continue;
        }
        if !places.resolve(key, verify)?.is_file() {
            return Err(Error::TargetNotFound {
                place: describe_place(location),
            });
        }
    }
    Ok(())
}

/// Refuse when two files would be the same file, or one would be a folder
/// that another file needs. Compared the way Windows compares names
/// (ignoring case), on the full paths.
fn check_no_overlap(targets: &[PathBuf]) -> Result<()> {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    let all: HashSet<String> = targets.iter().map(|t| norm(t)).collect();
    if all.len() != targets.len() {
        return Err(Error::Overlap);
    }
    for t in targets {
        // No other target may be one of this file's parent folders.
        if t.ancestors().skip(1).any(|a| all.contains(&norm(a))) {
            return Err(Error::Overlap);
        }
    }
    Ok(())
}

/// Plain English for where a location points, e.g. "the Foo folder in your AppData folder".
fn describe_place(location: &Location) -> String {
    let folder = location.folder.as_deref().map(str::trim).filter(|f| !f.is_empty());
    match (location.kind, folder) {
        (LocationKind::Custom, _) => format!(
            "the folder {}",
            location.path.as_deref().unwrap_or("").replace('/', "\\")
        ),
        (LocationKind::SteamWorkshop, _) => "the Steam Workshop item this mod needs".into(),
        (kind, Some(f)) => format!("the {} folder in your {} folder", f.replace('/', "\\"), kind.label()),
        (kind, None) => format!("what this mod needs in your {} folder", kind.label()),
    }
}

/// Does this install use the same folder as the earlier one for every
/// location both of them use? (A location only the old one used is handled
/// as dropped files, through the old record.)
fn same_places(prev: &Receipt, new: &Places) -> bool {
    prev.files.iter().all(|f| match (prev.location(&f.location), new.base(&f.location)) {
        (Some(old), Some(now)) => same_path(old, now),
        _ => true,
    })
}

/// Copy `src` to a sibling of `target` (named `<target>.banada-part`) and
/// return that path. Staging beside the target keeps the later rename on one
/// volume (so it's atomic) even when the game lives on a different drive
/// from our temp folder.
fn stage_file(src: &Path, target: &Path) -> Result<PathBuf> {
    let mut staged = target.as_os_str().to_owned();
    staged.push(".banada-part");
    let staged = PathBuf::from(staged);
    // A leftover from a crashed run is ours to replace; a link is not (fs::copy would follow it).
    match fs::symlink_metadata(&staged) {
        Ok(md) if md.file_type().is_symlink() || md.is_dir() => {
            return Err(Error::UnsafePath {
                path: staged.to_string_lossy().into_owned(),
                reason: "something is in the way of the staging file".into(),
            })
        }
        Ok(_) => fs::remove_file(&staged).map_err(|e| Error::io(&staged, e))?,
        Err(_) => {}
    }
    fs::copy(src, &staged).map_err(|e| {
        let _ = fs::remove_file(&staged);
        Error::io(&staged, e)
    })?;
    Ok(staged)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        manifest::{FileEntry, RelPath},
        paths::{KnownFolders, System},
    };
    use std::{cell::RefCell, collections::BTreeMap};

    const EXAMPLE: &str = include_str!("../../example-server/manifests/example-game.json");

    struct Env {
        base: PathBuf,
        /// The game folder the "player" picked.
        game: PathBuf,
        sys: System,
        data: PathBuf,
        blobs: DirBlobSource,
    }

    /// Fake system folders under `base`, `TEST_HOME` set to `base\home`, and
    /// Steam app 480 in `library` (if any).
    fn system(base: &Path, library: Option<PathBuf>) -> System {
        let home = base.join("home").to_string_lossy().into_owned();
        System {
            known: KnownFolders::under(base),
            env_var: Box::new(move |n| (n == "TEST_HOME").then(|| home.clone())),
            steam_library: Box::new(move |id| library.clone().filter(|_| id == 480)),
        }
    }

    impl Env {
        fn new(name: &str) -> Self {
            let base = std::env::temp_dir().join(format!("banada-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).unwrap();
            let library = base.join("lib");
            fs::create_dir_all(library.join("steamapps")).unwrap();
            let game = base.join("game");
            fs::create_dir_all(&game).unwrap();
            Env {
                data: base.join("data"),
                blobs: DirBlobSource(Path::new(env!("CARGO_MANIFEST_DIR")).join("../example-server/blobs")),
                sys: system(&base, Some(library)),
                game,
                base,
            }
        }
        fn docs(&self) -> PathBuf {
            self.base.join("documents")
        }
        fn appdata(&self) -> PathBuf {
            self.base.join("appdata")
        }
        /// The places for `m`, with the game folder picked.
        fn places(&self, m: &Manifest) -> Places {
            self.places_with(m, &[("GAME", self.game.clone())])
        }
        fn places_with(&self, m: &Manifest, chosen: &[(&str, PathBuf)]) -> Places {
            let chosen: BTreeMap<String, PathBuf> = chosen.iter().map(|(k, p)| (k.to_string(), p.clone())).collect();
            Places::for_manifest(m, &self.sys, &chosen).unwrap()
        }
        fn run(&self, manifest: &Manifest, prev: Option<Receipt>) -> Result<Receipt> {
            self.run_in(&self.places(manifest), manifest, prev)
        }
        fn run_in(&self, places: &Places, manifest: &Manifest, prev: Option<Receipt>) -> Result<Receipt> {
            let cancel = AtomicBool::new(false);
            let events = RefCell::new(Vec::new());
            let progress = |p| events.borrow_mut().push(p);
            let ctx = InstallContext {
                places,
                data_dir: &self.data,
                blobs: &self.blobs,
                cancel: &cancel,
                on_progress: &progress,
            };
            install(&ctx, manifest, Sha256::of_bytes(EXAMPLE.as_bytes()), prev)
        }
        /// Like `run`, but also returns the progress events, and lets the
        /// caller say whether the player has already pressed cancel.
        fn run_logged(&self, manifest: &Manifest, cancelled: bool) -> (Result<Receipt>, Vec<Progress>) {
            let places = self.places(manifest);
            let cancel = AtomicBool::new(cancelled);
            let events = RefCell::new(Vec::new());
            let progress = |p| events.borrow_mut().push(p);
            let ctx = InstallContext {
                places: &places,
                data_dir: &self.data,
                blobs: &self.blobs,
                cancel: &cancel,
                on_progress: &progress,
            };
            let result = install(&ctx, manifest, Sha256::of_bytes(EXAMPLE.as_bytes()), None);
            (result, events.into_inner())
        }
        /// Uninstall from the record alone, as the client does.
        fn uninstall(&self, r: &Receipt) -> UninstallReport {
            uninstall::uninstall(&self.data, r).unwrap()
        }
        fn load(&self) -> Option<Receipt> {
            receipt::load_with(&self.data, "example-game", &self.sys.known).unwrap()
        }
    }
    impl Drop for Env {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    /// The example pack: `GAME/mods/readme.txt`, `DOCUMENTS/My Games/Example Game/settings.ini`.
    /// Files are listed GAME first, so tests can use `files[0]` / `files[1]`.
    fn manifest() -> Manifest {
        let mut m = Manifest::parse(EXAMPLE.as_bytes()).unwrap();
        m.files.sort_by_key(|f| f.location != "GAME");
        m
    }

    /// Re-check a hand-edited manifest the way a client would.
    fn checked(m: Manifest) -> Manifest {
        Manifest::parse(&serde_json::to_vec(&m).unwrap()).unwrap()
    }

    #[test]
    fn installs_then_uninstalls_cleanly() {
        let env = Env::new("install");
        let r = env.run(&manifest(), None).unwrap();
        assert_eq!(r.state, ReceiptState::Complete);
        assert_eq!(fs::read(env.game.join("mods/readme.txt")).unwrap(), b"hello from mod file one\n");
        assert!(env.docs().join("My Games/Example Game/settings.ini").is_file());
        assert_eq!(env.load(), Some(r.clone()));
        // No leftovers from staging.
        assert!(!env.game.join("mods/readme.txt.banada-part").exists());
        assert!(!receipt::tmp_dir(&env.data, "example-game").exists());

        let report = env.uninstall(&r);
        assert_eq!((report.removed, report.restored), (2, 0));
        assert!(!env.game.join("mods/readme.txt").exists());
        assert!(env.load().is_none());
    }

    #[test]
    fn progress_phases_arrive_in_order_and_name_files() {
        let env = Env::new("phases");
        // Something already there, so a backup event is expected too.
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"my original").unwrap();

        let (result, events) = env.run_logged(&manifest(), false);
        result.unwrap();
        // Rank each event by phase; the ranks must never go backwards.
        let rank = |p: &Progress| match p {
            Progress::Downloading { .. } => 0,
            Progress::Verifying { .. } => 1,
            Progress::Extracting { .. } | Progress::BackedUp { .. } => 2,
            Progress::Copying { .. } => 3,
        };
        let ranks: Vec<_> = events.iter().map(rank).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "{events:?}");
        assert_eq!(*ranks.first().unwrap(), 0);
        assert_eq!(*ranks.last().unwrap(), 3);
        assert!(events.iter().any(|p| matches!(p, Progress::BackedUp { file } if &**file == "mods/readme.txt")));
        assert!(events
            .iter()
            .any(|p| matches!(p, Progress::Copying { done: 2, total: 2, .. })));
    }

    #[test]
    fn cancel_before_verify_changes_nothing() {
        let env = Env::new("cancel-early");
        let (result, _) = env.run_logged(&manifest(), true);
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(!env.game.join("mods/readme.txt").exists());
        assert!(env.load().is_none());
    }

    #[test]
    fn backs_up_and_restores_overwritten_files() {
        let env = Env::new("backup");
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"my original").unwrap();

        let r = env.run(&manifest(), None).unwrap();
        assert_ne!(fs::read(&target).unwrap(), b"my original");
        let report = env.uninstall(&r);
        assert_eq!(report.restored, 1);
        assert_eq!(fs::read(&target).unwrap(), b"my original");
    }

    #[test]
    fn uninstall_keeps_files_changed_since_install() {
        let env = Env::new("modified");
        let r = env.run(&manifest(), None).unwrap();
        let target = env.game.join("mods/readme.txt");
        fs::write(&target, b"user edited this").unwrap();

        let report = env.uninstall(&r);
        assert_eq!(report.kept_modified, vec![target.clone()]);
        assert_eq!(fs::read(&target).unwrap(), b"user edited this");
        // The folder holding a kept file stays.
        assert!(env.game.join("mods").is_dir());
    }

    #[test]
    fn uninstall_removes_folders_it_left_empty_but_not_the_bases() {
        let env = Env::new("empty-dirs");
        let r = env.run(&manifest(), None).unwrap();
        env.uninstall(&r);
        assert!(!env.game.join("mods").exists());
        assert!(!env.docs().join("My Games").exists());
        // The location bases themselves are never removed.
        assert!(env.game.is_dir());
        assert!(env.docs().is_dir());
    }

    #[test]
    fn uninstall_keeps_folders_that_hold_other_things() {
        let env = Env::new("busy-dirs");
        let r = env.run(&manifest(), None).unwrap();
        // The player put their own things next to ours.
        fs::write(env.game.join("mods/mine.txt"), b"mine").unwrap();
        fs::create_dir_all(env.docs().join("My Games/Other Game")).unwrap();

        env.uninstall(&r);
        assert!(!env.game.join("mods/readme.txt").exists());
        assert!(env.game.join("mods/mine.txt").is_file());
        // "Example Game" is empty now and goes; "My Games" still holds another game.
        assert!(!env.docs().join("My Games/Example Game").exists());
        assert!(env.docs().join("My Games/Other Game").is_dir());
    }

    #[test]
    fn folders_that_were_there_before_stay_even_when_empty() {
        let env = Env::new("own-dirs");
        // The player already had these (empty) folders.
        fs::create_dir_all(env.game.join("mods")).unwrap();
        fs::create_dir_all(env.docs().join("My Games")).unwrap();
        let r = env.run(&manifest(), None).unwrap();
        let created: Vec<&str> = r.created_dirs.as_ref().unwrap().iter().map(|d| d.path.as_str()).collect();
        assert_eq!(created, ["My Games/Example Game"]);
        // Saved in the record, so uninstall can use it later.
        assert_eq!(env.load().unwrap().created_dirs, r.created_dirs);

        env.uninstall(&r);
        assert!(env.game.join("mods").is_dir(), "the player's folder stays");
        assert!(env.docs().join("My Games").is_dir(), "the player's folder stays");
        assert!(!env.docs().join("My Games/Example Game").exists(), "ours goes");
    }

    #[test]
    fn an_upgrade_that_drops_files_takes_away_the_folders_it_made_for_them() {
        let env = Env::new("upgrade-dirs");
        let v1 = env.run(&manifest(), None).unwrap();
        assert!(env.docs().join("My Games/Example Game").is_dir());
        let mut m2 = manifest();
        m2.version = "2.0.0".into();
        m2.files.retain(|f| f.location == "GAME");
        let v2 = env.run(&m2, Some(v1)).unwrap();
        assert!(!env.docs().join("My Games").exists());
        let created: Vec<&str> = v2.created_dirs.as_ref().unwrap().iter().map(|d| d.path.as_str()).collect();
        assert_eq!(created, ["mods"]);
        env.uninstall(&v2);
        assert!(!env.game.join("mods").exists());
    }

    #[test]
    fn records_from_before_the_folder_list_tidy_up_as_before() {
        let env = Env::new("old-record-dirs");
        fs::create_dir_all(env.game.join("mods")).unwrap();
        let mut r = env.run(&manifest(), None).unwrap();
        r.created_dirs = None;
        env.uninstall(&r);
        // The old rule: any folder our files leave empty goes.
        assert!(!env.game.join("mods").exists());
        assert!(!env.docs().join("My Games").exists());
        assert!(env.game.is_dir());
    }

    #[test]
    fn uninstall_keeps_folders_of_restored_files() {
        let env = Env::new("restored-dirs");
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"my original").unwrap();
        let r = env.run(&manifest(), None).unwrap();
        env.uninstall(&r);
        assert_eq!(fs::read(&target).unwrap(), b"my original");
    }

    /// Counts how many blobs are being read at the same time, and makes each
    /// one slow to start like a request through the tunnel.
    struct Slow {
        inner: DirBlobSource,
        now: std::sync::atomic::AtomicUsize,
        peak: std::sync::atomic::AtomicUsize,
    }

    impl BlobSource for Slow {
        fn open(&self, sha256: &Sha256) -> Result<Box<dyn Read + '_>> {
            let n = self.now.fetch_add(1, Ordering::SeqCst) + 1;
            self.peak.fetch_max(n, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(50));
            // A busy PC may take a while to start the next one.
            let start = std::time::Instant::now();
            while self.peak.load(Ordering::SeqCst) < 2 && start.elapsed() < std::time::Duration::from_secs(2) {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let bytes = {
                let mut r = self.inner.open(sha256)?;
                let mut v = Vec::new();
                r.read_to_end(&mut v).unwrap();
                v
            };
            self.now.fetch_sub(1, Ordering::SeqCst);
            Ok(Box::new(std::io::Cursor::new(bytes)))
        }
    }

    #[test]
    fn downloads_several_files_at_once() {
        let env = Env::new("parallel");
        let m = manifest();
        let blobs: HashSet<_> = m.files.iter().map(|f| f.sha256).collect();
        assert!(blobs.len() > 1, "the example pack needs more than one file for this test");
        let slow = Slow { inner: DirBlobSource(env.blobs.0.clone()), now: 0.into(), peak: 0.into() };
        let places = env.places(&m);
        let cancel = AtomicBool::new(false);
        let events = std::sync::Mutex::new(Vec::new());
        let progress = |p| events.lock().unwrap().push(p);
        let ctx = InstallContext {
            places: &places,
            data_dir: &env.data,
            blobs: &slow,
            cancel: &cancel,
            on_progress: &progress,
        };
        install(&ctx, &m, Sha256::of_bytes(EXAMPLE.as_bytes()), None).unwrap();
        assert!(slow.peak.load(Ordering::SeqCst) > 1, "files were fetched one at a time");
        // Progress never goes backwards while files arrive out of order.
        let done: Vec<u64> = events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|p| match p {
                Progress::Downloading { done, .. } => Some(*done),
                _ => None,
            })
            .collect();
        assert!(done.windows(2).all(|w| w[0] <= w[1]), "{done:?}");
        assert_eq!(env.load().unwrap().files.len(), m.files.len());
    }

    #[test]
    fn one_bad_file_among_several_changes_nothing() {
        let mut env = Env::new("one-bad");
        // Every blob is right except the last one.
        let good = env.blobs.0.clone();
        let bad = env.base.join("mixedblobs");
        let files = manifest().files;
        for (i, f) in files.iter().enumerate() {
            let dir = bad.join(f.sha256.prefix());
            fs::create_dir_all(&dir).unwrap();
            let to = dir.join(f.sha256.to_hex());
            if i == files.len() - 1 {
                fs::write(to, vec![b'x'; f.size as usize]).unwrap();
            } else {
                fs::copy(good.join(f.sha256.prefix()).join(f.sha256.to_hex()), to).unwrap();
            }
        }
        env.blobs = DirBlobSource(bad);

        let err = env.run(&manifest(), None).unwrap_err();
        assert!(matches!(err, Error::HashMismatch { .. }), "{err}");
        assert!(!env.game.join("mods").exists());
        assert!(env.load().is_none());
    }

    #[test]
    fn corrupt_download_changes_nothing() {
        let mut env = Env::new("corrupt");
        // A blob folder whose content doesn't match its name.
        let bad = env.base.join("badblobs");
        for f in &manifest().files {
            let dir = bad.join(f.sha256.prefix());
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(f.sha256.to_hex()), vec![b'x'; f.size as usize]).unwrap();
        }
        env.blobs = DirBlobSource(bad);

        let err = env.run(&manifest(), None).unwrap_err();
        assert!(matches!(err, Error::HashMismatch { .. }), "{err}");
        assert!(!env.game.join("mods").exists());
        assert!(env.load().is_none());
    }

    #[test]
    fn upgrade_keeps_original_backup_and_drops_removed_files() {
        let env = Env::new("upgrade");
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"my original").unwrap();

        let v1 = env.run(&manifest(), None).unwrap();

        // v2 drops the Documents file but still ships readme.txt.
        let mut m2 = manifest();
        m2.version = "2.0.0".into();
        m2.files.retain(|f| f.location == "GAME");
        let v2 = env.run(&m2, Some(v1)).unwrap();

        assert!(!env.docs().join("My Games/Example Game/settings.ini").exists());
        assert_eq!(v2.files.len(), 1);
        // The backup is still the user's original, not our v1 file.
        let report = env.uninstall(&v2);
        assert_eq!(report.restored, 1);
        assert_eq!(fs::read(&target).unwrap(), b"my original");
    }

    #[test]
    fn kept_file_keeps_its_original_backup() {
        let env = Env::new("keepbackup");
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"my original").unwrap();
        let r = env.run(&manifest(), None).unwrap();
        fs::write(&target, b"user edited this").unwrap();

        let report = env.uninstall(&r);
        let dir = report.backups_kept_in.expect("backups must be kept");
        let backups: Vec<_> = fs::read_dir(dir).unwrap().collect();
        assert_eq!(backups.len(), 1);
    }

    #[test]
    fn upgrade_does_not_destroy_user_edits() {
        let env = Env::new("edits");
        let v1 = env.run(&manifest(), None).unwrap();
        let target = env.game.join("mods/readme.txt");
        fs::write(&target, b"user edited this").unwrap();

        let mut m2 = manifest();
        m2.version = "2.0.0".into();
        let v2 = env.run(&m2, Some(v1)).unwrap();
        assert_ne!(fs::read(&target).unwrap(), b"user edited this"); // mod file is in place

        // Uninstalling brings back the user's version, not nothing.
        env.uninstall(&v2);
        assert_eq!(fs::read(&target).unwrap(), b"user edited this");
    }

    #[test]
    fn upgrade_reuses_unchanged_files_instead_of_downloading() {
        let mut env = Env::new("reuse");
        let v1 = env.run(&manifest(), None).unwrap();
        // The server has nothing now: an update of unchanged files must
        // come from the installed copies.
        env.blobs = DirBlobSource(env.base.join("no-blobs"));
        let mut m2 = manifest();
        m2.version = "2.0.0".into();
        let v2 = env.run(&m2, Some(v1)).unwrap();
        assert_eq!(v2.version, "2.0.0");
        assert_eq!(fs::read(env.game.join("mods/readme.txt")).unwrap(), b"hello from mod file one\n");
    }

    #[test]
    fn an_edited_installed_file_is_not_reused() {
        let mut env = Env::new("noreuse");
        let v1 = env.run(&manifest(), None).unwrap();
        fs::write(env.game.join("mods/readme.txt"), b"user edited this").unwrap();
        env.blobs = DirBlobSource(env.base.join("no-blobs"));
        let mut m2 = manifest();
        m2.version = "2.0.0".into();
        // The edited copy fails the hash check, so it must be downloaded,
        // and the server doesn't have it.
        assert!(env.run(&m2, Some(v1.clone())).is_err());
        assert_eq!(fs::read(env.game.join("mods/readme.txt")).unwrap(), b"user edited this");
        assert_eq!(env.load(), Some(v1));
    }

    #[test]
    fn reusing_a_file_copies_in_one_checked_pass_and_can_be_cancelled() {
        let env = Env::new("copychecked");
        let src = env.base.join("src.bin");
        let part = env.base.join("dest.part");
        let body = vec![7u8; 600 * 1024]; // several read chunks
        fs::write(&src, &body).unwrap();
        let sha = Sha256::of_bytes(&body);
        let want = fetch::Want { sha256: &sha, size: body.len() as u64, what: "src.bin" };
        let no = AtomicBool::new(false);

        let mut seen = Vec::new();
        assert!(copy_checked(&src, &part, want, &no, &mut |n| seen.push(n)).unwrap());
        assert_eq!(fs::read(&part).unwrap(), body);
        assert!(seen.len() > 1, "progress while copying: {seen:?}");
        assert_eq!(seen.last(), Some(&(body.len() as u64)));

        // Different bytes of the same size: not reused.
        let other = Sha256::of_bytes(b"something else");
        let want_other = fetch::Want { sha256: &other, ..want };
        assert!(!copy_checked(&src, &part, want_other, &no, &mut |_| {}).unwrap());

        // A file larger than expected stops being read once it's too long.
        let short = fetch::Want { size: 1024, ..want };
        let mut most = 0;
        assert!(!copy_checked(&src, &part, short, &no, &mut |n| most = n).unwrap());
        assert!(most <= 1024);

        let stop = AtomicBool::new(true);
        assert!(matches!(copy_checked(&src, &part, want, &stop, &mut |_| {}), Err(Error::Cancelled)));
    }

    #[test]
    fn an_installed_file_of_the_wrong_size_is_not_read() {
        let mut env = Env::new("wrongsize");
        let v1 = env.run(&manifest(), None).unwrap();
        fs::write(env.game.join("mods/readme.txt"), vec![b'x'; 5000]).unwrap();
        env.blobs = DirBlobSource(env.base.join("no-blobs"));
        let mut m2 = manifest();
        m2.version = "2.0.0".into();
        let part = env.base.join("reuse.part");
        let entry = &m2.files[0];
        let want = fetch::Want { sha256: &entry.sha256, size: entry.size, what: "readme.txt" };
        let mut copied = 0;
        let no = AtomicBool::new(false);
        assert!(!reuse_installed(Some(&v1), want, &part, &no, &mut |n| copied = n).unwrap());
        assert_eq!(copied, 0, "the size check comes before any copying");
        assert!(!part.exists());
    }

    #[test]
    fn failed_upgrade_download_leaves_v1_intact() {
        let env = Env::new("failupgrade");
        let v1 = env.run(&manifest(), None).unwrap();

        let mut m2 = manifest();
        m2.version = "2.0.0".into();
        m2.files.push(FileEntry {
            location: "GAME".into(),
            path: RelPath::new("extra.txt").unwrap(),
            sha256: Sha256::of_bytes(b"not on the server"),
            size: 17,
            action: Default::default(),
        });
        assert!(env.run(&m2, Some(v1.clone())).is_err());

        assert!(env.game.join("mods/readme.txt").is_file());
        assert_eq!(env.load(), Some(v1));
    }

    #[cfg(windows)]
    #[test]
    fn rejects_unsafe_manifest_before_touching_anything() {
        // RelPath blocks `..` at parse time, so check the next layer: a junction.
        let env = Env::new("unsafe");
        let outside = env.base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let out = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(env.game.join("mods"))
            .arg(&outside)
            .output()
            .unwrap();
        assert!(out.status.success());
        let err = env.run(&manifest(), None).unwrap_err();
        assert!(matches!(err, Error::UnsafePath { .. }), "{err}");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }

    // ---------------------------------------------------------- locations ---

    /// The example pack as schema 1 wrote it (top-level `detection`).
    const V1_MANIFEST: &str = r#"{
      "schema_version": 1, "id": "example-game", "game_id": "example-game",
      "name": "Example Game", "version": "1.0.0",
      "detection": { "steam_appid": 480, "validation_exe": "ExampleGame.exe", "picker_hint": "Pick it." },
      "files": [
        { "root": "GAME", "path": "mods/readme.txt", "size": 24,
          "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" },
        { "root": "DOCUMENTS", "path": "My Games/Example Game/settings.ini", "size": 22,
          "sha256": "fc7026fa27fb17a54768cae9cc2ce6c8e849b1705ffd77ed18b63a6874f4eef2" }
      ]
    }"#;

    /// The example pack with the settings file moved to location `key`
    /// (as `settings.ini`, directly in it). `with_game` keeps the readme.
    fn moved(key: &str, location: Location, with_game: bool) -> Manifest {
        let mut m = manifest();
        m.locations.remove("DOCUMENTS");
        m.locations.insert(key.into(), location);
        m.files[1].location = key.into();
        m.files[1].path = RelPath::new("settings.ini").unwrap();
        if !with_game {
            m.files.retain(|f| f.location == key);
        }
        checked(m)
    }

    fn appdata(folder: &str, verify: Option<&str>) -> Location {
        Location {
            folder: Some(folder.into()),
            verify_file: verify.map(|v| RelPath::new(v).unwrap()),
            ..Location::new(LocationKind::AppData)
        }
    }

    #[test]
    fn game_and_appdata_locations_install_and_uninstall() {
        let env = Env::new("locations");
        let m = moved("Cfg", appdata("Example/Config", None), true);
        let r = env.run(&m, None).unwrap();

        let settings = env.appdata().join("Example").join("Config").join("settings.ini");
        assert!(settings.is_file());
        assert!(env.game.join("mods/readme.txt").is_file());
        assert_eq!(r.location("GAME"), Some(env.game.as_path()));
        assert_eq!(r.location("cfg"), settings.parent());
        assert_eq!(env.load(), Some(r.clone()));

        let report = env.uninstall(&env.load().unwrap());
        assert_eq!(report.removed, 2);
        assert!(!settings.exists());
        assert!(!env.game.join("mods/readme.txt").exists());
    }

    #[test]
    fn downloads_ask_and_custom_locations() {
        let env = Env::new("freeplaces");
        let mut m = manifest();
        m.locations.clear();
        m.locations.insert("DOWNLOADS".into(), Location::new(LocationKind::Downloads));
        m.locations.insert(
            "Tool".into(),
            Location {
                verify_file: Some(RelPath::new("tool.exe").unwrap()),
                ..Location::new(LocationKind::Ask)
            },
        );
        m.locations.insert(
            "Saves".into(),
            Location {
                path: Some("%TEST_HOME%/Saved Games/Ex".into()),
                ..Location::new(LocationKind::Custom)
            },
        );
        m.files[0].location = "DOWNLOADS".into();
        m.files[1].location = "Tool".into();
        let mut extra = m.files[1].clone();
        extra.location = "Saves".into();
        m.files.push(extra);
        let m = checked(m);

        // The player picked a folder without tool.exe and chose "use it anyway":
        // the core never second-guesses a picked folder.
        let tool = env.base.join("MyTool");
        let places = env.places_with(&m, &[("tool", tool.clone())]);
        let r = env.run_in(&places, &m, None).unwrap();
        assert!(env.base.join("downloads").join("mods/readme.txt").is_file());
        assert!(tool.join("My Games/Example Game/settings.ini").is_file());
        let saves = env.base.join("home").join("Saved Games").join("Ex");
        assert!(saves.join("My Games/Example Game/settings.ini").is_file());
        assert_eq!(r.locations.len(), 3);

        env.uninstall(&env.load().unwrap());
        assert!(!tool.join("My Games/Example Game/settings.ini").exists());
        assert!(!saves.join("My Games/Example Game/settings.ini").exists());

        // Nothing picked for Tool: refused before anything happens.
        let places = env.places_with(&m, &[]);
        let err = env.run_in(&places, &m, None).unwrap_err();
        assert!(matches!(err, Error::NoFolder { ref location } if location == "Tool"), "{err}");
        assert!(env.load().is_none());
    }

    #[test]
    fn picking_another_folder_moves_the_install() {
        let env = Env::new("repick");
        let v1 = env.run(&manifest(), None).unwrap();
        let other = env.base.join("game2");
        fs::create_dir_all(&other).unwrap();
        let m = manifest();
        let places = env.places_with(&m, &[("GAME", other.clone())]);
        let v2 = env.run_in(&places, &m, Some(v1)).unwrap();
        assert!(!env.game.join("mods/readme.txt").exists(), "the old install is undone");
        assert!(other.join("mods/readme.txt").is_file());
        assert_eq!(v2.location("GAME"), Some(other.as_path()));
    }

    #[test]
    fn pack_without_game_files_needs_no_game_folder() {
        let env = Env::new("nogame");
        let m = moved("Cfg", appdata("Example", None), false);
        // The client picks nothing.
        let places = env.places_with(&m, &[]);
        let r = env.run_in(&places, &m, None).unwrap();
        assert_eq!(r.location("GAME"), None);
        let settings = env.appdata().join("Example").join("settings.ini");
        assert!(settings.is_file());

        // An upgrade with the same folders keeps the record going.
        let mut m2 = m.clone();
        m2.version = "2.0.0".into();
        let r2 = env.run_in(&places, &m2, Some(r)).unwrap();
        assert_eq!(r2.files.len(), 1);

        env.uninstall(&r2);
        assert!(!settings.exists());
    }

    #[test]
    fn game_file_without_game_folder_fails_before_changes() {
        let env = Env::new("nogamefile");
        let m = moved("Cfg", appdata("Example", None), true);
        let places = env.places_with(&m, &[]);
        let err = env.run_in(&places, &m, None).unwrap_err();
        assert!(matches!(err, Error::NoGameFolder), "{err}");
        assert!(!env.appdata().exists());
        assert!(env.load().is_none());
    }

    #[test]
    fn missing_verify_file_stops_before_download_or_changes() {
        let env = Env::new("verify");
        let m = moved("Cfg", appdata("Example", Some("Example.cfg")), false);
        let places = env.places(&m);
        let (cancel, events) = (AtomicBool::new(false), RefCell::new(Vec::new()));
        let progress = |p| events.borrow_mut().push(p);
        let ctx = InstallContext {
            places: &places,
            data_dir: &env.data,
            blobs: &env.blobs,
            cancel: &cancel,
            on_progress: &progress,
        };
        let err = install(&ctx, &m, Sha256::of_bytes(b"m"), None).unwrap_err();
        assert!(matches!(err, Error::TargetNotFound { .. }), "{err}");
        assert!(err.user_message().starts_with("Couldn't find the Example folder in your AppData folder"));
        assert!(events.borrow().is_empty(), "nothing may be downloaded");
        assert!(!env.appdata().exists());
        assert!(!env.data.exists());

        // Once the program has made its folder, it installs.
        let dir = env.appdata().join("Example");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Example.cfg"), b"x").unwrap();
        env.run_in(&places, &m, None).unwrap();
        assert!(dir.join("settings.ini").is_file());
    }

    #[test]
    fn verify_file_of_an_unused_location_is_ignored() {
        let env = Env::new("verifyunused");
        let mut m = moved("Cfg", appdata("Example", None), false);
        m.locations.insert(
            "Nope".into(),
            Location {
                verify_file: Some(RelPath::new("missing.txt").unwrap()),
                ..Location::new(LocationKind::Documents)
            },
        );
        env.run(&m, None).unwrap();
    }

    #[test]
    fn upgrade_from_v1_moves_files_to_the_new_location() {
        let env = Env::new("retarget");
        // v1: legacy manifest, settings in Documents. Then v2 puts it in AppData\Example.
        let v1 = env.run(&Manifest::parse(V1_MANIFEST.as_bytes()).unwrap(), None).unwrap();
        let old_settings = env.docs().join("My Games/Example Game/settings.ini");
        assert!(old_settings.is_file());

        let m2 = moved("Cfg", appdata("Example", None), true);
        let v2 = env.run(&m2, Some(v1)).unwrap();
        assert!(!old_settings.exists(), "the file v2 no longer ships is removed");
        assert!(env.appdata().join("Example").join("settings.ini").is_file());
        assert_eq!(v2.files.len(), 2);

        // And the AppData subfolder changes again (Example -> Other).
        let m3 = moved("Cfg", appdata("Other", None), true);
        let v3 = env.run(&m3, Some(v2)).unwrap();
        assert!(!env.appdata().join("Example").join("settings.ini").exists());
        assert!(env.appdata().join("Other").join("settings.ini").is_file());
        env.uninstall(&v3);
        assert!(!env.appdata().join("Other").join("settings.ini").exists());
    }

    #[test]
    fn dropping_the_game_files_undoes_them_with_the_old_game_folder() {
        let env = Env::new("dropgame");
        let m1 = moved("Cfg", appdata("Example", None), true);
        let v1 = env.run(&m1, None).unwrap();
        assert!(env.game.join("mods/readme.txt").is_file());

        let mut m2 = moved("Cfg", appdata("Example", None), false);
        m2.version = "2.0.0".into();
        let v2 = env.run_in(&env.places_with(&m2, &[]), &m2, Some(v1)).unwrap();
        assert!(!env.game.join("mods/readme.txt").exists());
        assert_eq!(v2.location("GAME"), None);
        assert_eq!(v2.files.len(), 1);
    }

    // ------------------------------------------------------ steam workshop ---

    fn workshop(with_game: bool) -> Manifest {
        let ws = Location {
            steam_app_id: Some(480),
            folder: Some("123456".into()),
            ..Location::new(LocationKind::SteamWorkshop)
        };
        moved("WS", ws, with_game)
    }

    fn item(env: &Env, library: &str) -> PathBuf {
        env.base.join(library).join("steamapps/workshop/content/480/123456")
    }

    #[test]
    fn workshop_pack_installs_and_uninstalls_without_steam() {
        let mut env = Env::new("install-workshop");
        let m = workshop(true);
        let item = item(&env, "lib");
        assert!(!item.exists()); // install creates it
        let r = env.run(&m, None).unwrap();
        assert_eq!(fs::read(item.join("settings.ini")).unwrap().len(), 22);
        assert!(env.game.join("mods/readme.txt").is_file());
        assert_eq!(r.location("WS"), Some(item.as_path()));

        // Steam is gone: uninstall works from the record alone.
        env.sys = system(&env.base, None);
        let report = env.uninstall(&env.load().unwrap());
        assert_eq!(report.removed, 2);
        assert!(!item.join("settings.ini").exists());
    }

    #[test]
    fn workshop_library_moving_undoes_the_old_install() {
        let mut env = Env::new("workshopmove");
        let m = workshop(false);
        let v1 = env.run(&m, None).unwrap();
        assert!(item(&env, "lib").join("settings.ini").is_file());

        // The game moved to another Steam library.
        let lib2 = env.base.join("lib2");
        fs::create_dir_all(lib2.join("steamapps")).unwrap();
        env.sys = system(&env.base, Some(lib2));
        let v2 = env.run(&m, Some(v1)).unwrap();
        assert!(!item(&env, "lib").join("settings.ini").exists());
        assert!(item(&env, "lib2").join("settings.ini").is_file());
        assert_eq!(v2.location("ws"), Some(item(&env, "lib2").as_path()));
    }

    #[test]
    fn missing_workshop_folder_stops_before_changes() {
        let mut env = Env::new("noworkshop");
        env.sys = system(&env.base, None);
        let m = workshop(true);
        let err = env.run(&m, None).unwrap_err();
        assert!(matches!(err, Error::NoWorkshopFolder), "{err}");
        assert!(!env.data.exists());
        assert!(!env.game.join("mods").exists());
    }

    // ------------------------------------------- safety review regressions ---

    /// Every file in the pack's backup folder (originals we still hold).
    fn backups(env: &Env) -> Vec<Vec<u8>> {
        let dir = receipt::backups_dir(&env.data, "example-game");
        fs::read_dir(dir).map(|d| d.map(|e| fs::read(e.unwrap().path()).unwrap()).collect()).unwrap_or_default()
    }

    #[test]
    fn two_locations_on_one_file_are_refused_before_anything_happens() {
        let env = Env::new("overlap");
        // GAME plus an `ask` location the player pointed at the game folder.
        let mut m = manifest();
        m.locations.insert("Tool".into(), Location::new(LocationKind::Ask));
        let mut dup = m.files[0].clone();
        dup.location = "Tool".into();
        dup.path = RelPath::new("MODS/README.TXT").unwrap();
        m.files.push(dup);
        let m = checked(m);
        let same = env.places_with(&m, &[("GAME", env.game.clone()), ("Tool", env.game.clone())]);
        assert!(matches!(env.run_in(&same, &m, None), Err(Error::Overlap)));
        assert!(!env.game.join("mods").exists() && !env.data.exists());

        // One location inside another: a file where another needs a folder.
        let mut m2 = manifest();
        m2.locations.insert("Tool".into(), Location::new(LocationKind::Ask));
        m2.files[1].location = "Tool".into();
        m2.files[1].path = RelPath::new("readme.txt/inner.txt").unwrap();
        let m2 = checked(m2);
        let nested = env.places_with(&m2, &[("GAME", env.game.clone()), ("Tool", env.game.join("mods"))]);
        assert!(matches!(env.run_in(&nested, &m2, None), Err(Error::Overlap)));
        // Different folders are fine.
        let apart = env.places_with(&m2, &[("GAME", env.game.clone()), ("Tool", env.base.join("tool"))]);
        env.run_in(&apart, &m2, None).unwrap();
    }

    #[test]
    fn moving_a_folder_never_loses_an_edited_files_original() {
        let env = Env::new("moveedited");
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"ORIGINAL").unwrap();
        let v1 = env.run(&manifest(), None).unwrap();
        fs::write(&target, b"user edited this").unwrap();

        // The player points the game location somewhere else: v1 is undone
        // (the edited file is left alone), v2 goes to the new folder.
        let other = env.base.join("game2");
        fs::create_dir_all(&other).unwrap();
        let m = manifest();
        let v2 = env.run_in(&env.places_with(&m, &[("GAME", other)]), &m, Some(v1)).unwrap();
        env.uninstall(&v2);
        // The only copy of ORIGINAL is still there.
        assert!(backups(&env).contains(&b"ORIGINAL".to_vec()));
    }

    #[test]
    fn an_unreachable_folder_keeps_its_originals() {
        let env = Env::new("offline");
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"ORIGINAL").unwrap();
        let r = env.run(&manifest(), None).unwrap();

        // The game's drive is unplugged (here: the folder is moved away).
        let away = env.base.join("away");
        fs::rename(&env.game, &away).unwrap();
        let report = env.uninstall(&r);
        assert_eq!(report.folder_missing.len(), 1);
        assert!(report.backups_kept_in.is_some());
        assert!(backups(&env).contains(&b"ORIGINAL".to_vec()));

        // A normal uninstall frees exactly what it restored.
        fs::rename(&away, &env.game).unwrap();
        fs::remove_dir_all(receipt::backups_dir(&env.data, "example-game")).unwrap();
        fs::write(&target, b"ORIGINAL").unwrap();
        let r = env.run(&manifest(), None).unwrap();
        let report = env.uninstall(&r);
        assert_eq!((report.restored, report.backups_kept_in), (1, None));
        assert_eq!(fs::read(&target).unwrap(), b"ORIGINAL");
    }

    // ----------------------------------------------------------- cancelling ---

    /// Install with cancel pressed at the first "Extracting".
    fn cancel_while_extracting(env: &Env, places: &Places, m: &Manifest, prev: Option<Receipt>) -> Result<Receipt> {
        let cancel = AtomicBool::new(false);
        let progress = |p| {
            if matches!(p, Progress::Extracting { .. }) {
                cancel.store(true, Ordering::Relaxed);
            }
        };
        let ctx = InstallContext {
            places,
            data_dir: &env.data,
            blobs: &env.blobs,
            cancel: &cancel,
            on_progress: &progress,
        };
        install(&ctx, m, Sha256::of_bytes(b"m2"), prev)
    }

    fn no_leftovers(dir: &Path) {
        for entry in fs::read_dir(dir).into_iter().flatten() {
            let path = entry.unwrap().path();
            assert!(!path.to_string_lossy().ends_with(".banada-part"), "{}", path.display());
            if path.is_dir() {
                no_leftovers(&path);
            }
        }
    }

    /// v2 of the example pack: the readme has other bytes, there is a new
    /// file in a new folder, and the settings file is dropped.
    fn changed() -> Manifest {
        let mut m = manifest();
        m.version = "2.0.0".into();
        let (sha256, size) = (m.files[1].sha256, m.files[1].size);
        m.files.truncate(1);
        m.files[0].sha256 = sha256;
        m.files[0].size = size;
        let mut extra = m.files[0].clone();
        extra.path = RelPath::new("mods/new/extra.ini").unwrap();
        m.files.push(extra);
        checked(m)
    }

    #[test]
    fn a_cancelled_update_leaves_the_old_version_working() {
        for (name, m2) in [("cancel-repair", manifest()), ("cancel-update", changed())] {
            let env = Env::new(name);
            let v1 = env.run(&manifest(), None).unwrap();
            let settings = env.docs().join("My Games/Example Game/settings.ini");
            let was = fs::read(&settings).unwrap();

            let err = cancel_while_extracting(&env, &env.places(&m2), &m2, Some(v1.clone())).unwrap_err();
            assert!(matches!(err, Error::Cancelled), "{err}");
            assert_eq!(fs::read(env.game.join("mods/readme.txt")).unwrap(), b"hello from mod file one\n");
            assert_eq!(fs::read(&settings).unwrap(), was);
            assert_eq!(env.load(), Some(v1.clone()));
            assert!(!env.game.join("mods/new").exists());
            no_leftovers(&env.base);
            assert!(!receipt::tmp_dir(&env.data, "example-game").exists());

            let report = env.uninstall(&v1);
            assert_eq!((report.removed, report.backups_kept_in), (2, None));
            assert!(!env.game.join("mods").exists());
        }
    }

    #[test]
    fn a_cancelled_update_keeps_the_original_and_drops_only_its_own_backups() {
        let env = Env::new("cancel-original");
        let target = env.game.join("mods/readme.txt");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"my original").unwrap();
        let v1 = env.run(&manifest(), None).unwrap();
        // Edited since: the update backs this up before it is cancelled.
        fs::write(&target, b"user edited this").unwrap();

        let m2 = changed();
        cancel_while_extracting(&env, &env.places(&m2), &m2, Some(v1.clone())).unwrap_err();
        assert_eq!(fs::read(&target).unwrap(), b"user edited this");
        assert_eq!(backups(&env), [b"my original".to_vec()]);
        assert_eq!(env.load(), Some(v1.clone()));

        fs::write(&target, b"hello from mod file one\n").unwrap();
        assert_eq!(env.uninstall(&v1).restored, 1);
        assert_eq!(fs::read(&target).unwrap(), b"my original");
    }

    #[test]
    fn a_cancelled_fresh_install_leaves_nothing() {
        let env = Env::new("cancel-fresh");
        let m = manifest();
        let err = cancel_while_extracting(&env, &env.places(&m), &m, None).unwrap_err();
        assert!(matches!(err, Error::Cancelled), "{err}");
        assert!(!env.game.join("mods").exists());
        assert!(!env.docs().join("My Games").exists());
        assert!(env.load().is_none());
        no_leftovers(&env.base);
    }

    /// Once the old version has had to be touched, Cancel is too late: the
    /// update finishes rather than leave neither version.
    #[test]
    fn an_update_that_has_already_removed_things_is_not_cancelled() {
        // The game folder moved, so the old install is undone first.
        let env = Env::new("cancel-moved");
        let v1 = env.run(&manifest(), None).unwrap();
        let other = env.base.join("game2");
        fs::create_dir_all(&other).unwrap();
        let places = env.places_with(&manifest(), &[("GAME", other.clone())]);
        cancel_while_extracting(&env, &places, &manifest(), Some(v1)).unwrap();
        assert!(other.join("mods/readme.txt").is_file());

        // The new version names the same file through another location, so
        // the old entry has to be removed before the new one is prepared.
        let env = Env::new("cancel-inway");
        let v1 = env.run(&manifest(), None).unwrap();
        let mut m2 = manifest();
        m2.locations.insert("Mods".into(), Location::new(LocationKind::Ask));
        m2.files[0].location = "Mods".into();
        m2.files[0].path = RelPath::new("readme.txt").unwrap();
        let m2 = checked(m2);
        let places = env.places_with(&m2, &[("GAME", env.game.clone()), ("Mods", env.game.join("mods"))]);
        let v2 = cancel_while_extracting(&env, &places, &m2, Some(v1)).unwrap();
        assert!(env.game.join("mods/readme.txt").is_file());
        assert_eq!(v2.files.len(), 2);
    }
}

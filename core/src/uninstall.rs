//! Undo an install using its receipt.
//!
//! The rule: only touch a file if it is still exactly what we installed.
//! If the user (or a game update) changed it since, we leave it alone and
//! say so, rather than destroying their work.

use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use crate::{
    error::{Error, Result},
    install::hash_file,
    manifest::Sha256,
    paths::{is_redirect, Places},
    receipt::{self, CreatedDir, Receipt, ReceiptFile},
};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct UninstallReport {
    /// Mod files deleted.
    pub removed: usize,
    /// Original files put back.
    pub restored: usize,
    /// Files left in place because they changed after we installed them.
    pub kept_modified: Vec<PathBuf>,
    /// Files not looked at because their folder is gone or can't be reached
    /// (the game was deleted, a drive isn't plugged in). Their originals stay
    /// in the backup folder.
    pub folder_missing: Vec<PathBuf>,
    /// Set when originals were deliberately left behind (see `kept_modified`
    /// and `folder_missing`).
    pub backups_kept_in: Option<PathBuf>,
    /// Backups whose original is back in place (or no longer needed).
    pub(crate) freed: Vec<Sha256>,
    /// Mod files deleted, with the base folder of their location: their
    /// folders are tidied away afterwards if that left them empty.
    pub(crate) deleted: Vec<(PathBuf, PathBuf)>,
}

/// Remove everything the receipt installed and restore backed-up originals,
/// then delete the receipt and the backups.
///
/// The folders come from the receipt (`Receipt::places`), never the manifest,
/// so files are looked for exactly where they were put.
pub fn uninstall(data_dir: &std::path::Path, receipt: &Receipt) -> Result<UninstallReport> {
    let mut report = UninstallReport::default();
    let places = receipt.places();

    // Reverse order: undo the most recent change first.
    for file in receipt.files.iter().rev() {
        undo_file(&places, data_dir, receipt, file, &mut report)?;
    }
    // Folders we made are now empty: take them away too. Records from
    // before 0.3.0 don't list them: there, any folder our files leave empty
    // goes. No location's base is ever removed, even one nested inside another.
    match &receipt.created_dirs {
        Some(created) => {
            remove_created_dirs(&places, created.clone());
        }
        None => {
            let bases: Vec<PathBuf> = places.bases().into_values().collect();
            for (file, base) in &report.deleted {
                remove_empty_parents(file, base, &bases);
            }
        }
    }

    // Only reached if every file was handled, so a failure above leaves the
    // receipt in place and the user can simply try again.
    receipt::delete(data_dir, &receipt.manifest_id)?;
    // Delete only the backups this record put back. Any other original (a
    // file left in place, or one an earlier install left behind) is the only
    // copy there is, so it stays.
    let freed: HashSet<Sha256> = report.freed.iter().copied().collect();
    let still_needed: HashSet<Sha256> = receipt
        .files
        .iter()
        .filter_map(|f| f.previous.as_ref().map(|p| p.sha256))
        .filter(|h| !freed.contains(h))
        .collect();
    for hash in freed.difference(&still_needed) {
        let _ = fs::remove_file(receipt::backup_path(data_dir, &receipt.manifest_id, hash));
    }
    let dir = receipt::backups_dir(data_dir, &receipt.manifest_id);
    // Removes the folder only if it is now empty.
    let _ = fs::remove_dir(&dir);
    if dir.exists() {
        report.backups_kept_in = Some(dir);
    }
    Ok(report)
}

/// Remove the folders an install created that are empty now, deepest first,
/// and return the ones still there (holding files, in use, or unreachable).
/// Each is found again through its location (checking for links on the
/// way), and no location's own folder is ever removed.
pub(crate) fn remove_created_dirs(places: &Places, mut created: Vec<CreatedDir>) -> Vec<CreatedDir> {
    let same = |a: &Path, b: &Path| crate::paths::same_path(a, b);
    let bases: Vec<PathBuf> = places.bases().into_values().collect();
    created.sort_by_key(|d| std::cmp::Reverse(d.path.as_str().matches('/').count()));
    let mut kept = Vec::new();
    for dir in created {
        let gone = match places.resolve(&dir.location, &dir.path) {
            Ok(path) if bases.iter().any(|b| same(b, &path)) => false,
            Ok(path) => match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == ErrorKind::NotFound => true,
                Ok(meta) if meta.is_dir() && !is_redirect(&meta) => fs::remove_dir(&path).is_ok(),
                _ => false,
            },
            // Its location isn't there now (a drive unplugged): keep the record.
            Err(_) => false,
        };
        if !gone {
            kept.push(dir);
        }
    }
    kept.reverse();
    kept
}

/// Remove the folders between `file` and its location's `base` that are now
/// empty, deepest first. Best effort and deliberately timid:
/// - `base` itself is never removed (it's the game, Documents, ...), nor
///   anything outside it;
/// - only empty folders go (`remove_dir` refuses anything else), so a folder
///   holding the player's files, or files we restored or kept, stays;
/// - it stops at the first folder that can't go, and at the base of any
///   other location (`all_bases`), which may sit inside this one;
/// - if any folder between `base` and the file is a link (junction,
///   symlink), nothing is removed, so it can't reach outside `base`.
fn remove_empty_parents(file: &Path, base: &Path, all_bases: &[PathBuf]) {
    // Paths on Windows compare case-insensitively.
    let same = |a: &Path, b: &Path| crate::paths::same_path(a, b);
    let is_a_base = |d: &Path| same(d, base) || all_bases.iter().any(|b| same(d, b));

    // The folders from the file's up to (not including) the base, deepest first.
    let mut chain = Vec::new();
    let mut dir = file.parent();
    while let Some(d) = dir {
        if same(d, base) {
            break;
        }
        if !d.starts_with(base) {
            return; // not under its base after all: touch nothing
        }
        chain.push(d);
        dir = d.parent();
    }
    // Every one must be a real folder before any is removed.
    let all_real = chain.iter().all(|d| {
        fs::symlink_metadata(d).is_ok_and(|meta| meta.is_dir() && !is_redirect(&meta))
    });
    if !all_real {
        return;
    }
    for d in chain {
        if is_a_base(d) || fs::remove_dir(d).is_err() {
            break; // a base, not empty, or in use: it, and everything above, stays
        }
    }
}

/// Undo one file. Also used by the installer to drop files that a newer
/// version no longer includes.
pub(crate) fn undo_file(
    places: &Places,
    data_dir: &std::path::Path,
    receipt: &Receipt,
    file: &ReceiptFile,
    report: &mut UninstallReport,
) -> Result<()> {
    // The folder is gone (the game was uninstalled, Steam removed a Workshop
    // item) or can't be reached (a drive that isn't plugged in): nothing to
    // undo there now, and we must not recreate it to restore a backup into
    // it. The original's backup is kept, never freed. A location with no
    // recorded folder is not "gone": `resolve` reports it below.
    if let Some(base) = places.base(&file.location) {
        if !base.is_dir() {
            report.folder_missing.push(base.join(file.path.as_str().replace('/', "\\")));
            return Ok(());
        }
    }

    // Re-resolve (and re-check for links) instead of trusting the stored path.
    let path = places.resolve(&file.location, &file.path)?;
    let original = file.previous.as_ref().map(|p| p.sha256);

    match hash_file(&path) {
        Ok(current) if current == file.installed_sha256 => {
            fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
            report.removed += 1;
            if let Some(base) = places.base(&file.location) {
                report.deleted.push((path.clone(), base.to_path_buf()));
            }
        }
        // The original is already in place (an install that stopped before
        // replacing this file): nothing to do, and its backup isn't needed.
        Ok(current) if Some(current) == original => {
            report.freed.extend(original);
            return Ok(());
        }
        Ok(_) => {
            report.kept_modified.push(path);
            return Ok(());
        }
        // Already gone (user deleted it): still restore the original below.
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(Error::io(&path, e)),
    }

    if let Some(prev) = &file.previous {
        let backup = receipt::backup_path(data_dir, &receipt.manifest_id, &prev.sha256);
        // Never restore a backup that doesn't match what we recorded.
        match hash_file(&backup) {
            Ok(h) if h == prev.sha256 => {}
            Ok(_) => {
                return Err(Error::Receipt(format!(
                    "backup {} is damaged",
                    backup.display()
                )))
            }
            Err(e) => return Err(Error::io(&backup, e)),
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        fs::copy(&backup, &path).map_err(|e| Error::io(&backup, e))?;
        report.restored += 1;
        report.freed.push(prev.sha256);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_folder_cleanup_stops_at_any_location_base() {
        let root = std::env::temp_dir().join(format!("banada-test-nested-bases-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let game = root.join("Game");
        // Another location's base sits inside the game folder, and is empty.
        let plugins = game.join("BepInEx").join("plugins");
        let deep = plugins.join("ours");
        fs::create_dir_all(&deep).unwrap();

        remove_empty_parents(&deep.join("mod.dll"), &game, &[game.clone(), plugins.clone()]);
        assert!(!deep.exists(), "our empty folder goes");
        assert!(plugins.is_dir(), "the other location's base stays");
        assert!(game.is_dir());

        // A path that isn't under its base is left alone.
        let stray = root.join("Elsewhere").join("x");
        fs::create_dir_all(&stray).unwrap();
        remove_empty_parents(&stray.join("f"), &game, std::slice::from_ref(&game));
        assert!(stray.is_dir());
        let _ = fs::remove_dir_all(&root);
    }
}

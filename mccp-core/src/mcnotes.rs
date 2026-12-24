//! A few words kept beside a backup about what stood when it was made, in
//! `<backup>.zip.note.json`. Backups made before notes simply have none, and
//! anything that lists only zips (every version before this) doesn't see them.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::mcbackup::BACKUPS_FOLDER;

/// Why a backup was made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    #[default]
    ByHand,
    Schedule,
    BeforeRestart,
    /// Before Minecraft moved to this version.
    BeforeUpdate(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    #[serde(default)]
    pub why: Why,
    #[serde(default)]
    pub minecraft: Option<String>,
    /// The jars in `mods/` that were on.
    #[serde(default)]
    pub mods: Vec<String>,
}

fn path(server: &Path, backup: &str) -> PathBuf {
    server.join(BACKUPS_FOLDER).join(format!("{backup}.note.json"))
}

/// The jars in `mods/` that are on, by file name.
pub fn mods_now(server: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(server.join("mods")) else { return Vec::new() };
    let mut all: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.to_ascii_lowercase().ends_with(".jar"))
        .collect();
    all.sort();
    all
}

/// Keep a note about the backup `backup` (a file name).
pub fn write(server: &Path, backup: &str, note: &Note) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(note)?;
    fs::write(path(server, backup), bytes)
}

pub fn read(server: &Path, backup: &str) -> Option<Note> {
    serde_json::from_slice(&fs::read(path(server, backup)).ok()?).ok()
}

/// The backup is being deleted: so is what was said about it.
pub(crate) fn remove(server: &Path, backup: &str) {
    let _ = fs::remove_file(path(server, backup));
}

/// "name-1.2.3.jar" without its version, to tell an update from a new mod.
fn stem(file: &str) -> &str {
    let name = file.strip_suffix(".jar").unwrap_or(file);
    name.char_indices()
        .find(|(i, c)| matches!(c, '-' | '_' | '+') && name[i + 1..].starts_with(|n: char| n.is_ascii_digit() || n == 'v'))
        .map_or(name, |(i, _)| &name[..i])
}

/// How many mods were added, updated or removed between two backups.
pub fn mods_changed(before: &[String], after: &[String]) -> usize {
    let new: Vec<&String> = after.iter().filter(|f| !before.contains(f)).collect();
    let gone = before.iter().filter(|f| !after.contains(f));
    new.len() + gone.filter(|g| !new.iter().any(|n| stem(n) == stem(g))).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_counts_once() {
        let list = |all: &[&str]| all.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let before = list(&["ae2-2.jar", "flux-7.2.1.jar", "old-1.jar"]);
        let after = list(&["ae2-4.jar", "flux-7.2.1.jar", "new-1.jar"]);
        assert_eq!(mods_changed(&before, &after), 3);
        assert_eq!(mods_changed(&before, &before), 0);
    }

    #[test]
    fn a_note_is_kept_beside_the_backup_and_old_ones_have_none() {
        let dir = std::env::temp_dir().join(format!("banada-mcnotes-{}", std::process::id()));
        fs::create_dir_all(dir.join(BACKUPS_FOLDER)).unwrap();
        let note = Note { why: Why::BeforeUpdate("26.5".into()), minecraft: Some("26.4".into()), mods: vec!["a.jar".into()] };
        write(&dir, "world-x.zip", &note).unwrap();
        assert_eq!(read(&dir, "world-x.zip"), Some(note));
        assert_eq!(read(&dir, "world-y.zip"), None);
        // Only zips are backups, so the older panel never lists a note.
        assert!(crate::mcbackup::list_backups(&dir).is_empty());
        remove(&dir, "world-x.zip");
        assert_eq!(read(&dir, "world-x.zip"), None);
        let _ = fs::remove_dir_all(dir);
    }
}

//! The install receipt: a JSON record of exactly what an install changed,
//! so it can be undone safely later.
//!
//! The receipt is written with `state: InProgress` *before* the first file is
//! touched and updated as each file lands. If the app crashes mid-install,
//! the record of what was overwritten still exists.
//!
//! Layout under the app data folder (`AppDirs::data`, usually
//! `%LOCALAPPDATA%\<APP_NAME>`):
//!   receipts/<manifest-id>.json
//!   backups/<manifest-id>/<sha256 of the original file>
//!   tmp/<manifest-id>/        (downloads, deleted after each install)

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    manifest::{is_safe_id, RelPath, Root, Sha256, Target, SUPPORTED_SCHEMA_VERSION},
    paths::{KnownFolders, Places},
};

/// The data folder itself comes from `crate::appdirs::AppDirs`.
pub use crate::appdirs::APP_NAME;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ReceiptState {
    /// An install started but never finished (or is still running).
    InProgress,
    Complete,
}

/// An original file that was replaced. Its copy lives in the backup folder,
/// named by this hash (see `backup_path`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PreviousFile {
    pub sha256: Sha256,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ReceiptFile {
    /// The pack location the file went in (`root` in older receipts).
    #[serde(alias = "root")]
    pub location: String,
    pub path: RelPath,
    /// For humans and logs. Uninstall re-resolves location+path instead of trusting this.
    pub resolved_path: PathBuf,
    pub installed_sha256: Sha256,
    pub size: u64,
    /// What was there before we overwrote it, if anything.
    pub previous: Option<PreviousFile>,
}

/// A folder an install created (it didn't exist before), relative to its
/// location's folder. Uninstall removes these, and only these, once empty.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct CreatedDir {
    pub location: String,
    pub path: RelPath,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Receipt {
    pub schema_version: u32,
    pub state: ReceiptState,
    pub manifest_id: String,
    pub game_id: String,
    pub version: String,
    pub manifest_sha256: Sha256,
    /// Seconds since the Unix epoch.
    pub installed_at: u64,
    /// The folder each location used, by key (lowercase), as found at
    /// install time, so uninstall needs no manifest, Steam or player.
    #[serde(default)]
    pub locations: BTreeMap<String, PathBuf>,
    pub files: Vec<ReceiptFile>,
    /// Folders this install (and the ones it upgraded) created. `None` in
    /// receipts written before 0.3.0: those tidy away any folder their files
    /// leave empty, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_dirs: Option<Vec<CreatedDir>>,

    // Older receipts (schema 1-2) only; read, converted by `upgrade_legacy`, never written.
    #[serde(default, skip_serializing)]
    game_path: PathBuf,
    #[serde(default, skip_serializing)]
    targets: Vec<Target>,
    #[serde(default, skip_serializing)]
    workshop_path: PathBuf,
}

impl Receipt {
    /// A new, empty record.
    pub fn new(manifest_id: &str, game_id: &str, version: &str, manifest_sha256: Sha256, installed_at: u64) -> Self {
        Receipt {
            schema_version: SUPPORTED_SCHEMA_VERSION,
            state: ReceiptState::InProgress,
            manifest_id: manifest_id.to_owned(),
            game_id: game_id.to_owned(),
            version: version.to_owned(),
            manifest_sha256,
            installed_at,
            locations: BTreeMap::new(),
            files: Vec::new(),
            created_dirs: Some(Vec::new()),
            game_path: PathBuf::new(),
            targets: Vec::new(),
            workshop_path: PathBuf::new(),
        }
    }

    /// The folder a location used, if this install used it.
    pub fn location(&self, key: &str) -> Option<&Path> {
        self.locations.get(&key.to_lowercase()).map(PathBuf::as_path)
    }

    /// The folders this install wrote to (what uninstall needs).
    pub fn places(&self) -> Places {
        Places::recorded(&self.locations)
    }

    /// Turn a schema 1-2 record (fixed roots, `game_path`, `targets`,
    /// `workshop_path`) into per-location folders. `known` gives the
    /// standard folders the old roots meant. Does nothing for new records.
    fn upgrade_legacy(&mut self, known: &KnownFolders) -> Result<()> {
        if !self.locations.is_empty() {
            return Ok(());
        }
        let bad = |why: String| Error::Receipt(why);
        for file in &self.files {
            let key = file.location.to_lowercase();
            if self.locations.contains_key(&key) {
                continue;
            }
            let root = Root::from_token(&file.location)
                .ok_or_else(|| bad(format!("unknown folder `{}`", file.location)))?;
            let base = match root {
                Root::Game => self.game_path.clone(),
                Root::SteamWorkshop => self.workshop_path.clone(),
                _ => {
                    let system = known
                        .get(root.kind())
                        .ok_or(Error::MissingSystemFolder(root.kind().label()))?;
                    // The target's subfolder, checked like any manifest path.
                    let sub = self
                        .targets
                        .iter()
                        .find(|t| t.resolver.root() == root)
                        .map(|t| t.to_location().folder_path())
                        .transpose()
                        .map_err(bad)?
                        .flatten();
                    match sub {
                        Some(sub) => crate::paths::resolve_in(system, &sub)?,
                        None => system.to_path_buf(),
                    }
                }
            };
            if !base.is_absolute() {
                return Err(bad(format!("no folder recorded for `{}`", file.location)));
            }
            self.locations.insert(key, base);
        }
        self.game_path = PathBuf::new();
        self.targets.clear();
        self.workshop_path = PathBuf::new();
        Ok(())
    }
}

// ----------------------------------------------------------------- Paths ---

pub fn receipts_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("receipts")
}

pub fn receipt_path(data_dir: &Path, manifest_id: &str) -> Result<PathBuf> {
    check_id(manifest_id)?;
    Ok(receipts_dir(data_dir).join(format!("{manifest_id}.json")))
}

pub fn backups_dir(data_dir: &Path, manifest_id: &str) -> PathBuf {
    data_dir.join("backups").join(manifest_id)
}

pub fn backup_path(data_dir: &Path, manifest_id: &str, original: &Sha256) -> PathBuf {
    backups_dir(data_dir, manifest_id).join(original.to_hex())
}

pub fn tmp_dir(data_dir: &Path, manifest_id: &str) -> PathBuf {
    data_dir.join("tmp").join(manifest_id)
}

fn check_id(id: &str) -> Result<()> {
    if is_safe_id(id) {
        Ok(())
    } else {
        Err(Error::Receipt(format!("bad id `{id}`")))
    }
}

// ------------------------------------------------------------ Load / save ---

/// Load the receipt for a mod pack, or `None` if it isn't installed.
/// Older records are converted to the current shape.
pub fn load(data_dir: &Path, manifest_id: &str) -> Result<Option<Receipt>> {
    load_with(data_dir, manifest_id, &KnownFolders::from_system())
}

/// `load`, with the standard folders that old records' roots meant (tests
/// pass fake ones).
pub fn load_with(data_dir: &Path, manifest_id: &str, known: &KnownFolders) -> Result<Option<Receipt>> {
    let path = receipt_path(data_dir, manifest_id)?;
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::io(&path, e)),
    };
    let mut receipt: Receipt = serde_json::from_slice(&bytes)
        .map_err(|e| Error::Receipt(format!("{}: {e}", path.display())))?;
    if receipt.schema_version > SUPPORTED_SCHEMA_VERSION {
        return Err(Error::UnsupportedVersion {
            what: "install record",
            found: receipt.schema_version,
            supported: SUPPORTED_SCHEMA_VERSION,
        });
    }
    if receipt.manifest_id != manifest_id {
        return Err(Error::Receipt("record belongs to a different mod".into()));
    }
    // Can't convert it: treat it like any damaged record (the app offers a repair).
    receipt
        .upgrade_legacy(known)
        .map_err(|e| Error::Receipt(format!("old record can't be read: {e}")))?;
    Ok(Some(receipt))
}

/// Save atomically: write a temp file, then rename over the real one, so a
/// crash can never leave a half-written receipt.
pub fn save(data_dir: &Path, receipt: &Receipt) -> Result<()> {
    let path = receipt_path(data_dir, &receipt.manifest_id)?;
    let dir = receipts_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let json = serde_json::to_vec_pretty(receipt)
        .map_err(|e| Error::Receipt(format!("could not write record: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| Error::io(&tmp, e))?;
    fs::rename(&tmp, &path).map_err(|e| Error::io(&path, e))
}

/// Move a damaged receipt out of the way (to `<id>.json.damaged`) so the mod
/// can be installed again. We rename rather than delete: never destroy data
/// we don't understand. Returns false if there was nothing to move.
pub fn set_aside(data_dir: &Path, manifest_id: &str) -> Result<bool> {
    let path = receipt_path(data_dir, manifest_id)?;
    let target = path.with_extension("json.damaged");
    match fs::rename(&path, &target) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::io(&path, e)),
    }
}

pub fn delete(data_dir: &Path, manifest_id: &str) -> Result<()> {
    let path = receipt_path(data_dir, manifest_id)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::io(&path, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_receipts_are_converted_to_locations() {
        let dir = std::env::temp_dir().join(format!("banada-test-receiptv1-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(receipts_dir(&dir)).unwrap();
        let known = KnownFolders::under(&dir.join("sys"));
        let hash = "a".repeat(64);
        let file = |root: &str, path: &str| {
            format!(
                r#"{{ "root": "{root}", "path": "{path}", "resolved_path": "x", "installed_sha256": "{hash}", "size": 3, "previous": null }}"#
            )
        };
        let json = format!(
            r#"{{
  "schema_version": 2, "state": "Complete", "manifest_id": "example-game",
  "game_id": "example-game", "version": "1.0.0", "manifest_sha256": "{hash}",
  "installed_at": 1, "game_path": "C:\\Games\\Example",
  "workshop_path": "D:\\Lib\\steamapps\\workshop\\content\\480\\1",
  "targets": [ {{ "resolver": "app_data", "folder": "Foo/Bar" }} ],
  "files": [{}, {}, {}, {}]
}}"#,
            file("GAME", "mods/a.txt"),
            file("APP_DATA", "a.ini"),
            file("DOCUMENTS", "b.ini"),
            file("STEAM_WORKSHOP", "c.txt"),
        );
        fs::write(receipt_path(&dir, "example-game").unwrap(), json).unwrap();
        let r = load_with(&dir, "example-game", &known).unwrap().unwrap();
        assert_eq!(r.location("GAME"), Some(Path::new("C:\\Games\\Example")));
        assert_eq!(r.location("app_data").unwrap(), dir.join("sys").join("appdata").join("Foo").join("Bar"));
        assert_eq!(r.location("DOCUMENTS").unwrap(), dir.join("sys").join("documents"));
        assert_eq!(r.location("STEAM_WORKSHOP"), Some(Path::new("D:\\Lib\\steamapps\\workshop\\content\\480\\1")));
        assert_eq!(r.files[0].location, "GAME");

        // Saved in the new shape, and read back unchanged.
        save(&dir, &r).unwrap();
        let saved = fs::read_to_string(receipt_path(&dir, "example-game").unwrap()).unwrap();
        assert!(!saved.contains("game_path") && !saved.contains("\"root\""), "{saved}");
        assert_eq!(load_with(&dir, "example-game", &known).unwrap().unwrap(), r);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_receipt_is_set_aside_not_deleted() {
        let dir = std::env::temp_dir().join(format!("banada-test-receipt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(receipts_dir(&dir)).unwrap();
        let path = receipt_path(&dir, "example-game").unwrap();
        fs::write(&path, b"{ this is not json").unwrap();

        assert!(matches!(load(&dir, "example-game"), Err(Error::Receipt(_))));
        assert!(set_aside(&dir, "example-game").unwrap());
        // Now it reads as "not installed", and the bad file is still on disk.
        assert!(load(&dir, "example-game").unwrap().is_none());
        assert!(path.with_extension("json.damaged").exists());
        // Nothing left to move the second time.
        assert!(!set_aside(&dir, "example-game").unwrap());
        let _ = fs::remove_dir_all(&dir);
    }
}

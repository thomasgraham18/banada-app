//! Reading and validating a mock directory (no changes are made to anything).

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

pub use banada_core::catalog::Experience;
use banada_core::{
    install::hash_file,
    manifest::{is_location_key, is_safe_id, parse_custom_path, FileAction, FileEntry, RelPath, Sha256},
    minecraft::{self, MinecraftInfo},
};
/// Re-exported because the configs below use them.
pub use banada_core::manifest::{Detection, Location, LocationKind, Resolver, Root, Target};
use serde::{Deserialize, Serialize};

use crate::error::{AdminError, Result};

// ------------------------------------------------------------- Configs ---

/// Which store the game comes from. Legacy, admin-side only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    #[default]
    Steam,
    Gog,
    Epic,
}

/// Which ways of finding the game folder to try. Legacy; nothing uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectOrder {
    #[serde(default = "yes")]
    pub steam_libraries: bool,
    #[serde(default = "yes")]
    pub common_paths: bool,
}

/// Serde needs a function for a default of `true`.
fn yes() -> bool {
    true
}

// Written by hand because `#[derive(Default)]` would give `false, false`.
impl Default for DetectOrder {
    fn default() -> Self {
        DetectOrder {
            steam_libraries: true,
            common_paths: true,
        }
    }
}

/// Serde helper: leave a field out of the JSON while it holds its default.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// `<game>/game.json` (optional: without it the game is named after its folder).
///
/// Only `name` matters for new games. The older fields below are still read
/// so existing files keep working: `detection` (with `store` and
/// `install_folder`) becomes the `GAME` location of packs that don't set one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GameConfig {
    pub name: String,
    /// Legacy: how to find the game. See `default_game_location`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detection: Option<Detection>,
    /// Legacy: which store `detection` is for.
    #[serde(default, skip_serializing_if = "is_default")]
    pub store: Store,
    /// Legacy: usual install folder name (e.g. "Skyrim Special Edition").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_folder: Option<String>,
    /// Legacy; nothing uses it any more.
    #[serde(default, skip_serializing_if = "is_default")]
    pub detect: DetectOrder,
}

impl GameConfig {
    /// The `GAME` location that packs without one of their own use, made
    /// from the legacy `detection` settings. `None` if there are none.
    pub fn default_game_location(&self) -> Option<LocationConfig> {
        let d = self.detection.as_ref()?;
        Some(LocationConfig {
            // Only Steam was ever detected; GOG/Epic games are picked by hand.
            steam_app_id: match self.store {
                Store::Steam => d.steam_appid.map(|n| n.to_string()),
                _ => None,
            },
            folder: self.install_folder.clone(),
            verify_file: Some(d.validation_exe.as_str().to_owned()),
            hint: Some(d.picker_hint.clone()),
            ..LocationConfig::new(LocationKind::Game)
        })
    }
}

/// One location as written in pack.json. Same JSON shape as the manifest's
/// `Location`, but the texts are kept as typed (not yet validated), so a
/// half-finished pack can always be saved and read back. Publishing turns
/// them into real `Location`s and refuses anything a client would reject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocationConfig {
    pub kind: LocationKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// Trimmed text, or `None` when blank.
fn text(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

impl LocationConfig {
    /// A location of this kind with nothing else set.
    pub fn new(kind: LocationKind) -> Self {
        LocationConfig {
            kind,
            steam_app_id: None,
            folder: None,
            path: None,
            verify_file: None,
            hint: None,
        }
    }

    /// Does this kind use the field? (The editor shows only these; the
    /// manifest leaves the rest out even if something was typed.)
    pub fn uses_app_id(&self) -> bool {
        matches!(self.kind, LocationKind::Game | LocationKind::SteamWorkshop)
    }
    pub fn uses_folder(&self) -> bool {
        matches!(self.kind, LocationKind::Game | LocationKind::SteamWorkshop | LocationKind::PrismInstance)
            || self.kind.is_known_folder()
    }
    pub fn uses_path(&self) -> bool {
        self.kind == LocationKind::Custom
    }
    pub fn uses_hint(&self) -> bool {
        self.kind.is_chosen()
    }

    /// The manifest location, leaving out anything that isn't valid (a
    /// draft's preview shows what there is; `check_locations` reports what's wrong).
    pub fn to_location(&self) -> Location {
        Location {
            kind: self.kind,
            steam_app_id: text(&self.steam_app_id).filter(|_| self.uses_app_id()).and_then(|s| s.parse().ok()),
            folder: text(&self.folder)
                .filter(|f| self.uses_folder() && RelPath::new(f.as_str()).is_ok()),
            path: text(&self.path).filter(|_| self.uses_path()),
            verify_file: text(&self.verify_file).and_then(|v| RelPath::new(v).ok()),
            hint: text(&self.hint).filter(|_| self.uses_hint()),
        }
    }
}

impl From<&TargetConfig> for LocationConfig {
    fn from(t: &TargetConfig) -> Self {
        LocationConfig {
            kind: t.resolver.root().kind(),
            steam_app_id: match t.resolver {
                Resolver::Steam | Resolver::SteamWorkshop => t.app_id.clone(),
                _ => None,
            },
            folder: t.folder.clone(),
            path: None,
            verify_file: t.verify_file.clone(),
            hint: t.picker_hint.clone(),
        }
    }
}

/// Legacy (pack.json `targets`): one install target, at most one per root.
/// Read only; converted to `locations` by `read_pack_config`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetConfig {
    pub resolver: Resolver,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picker_hint: Option<String>,
}

/// The kind a pack folder gets when pack.json says nothing about it, from
/// its name: `DOWNLOADS` -> downloads, `GAME` -> game, ... (ignoring case,
/// spaces and `_`). Any other name is `ask`: the player picks the folder.
pub fn default_kind(folder_name: &str) -> LocationKind {
    let name: String = folder_name
        .chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-'))
        .collect::<String>()
        .to_ascii_uppercase();
    match name.as_str() {
        "GAME" => LocationKind::Game,
        "STEAMWORKSHOP" | "WORKSHOP" => LocationKind::SteamWorkshop,
        "DOCUMENTS" | "MYDOCUMENTS" => LocationKind::Documents,
        "DOWNLOADS" => LocationKind::Downloads,
        "DESKTOP" => LocationKind::Desktop,
        "PICTURES" => LocationKind::Pictures,
        "MUSIC" => LocationKind::Music,
        "VIDEOS" => LocationKind::Videos,
        "HOME" | "USERPROFILE" => LocationKind::Home,
        "APPDATA" | "ROAMINGAPPDATA" => LocationKind::AppData,
        "LOCALAPPDATA" => LocationKind::LocalAppData,
        "PROGRAMDATA" => LocationKind::ProgramData,
        "SAVEDGAMES" => LocationKind::SavedGames,
        "INSTANCE" | "PRISMINSTANCE" => LocationKind::PrismInstance,
        _ => LocationKind::Ask,
    }
}

/// The pack folder name an old root used to live in.
fn legacy_folder(root: Root) -> &'static str {
    match root {
        Root::Game => "GAME",
        Root::Documents => "DOCUMENTS",
        Root::AppData => "APPDATA",
        Root::LocalAppData => "LOCALAPPDATA",
        Root::SteamWorkshop => "STEAMWORKSHOP",
    }
}

/// How bad a problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Worth knowing; publishing goes ahead.
    Warning,
    /// A client couldn't use the pack (or it isn't safe); publishing refuses it.
    Error,
}

/// One thing wrong with a pack, in plain English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub severity: Severity,
    pub text: String,
}

impl Problem {
    fn error(text: impl Into<String>) -> Self {
        Problem {
            severity: Severity::Error,
            text: text.into(),
        }
    }
    fn warning(text: impl Into<String>) -> Self {
        Problem {
            severity: Severity::Warning,
            text: text.into(),
        }
    }
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

/// Rules that depend on the pack's experience. A "files" pack is plain
/// downloads: every file in one location of kind Downloads (the player
/// picks where it really goes).
pub fn check_experience(
    experience: &Experience,
    locations: &BTreeMap<String, LocationConfig>,
    used: &[String],
) -> Vec<Problem> {
    let mut problems = Vec::new();
    match experience {
        Experience::Files => {
            if used.len() > 1 {
                problems.push(Problem::error(
                    "a downloads pack keeps all its files in one folder (a Downloads location)",
                ));
            }
            for key in used {
                if locations.get(key).is_some_and(|l| l.kind != LocationKind::Downloads) {
                    problems.push(Problem::error(format!(
                        "{key}: a downloads pack's files go in a Downloads location"
                    )));
                }
            }
        }
        // One Prism instance, Banada's own (see `banada_core::minecraft`).
        Experience::Minecraft => {
            if used.len() > 1 {
                problems.push(Problem::error(format!(
                    "a Minecraft pack keeps all its files in its {} folder (the Prism instance)",
                    minecraft::INSTANCE_LOCATION
                )));
            }
            for key in used {
                if locations.get(key).is_some_and(|l| l.kind != LocationKind::PrismInstance) {
                    problems.push(Problem::error(format!("{key}: a Minecraft pack's files go in its instance folder")));
                }
            }
        }
        Experience::Other(name) => problems.push(Problem::error(format!("unknown kind of pack `{name}`"))),
        Experience::Mods => {}
    }
    // Only a Minecraft pack can install into a Prism instance.
    if *experience != Experience::Minecraft {
        for key in used {
            if locations.get(key).is_some_and(|l| l.kind == LocationKind::PrismInstance) {
                problems.push(Problem::error(format!("{key}: only Minecraft packs install into a Prism instance")));
            }
        }
    }
    problems
}

/// Is `server` usable as a Minecraft server address? (The rule is in core:
/// clients check it again before handing it to Prism.)
pub use banada_core::minecraft::is_server_address;

/// Everything worth saying about a pack's locations (empty = fine).
/// `locations` are the effective settings by folder name, and `used` the
/// names that hold files. Errors block publishing; warnings don't.
pub fn check_locations(locations: &BTreeMap<String, LocationConfig>, used: &[String]) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut seen = HashSet::new();
    for (key, l) in locations {
        if !is_location_key(key) {
            problems.push(Problem::error(format!(
                "`{key}` can't be a location name: use a plain folder name (no slashes or characters Windows doesn't allow)"
            )));
            continue;
        }
        if !seen.insert(key.to_lowercase()) {
            problems.push(Problem::error(format!("two locations are called `{key}` (names ignore capitals)")));
        }
        if l.kind == LocationKind::Unknown {
            problems.push(Problem::error(format!("{key}: unknown kind of location")));
            continue;
        }
        if let Some(folder) = text(&l.folder).filter(|_| l.uses_folder()) {
            if let Err(why) = RelPath::new(folder.as_str()) {
                problems.push(Problem::error(format!("{key}: folder: {why}")));
            }
        }
        if let Some(verify) = text(&l.verify_file) {
            if let Err(why) = RelPath::new(verify.as_str()) {
                problems.push(Problem::error(format!("{key}: verify file: {why}")));
            }
        }
        let app_id = text(&l.steam_app_id).filter(|_| l.uses_app_id());
        if let Some(id) = &app_id {
            if id.parse::<u32>().is_err() {
                problems.push(Problem::error(format!("{key}: steam app id `{id}` must be a number")));
            }
        }
        match l.kind {
            LocationKind::SteamWorkshop if app_id.is_none() => problems.push(Problem::error(format!(
                "{key}: the steam workshop needs the game's steam app id (the number in its steam store page address)"
            ))),
            LocationKind::Custom => {
                if let Err(why) = parse_custom_path(text(&l.path).as_deref().unwrap_or("")) {
                    problems.push(Problem::error(format!("{key}: {why}")));
                }
            }
            LocationKind::Game
                if app_id.is_none()
                    && text(&l.folder).is_none()
                    && used.iter().any(|u| u.eq_ignore_ascii_case(key)) =>
            {
                problems.push(Problem::warning(format!(
                    "{key}: no steam app id or folder name, so players always pick the game folder themselves"
                )));
            }
            _ => {}
        }
    }
    problems
}

/// `<game>/<pack>/pack.json` (the whole file is optional; every field has a default).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackConfig {
    /// Display name. Defaults to the pack's folder name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub description: String,
    /// Pin a version by hand. Leave it out to let the tool number versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The version the next update gets, if it is higher than the published
    /// one. Used once; after that the numbers count up by themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_version: Option<String>,
    /// Minecraft packs: who made it, shown to friends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Ids of packs this one needs: one id, or several separated by commas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<String>,
    /// A draft is never published (see `publish`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub draft: bool,
    /// Which part of the app shows the pack: "mods" (the default), "files"
    /// (plain downloads; all files in one Downloads location) or
    /// "minecraft" (not handled by the app yet).
    #[serde(default, skip_serializing_if = "is_mods")]
    pub experience: Experience,
    /// Minecraft packs: a server to join when the game starts ("host" or "host:port").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// Where each file was added from, for display: "GAME/Data/x.ini" -> "C:\Users\...\x.ini".
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, String>,
    /// Settings for the pack's top-level folders, by folder name. A folder
    /// without an entry gets `default_kind` of its name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locations: BTreeMap<String, LocationConfig>,
    /// Legacy: read, moved into `locations` by `read_pack_config`, never written.
    #[serde(default, skip_serializing)]
    pub targets: Vec<TargetConfig>,
}

impl PackConfig {
    /// `requires` split into ids (commas and spaces both separate).
    pub fn required_ids(&self) -> Vec<String> {
        self.requires
            .as_deref()
            .unwrap_or("")
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// Move legacy `targets` into `locations` (under the folder names the
    /// old roots used). Does nothing once there are locations.
    pub fn upgrade_legacy(&mut self) {
        let targets = std::mem::take(&mut self.targets);
        if !self.locations.is_empty() {
            return;
        }
        for t in &targets {
            self.locations
                .entry(legacy_folder(t.resolver.root()).to_owned())
                .or_insert_with(|| t.into());
        }
    }

    /// The settings stored for a folder (ignoring case), if any.
    pub fn location(&self, folder: &str) -> Option<&LocationConfig> {
        self.locations
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(folder))
            .map(|(_, l)| l)
    }

    /// The settings a folder really gets: its own, else the game's legacy
    /// `GAME` settings (for a folder called GAME), else `default_kind`.
    pub fn effective_location(&self, folder: &str, game: &GameConfig) -> LocationConfig {
        if let Some(l) = self.location(folder) {
            return l.clone();
        }
        let kind = default_kind(folder);
        match game.default_game_location() {
            Some(l) if kind == LocationKind::Game && folder.eq_ignore_ascii_case("GAME") => l,
            _ => LocationConfig::new(kind),
        }
    }
}

// ---------------------------------------------------------- Scan types ---

/// One file in a pack, with where to read it from.
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub entry: FileEntry,
    pub source: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ScannedPack {
    pub game_id: String,
    pub game_name: String,
    /// Effective settings of every location the pack has (a folder on disk
    /// or an entry in pack.json), by key: the folder's name as spelled on disk.
    pub location_configs: BTreeMap<String, LocationConfig>,
    /// The same for the locations that hold files, as they go into the
    /// manifest (invalid parts left out).
    pub locations: BTreeMap<String, Location>,
    pub id: String,
    pub name: String,
    pub description: String,
    pub pinned_version: Option<String>,
    pub next_version: Option<String>,
    /// Ids of packs this one needs (from pack.json `requires`).
    pub requires: Vec<String>,
    /// Drafts are listed by `plan` but never published.
    pub draft: bool,
    pub experience: Experience,
    pub files: Vec<ScannedFile>,
    /// Minecraft packs: what the instance's mmc-pack.json says, plus the
    /// server, or why it can't be read. `None` for other packs.
    pub minecraft: Option<std::result::Result<MinecraftInfo, String>>,
}

fn is_mods(e: &Experience) -> bool {
    *e == Experience::Mods
}

impl ScannedPack {
    /// Location keys that hold files.
    pub fn used_locations(&self) -> Vec<String> {
        let mut used: Vec<String> = self.files.iter().map(|f| f.entry.location.clone()).collect();
        used.dedup();
        used
    }

    /// Everything worth saying about the pack (errors first).
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = check_locations(&self.location_configs, &self.used_locations());
        problems.extend(check_experience(&self.experience, &self.location_configs, &self.used_locations()));
        if let Some(info) = &self.minecraft {
            problems.extend(self.minecraft_problems(info));
        }
        if self.files.is_empty() {
            problems.push(Problem::warning("the pack has no files yet, so installing it does nothing"));
        }
        problems.sort_by_key(|p| std::cmp::Reverse(p.severity));
        problems
    }

    /// The Minecraft block that goes into the manifest (`None` for other packs
    /// and for an instance whose mmc-pack.json can't be read: `problems` says so).
    pub fn minecraft_info(&self) -> Option<MinecraftInfo> {
        self.minecraft.as_ref()?.as_ref().ok().cloned()
    }

    fn minecraft_problems(&self, info: &std::result::Result<MinecraftInfo, String>) -> Vec<Problem> {
        let mut problems = Vec::new();
        match info {
            Err(why) => problems.push(Problem::error(format!("the instance can't be used: {why}"))),
            Ok(info) => {
                if let Some(server) = &info.server {
                    if !is_server_address(server) {
                        problems.push(Problem::error(format!(
                            "server `{server}` should look like play.example.com or play.example.com:25565"
                        )));
                    }
                }
            }
        }
        // Only checked once files are read (publish leaves untouched packs unread).
        if !self.files.is_empty() {
            if let Some(f) = self.files.iter().find(|f| minecraft::never_shipped(f.entry.path.as_str())) {
                problems.push(Problem::error(format!(
                    "{} is a player's own (worlds, backups, screenshots, logs, crash reports, Distant Horizons data, map and waypoint data) and \
                     must never ship: import the export again, or remove it",
                    f.entry.path.as_str()
                )));
            }
            match self.files.iter().find(|f| f.entry.path.as_str().eq_ignore_ascii_case(minecraft::INSTANCE_CFG)) {
                None => problems.push(Problem::error("the instance has no instance.cfg; sync it from Prism or import an export")),
                // Packs imported before memory settings were left out still carry this PC's.
                Some(cfg) => {
                    let text = fs::read(&cfg.source).unwrap_or_default();
                    if let Some(key) = crate::minecraft::memory_key_in(&String::from_utf8_lossy(&text)) {
                        problems.push(Problem::warning(format!(
                            "its instance.cfg has your memory setting (`{key}`), which may not fit friends' PCs; \
                             import the export again to leave it out"
                        )));
                    }
                }
            }
        }
        problems
    }

    /// Refuse a pack a client couldn't use (called before anything is
    /// published or built; drafts that are only listed skip it). Warnings
    /// don't stop it.
    pub fn check_ready(&self) -> Result<()> {
        let errors: Vec<String> = self.problems().into_iter().filter(Problem::is_error).map(|p| p.text).collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(AdminError::Invalid(format!(
                "pack `{}`: {}. Open the pack's builder to fix this",
                self.id,
                errors.join("; ")
            )))
        }
    }
}

/// Progress reports, for a command line or a GUI to show.
#[derive(Debug, Clone)]
pub enum Event {
    /// Started reading a pack.
    Pack { id: String },
    /// Hashing one file (not sent when the hash cache already knew it).
    Hashing { pack: String, file: String },
    /// A new blob was added to the site.
    BlobAdded { file: String, bytes: u64 },
}

// ---------------------------------------------------------- Hash cache ---

/// Remembers file hashes between scans so an editor can re-scan cheaply.
///
/// A remembered hash is reused only while the file's size AND modified time
/// are exactly what they were when it was hashed. (A tool that rewrites a file
/// keeping both would fool it; publishing re-hashes every blob it copies, so a
/// wrong hash can't reach the site.) Uses a `Mutex` so one cache can be shared
/// between threads (`&HashCache` is enough to use it).
#[derive(Debug, Default)]
pub struct HashCache {
    entries: Mutex<HashMap<PathBuf, (u64, SystemTime, Sha256)>>,
    /// How many files were really hashed; lets tests prove the cache works.
    #[cfg(test)]
    pub(crate) hashed: std::sync::atomic::AtomicUsize,
}

impl HashCache {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, (u64, SystemTime, Sha256)>> {
        // A poisoned lock only means another thread panicked mid-insert; the map is still usable.
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The remembered hash of `path`, if its metadata (`md`, just read) still matches.
    fn lookup(&self, path: &Path, md: &fs::Metadata) -> Option<Sha256> {
        let mtime = md.modified().ok()?;
        match self.lock().get(path) {
            Some((size, t, sha)) if *size == md.len() && *t == mtime => Some(*sha),
            _ => None,
        }
    }

    /// The hash of `path`: the remembered one if the file hasn't changed, else read now.
    pub(crate) fn hash(&self, path: &Path, md: &fs::Metadata) -> Result<Sha256> {
        match self.lookup(path, md) {
            Some(sha) => Ok(sha),
            None => self.hash_and_store(path, md),
        }
    }

    /// Hash `path` for real and remember the result alongside `md`.
    fn hash_and_store(&self, path: &Path, md: &fs::Metadata) -> Result<Sha256> {
        let sha = hash_file(path).map_err(|e| AdminError::io(path, e))?;
        #[cfg(test)]
        self.hashed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Without a modified time we can't tell later whether it changed, so don't cache.
        if let Ok(mtime) = md.modified() {
            self.lock().insert(path.to_path_buf(), (md.len(), mtime, sha));
        }
        Ok(sha)
    }
}

// ------------------------------------------------------------- Helpers ---

/// Files the operating system litters folders with; never part of a pack.
pub(crate) fn is_junk(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "thumbs.db" | "desktop.ini" | ".ds_store"
    )
}

/// Symlinks and junctions could make a pack point outside its folder.
/// `md` must come from `fs::symlink_metadata` (which doesn't follow links).
pub(crate) fn is_link(md: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if md.file_attributes() & REPARSE_POINT != 0 {
            return true;
        }
    }
    md.file_type().is_symlink()
}

pub(crate) fn link_error(path: &Path) -> AdminError {
    AdminError::Invalid(format!("`{}` is a link; links are not allowed", path.display()))
}

pub(crate) fn name_of(path: &Path) -> Result<String> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .ok_or_else(|| AdminError::Invalid(format!("`{}` has a name that isn't valid text", path.display())))
}

/// Entries of a folder, sorted by name so results never depend on disk order.
pub(crate) fn sorted_entries(dir: &Path) -> Result<Vec<(PathBuf, fs::Metadata)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| AdminError::io(dir, e))? {
        let entry = entry.map_err(|e| AdminError::io(dir, e))?;
        let path = entry.path();
        let md = fs::symlink_metadata(&path).map_err(|e| AdminError::io(&path, e))?;
        out.push((path, md));
    }
    out.sort_by_key(|(p, _)| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    Ok(out)
}

pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).map_err(|e| AdminError::io(path, e))?;
    serde_json::from_slice(&bytes).map_err(|source| AdminError::Json {
        what: path.display().to_string(),
        source,
    })
}

/// `pack.json` if there is one, else the defaults.
pub(crate) fn read_pack_config(pack_dir: &Path) -> Result<PackConfig> {
    let path = pack_dir.join("pack.json");
    let mut config: PackConfig = if path.is_file() { read_json(&path)? } else { PackConfig::default() };
    config.upgrade_legacy();
    Ok(config)
}

/// What `<pack>/INSTANCE/mmc-pack.json` says, with the pack's server.
fn read_instance_info(pack_dir: &Path, config: &PackConfig) -> std::result::Result<MinecraftInfo, String> {
    let path = pack_dir.join(minecraft::INSTANCE_LOCATION).join(minecraft::PACK_FILE);
    let bytes = fs::read(&path).map_err(|_| format!("it has no {}; sync it from Prism or import an export", minecraft::PACK_FILE))?;
    let mut info = minecraft::read_pack_file(&bytes)?;
    // Commands in instance.cfg would run on friends' PCs: never published.
    let cfg = fs::read(pack_dir.join(minecraft::INSTANCE_LOCATION).join(minecraft::INSTANCE_CFG)).unwrap_or_default();
    if let Some(key) = minecraft::command_key_in(&String::from_utf8_lossy(&cfg)) {
        return Err(format!(
            "its instance.cfg has `{key}`, which would run something on friends' PCs; import the export again (that leaves it out)"
        ));
    }
    let filled = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    info.server = filled(&config.server);
    info.author = filled(&config.author);
    Ok(info)
}

fn check_id(kind: &str, id: &str, at: &Path) -> Result<()> {
    if is_safe_id(id) {
        Ok(())
    } else {
        Err(AdminError::Invalid(format!(
            "{kind} folder `{id}` ({}): names may only use letters, digits, `-` and `_` (up to 64 characters)",
            at.display()
        )))
    }
}

// ---------------------------------------------------------------- Scan ---

/// Read every pack under `mock`, hashing its files. Fails on the first problem,
/// naming the file or folder to fix. Same as `scan_cached` with a fresh cache.
pub fn scan(mock: &Path, on_event: &dyn Fn(Event)) -> Result<Vec<ScannedPack>> {
    scan_cached(mock, &HashCache::new(), on_event)
}

/// Like `scan`, but reuses hashes from `cache` for files that haven't changed.
/// A mock with no packs at all gives an empty list (publishing refuses that separately).
pub fn scan_cached(mock: &Path, cache: &HashCache, on_event: &dyn Fn(Event)) -> Result<Vec<ScannedPack>> {
    scan_inner(mock, cache, on_event, &|_, _| true)
}

/// The game's settings: its game.json, or just its folder name as the name.
pub(crate) fn read_game_config(game_dir: &Path, game_id: &str) -> Result<GameConfig> {
    let path = game_dir.join("game.json");
    if path.is_file() {
        read_json(&path)
    } else {
        Ok(GameConfig {
            name: game_id.to_owned(),
            ..Default::default()
        })
    }
}

/// The scan itself. `read_files(pack_id, draft)` decides whose files are read
/// and hashed; the others come back with an empty `files` list (publish uses
/// this to leave packs it won't change alone).
pub(crate) fn scan_inner(
    mock: &Path,
    cache: &HashCache,
    on_event: &dyn Fn(Event),
    read_files: &dyn Fn(&str, bool) -> bool,
) -> Result<Vec<ScannedPack>> {
    let mut packs: Vec<ScannedPack> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for (game_dir, md) in sorted_entries(mock)? {
        if is_link(&md) {
            return Err(link_error(&game_dir));
        }
        if !md.is_dir() {
            continue; // stray files at the top level are ignored
        }
        let game_id = name_of(&game_dir)?;
        check_id("game", &game_id, &game_dir)?;
        let game = read_game_config(&game_dir, &game_id)?;

        for (pack_dir, md) in sorted_entries(&game_dir)? {
            if is_link(&md) {
                return Err(link_error(&pack_dir));
            }
            if !md.is_dir() {
                continue; // game.json and any notes
            }
            let pack_id = name_of(&pack_dir)?;
            check_id("pack", &pack_id, &pack_dir)?;
            // Pack ids name receipts on the player's PC, so they must be unique
            // across all games (and Windows ignores case).
            if !seen_ids.insert(pack_id.to_lowercase()) {
                return Err(AdminError::Invalid(format!(
                    "pack id `{pack_id}` is used more than once; pack ids must be unique across all games"
                )));
            }
            on_event(Event::Pack { id: pack_id.clone() });

            let config = read_pack_config(&pack_dir)?;
            let requires = config.required_ids();
            if let Some(bad) = requires.iter().find(|id| !is_safe_id(id)) {
                return Err(AdminError::Invalid(format!(
                    "{}: `requires` names `{bad}`, which isn't a valid pack id",
                    pack_dir.join("pack.json").display()
                )));
            }

            let folders = location_folders(&pack_dir, &pack_id)?;
            let files = if read_files(&pack_id, config.draft) {
                scan_pack_files(&pack_dir, &pack_id, &folders, cache, on_event)?
            } else {
                Vec::new()
            };
            // Every location: the folders on disk, plus settings without a folder yet.
            let mut location_configs = BTreeMap::new();
            for folder in &folders {
                location_configs.insert(folder.clone(), config.effective_location(folder, &game));
            }
            for (key, l) in &config.locations {
                if !folders.iter().any(|f| f.eq_ignore_ascii_case(key)) {
                    location_configs.insert(key.clone(), l.clone());
                }
            }
            // A Minecraft pack's instance folder is always Banada's own
            // `Banada-<id>`, whatever pack.json says.
            let minecraft = (config.experience == Experience::Minecraft).then(|| {
                if let Some(l) = location_configs.get_mut(minecraft::INSTANCE_LOCATION) {
                    if l.kind == LocationKind::PrismInstance {
                        l.folder = Some(minecraft::instance_folder_name(&pack_id));
                    }
                }
                read_instance_info(&pack_dir, &config)
            });
            let locations = location_configs
                .iter()
                .filter(|(k, _)| files.iter().any(|f: &ScannedFile| f.entry.location == **k))
                .map(|(k, l)| (k.clone(), l.to_location()))
                .collect();
            packs.push(ScannedPack {
                game_id: game_id.clone(),
                game_name: game.name.clone(),
                location_configs,
                locations,
                name: config.name.unwrap_or_else(|| pack_id.clone()),
                id: pack_id,
                description: config.description,
                pinned_version: config.version,
                next_version: config.next_version,
                requires,
                draft: config.draft,
                experience: config.experience,
                files,
                minecraft,
            });
        }
    }
    Ok(packs)
}

/// The names of a pack's top-level folders (its locations), checked: each
/// must be usable as a location name, no two may differ only by capitals,
/// and files may not sit loose next to them.
pub(crate) fn location_folders(pack_dir: &Path, pack_id: &str) -> Result<Vec<String>> {
    let mut folders = Vec::new();
    let mut seen = HashSet::new();
    for (path, md) in sorted_entries(pack_dir)? {
        let name = name_of(&path)?;
        if is_link(&md) {
            return Err(link_error(&path));
        }
        if md.is_file() {
            if name.eq_ignore_ascii_case("pack.json") || is_junk(&name) {
                continue;
            }
            return Err(AdminError::Invalid(format!(
                "`{}` is loose inside pack `{pack_id}`; put files in a folder (the folder decides where they install)",
                path.display()
            )));
        }
        if !is_location_key(&name) {
            return Err(AdminError::Invalid(format!(
                "folder `{name}` in pack `{pack_id}` can't be a location name"
            )));
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(AdminError::Invalid(format!(
                "pack `{pack_id}` has two folders called `{name}`"
            )));
        }
        folders.push(name);
    }
    Ok(folders)
}

fn scan_pack_files(
    pack_dir: &Path,
    pack_id: &str,
    folders: &[String],
    cache: &HashCache,
    on_event: &dyn Fn(Event),
) -> Result<Vec<ScannedFile>> {
    let mut files = Vec::new();
    for folder in folders {
        let mut walker = Walker {
            location: folder,
            pack_id,
            cache,
            on_event,
            out: &mut files,
        };
        walker.walk(&pack_dir.join(folder), &mut Vec::new())?;
    }
    // Stable order: by location, then path, so an unchanged pack gives an identical manifest.
    files.sort_by_key(|f| (f.entry.location.to_lowercase(), f.entry.path.as_str().to_lowercase()));

    // Case-only duplicates collapse into one file on Windows.
    let mut seen = HashSet::new();
    for f in &files {
        if !seen.insert((f.entry.location.to_lowercase(), f.entry.path.as_str().to_lowercase())) {
            return Err(AdminError::Invalid(format!(
                "pack `{pack_id}` has two files that differ only by capitalisation: {}",
                f.entry.path.as_str()
            )));
        }
    }
    Ok(files)
}

/// Walks one location folder of a pack, collecting its files.
struct Walker<'a> {
    location: &'a str,
    pack_id: &'a str,
    cache: &'a HashCache,
    on_event: &'a dyn Fn(Event),
    out: &'a mut Vec<ScannedFile>,
}

impl Walker<'_> {
    /// `rel` holds the folder names from the location folder down to `dir`.
    fn walk(&mut self, dir: &Path, rel: &mut Vec<String>) -> Result<()> {
        for (path, md) in sorted_entries(dir)? {
            if is_link(&md) {
                return Err(link_error(&path));
            }
            let name = name_of(&path)?;
            if md.is_dir() {
                rel.push(name);
                self.walk(&path, rel)?;
                rel.pop();
            } else if md.is_file() {
                if is_junk(&name) {
                    continue;
                }
                let mut parts = rel.clone();
                parts.push(name);
                let text = parts.join("/");
                let rel_path = RelPath::new(text.clone())
                    .map_err(|why| AdminError::Invalid(format!("in pack `{}`: {why}", self.pack_id)))?;
                let sha256 = match self.cache.lookup(&path, &md) {
                    Some(sha) => sha,
                    None => {
                        (self.on_event)(Event::Hashing {
                            pack: self.pack_id.to_owned(),
                            file: format!("{}/{text}", self.location),
                        });
                        self.cache.hash_and_store(&path, &md)?
                    }
                };
                self.out.push(ScannedFile {
                    entry: FileEntry {
                        location: self.location.to_owned(),
                        path: rel_path,
                        sha256,
                        size: md.len(),
                        action: FileAction::Replace,
                    },
                    source: path,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn old_config_files_still_parse() {
        let game: GameConfig = serde_json::from_str(
            r#"{"name": "G", "detection": {"validation_exe": "G.exe", "picker_hint": "h"}}"#,
        )
        .unwrap();
        assert!(game.detection.is_some());
        assert_eq!(game.store, Store::Steam);
        assert_eq!(game.detect, DetectOrder::default());

        let pack: PackConfig = serde_json::from_str(r#"{"description": "d", "version": "1.2.3"}"#).unwrap();
        assert_eq!(pack.version.as_deref(), Some("1.2.3"));
        assert!(!pack.draft && pack.sources.is_empty() && pack.requires.is_none());
    }

    #[test]
    fn legacy_game_settings_become_the_game_location() {
        let fresh = GameConfig { name: "G".into(), ..Default::default() };
        assert_eq!(serde_json::to_string(&fresh).unwrap(), r#"{"name":"G"}"#);
        assert_eq!(fresh.default_game_location(), None);

        let old = r#"{"name": "G", "install_folder": "G Dir",
            "detection": {"steam_appid": 480, "validation_exe": "bin/G.exe", "picker_hint": "h"}}"#;
        let game: GameConfig = serde_json::from_str(old).unwrap();
        let l = game.default_game_location().unwrap();
        assert_eq!(l.kind, LocationKind::Game);
        assert_eq!(l.steam_app_id.as_deref(), Some("480"));
        assert_eq!(l.folder.as_deref(), Some("G Dir"));
        assert_eq!(l.verify_file.as_deref(), Some("bin/G.exe"));
        // Used for a folder called GAME without settings of its own; never for others.
        let pack = PackConfig::default();
        assert_eq!(pack.effective_location("game", &game), l);
        assert_eq!(pack.effective_location("Tool", &game), LocationConfig::new(LocationKind::Ask));
    }

    #[test]
    fn legacy_targets_move_into_locations() {
        let mut pack: PackConfig = serde_json::from_str(
            r#"{"targets": [{"resolver": "steam", "app_id": "480", "verify_file": "G.exe"},
                            {"resolver": "app_data", "folder": "Foo"},
                            {"resolver": "steam_workshop", "app_id": "480", "folder": "1"}]}"#,
        )
        .unwrap();
        pack.upgrade_legacy();
        assert!(pack.targets.is_empty());
        let game = pack.location("GAME").unwrap();
        assert_eq!((game.kind, game.steam_app_id.as_deref()), (LocationKind::Game, Some("480")));
        assert_eq!(pack.location("appdata").unwrap().folder.as_deref(), Some("Foo"));
        assert_eq!(pack.location("STEAMWORKSHOP").unwrap().kind, LocationKind::SteamWorkshop);
        // Saved without `targets`.
        assert!(!serde_json::to_string(&pack).unwrap().contains("targets"));
    }

    #[test]
    fn folder_names_pick_a_kind() {
        assert_eq!(default_kind("Downloads"), LocationKind::Downloads);
        assert_eq!(default_kind("saved games"), LocationKind::SavedGames);
        assert_eq!(default_kind("LOCAL_APP_DATA"), LocationKind::LocalAppData);
        assert_eq!(default_kind("STEAMWORKSHOP"), LocationKind::SteamWorkshop);
        assert_eq!(default_kind("ModOrganizer"), LocationKind::Ask);
    }

    fn locs(items: &[(&str, LocationConfig)]) -> BTreeMap<String, LocationConfig> {
        items.iter().map(|(k, l)| (k.to_string(), l.clone())).collect()
    }

    #[test]
    fn location_problems_are_errors_or_warnings() {
        let game = |id: &str, verify: &str| LocationConfig {
            steam_app_id: Some(id.into()),
            verify_file: Some(verify.into()),
            ..LocationConfig::new(LocationKind::Game)
        };
        let used = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        // Nothing is required for a game, a chosen folder or a known folder.
        for l in [
            game("480", "G.exe"),
            game("", ""),
            LocationConfig::new(LocationKind::Ask),
            LocationConfig::new(LocationKind::Downloads),
        ] {
            let p = check_locations(&locs(&[("X", l.clone())]), &[]);
            assert!(p.is_empty(), "{l:?}: {p:?}");
        }
        // A game players must always find themselves is only a warning.
        let p = check_locations(&locs(&[("GAME", LocationConfig::new(LocationKind::Game))]), &used(&["GAME"]));
        assert!(p.len() == 1 && !p[0].is_error(), "{p:?}");

        let has_error = |items: &[(&str, LocationConfig)], text: &str| {
            let p = check_locations(&locs(items), &[]);
            assert!(p.iter().any(|p| p.is_error() && p.text.contains(text)), "{p:?} should mention {text}");
        };
        has_error(&[("G", game("abc", ""))], "must be a number");
        has_error(&[("G", game("", "../G.exe"))], "verify file");
        has_error(&[("a/b", LocationConfig::new(LocationKind::Ask))], "can't be a location name");
        let ws = LocationConfig::new(LocationKind::SteamWorkshop);
        has_error(&[("WS", ws.clone())], "steam app id");
        let custom = |p: &str| LocationConfig { path: Some(p.into()), ..LocationConfig::new(LocationKind::Custom) };
        has_error(&[("C", custom(""))], "needs a path");
        has_error(&[("C", custom("Games/Foo"))], "must start with");
        assert!(check_locations(&locs(&[("C", custom("%USERPROFILE%/Saved Games"))]), &[]).is_empty());
        let bad_folder = LocationConfig { folder: Some("a/../b".into()), ..LocationConfig::new(LocationKind::Documents) };
        has_error(&[("D", bad_folder.clone())], "folder");
        // The manifest version leaves the bad parts out, and fields the kind doesn't use.
        assert_eq!(bad_folder.to_location().folder, None);
        let ask = LocationConfig { steam_app_id: Some("480".into()), folder: Some("x".into()), ..LocationConfig::new(LocationKind::Ask) };
        assert_eq!(ask.to_location(), Location::new(LocationKind::Ask));
    }

    #[test]
    fn pack_config_round_trips_and_stays_tidy() {
        // Defaults are left out, so a fresh pack.json is just a description.
        assert_eq!(serde_json::to_string(&PackConfig::default()).unwrap(), r#"{"description":""}"#);
        let mut c = PackConfig {
            requires: Some("base, extra  more".into()),
            draft: true,
            ..Default::default()
        };
        c.sources.insert("GAME/a.txt".into(), r"C:\x\a.txt".into());
        // Locations keep what was typed, even if it isn't valid yet.
        c.locations.insert(
            "GAME".into(),
            LocationConfig { verify_file: Some("..".into()), ..LocationConfig::new(LocationKind::Game) },
        );
        let back: PackConfig = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        assert_eq!(c.required_ids(), ["base", "extra", "more"]);
    }

    #[test]
    fn any_folder_is_a_location_and_game_json_is_optional() {
        let dir = std::env::temp_dir().join(format!("banada-admin-test-free-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let pack = dir.join("g").join("p");
        for folder in ["DOWNLOADS", "Tool", "GAME"] {
            fs::create_dir_all(pack.join(folder)).unwrap();
            fs::write(pack.join(folder).join("a.txt"), folder).unwrap();
        }
        let packs = scan(&dir, &|_| {}).unwrap();
        let p = &packs[0];
        assert_eq!(p.game_name, "g");
        assert_eq!(p.files.len(), 3);
        assert_eq!(p.locations["DOWNLOADS"].kind, LocationKind::Downloads);
        assert_eq!(p.locations["Tool"].kind, LocationKind::Ask);
        assert_eq!(p.locations["GAME"].kind, LocationKind::Game);
        // Only a warning (the game can't be found automatically).
        p.check_ready().unwrap();
        assert!(p.problems().iter().all(|p| !p.is_error()));

        // A loose file is still refused: it has no location.
        fs::write(pack.join("loose.txt"), "x").unwrap();
        let err = scan(&dir, &|_| {}).unwrap_err().to_string();
        assert!(err.contains("loose"), "{err}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hash_cache_skips_unchanged_files_and_rehashes_changed_ones() {
        let dir = std::env::temp_dir().join(format!("banada-admin-test-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let game = dir.join("g");
        fs::create_dir_all(game.join("p/GAME/sub")).unwrap();
        fs::write(
            game.join("game.json"),
            r#"{"name": "G", "detection": {"validation_exe": "G.exe", "picker_hint": "h"}}"#,
        )
        .unwrap();
        fs::write(game.join("p/GAME/a.txt"), "one").unwrap();
        fs::write(game.join("p/GAME/sub/b.txt"), "two").unwrap();

        let cache = HashCache::new();
        let first = scan_cached(&dir, &cache, &|_| {}).unwrap();
        assert_eq!(cache.hashed.load(Ordering::Relaxed), 2);

        // Nothing changed: nothing is hashed again, and the results agree.
        let second = scan_cached(&dir, &cache, &|_| {}).unwrap();
        assert_eq!(cache.hashed.load(Ordering::Relaxed), 2);
        assert_eq!(first[0].files[0].entry, second[0].files[0].entry);

        // A changed file is hashed again (only that one).
        fs::write(game.join("p/GAME/a.txt"), "changed").unwrap();
        let third = scan_cached(&dir, &cache, &|_| {}).unwrap();
        assert_eq!(cache.hashed.load(Ordering::Relaxed), 3);
        assert_eq!(third[0].files[0].entry.sha256, Sha256::of_bytes(b"changed"));

        // Same size, different content: the new modified time gives it away.
        let a = game.join("p/GAME/a.txt");
        let old_mtime = fs::metadata(&a).unwrap().modified().unwrap();
        fs::write(&a, "CHANGED").unwrap();
        let f = fs::File::options().write(true).open(&a).unwrap();
        f.set_modified(old_mtime + std::time::Duration::from_secs(5)).unwrap();
        drop(f);
        let fourth = scan_cached(&dir, &cache, &|_| {}).unwrap();
        assert_eq!(cache.hashed.load(Ordering::Relaxed), 4);
        assert_eq!(fourth[0].files[0].entry.sha256, Sha256::of_bytes(b"CHANGED"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_addresses() {
        for ok in ["play.example.com", "play.example.com:25565", "127.0.0.1", "mc-1.example.ca:1"] {
            assert!(is_server_address(ok), "{ok}");
        }
        for bad in ["", "-l", "a b", "host:", "host:0", "host:70000", "http://x", ".x", "a;b", "--server=x"] {
            assert!(!is_server_address(bad), "{bad}");
        }
    }

    #[test]
    fn files_packs_use_one_downloads_location() {
        let mut locations = BTreeMap::new();
        locations.insert("DOWNLOADS".to_owned(), LocationConfig::new(LocationKind::Downloads));
        locations.insert("GAME".to_owned(), LocationConfig::new(LocationKind::Game));
        let one = ["DOWNLOADS".to_owned()];
        let two = ["DOWNLOADS".to_owned(), "GAME".to_owned()];
        assert!(check_experience(&Experience::Files, &locations, &one).is_empty());
        let problems = check_experience(&Experience::Files, &locations, &two);
        assert!(problems.iter().filter(|p| p.is_error()).count() >= 2, "{problems:?}");
        let game_only = ["GAME".to_owned()];
        assert!(check_experience(&Experience::Files, &locations, &game_only).iter().any(Problem::is_error));
        // Mods packs may use any mix; Minecraft packs only their instance.
        assert!(check_experience(&Experience::Mods, &locations, &two).is_empty());
        assert!(check_experience(&Experience::Minecraft, &locations, &one).iter().any(Problem::is_error));
        locations.insert("INSTANCE".to_owned(), LocationConfig::new(LocationKind::PrismInstance));
        let instance = ["INSTANCE".to_owned()];
        assert!(check_experience(&Experience::Minecraft, &locations, &instance).is_empty());
        // An instance only in a Minecraft pack.
        assert!(check_experience(&Experience::Mods, &locations, &instance).iter().any(Problem::is_error));
        let other = Experience::from("plugins".to_owned());
        assert!(check_experience(&other, &locations, &one).iter().any(Problem::is_error));
    }
}
